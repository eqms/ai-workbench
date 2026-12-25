use crossterm::event::{KeyCode, KeyModifiers};

use crate::ui;

use super::App;

/// Footer prefix of a page-server URL (globe).
pub(crate) const SERVED_FLASH_PREFIX: &str = "\u{1F310} ";
/// Footer prefix of a file left on the server (floppy disk).
pub(crate) const SAVED_FLASH_PREFIX: &str = "\u{1F4BE} ";

/// A URL or path has to be read and maybe typed off, so it stays longer than
/// the 2 s of an ordinary copy flash.
/// Start of the Copy dialog's footer note ("Copied 3 answers, 40 lines").
pub(crate) const COPIED_FLASH_PREFIX: &str = "Copied ";

pub(crate) fn flash_hold_secs(message: Option<&str>) -> u64 {
    match message {
        Some(m) if m.starts_with(SERVED_FLASH_PREFIX) || m.starts_with(SAVED_FLASH_PREFIX) => 12,
        // What the Copy dialog put on the clipboard: a sentence, not a count.
        Some(m) if m.starts_with(COPIED_FLASH_PREFIX) => 5,
        _ => 2,
    }
}

impl App {
    pub(super) fn handle_menu_action(&mut self, action: ui::menu::MenuAction) {
        use ui::dialog::{DialogAction, DialogType};
        use ui::menu::MenuAction;

        match action {
            MenuAction::NewFile => {
                self.dialog.dialog_type = DialogType::Input {
                    title: "New File".to_string(),
                    value: String::new(),
                    cursor: 0,
                    action: DialogAction::NewFile,
                };
            }
            MenuAction::NewDirectory => {
                self.dialog.dialog_type = DialogType::Input {
                    title: "New Directory".to_string(),
                    value: String::new(),
                    cursor: 0,
                    action: DialogAction::NewDirectory,
                };
            }
            MenuAction::RenameFile => {
                if let Some(selected) = self.file_browser.selected_file() {
                    let name = selected
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let cursor_pos = name.chars().count();
                    self.dialog.dialog_type = DialogType::Input {
                        title: "Rename".to_string(),
                        value: name,
                        cursor: cursor_pos,
                        action: DialogAction::RenameFile { old_path: selected },
                    };
                }
            }
            MenuAction::DuplicateFile => {
                if let Some(selected) = self.file_browser.selected_file() {
                    if selected.is_file() {
                        let parent = selected.parent().unwrap_or(&self.file_browser.current_dir);
                        let new_path = free_duplicate_path(&selected, parent);

                        if let Err(e) = std::fs::copy(&selected, &new_path) {
                            crate::update::log_update(&format!(
                                "[file_ops] Failed to duplicate file: {}",
                                e
                            ));
                        } else {
                            self.file_browser.refresh();
                            self.update_preview();
                        }
                    }
                }
            }
            MenuAction::CopyFileTo => {
                if let Some(selected) = self.file_browser.selected_file() {
                    if selected.is_file() {
                        let dir_str = self.file_browser.current_dir.to_string_lossy().to_string();
                        let cursor_pos = dir_str.chars().count();
                        self.dialog.dialog_type = DialogType::Input {
                            title: "Copy to".to_string(),
                            value: dir_str,
                            cursor: cursor_pos,
                            action: DialogAction::CopyFileTo { source: selected },
                        };
                    }
                }
            }
            MenuAction::MoveFileTo => {
                if let Some(selected) = self.file_browser.selected_file() {
                    if selected.is_file() {
                        let dir_str = self.file_browser.current_dir.to_string_lossy().to_string();
                        let cursor_pos = dir_str.chars().count();
                        self.dialog.dialog_type = DialogType::Input {
                            title: "Move to".to_string(),
                            value: dir_str,
                            cursor: cursor_pos,
                            action: DialogAction::MoveFileTo { source: selected },
                        };
                    }
                }
            }
            MenuAction::DeleteFile => {
                if let Some(selected) = self.file_browser.selected_file() {
                    if selected.file_name().map(|n| n.to_string_lossy()) != Some("..".into()) {
                        let name = selected
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        self.dialog.dialog_type = DialogType::Confirm {
                            title: "Delete".to_string(),
                            message: format!("Delete '{}'?", name),
                            action: DialogAction::DeleteFile { path: selected },
                        };
                    }
                }
            }
            MenuAction::CopyAbsolutePath => {
                if let Some(selected) = self.file_browser.selected_file() {
                    let path = selected.to_string_lossy().to_string();
                    crate::clipboard::copy_to_clipboard(&path);
                }
            }
            MenuAction::CopyRelativePath => {
                if let Some(selected) = self.file_browser.selected_file() {
                    if let Ok(rel) = selected.strip_prefix(&self.file_browser.current_dir) {
                        let path = rel.to_string_lossy().to_string();
                        crate::clipboard::copy_to_clipboard(&path);
                    }
                }
            }
            MenuAction::GoToPath => {
                let dir_str = self.file_browser.current_dir.to_string_lossy().to_string();
                let cursor_pos = dir_str.chars().count();
                self.dialog.dialog_type = ui::dialog::DialogType::Input {
                    title: "Go to Path".to_string(),
                    value: dir_str,
                    cursor: cursor_pos,
                    action: ui::dialog::DialogAction::GoToPath,
                };
            }
            MenuAction::AddToGitignore => {
                if let Some(path) = self.file_browser.selected_file() {
                    self.add_to_gitignore(&path);
                }
            }
            MenuAction::ExportFile => {
                if let Some(path) = &self.preview.current_file {
                    if self.preview.is_markdown {
                        self.export_chooser = crate::types::ExportChooserState {
                            visible: true,
                            source_path: path.clone(),
                            selected: 0,
                            is_batch: false,
                        };
                    }
                }
            }
            MenuAction::GitPull => self.request_manual_pull(),
            MenuAction::None => {}
        }
    }

    /// Offer a `git pull` for the repository the file browser is in.
    ///
    /// Deliberately independent of `git.auto_fetch`: that setting governs
    /// whether merely *navigating* into a repository talks to the network, not
    /// whether the user may ask for it. `git pull` fetches on its own, so no
    /// separate remote check is needed.
    fn request_manual_pull(&mut self) {
        let Some(repo_root) = crate::git::find_repo_root(&self.file_browser.selection_dir()) else {
            self.copy_flash_message = Some("⚠ Not a git repository".to_string());
            self.copy_flash_lines = 0;
            self.last_copy_time = Some(std::time::Instant::now());
            return;
        };
        let branch =
            crate::git::get_current_branch(&repo_root).unwrap_or_else(|| "HEAD".to_string());
        self.dialog.dialog_type = ui::dialog::DialogType::Confirm {
            title: "Git Pull".to_string(),
            message: format!("Pull '{}' from its remote?", branch),
            action: ui::dialog::DialogAction::GitPull { repo_root },
        };
    }

    /// Check if a filename is safe (no path traversal).
    /// Uses char-level checks for proper Unicode handling.
    pub(super) fn is_safe_filename(name: &str) -> bool {
        !name.contains("..")
            && !name.starts_with('/')
            && !name.starts_with('\\')
            && !name.contains('\0')
            && !name.chars().any(|c| c == '/' || c == '\\')
    }

    /// Validate that a destination path is safe for file operations.
    /// Ensures the resolved path is a real directory and prevents traversal tricks.
    pub(super) fn is_safe_destination(dest: &str) -> bool {
        let path = std::path::Path::new(dest);
        // Path must exist and be a directory
        if !path.is_dir() {
            return false;
        }
        // Canonicalize to resolve symlinks and .. components
        // If canonicalize fails, the path is suspicious
        path.canonicalize().is_ok()
    }

    pub(super) fn execute_dialog_action(
        &mut self,
        action: ui::dialog::DialogAction,
        value: Option<String>,
    ) {
        use ui::dialog::DialogAction;

        match action {
            DialogAction::NewFile => {
                if let Some(name) = value {
                    if !name.is_empty() && Self::is_safe_filename(&name) {
                        let new_path = self.file_browser.selection_dir().join(&name);
                        // `create_new`: never truncate an existing file of that name.
                        if let Err(e) = std::fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(&new_path)
                        {
                            self.set_clipboard_error_flash(format!("Create failed: {}", e));
                        }
                        self.file_browser.refresh();
                    }
                }
            }
            DialogAction::NewDirectory => {
                if let Some(name) = value {
                    if !name.is_empty() && Self::is_safe_filename(&name) {
                        let new_path = self.file_browser.selection_dir().join(&name);
                        if let Err(e) = std::fs::create_dir(&new_path) {
                            crate::update::log_update(&format!(
                                "[file_ops] Failed to create directory: {}",
                                e
                            ));
                        } else {
                            self.file_browser.refresh();
                        }
                    }
                }
            }
            DialogAction::RenameFile { old_path } => {
                if let Some(new_name) = value {
                    if !new_name.is_empty() && Self::is_safe_filename(&new_name) {
                        let new_path = old_path
                            .parent()
                            .map(|p| p.join(&new_name))
                            .unwrap_or_else(|| std::path::PathBuf::from(&new_name));
                        // A case-only rename (`Foo` -> `foo`) resolves to the same
                        // file on case-insensitive file systems and must stay allowed;
                        // any other existing target must not be replaced silently.
                        if target_conflict(&old_path, &new_path) == Some(TargetConflict::Exists) {
                            self.set_clipboard_error_flash(format!(
                                "Rename failed: {} already exists",
                                new_path.display()
                            ));
                        } else if let Err(e) = std::fs::rename(&old_path, &new_path) {
                            self.set_clipboard_error_flash(format!("Rename failed: {}", e));
                        }
                        self.file_browser.refresh();
                    }
                }
            }
            DialogAction::DeleteFile { path } => {
                let result = if path.is_file() {
                    std::fs::remove_file(&path)
                } else if path.is_dir() {
                    std::fs::remove_dir_all(&path)
                } else {
                    Ok(())
                };
                if let Err(e) = result {
                    self.set_clipboard_error_flash(format!("Delete failed: {}", e));
                }
                self.file_browser.refresh();
            }
            DialogAction::CopyFileTo { source } => {
                if let Some(dest_dir) = value {
                    if !dest_dir.is_empty() && Self::is_safe_destination(&dest_dir) {
                        let dest_path = std::path::Path::new(&dest_dir)
                            .canonicalize()
                            .unwrap_or_default();
                        if let Some(filename) = source.file_name() {
                            let target = dest_path.join(filename);
                            // The dialog is pre-filled with the current directory, so
                            // plain Enter would copy the file onto itself —
                            // `fs::copy(a, a)` truncates `a` to 0 bytes.
                            if let Some(conflict) = target_conflict(&source, &target) {
                                self.set_clipboard_error_flash(conflict.message("Copy", &target));
                            } else if let Err(e) = std::fs::copy(&source, &target) {
                                self.set_clipboard_error_flash(format!("Copy failed: {}", e));
                            } else {
                                self.file_browser.refresh();
                            }
                        }
                    }
                }
            }
            DialogAction::MoveFileTo { source } => {
                if let Some(dest_dir) = value {
                    if !dest_dir.is_empty() && Self::is_safe_destination(&dest_dir) {
                        let dest_path = std::path::Path::new(&dest_dir)
                            .canonicalize()
                            .unwrap_or_default();
                        if let Some(filename) = source.file_name() {
                            let target = dest_path.join(filename);
                            if let Some(conflict) = target_conflict(&source, &target) {
                                self.set_clipboard_error_flash(conflict.message("Move", &target));
                            } else if let Err(e) = std::fs::rename(&source, &target) {
                                self.set_clipboard_error_flash(format!("Move failed: {}", e));
                            } else {
                                self.file_browser.refresh();
                            }
                        }
                    }
                }
            }
            DialogAction::DiscardEditorChanges => {
                self.preview.exit_edit_mode(true); // true = discard changes
                self.preview.refresh_highlighting(&self.syntax_manager);
            }
            DialogAction::SwitchFile { target_idx } => {
                // Discard changes and switch to clicked file
                self.preview.exit_edit_mode(true);
                self.preview.refresh_highlighting(&self.syntax_manager);
                self.file_browser.list_state.select(Some(target_idx));
                self.update_preview();
            }
            DialogAction::EnterDirectory { target_idx } => {
                // Discard changes and enter the clicked directory
                self.preview.exit_edit_mode(true);
                self.preview.refresh_highlighting(&self.syntax_manager);
                self.file_browser.list_state.select(Some(target_idx));
                self.file_browser.enter_selected();
                self.update_preview();
                self.sync_terminals();
                self.check_repo_change();
            }
            DialogAction::GitPull { repo_root } => {
                // Execute git pull
                match crate::git::pull(&repo_root) {
                    Ok(output) => {
                        // Show success dialog with first 2 lines of output
                        let summary: String = output.lines().take(2).collect::<Vec<_>>().join("\n");
                        self.dialog.dialog_type = ui::dialog::DialogType::Confirm {
                            title: "Git Pull".to_string(),
                            message: format!("✓ Pull successful!\n{}", summary),
                            action: DialogAction::GoToPath, // Dummy action - just closes on confirm
                        };
                        // Refresh file browser to show any new/changed files
                        self.file_browser.refresh();
                    }
                    Err(err) => {
                        // Show error dialog
                        self.dialog.dialog_type = ui::dialog::DialogType::Confirm {
                            title: "Git Pull Error".to_string(),
                            message: format!("✗ Pull failed:\n{}", err),
                            action: DialogAction::GoToPath, // Dummy action - just closes on confirm
                        };
                    }
                }
            }
            DialogAction::CopyLastLines => {
                if let Some(count_str) = value {
                    if let Ok(count) = count_str.trim().parse::<usize>() {
                        if count > 0 {
                            self.copy_last_lines_to_clipboard_n(count);
                        }
                    }
                }
            }
            DialogAction::GoToPath => {
                if let Some(path_str) = value {
                    if !path_str.is_empty() {
                        let target = std::path::Path::new(&path_str);
                        if target.is_dir() {
                            self.file_browser.current_dir = target.to_path_buf();
                            self.file_browser.load_directory();
                            self.update_preview();
                            self.sync_terminals();
                            self.check_repo_change();
                        } else if target.is_file() {
                            if let Some(parent) = target.parent() {
                                self.file_browser.current_dir = parent.to_path_buf();
                                self.file_browser.load_directory();
                                // Select the file
                                if let Some(name) = target.file_name() {
                                    let name_str = name.to_string_lossy().to_string();
                                    for (idx, entry) in self.file_browser.entries.iter().enumerate()
                                    {
                                        if entry.name == name_str {
                                            self.file_browser.list_state.select(Some(idx));
                                            break;
                                        }
                                    }
                                }
                                self.update_preview();
                                self.sync_terminals();
                                self.check_repo_change();
                            }
                        }
                    }
                }
            }
            DialogAction::OpenMarkdownPreview => {
                if let Some(path_str) = value {
                    if !path_str.is_empty() {
                        // Expand tilde to home directory
                        let expanded = if path_str.starts_with('~') {
                            if let Some(home) = dirs::home_dir() {
                                path_str.replacen('~', &home.display().to_string(), 1)
                            } else {
                                path_str.to_string()
                            }
                        } else {
                            path_str.to_string()
                        };
                        let target = std::path::PathBuf::from(&expanded);
                        if target.is_file() {
                            self.open_in_browser(&target);
                        }
                    }
                }
            }
            DialogAction::ExportMarkdown { source, format } => {
                if let Some(target_str) = value {
                    if !target_str.is_empty() {
                        // Expand tilde
                        let expanded = if target_str.starts_with('~') {
                            if let Some(home) = dirs::home_dir() {
                                target_str.replacen('~', &home.display().to_string(), 1)
                            } else {
                                target_str.to_string()
                            }
                        } else {
                            target_str.to_string()
                        };
                        let target_path = std::path::PathBuf::from(&expanded);

                        // Ensure parent directory exists
                        if let Some(parent) = target_path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }

                        let file_stem = source
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Export");
                        let project_name = self
                            .file_browser
                            .root_dir
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("");
                        let title = if project_name.is_empty() {
                            file_stem.to_string()
                        } else {
                            format!("{} - {}", project_name, file_stem)
                        };

                        let options = crate::browser::pdf_export::ExportOptions {
                            title,
                            author: self.config.document.resolved_author(),
                            date: crate::browser::pdf_export::date_now_dmy(),
                            format,
                        };

                        if format == crate::browser::pdf_export::ExportFormat::Pdf {
                            // Async PDF export — run in background thread
                            let (tx, rx) = std::sync::mpsc::channel();
                            let doc_config = self.config.document.clone();
                            let src = source.clone();
                            let tgt = target_path.clone();
                            std::thread::spawn(move || {
                                let result = crate::browser::pdf_export::export_markdown(
                                    &src,
                                    &tgt,
                                    &options,
                                    &doc_config,
                                );
                                let _ = tx.send(crate::types::ExportJobResult::Single(
                                    result.map_err(|e| format!("{}", e)),
                                ));
                            });
                            self.export_job = super::JobState::running(rx);
                            self.export_browser = Some(self.config.ui.browser.clone());
                            // Show progress flash
                            self.copy_flash_message = Some("Generating PDF...".to_string());
                            self.copy_flash_lines = 0;
                            self.last_copy_time = Some(std::time::Instant::now());
                        } else {
                            // Markdown export is instant — run synchronously
                            match crate::browser::pdf_export::export_markdown(
                                &source,
                                &target_path,
                                &options,
                                &self.config.document,
                            ) {
                                Ok(path) => {
                                    self.copy_flash_message = Some("Markdown exported".to_string());
                                    self.copy_flash_lines = 0;
                                    self.last_copy_time = Some(std::time::Instant::now());
                                    let outcome = crate::browser::remote_open::open_or_transfer(
                                        &path,
                                        crate::browser::remote_open::OpenKind::Export,
                                        &self.config.ui.browser,
                                        &self.config.ui.remote_transfer,
                                        self.config.ui.remote_page_port,
                                    );
                                    self.set_open_flash(outcome);
                                }
                                Err(e) => {
                                    self.dialog.dialog_type = ui::dialog::DialogType::Confirm {
                                        title: "Export Failed".to_string(),
                                        message: format!("{}", e),
                                        action: ui::dialog::DialogAction::DiscardEditorChanges,
                                    };
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Poll for async PDF export completion (single file or batch folder)
    pub(crate) fn poll_export_result(&mut self) {
        use super::PollOutcome;
        if !self.export_job.is_running() {
            return;
        }
        match self.export_job.poll() {
            PollOutcome::Ready(result) => {
                let browser = self.export_browser.take().unwrap_or_default();
                match result {
                    crate::types::ExportJobResult::Single(Ok(path)) => {
                        self.copy_flash_message = Some("PDF exported".to_string());
                        self.copy_flash_lines = 0;
                        self.last_copy_time = Some(std::time::Instant::now());
                        let outcome = crate::browser::remote_open::open_or_transfer(
                            &path,
                            crate::browser::remote_open::OpenKind::Export,
                            &browser,
                            &self.config.ui.remote_transfer,
                            self.config.ui.remote_page_port,
                        );
                        self.set_open_flash(outcome);
                    }
                    crate::types::ExportJobResult::Single(Err(e)) => {
                        self.copy_flash_message = None;
                        self.last_copy_time = None;
                        self.dialog.dialog_type = ui::dialog::DialogType::Confirm {
                            title: "Export Failed".to_string(),
                            message: e,
                            action: ui::dialog::DialogAction::DiscardEditorChanges,
                        };
                    }
                    crate::types::ExportJobResult::Batch(b) => {
                        if b.failed.is_empty() {
                            self.copy_flash_message =
                                Some(format!("{} file(s) exported", b.exported));
                        } else {
                            self.copy_flash_message = Some(format!(
                                "{} exported, {} failed",
                                b.exported,
                                b.failed.len()
                            ));
                        }
                        self.copy_flash_lines = 0;
                        self.last_copy_time = Some(std::time::Instant::now());
                        // Open target directory in Finder/file manager (local),
                        // or leave it on the server over SSH. Keep the count
                        // message; only surface a hard error.
                        let outcome = crate::browser::remote_open::open_or_transfer(
                            &b.target_dir,
                            crate::browser::remote_open::OpenKind::Directory,
                            &browser,
                            &self.config.ui.remote_transfer,
                            self.config.ui.remote_page_port,
                        );
                        if let crate::browser::remote_open::OpenOutcome::Error(e) = outcome {
                            self.clipboard_error_flash =
                                Some((format!("Open failed: {}", e), std::time::Instant::now()));
                        }
                    }
                }
            }
            PollOutcome::Disconnected => {
                // Worker thread died — clean up state and surface a generic error.
                self.export_browser.take();
                self.copy_flash_message = None;
                self.last_copy_time = None;
                self.dialog.dialog_type = ui::dialog::DialogType::Confirm {
                    title: "Export Failed".to_string(),
                    message: "Export worker terminated unexpectedly.".to_string(),
                    action: ui::dialog::DialogAction::DiscardEditorChanges,
                };
            }
            PollOutcome::Pending => {
                // Keep the flash alive while exporting
                self.last_copy_time = Some(std::time::Instant::now());
            }
        }
    }

    /// Start an async batch export of all .md files in `source` directory.
    pub(crate) fn start_batch_export(
        &mut self,
        source: std::path::PathBuf,
        format: crate::browser::pdf_export::ExportFormat,
    ) {
        // Guard: if already running, ignore
        if self.export_job.is_running() {
            return;
        }

        // Collect top-level .md files (case-insensitive extension)
        let md_files: Vec<std::path::PathBuf> = std::fs::read_dir(&source)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|x| x.to_str())
                        .map(|x| {
                            matches!(
                                x.to_lowercase().as_str(),
                                "md" | "markdown" | "mdown" | "mkd"
                            )
                        })
                        .unwrap_or(false)
            })
            .collect();

        if md_files.is_empty() {
            self.copy_flash_message = Some("No .md files in folder".to_string());
            self.copy_flash_lines = 0;
            self.last_copy_time = Some(std::time::Instant::now());
            return;
        }

        let count = md_files.len();
        self.copy_flash_message = Some(format!("Exporting {} file(s)\u{2026}", count));
        self.copy_flash_lines = 0;
        self.last_copy_time = Some(std::time::Instant::now());

        let (tx, rx) = std::sync::mpsc::channel();
        let doc_config = self.config.document.clone();
        let target_dir = source.clone();
        let project_name = self
            .file_browser
            .root_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();

        std::thread::spawn(move || {
            let mut exported = 0usize;
            let mut failed: Vec<(std::path::PathBuf, String)> = Vec::new();
            for src in &md_files {
                let filename =
                    crate::browser::pdf_export::default_export_filename(src, format, &project_name);
                let out = target_dir.join(&filename);
                let options = crate::browser::pdf_export::ExportOptions {
                    title: src
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Export")
                        .to_string(),
                    author: doc_config.resolved_author(),
                    date: crate::browser::pdf_export::date_now_dmy(),
                    format,
                };
                match crate::browser::pdf_export::export_markdown(src, &out, &options, &doc_config)
                {
                    Ok(_) => exported += 1,
                    Err(e) => failed.push((src.clone(), format!("{}", e))),
                }
            }
            let _ = tx.send(crate::types::ExportJobResult::Batch(
                crate::types::BatchExportResult {
                    exported,
                    failed,
                    target_dir,
                },
            ));
        });
        self.export_job = super::JobState::running(rx);
    }

    /// Open a file in the configured browser (with Markdown→HTML conversion).
    ///
    /// On a local session this opens the file as before. Over SSH it routes
    /// through `remote_open::open_or_transfer`, which streams the file to the
    /// user's local terminal (iTerm2/WezTerm) or, on terminals without transfer
    /// support, keeps it on disk and reports the path.
    pub(crate) fn open_in_browser(&mut self, path: &std::path::Path) {
        use crate::browser::{self, remote_open};
        let project_name = &self.config.document.company.name;
        if !browser::can_preview_in_browser(path) {
            return;
        }
        let (preview_path, temp_files) =
            match browser::preview_source(path, &self.config.document, project_name) {
                Ok(source) => source,
                Err(e) => {
                    self.set_open_flash(remote_open::OpenOutcome::Error(e.to_string()));
                    return;
                }
            };
        // `is_temp` = the preview is an ephemeral /tmp conversion (Markdown/text
        // → HTML). PDFs/images are previewed from their real path directly.
        let is_temp = !temp_files.is_empty();
        self.temp_preview_files.extend(temp_files);

        // Converted pages sit in a temp file with a random suffix; the page
        // server shows them under the source's name instead.
        let page_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|stem| format!("{}.html", stem));
        let outcome = remote_open::open_or_transfer_named(
            &preview_path,
            page_name.as_deref().filter(|_| is_temp),
            remote_open::OpenKind::Preview,
            &self.config.ui.browser,
            &self.config.ui.remote_transfer,
            self.config.ui.remote_page_port,
        );

        // A temp /tmp path is useless to the user on a remote host — copy the
        // converted HTML to a stable, user-visible location under export_dir.
        if is_temp {
            if let remote_open::OpenOutcome::KeptWithPath(_) = &outcome {
                if let Some(stable) = self.stable_preview_path(path) {
                    if let Some(parent) = stable.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if std::fs::copy(&preview_path, &stable).is_ok() {
                        self.set_open_flash(remote_open::OpenOutcome::KeptWithPath(stable));
                        return;
                    }
                }
            }
        }
        self.set_open_flash(outcome);
    }

    /// Stable, user-visible path for a remote HTML preview fallback:
    /// `<export_dir>/.preview/<stem>.html` (overwritten on each `o`).
    fn stable_preview_path(&self, source: &std::path::Path) -> Option<std::path::PathBuf> {
        let stem = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("preview");
        let dir = crate::browser::pdf_export::resolve_export_dir(&self.config.ui.export_dir)
            .join(".preview");
        Some(dir.join(format!("{}.html", stem)))
    }

    /// Translate an [`OpenOutcome`] into footer feedback. `OpenedLocally` is a
    /// no-op so callers can pre-set a context message (e.g. "PDF exported")
    /// that survives a local open.
    pub(crate) fn set_open_flash(&mut self, outcome: crate::browser::remote_open::OpenOutcome) {
        use crate::browser::remote_open::OpenOutcome;
        match outcome {
            OpenOutcome::OpenedLocally => {}
            OpenOutcome::Transferred => {
                self.copy_flash_message =
                    Some("\u{2197} Transferred to local ~/Downloads".to_string());
                self.copy_flash_lines = 0;
                self.last_copy_time = Some(std::time::Instant::now());
            }
            OpenOutcome::KeptWithPath(p) => {
                self.copy_flash_message = Some(format!(
                    "{}Saved on server: {} (open locally)",
                    SAVED_FLASH_PREFIX,
                    p.display()
                ));
                self.copy_flash_lines = 0;
                self.last_copy_time = Some(std::time::Instant::now());
            }
            OpenOutcome::Served { url, transferred } => {
                let outcome = crate::clipboard::copy_to_clipboard(&url);
                let copied = outcome.is_success();
                self.handle_copy_outcome(outcome);
                let port = crate::browser::page_server::running_port()
                    .unwrap_or(self.config.ui.remote_page_port);
                self.copy_flash_message = Some(format!(
                    "{}{}  ({}via SSH forward of port {}{})",
                    SERVED_FLASH_PREFIX,
                    url,
                    if copied {
                        "copied · open locally "
                    } else {
                        "open locally "
                    },
                    port,
                    if transferred {
                        " · copy in ~/Downloads"
                    } else {
                        ""
                    }
                ));
                self.copy_flash_lines = 0;
                self.last_copy_time = Some(std::time::Instant::now());
            }
            OpenOutcome::Error(e) => {
                self.clipboard_error_flash =
                    Some((format!("Open failed: {}", e), std::time::Instant::now()));
            }
        }
    }

    /// Handle wizard input
    pub(super) fn handle_wizard_input(&mut self, code: KeyCode, _modifiers: KeyModifiers) {
        use crate::setup::wizard::WizardStep;

        // If editing a field
        if self.wizard.editing_field.is_some() {
            match code {
                KeyCode::Esc => self.wizard.cancel_editing(),
                KeyCode::Enter => self.wizard.finish_editing(),
                KeyCode::Backspace => {
                    self.wizard.input_buffer.pop();
                }
                KeyCode::Char(c) => self.wizard.input_buffer.push(c),
                _ => {}
            }
            return;
        }

        match code {
            KeyCode::Esc => {
                // On Welcome, Esc closes wizard; on other steps, go back
                if self.wizard.step == WizardStep::Welcome {
                    self.wizard.close();
                } else {
                    self.wizard.prev_step();
                }
            }
            KeyCode::Enter => {
                if self.wizard.step == WizardStep::Confirmation {
                    // Save config immediately when confirming
                    let new_config = self.wizard.generate_config();
                    self.config = new_config;
                    if let Err(e) = crate::config::save_config(&self.config) {
                        crate::update::log_update(&format!(
                            "[file_ops] Failed to save config: {}",
                            e
                        ));
                    }
                    self.wizard.next_step(); // Go to Complete
                } else if self.wizard.step == WizardStep::Complete {
                    // Adopt the backend chosen in the wizard as the active one and
                    // persist it so a future argument-less launch resumes it.
                    self.backend = self.wizard.selected_backend;
                    self.session.last_backend = self.backend;
                    crate::session::save_session(&self.session);
                    // Close wizard and initialize the AI PTY with the new config.
                    self.wizard.close();
                    self.init_claude_after_wizard();
                } else if self.wizard.can_proceed() {
                    self.wizard.next_step();
                }
            }
            KeyCode::Right
                if self.wizard.step == WizardStep::ClaudeConfig
                    && self.wizard.backend_selector_focused =>
            {
                self.wizard.next_backend();
            }
            KeyCode::Left
                if self.wizard.step == WizardStep::ClaudeConfig
                    && self.wizard.backend_selector_focused =>
            {
                self.wizard.prev_backend();
            }
            KeyCode::Tab | KeyCode::Right => {
                if self.wizard.can_proceed() {
                    self.wizard.next_step();
                }
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.wizard.prev_step();
            }
            KeyCode::Up | KeyCode::Char('k') => match self.wizard.step {
                WizardStep::ShellSelection => {
                    if self.wizard.selected_shell_idx > 0 {
                        self.wizard.selected_shell_idx -= 1;
                    }
                }
                WizardStep::ClaudeConfig if !self.wizard.backend_selector_focused => {
                    if self.wizard.focused_field == 0 {
                        self.wizard.backend_selector_focused = true;
                    } else {
                        self.wizard.focused_field -= 1;
                    }
                }
                _ => {}
            },
            KeyCode::Down | KeyCode::Char('j') => match self.wizard.step {
                WizardStep::ShellSelection => {
                    if self.wizard.selected_shell_idx
                        < self.wizard.available_shells.len().saturating_sub(1)
                    {
                        self.wizard.selected_shell_idx += 1;
                    }
                }
                WizardStep::ClaudeConfig if self.wizard.backend_selector_focused => {
                    self.wizard.backend_selector_focused = false;
                    self.wizard.focused_field = 0;
                }
                WizardStep::ClaudeConfig if self.wizard.focused_field < 7 => {
                    self.wizard.focused_field += 1;
                }
                _ => {}
            },
            KeyCode::Char('e') | KeyCode::Char('E') => {
                // Edit the focused CLI path in the Tool Configuration step.
                if self.wizard.step == WizardStep::ClaudeConfig
                    && !self.wizard.backend_selector_focused
                {
                    use crate::setup::wizard::WizardField;
                    let field = match self.wizard.focused_field {
                        0 => WizardField::ClaudePath,
                        1 => WizardField::OpenCodePath,
                        2 => WizardField::PiPath,
                        3 => WizardField::CodexPath,
                        4 => WizardField::AntigravityPath,
                        5 => WizardField::OllamaOpenCodePath,
                        6 => WizardField::OllamaPiPath,
                        _ => WizardField::LazygitPath,
                    };
                    self.wizard.start_editing(field);
                }
            }
            KeyCode::Char('m') | KeyCode::Char('M')
                if self.wizard.step == WizardStep::SshImagePaste =>
            {
                // Toggle "mark as configured" on the SSH image-paste step.
                // Persisted by `generate_config()` as
                // `config.ssh.notification_dismissed = true` so the runtime
                // hint stays silent.
                self.wizard.ssh_image_paste_marked_configured =
                    !self.wizard.ssh_image_paste_marked_configured;
            }
            _ => {}
        }
    }

    /// Handle settings input
    pub(super) fn handle_settings_input(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        // Dropdown handling (highest priority)
        if self.settings.has_dropdown() {
            match code {
                KeyCode::Esc => self.settings.dropdown = None,
                KeyCode::Up | KeyCode::Char('k') => self.settings.dropdown_move_up(),
                KeyCode::Down | KeyCode::Char('j') => self.settings.dropdown_move_down(),
                KeyCode::Enter => {
                    self.settings.dropdown_confirm();
                }
                _ => {}
            }
            return;
        }

        // If editing a field
        if self.settings.editing.is_some() {
            match code {
                KeyCode::Esc => self.settings.cancel_editing(),
                KeyCode::Enter => self.settings.finish_editing(),
                KeyCode::Left => self.settings.cursor_left(),
                KeyCode::Right => self.settings.cursor_right(),
                KeyCode::Home => self.settings.cursor_home(),
                KeyCode::End => self.settings.cursor_end(),
                KeyCode::Backspace => self.settings.delete_before_cursor(),
                KeyCode::Delete => self.settings.delete_at_cursor(),
                KeyCode::Char(c) => {
                    let is_paste = (modifiers.contains(KeyModifiers::CONTROL) && c == 'v')
                        || (modifiers.contains(KeyModifiers::SUPER) && c == 'v');
                    if is_paste {
                        if let Some(text) = crate::clipboard::paste_from_clipboard() {
                            self.settings.insert_str(&text);
                        }
                    } else if modifiers.contains(KeyModifiers::CONTROL) && c == 'c' {
                        self.settings.cancel_editing();
                    } else if !modifiers.contains(KeyModifiers::CONTROL | KeyModifiers::SUPER) {
                        self.settings.insert_char(c);
                    }
                }
                _ => {}
            }
            return;
        }

        match code {
            KeyCode::Esc => {
                // Auto-save changes before closing
                if self.settings.has_changes {
                    self.settings.apply_to_config(&mut self.config);
                    if let Err(e) = crate::config::save_config(&self.config) {
                        crate::update::log_update(&format!(
                            "[file_ops] Failed to save config: {}",
                            e
                        ));
                    }
                }
                self.settings.close();
            }
            KeyCode::Tab => {
                self.settings.next_category();
            }
            KeyCode::BackTab => {
                self.settings.prev_category();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.settings.move_up();
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.settings.move_down();
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                // Check if "Check for Updates" is selected
                if self.settings.is_check_updates_selected() {
                    self.settings.close();
                    self.trigger_update_check();
                } else {
                    self.settings.toggle_or_select();
                }
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                // Save and close
                if self.settings.has_changes {
                    self.settings.apply_to_config(&mut self.config);
                    if let Err(e) = crate::config::save_config(&self.config) {
                        crate::update::log_update(&format!(
                            "[file_ops] Failed to save config: {}",
                            e
                        ));
                    }
                }
                self.settings.close();
            }
            _ => {}
        }
    }
}

// --- Unit tests for batch export helpers ---

/// Why a copy, move or rename must not proceed to `target`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetConflict {
    /// `source` and `target` resolve to the same file: the copy dialog was
    /// confirmed with its pre-filled current directory, or a case-only rename
    /// on a case-insensitive file system.
    SameFile,
    /// A different entry already exists at `target`.
    Exists,
}

impl TargetConflict {
    pub(crate) fn message(self, verb: &str, target: &std::path::Path) -> String {
        match self {
            TargetConflict::SameFile => {
                format!("{} failed: source and target are the same file", verb)
            }
            TargetConflict::Exists => {
                format!("{} failed: {} already exists", verb, target.display())
            }
        }
    }
}

/// Check `target` before copying, moving or renaming `source` onto it.
///
/// `None` means the operation may proceed. `fs::copy(a, a)` truncates `a` to
/// zero bytes and `fs::rename` replaces an existing target silently, so both
/// cases are caught here instead of in the file system.
pub(crate) fn target_conflict(
    source: &std::path::Path,
    target: &std::path::Path,
) -> Option<TargetConflict> {
    // `symlink_metadata` also sees dangling symlinks, which `exists()` misses.
    if target.symlink_metadata().is_err() {
        return None;
    }
    match (source.canonicalize(), target.canonicalize()) {
        (Ok(a), Ok(b)) if a == b => Some(TargetConflict::SameFile),
        _ => Some(TargetConflict::Exists),
    }
}

/// The first free `<stem> - Duplikat <n><ext>` in `parent`.
///
/// A dangling symlink counts as taken: `exists()` would call it free, and the
/// copy would then create the file the link points to, outside the project.
fn free_duplicate_path(source: &std::path::Path, parent: &std::path::Path) -> std::path::PathBuf {
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = source
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut counter = 1;
    loop {
        let path = parent.join(format!("{} - Duplikat {}{}", stem, counter, ext));
        if path.symlink_metadata().is_err() {
            return path;
        }
        counter += 1;
    }
}

#[cfg(test)]
mod duplicate_tests {
    use super::free_duplicate_path;

    #[test]
    fn counts_up_past_existing_files() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.txt");
        assert_eq!(
            free_duplicate_path(&src, dir.path()),
            dir.path().join("a - Duplikat 1.txt")
        );
        std::fs::write(dir.path().join("a - Duplikat 1.txt"), "").unwrap();
        assert_eq!(
            free_duplicate_path(&src, dir.path()),
            dir.path().join("a - Duplikat 2.txt")
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_symlink_is_not_free() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("a - Duplikat 1.txt");
        std::os::unix::fs::symlink(dir.path().join("outside"), &link).unwrap();
        assert_eq!(
            free_duplicate_path(&dir.path().join("a.txt"), dir.path()),
            dir.path().join("a - Duplikat 2.txt")
        );
    }
}

#[cfg(test)]
mod batch_export_tests {
    use std::path::{Path, PathBuf};

    /// The same filter predicate used in start_batch_export — extracted as a testable fn.
    fn is_md_file(p: &Path) -> bool {
        p.is_file()
            && p.extension()
                .and_then(|x| x.to_str())
                .map(|x| {
                    matches!(
                        x.to_lowercase().as_str(),
                        "md" | "markdown" | "mdown" | "mkd"
                    )
                })
                .unwrap_or(false)
    }

    #[test]
    fn test_filter_md_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        // Create test files
        let a = dir.join("a.md");
        let b = dir.join("b.txt");
        let c = dir.join("c.MD"); // uppercase extension
        let d = dir.join("d.markdown");
        let e = dir.join("e.rs");
        for p in &[&a, &b, &c, &d, &e] {
            std::fs::write(p, "x").unwrap();
        }

        let paths: Vec<PathBuf> = vec![a.clone(), b.clone(), c.clone(), d.clone(), e.clone()];
        let filtered: Vec<&PathBuf> = paths.iter().filter(|p| is_md_file(p)).collect();

        assert!(filtered.contains(&&a), "a.md must be included");
        assert!(!filtered.contains(&&b), "b.txt must be excluded");
        assert!(filtered.contains(&&c), "c.MD (uppercase) must be included");
        assert!(filtered.contains(&&d), "d.markdown must be included");
        assert!(!filtered.contains(&&e), "e.rs must be excluded");
        assert_eq!(filtered.len(), 3, "exactly 3 md files expected");
    }

    #[test]
    fn test_batch_result_flash_format_success() {
        let b = crate::types::BatchExportResult {
            exported: 9,
            failed: vec![],
            target_dir: PathBuf::from("/tmp/test"),
        };
        let flash = if b.failed.is_empty() {
            format!("{} file(s) exported", b.exported)
        } else {
            format!("{} exported, {} failed", b.exported, b.failed.len())
        };
        assert_eq!(flash, "9 file(s) exported");
    }

    #[test]
    fn test_batch_result_flash_format_partial_failure() {
        let b = crate::types::BatchExportResult {
            exported: 7,
            failed: vec![
                (PathBuf::from("/tmp/a.md"), "err1".to_string()),
                (PathBuf::from("/tmp/b.md"), "err2".to_string()),
            ],
            target_dir: PathBuf::from("/tmp/test"),
        };
        let flash = if b.failed.is_empty() {
            format!("{} file(s) exported", b.exported)
        } else {
            format!("{} exported, {} failed", b.exported, b.failed.len())
        };
        assert_eq!(flash, "7 exported, 2 failed");
    }

    #[test]
    fn test_empty_folder_no_md_files() {
        // Verify the filter returns empty for a dir with no .md files
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(dir.join("readme.txt"), "x").unwrap();
        std::fs::write(dir.join("main.rs"), "x").unwrap();

        let md_files: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| is_md_file(p))
            .collect();

        assert!(
            md_files.is_empty(),
            "expected no md files, found: {:?}",
            md_files
        );
    }

    mod target_conflict_tests {
        use super::super::{target_conflict, TargetConflict};
        use std::fs;

        #[test]
        fn free_target_is_no_conflict() {
            let dir = tempfile::tempdir().unwrap();
            let src = dir.path().join("a.txt");
            fs::write(&src, "hello").unwrap();
            assert_eq!(target_conflict(&src, &dir.path().join("b.txt")), None);
        }

        #[test]
        fn same_file_through_another_spelling_is_detected() {
            // The copy dialog is pre-filled with the current directory, so the
            // default target is the source itself; `fs::copy(a, a)` would
            // truncate it.
            let dir = tempfile::tempdir().unwrap();
            let src = dir.path().join("a.txt");
            fs::write(&src, "hello").unwrap();
            let via_dot = dir.path().join(".").join("a.txt");
            assert_eq!(
                target_conflict(&src, &via_dot),
                Some(TargetConflict::SameFile)
            );
            assert_eq!(fs::read_to_string(&src).unwrap(), "hello");
        }

        #[test]
        fn existing_other_file_is_a_conflict() {
            let dir = tempfile::tempdir().unwrap();
            let src = dir.path().join("a.txt");
            let other = dir.path().join("b.txt");
            fs::write(&src, "a").unwrap();
            fs::write(&other, "b").unwrap();
            assert_eq!(target_conflict(&src, &other), Some(TargetConflict::Exists));
        }

        #[cfg(unix)]
        #[test]
        fn dangling_symlink_counts_as_existing() {
            let dir = tempfile::tempdir().unwrap();
            let src = dir.path().join("a.txt");
            fs::write(&src, "a").unwrap();
            let link = dir.path().join("gone");
            std::os::unix::fs::symlink(dir.path().join("missing"), &link).unwrap();
            assert_eq!(target_conflict(&src, &link), Some(TargetConflict::Exists));
        }

        #[test]
        fn messages_name_the_operation() {
            let t = std::path::Path::new("/tmp/x");
            assert!(TargetConflict::SameFile
                .message("Copy", t)
                .starts_with("Copy failed"));
            assert!(TargetConflict::Exists
                .message("Move", t)
                .contains("/tmp/x already exists"));
        }
    }
}
