mod clipboard;
mod copy_dialog;
mod daily_claude;
mod dependency_check;
mod drawing;
mod file_ops;
mod git_ops;
mod job_state;
mod keyboard;
mod mouse;
pub(crate) mod pty;
mod reader_view;
mod ssh_paste;
mod update;

pub(crate) use job_state::{JobState, PollOutcome};

use anyhow::Result;
use crossterm::event::{self, Event};
use ratatui::{layout::Rect, DefaultTerminal};
use std::collections::HashMap;

use crate::backend::AiBackend;
use crate::config::Config;
use crate::session::SessionState;
use crate::terminal::PseudoTerminal;
use crate::types::{
    BorderAreas, ClaudePermissionMode, DragState, GitRemoteCheckResult, GitRemoteState, HelpState,
    MouseSelection, PaneId, ResizeState, ScrollbarAreas, ScrollbarDragState, TerminalSelection,
};
use crate::ui;
use crate::ui::file_browser::FileBrowserState;
use crate::ui::preview::PreviewState;
use crate::ui::syntax::SyntaxManager;

use crate::setup::wizard::WizardState;
use crate::ui::about::AboutState;
use crate::ui::dialog::Dialog;
use crate::ui::fuzzy_finder::FuzzyFinder;
use crate::ui::menu::MenuBar;
use crate::ui::settings::SettingsState;
use crate::ui::update_dialog::{UpdateDialogAreas, UpdateDialogButton};
use crate::update::{UpdateCheckResult, UpdateResult, UpdateState};

/// Layout rectangles for all panes, computed once per event and passed to handlers.
pub(crate) struct LayoutRects {
    pub files: Rect,
    pub preview: Rect,
    pub claude: Rect,
    pub lazygit: Rect,
    pub terminal: Rect,
    pub footer: Rect,
}

/// Where the Copy buttons were drawn in the last frame (`None`: not shown).
#[derive(Debug, Clone, Copy, Default)]
pub struct CopyButtons {
    pub claude: Option<Rect>,
    pub terminal: Option<Rect>,
    pub preview: Option<Rect>,
}

/// Saved pane visibility state for preview maximize/restore
#[derive(Debug, Clone, Copy)]
pub struct SavedLayout {
    pub show_file_browser: bool,
    pub show_lazygit: bool,
    pub show_terminal: bool,
}

impl Default for SavedLayout {
    fn default() -> Self {
        Self {
            show_file_browser: true,
            show_lazygit: false,
            show_terminal: false,
        }
    }
}

pub struct App {
    pub config: Config,
    pub session: SessionState,
    /// Project the workbench was launched in; key for the remembered Claude
    /// startup choices in `session.projects`.
    pub project_key: String,
    /// The AI backend driven in the primary pane (Claude / OpenCode / Pi).
    pub backend: AiBackend,
    pub should_quit: bool,
    pub should_restart: bool,
    pub terminals: HashMap<PaneId, PseudoTerminal>,
    pub active_pane: PaneId,
    pub file_browser: FileBrowserState,
    pub preview: PreviewState,
    pub help: HelpState,
    pub show_file_browser: bool,
    pub show_terminal: bool,
    pub show_lazygit: bool,
    pub show_preview: bool,
    /// True after the terminal-pane prefix key (Ctrl+B) was pressed and we are
    /// waiting for the next key to interpret as a Workbench command.
    pub terminal_prefix_armed: bool,
    // Preview maximize mode (F3 toggle)
    pub preview_maximized: bool,
    pub preview_saved_layout: SavedLayout,
    pub last_refresh: std::time::Instant,
    pub menu: MenuBar,
    pub dialog: Dialog,
    pub fuzzy_finder: FuzzyFinder,
    pub syntax_manager: SyntaxManager,
    pub wizard: WizardState,
    pub settings: SettingsState,
    pub about: AboutState,
    // Startup intro animation ("Cyberpunk Glitch & Scanline Reveal")
    pub intro: ui::intro::IntroState,
    // PTY error tracking (shown as red border + message inside pane)
    pub claude_error: Option<String>,
    pub claude_command_used: String,
    pub lazygit_error: Option<String>,
    pub terminal_error: Option<String>,
    // Startup prefix dialog
    pub claude_startup: ui::claude_startup::ClaudeStartupState,
    // Permission mode selection dialog
    pub permission_mode_dialog: ui::permission_mode::PermissionModeState,
    // Backend-specific startup forms for Codex/OpenCode/Pi/Antigravity.
    pub agent_startup: ui::agent_startup::AgentStartupState,
    // AI backend selection menu (F8)
    pub backend_switch: ui::backend_switch::BackendSwitchState,
    /// Export selection of the reader view (Shift+F4, `Ctrl+B o`).
    pub export_select: ui::export_select::ExportSelectState,
    /// Copy dialog of the preview pane (Copy button, Ctrl+F4).
    pub copy_range: ui::copy_range::CopyRangeState,
    /// Copy buttons as drawn in the last frame, for the mouse handler.
    pub copy_buttons: CopyButtons,
    /// Last mouse selection in the preview, offered by its Copy dialog.
    pub(crate) preview_mouse_mark: Option<copy_dialog::PreviewMouseMark>,
    // Selected Claude permission mode
    pub claude_permission_mode: ClaudePermissionMode,
    // Whether Claude PTY is pending (waiting for permission mode selection)
    pub claude_pty_pending: bool,
    // AI pane instance whose program status reports (OSC 7501) were relayed
    // to the host terminal; used to clear them once that agent is gone.
    program_status_source: Option<usize>,
    // Double-click tracking
    last_click_time: std::time::Instant,
    last_click_idx: Option<usize>,
    // Terminal line selection for copying to Claude
    pub terminal_selection: TerminalSelection,
    // Drag and drop state for file paths
    pub drag_state: DragState,
    // Mouse-based text selection in terminal panes
    pub mouse_selection: MouseSelection,
    // Pane that received a left-button press forwarded to its PTY. Drag and
    // release events keep going there until the button comes up, even if the
    // cursor leaves the pane.
    pub pty_mouse_capture: Option<PaneId>,
    // Window-activating click suppression: set when the terminal window regains
    // focus, so the click that merely brought it forward is not forwarded to a
    // mouse-aware app in the pane. See `window_activation_click()`.
    pub focus_regained_at: Option<std::time::Instant>,
    // True while swallowing the button interaction that activated the window,
    // so its release and drag events are dropped as well — an app that saw no
    // press must not see a release.
    pub swallowing_activation_click: bool,
    // Git remote change detection state
    pub git_remote: GitRemoteState,
    // Async job: git remote-ahead check
    pub git_check_job: JobState<GitRemoteCheckResult>,
    // Self-update state
    pub update_state: UpdateState,
    // Async job: update availability check
    pub update_check_job: JobState<UpdateCheckResult>,
    // Async job: actual binary download + replace
    pub update_job: JobState<UpdateResult>,
    // Update dialog button selection
    pub update_dialog_button: UpdateDialogButton,
    // Cached update dialog areas for mouse clicks
    pub update_dialog_areas: UpdateDialogAreas,
    // Fake version for testing updates (--fake-version CLI arg)
    pub fake_version: Option<String>,
    // Scrollbar drag support
    pub scrollbar_drag: ScrollbarDragState,
    pub scrollbar_areas: ScrollbarAreas,
    // Cached preview pane width for horizontal scroll calculations
    pub preview_width: u16,
    // Cached file-browser visible item-row count (inner list height), updated
    // each frame from the files layout rect: files.height - 3 (top border +
    // bottom border + 1-line info bar). Used by the mouse-wheel scroll handler.
    pub files_pane_height: u16,
    // Interactive pane resizing state
    pub resize_state: ResizeState,
    pub border_areas: BorderAreas,
    // Flash state for autosave "✓ SAVED" indicator (2s duration)
    pub last_autosave_time: Option<std::time::Instant>,
    // Flash state for F9 "✓ N Zeilen" copy indicator (2s duration)
    pub last_copy_time: Option<std::time::Instant>,
    pub copy_flash_lines: usize,
    pub copy_flash_message: Option<String>,
    /// Short-lived footer error flash (3 s) for failed clipboard ops.
    pub clipboard_error_flash: Option<(String, std::time::Instant)>,
    /// Startup banner shown when no Linux clipboard helpers are present.
    /// Auto-hides after 10 s or when dismissed via Esc.
    pub clipboard_warning: Option<(String, std::time::Instant)>,
    /// Whether the user dismissed the clipboard warning banner.
    pub clipboard_warning_dismissed: bool,
    /// One-time footer hint shown when the user presses Ctrl+V in the Claude
    /// pane during an SSH session. Image paste cannot work over an SSH PTY
    /// without a helper such as `cc-clip`. Auto-hides after 10 s. Triggering
    /// this hint also flips `config.ssh.notification_dismissed` to `true` so
    /// the user is not reminded again.
    pub ssh_image_paste_hint: Option<(String, std::time::Instant)>,
    /// Cached dependency report for F12 help and clipboard status display.
    pub dependency_report: crate::setup::DependencyReport,
    /// Async job: startup dependency check (~12-20 subprocess spawns) — runs
    /// on a background thread so it never delays the first frame.
    // Temp files created for browser previews (auto-deleted on drop via NamedTempFile)
    pub temp_preview_files: Vec<tempfile::NamedTempFile>,
    // Export format chooser (Ctrl+X on Markdown files or directories)
    pub export_chooser: crate::types::ExportChooserState,
    // Async job: PDF export (single file or batch folder)
    pub export_job: JobState<crate::types::ExportJobResult>,
    pub export_browser: Option<String>,
}

impl App {
    pub fn new(
        config: Config,
        session: SessionState,
        fake_version: Option<String>,
        backend: AiBackend,
        choose_backend_at_startup: bool,
    ) -> Self {
        let rows = 24;
        let cols = 80;

        let file_browser = FileBrowserState::new(config.file_browser.show_hidden);
        let cwd = file_browser.current_dir.clone();

        let mut terminals = HashMap::new();
        let mut claude_error: Option<String> = None;
        let mut claude_pty_pending = false;
        let mut permission_mode_dialog = ui::permission_mode::PermissionModeState::default();
        let mut agent_startup = ui::agent_startup::AgentStartupState::default();
        let mut backend_switch = ui::backend_switch::BackendSwitchState::default();
        let mut claude_permission_mode = ClaudePermissionMode::Default;
        // Startup choices are remembered per project (the repository the
        // workbench was launched in), see `session::project_key`.
        let project_key = crate::session::project_key(&cwd);
        let startup_opts =
            crate::app::pty::StartupOptions::resolve(&config, &session, &project_key);
        // Determine if we should show permission mode dialog.
        // Only Claude understands permission/model/effort flags — OpenCode and Pi
        // start directly. Also skip if the wizard needs to run first (first-time setup).
        let should_show_permission_dialog = !choose_backend_at_startup
            && backend.supports_claude_flags()
            && config.claude.show_permission_dialog
            && config.setup.wizard_completed;
        let should_show_agent_dialog = !choose_backend_at_startup
            && !backend.supports_claude_flags()
            && config.setup.wizard_completed;
        let should_wait_for_wizard = !config.setup.wizard_completed;

        if choose_backend_at_startup && config.setup.wizard_completed {
            backend_switch.open_startup(backend);
        } else if should_show_agent_dialog {
            agent_startup.open(backend);
        }

        // 1. AI Pane - delayed init if permission dialog should be shown
        let claude_command_str;
        if should_show_permission_dialog
            || should_show_agent_dialog
            || should_wait_for_wizard
            || (choose_backend_at_startup && config.setup.wizard_completed)
        {
            // Delay Claude PTY creation until permission mode is selected
            claude_pty_pending = true;
            if should_show_permission_dialog {
                permission_mode_dialog
                    .open_with_defaults(startup_opts, pty::project_label(&project_key));
            }
            claude_command_str = String::new();
        } else {
            // Start with what was last chosen in this project
            claude_permission_mode = startup_opts.permission_mode;
            let opts = startup_opts;
            let claude_cmd = Self::build_ai_command(&config, backend, &opts);
            claude_command_str = claude_cmd.join(" ");

            match PseudoTerminal::spawn(
                &claude_cmd,
                rows,
                cols,
                &cwd,
                true,
                config.pty.scrollback_lines,
            ) {
                Ok(pty) => {
                    terminals.insert(PaneId::Claude, pty);
                }
                Err(e) => {
                    claude_error = Some(format!(
                        "Failed to start shell\n\nCommand: {}\n\nError: {}",
                        claude_command_str, e
                    ));
                }
            }
        }

        // 2. LazyGit (lazy-init: spawn only if pane is configured to be visible)
        let mut lazygit_error: Option<String> = None;
        if config.ui.show_lazygit {
            let lazygit_cmd = if config.pty.lazygit_command.is_empty() {
                vec!["lazygit".to_string()]
            } else {
                config.pty.lazygit_command.clone()
            };
            match PseudoTerminal::new(&lazygit_cmd, rows, cols, &cwd, config.pty.scrollback_lines) {
                Ok(pty) => {
                    terminals.insert(PaneId::LazyGit, pty);
                }
                Err(e) => {
                    lazygit_error = Some(format!(
                        "Failed to start LazyGit\n\nCommand: {}\n\nError: {}",
                        lazygit_cmd.join(" "),
                        e
                    ));
                }
            }
        }

        // 3. User Terminal (lazy-init: spawn only if pane is configured to be visible)
        let mut terminal_error: Option<String> = None;
        if config.ui.show_terminal {
            let shell = &config.terminal.shell_path;
            let args = &config.terminal.shell_args;
            let mut cmd = vec![shell.clone()];
            cmd.extend(args.clone());

            match PseudoTerminal::new(&cmd, rows, cols, &cwd, config.pty.scrollback_lines) {
                Ok(pty) => {
                    terminals.insert(PaneId::Terminal, pty);
                }
                Err(e) => {
                    terminal_error = Some(format!(
                        "Failed to start shell\n\nCommand: {}\n\nError: {}",
                        cmd.join(" "),
                        e
                    ));
                }
            }
        }

        let syntax_manager = SyntaxManager::new();

        // Check if wizard should open (first run)
        let should_open_wizard = !config.setup.wizard_completed;

        // Read pane visibility from config (before config is moved into struct)
        let show_file_browser = config.ui.show_file_browser;
        let show_terminal = config.ui.show_terminal;
        let show_lazygit = config.ui.show_lazygit;
        let show_preview = config.ui.show_preview;
        let intro_enabled = config.ui.intro_animation;

        let mut app = Self {
            config,
            session,
            project_key,
            backend,
            should_quit: false,
            should_restart: false,
            terminals,
            active_pane: PaneId::Claude,
            file_browser,
            preview: PreviewState::new(),
            help: HelpState::default(),
            show_file_browser,
            show_terminal,
            show_lazygit,
            show_preview,
            terminal_prefix_armed: false,
            preview_maximized: false,
            preview_saved_layout: SavedLayout::default(),
            last_refresh: std::time::Instant::now(),
            menu: MenuBar::default(),
            dialog: Dialog::default(),
            fuzzy_finder: FuzzyFinder::default(),
            syntax_manager,
            wizard: WizardState::new(),
            settings: SettingsState::new(),
            about: AboutState::default(),
            intro: ui::intro::IntroState::new(intro_enabled),
            claude_error,
            claude_command_used: claude_command_str,
            lazygit_error,
            terminal_error,
            claude_startup: ui::claude_startup::ClaudeStartupState::default(),
            permission_mode_dialog,
            agent_startup,
            backend_switch,
            export_select: Default::default(),
            copy_range: Default::default(),
            copy_buttons: Default::default(),
            preview_mouse_mark: None,
            claude_permission_mode,
            claude_pty_pending,
            program_status_source: None,
            last_click_time: std::time::Instant::now(),
            last_click_idx: None,
            terminal_selection: TerminalSelection::default(),
            drag_state: DragState::default(),
            mouse_selection: MouseSelection::default(),
            pty_mouse_capture: None,
            focus_regained_at: None,
            swallowing_activation_click: false,
            git_remote: GitRemoteState::default(),
            git_check_job: JobState::default(),
            update_state: UpdateState::new(),
            update_check_job: JobState::default(),
            update_job: JobState::default(),
            update_dialog_button: UpdateDialogButton::default(),
            update_dialog_areas: UpdateDialogAreas::default(),
            fake_version,
            scrollbar_drag: ScrollbarDragState::default(),
            scrollbar_areas: ScrollbarAreas::default(),
            preview_width: 80,
            files_pane_height: 0,
            resize_state: ResizeState::default(),
            border_areas: BorderAreas::default(),
            last_autosave_time: None,
            last_copy_time: None,
            copy_flash_lines: 0,
            copy_flash_message: None,
            clipboard_error_flash: None,
            clipboard_warning: None,
            clipboard_warning_dismissed: false,
            ssh_image_paste_hint: None,
            dependency_report: crate::setup::DependencyReport::default(),
            temp_preview_files: Vec::new(),
            export_chooser: crate::types::ExportChooserState::default(),
            export_job: JobState::default(),
            export_browser: None,
        };

        // Dependency check: only the first-run wizard needs the full report
        // with versions (its own synchronous check is reused). Every other
        // start needs just the clipboard helpers for the Linux warning — four
        // PATH lookups, no subprocess (see app/dependency_check.rs).
        if should_open_wizard {
            app.wizard.open(app.backend);
            app.dependency_report = app.wizard.deps.clone();
            app.seed_clipboard_warning();
        } else {
            app.run_dependency_check();
        }

        app.update_preview();

        // Initial Clear - ONLY for Terminal pane (not Claude, which needs time to start)
        // Note: No cd command sent here — PTY already starts in the correct cwd via cmd.cwd()
        // Sending cd would trigger Fish shell hooks (e.g. venv auto-activate) and change cwd
        if let Some(pty) = app.terminals.get_mut(&PaneId::Terminal) {
            let _ = pty.write_input(b"\x0c");
        }

        // Start background update check (non-blocking)
        app.start_update_check();

        // First start of the day: transparently update the Claude CLI in the
        // background (detached, logged, no UI). Gated by config.claude.daily_update.
        app.maybe_daily_claude_update();

        app
    }

    /// Toggle preview maximize mode (F3): hides all panes except Preview, or restores previous layout
    pub(crate) fn toggle_preview_maximize(&mut self) {
        if self.preview_maximized {
            // Restore saved layout
            self.show_file_browser = self.preview_saved_layout.show_file_browser;
            self.show_lazygit = self.preview_saved_layout.show_lazygit;
            self.show_terminal = self.preview_saved_layout.show_terminal;
            self.preview_maximized = false;
        } else {
            // Ensure preview is visible
            if !self.show_preview {
                self.show_preview = true;
                self.config.ui.show_preview = true;
                let _ = crate::config::save_config(&self.config);
            }
            // Save current layout state
            self.preview_saved_layout = SavedLayout {
                show_file_browser: self.show_file_browser,
                show_lazygit: self.show_lazygit,
                show_terminal: self.show_terminal,
            };
            // Hide all other panes
            self.show_file_browser = false;
            self.show_lazygit = false;
            self.show_terminal = false;
            self.preview_maximized = true;
            self.active_pane = PaneId::Preview;
        }
    }

    fn update_preview(&mut self) {
        if let Some(path) = self.file_browser.selected_file() {
            if self.preview.current_file.as_ref() != Some(&path) {
                self.preview.load_file(path, &self.syntax_manager);
            }
        }
    }

    /// Forward program status reports (OSC 7501) from the AI pane to the host
    /// terminal, and clear them once the agent that sent them is gone
    /// (exited, restarted or replaced by a backend switch). Runs on the UI
    /// thread between frames, so a sequence never lands inside a frame.
    fn relay_program_status(&mut self) {
        let current = self
            .terminals
            .get(&PaneId::Claude)
            .map(|pty| (pty.instance_id(), pty.has_exited(), pty.take_host_reports()));

        if let Some(source) = self.program_status_source {
            let still_there = matches!(current, Some((id, false, _)) if id == source);
            if !still_there {
                crate::program_status::write_to_host(&[crate::program_status::clear_sequence()]);
                self.program_status_source = None;
            }
        }

        if let Some((id, _, reports)) = current {
            if !reports.is_empty() {
                crate::program_status::write_to_host(&reports);
                self.program_status_source = Some(id);
            }
        }
    }

    pub fn run(mut self, mut terminal: DefaultTerminal) -> Result<bool> {
        // Re-anchor the intro clock: IntroState was constructed partway
        // through App::new, so without this the animation budget starts
        // draining before the first frame is ever visible.
        self.intro.restart();

        // Opt-in remote check for the launch directory (`git.check_on_startup`).
        self.start_startup_remote_check();

        // Redraw policy. The loop still polls input every 16 ms, but a frame is
        // only painted when something can have changed: an input event, PTY
        // output, the file-browser refresh, or — as a catch-all for
        // time-driven state such as flash messages, spinners and background
        // job results — at most every IDLE_REDRAW. The intro animation keeps
        // the full frame rate while it is visible. Painting unconditionally
        // at 60 fps cost about 12 % CPU with the app sitting idle.
        const IDLE_REDRAW: std::time::Duration = std::time::Duration::from_millis(250);
        let mut redraw = true;
        let mut last_draw = std::time::Instant::now();

        while !self.should_quit {
            // Relay the AI pane's program status reports before a possible
            // restart below, so an exiting agent's last report still arrives.
            self.relay_program_status();

            // Check for exited PTYs and restart them with a shell
            self.check_and_restart_exited_ptys();

            // Auto-refresh file browser
            let refresh_interval = self.config.file_browser.auto_refresh_ms;
            if refresh_interval > 0 {
                let elapsed = self.last_refresh.elapsed().as_millis() as u64;
                if elapsed >= refresh_interval {
                    self.file_browser.refresh();
                    // Also check if preview file was modified externally
                    self.preview.reload_if_changed(&self.syntax_manager);
                    self.last_refresh = std::time::Instant::now();
                    redraw = true;
                }
            }

            // Poll for async git remote check results
            self.poll_git_check();

            // Poll for async PDF export result
            self.poll_export_result();

            // Poll for async update check and update results
            self.poll_update_check();
            self.poll_update_result();

            // Drain clipboard worker outcomes (footer flash on Failed)
            self.poll_clipboard_outcome();

            // Auto-dismiss the startup intro once its duration has elapsed.
            self.intro.tick();

            // Drain every pane's flag (no short-circuit) so one frame covers
            // all panes that produced output since the last draw.
            for pty in self.terminals.values() {
                if pty.take_output_pending() {
                    redraw = true;
                }
            }
            if self.intro.visible || last_draw.elapsed() >= IDLE_REDRAW {
                redraw = true;
            }

            if redraw {
                terminal.draw(|frame| self.draw(frame))?;
                last_draw = std::time::Instant::now();
                redraw = false;
            }

            if event::poll(std::time::Duration::from_millis(16))? {
                redraw = true;
                match event::read()? {
                    Event::Mouse(mouse) => {
                        let size = terminal.size()?;
                        let area = Rect::new(0, 0, size.width, size.height);
                        let (files, preview, claude, lazygit, terminal_rect, footer) =
                            ui::layout::compute_layout(
                                area,
                                self.show_file_browser,
                                self.show_terminal,
                                self.show_lazygit,
                                self.show_preview,
                                self.preview_maximized,
                                &self.config.layout,
                            );
                        let rects = LayoutRects {
                            files,
                            preview,
                            claude,
                            lazygit,
                            terminal: terminal_rect,
                            footer,
                        };
                        self.handle_mouse_event(mouse, rects);
                    }
                    Event::Key(key) => {
                        self.handle_key_event(key);
                    }
                    Event::Paste(text) => {
                        self.handle_paste_event(text);
                    }
                    // The window came back from the background. Arm the
                    // activation-click suppression (see mouse.rs).
                    Event::FocusGained => {
                        self.focus_regained_at = Some(std::time::Instant::now());
                    }
                    Event::FocusLost => {
                        self.focus_regained_at = None;
                        self.swallowing_activation_click = false;
                    }

                    _ => {}
                } // End Match
            }
        }
        // temp_preview_files (Vec<NamedTempFile>) auto-delete on App drop

        if self.program_status_source.take().is_some() {
            crate::program_status::write_to_host(&[crate::program_status::clear_sequence()]);
        }

        Ok(self.should_restart)
    }
}
