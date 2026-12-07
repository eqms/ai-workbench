//! What the reader view can export, split into selectable sections.
//!
//! The export dialog shows a pane's content as groups of sections and the
//! user picks which of them go into the page:
//!
//! * **AI pane (transcript)** — a section is one turn (a prompt and
//!   everything up to the next one). Turns are grouped by where the session
//!   worked (directory and git branch, from the transcript); a compaction
//!   starts a new group, too.
//! * **Terminal pane** — a section is one command block. Blocks are grouped by
//!   the shell's working directory, as the pane noted it when Enter was
//!   pressed.
//!
//! Groups follow the order of the content: coming back to a directory later
//! starts a new group rather than merging with the earlier one, so a group is
//! always one stretch of time.
//!
//! The source is captured once, when the dialog opens, so the page shows what
//! the dialog listed even if the pane moved on in between.

use std::ops::Range;
use std::path::Path;

use crate::browser::html_escape;
use crate::browser::pane_view::{
    command_of, format_local_time, is_bare_glyph, match_command_records, page, shorten_home,
    split_command_blocks, terminal_body, transcript_body, CommandBlock, CommandRecord, Entry,
    Transcript,
};
use crate::config::DocumentConfig;

/// Which part of an agent transcript the Copy dialog puts on the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CopyContent {
    /// The fenced blocks of the answers and the code of the tool calls, each
    /// as a Markdown code block; a tool call's block carries a caption.
    #[default]
    Code,
    /// The agent's final answer of each turn, Markdown source — without
    /// prompts, tool calls and the short notes it writes between them.
    Answers,
    /// Prompts quoted with `> `, answers, and one line per tool call.
    Everything,
}

impl CopyContent {
    pub const ALL: [CopyContent; 3] = [
        CopyContent::Code,
        CopyContent::Answers,
        CopyContent::Everything,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CopyContent::Code => "Code",
            CopyContent::Answers => "Answers",
            CopyContent::Everything => "Everything",
        }
    }

    /// What the choice copies, for the dialog.
    pub fn hint(self) -> &'static str {
        match self {
            CopyContent::Code => "code blocks + tool-call code",
            CopyContent::Answers => "the final answer of each turn",
            CopyContent::Everything => "prompts, answers, tool lines",
        }
    }

    pub fn next(self) -> Self {
        match self {
            CopyContent::Code => CopyContent::Answers,
            CopyContent::Answers => CopyContent::Everything,
            CopyContent::Everything => CopyContent::Code,
        }
    }
}

/// Text for the clipboard and what went into it, for the footer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CopyText {
    pub text: String,
    /// Code mode: fenced blocks taken from the answers.
    pub answer_blocks: usize,
    /// Code mode: blocks taken from tool calls.
    pub tool_blocks: usize,
    /// Answers mode: answers copied.
    pub answers: usize,
}

/// A code block for the clipboard: an optional caption line above a fenced
/// block with a language tag.
#[derive(Debug, Clone, PartialEq)]
struct CodeBlock {
    caption: Option<String>,
    lang: String,
    body: String,
}

impl CodeBlock {
    /// Markdown: caption, then the fence. The fence is one backtick longer
    /// than any backtick run that starts a line of the body, so code that
    /// contains a fence of its own cannot close the block early.
    fn markdown(&self) -> String {
        let longest = self
            .body
            .lines()
            .map(|l| l.trim_start().chars().take_while(|&c| c == '`').count())
            .max()
            .unwrap_or(0);
        let fence = "`".repeat(longest.max(2) + 1);
        let block = format!("{fence}{}\n{}\n{fence}", self.lang, self.body);
        match &self.caption {
            Some(caption) => format!("{}\n{}", caption, block),
            None => block,
        }
    }
}

/// One selectable part of the content.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// One line for the dialog: the command, or the first line of the prompt.
    pub label: String,
    /// When it started (Unix seconds), if known.
    pub at: Option<i64>,
    /// Index into [`ExportSource::groups`].
    pub group: usize,
}

#[derive(Debug, Clone)]
enum Content {
    Terminal {
        blocks: Vec<CommandBlock>,
    },
    Transcript {
        entries: Vec<Entry>,
        ranges: Vec<Range<usize>>,
    },
}

/// A pane's content, ready for the export dialog and the page.
#[derive(Debug, Clone)]
pub struct ExportSource {
    /// Page heading ("Terminal", "Agent session", …).
    pub title: &'static str,
    /// File name stem of the page.
    pub stem: &'static str,
    /// Banner above the content, e.g. when only a fallback was available.
    pub note: Option<&'static str>,
    /// What a section is, plural ("commands", "turns").
    pub unit: &'static str,
    /// Group labels, in content order.
    pub groups: Vec<String>,
    pub sections: Vec<Section>,
    content: Content,
}

impl ExportSource {
    /// Terminal lines, split into command blocks and grouped by directory.
    ///
    /// A block without a matching record (typed before the pane noted
    /// commands, or wrapped over several rows) joins the group of the block
    /// before it; blocks before the first known directory take `launch_cwd`.
    pub fn terminal(
        lines: &[String],
        records: &[CommandRecord],
        launch_cwd: &Path,
        title: &'static str,
        stem: &'static str,
        note: Option<&'static str>,
    ) -> Self {
        let blocks = split_command_blocks(lines);
        let matched = match_command_records(&blocks, records);

        let mut current = shorten_home(launch_cwd);
        let mut groups: Vec<String> = Vec::new();
        let mut sections = Vec::with_capacity(blocks.len());
        for (block, record) in blocks.iter().zip(&matched) {
            let record = record.map(|i| &records[i]);
            if let Some(cwd) = record.and_then(|r| r.cwd.as_deref()) {
                current = shorten_home(cwd);
            }
            if groups.last() != Some(&current) {
                groups.push(current.clone());
            }
            sections.push(Section {
                label: block_label(block),
                at: record.map(|r| r.at),
                group: groups.len() - 1,
            });
        }

        Self {
            title,
            stem,
            note,
            unit: "commands",
            groups,
            sections,
            content: Content::Terminal { blocks },
        }
    }

    /// A transcript, split into turns and grouped by place and compaction.
    pub fn transcript(
        transcript: Transcript,
        title: &'static str,
        stem: &'static str,
        note: Option<&'static str>,
    ) -> Self {
        let Transcript { entries, places } = transcript;

        // A section starts at every prompt and every compaction summary;
        // anything before the first of them is a section of its own.
        let mut starts: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e, Entry::User(..) | Entry::Summary(_)))
            .map(|(i, _)| i)
            .collect();
        if !entries.is_empty() && starts.first() != Some(&0) {
            starts.insert(0, 0);
        }
        let ranges: Vec<Range<usize>> = starts
            .iter()
            .enumerate()
            .map(|(n, &start)| start..starts.get(n + 1).copied().unwrap_or(entries.len()))
            .collect();

        let mut groups: Vec<String> = Vec::new();
        let mut sections = Vec::with_capacity(ranges.len());
        let mut last_place: Option<String> = None;
        let mut compactions = 0;
        let mut last_key: Option<(Option<String>, usize)> = None;
        for range in &ranges {
            let first = &entries[range.start];
            if matches!(first, Entry::Summary(_)) {
                compactions += 1;
            }
            let place = places
                .get(range.start..range.end)
                .and_then(|p| p.iter().flatten().next().cloned())
                .or_else(|| last_place.clone());
            last_place = place.clone();

            let key = (place.clone(), compactions);
            if last_key.as_ref() != Some(&key) {
                let mut label = place.unwrap_or_else(|| "Session".to_string());
                match compactions {
                    0 => {}
                    1 => label.push_str(" · after compaction"),
                    n => label.push_str(&format!(" · after compaction {}", n)),
                }
                groups.push(label);
                last_key = Some(key);
            }

            let label = match first {
                Entry::User(text, _) => first_line(text),
                Entry::Summary(_) => "Summary of the earlier conversation".to_string(),
                _ => "Start of the session".to_string(),
            };
            let at = entries[range.clone()].iter().find_map(|e| match e {
                Entry::User(_, at) | Entry::Assistant(_, at) => *at,
                _ => None,
            });
            sections.push(Section {
                label,
                at,
                group: groups.len() - 1,
            });
        }

        Self {
            title,
            stem,
            note,
            unit: "turns",
            groups,
            sections,
            content: Content::Transcript { entries, ranges },
        }
    }

    /// The page with the sections whose `include` flag is set. A missing flag
    /// counts as not included. Group headings appear when the content has more
    /// than one group.
    pub fn page(&self, include: &[bool], doc: &DocumentConfig) -> String {
        let chosen: Vec<usize> = (0..self.sections.len())
            .filter(|&i| include.get(i).copied().unwrap_or(false))
            .collect();
        let headings = self.groups.len() > 1;

        let mut body = String::new();
        let mut last_group = None;
        let mut tool_calls = 0;
        for &i in &chosen {
            let section = &self.sections[i];
            if headings && last_group != Some(section.group) {
                body.push_str(&format!(
                    "<h2 class=\"group\">{}</h2>\n",
                    html_escape(&self.groups[section.group])
                ));
                last_group = Some(section.group);
            }
            match &self.content {
                Content::Terminal { blocks } => {
                    body.push_str(&terminal_body([(&blocks[i], section.at)]));
                }
                Content::Transcript { entries, ranges } => {
                    let part = &entries[ranges[i].clone()];
                    tool_calls += part
                        .iter()
                        .filter(|e| matches!(e, Entry::Tool { .. }))
                        .count();
                    body.push_str(&transcript_body(part));
                }
            }
        }
        if chosen.is_empty() {
            let text = if self.sections.is_empty() {
                "There is nothing to show yet."
            } else {
                "Nothing was selected."
            };
            body.push_str(&format!("<p class=\"note\">{}</p>\n", text));
        }

        let mut meta = if chosen.len() == self.sections.len() {
            format!("{} {}", chosen.len(), self.unit)
        } else {
            format!("{} of {} {}", chosen.len(), self.sections.len(), self.unit)
        };
        if matches!(self.content, Content::Transcript { .. }) {
            meta.push_str(&format!(" · {} tool calls (collapsed)", tool_calls));
        }
        page(doc, self.title, &meta, self.note, &body)
    }

    /// Whether the content is an agent transcript (turns), as opposed to
    /// screen lines. Only a transcript can be narrowed to its code blocks.
    pub fn is_transcript(&self) -> bool {
        matches!(self.content, Content::Transcript { .. })
    }

    /// The chosen sections as plain text for the clipboard; see
    /// [`ExportSource::copy_text`].
    pub fn text(&self, include: &[bool], content: CopyContent) -> String {
        self.copy_text(include, content).text
    }

    /// The chosen sections as plain text for the clipboard: no HTML, no
    /// group headings.
    ///
    /// * Terminal — the lines as they stood in the pane, prompt included;
    ///   `content` does not apply.
    /// * Transcript, [`CopyContent::Everything`] — prompts quoted with `> `,
    ///   answers as Markdown source, tool calls as one line each.
    /// * Transcript, [`CopyContent::Code`] — the fenced blocks of the answers
    ///   (fence and language kept) and the code of the tool calls, each as a
    ///   Markdown code block with a caption naming the tool and what the call
    ///   did. Failed, rejected and interrupted calls are left out.
    /// * Transcript, [`CopyContent::Answers`] — the last answer of each turn:
    ///   the notes an agent writes between its tool calls are left out.
    ///
    /// In the code and answers modes a turn gets a `## time · prompt` heading
    /// when more than one turn contributes. Parts are separated by a blank
    /// line; trailing blank lines are dropped; the result may be empty.
    pub fn copy_text(&self, include: &[bool], content: CopyContent) -> CopyText {
        let chosen = (0..self.sections.len()).filter(|&i| include.get(i).copied().unwrap_or(false));
        let mut out = CopyText::default();
        match &self.content {
            Content::Terminal { blocks } => {
                // The blocks are consecutive screen lines: join them without
                // extra separators so the text reads as it did in the pane.
                let mut lines: Vec<&str> = Vec::new();
                for i in chosen {
                    let block = &blocks[i];
                    // Trailing blanks are screen padding (a right prompt
                    // pads the line up to its clock), not content.
                    lines.extend(block.prompt.as_deref().map(str::trim_end));
                    lines.extend(block.output.iter().map(|l| l.trim_end()));
                }
                out.text = lines.join("\n");
            }
            Content::Transcript { entries, ranges } => {
                let mut turns: Vec<(usize, Vec<String>)> = Vec::new();
                for i in chosen {
                    let mut parts: Vec<String> = Vec::new();
                    for entry in &entries[ranges[i].clone()] {
                        match (content, entry) {
                            (CopyContent::Code, Entry::Assistant(text, _)) => {
                                let blocks = fenced_blocks(text);
                                out.answer_blocks += blocks.len();
                                parts.extend(blocks.iter().map(CodeBlock::markdown));
                            }
                            // A failed, rejected or interrupted call never
                            // ran as written: its code is not worth copying.
                            // A call without a result yet (still running)
                            // is kept.
                            (
                                CopyContent::Code,
                                Entry::Tool {
                                    name,
                                    input,
                                    is_error: false,
                                    ..
                                },
                            ) => {
                                let blocks = tool_blocks(name, input);
                                out.tool_blocks += blocks.len();
                                parts.extend(blocks.iter().map(CodeBlock::markdown));
                            }
                            (CopyContent::Code, _) => {}
                            // Taken after the loop: only the last answer.
                            (CopyContent::Answers, _) => {}
                            (CopyContent::Everything, Entry::User(text, _)) => parts.push(
                                text.lines()
                                    .map(|l| format!("> {}", l).trim_end().to_string())
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            ),
                            (CopyContent::Everything, Entry::Assistant(text, _)) => {
                                parts.push(text.trim_end().to_string())
                            }
                            (CopyContent::Everything, Entry::Tool { name, hint, .. }) => {
                                parts.push(format!("[{}] {}", name, hint).trim_end().to_string())
                            }
                            (CopyContent::Everything, Entry::Summary(_)) => {
                                parts.push("[Summary of the earlier conversation]".to_string())
                            }
                        }
                    }
                    if content == CopyContent::Answers {
                        let last = entries[ranges[i].clone()]
                            .iter()
                            .rev()
                            .find_map(|e| match e {
                                Entry::Assistant(text, _) if !text.trim().is_empty() => Some(text),
                                _ => None,
                            });
                        if let Some(text) = last {
                            out.answers += 1;
                            parts.push(text.trim_end().to_string());
                        }
                    }
                    parts.retain(|p| !p.trim().is_empty());
                    if !parts.is_empty() {
                        turns.push((i, parts));
                    }
                }
                let headings = content != CopyContent::Everything && turns.len() > 1;
                let mut all: Vec<String> = Vec::new();
                for (i, parts) in turns {
                    if headings {
                        all.push(self.turn_heading(i));
                    }
                    all.extend(parts);
                }
                out.text = all.join("\n\n");
            }
        }
        out.text = out.text.trim_end().to_string();
        out
    }

    /// `## dd.mm.yyyy HH:MM · first line of the prompt` for section `i`.
    fn turn_heading(&self, i: usize) -> String {
        let section = &self.sections[i];
        let mut label: String = section.label.chars().take(72).collect();
        if section.label.chars().count() > 72 {
            label.push('…');
        }
        let time: String = section
            .at
            .map(|at| format_local_time(at).chars().take(16).collect())
            .unwrap_or_default();
        if time.is_empty() {
            format!("## {}", label)
        } else {
            format!("## {} · {}", time, label)
        }
    }
}

/// The code a tool call carries, from its pretty-printed JSON input: the
/// shell command (`command`), script (`code`), written file (`content`),
/// replacement (`new_string`, also inside `edits`) or notebook cell
/// (`new_source`). Most of the code an agent shows in its pane is here, not
/// in fenced blocks of its answers. Prompts, paths and patterns are skipped.
pub fn tool_code(input: &str) -> Vec<String> {
    tool_blocks("", input).into_iter().map(|b| b.body).collect()
}

/// The code of a tool call as captioned code blocks (see [`tool_code`] for
/// the fields). The caption names the tool (`**Bash**`, the last part of an
/// MCP tool name) and what the call did: its `description`, else the file it
/// wrote, else its `intent`. The language tag comes from the field (`bash`
/// for a command), the script's `language`, or the file extension.
fn tool_blocks(name: &str, input: &str) -> Vec<CodeBlock> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(input) else {
        return Vec::new();
    };
    let field = |v: &serde_json::Value, key: &str| -> Option<String> {
        v.get(key)
            .and_then(|s| s.as_str())
            .map(|s| s.trim_end().to_string())
            .filter(|s| !s.trim().is_empty())
    };
    let path = field(&value, "file_path").or_else(|| field(&value, "notebook_path"));
    let tool = name.rsplit("__").next().unwrap_or(name);
    // The caption is Markdown: a description is taken as written (its own
    // backticks stay balanced), a path is set as code so `_` in a file name
    // is not read as emphasis.
    let plain = |d: &str| {
        d.lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map(String::from)
    };
    let detail = field(&value, "description")
        .and_then(|d| plain(&d))
        .or_else(|| {
            path.as_deref()
                .map(|p| format!("`{}`", shorten_home(Path::new(p)).replace('`', "")))
        })
        .or_else(|| field(&value, "intent").and_then(|d| plain(&d)));
    let caption = match (tool.is_empty(), detail) {
        (true, _) => None,
        (false, Some(detail)) => Some(format!("**{}** · {}", tool, detail)),
        (false, None) => Some(format!("**{}**", tool)),
    };
    let path_lang = path.as_deref().map(lang_for_path).unwrap_or("").to_string();

    let mut bodies: Vec<(String, String)> = Vec::new();
    if let Some(body) = field(&value, "command") {
        bodies.push((body, "bash".to_string()));
    }
    if let Some(body) = field(&value, "code") {
        let lang = field(&value, "language")
            .map(|l| match l.to_ascii_lowercase().as_str() {
                "shell" | "sh" => "bash".to_string(),
                other => clean_lang(other),
            })
            .unwrap_or_default();
        bodies.push((body, lang));
    }
    for key in ["content", "new_string", "new_source"] {
        if let Some(body) = field(&value, key) {
            bodies.push((body, path_lang.clone()));
        }
    }
    if let Some(edits) = value.get("edits").and_then(|e| e.as_array()) {
        for edit in edits {
            if let Some(body) = field(edit, "new_string") {
                bodies.push((body, path_lang.clone()));
            }
        }
    }
    bodies
        .into_iter()
        .map(|(body, lang)| CodeBlock {
            caption: caption.clone(),
            lang,
            body,
        })
        .collect()
}

/// A language tag that is safe after a backtick fence: one word without a
/// backtick (`~~~ a`b` is a valid info string, but not after ```` ``` ````).
fn clean_lang(tag: &str) -> String {
    if tag.contains('`') || tag.chars().any(char::is_whitespace) {
        String::new()
    } else {
        tag.to_string()
    }
}

/// Language tag for a code block, from a file's extension; empty when the
/// extension is unknown, so no wrong highlighting is suggested.
fn lang_for_path(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "rs" => "rust",
        "py" => "python",
        "js" | "mjs" | "cjs" => "javascript",
        "ts" => "typescript",
        "tsx" => "tsx",
        "jsx" => "jsx",
        "sh" | "bash" => "bash",
        "fish" => "fish",
        "zsh" => "zsh",
        "md" => "markdown",
        "yaml" | "yml" => "yaml",
        "json" => "json",
        "toml" => "toml",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" => "scss",
        "xml" => "xml",
        "sql" => "sql",
        "go" => "go",
        "swift" => "swift",
        "c" | "h" => "c",
        "cpp" | "cc" | "hpp" => "cpp",
        "java" => "java",
        "rb" => "ruby",
        "php" => "php",
        "ini" | "cfg" | "conf" => "ini",
        _ => "",
    }
}

/// The contents of the fenced code blocks (```` ``` ```` or `~~~`) in
/// Markdown source, without the fence lines; see [`fenced_blocks`].
pub fn code_blocks(markdown: &str) -> Vec<String> {
    fenced_blocks(markdown)
        .into_iter()
        .map(|b| b.body)
        .collect()
}

/// The fenced code blocks in Markdown source, with the language of the
/// opening fence's info string. A block closes at a fence of the same
/// character that is at least as long as the opening one; a block left open
/// runs to the end of the text. The opening fence's indentation (at most
/// three spaces, as in CommonMark) is removed from the block's lines.
fn fenced_blocks(markdown: &str) -> Vec<CodeBlock> {
    let mut blocks = Vec::new();
    // (fence char, fence length, indent, language, collected lines)
    let mut open: Option<(char, usize, usize, String, Vec<&str>)> = None;
    for line in markdown.lines() {
        let indent = line.len() - line.trim_start_matches(' ').len();
        let rest = &line[indent..];
        let fence = rest
            .chars()
            .next()
            .filter(|c| *c == '`' || *c == '~')
            .map(|c| (c, rest.chars().take_while(|&x| x == c).count()))
            .filter(|&(_, len)| len >= 3 && indent <= 3);
        match open.as_mut() {
            None => {
                if let Some((c, len)) = fence {
                    // `c` is ASCII, so `len` chars are `len` bytes.
                    let lang = clean_lang(rest[len..].split_whitespace().next().unwrap_or(""));
                    open = Some((c, len, indent, lang, Vec::new()));
                }
            }
            Some((c, len, open_indent, lang, lines)) => {
                let closes = fence.is_some_and(|(fc, flen)| {
                    // `fc` is ASCII, so `flen` chars are `flen` bytes.
                    fc == *c && flen >= *len && rest[flen..].trim().is_empty()
                });
                if closes {
                    blocks.push(CodeBlock {
                        caption: None,
                        lang: std::mem::take(lang),
                        body: lines.join("\n"),
                    });
                    open = None;
                } else {
                    let strip = (line.len() - line.trim_start_matches(' ').len()).min(*open_indent);
                    lines.push(&line[strip..]);
                }
            }
        }
    }
    if let Some((_, _, _, lang, lines)) = open {
        blocks.push(CodeBlock {
            caption: None,
            lang,
            body: lines.join("\n"),
        });
    }
    blocks.retain(|b| !b.body.trim().is_empty());
    blocks
}

/// Dialog line for a command block: the command without the prompt glyph,
/// the prompt line, or the first output line for output before any prompt.
fn block_label(block: &CommandBlock) -> String {
    match block.prompt.as_deref() {
        Some(prompt) => match command_of(prompt) {
            Some(cmd) => cmd.to_string(),
            None if is_bare_glyph(prompt) => block
                .output
                .first()
                .map(|l| first_line(l))
                .unwrap_or_default(),
            None => prompt.trim().to_string(),
        },
        None => block
            .output
            .first()
            .map(|l| format!("(output) {}", l.trim()))
            .unwrap_or_else(|| "(output)".to_string()),
    }
}

/// First line with text, trimmed, without the Markdown marks around it
/// (`**Context:**` reads as `Context:` in a one-line list).
fn first_line(text: &str) -> String {
    const MARKS: &[char] = &['#', '*', '_', '>', '`', '~', ' ', '\t'];
    text.lines()
        .map(|l| l.trim_matches(MARKS))
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn record(line: &str, at: i64, cwd: &str) -> CommandRecord {
        CommandRecord {
            line: line.to_string(),
            at,
            cwd: Some(PathBuf::from(cwd)),
        }
    }

    #[test]
    fn terminal_blocks_group_by_the_recorded_directory_in_order() {
        let source = ExportSource::terminal(
            &lines(&[
                "❯ ls", "a", "❯ make", "ok", "❯ ls", "b", "❯ pwd", "/srv/one", "❯",
            ]),
            &[
                record("❯ ls", 1, "/srv/one"),
                record("❯ make", 2, "/srv/one"),
                record("❯ ls", 3, "/srv/two"),
                // `pwd` was typed before records existed: joins `/srv/two`.
            ],
            Path::new("/srv/start"),
            "Terminal",
            "terminal",
            None,
        );
        assert_eq!(source.groups, vec!["/srv/one", "/srv/two"]);
        let groups: Vec<usize> = source.sections.iter().map(|s| s.group).collect();
        assert_eq!(groups, vec![0, 0, 1, 1]);
        assert_eq!(source.sections[1].label, "make");
        assert_eq!(source.sections[1].at, Some(2));
        assert_eq!(source.sections[3].at, None);
    }

    #[test]
    fn terminal_without_records_is_one_group_named_after_the_launch_dir() {
        let source = ExportSource::terminal(
            &lines(&["❯ ls", "a"]),
            &[],
            Path::new("/srv/start"),
            "Terminal",
            "terminal",
            None,
        );
        assert_eq!(source.groups, vec!["/srv/start"]);
    }

    #[test]
    fn transcript_turns_group_by_place_and_compaction() {
        let user = |t: &str| Entry::User(t.into(), Some(10));
        let agent = |t: &str| Entry::Assistant(t.into(), Some(11));
        let place = |p: &str| Some(p.to_string());
        let transcript = Transcript {
            entries: vec![
                user("**first**\nmore"),
                agent("a"),
                user("second"),
                user("elsewhere"),
                Entry::Summary("sum".into()),
                user("after"),
            ],
            places: vec![
                place("~/p · main"),
                place("~/p · main"),
                place("~/p · main"),
                place("~/p · feature"),
                None,
                place("~/p · feature"),
            ],
        };
        let source = ExportSource::transcript(transcript, "Agent session", "agent", None);
        assert_eq!(
            source.groups,
            vec![
                "~/p · main",
                "~/p · feature",
                "~/p · feature · after compaction"
            ]
        );
        let labels: Vec<&str> = source.sections.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "first",
                "second",
                "elsewhere",
                "Summary of the earlier conversation",
                "after"
            ]
        );
        let groups: Vec<usize> = source.sections.iter().map(|s| s.group).collect();
        assert_eq!(groups, vec![0, 0, 1, 2, 2]);
    }

    #[test]
    fn page_holds_only_the_selected_sections_under_group_headings() {
        let transcript = Transcript {
            entries: vec![
                Entry::User("keep me".into(), None),
                Entry::User("drop me".into(), None),
                Entry::User("<b>other</b>".into(), None),
            ],
            places: vec![Some("~/a".into()), Some("~/a".into()), Some("~/b".into())],
        };
        let source = ExportSource::transcript(transcript, "Agent session", "agent", None);
        let html = source.page(&[true, false, true], &DocumentConfig::default());
        assert!(html.contains("keep me"));
        assert!(!html.contains("drop me"));
        assert!(html.contains("<h2 class=\"group\">~/a</h2>"));
        assert!(html.contains("<h2 class=\"group\">~/b</h2>"));
        assert!(!html.contains("<b>other</b>"));
        assert!(html.contains("2 of 3 turns"));
    }

    #[test]
    fn nothing_selected_says_so() {
        let source = ExportSource::terminal(
            &lines(&["❯ ls", "a"]),
            &[],
            Path::new("/"),
            "Terminal",
            "terminal",
            None,
        );
        let html = source.page(&[false], &DocumentConfig::default());
        assert!(html.contains("Nothing was selected."));
    }

    #[test]
    fn terminal_text_keeps_the_pane_lines_of_the_chosen_blocks() {
        let source = ExportSource::terminal(
            &lines(&[
                "❯ ls      [ 10:00 ]",
                "a  ",
                "b",
                "❯ make",
                "ok",
                "❯ pwd",
                "/srv",
            ]),
            &[],
            Path::new("/"),
            "Terminal",
            "terminal",
            None,
        );
        assert!(!source.is_transcript());
        assert_eq!(
            source.text(&[true, false, true], CopyContent::Everything),
            "❯ ls      [ 10:00 ]\na\nb\n❯ pwd\n/srv"
        );
        assert_eq!(
            source.text(&[false, false, false], CopyContent::Everything),
            ""
        );
    }

    fn turns() -> ExportSource {
        let transcript = Transcript {
            entries: vec![
                Entry::User("fix it\nplease".into(), None),
                Entry::Assistant(
                    "Here:\n```rust\nfn a() {}\n```\nand\n~~~\nb\n~~~".into(),
                    None,
                ),
                Entry::Tool {
                    name: "Bash".into(),
                    hint: "cargo test".into(),
                    input: String::new(),
                    result: None,
                    is_error: false,
                },
                Entry::User("more".into(), None),
                Entry::Assistant("No code here.".into(), None),
            ],
            places: vec![None; 5],
        };
        ExportSource::transcript(transcript, "Agent session", "agent", None)
    }

    #[test]
    fn transcript_text_quotes_prompts_and_keeps_markdown_source() {
        let source = turns();
        assert!(source.is_transcript());
        assert_eq!(
            source.text(&[true, false], CopyContent::Everything),
            "> fix it\n> please\n\nHere:\n```rust\nfn a() {}\n```\nand\n~~~\nb\n~~~\n\n[Bash] cargo test"
        );
    }

    #[test]
    fn code_only_text_is_the_fenced_blocks_and_the_tool_code() {
        let source = turns();
        assert_eq!(
            source.text(&[true, true], CopyContent::Code),
            "```rust\nfn a() {}\n```\n\n```\nb\n```"
        );
        assert_eq!(source.text(&[false, true], CopyContent::Code), "");
    }

    #[test]
    fn tool_code_takes_commands_scripts_and_written_code() {
        let pretty = |v: serde_json::Value| serde_json::to_string_pretty(&v).unwrap();
        assert_eq!(
            tool_code(&pretty(
                serde_json::json!({"command": "cargo test -q", "description": "Run"})
            )),
            vec!["cargo test -q"]
        );
        assert_eq!(
            tool_code(&pretty(
                serde_json::json!({"file_path": "/a.rs", "content": "fn a() {}\n"})
            )),
            vec!["fn a() {}"]
        );
        assert_eq!(
            tool_code(&pretty(
                serde_json::json!({"file_path": "/a.rs", "old_string": "x", "new_string": "y ü"})
            )),
            vec!["y ü"]
        );
        assert_eq!(
            tool_code(&pretty(
                serde_json::json!({"edits": [{"new_string": "1"}, {"new_string": "2"}]})
            )),
            vec!["1", "2"]
        );
        assert_eq!(
            tool_code(&pretty(
                serde_json::json!({"language": "shell", "code": "ls"})
            )),
            vec!["ls"]
        );
        // A prompt or a path is not code.
        assert!(tool_code(&pretty(
            serde_json::json!({"prompt": "review", "file_path": "/a"})
        ))
        .is_empty());
        assert!(tool_code("not json").is_empty());
    }

    #[test]
    fn code_only_finds_code_in_tool_calls_when_answers_have_no_fences() {
        let transcript = Transcript {
            entries: vec![
                Entry::User("run the tests".into(), None),
                Entry::Assistant("Running them now.".into(), None),
                Entry::Tool {
                    name: "Bash".into(),
                    hint: "cargo test".into(),
                    input: "{\n  \"command\": \"cargo test -q\"\n}".into(),
                    result: Some("ok".into()),
                    is_error: false,
                },
                Entry::Assistant("All green.".into(), None),
            ],
            places: vec![None; 4],
        };
        let source = ExportSource::transcript(transcript, "Agent session", "agent", None);
        assert_eq!(
            source.text(&[true], CopyContent::Code),
            "**Bash**\n```bash\ncargo test -q\n```"
        );
    }

    #[test]
    fn code_only_leaves_out_failed_tool_calls_but_keeps_running_ones() {
        let tool = |command: &str, result: Option<&str>, is_error: bool| Entry::Tool {
            name: "Bash".into(),
            hint: command.into(),
            input: format!("{{\"command\": \"{}\"}}", command),
            result: result.map(String::from),
            is_error,
        };
        let transcript = Transcript {
            entries: vec![
                Entry::User("go".into(), None),
                tool("cargo tset", Some("error: no such command"), true),
                tool(
                    "rm -rf build",
                    Some("The user doesn't want to proceed"),
                    true,
                ),
                tool("cargo test", Some("ok"), false),
                tool("cargo build", None, false),
            ],
            places: vec![None; 5],
        };
        let source = ExportSource::transcript(transcript, "Agent session", "agent", None);
        assert_eq!(
            source.text(&[true], CopyContent::Code),
            "**Bash**\n```bash\ncargo test\n```\n\n**Bash**\n```bash\ncargo build\n```"
        );
        // Without the code filter every call still shows up as one line.
        assert!(source
            .text(&[true], CopyContent::Everything)
            .contains("[Bash] cargo tset"));
    }

    #[test]
    fn code_blocks_handles_long_fences_indent_and_open_blocks() {
        assert_eq!(
            code_blocks("````md\n```\ninner\n```\n````\n"),
            vec!["```\ninner\n```"]
        );
        assert_eq!(code_blocks("  ```\n    x\n  y\n  ```"), vec!["  x\ny"]);
        assert_eq!(code_blocks("text\n```sh\nls ü\n"), vec!["ls ü"]);
        assert_eq!(code_blocks("```\n\n```"), Vec::<String>::new());
        assert_eq!(code_blocks("no fences"), Vec::<String>::new());
    }

    #[test]
    fn code_blocks_carry_caption_language_and_a_safe_fence() {
        let pretty = |v: serde_json::Value| serde_json::to_string_pretty(&v).unwrap();
        let block = |name: &str, v: serde_json::Value| {
            tool_blocks(name, &pretty(v))
                .iter()
                .map(CodeBlock::markdown)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            block(
                "Bash",
                serde_json::json!({"command": "ls -a", "description": "List files"})
            ),
            vec!["**Bash** · List files\n```bash\nls -a\n```"]
        );
        assert_eq!(
            block(
                "mcp__plugin_x__ctx_execute",
                serde_json::json!({"language": "shell", "code": "cat a"})
            ),
            vec!["**ctx_execute**\n```bash\ncat a\n```"]
        );
        assert_eq!(
            block(
                "Write",
                serde_json::json!({"file_path": "/tmp/x.py", "content": "print(1)\n"})
            ),
            vec!["**Write** · `/tmp/x.py`\n```python\nprint(1)\n```"]
        );
        // A description keeps its own Markdown; a bad language tag is dropped.
        assert_eq!(
            block(
                "Bash",
                serde_json::json!({"command": "cargo test -q", "description": "Run with `-q`"})
            ),
            vec!["**Bash** · Run with `-q`\n```bash\ncargo test -q\n```"]
        );
        assert_eq!(
            fenced_blocks("~~~ a`b\nx\n~~~")[0].markdown(),
            "```\nx\n```"
        );
        // Code that holds a fence of its own gets a longer one.
        assert_eq!(
            block(
                "Write",
                serde_json::json!({"file_path": "/tmp/r.txt", "content": "```\nx\n```"})
            ),
            vec!["**Write** · `/tmp/r.txt`\n````\n```\nx\n```\n````"]
        );
    }

    #[test]
    fn answers_mode_copies_only_the_answers_with_turn_headings() {
        let source = turns();
        let copied = source.copy_text(&[true, true], CopyContent::Answers);
        assert_eq!(copied.answers, 2);
        assert_eq!(
            copied.text,
            "## fix it\n\nHere:\n```rust\nfn a() {}\n```\nand\n~~~\nb\n~~~\n\n## more\n\nNo code here."
        );
        // One turn needs no heading.
        assert_eq!(
            source.text(&[false, true], CopyContent::Answers),
            "No code here."
        );
    }

    #[test]
    fn answers_mode_takes_the_final_answer_not_the_notes_between_tool_calls() {
        let transcript = Transcript {
            entries: vec![
                Entry::User("check it".into(), None),
                Entry::Assistant("First I look at the file.".into(), None),
                Entry::Tool {
                    name: "Bash".into(),
                    hint: "cat a".into(),
                    input: "{\"command\": \"cat a\"}".into(),
                    result: Some("x".into()),
                    is_error: false,
                },
                Entry::Assistant("**Result:** all fine.".into(), None),
            ],
            places: vec![None; 4],
        };
        let source = ExportSource::transcript(transcript, "Agent session", "agent", None);
        let copied = source.copy_text(&[true], CopyContent::Answers);
        assert_eq!(copied.text, "**Result:** all fine.");
        assert_eq!(copied.answers, 1);
    }

    #[test]
    fn code_mode_counts_where_the_blocks_came_from() {
        let source = turns();
        let copied = source.copy_text(&[true, true], CopyContent::Code);
        assert_eq!((copied.answer_blocks, copied.tool_blocks), (2, 0));
        // Only the first turn has code, so no heading is needed.
        assert!(!copied.text.contains("## "));
    }
}
