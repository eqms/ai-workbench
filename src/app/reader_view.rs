//! Reader view: open the content of the Terminal or AI pane as a readable
//! HTML page in the browser (Shift+F4, `Ctrl+B o` in the Terminal pane).
//!
//! The conversion lives in `browser::pane_view`; this module picks the source
//! for the pane, hands the page to the same open/transfer path as `o`, and
//! reports the outcome in the footer.

use crate::browser::{pane_view, remote_open};
use crate::types::PaneId;
use crate::ui;

use super::App;

impl App {
    /// Ask how much of the active pane to show. Only the Terminal and AI panes
    /// have a reader view; elsewhere this does nothing.
    pub(super) fn open_reader_view_dialog(&mut self) {
        let pane = self.active_pane;
        let title = match pane {
            PaneId::Terminal => "Reader view: last N lines (Enter = all)",
            // Ask for the unit of the source that is actually there, so a
            // number of turns is never applied to screen lines.
            PaneId::Claude if self.agent_transcript().is_some() => {
                "Reader view: last N turns (Enter = all)"
            }
            PaneId::Claude => "Reader view: last N lines (Enter = all)",
            _ => return,
        };
        self.dialog.dialog_type = ui::dialog::DialogType::Input {
            title: title.to_string(),
            value: String::new(),
            cursor: 0,
            action: ui::dialog::DialogAction::ReaderView { pane },
        };
    }

    /// The transcript the AI pane's reader view would be built from. Only
    /// Claude Code has a transcript reader so far; `None` means the view falls
    /// back to the pane's screen text.
    fn agent_transcript(&self) -> Option<pane_view::TranscriptMatch> {
        if !self.backend.supports_claude_flags() {
            return None;
        }
        let pty = self.terminals.get(&PaneId::Claude)?;
        let home = pane_view::claude_home()?;
        pane_view::find_claude_transcript(&home, pty.child_pid(), pty.launch_cwd())
    }

    /// Build the reader page for `pane` and open it. `limit` is the number of
    /// lines (screen text) or turns (transcript); `None` shows everything.
    pub(super) fn open_reader_view(&mut self, pane: PaneId, limit: Option<usize>) {
        let Some(pty) = self.terminals.get(&pane) else {
            self.set_clipboard_error_flash("Reader view: the pane is not running".to_string());
            return;
        };
        let doc = &self.config.document;

        let (html, stem) = match pane {
            PaneId::Terminal => {
                let lines = pane_view::tail_lines(pty.extract_all_lines(), limit);
                (
                    pane_view::terminal_page(&lines, doc, "Terminal", None),
                    "terminal",
                )
            }
            PaneId::Claude => {
                let from_transcript = self.agent_transcript().and_then(|found| {
                    let entries = match found.path() {
                        Some(path) => pane_view::load_transcript(path).ok()?,
                        None => Vec::new(),
                    };
                    let note = matches!(found, pane_view::TranscriptMatch::NewestInProject(_))
                        .then_some(
                            "The session of this pane could not be identified exactly. \
                             Shown is the most recent Claude Code session of this project.",
                        );
                    let entries = pane_view::tail_turns(entries, limit);
                    Some(pane_view::transcript_page(
                        &entries,
                        doc,
                        "Agent session",
                        note,
                    ))
                });
                let html = from_transcript.unwrap_or_else(|| {
                    let lines = pane_view::tail_lines(pty.extract_all_lines(), limit);
                    pane_view::terminal_page(
                        &lines,
                        doc,
                        "Agent pane",
                        Some(
                            "No session transcript is available for this agent. \
                             Shown is the text currently on the pane's screen.",
                        ),
                    )
                });
                (html, "agent")
            }
            _ => return,
        };

        let project_name = self.config.document.company.name.clone();
        let tmp = match pane_view::write_page(&html, stem, &project_name) {
            Ok(tmp) => tmp,
            Err(e) => {
                self.set_clipboard_error_flash(format!("Reader view failed: {}", e));
                return;
            }
        };
        let page_path = tmp.path().to_path_buf();
        // Deleted when the app exits; the browser needs it until then.
        self.temp_preview_files.push(tmp);

        let outcome = remote_open::open_or_transfer(
            &page_path,
            remote_open::OpenKind::Preview,
            &self.config.ui.browser,
            &self.config.ui.remote_transfer,
        );

        // Over SSH without file transfer the temp path is of no use to the
        // user: keep a copy under the export directory, as `o` does.
        if let remote_open::OpenOutcome::KeptWithPath(_) = &outcome {
            let stable = crate::browser::pdf_export::resolve_export_dir(&self.config.ui.export_dir)
                .join(".preview")
                .join(format!("{}.html", stem));
            if let Some(parent) = stable.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::copy(&page_path, &stable).is_ok() {
                self.set_open_flash(remote_open::OpenOutcome::KeptWithPath(stable));
                return;
            }
        }
        self.set_open_flash(outcome);
    }
}
