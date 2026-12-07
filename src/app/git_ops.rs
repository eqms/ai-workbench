use crate::git;
use crate::types::{GitRemoteCheckResult, PaneId};
use crate::ui;

use super::{App, JobState, PollOutcome};

impl App {
    pub(super) fn check_repo_change(&mut self) {
        // Find current repo root
        let current_repo = git::find_repo_root(&self.file_browser.current_dir);

        // Check if repo changed
        let repo_changed = match (&current_repo, &self.git_remote.last_repo_root) {
            (Some(curr), Some(last)) => curr != last,
            (Some(_), None) => true,  // Entered a repo
            (None, Some(_)) => false, // Left a repo, don't check
            (None, None) => false,    // Still no repo
        };

        // Auto-fetch is opt-in: `git fetch` executes the target repository's own
        // config (`remote.<n>.url = ext::…`, `core.sshCommand`, …), so firing it
        // on mere navigation would let any browsed directory run code. Local
        // status colors below do not need the network and stay unconditional.
        if repo_changed && self.config.git.auto_fetch {
            if let Some(repo_root) = &current_repo {
                self.start_remote_check(repo_root);
            }
        }

        // Update last repo
        self.git_remote.last_repo_root = current_repo;
    }

    /// Fetch `repo_root` in the background and compare it with its upstream.
    /// The result is picked up by [`Self::poll_git_check`].
    fn start_remote_check(&mut self, repo_root: &std::path::Path) {
        if self.git_remote.checking {
            return;
        }
        if let Some(branch) = git::get_current_branch(repo_root) {
            self.git_remote.checking = true;
            self.git_remote.checking_repo_root = Some(repo_root.to_path_buf());
            self.git_check_job =
                JobState::running(git::check_remote_changes_async(repo_root, &branch));
        }
    }

    /// Check the launch directory's repository once, right at startup.
    ///
    /// Opt-in via `git.check_on_startup`. Unlike `git.auto_fetch` this never
    /// follows navigation: only the directory the workbench was started in is
    /// fetched, exactly once. Marking the repository as seen keeps `auto_fetch`
    /// from fetching it a second time on the first navigation.
    pub(super) fn start_startup_remote_check(&mut self) {
        if !self.config.git.check_on_startup {
            return;
        }
        let Some(repo_root) = git::find_repo_root(&self.file_browser.root_dir) else {
            return;
        };
        self.start_remote_check(&repo_root);
        self.git_remote.last_repo_root = Some(repo_root);
    }

    /// Whether an overlay is up that the pull dialog must not interrupt. The
    /// confirm dialog takes keyboard priority over the startup overlays but is
    /// drawn beneath them, so showing it early would swallow keys invisibly.
    fn pull_dialog_must_wait(&self) -> bool {
        self.intro.visible
            || self.agent_startup.visible
            || self.claude_startup.visible
            || self.permission_mode_dialog.visible
            || self.backend_switch.visible
            || self.export_select.visible
            || self.copy_range.visible
            || self.wizard.visible
            || self.settings.visible
            || self.update_state.show_dialog
            || self.dialog.is_active()
    }

    /// Add selected file/folder to .gitignore and open it in editor
    pub(super) fn add_to_gitignore(&mut self, path: &std::path::Path) {
        use std::fs::OpenOptions;
        use std::io::Write;

        // 1. Find .gitignore path (in Git root or current dir)
        let gitignore_path = if let Some(repo_root) = &self.file_browser.repo_root {
            repo_root.join(".gitignore")
        } else {
            // Outside a repository the entry belongs next to the ignored path,
            // not into wherever a directory was last expanded.
            path.parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| self.file_browser.current_dir.clone())
                .join(".gitignore")
        };

        // 2. Compute relative path from repo root (or just filename)
        let relative_path = if let Some(repo_root) = &self.file_browser.repo_root {
            path.strip_prefix(repo_root)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| {
                    path.file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default()
                })
        } else {
            path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        };

        // Skip if empty
        if relative_path.is_empty() {
            return;
        }

        // 3. Append entry to .gitignore
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&gitignore_path)
        {
            // Add newline before entry if file exists and doesn't end with newline
            if gitignore_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&gitignore_path) {
                    if !content.is_empty() && !content.ends_with('\n') {
                        let _ = writeln!(file);
                    }
                }
            }

            // Add the path (with trailing slash for directories)
            if path.is_dir() {
                let _ = writeln!(file, "{}/", relative_path);
            } else {
                let _ = writeln!(file, "{}", relative_path);
            }
        }

        // 4. Open .gitignore in preview and enter edit mode
        self.preview.load_file(gitignore_path, &self.syntax_manager);
        self.preview.enter_edit_mode();
        self.active_pane = PaneId::Preview;

        // 5. Scroll to bottom to show new entry
        if let Some(editor) = &mut self.preview.editor {
            let line_count = editor.lines().len();
            if line_count > 0 {
                editor.move_cursor(tui_textarea::CursorMove::Jump((line_count - 1) as u16, 0));
            }
        }

        // 6. Refresh file browser to update git status
        self.file_browser.refresh();
    }

    /// Poll for git remote check results and show dialog if needed
    pub(super) fn poll_git_check(&mut self) {
        // Leave a finished result in the channel until the screen is free.
        if self.git_remote.checking && self.pull_dialog_must_wait() {
            return;
        }
        let result = match self.git_check_job.poll() {
            PollOutcome::Ready(result) => result,
            // Disconnected: worker thread panicked or returned early; silently
            // reset state so the next check_repo_change() can try again.
            PollOutcome::Disconnected => {
                self.git_remote.checking = false;
                return;
            }
            PollOutcome::Pending => return,
        };

        self.git_remote.checking = false;

        match result {
            GitRemoteCheckResult::RemoteAhead {
                commits_ahead,
                branch,
            } => {
                // Show pull confirmation dialog — for the repository that was
                // checked, which need not be the one the browser is in by now.
                if let Some(repo_root) = self.git_remote.checking_repo_root.take() {
                    use ui::dialog::{DialogAction, DialogType};
                    self.dialog.dialog_type = DialogType::Confirm {
                        title: "Git Pull".to_string(),
                        message: format!(
                            "Branch '{}' is {} commit{} behind remote. Pull now?",
                            branch,
                            commits_ahead,
                            if commits_ahead == 1 { "" } else { "s" }
                        ),
                        action: DialogAction::GitPull { repo_root },
                    };
                }
            }
            GitRemoteCheckResult::UpToDate => {
                // No action needed
            }
            GitRemoteCheckResult::Error(_err) => {
                // Silently ignore errors (no network, no remote, etc.)
            }
        }
    }
}
