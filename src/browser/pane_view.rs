//! Reader view: the content of a PTY pane as a readable HTML page.
//!
//! Two sources, because the two panes keep their content in different places:
//!
//! * **Terminal pane** — the vt100 buffer (scrollback + screen). The lines are
//!   split into command blocks at detected shell prompts.
//! * **AI pane** — Claude Code draws on the alternate screen, so its pane
//!   buffer holds only what is visible, already wrapped and framed. The
//!   conversation itself is in the session transcript Claude Code writes
//!   (`~/.claude/projects/<project>/<session>.jsonl`), with the answers as
//!   Markdown. That file is rendered instead.
//!
//! Everything shown here is untrusted: shell output and agent messages can
//! contain arbitrary text. Plain text is HTML-escaped, Markdown goes through
//! [`markdown_fragment`] (raw HTML neutralized), and the page carries a
//! Content-Security-Policy that only lets its own nonce-tagged script run and
//! blocks every network load.
//!
//! The session lookup relies on files Claude Code does not document
//! (`~/.claude/sessions/<pid>.json`, the transcript line format). Every step
//! degrades to "not found" instead of failing, and the caller then falls back
//! to the pane's screen text.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::browser::html_escape;
use crate::browser::markdown::{markdown_fragment, markdown_fragment_keep_breaks};
use crate::browser::template::TemplateContext;
use crate::config::DocumentConfig;

/// Tool output longer than this is cut in the page (the transcript keeps
/// everything; a single `cat` of a large file would otherwise dominate it).
const MAX_TOOL_RESULT_CHARS: usize = 20_000;

// ---------------------------------------------------------------------------
// Terminal pane
// ---------------------------------------------------------------------------

/// One shell command with its output, as far as the prompt heuristics can tell.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandBlock {
    /// The prompt line that started the block; `None` for output that precedes
    /// the first detected prompt.
    pub prompt: Option<String>,
    pub output: Vec<String>,
}

/// Split buffer lines into command blocks at detected shell prompts.
///
/// A shell whose prompt the heuristics do not recognise yields a single block
/// without a prompt — still readable, just not split.
pub fn split_command_blocks(lines: &[String]) -> Vec<CommandBlock> {
    let mut blocks: Vec<CommandBlock> = Vec::new();
    for line in lines {
        // A lone theme glyph is the waiting prompt; the shared patterns only
        // know it with a command behind it.
        if is_bare_glyph(line) || crate::filter::is_prompt_line(line) {
            blocks.push(CommandBlock {
                prompt: Some(line.clone()),
                output: Vec::new(),
            });
        } else {
            match blocks.last_mut() {
                Some(block) => block.output.push(line.clone()),
                None => blocks.push(CommandBlock {
                    prompt: None,
                    output: vec![line.clone()],
                }),
            }
        }
    }

    for block in &mut blocks {
        while block.output.last().is_some_and(|l| l.trim().is_empty()) {
            block.output.pop();
        }
        let leading = block
            .output
            .iter()
            .take_while(|l| l.trim().is_empty())
            .count();
        block.output.drain(..leading);
    }
    // The waiting prompt at the very end carries nothing to read, and neither
    // does a lone theme glyph. Any other prompt line without output stays: it
    // may hold a command that printed nothing (`mkdir foo`).
    let last = blocks.len().saturating_sub(1);
    let mut index = 0;
    blocks.retain(|b| {
        let position = index;
        index += 1;
        if !b.output.is_empty() {
            return true;
        }
        match b.prompt.as_deref() {
            Some(p) if command_of(p).is_some() => true,
            Some(p) => position != last && !is_bare_glyph(p),
            None => false,
        }
    });
    blocks
}

/// A line that is nothing but a theme's prompt glyph.
pub(crate) fn is_bare_glyph(line: &str) -> bool {
    matches!(line.trim(), "❯" | "➜" | "→")
}

/// The command typed on a prompt line, for prompts that carry it on the same
/// line behind a glyph (fish/zsh themes: `❯ cargo test`). `None` when the
/// line is a bare prompt or the command cannot be told apart from the prompt.
pub(crate) fn command_of(prompt_line: &str) -> Option<&str> {
    let trimmed = prompt_line.trim();
    let first = trimmed.chars().next()?;
    if !matches!(first, '❯' | '➜' | '→') {
        return None;
    }
    let rest = trimmed[first.len_utf8()..].trim();
    (!rest.is_empty()).then_some(rest)
}

/// What the pane noted when Enter was pressed: the cursor row (the prompt line
/// with the command), the time, and the shell's working directory if it
/// could be read.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandRecord {
    pub line: String,
    /// Unix seconds.
    pub at: i64,
    pub cwd: Option<PathBuf>,
}

/// Assign the recorded commands to the blocks; the result holds an index
/// into `records` per block.
///
/// The record holds the cursor row as it was when Enter was pressed, so it
/// can be longer than the prompt line the shell left in the buffer (fish's
/// autosuggestion, for one). Matching runs from the newest block backwards
/// and never reuses a record, so repeated commands (`ls`, `ls`) get their own
/// times in order. A lone theme glyph carries nothing to tell commands apart
/// and is never matched; neither is a block without a prompt.
pub(crate) fn match_command_records(
    blocks: &[CommandBlock],
    records: &[CommandRecord],
) -> Vec<Option<usize>> {
    let mut matched = vec![None; blocks.len()];
    let mut remaining = records.len();
    for (index, block) in blocks.iter().enumerate().rev() {
        let Some(prompt) = block.prompt.as_deref().map(str::trim) else {
            continue;
        };
        if prompt.is_empty() || is_bare_glyph(prompt) {
            continue;
        }
        if let Some(found) = records[..remaining]
            .iter()
            .rposition(|r| r.line.trim().starts_with(prompt))
        {
            matched[index] = Some(found);
            remaining = found;
        }
    }
    matched
}

/// HTML of terminal command blocks, each with its start time if known.
pub(crate) fn terminal_body<'a>(
    blocks: impl IntoIterator<Item = (&'a CommandBlock, Option<i64>)>,
) -> String {
    let mut body = String::new();
    for (block, at) in blocks {
        body.push_str("<section class=\"block\">\n");
        if let Some(at) = at {
            body.push_str(&format!("<div class=\"stamp\">{}</div>\n", time_html(at)));
        }
        if let Some(prompt) = &block.prompt {
            // `data-copy` on the <pre> overrides what its copy button takes:
            // the command alone, without the prompt glyph.
            let copy_attr = command_of(prompt)
                .map(|cmd| format!(" data-copy=\"{}\"", html_escape(cmd)))
                .unwrap_or_default();
            body.push_str(&format!(
                "<pre class=\"cmd\"{}>{}</pre>\n",
                copy_attr,
                html_escape(prompt.trim_end())
            ));
        }
        if !block.output.is_empty() {
            body.push_str(&format!(
                "<pre class=\"out\">{}</pre>\n",
                html_escape(&block.output.join("\n"))
            ));
        }
        body.push_str("</section>\n");
    }
    body
}

/// Render terminal lines as a reader page, everything in it. `note` is shown
/// as a banner above the content (used when this is the fallback for an
/// agent pane). `records` are the commands the pane noted
/// (`PseudoTerminal::command_records`); a block whose prompt line matches one
/// shows its time.
pub fn terminal_page(
    lines: &[String],
    records: &[CommandRecord],
    doc: &DocumentConfig,
    title: &str,
    note: Option<&str>,
) -> String {
    let blocks = split_command_blocks(lines);
    let matched = match_command_records(&blocks, records);
    let mut body = terminal_body(
        blocks
            .iter()
            .zip(&matched)
            .map(|(b, m)| (b, m.map(|i| records[i].at))),
    );
    if blocks.is_empty() {
        body.push_str("<p class=\"note\">The pane is empty.</p>\n");
    }
    let meta = format!("{} lines · {} blocks", lines.len(), blocks.len());
    page(doc, title, &meta, note, &body)
}

// ---------------------------------------------------------------------------
// Claude Code transcript
// ---------------------------------------------------------------------------

/// One readable element of an agent conversation.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    /// Something the user typed, with the time it was sent (Unix seconds,
    /// `None` when the transcript line carries no readable timestamp).
    /// Starts a new turn.
    User(String, Option<i64>),
    /// Agent answer, Markdown source, with the time it was written.
    Assistant(String, Option<i64>),
    /// A tool call with its result, shown collapsed.
    Tool {
        name: String,
        /// Short hint for the collapsed line (command, file path, …).
        hint: String,
        /// Pretty-printed input.
        input: String,
        result: Option<String>,
        is_error: bool,
    },
    /// Conversation summary left behind by a compaction, shown collapsed.
    Summary(String),
}

/// Parse a Claude Code session transcript (JSONL) into readable entries.
///
/// Unknown line types, sub-agent side chains, injected meta messages and
/// thinking blocks are skipped; lines that do not parse are ignored, since the
/// format is not a documented interface.
pub fn parse_transcript(reader: impl BufRead) -> Vec<Entry> {
    parse_transcript_with_places(reader).entries
}

/// A parsed transcript: the entries, and for each entry where the session was
/// working when it was written (see [`place_label`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Transcript {
    pub entries: Vec<Entry>,
    pub places: Vec<Option<String>>,
}

/// "Where" a transcript line was written: its working directory (home shown
/// as `~`) and git branch, e.g. `~/gitbase/ai-workbench · main`.
fn place_label(value: &serde_json::Value) -> Option<String> {
    let cwd = value
        .get("cwd")
        .and_then(|c| c.as_str())
        .filter(|c| !c.is_empty())?;
    let mut label = shorten_home(Path::new(cwd));
    if let Some(branch) = value
        .get("gitBranch")
        .and_then(|b| b.as_str())
        .filter(|b| !b.is_empty() && *b != "HEAD")
    {
        label.push_str(" · ");
        label.push_str(branch);
    }
    Some(label)
}

/// A path with the home directory written as `~`.
pub(crate) fn shorten_home(path: &Path) -> String {
    if let Some(home) = dirs::home_dir() {
        if let Ok(rest) = path.strip_prefix(&home) {
            return if rest.as_os_str().is_empty() {
                "~".to_string()
            } else {
                format!("~/{}", rest.display())
            };
        }
    }
    path.display().to_string()
}

/// [`parse_transcript`], keeping where each entry was written.
pub fn parse_transcript_with_places(reader: impl BufRead) -> Transcript {
    let mut entries: Vec<Entry> = Vec::new();
    let mut places: Vec<Option<String>> = Vec::new();
    // tool_use id → index of its `Entry::Tool`, to attach the result later.
    let mut tools: HashMap<String, usize> = HashMap::new();

    // Bytes, not `lines()`: one line with invalid UTF-8 must not end the
    // transcript. A real read error does end it — what was read is shown.
    for raw in reader.split(b'\n').map_while(Result::ok) {
        let line = String::from_utf8_lossy(&raw);
        // Cheap pre-filter: most lines are bookkeeping records, some of them
        // very large.
        if !line.contains("\"user\"") && !line.contains("\"assistant\"") {
            continue;
        }
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        let kind = value.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if kind != "user" && kind != "assistant" {
            continue;
        }
        if value.get("isSidechain").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }
        let is_meta = value.get("isMeta").and_then(|v| v.as_bool()) == Some(true);
        let is_summary = value.get("isCompactSummary").and_then(|v| v.as_bool()) == Some(true);
        let at = value
            .get("timestamp")
            .and_then(|t| t.as_str())
            .and_then(parse_iso8601);
        let place = place_label(&value);
        let Some(content) = value.get("message").and_then(|m| m.get("content")) else {
            continue;
        };

        // A plain string is a single text block.
        let single;
        let blocks: &[serde_json::Value] = match content {
            serde_json::Value::Array(items) => items,
            serde_json::Value::String(text) => {
                single = [serde_json::json!({"type": "text", "text": text})];
                &single
            }
            _ => continue,
        };

        for block in blocks {
            match block.get("type").and_then(|t| t.as_str()).unwrap_or("") {
                "text" => {
                    let text = block.get("text").and_then(|t| t.as_str()).unwrap_or("");
                    if kind == "assistant" {
                        if !text.trim().is_empty() {
                            entries.push(Entry::Assistant(text.to_string(), at));
                        }
                    } else if is_summary {
                        entries.push(Entry::Summary(text.to_string()));
                    } else if !is_meta {
                        if let Some(clean) = clean_user_text(text) {
                            entries.push(Entry::User(clean, at));
                        }
                    }
                }
                "tool_use" if kind == "assistant" => {
                    let name = block
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("tool")
                        .to_string();
                    let input = block.get("input").cloned().unwrap_or_default();
                    if let Some(id) = block.get("id").and_then(|i| i.as_str()) {
                        tools.insert(id.to_string(), entries.len());
                    }
                    entries.push(Entry::Tool {
                        name,
                        hint: tool_hint(&input),
                        input: serde_json::to_string_pretty(&input).unwrap_or_default(),
                        result: None,
                        is_error: false,
                    });
                }
                "tool_result" if kind == "user" => {
                    let id = block
                        .get("tool_use_id")
                        .and_then(|i| i.as_str())
                        .unwrap_or("");
                    let failed = block.get("is_error").and_then(|e| e.as_bool()) == Some(true);
                    if let Some(Entry::Tool {
                        result, is_error, ..
                    }) = tools.get(id).and_then(|&idx| entries.get_mut(idx))
                    {
                        *result = Some(tool_result_text(block.get("content")));
                        *is_error = failed;
                    }
                }
                _ => {}
            }
        }
        places.resize(entries.len(), place);
    }
    Transcript { entries, places }
}

/// Turn the raw text of a user message into what the user actually typed.
/// Returns `None` for records that are not user input at all.
fn clean_user_text(text: &str) -> Option<String> {
    let text = strip_tag_blocks(text, "system-reminder");
    let trimmed = text.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("<local-command-")
        || trimmed.starts_with("<bash-stdout>")
        || trimmed.starts_with("<bash-stderr>")
    {
        return None;
    }
    // Slash commands are recorded as tags: show them the way they were typed.
    // Only a message that *starts* with the wrapper is one — the same tags
    // quoted inside a prompt are the user's own text.
    let is_command =
        trimmed.starts_with("<command-message>") || trimmed.starts_with("<command-name>");
    if let Some(name) = tag_content(trimmed, "command-name").filter(|_| is_command) {
        let args = tag_content(trimmed, "command-args").unwrap_or("").trim();
        return Some(if args.is_empty() {
            name.trim().to_string()
        } else {
            format!("{} {}", name.trim(), args)
        });
    }
    let is_bash = trimmed.starts_with("<bash-input>");
    if let Some(input) = tag_content(trimmed, "bash-input").filter(|_| is_bash) {
        return Some(format!("! {}", input.trim()));
    }
    Some(trimmed.to_string())
}

/// Text between `<tag>` and `</tag>` (first occurrence).
fn tag_content<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    Some(&text[start..end])
}

/// Remove every closed `<tag>…</tag>` block. An opening tag without its
/// closing tag is ordinary text and stays.
fn strip_tag_blocks(text: &str, tag: &str) -> String {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(&open) {
        let Some(end) = rest[start..].find(&close) else {
            break;
        };
        out.push_str(&rest[..start]);
        rest = &rest[start + end + close.len()..];
    }
    out.push_str(rest);
    out
}

/// One-line hint for a collapsed tool call, taken from its most telling input.
fn tool_hint(input: &serde_json::Value) -> String {
    const KEYS: [&str; 8] = [
        "command",
        "file_path",
        "path",
        "pattern",
        "url",
        "query",
        "description",
        "prompt",
    ];
    let hint = KEYS
        .iter()
        .find_map(|k| input.get(*k).and_then(|v| v.as_str()))
        .unwrap_or("");
    let first_line = hint.lines().next().unwrap_or("");
    truncate_chars(first_line, 100)
}

/// A tool result is either a string or a list of content blocks.
fn tool_result_text(content: Option<&serde_json::Value>) -> String {
    let text = match content {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .map(
                |item| match item.get("type").and_then(|t| t.as_str()).unwrap_or("") {
                    "text" => item
                        .get("text")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string(),
                    other => format!("[{}]", other),
                },
            )
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    };
    if text.chars().count() > MAX_TOOL_RESULT_CHARS {
        format!(
            "{}\n[cut after {} characters]",
            truncate_chars(&text, MAX_TOOL_RESULT_CHARS),
            MAX_TOOL_RESULT_CHARS
        )
    } else {
        text
    }
}

/// First `max` characters of `text`, with an ellipsis when something was cut.
/// Counts characters, never bytes, so a multi-byte character is never split.
fn truncate_chars(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((idx, _)) => format!("{}…", &text[..idx]),
        None => text.to_string(),
    }
}

/// Parse an RFC 3339 timestamp as Claude Code writes it
/// (`2026-12-04T08:54:48.975Z`, also with a `±HH:MM` offset) into Unix
/// seconds. Anything else yields `None` — the format is not a documented
/// interface, and a missing time only hides the stamp.
pub(crate) fn parse_iso8601(text: &str) -> Option<i64> {
    let text = text.trim();
    let num = |range: std::ops::Range<usize>| -> Option<i64> {
        let part = text.get(range)?;
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let bytes = text.as_bytes();
    if bytes.len() < 19
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    if !matches!(bytes[10], b'T' | b't' | b' ') {
        return None;
    }
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hour, minute, second) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    // Skip fractional seconds, then read the zone.
    let mut rest = &text[19..];
    if let Some(frac) = rest.strip_prefix('.') {
        let digits = frac.bytes().take_while(|b| b.is_ascii_digit()).count();
        rest = &frac[digits..];
    }
    let offset = match rest {
        "Z" | "z" => 0,
        zone if zone.len() == 6 && (zone.starts_with('+') || zone.starts_with('-')) => {
            let z = zone.as_bytes();
            if z[3] != b':' {
                return None;
            }
            let h: i64 = zone.get(1..3)?.parse().ok()?;
            let m: i64 = zone.get(4..6)?.parse().ok()?;
            let total = h * 3600 + m * 60;
            if z[0] == b'-' {
                -total
            } else {
                total
            }
        }
        _ => return None,
    };
    // Days since the epoch for a proleptic Gregorian date (Howard Hinnant's
    // days_from_civil).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second - offset)
}

/// Unix seconds as local time, `dd.mm.yyyy HH:MM:SS` — the date form the
/// rest of the exports use.
#[cfg(unix)]
pub(crate) fn format_local_time(secs: i64) -> String {
    let time_t = secs as libc::time_t;
    // SAFETY: `tm` is plain data; `localtime_r` only writes into it.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&time_t, &mut tm).is_null() };
    if !ok {
        return String::new();
    }
    format!(
        "{:02}.{:02}.{:04} {:02}:{:02}:{:02}",
        tm.tm_mday,
        tm.tm_mon + 1,
        tm.tm_year + 1900,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

/// Windows has no `localtime_r`; the release builds still compile there,
/// so the time is shown in UTC (`dd.mm.yyyy HH:MM:SS UTC`).
#[cfg(not(unix))]
pub(crate) fn format_local_time(secs: i64) -> String {
    let iso = format_utc_iso(secs); // yyyy-mm-ddTHH:MM:SSZ
    format!(
        "{}.{}.{} {} UTC",
        &iso[8..10],
        &iso[5..7],
        &iso[0..4],
        &iso[11..19]
    )
}

/// A `<time>` element for Unix seconds: local time as text, UTC as the
/// machine-readable value.
pub(crate) fn time_html(secs: i64) -> String {
    let local = format_local_time(secs);
    if local.is_empty() {
        return String::new();
    }
    format!(
        "<time datetime=\"{}\">{}</time>",
        format_utc_iso(secs),
        html_escape(&local)
    )
}

/// ` · <time>` behind a role label, or nothing without a time.
fn stamp_html(at: Option<i64>) -> String {
    match at.map(time_html) {
        Some(t) if !t.is_empty() => format!(" <span class=\"stamp\">· {}</span>", t),
        _ => String::new(),
    }
}

/// Unix seconds as `YYYY-MM-DDTHH:MM:SSZ` (civil_from_days, the inverse of the
/// computation in [`parse_iso8601`]).
fn format_utc_iso(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year,
        month,
        day,
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Render transcript entries as a reader page.
pub fn transcript_page(
    entries: &[Entry],
    doc: &DocumentConfig,
    title: &str,
    note: Option<&str>,
) -> String {
    let mut body = transcript_body(entries);
    if entries.is_empty() {
        body.push_str("<p class=\"note\">The session has no messages yet.</p>\n");
    }
    let turns = entries
        .iter()
        .filter(|e| matches!(e, Entry::User(..)))
        .count();
    let tool_count = entries
        .iter()
        .filter(|e| matches!(e, Entry::Tool { .. }))
        .count();
    let meta = format!("{} turns · {} tool calls (collapsed)", turns, tool_count);
    page(doc, title, &meta, note, &body)
}

/// HTML of transcript entries.
pub(crate) fn transcript_body(entries: &[Entry]) -> String {
    let mut body = String::new();
    for entry in entries {
        match entry {
            Entry::User(text, at) => {
                body.push_str(&format!(
                    "<section class=\"msg user\"><div class=\"role\"><span>You{}</span>\
                     <button type=\"button\" class=\"copy-btn inline\" data-copy=\"{}\">Copy</button>\
                     </div>\n{}</section>\n",
                    stamp_html(*at),
                    html_escape(text),
                    // Prompts are written with Markdown too; line breaks
                    // stay as typed.
                    markdown_fragment_keep_breaks(text)
                ));
            }
            Entry::Assistant(markdown, at) => {
                // The button copies the Markdown source, not the rendering.
                body.push_str(&format!(
                    "<section class=\"msg agent\"><div class=\"role\"><span>Agent{}</span>\
                     <button type=\"button\" class=\"copy-btn inline\" data-copy=\"{}\">Copy Markdown</button>\
                     </div>\n{}</section>\n",
                    stamp_html(*at),
                    html_escape(markdown),
                    markdown_fragment(markdown)
                ));
            }
            Entry::Tool {
                name,
                hint,
                input,
                result,
                is_error,
            } => {
                body.push_str(&format!(
                    "<details class=\"tool{}\"><summary><span class=\"tool-name\">{}</span> \
                     <span class=\"tool-hint\">{}</span></summary>\n\
                     <div class=\"label\">Input</div><pre>{}</pre>\n",
                    if *is_error { " failed" } else { "" },
                    html_escape(name),
                    html_escape(hint),
                    html_escape(input)
                ));
                if let Some(result) = result {
                    body.push_str(&format!(
                        "<div class=\"label\">{}</div><pre>{}</pre>\n",
                        if *is_error { "Error" } else { "Result" },
                        html_escape(result)
                    ));
                }
                body.push_str("</details>\n");
            }
            Entry::Summary(text) => {
                body.push_str(&format!(
                    "<details class=\"tool\"><summary><span class=\"tool-name\">Summary</span> \
                     <span class=\"tool-hint\">earlier conversation, compacted</span></summary>\n{}</details>\n",
                    markdown_fragment(text)
                ));
            }
        }
    }
    body
}

// ---------------------------------------------------------------------------
// Session lookup
// ---------------------------------------------------------------------------

/// How sure the lookup is that the transcript belongs to the pane.
#[derive(Debug, Clone, PartialEq)]
pub enum TranscriptMatch {
    /// Found through the session record of the pane's own process.
    Exact(PathBuf),
    /// The pane's session is known but has not written a transcript yet
    /// (nothing was sent so far).
    NotStarted,
    /// Newest transcript of the project directory. Wrong when a second
    /// Claude Code session runs in the same directory.
    NewestInProject(PathBuf),
}

impl TranscriptMatch {
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Exact(p) | Self::NewestInProject(p) => Some(p),
            Self::NotStarted => None,
        }
    }
}

/// Claude Code's configuration directory (`CLAUDE_CONFIG_DIR` or `~/.claude`).
pub fn claude_home() -> Option<PathBuf> {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
        _ => dirs::home_dir().map(|h| h.join(".claude")),
    }
}

/// Find the transcript of the Claude Code session running in the AI pane.
///
/// 1. `sessions/<pid>.json` of the pane's process names the session id — exact,
///    and it follows `/clear` and `/resume` because Claude Code keeps that
///    record current.
/// 2. Otherwise (the configured command is a wrapper, so the PID is not Claude
///    Code's) the newest transcript of the launch directory's project.
pub fn find_claude_transcript(
    claude_home: &Path,
    child_pid: Option<u32>,
    launch_cwd: &Path,
) -> Option<TranscriptMatch> {
    let projects = claude_home.join("projects");

    if let Some(pid) = child_pid {
        let record = claude_home.join("sessions").join(format!("{}.json", pid));
        if let Some((session_id, cwd)) = read_session_record(&record) {
            let file_name = format!("{}.jsonl", session_id);
            let direct = cwd
                .map(|c| projects.join(project_slug(&c)).join(&file_name))
                .filter(|p| p.is_file());
            let found = direct.or_else(|| {
                // The slug rule is Claude Code's own; if it ever changes, the
                // session id still identifies the file.
                std::fs::read_dir(&projects)
                    .ok()?
                    .flatten()
                    .map(|dir| dir.path().join(&file_name))
                    .find(|p| p.is_file())
            });
            // Known session without a file: showing another session of the
            // project instead would be wrong.
            return Some(match found {
                Some(path) => TranscriptMatch::Exact(path),
                None => TranscriptMatch::NotStarted,
            });
        }
    }

    let mut candidates = vec![launch_cwd.to_path_buf()];
    if let Ok(canonical) = launch_cwd.canonicalize() {
        if canonical != launch_cwd {
            candidates.push(canonical);
        }
    }
    candidates
        .iter()
        .filter_map(|cwd| newest_transcript(&projects.join(project_slug(cwd))))
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, path)| TranscriptMatch::NewestInProject(path))
}

/// Session id and working directory from a `sessions/<pid>.json` record.
/// The id becomes part of a file name, so anything but a UUID-shaped value is
/// rejected.
fn read_session_record(path: &Path) -> Option<(String, Option<PathBuf>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let id = value.get("sessionId")?.as_str()?;
    let well_formed =
        !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if !well_formed {
        return None;
    }
    let cwd = value.get("cwd").and_then(|c| c.as_str()).map(PathBuf::from);
    Some((id.to_string(), cwd))
}

/// Claude Code's project directory name for a working directory: every
/// character that is not an ASCII letter or digit becomes `-`.
pub(crate) fn project_slug(cwd: &Path) -> String {
    cwd.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Most recently modified `*.jsonl` directly inside `dir`.
fn newest_transcript(dir: &Path) -> Option<(std::time::SystemTime, PathBuf)> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .filter_map(|path| {
            let modified = path.metadata().ok()?.modified().ok()?;
            Some((modified, path))
        })
        .max_by_key(|(modified, _)| *modified)
}

/// Read and parse a transcript file.
pub fn load_transcript(path: &Path) -> std::io::Result<Transcript> {
    let file = std::fs::File::open(path)?;
    Ok(parse_transcript_with_places(BufReader::new(file)))
}

// ---------------------------------------------------------------------------
// Page frame
// ---------------------------------------------------------------------------

/// Unpredictable token for the script nonce. The page content exists before
/// the nonce is drawn, so nothing inside it can carry a matching one.
fn script_nonce() -> String {
    use std::hash::{BuildHasher, Hasher};
    let a = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let b = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    format!("{:016x}{:016x}", a, b)
}

/// Copy buttons: one per `<pre>` (its text, or its `data-copy` value), plus
/// the ready-made `button[data-copy]` elements. `navigator.clipboard` needs a
/// secure context, which not every browser grants a `file://` page, hence the
/// `execCommand` fallback.
const COPY_SCRIPT: &str = r#"
(function () {
  function fallbackCopy(text) {
    var area = document.createElement('textarea');
    area.value = text;
    area.style.position = 'fixed';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.select();
    var ok = false;
    try { ok = document.execCommand('copy'); } catch (e) { ok = false; }
    document.body.removeChild(area);
    return ok;
  }
  function flash(button, ok) {
    var label = button.getAttribute('data-label');
    button.textContent = ok ? 'Copied' : 'Copy failed';
    setTimeout(function () { button.textContent = label; }, 1500);
  }
  function copy(text, button) {
    if (navigator.clipboard && window.isSecureContext) {
      navigator.clipboard.writeText(text).then(
        function () { flash(button, true); },
        function () { flash(button, fallbackCopy(text)); }
      );
    } else {
      flash(button, fallbackCopy(text));
    }
  }
  function wire(button, getText) {
    button.setAttribute('data-label', button.textContent);
    button.addEventListener('click', function (event) {
      event.preventDefault();
      copy(getText(), button);
    });
  }
  document.querySelectorAll('pre').forEach(function (pre) {
    var wrap = document.createElement('div');
    wrap.className = 'copy-wrap';
    pre.parentNode.insertBefore(wrap, pre);
    wrap.appendChild(pre);
    var button = document.createElement('button');
    button.type = 'button';
    button.className = 'copy-btn';
    button.textContent = 'Copy';
    wrap.appendChild(button);
    wire(button, function () {
      return pre.hasAttribute('data-copy') ? pre.getAttribute('data-copy') : pre.textContent;
    });
  });
  document.querySelectorAll('button[data-copy]').forEach(function (button) {
    wire(button, function () { return button.getAttribute('data-copy'); });
  });
  var root = document.documentElement;
  var sizeLabel = document.getElementById('font-size');
  function currentSize() {
    return Math.round(parseFloat(getComputedStyle(document.body).fontSize));
  }
  function showSize() { if (sizeLabel) { sizeLabel.textContent = currentSize() + 'px'; } }
  function resize(step) {
    var next = Math.min(32, Math.max(10, currentSize() + step));
    root.style.setProperty('--reader-size', next + 'px');
    showSize();
  }
  var down = document.getElementById('font-down');
  var up = document.getElementById('font-up');
  if (down && up) {
    down.addEventListener('click', function () { resize(-1); });
    up.addEventListener('click', function () { resize(1); });
    showSize();
  }
  var theme = document.getElementById('theme');
  if (theme) {
    theme.value = root.getAttribute('data-theme');
    theme.addEventListener('change', function () { root.setAttribute('data-theme', theme.value); });
  }
  var toggle = document.getElementById('toggle-tools');
  if (toggle) {
    var open = false;
    toggle.addEventListener('click', function () {
      open = !open;
      document.querySelectorAll('details.tool').forEach(function (d) { d.open = open; });
      toggle.textContent = open ? 'Collapse all' : 'Expand all';
    });
  }
})();
"#;

/// Colour sets of the reader themes, as CSS custom properties.
const LIGHT_VARS: &str = "--bg:#ffffff; --fg:#1f2328; --muted:#656d76; --code-bg:#f3f4f6; --code-fg:#1f2328; \
    --border:#d0d7de; --alt-bg:#f6f8fa; --head-bg:#eaeef2; --link:#0969da; --user-bg:#e8f0fc; --user-bar:#3c78d8; \
    --agent-bar:#9aa0a6; --btn-bg:#ffffff; --note-bg:#fff4cc;";
const DARK_VARS: &str = "--bg:#1e1e1e; --fg:#d7d7d7; --muted:#9a9a9a; --code-bg:#2b2b2b; --code-fg:#e8e8e8; \
    --border:#4a4a4a; --alt-bg:#262626; --head-bg:#333333; --link:#6db3f2; --user-bg:#243247; --user-bar:#5a94e6; \
    --agent-bar:#6f6f6f; --btn-bg:#3a3a3a; --note-bg:#4a3f14;";
const SEPIA_VARS: &str = "--bg:#f6efdf; --fg:#3f3323; --muted:#7c6d58; --code-bg:#ebe1cb; --code-fg:#35291a; \
    --border:#d3c5a5; --alt-bg:#f0e7d3; --head-bg:#e6dabf; --link:#8a4b12; --user-bg:#eadfc6; --user-bar:#b07a2a; \
    --agent-bar:#b3a488; --btn-bg:#fbf6ea; --note-bg:#f1dfa6;";

/// Styles of the reader view. They come after the shared document CSS and
/// replace its colours and sizes: colours through the theme variables, sizes
/// relative to `--reader-size`, so the whole page follows one setting (the
/// document sizes are absolute print sizes).
const READER_CSS: &str = r#"
        /* Side margins half of what `max-width: 980px` + `padding: 2rem` left at
           every window width: (window - 980px) / 4 + 1rem on each side. */
        body { max-width: none; margin: 0;
               padding: 2rem calc(max(0px, (100vw - 980px) / 4) + 1rem);
               font-size: var(--reader-size); background: var(--bg); color: var(--fg); }
        h1 { font-size: 1.6em; } h2 { font-size: 1.35em; } h3 { font-size: 1.15em; } h4 { font-size: 1em; }
        h1, h2 { border-bottom-color: var(--border); }
        code, pre { background-color: var(--code-bg); color: var(--code-fg); }
        code { font-size: 0.9em; }
        pre { font-size: 0.9em; white-space: pre; margin: 0; }
        pre code { font-size: 1em; }
        table { font-size: 0.95em; }
        th, td { border-color: var(--border); }
        th { background-color: var(--head-bg); color: var(--fg); }
        tr:nth-child(even) td { background-color: var(--alt-bg); }
        blockquote { border-left-color: var(--border); color: var(--muted); background-color: var(--alt-bg); }
        a { color: var(--link); }
        .footer { border-top-color: var(--border); color: var(--muted); font-size: 0.8em; }
        .page-head { margin-bottom: 1.5em; }
        .page-head h1 { margin-top: 0; }
        .meta { color: var(--muted); font-size: 0.85em; }
        .toolbar { display: flex; flex-wrap: wrap; gap: 0.5em; align-items: center; margin: 0.8em 0; font-size: 0.85em; }
        .toolbar .sep { flex: 1; }
        #font-size { color: var(--muted); min-width: 3em; text-align: center; }
        .note { border-left: 4px solid #d9a400; padding: 0.5em 1em; background: var(--note-bg); }
        .msg { margin: 1.2em 0; padding: 0.2em 1em 0.6em; border-radius: 6px; }
        .msg.user { background: var(--user-bg); border-left: 4px solid var(--user-bar); }
        .msg.agent { border-left: 4px solid var(--agent-bar); }
        .msg p, .msg li { overflow-wrap: anywhere; }
        .role { font-size: 0.75em; font-weight: bold; text-transform: uppercase; letter-spacing: 0.05em;
                color: var(--muted); margin: 0.6em 0 0.2em; display: flex; justify-content: space-between; align-items: center; }
        pre.cmd { font-weight: bold; border-radius: 5px 5px 0 0; padding: 0.6em 1em; border-bottom: 1px solid var(--border); }
        .block { margin: 1.2em 0; }
        .block .copy-wrap + .copy-wrap pre { border-radius: 0 0 5px 5px; }
        .copy-wrap { position: relative; margin: 0.6em 0; }
        .block .copy-wrap { margin: 0; }
        .copy-btn { position: absolute; top: 6px; right: 6px; font: inherit; font-size: 0.75em; padding: 2px 8px;
                    border: 1px solid var(--border); border-radius: 4px; background: var(--btn-bg);
                    color: var(--fg); cursor: pointer; opacity: 0.3; transition: opacity 0.15s; }
        .copy-wrap:hover .copy-btn, .copy-btn:focus { opacity: 1; }
        .copy-btn.inline, .copy-btn.bar { position: static; opacity: 0.75; text-transform: none; letter-spacing: 0; font-weight: normal; }
        .copy-btn.bar { font-size: 1em; }
        .copy-btn.inline:hover, .copy-btn.bar:hover { opacity: 1; }
        details.tool { margin: 0.4em 0 0.4em 1em; padding: 0.3em 0.8em; border: 1px solid var(--border);
                       border-radius: 5px; font-size: 0.9em; }
        details.tool.failed { border-color: #c0392b; }
        details.tool summary { cursor: pointer; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
        .tool-name { font-weight: bold; }
        .tool-hint { color: var(--muted); font-family: monospace; }
        h2.group { font-size: 1.05em; color: var(--muted); margin-top: 2em; }
        .stamp { color: var(--muted); font-weight: normal; letter-spacing: 0; text-transform: none; }
        .block > .stamp { font-size: 0.75em; margin-bottom: 0.2em; }
        .label { font-size: 0.75em; font-weight: bold; color: var(--muted); margin-top: 0.6em; }
"#;

/// Assemble the page. `body` is finished HTML; the other texts are escaped
/// here. Built by concatenation, not placeholder replacement, so pane content
/// that happens to contain a placeholder cannot be expanded.
pub(crate) fn page(
    doc: &DocumentConfig,
    title: &str,
    meta: &str,
    note: Option<&str>,
    body: &str,
) -> String {
    page_with(doc, title, meta, note, body, &PageExtras::default())
}

/// What a page needs beyond the reader frame.
#[derive(Debug, Default)]
pub(crate) struct PageExtras<'a> {
    /// CSS added after the reader styles (trusted, built by the caller).
    pub css: &'a str,
    /// Let `<img>` load local files, data URLs and web images — file
    /// previews show the pictures a Markdown file references. Pane content
    /// never gets this.
    pub images: bool,
    /// Leave out the page heading (the title stays in the tab), for content
    /// that has its own.
    pub no_heading: bool,
}

/// [`page`] with extra CSS and, for file previews, images. This is the one
/// frame for every browser page the workbench opens (reader view and `o`), so
/// theme, text size, margins and toolbar look the same everywhere.
pub(crate) fn page_with(
    doc: &DocumentConfig,
    title: &str,
    meta: &str,
    note: Option<&str>,
    body: &str,
    extras: &PageExtras,
) -> String {
    let ctx = TemplateContext::new(doc);
    let nonce = script_nonce();
    let title = html_escape(title);
    // Both values are validated by `ReaderConfig`, not taken as typed.
    let theme = doc.reader.theme_name();
    let font_size = doc.reader.css_font_size();

    let mut html = String::with_capacity(body.len() + 16 * 1024);
    html.push_str(&format!(
        "<!DOCTYPE html>\n<html lang=\"en\" data-theme=\"{}\" style=\"--reader-size: {}\">\n<head>\n<meta charset=\"UTF-8\">\n",
        theme, font_size
    ));
    let img_src = if extras.images {
        " img-src file: data: https: http:;"
    } else {
        ""
    };
    html.push_str(&format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';{} \
         style-src 'unsafe-inline'; script-src 'nonce-{}'\">\n",
        img_src, nonce
    ));
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n");
    html.push_str(&format!("<title>{}</title>\n<style>\n", title));
    html.push_str(":root { color-scheme: light dark; }\n");
    // No `dark_mode_css()`: the themes below own every colour.
    for css in [
        ctx.base_body_css(),
        ctx.typography_css(),
        ctx.code_css(),
        ctx.blockquote_css(),
        ctx.table_css(),
        ctx.link_css(),
        "ul, ol { padding-left: 2em; }\nli { margin: 0.25em 0; }".to_string(),
        ctx.footer_css(),
    ] {
        html.push_str(&css);
        html.push('\n');
    }
    // A bare <pre> (terminal text, tool output) has no <code> child to take
    // the configured code font from.
    html.push_str(&format!("pre {{ font-family: {}; }}\n", doc.fonts.code));
    html.push_str(&format!("html {{ {} }}\n", LIGHT_VARS));
    html.push_str(&format!(
        "@media (prefers-color-scheme: dark) {{ html[data-theme=\"auto\"] {{ {} }} }}\n",
        DARK_VARS
    ));
    html.push_str(&format!("html[data-theme=\"dark\"] {{ {} }}\n", DARK_VARS));
    html.push_str(&format!(
        "html[data-theme=\"sepia\"] {{ {} }}\n",
        SEPIA_VARS
    ));
    html.push_str(READER_CSS);
    html.push_str(extras.css);
    html.push_str("</style>\n</head>\n<body>\n<div class=\"page-head\">\n");
    if !extras.no_heading {
        html.push_str(&format!("<h1>{}</h1>\n", title));
    }
    html.push_str(&format!(
        "<div class=\"meta\">{} · {}</div>\n",
        html_escape(meta),
        html_escape(&crate::browser::pdf_export::date_now_dmy())
    ));
    // Text size and theme can be changed on the page for this view; the
    // starting values come from the settings.
    html.push_str(
        "<div class=\"toolbar\">\
         <button type=\"button\" class=\"copy-btn bar\" id=\"font-down\" title=\"Smaller text\">A−</button>\
         <span id=\"font-size\"></span>\
         <button type=\"button\" class=\"copy-btn bar\" id=\"font-up\" title=\"Larger text\">A+</button>\
         <select class=\"copy-btn bar\" id=\"theme\" title=\"Theme\">",
    );
    for name in crate::config::ReaderConfig::THEMES {
        let mut label = name.to_string();
        if let Some(first) = label.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        html.push_str(&format!("<option value=\"{}\">{}</option>", name, label));
    }
    html.push_str("</select><span class=\"sep\"></span>");
    if body.contains("<details class=\"tool") {
        html.push_str(
            "<button type=\"button\" class=\"copy-btn bar\" id=\"toggle-tools\">Expand all</button>",
        );
    }
    html.push_str("</div>\n");
    if let Some(note) = note {
        html.push_str(&format!("<p class=\"note\">{}</p>\n", html_escape(note)));
    }
    html.push_str("</div>\n");
    html.push_str(body);
    html.push_str(&format!(
        "<div class=\"footer\">{}</div>\n",
        ctx.footer_text()
    ));
    html.push_str(&format!(
        "<script nonce=\"{}\">{}</script>\n",
        nonce, COPY_SCRIPT
    ));
    html.push_str("</body>\n</html>\n");
    html
}

/// Write a reader page to a secure temp file (`O_EXCL`, deleted on drop). The
/// caller keeps the handle alive for as long as the browser may read it.
pub fn write_page(
    html: &str,
    stem: &str,
    project_name: &str,
) -> std::io::Result<tempfile::NamedTempFile> {
    use std::io::Write;
    let mut tmp = crate::browser::pdf_export::default_preview_file(Path::new(stem), project_name)?;
    tmp.write_all(html.as_bytes())?;
    tmp.flush()?;
    Ok(tmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn parse(jsonl: &str) -> Vec<Entry> {
        parse_transcript(jsonl.as_bytes())
    }

    #[test]
    fn blocks_split_at_fish_prompts() {
        let blocks = split_command_blocks(&lines(&[
            "banner",
            "❯ ls",
            "a.txt",
            "",
            "❯ cargo test",
            "ok",
            "❯",
        ]));
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0].prompt, None);
        assert_eq!(blocks[1].prompt.as_deref(), Some("❯ ls"));
        assert_eq!(blocks[1].output, lines(&["a.txt"]));
        assert_eq!(blocks[2].output, lines(&["ok"]));
    }

    #[test]
    fn command_is_taken_without_the_prompt_glyph() {
        assert_eq!(command_of("❯ git status"), Some("git status"));
        assert_eq!(command_of("❯"), None);
        assert_eq!(command_of("user@host:~$"), None);
    }

    #[test]
    fn terminal_page_escapes_output_and_offers_the_bare_command() {
        let html = terminal_page(
            &lines(&["❯ echo \"<b>\"", "<script>alert(1)</script>"]),
            &[],
            &DocumentConfig::default(),
            "Terminal",
            None,
        );
        assert!(html.contains("data-copy=\"echo &quot;&lt;b&gt;&quot;\""));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>alert(1)"));
    }

    #[test]
    fn transcript_pairs_tool_results_and_skips_noise() {
        let jsonl = concat!(
            r#"{"type":"mode","mode":"normal"}"#,
            "\n",
            r#"{"type":"user","message":{"role":"user","content":"Fix the bug<system-reminder>hidden</system-reminder>"}}"#,
            "\n",
            r#"{"type":"user","isMeta":true,"message":{"content":[{"type":"text","text":"injected"}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"hm"}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"ls -la\nsecond"}}]}}"#,
            "\n",
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"a.txt"}]}]}}"#,
            "\n",
            r#"{"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"subagent"}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Done.\n\n```rust\nfn main() {}\n```"}]}}"#,
            "\n",
            "not json at all \"type\":\"user\"\n",
        );
        let entries = parse(jsonl);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0], Entry::User("Fix the bug".to_string(), None));
        assert_eq!(
            entries[1],
            Entry::Tool {
                name: "Bash".to_string(),
                hint: "ls -la".to_string(),
                input: "{\n  \"command\": \"ls -la\\nsecond\"\n}".to_string(),
                result: Some("a.txt".to_string()),
                is_error: false,
            }
        );
        assert!(matches!(&entries[2], Entry::Assistant(t, _) if t.starts_with("Done.")));
    }

    #[test]
    fn slash_commands_read_as_typed() {
        let entries = parse(concat!(
            r#"{"type":"user","message":{"content":"<command-message>afterwork</command-message>\n<command-name>/afterwork</command-name>\n<command-args>now</command-args>"}}"#,
            "\n",
            r#"{"type":"user","message":{"content":"<local-command-stdout>x</local-command-stdout>"}}"#,
            "\n",
        ));
        assert_eq!(
            entries,
            vec![Entry::User("/afterwork now".to_string(), None)]
        );
    }

    #[test]
    fn tags_quoted_inside_a_prompt_stay_user_text() {
        let quoted = "Check <command-name>foo</command-name> and <system-reminder> in the parser";
        assert_eq!(clean_user_text(quoted).as_deref(), Some(quoted));
    }

    #[test]
    fn a_line_with_invalid_utf8_does_not_end_the_transcript() {
        let mut jsonl = b"{\"type\":\"user\",\"message\":{\"content\":\"one \xff\"}}\n".to_vec();
        jsonl.extend_from_slice(b"{\"type\": \"user\", \"message\": {\"content\": \"two\"}}\n");
        let entries = parse_transcript(jsonl.as_slice());
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1], Entry::User("two".to_string(), None));
    }

    #[test]
    fn silent_commands_stay_but_the_waiting_prompt_goes() {
        let blocks = split_command_blocks(&lines(&[
            "[12:00] $ mkdir foo",
            "[12:01] $ ls",
            "foo",
            "[12:02] $",
        ]));
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].prompt.as_deref(), Some("[12:00] $ mkdir foo"));
    }

    #[test]
    fn transcript_page_renders_markdown_collapses_tools_and_neutralizes_html() {
        let entries = vec![
            Entry::User("<img src=x onerror=alert(1)>".into(), None),
            Entry::Assistant(
                "# Title\n\n<script>alert(2)</script>\n\n```sh\nls\n```".into(),
                None,
            ),
            Entry::Tool {
                name: "Bash".into(),
                hint: "ls".into(),
                input: "{}".into(),
                result: Some("</pre><script>alert(3)</script>".into()),
                is_error: true,
            },
        ];
        let html = transcript_page(
            &entries,
            &DocumentConfig::default(),
            "Agent",
            Some("a <note>"),
        );
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("<pre><code class=\"language-sh\">ls"));
        assert!(html.contains("<details class=\"tool failed\">"));
        assert!(html.contains("a &lt;note&gt;"));
        // Only the page's own nonce-tagged script may exist as markup.
        assert_eq!(html.matches("<script").count(), 1);
        assert!(!html.contains("<img"));
        // The Markdown source travels in an attribute, fully escaped.
        assert!(html.contains("data-copy=\"# Title"));
    }

    #[test]
    fn user_messages_are_rendered_as_markdown_with_their_line_breaks() {
        let entries = vec![Entry::User(
            "**Kontext:**\nzweite Zeile\n\n1. eins\n2. zwei".into(),
            None,
        )];
        let html = transcript_page(&entries, &DocumentConfig::default(), "Agent", None);
        assert!(html.contains("<strong>Kontext:</strong><br />\nzweite Zeile"));
        assert!(html.contains("<li>eins</li>"));
    }

    #[test]
    fn page_takes_size_and_theme_from_the_config_but_only_valid_values() {
        let mut doc = DocumentConfig::default();
        let html = terminal_page(&[], &[], &doc, "T", None);
        assert!(html.contains("data-theme=\"auto\" style=\"--reader-size: 17px\""));

        doc.reader.font_size = "20px".into();
        doc.reader.theme = "Sepia".into();
        let html = terminal_page(&[], &[], &doc, "T", None);
        assert!(html.contains("data-theme=\"sepia\" style=\"--reader-size: 20px\""));

        doc.reader.font_size = "1px\"><script>".into();
        doc.reader.theme = "x\" onload=\"".into();
        let html = terminal_page(&[], &[], &doc, "T", None);
        assert!(html.contains("data-theme=\"auto\" style=\"--reader-size: 17px\""));
        assert_eq!(html.matches("<script").count(), 1);
    }

    #[test]
    fn truncation_never_splits_a_character() {
        assert_eq!(truncate_chars("äöü", 2), "äö…");
        assert_eq!(truncate_chars("äöü", 3), "äöü");
    }

    #[test]
    fn slug_matches_claude_code_project_names() {
        assert_eq!(
            project_slug(Path::new("/Users/me/git.base/ai_workbench")),
            "-Users-me-git-base-ai-workbench"
        );
    }

    #[test]
    fn lookup_prefers_the_pid_record_over_the_newest_file() {
        let home = tempfile::tempdir().unwrap();
        let cwd = Path::new("/work/demo");
        let project = home.path().join("projects").join(project_slug(cwd));
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(home.path().join("sessions")).unwrap();
        let mine = project.join("aaaa-1111.jsonl");
        std::fs::write(&mine, "").unwrap();
        // A second session in the same project, written later.
        std::fs::write(project.join("bbbb-2222.jsonl"), "").unwrap();
        std::fs::write(
            home.path().join("sessions").join("4242.json"),
            r#"{"pid":4242,"sessionId":"aaaa-1111","cwd":"/work/demo"}"#,
        )
        .unwrap();

        assert_eq!(
            find_claude_transcript(home.path(), Some(4242), cwd),
            Some(TranscriptMatch::Exact(mine))
        );
        // Unknown PID (wrapper command): falls back to a project transcript.
        assert!(matches!(
            find_claude_transcript(home.path(), Some(1), cwd),
            Some(TranscriptMatch::NewestInProject(_))
        ));
        assert_eq!(
            find_claude_transcript(home.path(), None, Path::new("/elsewhere")),
            None
        );
    }

    #[test]
    fn session_record_with_a_path_like_id_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let record = dir.path().join("1.json");
        std::fs::write(&record, r#"{"sessionId":"../../etc/passwd"}"#).unwrap();
        assert_eq!(read_session_record(&record), None);
    }

    #[test]
    fn known_session_without_a_file_is_not_replaced_by_another_one() {
        let home = tempfile::tempdir().unwrap();
        let cwd = Path::new("/work/demo");
        let project = home.path().join("projects").join(project_slug(cwd));
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(home.path().join("sessions")).unwrap();
        std::fs::write(project.join("bbbb-2222.jsonl"), "").unwrap();
        std::fs::write(
            home.path().join("sessions").join("7.json"),
            r#"{"sessionId":"cccc-3333","cwd":"/work/demo"}"#,
        )
        .unwrap();
        assert_eq!(
            find_claude_transcript(home.path(), Some(7), cwd),
            Some(TranscriptMatch::NotStarted)
        );
    }

    #[test]
    fn iso8601_parses_to_unix_seconds() {
        assert_eq!(parse_iso8601("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_iso8601("2026-12-04T08:54:48.975Z"),
            Some(1_796_374_488)
        );
        assert_eq!(
            parse_iso8601("2026-12-04T10:54:48+02:00"),
            Some(1_796_374_488)
        );
        assert_eq!(parse_iso8601("2024-02-29T12:00:00Z"), Some(1_709_208_000));
        assert_eq!(parse_iso8601("garbage"), None);
        assert_eq!(parse_iso8601("2026-13-04T08:54:48Z"), None);
        assert_eq!(parse_iso8601("2026-12-04T08:54:48"), None);
    }

    #[test]
    fn utc_iso_is_the_inverse_of_the_parser() {
        for secs in [0, 951_782_400, 1_709_208_000, 1_796_374_488] {
            assert_eq!(parse_iso8601(&format_utc_iso(secs)), Some(secs));
        }
        assert_eq!(format_utc_iso(1_796_374_488), "2026-12-04T08:54:48Z");
    }

    #[test]
    fn transcript_timestamps_reach_the_page() {
        let jsonl = concat!(
            r#"{"type":"user","timestamp":"2026-12-04T08:54:48.975Z","message":{"content":"hello"}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"hi"}]}}"#,
            "\n"
        );
        let entries = parse_transcript(jsonl.as_bytes());
        assert_eq!(
            entries,
            vec![
                Entry::User("hello".into(), Some(1_796_374_488)),
                Entry::Assistant("hi".into(), None),
            ]
        );
        let html = transcript_page(&entries, &DocumentConfig::default(), "Agent", None);
        assert!(html.contains("<time datetime=\"2026-12-04T08:54:48Z\">"));
        // Exactly one stamp: the answer had no time.
        assert_eq!(html.matches("<time ").count(), 1);
    }

    #[test]
    fn command_records_match_blocks_newest_first_and_skip_bare_glyphs() {
        let blocks =
            split_command_blocks(&lines(&["❯ ls", "a", "❯ ls", "b", "❯ car", "built", "❯"]));
        let record = |line: &str, at| CommandRecord {
            line: line.to_string(),
            at,
            cwd: None,
        };
        let times = vec![
            record("❯ ls", 100),
            record("❯ ls", 200),
            // Recorded with fish's autosuggestion still on the line.
            record("❯ cargo build", 300),
        ];
        let matched = match_command_records(&blocks, &times);
        assert_eq!(matched, vec![Some(0), Some(1), Some(2)]);
        // A bare glyph never takes a time, even when it would prefix-match.
        let bare = vec![CommandBlock {
            prompt: Some("❯".into()),
            output: vec!["x".into()],
        }];
        assert_eq!(match_command_records(&bare, &times), vec![None]);
    }

    #[test]
    fn reader_side_margins_follow_the_window_width() {
        let html = terminal_page(&[], &[], &DocumentConfig::default(), "T", None);
        assert!(html.contains("padding: 2rem calc(max(0px, (100vw - 980px) / 4) + 1rem)"));
    }
}
