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
    command_of, is_bare_glyph, match_command_records, page, shorten_home, split_command_blocks,
    terminal_body, transcript_body, CommandBlock, CommandRecord, Entry, Transcript,
};
use crate::config::DocumentConfig;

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

    /// The chosen sections as plain text for the clipboard: no HTML, no
    /// times, no group headings.
    ///
    /// * Terminal — the lines as they stood in the pane, prompt included.
    /// * Transcript — prompts quoted with `> `, answers as Markdown source,
    ///   tool calls as one line each. With `code_only` only the code: the
    ///   fenced blocks of the agent's answers and the code its tool calls
    ///   carry (see [`tool_code`]), in order, separated by a blank line.
    ///   Failed, rejected and interrupted tool calls are left out.
    ///
    /// Trailing blank lines are dropped; the result may be empty.
    pub fn text(&self, include: &[bool], code_only: bool) -> String {
        let chosen = (0..self.sections.len()).filter(|&i| include.get(i).copied().unwrap_or(false));
        let mut parts: Vec<String> = Vec::new();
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
                parts.push(lines.join("\n"));
            }
            Content::Transcript { entries, ranges } => {
                for i in chosen {
                    for entry in &entries[ranges[i].clone()] {
                        if code_only {
                            match entry {
                                Entry::Assistant(text, _) => parts.extend(code_blocks(text)),
                                // A failed, rejected or interrupted call never
                                // ran as written: its code is not worth copying.
                                // A call without a result yet (still running)
                                // is kept.
                                Entry::Tool {
                                    input,
                                    is_error: false,
                                    ..
                                } => parts.extend(tool_code(input)),
                                _ => {}
                            }
                            continue;
                        }
                        match entry {
                            Entry::User(text, _) => parts.push(
                                text.lines()
                                    .map(|l| format!("> {}", l).trim_end().to_string())
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            ),
                            Entry::Assistant(text, _) => parts.push(text.trim_end().to_string()),
                            Entry::Tool { name, hint, .. } => {
                                parts.push(format!("[{}] {}", name, hint).trim_end().to_string())
                            }
                            Entry::Summary(_) => {
                                parts.push("[Summary of the earlier conversation]".to_string())
                            }
                        }
                    }
                }
            }
        }
        let text = parts
            .into_iter()
            .filter(|p| !p.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        text.trim_end().to_string()
    }
}

/// The code a tool call carries, from its pretty-printed JSON input: the
/// shell command (`command`), script (`code`), written file (`content`),
/// replacement (`new_string`, also inside `edits`) or notebook cell
/// (`new_source`). Most of the code an agent shows in its pane is here, not
/// in fenced blocks of its answers. Prompts, paths and patterns are skipped.
pub fn tool_code(input: &str) -> Vec<String> {
    const FIELDS: [&str; 5] = ["command", "code", "content", "new_string", "new_source"];
    let Ok(value) = serde_json::from_str::<serde_json::Value>(input) else {
        return Vec::new();
    };
    let field = |v: &serde_json::Value, name: &str| -> Option<String> {
        v.get(name)
            .and_then(|s| s.as_str())
            .map(|s| s.trim_end().to_string())
            .filter(|s| !s.trim().is_empty())
    };
    let mut out: Vec<String> = FIELDS.iter().filter_map(|f| field(&value, f)).collect();
    if let Some(edits) = value.get("edits").and_then(|e| e.as_array()) {
        out.extend(edits.iter().filter_map(|e| field(e, "new_string")));
    }
    out
}

/// The contents of the fenced code blocks (```` ``` ```` or `~~~`) in
/// Markdown source, without the fence lines. A block closes at a fence of the
/// same character that is at least as long as the opening one; a block left
/// open runs to the end of the text. The opening fence's indentation (at most
/// three spaces, as in CommonMark) is removed from the block's lines.
pub fn code_blocks(markdown: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    // (fence char, fence length, indent, collected lines)
    let mut open: Option<(char, usize, usize, Vec<&str>)> = None;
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
                    open = Some((c, len, indent, Vec::new()));
                }
            }
            Some((c, len, open_indent, lines)) => {
                let closes = fence.is_some_and(|(fc, flen)| {
                    // `fc` is ASCII, so `flen` chars are `flen` bytes.
                    fc == *c && flen >= *len && rest[flen..].trim().is_empty()
                });
                if closes {
                    blocks.push(lines.join("\n"));
                    open = None;
                } else {
                    let strip = (line.len() - line.trim_start_matches(' ').len()).min(*open_indent);
                    lines.push(&line[strip..]);
                }
            }
        }
    }
    if let Some((_, _, _, lines)) = open {
        blocks.push(lines.join("\n"));
    }
    blocks.retain(|b| !b.trim().is_empty());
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
            source.text(&[true, false, true], false),
            "❯ ls      [ 10:00 ]\na\nb\n❯ pwd\n/srv"
        );
        assert_eq!(source.text(&[false, false, false], false), "");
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
            source.text(&[true, false], false),
            "> fix it\n> please\n\nHere:\n```rust\nfn a() {}\n```\nand\n~~~\nb\n~~~\n\n[Bash] cargo test"
        );
    }

    #[test]
    fn code_only_text_is_the_fenced_blocks_and_the_tool_code() {
        let source = turns();
        assert_eq!(source.text(&[true, true], true), "fn a() {}\n\nb");
        assert_eq!(source.text(&[false, true], true), "");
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
        assert_eq!(source.text(&[true], true), "cargo test -q");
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
        assert_eq!(source.text(&[true], true), "cargo test\n\ncargo build");
        // Without the code filter every call still shows up as one line.
        assert!(source.text(&[true], false).contains("[Bash] cargo tset"));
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
}
