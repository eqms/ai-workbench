use std::path::Path;

use crate::backend::AiBackend;
use crate::config::Config;
use crate::session::{ProjectStartup, SessionState};
use crate::terminal::PseudoTerminal;
use crate::types::{ClaudeEffort, ClaudeModel, ClaudePermissionMode, PaneId};
use crate::update::log_update;

use super::App;

/// Bundled Claude Code startup options, assembled from dialog state + config.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct StartupOptions {
    pub permission_mode: ClaudePermissionMode,
    pub model: ClaudeModel,
    pub effort: ClaudeEffort,
}

impl StartupOptions {
    /// The choices to start with: what was last confirmed in this project,
    /// otherwise the last choice made anywhere (the global config defaults).
    pub(crate) fn resolve(config: &Config, session: &SessionState, project_key: &str) -> Self {
        match session.projects.get(project_key) {
            Some(saved) => Self {
                permission_mode: saved.permission_mode,
                model: saved.model,
                effort: saved.effort,
            },
            None => Self {
                permission_mode: config
                    .claude
                    .default_permission_mode
                    .unwrap_or(ClaudePermissionMode::Default),
                model: config.claude.default_model,
                effort: config.claude.default_effort,
            },
        }
    }
}

/// Short name of a project for display: the last path component of its key.
pub(super) fn project_label(project_key: &str) -> String {
    Path::new(project_key)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| project_key.to_string())
}

impl App {
    pub(super) fn build_ai_command(
        config: &Config,
        backend: AiBackend,
        opts: &StartupOptions,
    ) -> Vec<String> {
        let backend_cmd = config.pty.command_for(backend);
        let mut cmd = if backend_cmd.is_empty() {
            // Default: use the same shell as Terminal pane
            let mut shell_cmd = vec![config.terminal.shell_path.clone()];
            shell_cmd.extend(config.terminal.shell_args.clone());
            shell_cmd
        } else {
            backend_cmd.clone()
        };

        // Claude-specific startup flags apply only in Claude mode, and only when
        // a real backend command (not the shell fallback) is used.
        if backend.supports_claude_flags() && !backend_cmd.is_empty() {
            // Permission mode
            if opts.permission_mode.is_yolo() {
                if !cmd
                    .iter()
                    .any(|a| a.contains("--dangerously-skip-permissions"))
                {
                    cmd.push("--dangerously-skip-permissions".to_string());
                }
            } else if let Some(flag_value) = opts.permission_mode.cli_flag() {
                if !cmd.iter().any(|a| a.contains("--permission-mode")) {
                    cmd.push("--permission-mode".to_string());
                    cmd.push(flag_value.to_string());
                }
            }

            // Model
            if let Some(model) = opts.model.cli_flag() {
                if !cmd.iter().any(|a| a == "--model") {
                    cmd.push("--model".to_string());
                    cmd.push(model.to_string());
                }
            }

            // Effort
            if let Some(effort) = opts.effort.cli_flag() {
                if !cmd.iter().any(|a| a == "--effort") {
                    cmd.push("--effort".to_string());
                    cmd.push(effort.to_string());
                }
            }
        }

        cmd
    }

    pub(super) fn build_agent_command(
        config: &Config,
        backend: AiBackend,
        extra_args: &[String],
    ) -> Vec<String> {
        let has_backend_command = !config.pty.command_for(backend).is_empty();
        let mut command = Self::build_ai_command(config, backend, &StartupOptions::default());
        if has_backend_command {
            command.extend(extra_args.iter().cloned());
        }
        command
    }

    /// Initialize Claude PTY with the given startup options
    pub(super) fn init_claude_pty(&mut self, opts: StartupOptions) {
        self.claude_permission_mode = opts.permission_mode;
        self.claude_pty_pending = false;

        let claude_cmd = Self::build_ai_command(&self.config, self.backend, &opts);
        self.claude_command_used = claude_cmd.join(" ");

        let cwd = self.file_browser.current_dir.clone();
        let rows = 24;
        let cols = 80;

        match PseudoTerminal::spawn(
            &claude_cmd,
            rows,
            cols,
            &cwd,
            true,
            self.config.pty.scrollback_lines,
        ) {
            Ok(pty) => {
                self.terminals.insert(PaneId::Claude, pty);
                self.claude_error = None;
            }
            Err(e) => {
                self.claude_error = Some(format!(
                    "Failed to start shell\n\nCommand: {}\n\nError: {}",
                    self.claude_command_used, e
                ));
            }
        }
    }

    /// Initialize a non-Claude AI PTY with arguments selected in its startup
    /// form. The configured command remains authoritative; form arguments are
    /// appended for this invocation only and are not persisted into config.
    pub(super) fn init_agent_pty(&mut self, extra_args: Vec<String>) {
        self.claude_pty_pending = false;
        let command = Self::build_agent_command(&self.config, self.backend, &extra_args);
        self.claude_command_used = command.join(" ");

        let cwd = self.file_browser.current_dir.clone();
        match PseudoTerminal::spawn(
            &command,
            24,
            80,
            &cwd,
            true,
            self.config.pty.scrollback_lines,
        ) {
            Ok(pty) => {
                self.terminals.insert(PaneId::Claude, pty);
                self.claude_error = None;
            }
            Err(error) => {
                self.claude_error = Some(format!(
                    "Failed to start shell\n\nCommand: {}\n\nError: {}",
                    self.claude_command_used, error
                ));
            }
        }
        self.active_pane = PaneId::Claude;
    }

    /// Startup options remembered for the launch project (see
    /// [`StartupOptions::resolve`]).
    pub(super) fn remembered_startup_options(&self) -> StartupOptions {
        StartupOptions::resolve(&self.config, &self.session, &self.project_key)
    }

    /// Enter / „Starten“ in the startup dialog: start Claude with the dialog's
    /// values and remember them for this project. They also become the global
    /// default, so a project opened for the first time starts with the most
    /// recent choice.
    pub(super) fn confirm_permission_mode_dialog(&mut self) {
        let opts = StartupOptions {
            permission_mode: self.permission_mode_dialog.selected_permission_mode(),
            model: self.permission_mode_dialog.selected_model(),
            effort: self.permission_mode_dialog.selected_effort(),
        };
        self.permission_mode_dialog.confirm();

        self.session.projects.insert(
            self.project_key.clone(),
            ProjectStartup {
                permission_mode: opts.permission_mode,
                model: opts.model,
                effort: opts.effort,
            },
        );
        crate::session::save_session(&self.session);

        self.config.claude.default_permission_mode = Some(opts.permission_mode);
        self.config.claude.default_model = opts.model;
        self.config.claude.default_effort = opts.effort;
        let _ = crate::config::save_config(&self.config);

        if self.claude_pty_pending {
            self.init_claude_pty(opts);
        }
        self.active_pane = PaneId::Claude;
    }

    /// Esc / „Standard“ in the startup dialog: start Claude with the remembered
    /// values, without saving anything.
    pub(super) fn cancel_permission_mode_dialog(&mut self) {
        self.permission_mode_dialog.close();
        if self.claude_pty_pending {
            let opts = self.remembered_startup_options();
            self.init_claude_pty(opts);
        }
        self.active_pane = PaneId::Claude;
    }

    /// Initialize Claude PTY after wizard completion
    /// Shows permission mode dialog if configured, otherwise starts Claude directly
    pub(super) fn init_claude_after_wizard(&mut self) {
        // Remove existing Claude PTY (started with pre-wizard config)
        self.terminals.remove(&PaneId::Claude);
        self.claude_error = None;

        let should_show_permission_dialog =
            self.backend.supports_claude_flags() && self.config.claude.show_permission_dialog;

        if should_show_permission_dialog {
            self.claude_pty_pending = true;
            let opts = self.remembered_startup_options();
            self.permission_mode_dialog
                .open_with_defaults(opts, project_label(&self.project_key));
        } else if self.backend.supports_claude_flags() {
            let opts = self.remembered_startup_options();
            self.init_claude_pty(opts);
            self.active_pane = PaneId::Claude;
        } else {
            self.claude_pty_pending = true;
            self.agent_startup.open(self.backend);
        }
    }

    /// Switch the AI backend to `target`, persist the choice to the session,
    /// and respawn the AI pane using the new backend. Invoked from the F8
    /// backend-selection menu on confirm (Enter). A switch to the already-active
    /// backend still respawns the pane (acts as a restart). The respawn reuses
    /// [`Self::init_claude_after_wizard`], which shows the Claude startup dialog
    /// only when switching to Claude with `show_permission_dialog` enabled, and
    /// otherwise opens the selected backend's sectioned startup dialog.
    pub(super) fn apply_ai_backend(&mut self, target: crate::backend::AiBackend) {
        self.backend = target;
        self.session.last_backend = target;
        crate::session::save_session(&self.session);

        self.init_claude_after_wizard();

        // Footer confirmation (reuses the 2 s copy-flash channel).
        self.copy_flash_message = Some(format!("Backend: {}", target.short_label()));
        self.last_copy_time = Some(std::time::Instant::now());
    }

    /// Cancel the backend-selection menu, whatever the input path — `Esc` or a
    /// click outside the menu.
    ///
    /// Cancelling an F8 switch is nothing but closing the menu. Cancelling the
    /// *initial* launcher is not: no AI PTY has been spawned at that point
    /// (`App::new` deliberately waits for the chooser), so merely closing the
    /// menu leaves the AI pane without a terminal for the rest of the session.
    /// The startup cancel therefore still applies the current backend — the
    /// same "cancel means keep what was configured" semantics the permission
    /// dialog uses.
    ///
    /// Keyboard and mouse must call *this*, never `backend_switch.close()`
    /// directly: the two paths drifted apart once already, and only the
    /// keyboard side carried the startup branch.
    pub(super) fn cancel_backend_switch(&mut self) {
        let was_startup = self.backend_switch.startup;
        let target = self.backend;
        self.backend_switch.close();
        if was_startup {
            self.persist_launcher_remember();
            self.apply_ai_backend(target);
        }
    }

    /// Confirm the backend-selection menu (Enter): apply the highlighted
    /// backend, and in the startup launcher honour the "remember" checkbox.
    pub(super) fn confirm_backend_switch(&mut self) {
        let target = self.backend_switch.selected_backend();
        let was_startup = self.backend_switch.startup;
        self.backend_switch.close();
        if was_startup {
            self.persist_launcher_remember();
        }
        self.apply_ai_backend(target);
    }

    /// If "remember choice" was ticked in the startup launcher, turn the
    /// launcher off for future starts. The backend itself is already persisted
    /// as `session.last_backend` by [`Self::apply_ai_backend`], which is what a
    /// start without the launcher resumes. Re-enabled in Settings → General.
    fn persist_launcher_remember(&mut self) {
        if !self.backend_switch.remember {
            return;
        }
        self.config.ui.choose_backend_at_startup = false;
        if let Err(e) = crate::config::save_config(&self.config) {
            log_update(&format!("launcher: could not save remember choice: {e}"));
        }
    }

    /// Sync directory to Terminal pane only (not Claude - Claude only gets cd at startup)
    pub(super) fn sync_terminals(&mut self) {
        let path_str = self.file_browser.current_dir.to_string_lossy();
        match quote_path_for_cd(&path_str) {
            Some(cmd) => {
                // Only sync to Terminal, not Claude (Claude should keep its initial directory)
                if let Some(pty) = self.terminals.get_mut(&PaneId::Terminal) {
                    let _ = pty.write_input(cmd.as_bytes());
                }
            }
            None => {
                log_update(&format!(
                    "sync_terminals: skipping unquotable path: {:?}",
                    self.file_browser.current_dir
                ));
            }
        }
    }

    /// Send cd command to a specific terminal pane
    pub(super) fn sync_terminal_to_current_dir(&mut self, pane: PaneId) {
        let path_str = self.file_browser.current_dir.to_string_lossy();
        match quote_path_for_cd(&path_str) {
            Some(cmd) => {
                if let Some(pty) = self.terminals.get_mut(&pane) {
                    let _ = pty.write_input(cmd.as_bytes());
                }
            }
            None => {
                log_update(&format!(
                    "sync_terminals: skipping unquotable path: {:?}",
                    self.file_browser.current_dir
                ));
            }
        }
    }

    /// Ensure a PTY exists for the given pane. Used for lazy-init of LazyGit/Terminal.
    ///
    /// - No-op if a PTY for `pane_id` is already in `terminals`.
    /// - For `PaneId::Terminal` and `PaneId::LazyGit`: spawns a new PTY in the
    ///   current file-browser directory; on failure stores the error message in
    ///   `terminal_error` / `lazygit_error` (rendered in `terminal_pane.rs`).
    /// - For other pane IDs: no-op (Claude has its own dedicated init paths via
    ///   `init_claude_pty` / `init_claude_after_wizard`).
    pub(super) fn ensure_pty_for_pane(&mut self, pane_id: PaneId) {
        if self.terminals.contains_key(&pane_id) {
            return;
        }

        let cwd = self.file_browser.current_dir.clone();
        let rows = 24;
        let cols = 80;

        let cmd = match pane_id {
            PaneId::Terminal => {
                let mut c = vec![self.config.terminal.shell_path.clone()];
                c.extend(self.config.terminal.shell_args.clone());
                c
            }
            PaneId::LazyGit => {
                if self.config.pty.lazygit_command.is_empty() {
                    vec!["lazygit".to_string()]
                } else {
                    self.config.pty.lazygit_command.clone()
                }
            }
            _ => return,
        };

        match PseudoTerminal::new(&cmd, rows, cols, &cwd, self.config.pty.scrollback_lines) {
            Ok(pty) => {
                self.terminals.insert(pane_id, pty);
                match pane_id {
                    PaneId::Terminal => self.terminal_error = None,
                    PaneId::LazyGit => self.lazygit_error = None,
                    _ => {}
                }
            }
            Err(e) => {
                let msg = format!(
                    "Failed to start {}\n\nCommand: {}\n\nError: {}",
                    if pane_id == PaneId::Terminal {
                        "shell"
                    } else {
                        "LazyGit"
                    },
                    cmd.join(" "),
                    e
                );
                match pane_id {
                    PaneId::Terminal => self.terminal_error = Some(msg),
                    PaneId::LazyGit => self.lazygit_error = Some(msg),
                    _ => {}
                }
            }
        }
    }

    /// Restart LazyGit PTY in current directory
    pub(super) fn restart_lazygit_in_current_dir(&mut self) {
        let cwd = self.file_browser.current_dir.clone();
        // Use default size, will be resized on first draw
        let rows = 24;
        let cols = 80;

        // Get lazygit command from config
        let lazygit_cmd = if self.config.pty.lazygit_command.is_empty() {
            vec!["lazygit".to_string()]
        } else {
            self.config.pty.lazygit_command.clone()
        };

        // Remove old PTY
        self.terminals.remove(&PaneId::LazyGit);

        // Create new PTY in current directory
        if let Ok(pty) = PseudoTerminal::new(
            &lazygit_cmd,
            rows,
            cols,
            &cwd,
            self.config.pty.scrollback_lines,
        ) {
            self.terminals.insert(PaneId::LazyGit, pty);
        }
    }

    pub(super) fn check_and_restart_exited_ptys(&mut self) {
        // Skip if auto-restart is disabled
        if !self.config.pty.auto_restart {
            return;
        }

        let cwd = self.file_browser.current_dir.clone();
        let rows = 24;
        let cols = 80;

        // Check each terminal PTY
        let panes_to_restart: Vec<PaneId> = self
            .terminals
            .iter()
            .filter(|(_, pty)| pty.has_exited())
            .map(|(id, _)| *id)
            .collect();

        for pane_id in panes_to_restart {
            // Skip restart for hidden lazy-init panes — leave the dead PTY removed
            // so the slot stays empty until the user toggles the pane visible again.
            let is_visible = match pane_id {
                PaneId::LazyGit => self.show_lazygit,
                PaneId::Terminal => self.show_terminal,
                PaneId::Claude => true,
                _ => false,
            };
            if !is_visible {
                self.terminals.remove(&pane_id);
                continue;
            }

            // Remove the old PTY
            self.terminals.remove(&pane_id);

            // Determine the command to restart based on pane type
            let cmd = match pane_id {
                PaneId::Claude => {
                    let backend_cmd = self.config.pty.command_for(self.backend);
                    if backend_cmd.is_empty() {
                        let mut cmd = vec![self.config.terminal.shell_path.clone()];
                        cmd.extend(self.config.terminal.shell_args.clone());
                        cmd
                    } else {
                        backend_cmd.clone()
                    }
                }
                PaneId::LazyGit => {
                    if self.config.pty.lazygit_command.is_empty() {
                        vec!["lazygit".to_string()]
                    } else {
                        self.config.pty.lazygit_command.clone()
                    }
                }
                PaneId::Terminal => {
                    let mut cmd = vec![self.config.terminal.shell_path.clone()];
                    cmd.extend(self.config.terminal.shell_args.clone());
                    cmd
                }
                _ => continue, // Skip non-terminal panes
            };

            // Start a fresh shell/process
            if let Ok(new_pty) = PseudoTerminal::spawn(
                &cmd,
                rows,
                cols,
                &cwd,
                pane_id == PaneId::Claude,
                self.config.pty.scrollback_lines,
            ) {
                self.terminals.insert(pane_id, new_pty);
            }
        }
    }

    /// Restart a single PTY (manual restart when auto_restart is disabled)
    pub(super) fn restart_single_pty(&mut self, pane_id: PaneId) {
        // Don't restart hidden lazy-init panes — they will be re-spawned by
        // ensure_pty_for_pane() the next time the user toggles them visible.
        let is_visible = match pane_id {
            PaneId::LazyGit => self.show_lazygit,
            PaneId::Terminal => self.show_terminal,
            PaneId::Claude => true,
            _ => false,
        };
        if !is_visible {
            self.terminals.remove(&pane_id);
            return;
        }

        let cwd = self.file_browser.current_dir.clone();
        let rows = 24;
        let cols = 80;

        // Remove the old PTY
        self.terminals.remove(&pane_id);

        // Determine the command to restart based on pane type
        let cmd = match pane_id {
            PaneId::Claude => {
                let backend_cmd = self.config.pty.command_for(self.backend);
                if backend_cmd.is_empty() {
                    let mut cmd = vec![self.config.terminal.shell_path.clone()];
                    cmd.extend(self.config.terminal.shell_args.clone());
                    cmd
                } else {
                    backend_cmd.clone()
                }
            }
            PaneId::LazyGit => {
                if self.config.pty.lazygit_command.is_empty() {
                    vec!["lazygit".to_string()]
                } else {
                    self.config.pty.lazygit_command.clone()
                }
            }
            PaneId::Terminal => {
                let mut cmd = vec![self.config.terminal.shell_path.clone()];
                cmd.extend(self.config.terminal.shell_args.clone());
                cmd
            }
            _ => return, // Skip non-terminal panes
        };

        // Start a fresh shell/process
        if let Ok(new_pty) = PseudoTerminal::spawn(
            &cmd,
            rows,
            cols,
            &cwd,
            pane_id == PaneId::Claude,
            self.config.pty.scrollback_lines,
        ) {
            self.terminals.insert(pane_id, new_pty);
        }
    }

    /// Insert file path at cursor in target terminal pane
    pub(super) fn insert_path_at_cursor(&mut self, target: PaneId, path: &Path) {
        if let Some(pty) = self.terminals.get_mut(&target) {
            let path_str = path.to_string_lossy();
            // Never write a raw, unquoted path — it could execute shell
            // metacharacters — nor one carrying control characters.
            let Some(escaped) = quote_path_for_pty(&path_str) else {
                log_update(&format!(
                    "insert_path_at_cursor: skipping unsafe path: {:?}",
                    path
                ));
                return;
            };
            // Write to PTY (no newline - just insert the path)
            let _ = pty.write_input(escaped.as_bytes());
        }
    }
}

/// Shell-quote a filesystem path that is about to be typed into a PTY.
///
/// Returns `None` when the path contains any control character (which
/// includes NUL). Quoting does not protect against those: the shell's line
/// editor acts on Ctrl-U, Ctrl-C or ESC sequences as keystrokes before the
/// quotes are ever parsed, so a directory named `x<Ctrl-U>touch /tmp/pwn #`
/// would run a command. Callers that receive `None` must **not** fall back to
/// the raw path; they should log and skip instead.
fn quote_path_for_pty(path_str: &str) -> Option<String> {
    if path_str.chars().any(char::is_control) {
        return None;
    }
    shlex::try_quote(path_str).ok().map(|q| q.into_owned())
}

/// Build the `cd` command for a PTY, or `None` if the path is unsafe to type
/// (see [`quote_path_for_pty`]).
fn quote_path_for_cd(path_str: &str) -> Option<String> {
    quote_path_for_pty(path_str).map(|q| format!("cd {q}\r"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn test_quote_path_for_cd_handles_spaces() {
        let result = quote_path_for_cd("/home/user/my project");
        assert!(result.is_some(), "space path must be quotable");
        let cmd = result.unwrap();
        assert!(cmd.starts_with("cd "), "must start with cd");
        assert!(cmd.ends_with('\r'), "must end with CR");
        // shlex quotes spaces with single quotes
        assert!(
            cmd.contains('\'') || cmd.contains('"'),
            "spaces must be quoted: {cmd}"
        );
    }

    #[test]
    fn test_quote_path_for_cd_simple_path() {
        let result = quote_path_for_cd("/home/user/projects");
        assert_eq!(result, Some("cd /home/user/projects\r".to_string()));
    }

    #[test]
    fn test_quote_path_rejects_control_characters() {
        // Ctrl-U kills the line in readline/zle/fish before the quotes are
        // parsed, so the remainder would run as a command.
        for path in [
            "/tmp/x\x15touch /tmp/pwn #",
            "/tmp/x\x03y",
            "/tmp/x\x1b[Ay",
            "/tmp/x\ry",
            "/tmp/x\ny",
            "/tmp/x\u{9b}y",
            "/tmp/x\0y",
        ] {
            assert_eq!(quote_path_for_cd(path), None, "{path:?}");
            assert_eq!(quote_path_for_pty(path), None, "{path:?}");
        }
    }

    #[test]
    fn test_quote_path_keeps_unicode_and_metacharacters_quoted() {
        let cmd = quote_path_for_cd("/tmp/Größe $(id) `x`; \"q\"").unwrap();
        assert!(cmd.starts_with("cd '"), "{cmd}");
        assert!(cmd.contains("Größe"), "{cmd}");
    }

    fn config_with_claude_command() -> Config {
        let mut cfg = Config::default();
        cfg.pty.claude_command = vec!["claude".to_string()];
        cfg
    }

    fn base_opts() -> StartupOptions {
        StartupOptions {
            permission_mode: ClaudePermissionMode::Default,
            model: ClaudeModel::Unset,
            effort: ClaudeEffort::Unset,
        }
    }

    #[test]
    fn test_build_command_shell_fallback_adds_no_flags() {
        // When the backend command is empty, the shell fallback is used and no
        // Claude flags are appended.
        let mut cfg = Config::default();
        cfg.pty.claude_command = vec![]; // force shell fallback
        let mut opts = base_opts();
        opts.permission_mode = ClaudePermissionMode::Auto;
        opts.model = ClaudeModel::Sonnet;
        let cmd = App::build_ai_command(&cfg, AiBackend::Claude, &opts);
        assert!(!cmd.iter().any(|a| a == "--permission-mode"));
        assert!(!cmd.iter().any(|a| a == "--model"));
    }

    #[test]
    fn test_build_command_auto_mode() {
        let cfg = config_with_claude_command();
        let mut opts = base_opts();
        opts.permission_mode = ClaudePermissionMode::Auto;
        let cmd = App::build_ai_command(&cfg, AiBackend::Claude, &opts);
        assert!(cmd.contains(&"--permission-mode".to_string()));
        assert!(cmd.contains(&"auto".to_string()));
    }

    #[test]
    fn test_build_command_with_model() {
        let cfg = config_with_claude_command();
        let mut opts = base_opts();
        opts.model = ClaudeModel::Sonnet;
        let cmd = App::build_ai_command(&cfg, AiBackend::Claude, &opts);
        assert!(cmd.contains(&"--model".to_string()));
        assert!(cmd.contains(&"sonnet".to_string()));
    }

    #[test]
    fn test_build_command_with_effort() {
        let cfg = config_with_claude_command();
        let mut opts = base_opts();
        opts.effort = ClaudeEffort::High;
        let cmd = App::build_ai_command(&cfg, AiBackend::Claude, &opts);
        assert!(cmd.contains(&"--effort".to_string()));
        assert!(cmd.contains(&"high".to_string()));
    }

    #[test]
    fn test_build_command_yolo_mode_uses_dangerously_skip() {
        let cfg = config_with_claude_command();
        let mut opts = base_opts();
        opts.permission_mode = ClaudePermissionMode::DangerouslySkipPermissions;
        let cmd = App::build_ai_command(&cfg, AiBackend::Claude, &opts);
        assert!(cmd.contains(&"--dangerously-skip-permissions".to_string()));
        assert!(!cmd.iter().any(|a| a == "--permission-mode"));
    }

    #[test]
    fn test_build_command_empty_values_do_not_emit_flags() {
        let cfg = config_with_claude_command();
        let opts = base_opts(); // all empty/Unset/false
        let cmd = App::build_ai_command(&cfg, AiBackend::Claude, &opts);
        assert!(!cmd.iter().any(|a| a == "--model"));
        assert!(!cmd.iter().any(|a| a == "--effort"));
        assert!(!cmd.iter().any(|a| a == "--name"));
        assert!(!cmd.iter().any(|a| a == "--worktree"));
    }

    #[test]
    fn test_build_command_all_flags_combined() {
        let cfg = config_with_claude_command();
        let opts = StartupOptions {
            permission_mode: ClaudePermissionMode::Auto,
            model: ClaudeModel::Opus,
            effort: ClaudeEffort::Max,
        };
        let cmd = App::build_ai_command(&cfg, AiBackend::Claude, &opts);
        assert_eq!(cmd[0], "claude");
        assert!(cmd.contains(&"--permission-mode".to_string()));
        assert!(cmd.contains(&"auto".to_string()));
        assert!(cmd.contains(&"--model".to_string()));
        assert!(cmd.contains(&"opus".to_string()));
        assert!(cmd.contains(&"--effort".to_string()));
        assert!(cmd.contains(&"max".to_string()));
    }

    #[test]
    fn resolve_prefers_the_project_choice_over_the_global_default() {
        let mut cfg = Config::default();
        cfg.claude.default_permission_mode = Some(ClaudePermissionMode::Plan);
        cfg.claude.default_model = ClaudeModel::Sonnet;
        let mut session = SessionState::default();
        session.projects.insert(
            "/work/alpha".to_string(),
            ProjectStartup {
                permission_mode: ClaudePermissionMode::Auto,
                model: ClaudeModel::Opus,
                effort: ClaudeEffort::High,
            },
        );

        let alpha = StartupOptions::resolve(&cfg, &session, "/work/alpha");
        assert_eq!(alpha.permission_mode, ClaudePermissionMode::Auto);
        assert_eq!(alpha.model, ClaudeModel::Opus);
        assert_eq!(alpha.effort, ClaudeEffort::High);

        // A project without its own entry falls back to the global default.
        let beta = StartupOptions::resolve(&cfg, &session, "/work/beta");
        assert_eq!(beta.permission_mode, ClaudePermissionMode::Plan);
        assert_eq!(beta.model, ClaudeModel::Sonnet);
        assert_eq!(beta.effort, ClaudeEffort::Unset);
    }

    #[test]
    fn resolve_without_any_saved_choice_uses_default_mode() {
        let opts = StartupOptions::resolve(&Config::default(), &SessionState::default(), "/x");
        assert_eq!(opts.permission_mode, ClaudePermissionMode::Default);
    }

    #[test]
    fn project_label_is_the_last_path_component() {
        assert_eq!(
            project_label("/Users/me/gitbase/ai-workbench"),
            "ai-workbench"
        );
        assert_eq!(project_label("/"), "/");
    }

    #[test]
    fn test_opencode_backend_uses_own_command_without_claude_flags() {
        let cfg = Config::default();
        let opts = StartupOptions {
            permission_mode: ClaudePermissionMode::Auto,
            model: ClaudeModel::Opus,
            effort: ClaudeEffort::High,
        };
        let cmd = App::build_ai_command(&cfg, AiBackend::OpenCode, &opts);
        assert_eq!(cmd[0], "opencode");
        // Claude-only flags must never leak into non-Claude backends.
        assert!(!cmd.iter().any(|a| a == "--permission-mode"));
        assert!(!cmd.iter().any(|a| a == "--model"));
        assert!(!cmd.iter().any(|a| a == "--effort"));
    }

    #[test]
    fn test_pi_backend_uses_own_command() {
        let cfg = Config::default();
        let cmd = App::build_ai_command(&cfg, AiBackend::Pi, &base_opts());
        assert_eq!(cmd[0], "pi");
    }

    #[test]
    fn test_codex_backend_uses_own_command_without_claude_flags() {
        let cfg = Config::default();
        let opts = StartupOptions {
            permission_mode: ClaudePermissionMode::Auto,
            model: ClaudeModel::Opus,
            effort: ClaudeEffort::High,
        };
        let cmd = App::build_ai_command(&cfg, AiBackend::Codex, &opts);
        assert_eq!(cmd[0], "codex");
        // Claude-only flags must never leak into non-Claude backends.
        assert!(!cmd.iter().any(|a| a == "--permission-mode"));
        assert!(!cmd.iter().any(|a| a == "--model"));
        assert!(!cmd.iter().any(|a| a == "--effort"));
    }

    #[test]
    fn test_antigravity_backend_uses_agy_command() {
        let cfg = Config::default();
        let cmd = App::build_ai_command(&cfg, AiBackend::Antigravity, &base_opts());
        assert_eq!(cmd, ["agy"]);
    }

    #[test]
    fn test_agent_profile_args_are_appended_for_one_invocation() {
        let cfg = Config::default();
        let args = vec!["--sandbox".to_string(), "read-only".to_string()];
        let cmd = App::build_agent_command(&cfg, AiBackend::Codex, &args);
        assert_eq!(cmd, ["codex", "--sandbox", "read-only"]);
        assert_eq!(cfg.pty.codex_command, ["codex"]);
    }

    #[test]
    fn test_profile_args_do_not_leak_into_shell_fallback() {
        let mut cfg = Config::default();
        cfg.pty.pi_command.clear();
        let cmd = App::build_agent_command(&cfg, AiBackend::Pi, &["--continue".to_string()]);
        assert_eq!(cmd[0], cfg.terminal.shell_path);
        assert!(!cmd.iter().any(|arg| arg == "--continue"));
    }

    #[test]
    fn test_ollama_opencode_backend_uses_configured_command() {
        let mut cfg = Config::default();
        cfg.pty.ollama_opencode_command = vec![
            "ollama".to_string(),
            "launch".to_string(),
            "opencode".to_string(),
            "--model".to_string(),
            "kimi-k2.7-code:cloud".to_string(),
        ];
        let opts = base_opts();
        let cmd = App::build_ai_command(&cfg, AiBackend::OllamaOpenCode, &opts);
        assert_eq!(cmd[0], "ollama");
        assert!(cmd.contains(&"launch".to_string()));
        assert!(cmd.contains(&"opencode".to_string()));
        assert!(cmd.contains(&"--model".to_string()));
        assert!(cmd.contains(&"kimi-k2.7-code:cloud".to_string()));
        assert!(!cmd.iter().any(|a| a == "--permission-mode"));
    }

    #[test]
    fn test_ollama_pi_backend_uses_configured_command() {
        let mut cfg = Config::default();
        cfg.pty.ollama_pi_command = vec![
            "ollama".to_string(),
            "launch".to_string(),
            "pi".to_string(),
            "--model".to_string(),
            "qwen3.5:cloud".to_string(),
        ];
        let opts = base_opts();
        let cmd = App::build_ai_command(&cfg, AiBackend::OllamaPi, &opts);
        assert_eq!(cmd[0], "ollama");
        assert!(cmd.contains(&"launch".to_string()));
        assert!(cmd.contains(&"pi".to_string()));
        assert!(cmd.contains(&"--model".to_string()));
        assert!(cmd.contains(&"qwen3.5:cloud".to_string()));
        assert!(!cmd.iter().any(|a| a == "--permission-mode"));
    }
}
