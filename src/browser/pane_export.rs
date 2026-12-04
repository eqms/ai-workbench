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
}
