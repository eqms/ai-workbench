use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::types::{ClaudeEffort, ClaudeModel, ClaudePermissionMode};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Config {
    pub terminal: TerminalConfig,
    pub ui: UiConfig,
    #[serde(default)]
    pub layout: LayoutConfig,
    #[serde(default)]
    pub file_browser: FileBrowserConfig,
    #[serde(default)]
    pub pty: PtyConfig,
    #[serde(default)]
    pub setup: SetupConfig,
    #[serde(default)]
    pub claude: ClaudeConfig,
    #[serde(default)]
    pub document: DocumentConfig,
    #[serde(default)]
    pub ssh: SshConfig,
    #[serde(default)]
    pub git: GitConfig,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct GitConfig {
    /// Run `git fetch` automatically when the file browser enters a repository.
    ///
    /// Off by default. A fetch executes the *repository's own* configuration —
    /// `remote.<name>.url = ext::sh -c …`, `core.sshCommand`, `credential.helper`
    /// are all code-execution vectors — so an automatic fetch would turn "browse
    /// into a directory" into "run whatever that directory chose". Git's
    /// `safe.directory` guard does not help here: it only rejects repositories
    /// owned by a *different* user, and an unpacked archive or a fresh clone is
    /// owned by you.
    ///
    /// Enable only for trees you control. Pulling by hand is unaffected: the
    /// file menu (F9 → `p`) checks the remote and offers a pull regardless of
    /// this setting, and the LazyGit pane (F5) is untouched either way.
    #[serde(default)]
    pub auto_fetch: bool,
    /// Run one `git fetch` for the directory the workbench was started in and
    /// offer a pull when its branch is behind.
    ///
    /// Off by default for the same reason as `auto_fetch`: the fetch runs that
    /// repository's own configuration. The difference is scope — this covers
    /// only the launch directory, once per start, and never follows the file
    /// browser. Starting the workbench somewhere is a deliberate act; browsing
    /// into a directory is not. Settings → General has the switch.
    #[serde(default)]
    pub check_on_startup: bool,
}

/// PTY configuration for all terminal panes
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct PtyConfig {
    /// Command for the AI pane in Claude mode (default: `["claude"]`).
    pub claude_command: Vec<String>,
    /// Command for the AI pane in OpenCode mode (default: `["opencode"]`).
    #[serde(default = "default_opencode_command")]
    pub opencode_command: Vec<String>,
    /// Command for the AI pane in Pi mode (default: `["pi"]`).
    #[serde(default = "default_pi_command")]
    pub pi_command: Vec<String>,
    /// Command for the AI pane in Codex mode (default: `["codex"]`).
    #[serde(default = "default_codex_command")]
    pub codex_command: Vec<String>,
    /// Command for the AI pane in Antigravity mode (default: `["agy"]`).
    #[serde(default = "default_antigravity_command")]
    pub antigravity_command: Vec<String>,
    /// Command for the AI pane in Ollama OpenCode mode (default: `["ollama", "launch", "opencode"]`).
    #[serde(default = "default_ollama_opencode_command")]
    pub ollama_opencode_command: Vec<String>,
    /// Command for the AI pane in Ollama Pi mode (default: `["ollama", "launch", "pi"]`).
    #[serde(default = "default_ollama_pi_command")]
    pub ollama_pi_command: Vec<String>,
    pub lazygit_command: Vec<String>,
    pub scrollback_lines: usize,
    /// Auto-restart PTY processes when they exit (default: true)
    #[serde(default = "default_true")]
    pub auto_restart: bool,
    /// Number of lines to copy when pressing F9 in terminal panes (default: 50)
    #[serde(default = "default_copy_lines_count")]
    pub copy_lines_count: usize,
    /// Leader key for the User-Terminal-pane passthrough (tmux-style). Format
    /// `"ctrl+<letter>"` (default `"ctrl+b"`). When passthrough is active, all
    /// keys go straight to the PTY (so nano/mc/vim work) and Workbench commands
    /// are reached via this prefix. An empty string or `"none"` disables
    /// passthrough and restores the legacy behavior (F-keys = Workbench).
    #[serde(default = "default_terminal_prefix")]
    pub terminal_prefix: String,
}

fn default_true() -> bool {
    true
}

fn default_copy_lines_count() -> usize {
    50
}

fn default_terminal_prefix() -> String {
    "ctrl+b".to_string()
}

fn default_opencode_command() -> Vec<String> {
    vec!["opencode".to_string()]
}

fn default_pi_command() -> Vec<String> {
    vec!["pi".to_string()]
}

fn default_codex_command() -> Vec<String> {
    vec!["codex".to_string()]
}

fn default_antigravity_command() -> Vec<String> {
    vec!["agy".to_string()]
}

fn default_ollama_opencode_command() -> Vec<String> {
    vec![
        "ollama".to_string(),
        "launch".to_string(),
        "opencode".to_string(),
    ]
}

fn default_ollama_pi_command() -> Vec<String> {
    vec!["ollama".to_string(), "launch".to_string(), "pi".to_string()]
}

impl PtyConfig {
    /// The configured command for the AI pane in the given backend mode.
    pub fn command_for(&self, backend: crate::backend::AiBackend) -> &Vec<String> {
        use crate::backend::AiBackend;
        match backend {
            AiBackend::Claude => &self.claude_command,
            AiBackend::OpenCode => &self.opencode_command,
            AiBackend::Pi => &self.pi_command,
            AiBackend::Codex => &self.codex_command,
            AiBackend::Antigravity => &self.antigravity_command,
            AiBackend::OllamaOpenCode => &self.ollama_opencode_command,
            AiBackend::OllamaPi => &self.ollama_pi_command,
        }
    }

    /// Parse `terminal_prefix` into the Ctrl+<char> leader key.
    /// Returns `None` when passthrough is disabled (`""` / `"none"`) or the
    /// value is malformed. Accepts `"ctrl+b"` and `"c-b"`, case-insensitive.
    pub fn prefix_key(&self) -> Option<char> {
        let s = self.terminal_prefix.trim().to_ascii_lowercase();
        if s.is_empty() || s == "none" {
            return None;
        }
        let rest = s.strip_prefix("ctrl+").or_else(|| s.strip_prefix("c-"))?;
        let mut chars = rest.chars();
        let c = chars.next()?;
        if chars.next().is_some() || !c.is_ascii_alphabetic() {
            return None;
        }
        Some(c)
    }
}

/// Detect the best available default shell for this platform.
///
/// Windows lookup order:
///   1. `%COMSPEC%` env var (set by Windows itself, usually `C:\Windows\System32\cmd.exe`)
///   2. `pwsh.exe` (PowerShell 7+) if reachable via PATH
///   3. `powershell.exe` (Windows PowerShell 5.x) if reachable via PATH
///   4. Hardcoded `C:\Windows\System32\cmd.exe` as last-resort fallback
///
/// Unix lookup order:
///   1. `$SHELL` env var
///   2. `/bin/bash` fallback
pub fn default_shell_path() -> String {
    #[cfg(windows)]
    {
        if let Ok(comspec) = std::env::var("COMSPEC") {
            if !comspec.is_empty() {
                return comspec;
            }
        }
        for candidate in &["pwsh.exe", "powershell.exe"] {
            let probe = std::process::Command::new(candidate)
                .arg("-NoLogo")
                .arg("-NoProfile")
                .arg("-Command")
                .arg("exit 0")
                .output();
            if probe.map(|o| o.status.success()).unwrap_or(false) {
                return (*candidate).to_string();
            }
        }
        r"C:\Windows\System32\cmd.exe".to_string()
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string())
    }
}

impl Default for PtyConfig {
    fn default() -> Self {
        Self {
            // Each backend defaults to its CLI binary; AI pane runs out of the box.
            claude_command: vec!["claude".to_string()],
            opencode_command: default_opencode_command(),
            pi_command: default_pi_command(),
            codex_command: default_codex_command(),
            antigravity_command: default_antigravity_command(),
            ollama_opencode_command: default_ollama_opencode_command(),
            ollama_pi_command: default_ollama_pi_command(),
            lazygit_command: vec!["lazygit".to_string()],
            scrollback_lines: 1000,
            auto_restart: true,
            copy_lines_count: 50,
            terminal_prefix: default_terminal_prefix(),
        }
    }
}

/// Setup/wizard state persisted in config
#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct SetupConfig {
    pub wizard_completed: bool,
    pub wizard_version: u8,
    pub active_template: String,
}

/// Claude startup prefix definition
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ClaudePrefix {
    pub name: String,
    pub prefix: String,
    pub description: String,
}

/// Claude-specific configuration
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ClaudeConfig {
    /// Startup prefixes shown in dialog
    #[serde(default)]
    pub startup_prefixes: Vec<ClaudePrefix>,
    /// Last permission mode confirmed in the startup dialog, in any project.
    /// Fallback for projects without their own entry in `session.yaml`.
    #[serde(default)]
    pub default_permission_mode: Option<ClaudePermissionMode>,
    /// Show permission mode selection dialog at startup (default: true)
    #[serde(default = "default_show_permission_dialog")]
    pub show_permission_dialog: bool,
    /// Run `claude update` once per day in the background on startup (default: true).
    /// Transparent to the user — output goes to the update log, not the TUI.
    #[serde(default = "default_true")]
    pub daily_update: bool,
    /// Default Claude model (--model flag)
    #[serde(default)]
    pub default_model: ClaudeModel,
    /// Default reasoning effort level (--effort flag)
    #[serde(default)]
    pub default_effort: ClaudeEffort,
    /// Ignored since v1.18.0 (the startup dialog no longer offers a session
    /// name). Kept so existing config files keep loading and saving unchanged.
    #[serde(default)]
    pub default_session_name: String,
    /// Ignored since v1.18.0 (the startup dialog no longer offers a worktree).
    /// Kept so existing config files keep loading and saving unchanged.
    #[serde(default)]
    pub default_worktree: String,
}

impl Default for ClaudeConfig {
    fn default() -> Self {
        Self {
            startup_prefixes: Vec::new(),
            default_permission_mode: None,
            show_permission_dialog: true, // Dialog is shown by default
            daily_update: true,
            default_model: ClaudeModel::Unset,
            default_effort: ClaudeEffort::Unset,
            default_session_name: String::new(),
            default_worktree: String::new(),
        }
    }
}

fn default_show_permission_dialog() -> bool {
    true
}

/// SSH-specific configuration.
///
/// Activates when `clipboard::is_ssh_session()` reports true. Image paste in
/// the Claude pane (`Ctrl+V`) cannot read the upstream Mac/Windows pasteboard
/// over an SSH PTY — the workbench surfaces this via a one-time footer hint
/// and offers `cc-clip` (https://github.com/ShunmeiCho/cc-clip) as a tested
/// integration path.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SshConfig {
    /// Enable SSH-specific behavior (footer hint, wizard step). Defaults to
    /// true; users can opt out via Settings if false-positives appear.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Optional override path to the `cc-clip` binary used for image paste
    /// over SSH. `None` lets the workbench fall back to a `$PATH` lookup.
    #[serde(default)]
    pub image_paste_helper: Option<String>,
    /// Persisted flag: once the user has seen the SSH paste hint, do not
    /// flash it again. Reset via Settings → SSH.
    #[serde(default)]
    pub notification_dismissed: bool,
}

impl Default for SshConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            image_paste_helper: None,
            notification_dismissed: false,
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct TerminalConfig {
    pub shell_path: String,
    pub shell_args: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct UiConfig {
    pub theme: String,
    #[serde(default)]
    pub autosave: bool,
    #[serde(default = "default_true")]
    pub show_file_browser: bool,
    #[serde(default)]
    pub show_terminal: bool,
    #[serde(default)]
    pub show_lazygit: bool,
    #[serde(default = "default_true")]
    pub show_preview: bool,
    /// Browser command for opening files (empty = system default)
    #[serde(default)]
    pub browser: String,
    /// External GUI editor command (empty = not configured)
    #[serde(default)]
    pub external_editor: String,
    /// Default export directory for Markdown/PDF exports (empty = ~/Downloads)
    #[serde(default)]
    pub export_dir: String,
    /// Remote (SSH) file-transfer mode for open/export actions:
    /// "auto" (default, terminal capability detection), "off" (never transfer —
    /// keep files on the server and report the path), or a forced override
    /// "iterm2"/"wezterm" for terminals whose env-vars aren't detected (e.g.
    /// tmux/SSH stripping `TERM_PROGRAM`).
    #[serde(default = "default_remote_transfer")]
    pub remote_transfer: String,
    /// Over SSH, pages that would open in the browser (`o`, reader view,
    /// exports) are served on `127.0.0.1:<port>` of the server; forward the
    /// port (`ssh -L 8765:127.0.0.1:8765 host`) and open the URL locally.
    /// The next free port up to nine above is used when this one is taken.
    /// `0` switches the page server off.
    #[serde(default = "default_remote_page_port")]
    pub remote_page_port: u16,
    /// Play the "Cyberpunk Glitch & Scanline Reveal" intro animation at startup.
    /// Set to `false` to skip it entirely (e.g. on slow/headless systems).
    #[serde(default = "default_true")]
    pub intro_animation: bool,
    /// Show the "Choose AI CLI" launcher when started without a backend
    /// argument. `false` resumes the last-used backend directly — set by the
    /// launcher's "remember choice" checkbox, re-enabled in Settings → General.
    #[serde(default = "default_true")]
    pub choose_backend_at_startup: bool,
}

fn default_remote_transfer() -> String {
    "auto".to_string()
}

fn default_remote_page_port() -> u16 {
    8765
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LayoutConfig {
    pub claude_height_percent: u16,
    pub file_browser_width_percent: u16,
    pub preview_width_percent: u16,
    pub right_panel_width_percent: u16,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            claude_height_percent: 40,
            file_browser_width_percent: 20,
            preview_width_percent: 50,
            right_panel_width_percent: 30,
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct FileBrowserConfig {
    pub show_hidden: bool,
    pub show_file_info: bool,
    pub date_format: String,
    pub auto_refresh_ms: u64, // 0 = disabled
    /// Longest gap between two clicks on the same entry that still counts as
    /// a double-click.
    #[serde(default = "default_double_click_ms")]
    pub double_click_ms: u64,
}

fn default_double_click_ms() -> u64 {
    300
}

impl Default for FileBrowserConfig {
    fn default() -> Self {
        Self {
            show_hidden: true, // Show hidden files by default (toggle with '.')
            show_file_info: true,
            date_format: "%d.%m.%Y %H:%M:%S".to_string(),
            auto_refresh_ms: 2000, // 2 seconds
            double_click_ms: default_double_click_ms(),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            terminal: TerminalConfig {
                shell_path: default_shell_path(),
                shell_args: vec![],
            },
            ui: UiConfig {
                theme: "default".into(),
                autosave: false,
                show_file_browser: true,
                show_terminal: false,
                show_lazygit: false,
                show_preview: true,
                browser: String::new(),
                external_editor: String::new(),
                export_dir: String::new(),
                remote_transfer: default_remote_transfer(),
                remote_page_port: default_remote_page_port(),
                intro_animation: true,
                choose_backend_at_startup: true,
            },
            layout: LayoutConfig::default(),
            file_browser: FileBrowserConfig::default(),
            pty: PtyConfig::default(),
            setup: SetupConfig::default(),
            claude: ClaudeConfig::default(),
            document: DocumentConfig::default(),
            ssh: SshConfig::default(),
            git: GitConfig::default(),
        }
    }
}

// --- Document export configuration (HTML/PDF templates) ---

/// Company/branding configuration for document exports
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct CompanyConfig {
    /// Company name used in footer and author fields
    #[serde(default = "default_company_name")]
    pub name: String,
    /// Footer text template — {company_name} is replaced with company.name
    #[serde(default = "default_footer_text")]
    pub footer_text: String,
    /// Author text template — {company_name} is replaced with company.name
    #[serde(default = "default_author_text")]
    pub author: String,
    /// Company website (optional, shown in footer if set)
    #[serde(default)]
    pub website: String,
}

fn default_company_name() -> String {
    "Musterfirma".to_string()
}
fn default_footer_text() -> String {
    "Generated by {company_name}".to_string()
}
fn default_author_text() -> String {
    "{company_name}".to_string()
}

impl Default for CompanyConfig {
    fn default() -> Self {
        Self {
            name: default_company_name(),
            footer_text: default_footer_text(),
            author: default_author_text(),
            website: String::new(),
        }
    }
}

/// Font configuration for document exports
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct DocFontConfig {
    /// Body font family (CSS font-family for HTML, font name for PDF)
    #[serde(default = "default_body_font")]
    pub body: String,
    /// Code/monospace font family
    #[serde(default = "default_code_font")]
    pub code: String,
}

fn default_body_font() -> String {
    "Calibri, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Oxygen, Ubuntu, sans-serif"
        .to_string()
}
fn default_code_font() -> String {
    "'SF Mono', Monaco, 'Cascadia Code', Consolas, monospace".to_string()
}

impl Default for DocFontConfig {
    fn default() -> Self {
        Self {
            body: default_body_font(),
            code: default_code_font(),
        }
    }
}

/// Color configuration for document exports
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct DocColorConfig {
    /// Accent color for interactive elements
    #[serde(default = "default_accent_color")]
    pub accent: String,
    /// Table header background color
    #[serde(default = "default_table_header_bg")]
    pub table_header_bg: String,
    /// Table border color
    #[serde(default = "default_table_border")]
    pub table_border: String,
    /// Link color
    #[serde(default = "default_link_color")]
    pub link: String,
    /// Footer text color
    #[serde(default = "default_footer_color")]
    pub footer: String,
    /// Header/footer separator line color
    #[serde(default = "default_header_border")]
    pub header_border: String,
    /// Code/pre block background color
    #[serde(default = "default_code_bg")]
    pub code_bg: String,
    /// H1/H2 heading separator line color
    #[serde(default = "default_heading_separator")]
    pub heading_separator: String,
    /// Body text color
    #[serde(default = "default_body_text_color")]
    pub body_text: String,
    /// Table header text color
    #[serde(default = "default_table_header_text")]
    pub table_header_text: String,
    /// Table alternating row background (zebra stripe)
    #[serde(default = "default_table_row_alt_bg")]
    pub table_row_alt_bg: String,
    /// Blockquote left border color
    #[serde(default = "default_blockquote_border")]
    pub blockquote_border: String,
    /// Blockquote text color
    #[serde(default = "default_blockquote_text")]
    pub blockquote_text: String,
    /// Blockquote background color
    #[serde(default = "default_blockquote_bg")]
    pub blockquote_bg: String,
}

fn default_accent_color() -> String {
    "#0366d6".to_string()
}
fn default_table_header_bg() -> String {
    "#D5E8F0".to_string()
}
fn default_table_border() -> String {
    "#999999".to_string()
}
fn default_link_color() -> String {
    "#0366d6".to_string()
}
fn default_footer_color() -> String {
    "#999999".to_string()
}
fn default_header_border() -> String {
    "#999999".to_string()
}
fn default_code_bg() -> String {
    "#f4f4f4".to_string()
}
fn default_heading_separator() -> String {
    "#cccccc".to_string()
}
fn default_body_text_color() -> String {
    "#333333".to_string()
}
fn default_table_header_text() -> String {
    "#1a1a1a".to_string()
}
fn default_table_row_alt_bg() -> String {
    "#fafafa".to_string()
}
fn default_blockquote_border() -> String {
    "#dddddd".to_string()
}
fn default_blockquote_text() -> String {
    "#666666".to_string()
}
fn default_blockquote_bg() -> String {
    "#f9f9f9".to_string()
}

impl Default for DocColorConfig {
    fn default() -> Self {
        Self {
            accent: default_accent_color(),
            table_header_bg: default_table_header_bg(),
            table_border: default_table_border(),
            link: default_link_color(),
            footer: default_footer_color(),
            header_border: default_header_border(),
            code_bg: default_code_bg(),
            heading_separator: default_heading_separator(),
            body_text: default_body_text_color(),
            table_header_text: default_table_header_text(),
            table_row_alt_bg: default_table_row_alt_bg(),
            blockquote_border: default_blockquote_border(),
            blockquote_text: default_blockquote_text(),
            blockquote_bg: default_blockquote_bg(),
        }
    }
}

/// Font size configuration for document exports (CSS-compatible strings, e.g. "10pt")
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct DocSizeConfig {
    /// Title font size
    #[serde(default = "default_size_title")]
    pub title: String,
    /// Heading 1 font size
    #[serde(default = "default_size_h1")]
    pub h1: String,
    /// Heading 2 font size
    #[serde(default = "default_size_h2")]
    pub h2: String,
    /// Heading 3 font size
    #[serde(default = "default_size_h3")]
    pub h3: String,
    /// Body text font size
    #[serde(default = "default_size_body")]
    pub body: String,
    /// Table text font size
    #[serde(default = "default_size_table")]
    pub table: String,
    /// Code block font size
    #[serde(default = "default_size_code")]
    pub code: String,
    /// Footer text font size
    #[serde(default = "default_size_footer")]
    pub footer: String,
    /// PDF header text font size
    #[serde(default = "default_size_header")]
    pub header: String,
    /// Body line height (e.g. "1.6")
    #[serde(default = "default_size_line_height")]
    pub line_height: String,
    /// Code block line height (e.g. "1.4")
    #[serde(default = "default_size_code_line_height")]
    pub code_line_height: String,
    /// Code block inset/padding for PDF (e.g. "10pt")
    #[serde(default = "default_size_code_block_inset")]
    pub code_block_inset: String,
    /// Table cell padding for HTML (e.g. "6px 12px")
    #[serde(default = "default_size_table_cell_padding")]
    pub table_cell_padding: String,
    /// Table cell inset for PDF (e.g. "8pt")
    #[serde(default = "default_size_table_cell_inset")]
    pub table_cell_inset: String,
}

fn default_size_title() -> String {
    "16pt".to_string()
}
fn default_size_h1() -> String {
    "14pt".to_string()
}
fn default_size_h2() -> String {
    "12pt".to_string()
}
fn default_size_h3() -> String {
    "11pt".to_string()
}
fn default_size_body() -> String {
    "10pt".to_string()
}
fn default_size_table() -> String {
    "9pt".to_string()
}
fn default_size_code() -> String {
    "9pt".to_string()
}
fn default_size_footer() -> String {
    "8pt".to_string()
}
fn default_size_header() -> String {
    "9pt".to_string()
}
fn default_size_line_height() -> String {
    "1.6".to_string()
}
fn default_size_code_line_height() -> String {
    "1.4".to_string()
}
fn default_size_code_block_inset() -> String {
    "10pt".to_string()
}
fn default_size_table_cell_padding() -> String {
    "6px 12px".to_string()
}
fn default_size_table_cell_inset() -> String {
    "8pt".to_string()
}

impl Default for DocSizeConfig {
    fn default() -> Self {
        Self {
            title: default_size_title(),
            h1: default_size_h1(),
            h2: default_size_h2(),
            h3: default_size_h3(),
            body: default_size_body(),
            table: default_size_table(),
            code: default_size_code(),
            footer: default_size_footer(),
            header: default_size_header(),
            line_height: default_size_line_height(),
            code_line_height: default_size_code_line_height(),
            code_block_inset: default_size_code_block_inset(),
            table_cell_padding: default_size_table_cell_padding(),
            table_cell_inset: default_size_table_cell_inset(),
        }
    }
}

/// PDF page configuration
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct PdfPageConfig {
    /// Page size (e.g. "A4", "Letter")
    #[serde(default = "default_page_size")]
    pub page_size: String,
    /// Uniform page margin fallback (e.g. "2.5cm", "1in"). Used for any side
    /// whose dedicated per-side value below is left empty.
    #[serde(default = "default_page_margin")]
    pub margin: String,
    /// Per-side page margins. Empty string → fall back to `margin`.
    /// Kept optional with empty default so older config.yaml files load unchanged.
    #[serde(default)]
    pub margin_top: String,
    #[serde(default)]
    pub margin_right: String,
    #[serde(default)]
    pub margin_bottom: String,
    #[serde(default)]
    pub margin_left: String,
}

fn default_page_size() -> String {
    "A4".to_string()
}
fn default_page_margin() -> String {
    "2.5cm".to_string()
}

impl PdfPageConfig {
    /// Resolve the four page margins as `(top, right, bottom, left)`.
    ///
    /// Each side uses its dedicated per-side value when non-empty, otherwise
    /// falls back to the uniform `margin`. With a default config this yields
    /// `2.5cm` on all sides — identical to the previous single-margin behaviour.
    pub fn resolved_margins(&self) -> (String, String, String, String) {
        let pick = |side: &str| -> String {
            if side.trim().is_empty() {
                self.margin.clone()
            } else {
                side.trim().to_string()
            }
        };
        (
            pick(&self.margin_top),
            pick(&self.margin_right),
            pick(&self.margin_bottom),
            pick(&self.margin_left),
        )
    }
}

impl Default for PdfPageConfig {
    fn default() -> Self {
        Self {
            page_size: default_page_size(),
            margin: default_page_margin(),
            margin_top: String::new(),
            margin_right: String::new(),
            margin_bottom: String::new(),
            margin_left: String::new(),
        }
    }
}

/// Central document configuration for HTML and PDF exports
#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct DocumentConfig {
    #[serde(default)]
    pub company: CompanyConfig,
    #[serde(default)]
    pub fonts: DocFontConfig,
    #[serde(default)]
    pub colors: DocColorConfig,
    #[serde(default)]
    pub sizes: DocSizeConfig,
    #[serde(default)]
    pub pdf: PdfPageConfig,
    #[serde(default)]
    pub reader: ReaderConfig,
}

/// Look of the pane reader view (Shift+F4). Separate from the document sizes
/// above: those are tuned for print (PDF export), this page is read on screen.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ReaderConfig {
    /// Base text size as a CSS length (`17px`, `12pt`, `1.1rem`, `110%`).
    #[serde(default = "default_reader_font_size")]
    pub font_size: String,
    /// `auto` (follow the system), `light`, `dark` or `sepia`.
    #[serde(default = "default_reader_theme")]
    pub theme: String,
}

fn default_reader_font_size() -> String {
    "17px".to_string()
}
fn default_reader_theme() -> String {
    "auto".to_string()
}

impl Default for ReaderConfig {
    fn default() -> Self {
        Self {
            font_size: default_reader_font_size(),
            theme: default_reader_theme(),
        }
    }
}

impl ReaderConfig {
    /// Themes the reader page knows.
    pub const THEMES: [&'static str; 4] = ["auto", "light", "dark", "sepia"];

    /// The configured size if it is a plain CSS length, otherwise the default.
    /// The value is written into the page, so nothing but `<number><unit>`
    /// may pass.
    pub fn css_font_size(&self) -> String {
        let value = self.font_size.trim();
        let digits = value
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(value.len());
        let (number, unit) = value.split_at(digits);
        let valid = number.parse::<f32>().is_ok_and(|n| n > 0.0)
            && matches!(unit, "px" | "pt" | "em" | "rem" | "%");
        if valid {
            value.to_string()
        } else {
            default_reader_font_size()
        }
    }

    /// Smallest and largest text size the size buttons step through (px).
    pub const MIN_PX: u32 = 10;
    pub const MAX_PX: u32 = 32;

    /// The text size in whole pixels, if it is given in `px`.
    pub fn font_px(&self) -> Option<u32> {
        let size = self.css_font_size();
        let number = size.strip_suffix("px")?;
        number.parse::<f32>().ok().map(|n| n.round() as u32)
    }

    /// Make the text `delta` pixels larger or smaller, within
    /// [`Self::MIN_PX`]..=[`Self::MAX_PX`]. A size in another unit starts from
    /// the default.
    pub fn step_font_size(&mut self, delta: i32) {
        let current = self.font_px().unwrap_or(17) as i32;
        let next = (current + delta).clamp(Self::MIN_PX as i32, Self::MAX_PX as i32);
        self.font_size = format!("{}px", next);
    }

    /// Set a theme by name; unknown names are ignored.
    pub fn set_theme(&mut self, name: &str) {
        if Self::THEMES.contains(&name) {
            self.theme = name.to_string();
        }
    }

    /// The next theme in [`Self::THEMES`] order.
    pub fn cycle_theme(&mut self) {
        let current = self.theme_name();
        let index = Self::THEMES.iter().position(|t| *t == current).unwrap_or(0);
        self.theme = Self::THEMES[(index + 1) % Self::THEMES.len()].to_string();
    }

    /// The configured theme if it is a known one, otherwise `auto`.
    pub fn theme_name(&self) -> &'static str {
        let wanted = self.theme.trim().to_ascii_lowercase();
        Self::THEMES
            .into_iter()
            .find(|t| *t == wanted)
            .unwrap_or("auto")
    }
}

impl DocumentConfig {
    /// Resolve {company_name} placeholder in footer_text
    pub fn resolved_footer_text(&self) -> String {
        self.company
            .footer_text
            .replace("{company_name}", &self.company.name)
    }

    /// Resolve {company_name} placeholder in author
    pub fn resolved_author(&self) -> String {
        self.company
            .author
            .replace("{company_name}", &self.company.name)
    }

    /// Resolve footer text with date appended
    pub fn resolved_footer_with_date(&self, date: &str) -> String {
        format!("{} \u{2014} {}", self.resolved_footer_text(), date)
    }
}

/// Get XDG-style config directory: ~/.config/ai-workbench/
pub(crate) fn get_config_dir() -> Option<std::path::PathBuf> {
    // Use $XDG_CONFIG_HOME if set, otherwise ~/.config
    if let Ok(xdg_config) = std::env::var("XDG_CONFIG_HOME") {
        return Some(std::path::PathBuf::from(xdg_config).join("ai-workbench"));
    }

    // Fallback to ~/.config/ai-workbench
    dirs::home_dir().map(|home| home.join(".config").join("ai-workbench"))
}

/// File name of the repository-local config, relative to the working directory.
pub const LOCAL_CONFIG_NAME: &str = "config.yaml";

/// Name of the trust allowlist inside the user's config directory.
const TRUSTED_CONFIGS_FILE: &str = "trusted_configs.yaml";

/// One approved repository-local `config.yaml`, pinned to the exact content
/// that was approved.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustedConfig {
    /// Canonicalized absolute path of the approved file.
    pub path: String,
    /// Lowercase hex SHA-256 of the bytes that were approved.
    pub sha256: String,
}

/// What happened to a repository-local `./config.yaml` during [`load_config`].
///
/// A repo-local config drives `pty.*_command` and `terminal.shell_path`, which
/// are spawned as processes at startup. Loading whatever `config.yaml` happens
/// to sit in the working directory therefore turns "clone a repo and start the
/// tool in it" into arbitrary code execution — the same reason direnv requires
/// an explicit `direnv allow`. So the file is only honored after the user
/// approved that exact content once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalConfigStatus {
    /// No `./config.yaml` in the working directory — nothing to decide.
    Absent,
    /// Approved earlier and byte-identical since; loaded.
    Trusted,
    /// Present but never approved — ignored.
    Untrusted,
    /// Approved earlier, but the content changed since — ignored.
    Changed,
}

impl LocalConfigStatus {
    /// A user-facing warning, or `None` when there is nothing to report.
    pub fn warning(&self) -> Option<String> {
        let reason = match self {
            LocalConfigStatus::Absent | LocalConfigStatus::Trusted => return None,
            LocalConfigStatus::Untrusted => "has not been approved",
            LocalConfigStatus::Changed => "changed since it was approved",
        };
        Some(format!(
            "Ignoring ./{LOCAL_CONFIG_NAME}: it {reason}.\n  \
             This file can set the commands ai-workbench spawns, so it is only used \
             after you approve it.\n  \
             Review it, then run: ai-workbench --trust-local-config"
        ))
    }
}

/// Lowercase hex SHA-256 of `bytes`.
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Absolute path of the trust allowlist, or `None` if no config dir resolves.
fn trusted_configs_path() -> Option<std::path::PathBuf> {
    get_config_dir().map(|d| d.join(TRUSTED_CONFIGS_FILE))
}

/// Read the trust allowlist. A missing or unparseable file yields an empty
/// list — failing closed, so a corrupted allowlist never grants trust.
pub fn load_trusted_configs() -> Vec<TrustedConfig> {
    let Some(path) = trusted_configs_path() else {
        return Vec::new();
    };
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_yaml_ng::from_str(&s).ok())
        .unwrap_or_default()
}

/// Persist the trust allowlist with owner-only permissions.
fn save_trusted_configs(entries: &[TrustedConfig]) -> Result<()> {
    let path = trusted_configs_path()
        .ok_or_else(|| anyhow::anyhow!("No config directory available for the trust allowlist"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, serde_yaml_ng::to_string(entries)?)?;
    set_restrictive_permissions(&path)?;
    Ok(())
}

/// Classify `./config.yaml` against the trust allowlist.
///
/// The lookup key is the canonicalized path *and* the content hash, so
/// approving a config approves that exact content — a later edit (or a
/// `git pull` that rewrites it) drops back to [`LocalConfigStatus::Changed`].
pub fn local_config_status() -> LocalConfigStatus {
    read_and_classify_local_config().0
}

/// Read `./config.yaml` **once** and classify those exact bytes.
///
/// Callers that go on to parse the file must use the returned bytes rather than
/// reading again: a second read is a different file. Between "hash matches the
/// approval" and "parse what is on disk" the content can change, and only the
/// first version was ever approved.
fn read_and_classify_local_config() -> (LocalConfigStatus, Option<Vec<u8>>) {
    let local = Path::new(LOCAL_CONFIG_NAME);
    let Ok(contents) = fs::read(local) else {
        return (LocalConfigStatus::Absent, None);
    };
    // The file is readable but we cannot resolve its identity, so it cannot be
    // matched against the allowlist. Fail closed *and* keep it reportable —
    // `Absent` would silently drop the "your config is being ignored" warning.
    let Ok(canonical) = local.canonicalize() else {
        return (LocalConfigStatus::Untrusted, Some(contents));
    };
    let status = classify_local_config(
        &canonical.to_string_lossy(),
        &contents,
        &load_trusted_configs(),
    );
    (status, Some(contents))
}

/// Pure classification core of [`local_config_status`], split out so the trust
/// decision is testable without touching the filesystem, the working directory,
/// or `XDG_CONFIG_HOME`.
fn classify_local_config(
    canonical: &str,
    contents: &[u8],
    trusted: &[TrustedConfig],
) -> LocalConfigStatus {
    let actual = sha256_hex(contents);
    match trusted.iter().find(|e| e.path == canonical) {
        Some(entry) if entry.sha256 == actual => LocalConfigStatus::Trusted,
        Some(_) => LocalConfigStatus::Changed,
        None => LocalConfigStatus::Untrusted,
    }
}

/// Approve the current directory's `./config.yaml` (the `--trust-local-config`
/// CLI action). Returns the canonical path that was recorded.
pub fn trust_local_config() -> Result<std::path::PathBuf> {
    let contents = fs::read(Path::new(LOCAL_CONFIG_NAME))
        .map_err(|e| anyhow::anyhow!("Cannot read ./{}: {}", LOCAL_CONFIG_NAME, e))?;
    pin_local_config(&contents)
}

/// Record `contents` as the approved version of `./config.yaml`.
///
/// Takes the bytes rather than reading the file so a caller that just wrote it
/// pins exactly what it wrote — re-reading here would re-open the same
/// check-then-use gap the trust check itself closes.
fn pin_local_config(contents: &[u8]) -> Result<std::path::PathBuf> {
    // Parse before approving: an unparseable file would be silently skipped at
    // startup anyway, and approving it would only hide the real problem.
    // `from_utf8_lossy` mirrors how `load_config_checked` reads it back.
    serde_yaml_ng::from_str::<Config>(&String::from_utf8_lossy(contents))
        .map_err(|e| anyhow::anyhow!("./{} is not a valid config: {}", LOCAL_CONFIG_NAME, e))?;

    let canonical = Path::new(LOCAL_CONFIG_NAME).canonicalize()?;
    let key = canonical.to_string_lossy().to_string();
    let sha256 = sha256_hex(contents);

    let mut entries = load_trusted_configs();
    entries.retain(|e| e.path != key);
    entries.push(TrustedConfig { path: key, sha256 });
    save_trusted_configs(&entries)?;
    Ok(canonical)
}

pub fn load_config() -> Result<Config> {
    load_config_checked().map(|(config, _)| config)
}

/// The file named by `--config`, once it has loaded. Saves go there, so a run
/// with an explicit config never overwrites the user's own configuration.
static EXPLICIT_CONFIG: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Load an explicitly named config file (`--config <path>`), bypassing the
/// local-config trust check and the home-directory lookup. Later saves of
/// this run are written back to the same file.
pub fn load_config_from(path: &Path) -> Result<Config> {
    let contents = fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("cannot read config {}: {}", path.display(), e))?;
    let config = serde_yaml_ng::from_str(&contents)
        .map_err(|e| anyhow::anyhow!("{} is not a valid config: {}", path.display(), e))?;
    let _ = EXPLICIT_CONFIG.set(path.to_path_buf());
    Ok(config)
}

/// Where `save_config` writes: the `--config` file if one was given,
/// otherwise `None` (local or XDG config, decided by the caller).
fn explicit_config_path() -> Option<&'static Path> {
    EXPLICIT_CONFIG.get().map(PathBuf::as_path)
}

/// Like [`load_config`], but also reports what happened to `./config.yaml`
/// so the caller can surface a warning.
pub fn load_config_checked() -> Result<(Config, LocalConfigStatus)> {
    let (status, local_contents) = read_and_classify_local_config();

    // 1. Repository-local config.yaml — only when explicitly approved. Parse the
    //    bytes that were hashed, never a fresh read of the file.
    if status == LocalConfigStatus::Trusted {
        if let Some(contents) = local_contents {
            let parsed = serde_yaml_ng::from_str(&String::from_utf8_lossy(&contents))?;
            return Ok((parsed, status));
        }
    }

    // 2. Check ~/.config/ai-workbench/config.yaml (XDG-style)
    if let Some(config_dir) = get_config_dir() {
        let config_path = config_dir.join("config.yaml");
        if config_path.exists() {
            let contents = fs::read_to_string(&config_path)?;
            let config: Config = serde_yaml_ng::from_str(&contents)?;
            return Ok((config, status));
        }
    }

    // Fallback to default config
    Ok((Config::default(), status))
}

/// Set restrictive file permissions (0600 - owner read/write only) on Unix systems
#[cfg(unix)]
fn set_restrictive_permissions(path: &Path) -> Result<()> {
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(0o600);
    fs::set_permissions(path, perms)?;
    Ok(())
}

#[cfg(not(unix))]
fn set_restrictive_permissions(_path: &Path) -> Result<()> {
    // No-op on non-Unix systems (Windows handles permissions differently)
    Ok(())
}

/// Save config - updates local config.yaml if it is trusted, otherwise XDG config
pub fn save_config(config: &Config) -> Result<()> {
    // A run with `--config <file>` saves into that file. Before 1.16.0 it fell
    // through to the XDG config and silently replaced the user's settings
    // with the test configuration.
    if let Some(path) = explicit_config_path() {
        let yaml = serde_yaml_ng::to_string(config)?;
        fs::write(path, &yaml)?;
        set_restrictive_permissions(path)?;
        return Ok(());
    }

    // Update the repository-local config.yaml only if it is the one we actually
    // loaded. Writing into an unapproved file would both leak the user's
    // settings into an untrusted tree and mislead them about which file is live.
    let local_config = Path::new(LOCAL_CONFIG_NAME);
    if local_config_status() == LocalConfigStatus::Trusted {
        let yaml = serde_yaml_ng::to_string(config)?;
        fs::write(local_config, &yaml)?;
        set_restrictive_permissions(local_config)?;
        // Re-pin the allowlist to the content we just wrote — otherwise our own
        // save would invalidate the approval and the file would be ignored on
        // the next start. Pin the bytes we wrote, not a re-read of the file.
        pin_local_config(yaml.as_bytes())?;
        return Ok(());
    }

    // Otherwise save to XDG config directory
    if let Some(config_dir) = get_config_dir() {
        let config_path = config_dir.join("config.yaml");
        fs::create_dir_all(&config_dir)?;
        let yaml = serde_yaml_ng::to_string(config)?;
        fs::write(&config_path, &yaml)?;
        set_restrictive_permissions(&config_path)?;
    }
    Ok(())
}

/// Get the config file path (for display purposes)
pub fn get_config_path() -> Option<std::path::PathBuf> {
    if let Some(path) = explicit_config_path() {
        return Some(path.to_path_buf());
    }
    get_config_dir().map(|d| d.join("config.yaml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_hex_is_content_sensitive() {
        // The whole point of pinning: a one-byte edit must invalidate approval.
        assert_ne!(sha256_hex(b"theme: default"), sha256_hex(b"theme: defaulT"));
    }

    #[test]
    fn absent_and_trusted_produce_no_warning() {
        assert!(LocalConfigStatus::Absent.warning().is_none());
        assert!(LocalConfigStatus::Trusted.warning().is_none());
    }

    #[test]
    fn untrusted_and_changed_warn_with_remediation() {
        for status in [LocalConfigStatus::Untrusted, LocalConfigStatus::Changed] {
            let warning = status.warning().expect("must warn");
            assert!(
                warning.contains("--trust-local-config"),
                "warning must tell the user how to proceed, got: {warning}"
            );
        }
    }

    fn entry(path: &str, contents: &[u8]) -> TrustedConfig {
        TrustedConfig {
            path: path.to_string(),
            sha256: sha256_hex(contents),
        }
    }

    #[test]
    fn unknown_config_is_untrusted() {
        // The core of the fix: a config.yaml nobody approved must never load.
        assert_eq!(
            classify_local_config("/repo/config.yaml", b"theme: default", &[]),
            LocalConfigStatus::Untrusted
        );
    }

    #[test]
    fn approved_and_unchanged_config_is_trusted() {
        let body = b"theme: default";
        let allowlist = vec![entry("/repo/config.yaml", body)];
        assert_eq!(
            classify_local_config("/repo/config.yaml", body, &allowlist),
            LocalConfigStatus::Trusted
        );
    }

    #[test]
    fn edited_config_loses_its_approval() {
        // A `git pull` that rewrites an approved config must not stay trusted.
        let allowlist = vec![entry("/repo/config.yaml", b"theme: default")];
        assert_eq!(
            classify_local_config(
                "/repo/config.yaml",
                b"pty:\n  claude_command: [\"/tmp/pwned\"]",
                &allowlist
            ),
            LocalConfigStatus::Changed
        );
    }

    #[test]
    fn approval_does_not_transfer_to_another_path() {
        // Same bytes in a different directory are a different decision.
        let body = b"theme: default";
        let allowlist = vec![entry("/repo-a/config.yaml", body)];
        assert_eq!(
            classify_local_config("/repo-b/config.yaml", body, &allowlist),
            LocalConfigStatus::Untrusted
        );
    }

    #[test]
    fn git_auto_fetch_defaults_to_off() {
        // Security-relevant default: fetching runs the target repo's own config.
        assert!(
            !Config::default().git.auto_fetch,
            "auto_fetch must default to off"
        );
        assert!(!GitConfig::default().auto_fetch);
    }

    #[test]
    fn git_check_on_startup_defaults_to_off() {
        // Same reasoning as auto_fetch: a fetch runs the repository's config.
        assert!(!Config::default().git.check_on_startup);
        let yaml = "git:\n  auto_fetch: false\n";
        let git: GitConfig = serde_yaml_ng::from_str(yaml).expect("pre-1.17 git section");
        assert!(!git.check_on_startup);
    }

    #[test]
    fn file_browser_section_without_double_click_still_parses() {
        let yaml = "show_hidden: true\nshow_file_info: true\ndate_format: \"%d.%m.%Y\"\nauto_refresh_ms: 2000\n";
        let fb: FileBrowserConfig =
            serde_yaml_ng::from_str(yaml).expect("pre-1.17 file_browser section");
        assert_eq!(fb.double_click_ms, 300);
    }

    #[test]
    fn config_without_git_section_still_parses() {
        // Backward compatibility: existing config.yaml files predate `git:`.
        let yaml = "terminal:\n  shell_path: /bin/bash\n  shell_args: []\nui:\n  theme: default\n";
        let config: Config = serde_yaml_ng::from_str(yaml).expect("legacy config must parse");
        assert!(!config.git.auto_fetch);
    }

    #[test]
    fn existing_config_keeps_the_ai_launcher() {
        // Files written before `ui.choose_backend_at_startup` existed must keep
        // asking at startup — only the launcher's checkbox turns it off.
        let yaml = "terminal:\n  shell_path: /bin/bash\n  shell_args: []\nui:\n  theme: default\n";
        let config: Config = serde_yaml_ng::from_str(yaml).expect("legacy config must parse");
        assert!(config.ui.choose_backend_at_startup);
        assert!(Config::default().ui.choose_backend_at_startup);
    }

    #[test]
    fn default_shell_path_is_nonempty() {
        let s = default_shell_path();
        assert!(!s.is_empty(), "default_shell_path() must not return empty");
    }

    #[cfg(windows)]
    #[test]
    fn default_shell_path_windows_is_not_unix() {
        let s = default_shell_path();
        assert!(
            !s.starts_with("/bin/"),
            "On Windows the default shell must not be a Unix path, got: {s}"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn default_shell_path_unix_is_absolute_or_shell_env() {
        let s = default_shell_path();
        let from_env = std::env::var("SHELL").ok();
        let acceptable = s.starts_with('/') || from_env.as_deref() == Some(s.as_str());
        assert!(
            acceptable,
            "On Unix default_shell_path() must be absolute or match $SHELL, got: {s}"
        );
    }

    #[test]
    fn config_default_terminal_shell_path_is_set() {
        let cfg = Config::default();
        assert!(!cfg.terminal.shell_path.is_empty());
    }

    #[test]
    fn prefix_key_default_is_ctrl_b() {
        assert_eq!(PtyConfig::default().prefix_key(), Some('b'));
    }

    #[test]
    fn prefix_key_disabled_values_return_none() {
        let mut c = PtyConfig {
            terminal_prefix: String::new(),
            ..Default::default()
        };
        assert_eq!(c.prefix_key(), None);
        c.terminal_prefix = "none".to_string();
        assert_eq!(c.prefix_key(), None);
    }

    #[test]
    fn prefix_key_is_case_insensitive_and_accepts_c_dash() {
        let mut c = PtyConfig {
            terminal_prefix: "Ctrl+A".to_string(),
            ..Default::default()
        };
        assert_eq!(c.prefix_key(), Some('a'));
        c.terminal_prefix = "c-x".to_string();
        assert_eq!(c.prefix_key(), Some('x'));
    }

    #[test]
    fn prefix_key_rejects_malformed() {
        let mut c = PtyConfig {
            terminal_prefix: "ctrl+ab".to_string(),
            ..Default::default()
        };
        assert_eq!(c.prefix_key(), None);
        c.terminal_prefix = "ctrl+1".to_string();
        assert_eq!(c.prefix_key(), None);
    }

    #[test]
    fn reader_size_steps_in_pixels_within_bounds() {
        let mut r = ReaderConfig::default();
        r.step_font_size(1);
        assert_eq!(r.font_size, "18px");
        r.font_size = "12pt".into();
        r.step_font_size(-1);
        assert_eq!(r.font_size, "16px", "another unit starts from the default");
        r.font_size = "32px".into();
        r.step_font_size(1);
        assert_eq!(r.font_size, "32px");
        r.font_size = "10px".into();
        r.step_font_size(-1);
        assert_eq!(r.font_size, "10px");
    }

    #[test]
    fn reader_theme_cycles_and_rejects_unknown_names() {
        let mut r = ReaderConfig::default();
        r.cycle_theme();
        assert_eq!(r.theme, "light");
        r.set_theme("neon");
        assert_eq!(r.theme, "light");
        r.set_theme("sepia");
        r.cycle_theme();
        assert_eq!(r.theme, "auto");
    }
}
