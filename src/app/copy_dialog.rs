//! Copy button: put what a pane shows on the clipboard as plain text.
//!
//! The Terminal and AI panes reuse the reader view's section selection in
//! copy mode (`ui::export_select`, [`SelectMode::Copy`]); the preview pane has
//! its own line dialog (`ui::copy_range`). Both are reached by the button in
//! the pane's top border, by Ctrl+F4, and by `Ctrl+B y` in the Terminal pane.
//! The reader view (Shift+F4) stays a separate path.

use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent};

use crate::browser::pane_export::{CopyContent, CopyText};
use crate::types::{EditorMode, PaneId};
use crate::ui::copy_range::{CopyRangeSource, RangeChoice, RangeClick};
use crate::ui::export_select::SelectMode;

use super::App;

impl App {
    /// The pane whose Copy button is at `(x, y)` in the last frame.
    pub(super) fn copy_button_at(&self, x: u16, y: u16) -> Option<PaneId> {
        let hit = |r: Option<ratatui::layout::Rect>| {
            r.is_some_and(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
        };
        let b = self.copy_buttons;
        if hit(b.claude) {
            Some(PaneId::Claude)
        } else if hit(b.terminal) {
            Some(PaneId::Terminal)
        } else if hit(b.preview) {
            Some(PaneId::Preview)
        } else {
            None
        }
    }

    /// Open the copy dialog of `pane`. Panes without one ignore it.
    pub(super) fn open_copy_dialog(&mut self, pane: PaneId) {
        match pane {
            PaneId::Claude | PaneId::Terminal => {
                let Some(source) = self.export_source(pane) else {
                    self.set_clipboard_error_flash("Copy: the pane is not running".to_string());
                    return;
                };
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or_default();
                self.export_select.open_copy(pane, source, now);
            }
            PaneId::Preview => match self.preview_copy_source() {
                Some(source) => self.copy_range.open(source),
                None => self.set_clipboard_error_flash("Copy: no text in the preview".to_string()),
            },
            PaneId::FileBrowser | PaneId::LazyGit => {}
        }
    }

    /// What the preview offers for copying: the lines as shown, the file's
    /// text, a marking and the visible range. `None` without a text file.
    fn preview_copy_source(&self) -> Option<CopyRangeSource> {
        let preview = &self.preview;
        let path = preview.current_file.as_ref()?;
        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let (first_visible, visible_count) = preview.cached_visible_rows;

        let mut marked_from_mouse = false;
        let (lines, whole, marked) = match (preview.mode, preview.editor.as_ref()) {
            (EditorMode::Edit, Some(editor)) => {
                let lines: Vec<String> = editor.lines().to_vec();
                let marked = preview
                    .get_selection_range()
                    .map(|range| slice_lines(&lines, range))
                    .filter(|t| !t.is_empty());
                let whole = lines.join("\n");
                (lines, whole, marked)
            }
            _ => {
                // A placeholder (binary, too large) is not the file's text.
                if !preview.editable {
                    return None;
                }
                let source_lines: Vec<String> = preview.content.lines().map(String::from).collect();
                // A rendered Markdown preview numbers its rendered lines; copy
                // those for "visible" and "lines" so the text matches the screen.
                let lines = if preview.is_markdown {
                    preview
                        .highlighted_lines
                        .iter()
                        .map(|l| {
                            l.spans
                                .iter()
                                .map(|s| s.content.as_ref())
                                .collect::<String>()
                        })
                        .collect()
                } else {
                    source_lines.clone()
                };
                // Keyboard line selection (Ctrl+S) in the preview counts as a
                // marking, the same lines `y` would copy.
                let marked = self
                    .terminal_selection
                    .active
                    .then_some(())
                    .filter(|_| self.terminal_selection.source_pane == Some(PaneId::Preview))
                    .and_then(|_| self.terminal_selection.line_range())
                    .filter(|&(start, _)| start < source_lines.len())
                    .map(|(start, end)| {
                        source_lines[start..=end.min(source_lines.len() - 1)].join("\n")
                    });
                // No visible mark: offer the last mouse selection, as long as
                // it was made in this file and the text has not changed since.
                let marked = marked.or_else(|| {
                    let mark = self.preview_mouse_mark.as_ref()?;
                    let same = mark.file == *path
                        && mark.generation == preview.load_generation
                        && mark.fingerprint == content_fingerprint(&preview.content);
                    marked_from_mouse = same;
                    same.then(|| mark.text.clone())
                });
                (lines, preview.content.clone(), marked)
            }
        };
        Some(CopyRangeSource {
            title,
            lines,
            whole,
            marked_from_mouse,
            marked,
            first_visible,
            visible_count,
        })
    }

    /// Remember a mouse selection made in the preview (called when it is
    /// copied on release), so the Copy dialog can offer it afterwards.
    ///
    /// Only in the read-only view, whose text the selection was taken from,
    /// and only when it holds more than whitespace.
    pub(super) fn remember_preview_mouse_selection(&mut self, text: &str) {
        let Some(file) = self.preview.current_file.clone() else {
            return;
        };
        if self.preview.mode != EditorMode::ReadOnly || text.trim().is_empty() {
            return;
        }
        self.preview_mouse_mark = Some(PreviewMouseMark {
            file,
            generation: self.preview.load_generation,
            fingerprint: content_fingerprint(&self.preview.content),
            text: text.to_string(),
        });
    }

    /// Put `text` on the clipboard and show the usual copy flash. Empty text
    /// reports `empty` instead and returns false.
    fn copy_text(&mut self, text: &str, empty: &str) -> bool {
        self.copy_text_with_note(text, empty, None)
    }

    /// [`Self::copy_text`] with a footer note that replaces the line count
    /// once the copy succeeded.
    fn copy_text_with_note(&mut self, text: &str, empty: &str, note: Option<String>) -> bool {
        if text.trim().is_empty() {
            self.set_clipboard_error_flash(empty.to_string());
            return false;
        }
        let outcome = crate::clipboard::copy_to_clipboard(text);
        if outcome.is_success() {
            self.last_copy_time = Some(std::time::Instant::now());
            self.copy_flash_lines = text.lines().count();
            // A message left by an earlier export would otherwise stand in
            // for this copy's line count.
            self.copy_flash_message = note;
        }
        self.handle_copy_outcome(outcome);
        true
    }

    /// Enter in the section selection in copy mode. With nothing to copy the
    /// dialog stays open, so the choice can be corrected.
    pub(super) fn confirm_copy_select(&mut self) {
        debug_assert_eq!(self.export_select.mode, SelectMode::Copy);
        let included = self.export_select.included();
        let content = self.export_select.content;
        let Some(source) = self.export_select.source.as_ref() else {
            self.export_select.close();
            return;
        };
        let transcript = source.is_transcript();
        let copied = source.copy_text(&included, content);
        let empty = if !included.contains(&true) {
            "Copy: nothing selected"
        } else if transcript && content == CopyContent::Code {
            "Copy: no code in the selection — c switches to Answers"
        } else if transcript && content == CopyContent::Answers {
            "Copy: no agent answer in the selection"
        } else {
            "Copy: the selection is empty"
        };
        let note = transcript.then(|| copied_note(content, &copied));
        if self.copy_text_with_note(&copied.text, empty, note) {
            self.export_select.close();
        }
    }

    /// Enter in the preview's copy dialog. A remembered mouse selection is
    /// used up by any copy from the dialog: the next Ctrl+F4 must not
    /// preselect old text the user no longer has in mind.
    pub(super) fn confirm_copy_range(&mut self) {
        let text = self.copy_range.text();
        if self.copy_text(&text, "Copy: nothing to copy") {
            self.copy_range.close();
            self.preview_mouse_mark = None;
        }
    }

    pub(super) fn handle_copy_range_key(&mut self, key: KeyEvent) {
        let state = &mut self.copy_range;
        match key.code {
            KeyCode::Esc => state.close(),
            KeyCode::Enter => self.confirm_copy_range(),
            KeyCode::Down | KeyCode::Char('j') => state.move_by(1),
            KeyCode::Up | KeyCode::Char('k') => state.move_by(-1),
            KeyCode::Tab | KeyCode::BackTab => state.switch_field(),
            // Arrows only move between the fields while on the lines row.
            KeyCode::Left | KeyCode::Right if state.current() == RangeChoice::Lines => {
                state.switch_field()
            }
            KeyCode::Backspace => state.backspace(),
            KeyCode::Char(c) if c.is_ascii_digit() => state.type_digit(c),
            _ => {}
        }
    }

    pub(super) fn handle_copy_range_click(&mut self, x: u16, y: u16) {
        match self.copy_range.hit_test(x, y) {
            RangeClick::Choice(index) => self.copy_range.select(index),
            RangeClick::Field(field) => self.copy_range.focus_field(field),
            RangeClick::Confirm => self.confirm_copy_range(),
            RangeClick::Cancel | RangeClick::Outside => self.copy_range.close(),
            RangeClick::Inside => {}
        }
    }
}

/// The last mouse selection in the preview. A mouse selection is copied and
/// cleared when the button is released, so without this the Copy dialog
/// could never offer it.
#[derive(Debug, Clone)]
pub(crate) struct PreviewMouseMark {
    file: PathBuf,
    /// `PreviewState::load_generation` when it was made.
    generation: u64,
    /// Of the preview text the selection was taken from; a reload or another
    /// file makes the remembered text stale.
    fingerprint: u64,
    text: String,
}

/// Footer note after copying from a transcript: what went in, so a copy of
/// tool-call commands is not mistaken for the code of the answers.
fn copied_note(content: CopyContent, copied: &CopyText) -> String {
    let lines = copied.text.lines().count();
    let plural = |n: usize, word: &str| {
        if n == 1 {
            format!("{} {}", n, word)
        } else {
            format!("{} {}s", n, word)
        }
    };
    match content {
        CopyContent::Code => match (copied.answer_blocks, copied.tool_blocks) {
            (0, tools) => format!(
                "Copied {} from tool calls — the answers have no code blocks (c: Answers)",
                plural(tools, "block")
            ),
            (answers, 0) => format!("Copied {} from the answers", plural(answers, "code block")),
            (answers, tools) => format!(
                "Copied {} from the answers + {} from tool calls",
                plural(answers, "code block"),
                tools
            ),
        },
        CopyContent::Answers => format!(
            "Copied {}, {}",
            plural(copied.answers, "answer"),
            plural(lines, "line")
        ),
        CopyContent::Everything => format!("Copied {}", plural(lines, "line")),
    }
}

fn content_fingerprint(content: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    content.hash(&mut hasher);
    hasher.finish()
}

/// The text between two editor positions `(row, col, row, col)`, columns in
/// characters, end exclusive — the way the editor's block marking counts.
fn slice_lines(lines: &[String], (sr, sc, er, ec): (usize, usize, usize, usize)) -> String {
    let take = |line: &str, from: usize, to: Option<usize>| -> String {
        let chars = line.chars().skip(from);
        match to {
            Some(to) => chars.take(to.saturating_sub(from)).collect(),
            None => chars.collect(),
        }
    };
    if sr >= lines.len() {
        return String::new();
    }
    if sr == er {
        return take(&lines[sr], sc, Some(ec));
    }
    let mut out = vec![take(&lines[sr], sc, None)];
    for line in lines.iter().take(er.min(lines.len())).skip(sr + 1) {
        out.push(line.clone());
    }
    if let Some(last) = lines.get(er) {
        out.push(take(last, 0, Some(ec)));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    #[test]
    fn copied_note_says_where_the_code_came_from() {
        use super::{copied_note, CopyContent, CopyText};
        let copied = |answer_blocks, tool_blocks, answers| CopyText {
            text: "a\nb".into(),
            answer_blocks,
            tool_blocks,
            answers,
        };
        assert_eq!(
            copied_note(CopyContent::Code, &copied(0, 10, 0)),
            "Copied 10 blocks from tool calls — the answers have no code blocks (c: Answers)"
        );
        assert_eq!(
            copied_note(CopyContent::Code, &copied(1, 0, 0)),
            "Copied 1 code block from the answers"
        );
        assert_eq!(
            copied_note(CopyContent::Code, &copied(2, 3, 0)),
            "Copied 2 code blocks from the answers + 3 from tool calls"
        );
        assert_eq!(
            copied_note(CopyContent::Answers, &copied(0, 0, 1)),
            "Copied 1 answer, 2 lines"
        );
        assert_eq!(
            copied_note(CopyContent::Everything, &copied(0, 0, 0)),
            "Copied 2 lines"
        );
        // Every note keeps the footer flash up long enough to read it.
        assert_eq!(
            crate::app::file_ops::flash_hold_secs(Some(&copied_note(
                CopyContent::Answers,
                &copied(0, 0, 1)
            ))),
            5
        );
    }

    use super::slice_lines;

    fn lines() -> Vec<String> {
        vec!["fn ä() {".into(), "    x".into(), "}".into()]
    }

    #[test]
    fn slices_within_one_line_by_characters() {
        assert_eq!(slice_lines(&lines(), (0, 3, 0, 4)), "ä");
    }

    #[test]
    fn slices_across_lines() {
        assert_eq!(slice_lines(&lines(), (0, 3, 2, 1)), "ä() {\n    x\n}");
        assert_eq!(slice_lines(&lines(), (1, 4, 2, 0)), "x\n");
    }

    #[test]
    fn the_fingerprint_follows_the_text() {
        use super::content_fingerprint;
        assert_eq!(
            content_fingerprint("fn a() {}"),
            content_fingerprint("fn a() {}")
        );
        assert_ne!(
            content_fingerprint("fn a() {}"),
            content_fingerprint("fn b() {}")
        );
    }

    #[test]
    fn out_of_range_positions_stay_safe() {
        assert_eq!(slice_lines(&lines(), (5, 0, 6, 0)), "");
        assert_eq!(slice_lines(&lines(), (2, 0, 9, 3)), "}");
    }
}
