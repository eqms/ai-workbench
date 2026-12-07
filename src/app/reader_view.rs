//! Reader view: open the content of the Terminal or AI pane as a readable
//! HTML page in the browser (Shift+F4, `Ctrl+B o` in the Terminal pane).
//!
//! The conversion lives in `browser::pane_view` and `browser::pane_export`;
//! this module captures the pane's content, opens the export selection
//! (`ui::export_select`), hands the page to the same open/transfer path as
//! `o`, and reports the outcome in the footer.

use crate::browser::{pane_export, pane_view, remote_open};
use crate::types::PaneId;

use super::App;

impl App {
    /// Capture the active pane's content and open the export selection. Only
    /// the Terminal and AI panes have a reader view; elsewhere this does
    /// nothing.
    pub(super) fn open_reader_view_dialog(&mut self) {
        let pane = self.active_pane;
        let Some(source) = self.export_source(pane) else {
            if matches!(pane, PaneId::Terminal | PaneId::Claude) {
                self.set_clipboard_error_flash("Reader view: the pane is not running".to_string());
            }
            return;
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or_default();
        self.export_select.open(pane, source, now);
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

    /// What `pane` can export, split into sections. Also the source of the
    /// Copy button of the Terminal and AI panes.
    pub(super) fn export_source(&self, pane: PaneId) -> Option<pane_export::ExportSource> {
        let pty = self.terminals.get(&pane)?;
        match pane {
            PaneId::Terminal => Some(pane_export::ExportSource::terminal(
                &pty.extract_all_lines(),
                pty.command_records(),
                pty.launch_cwd(),
                "Terminal",
                "terminal",
                None,
            )),
            PaneId::Claude => {
                let from_transcript = self.agent_transcript().and_then(|found| {
                    let transcript = match found.path() {
                        Some(path) => pane_view::load_transcript(path).ok()?,
                        None => pane_view::Transcript::default(),
                    };
                    let note = matches!(found, pane_view::TranscriptMatch::NewestInProject(_))
                        .then_some(
                            "The session of this pane could not be identified exactly. \
                             Shown is the most recent Claude Code session of this project.",
                        );
                    Some(pane_export::ExportSource::transcript(
                        transcript,
                        "Agent session",
                        "agent",
                        note,
                    ))
                });
                Some(from_transcript.unwrap_or_else(|| {
                    // The agent's input line is not a shell prompt: no
                    // command records to match.
                    pane_export::ExportSource::terminal(
                        &pty.extract_all_lines(),
                        &[],
                        pty.launch_cwd(),
                        "Agent pane",
                        "agent",
                        Some(
                            "No session transcript is available for this agent. \
                             Shown is the text currently on the pane's screen.",
                        ),
                    )
                }))
            }
            _ => None,
        }
    }

    /// Change the browser page look (theme, text size) and remember it. The
    /// same setting drives the reader view and the `o` preview.
    pub(super) fn change_reader_look(
        &mut self,
        change: impl FnOnce(&mut crate::config::ReaderConfig),
    ) {
        change(&mut self.config.document.reader);
        if let Err(e) = crate::config::save_config(&self.config) {
            self.set_clipboard_error_flash(format!("Could not save the page look: {}", e));
        }
    }

    /// Esc in the export selection.
    pub(super) fn cancel_export_select(&mut self) {
        self.export_select.close();
    }

    /// Enter in the export selection: build the page from the chosen
    /// sections and open it. With nothing chosen the dialog stays open.
    pub(super) fn confirm_export_select(&mut self) {
        // The Copy button opens the same dialog in copy mode.
        if self.export_select.mode == crate::ui::export_select::SelectMode::Copy {
            return self.confirm_copy_select();
        }
        let included = self.export_select.included();
        if !included.contains(&true)
            && self
                .export_select
                .source
                .as_ref()
                .is_some_and(|s| !s.sections.is_empty())
        {
            self.set_clipboard_error_flash("Reader view: nothing selected".to_string());
            return;
        }
        let Some(source) = self.export_select.source.take() else {
            self.export_select.close();
            return;
        };
        self.export_select.close();
        let html = source.page(&included, &self.config.document);
        self.open_reader_page(&html, source.stem);
    }

    /// Write a reader page and open it like `o` does.
    fn open_reader_page(&mut self, html: &str, stem: &str) {
        let project_name = self.config.document.company.name.clone();
        let tmp = match pane_view::write_page(html, stem, &project_name) {
            Ok(tmp) => tmp,
            Err(e) => {
                self.set_clipboard_error_flash(format!("Reader view failed: {}", e));
                return;
            }
        };
        let page_path = tmp.path().to_path_buf();
        // Deleted when the app exits; the browser needs it until then.
        self.temp_preview_files.push(tmp);

        let page_name = format!("{}.html", stem);
        let outcome = remote_open::open_or_transfer_named(
            &page_path,
            Some(&page_name),
            remote_open::OpenKind::Preview,
            &self.config.ui.browser,
            &self.config.ui.remote_transfer,
            self.config.ui.remote_page_port,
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
