//! Settings menu UI and state

use crate::app_detector::{self, DetectedApp};
use crate::config::Config;
use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph},
    Frame,
};

/// Join an argv vector into an editable command-line string. Empty → `fallback`.
fn join_command(argv: &[String], fallback: &str) -> String {
    if argv.is_empty() {
        fallback.to_string()
    } else {
        argv.join(" ")
    }
}

/// Split an edited command-line string into argv (shell-style). A blank input
/// or an unparseable line (e.g. an unbalanced quote) falls back to `[fallback]`
/// so the AI pane always has a runnable command.
fn split_command(line: &str, fallback: &str) -> Vec<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return vec![fallback.to_string()];
    }
    shlex::split(trimmed)
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![fallback.to_string()])
}

/// Settings categories
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsCategory {
    #[default]
    General,
    Layout,
    Paths,
    Document,
    Ssh,
    About,
}

impl SettingsCategory {
    pub fn all() -> &'static [SettingsCategory] {
        &[
            SettingsCategory::General,
            SettingsCategory::Layout,
            SettingsCategory::Paths,
            SettingsCategory::Document,
            SettingsCategory::Ssh,
            SettingsCategory::About,
        ]
    }

    pub fn title(&self) -> &'static str {
        match self {
            SettingsCategory::General => "General",
            SettingsCategory::Layout => "Layout",
            SettingsCategory::Paths => "Paths",
            SettingsCategory::Document => "Document",
            SettingsCategory::Ssh => "SSH",
            SettingsCategory::About => "About",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            SettingsCategory::General => SettingsCategory::Layout,
            SettingsCategory::Layout => SettingsCategory::Paths,
            SettingsCategory::Paths => SettingsCategory::Document,
            SettingsCategory::Document => SettingsCategory::Ssh,
            SettingsCategory::Ssh => SettingsCategory::About,
            SettingsCategory::About => SettingsCategory::General,
        }
    }

    pub fn prev(&self) -> Self {
        match self {
            SettingsCategory::General => SettingsCategory::About,
            SettingsCategory::Layout => SettingsCategory::General,
            SettingsCategory::Paths => SettingsCategory::Layout,
            SettingsCategory::Document => SettingsCategory::Paths,
            SettingsCategory::Ssh => SettingsCategory::Document,
            SettingsCategory::About => SettingsCategory::Ssh,
        }
    }
}

/// Which field is being edited in settings
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsField {
    // General
    ShellPath,
    ScrollbackLines,
    ShowHiddenFiles,
    Autosave,
    AutoRefreshMs,
    CheckForUpdates, // Action item, not editable
    // Layout
    FileBrowserWidth,
    PreviewWidth,
    RightPanelWidth,
    ClaudeHeight,
    // Paths
    ClaudePath,
    LazygitPath,
    OpenCodeCommand,
    PiCommand,
    CodexCommand,
    AntigravityCommand,
    OllamaOpenCodeCommand,
    OllamaPiCommand,
    Browser,
    ExternalEditor,
    ExportDir,
    RemotePagePort,
    // Document
    CompanyName,
    CompanyFooterText,
    CompanyAuthor,
    CompanyWebsite,
    DocBodyFont,
    DocBodyFontSize,
    DocCodeFont,
    DocCodeFontSize,
    DocTableFontSize,
    DocHeaderFontSize,
    DocLineHeight,
    DocCodeBg,
    DocHeadingSeparator,
    DocTableCellPadding,
    DocBlockquoteBorder,
    DocTableHeaderBg,
    DocTableBorder,
    DocPageSize,
    DocPageMargin,
    DocMarginTop,
    DocMarginRight,
    DocMarginBottom,
    DocMarginLeft,
    ReaderFontSize,
    ReaderTheme,
    // SSH
    SshEnabled,
    SshHelperPath,
    ResetSshHint, // Action item, not editable directly — toggles dismissed flag
}

// ── Dropdown types ─────────────────────────────────────────────────────

/// A single item in the app selection dropdown
#[derive(Debug, Clone)]
pub struct DropdownItem {
    /// Display text shown in the list
    pub display: String,
    /// Value to store in config
    pub value: String,
    /// Whether this is the "Custom path..." fallback entry
    pub is_custom: bool,
}

/// State for the browser/editor selection dropdown
#[derive(Debug, Clone)]
pub struct AppDropdownState {
    pub field: SettingsField,
    pub items: Vec<DropdownItem>,
    pub selected_idx: usize,
    pub scroll_offset: usize,
}

impl AppDropdownState {
    /// Maximum visible items before scrolling
    const MAX_VISIBLE: usize = 12;

    pub fn move_up(&mut self) {
        if self.selected_idx > 0 {
            self.selected_idx -= 1;
            if self.selected_idx < self.scroll_offset {
                self.scroll_offset = self.selected_idx;
            }
        }
    }

    pub fn move_down(&mut self) {
        if self.selected_idx + 1 < self.items.len() {
            self.selected_idx += 1;
            if self.selected_idx >= self.scroll_offset + Self::MAX_VISIBLE {
                self.scroll_offset = self.selected_idx + 1 - Self::MAX_VISIBLE;
            }
        }
    }
}

/// Screen areas of the clickable parts, recorded by the last render.
#[derive(Debug, Clone, Default)]
struct HitAreas {
    popup: Rect,
    /// One area per category tab, in [`SettingsCategory::all`] order.
    tabs: Vec<Rect>,
    /// The rows of the settings list; row 0 shows item `list_offset`.
    list: Rect,
    list_offset: usize,
    /// "s: Save & Close" and "Esc: Close" in the footer (empty while editing).
    save: Rect,
    close: Rect,
    /// Border and item rows of the app dropdown, when it is open.
    dropdown_popup: Rect,
    dropdown_list: Rect,
    /// What the areas were recorded for: category, editing, dropdown open.
    /// A click that arrives after the state changed but before the next
    /// render must not be resolved against them.
    rendered: Option<(SettingsCategory, bool, bool)>,
}

/// What a mouse click in the settings asks the caller to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsClick {
    /// Same as Enter: edit or toggle the selected row, pick the dropdown
    /// entry, or finish the edit in progress.
    Activate,
    /// Same as `s`: save and close.
    Save,
    /// Same as Esc.
    Close,
    /// Handled here, or a click on nothing.
    Handled,
}

fn contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

/// Footer text while neither editing nor choosing from a dropdown.
const FOOTER_NORMAL: &str =
    "Tab: Category │ j/k: Navigate │ Enter: Edit │ Space: Toggle │ s: Save & Close │ Esc: Close";
/// Footer text while a field is being edited.
const FOOTER_EDITING: &str = "Enter: Save │ Esc: Cancel │ Ctrl+V: Paste";

/// Settings menu state
#[derive(Debug, Clone)]
pub struct SettingsState {
    pub visible: bool,
    hit_areas: HitAreas,
    pub category: SettingsCategory,
    pub selected_idx: usize,
    pub editing: Option<SettingsField>,
    pub input_buffer: String,
    /// Cursor position inside `input_buffer` (char index, not byte index).
    pub input_cursor: usize,

    // Cached config values (editable copies)
    pub shell_path: String,
    pub scrollback_lines: usize,
    pub show_hidden_files: bool,
    pub autosave: bool,
    pub auto_refresh_ms: u64,
    pub choose_backend_at_startup: bool,
    pub show_claude_start_dialog: bool,
    pub git_check_on_startup: bool,
    pub file_browser_width: u16,
    pub preview_width: u16,
    pub right_panel_width: u16,
    pub claude_height: u16,
    pub claude_path: String,
    pub lazygit_path: String,
    /// Full command line for the OpenCode AI backend (e.g. `opencode --model x`).
    pub opencode_command: String,
    /// Full command line for the Pi AI backend.
    pub pi_command: String,
    /// Full command line for the Codex AI backend (e.g. `codex -s workspace-write`).
    pub codex_command: String,
    /// Full command line for the Antigravity AI backend.
    pub antigravity_command: String,
    /// Full command line for the Ollama OpenCode AI backend.
    pub ollama_opencode_command: String,
    /// Full command line for the Ollama Pi AI backend.
    pub ollama_pi_command: String,
    pub browser: String,
    pub external_editor: String,
    pub export_dir: String,
    pub remote_page_port: u16,
    // Document settings
    pub company_name: String,
    pub company_footer_text: String,
    pub company_author: String,
    pub company_website: String,
    pub doc_body_font: String,
    pub doc_body_font_size: String,
    pub doc_code_font: String,
    pub doc_code_font_size: String,
    pub doc_table_font_size: String,
    pub doc_header_font_size: String,
    pub doc_line_height: String,
    pub doc_code_bg: String,
    pub doc_heading_separator: String,
    pub doc_table_cell_padding: String,
    pub doc_blockquote_border: String,
    pub doc_table_header_bg: String,
    pub doc_table_border: String,
    pub doc_page_size: String,
    pub doc_page_margin: String,
    pub doc_margin_top: String,
    pub doc_margin_right: String,
    pub doc_margin_bottom: String,
    pub doc_margin_left: String,
    pub reader_font_size: String,
    pub reader_theme: String,
    // SSH settings (cached editable copies)
    pub ssh_enabled: bool,
    pub ssh_helper_path: String,
    pub ssh_notification_dismissed: bool,

    // App detection (cached)
    pub dropdown: Option<AppDropdownState>,
    pub detected_browsers: Vec<DetectedApp>,
    pub detected_editors: Vec<DetectedApp>,
    pub apps_detected: bool,

    // Track if changes were made
    pub has_changes: bool,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            visible: false,
            hit_areas: HitAreas::default(),
            category: SettingsCategory::General,
            selected_idx: 0,
            editing: None,
            input_buffer: String::new(),
            input_cursor: 0,
            shell_path: "/bin/bash".to_string(),
            scrollback_lines: 1000,
            show_hidden_files: true, // Show hidden files by default
            autosave: false,
            auto_refresh_ms: 2000,
            choose_backend_at_startup: true,
            show_claude_start_dialog: true,
            git_check_on_startup: false,
            file_browser_width: 20,
            preview_width: 50,
            right_panel_width: 30,
            claude_height: 40,
            claude_path: "claude".to_string(),
            lazygit_path: "lazygit".to_string(),
            opencode_command: "opencode".to_string(),
            pi_command: "pi".to_string(),
            codex_command: "codex".to_string(),
            antigravity_command: "agy".to_string(),
            ollama_opencode_command: "ollama launch opencode".to_string(),
            ollama_pi_command: "ollama launch pi".to_string(),
            browser: String::new(),
            external_editor: String::new(),
            export_dir: String::new(),
            remote_page_port: 8765,
            company_name: "Musterfirma".to_string(),
            company_footer_text: "Generated by {company_name}".to_string(),
            company_author: "{company_name}".to_string(),
            company_website: String::new(),
            doc_body_font: "Calibri, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
                .to_string(),
            doc_body_font_size: "10pt".to_string(),
            doc_code_font: "'SF Mono', Monaco, 'Cascadia Code', Consolas, monospace".to_string(),
            doc_code_font_size: "9pt".to_string(),
            doc_table_font_size: "9pt".to_string(),
            doc_header_font_size: "9pt".to_string(),
            doc_line_height: "1.6".to_string(),
            doc_code_bg: "#f4f4f4".to_string(),
            doc_heading_separator: "#cccccc".to_string(),
            doc_table_cell_padding: "6px 12px".to_string(),
            doc_blockquote_border: "#dddddd".to_string(),
            doc_table_header_bg: "#D5E8F0".to_string(),
            doc_table_border: "#999999".to_string(),
            doc_page_size: "A4".to_string(),
            doc_page_margin: "2.5cm".to_string(),
            doc_margin_top: String::new(),
            doc_margin_right: String::new(),
            doc_margin_bottom: String::new(),
            doc_margin_left: String::new(),
            reader_font_size: "17px".to_string(),
            reader_theme: "auto".to_string(),
            ssh_enabled: true,
            ssh_helper_path: String::new(),
            ssh_notification_dismissed: false,
            dropdown: None,
            detected_browsers: Vec::new(),
            detected_editors: Vec::new(),
            apps_detected: false,
            has_changes: false,
        }
    }
}

impl SettingsState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load settings from config
    pub fn load_from_config(&mut self, config: &Config) {
        self.shell_path = config.terminal.shell_path.clone();
        self.scrollback_lines = config.pty.scrollback_lines;
        self.show_hidden_files = config.file_browser.show_hidden;
        self.autosave = config.ui.autosave;
        self.auto_refresh_ms = config.file_browser.auto_refresh_ms;
        self.choose_backend_at_startup = config.ui.choose_backend_at_startup;
        self.show_claude_start_dialog = config.claude.show_permission_dialog;
        self.git_check_on_startup = config.git.check_on_startup;
        self.file_browser_width = config.layout.file_browser_width_percent;
        self.preview_width = config.layout.preview_width_percent;
        self.right_panel_width = config.layout.right_panel_width_percent;
        self.claude_height = config.layout.claude_height_percent;
        self.claude_path = config
            .pty
            .claude_command
            .first()
            .cloned()
            .unwrap_or_else(|| "claude".to_string());
        self.lazygit_path = config
            .pty
            .lazygit_command
            .first()
            .cloned()
            .unwrap_or_else(|| "lazygit".to_string());
        // Backend commands are full command lines (binary + args); join for editing.
        self.opencode_command = join_command(&config.pty.opencode_command, "opencode");
        self.pi_command = join_command(&config.pty.pi_command, "pi");
        self.codex_command = join_command(&config.pty.codex_command, "codex");
        self.antigravity_command = join_command(&config.pty.antigravity_command, "agy");
        self.ollama_opencode_command = join_command(&config.pty.ollama_opencode_command, "ollama");
        self.ollama_pi_command = join_command(&config.pty.ollama_pi_command, "ollama");
        self.browser = config.ui.browser.clone();
        self.external_editor = config.ui.external_editor.clone();
        self.export_dir = config.ui.export_dir.clone();
        self.remote_page_port = config.ui.remote_page_port;
        // Document settings
        self.company_name = config.document.company.name.clone();
        self.company_footer_text = config.document.company.footer_text.clone();
        self.company_author = config.document.company.author.clone();
        self.company_website = config.document.company.website.clone();
        self.doc_body_font = config.document.fonts.body.clone();
        self.doc_body_font_size = config.document.sizes.body.clone();
        self.doc_code_font = config.document.fonts.code.clone();
        self.doc_code_font_size = config.document.sizes.code.clone();
        self.doc_table_font_size = config.document.sizes.table.clone();
        self.doc_header_font_size = config.document.sizes.header.clone();
        self.doc_line_height = config.document.sizes.line_height.clone();
        self.doc_code_bg = config.document.colors.code_bg.clone();
        self.doc_heading_separator = config.document.colors.heading_separator.clone();
        self.doc_table_cell_padding = config.document.sizes.table_cell_padding.clone();
        self.doc_blockquote_border = config.document.colors.blockquote_border.clone();
        self.doc_table_header_bg = config.document.colors.table_header_bg.clone();
        self.doc_table_border = config.document.colors.table_border.clone();
        self.doc_page_size = config.document.pdf.page_size.clone();
        self.doc_page_margin = config.document.pdf.margin.clone();
        self.doc_margin_top = config.document.pdf.margin_top.clone();
        self.doc_margin_right = config.document.pdf.margin_right.clone();
        self.doc_margin_bottom = config.document.pdf.margin_bottom.clone();
        self.doc_margin_left = config.document.pdf.margin_left.clone();
        self.reader_font_size = config.document.reader.font_size.clone();
        self.reader_theme = config.document.reader.theme.clone();
        // SSH
        self.ssh_enabled = config.ssh.enabled;
        self.ssh_helper_path = config.ssh.image_paste_helper.clone().unwrap_or_default();
        self.ssh_notification_dismissed = config.ssh.notification_dismissed;
        self.has_changes = false;
    }

    /// Apply settings to config
    pub fn apply_to_config(&self, config: &mut Config) {
        config.terminal.shell_path = self.shell_path.clone();
        config.pty.scrollback_lines = self.scrollback_lines;
        config.file_browser.show_hidden = self.show_hidden_files;
        config.ui.autosave = self.autosave;
        config.file_browser.auto_refresh_ms = self.auto_refresh_ms;
        config.ui.choose_backend_at_startup = self.choose_backend_at_startup;
        config.claude.show_permission_dialog = self.show_claude_start_dialog;
        config.git.check_on_startup = self.git_check_on_startup;
        config.layout.file_browser_width_percent = self.file_browser_width;
        config.layout.preview_width_percent = self.preview_width;
        config.layout.right_panel_width_percent = self.right_panel_width;
        config.layout.claude_height_percent = self.claude_height;
        config.pty.claude_command = vec![self.claude_path.clone()];
        config.pty.lazygit_command = vec![self.lazygit_path.clone()];
        // Split full command lines into argv; fall back to the bare binary.
        config.pty.opencode_command = split_command(&self.opencode_command, "opencode");
        config.pty.pi_command = split_command(&self.pi_command, "pi");
        config.pty.codex_command = split_command(&self.codex_command, "codex");
        config.pty.antigravity_command = split_command(&self.antigravity_command, "agy");
        config.pty.ollama_opencode_command = split_command(&self.ollama_opencode_command, "ollama");
        config.pty.ollama_pi_command = split_command(&self.ollama_pi_command, "ollama");
        config.ui.browser = self.browser.clone();
        config.ui.external_editor = self.external_editor.clone();
        config.ui.export_dir = self.export_dir.clone();
        config.ui.remote_page_port = self.remote_page_port;
        // Document settings
        config.document.company.name = self.company_name.clone();
        config.document.company.footer_text = self.company_footer_text.clone();
        config.document.company.author = self.company_author.clone();
        config.document.company.website = self.company_website.clone();
        config.document.fonts.body = self.doc_body_font.clone();
        config.document.sizes.body = self.doc_body_font_size.clone();
        config.document.fonts.code = self.doc_code_font.clone();
        config.document.sizes.code = self.doc_code_font_size.clone();
        config.document.sizes.table = self.doc_table_font_size.clone();
        config.document.sizes.header = self.doc_header_font_size.clone();
        config.document.sizes.line_height = self.doc_line_height.clone();
        config.document.colors.code_bg = self.doc_code_bg.clone();
        config.document.colors.heading_separator = self.doc_heading_separator.clone();
        config.document.sizes.table_cell_padding = self.doc_table_cell_padding.clone();
        config.document.colors.blockquote_border = self.doc_blockquote_border.clone();
        config.document.colors.table_header_bg = self.doc_table_header_bg.clone();
        config.document.colors.table_border = self.doc_table_border.clone();
        config.document.pdf.page_size = self.doc_page_size.clone();
        config.document.pdf.margin = self.doc_page_margin.clone();
        config.document.pdf.margin_top = self.doc_margin_top.clone();
        config.document.pdf.margin_right = self.doc_margin_right.clone();
        config.document.pdf.margin_bottom = self.doc_margin_bottom.clone();
        config.document.pdf.margin_left = self.doc_margin_left.clone();
        config.document.reader.font_size = self.reader_font_size.clone();
        config.document.reader.theme = self.reader_theme.clone();
        // SSH
        config.ssh.enabled = self.ssh_enabled;
        config.ssh.image_paste_helper = if self.ssh_helper_path.is_empty() {
            None
        } else {
            Some(self.ssh_helper_path.clone())
        };
        config.ssh.notification_dismissed = self.ssh_notification_dismissed;
    }

    pub fn open(&mut self, config: &Config) {
        self.load_from_config(config);
        self.visible = true;
        self.category = SettingsCategory::General;
        self.selected_idx = 0;
        self.editing = None;
        self.dropdown = None;
        self.hit_areas = HitAreas::default();

        // Detect installed apps once
        if !self.apps_detected {
            self.detected_browsers = app_detector::detect_browsers();
            self.detected_editors = app_detector::detect_editors();
            self.apps_detected = true;
        }
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.editing = None;
        self.dropdown = None;
        self.input_buffer.clear();
        self.input_cursor = 0;
    }

    pub fn next_category(&mut self) {
        self.category = self.category.next();
        self.selected_idx = 0;
    }

    pub fn prev_category(&mut self) {
        self.category = self.category.prev();
        self.selected_idx = 0;
    }

    /// Apply a mouse click at `(x, y)`, by the areas of the last render.
    ///
    /// A tab switches the category. A row is selected by the first click and
    /// activated by a click while selected. While a field is being edited a
    /// click elsewhere in the dialog finishes the edit, as Enter does; a click
    /// outside the dialog is then ignored rather than discarding the input.
    pub fn click(&mut self, x: u16, y: u16) -> SettingsClick {
        let areas = self.hit_areas.clone();
        let now = (
            self.category,
            self.editing.is_some(),
            self.dropdown.is_some(),
        );
        if areas.rendered != Some(now) {
            return SettingsClick::Handled;
        }
        if let Some(dropdown) = self.dropdown.as_mut() {
            if contains(areas.dropdown_list, x, y) {
                let index = dropdown.scroll_offset + (y - areas.dropdown_list.y) as usize;
                if index < dropdown.items.len() {
                    dropdown.selected_idx = index;
                    return SettingsClick::Activate;
                }
            } else if !contains(areas.dropdown_popup, x, y) {
                self.dropdown = None;
            }
            return SettingsClick::Handled;
        }

        let inside = contains(areas.popup, x, y);
        let row = contains(areas.list, x, y)
            .then(|| areas.list_offset + (y - areas.list.y) as usize)
            .filter(|index| *index < self.item_count());

        if self.editing.is_some() {
            // The footer's "Esc: Cancel" discards; any other click in the
            // dialog away from the edited row finishes the edit.
            return if contains(areas.close, x, y) {
                SettingsClick::Close
            } else if inside && row != Some(self.selected_idx) {
                SettingsClick::Activate
            } else {
                SettingsClick::Handled
            };
        }
        if !inside {
            return SettingsClick::Close;
        }
        if let Some(tab) = areas.tabs.iter().position(|rect| contains(*rect, x, y)) {
            if let Some(category) = SettingsCategory::all().get(tab) {
                if *category != self.category {
                    self.category = *category;
                    self.selected_idx = 0;
                }
            }
            return SettingsClick::Handled;
        }
        if let Some(index) = row {
            if self.selected_idx == index {
                return SettingsClick::Activate;
            }
            self.selected_idx = index;
            return SettingsClick::Handled;
        }
        if contains(areas.save, x, y) {
            return SettingsClick::Save;
        }
        if contains(areas.close, x, y) {
            return SettingsClick::Close;
        }
        SettingsClick::Handled
    }

    /// Mouse wheel: move the selection (or the dropdown's) by one row.
    pub fn scroll(&mut self, down: bool) {
        if self.has_dropdown() {
            if down {
                self.dropdown_move_down();
            } else {
                self.dropdown_move_up();
            }
        } else if self.editing.is_none() {
            if down {
                self.move_down();
            } else {
                self.move_up();
            }
        }
    }

    pub fn item_count(&self) -> usize {
        match self.category {
            // shell, scrollback, hidden, autosave, auto-refresh, AI launcher,
            // Claude dialog, git check at startup, check updates
            SettingsCategory::General => 9,
            SettingsCategory::Layout => 4, // file_browser, preview, right_panel, claude_height
            SettingsCategory::Paths => 12, // AI commands, lazygit, browser, editor, export, page port
            SettingsCategory::Document => 25,
            SettingsCategory::Ssh => 3, // enabled, helper path, reset hint
            SettingsCategory::About => 0,
        }
    }

    /// Check if the currently selected item is the "Check for Updates" action
    pub fn is_check_updates_selected(&self) -> bool {
        self.category == SettingsCategory::General && self.selected_idx == 8
    }

    pub fn move_up(&mut self) {
        if self.selected_idx > 0 {
            self.selected_idx -= 1;
        }
    }

    pub fn move_down(&mut self) {
        let max = self.item_count().saturating_sub(1);
        if self.selected_idx < max {
            self.selected_idx += 1;
        }
    }

    /// Start editing the currently selected field
    pub fn start_editing(&mut self) {
        let field = match self.category {
            SettingsCategory::General => match self.selected_idx {
                0 => Some(SettingsField::ShellPath),
                1 => Some(SettingsField::ScrollbackLines),
                2 => Some(SettingsField::ShowHiddenFiles),
                3 => Some(SettingsField::Autosave),
                4 => Some(SettingsField::AutoRefreshMs),
                _ => None,
            },
            SettingsCategory::Layout => match self.selected_idx {
                0 => Some(SettingsField::FileBrowserWidth),
                1 => Some(SettingsField::PreviewWidth),
                2 => Some(SettingsField::RightPanelWidth),
                3 => Some(SettingsField::ClaudeHeight),
                _ => None,
            },
            SettingsCategory::Paths => match self.selected_idx {
                0 => Some(SettingsField::ClaudePath),
                1 => Some(SettingsField::LazygitPath),
                2 => Some(SettingsField::OpenCodeCommand),
                3 => Some(SettingsField::PiCommand),
                4 => Some(SettingsField::CodexCommand),
                5 => Some(SettingsField::AntigravityCommand),
                6 => Some(SettingsField::OllamaOpenCodeCommand),
                7 => Some(SettingsField::OllamaPiCommand),
                8 => Some(SettingsField::Browser),
                9 => Some(SettingsField::ExternalEditor),
                10 => Some(SettingsField::ExportDir),
                11 => Some(SettingsField::RemotePagePort),
                _ => None,
            },
            SettingsCategory::Document => match self.selected_idx {
                0 => Some(SettingsField::CompanyName),
                1 => Some(SettingsField::CompanyFooterText),
                2 => Some(SettingsField::CompanyAuthor),
                3 => Some(SettingsField::CompanyWebsite),
                4 => Some(SettingsField::DocBodyFont),
                5 => Some(SettingsField::DocBodyFontSize),
                6 => Some(SettingsField::DocCodeFont),
                7 => Some(SettingsField::DocCodeFontSize),
                8 => Some(SettingsField::DocTableFontSize),
                9 => Some(SettingsField::DocHeaderFontSize),
                10 => Some(SettingsField::DocLineHeight),
                11 => Some(SettingsField::DocCodeBg),
                12 => Some(SettingsField::DocHeadingSeparator),
                13 => Some(SettingsField::DocTableCellPadding),
                14 => Some(SettingsField::DocBlockquoteBorder),
                15 => Some(SettingsField::DocTableHeaderBg),
                16 => Some(SettingsField::DocTableBorder),
                17 => Some(SettingsField::DocPageSize),
                18 => Some(SettingsField::DocPageMargin),
                19 => Some(SettingsField::DocMarginTop),
                20 => Some(SettingsField::DocMarginRight),
                21 => Some(SettingsField::DocMarginBottom),
                22 => Some(SettingsField::DocMarginLeft),
                23 => Some(SettingsField::ReaderFontSize),
                24 => Some(SettingsField::ReaderTheme),
                _ => None,
            },
            SettingsCategory::Ssh => match self.selected_idx {
                0 => Some(SettingsField::SshEnabled),
                1 => Some(SettingsField::SshHelperPath),
                2 => Some(SettingsField::ResetSshHint),
                _ => None,
            },
            _ => None,
        };

        if let Some(f) = field {
            // Browser and ExternalEditor open a dropdown instead of text input
            match &f {
                SettingsField::Browser => {
                    self.open_browser_dropdown();
                    return;
                }
                SettingsField::ExternalEditor => {
                    self.open_editor_dropdown();
                    return;
                }
                // SSH bool/action fields toggle in place — no text editor.
                SettingsField::SshEnabled => {
                    self.ssh_enabled = !self.ssh_enabled;
                    self.has_changes = true;
                    return;
                }
                SettingsField::ResetSshHint => {
                    // Reset = "show the hint again next time".
                    self.ssh_notification_dismissed = false;
                    self.has_changes = true;
                    return;
                }
                _ => {}
            }

            self.input_buffer = match &f {
                SettingsField::ShellPath => self.shell_path.clone(),
                SettingsField::ScrollbackLines => self.scrollback_lines.to_string(),
                SettingsField::ShowHiddenFiles => self.show_hidden_files.to_string(),
                SettingsField::Autosave => self.autosave.to_string(),
                SettingsField::AutoRefreshMs => self.auto_refresh_ms.to_string(),
                SettingsField::FileBrowserWidth => self.file_browser_width.to_string(),
                SettingsField::PreviewWidth => self.preview_width.to_string(),
                SettingsField::RightPanelWidth => self.right_panel_width.to_string(),
                SettingsField::ClaudeHeight => self.claude_height.to_string(),
                SettingsField::ClaudePath => self.claude_path.clone(),
                SettingsField::LazygitPath => self.lazygit_path.clone(),
                SettingsField::OpenCodeCommand => self.opencode_command.clone(),
                SettingsField::PiCommand => self.pi_command.clone(),
                SettingsField::CodexCommand => self.codex_command.clone(),
                SettingsField::AntigravityCommand => self.antigravity_command.clone(),
                SettingsField::OllamaOpenCodeCommand => self.ollama_opencode_command.clone(),
                SettingsField::OllamaPiCommand => self.ollama_pi_command.clone(),
                SettingsField::ExportDir => self.export_dir.clone(),
                SettingsField::RemotePagePort => self.remote_page_port.to_string(),
                SettingsField::CompanyName => self.company_name.clone(),
                SettingsField::CompanyFooterText => self.company_footer_text.clone(),
                SettingsField::CompanyAuthor => self.company_author.clone(),
                SettingsField::CompanyWebsite => self.company_website.clone(),
                SettingsField::DocBodyFont => self.doc_body_font.clone(),
                SettingsField::DocBodyFontSize => self.doc_body_font_size.clone(),
                SettingsField::DocCodeFont => self.doc_code_font.clone(),
                SettingsField::DocCodeFontSize => self.doc_code_font_size.clone(),
                SettingsField::DocTableFontSize => self.doc_table_font_size.clone(),
                SettingsField::DocHeaderFontSize => self.doc_header_font_size.clone(),
                SettingsField::DocLineHeight => self.doc_line_height.clone(),
                SettingsField::DocCodeBg => self.doc_code_bg.clone(),
                SettingsField::DocHeadingSeparator => self.doc_heading_separator.clone(),
                SettingsField::DocTableCellPadding => self.doc_table_cell_padding.clone(),
                SettingsField::DocBlockquoteBorder => self.doc_blockquote_border.clone(),
                SettingsField::DocTableHeaderBg => self.doc_table_header_bg.clone(),
                SettingsField::DocTableBorder => self.doc_table_border.clone(),
                SettingsField::DocPageSize => self.doc_page_size.clone(),
                SettingsField::DocPageMargin => self.doc_page_margin.clone(),
                SettingsField::DocMarginTop => self.doc_margin_top.clone(),
                SettingsField::DocMarginRight => self.doc_margin_right.clone(),
                SettingsField::DocMarginBottom => self.doc_margin_bottom.clone(),
                SettingsField::DocMarginLeft => self.doc_margin_left.clone(),
                SettingsField::ReaderFontSize => self.reader_font_size.clone(),
                SettingsField::ReaderTheme => self.reader_theme.clone(),
                SettingsField::SshHelperPath => self.ssh_helper_path.clone(),
                SettingsField::Browser | SettingsField::ExternalEditor => unreachable!(),
                SettingsField::CheckForUpdates => {
                    unreachable!("CheckForUpdates is an action, not a field")
                }
                SettingsField::SshEnabled | SettingsField::ResetSshHint => {
                    unreachable!("SSH toggles handled inline above")
                }
            };
            self.input_cursor = self.input_buffer.chars().count();
            self.editing = Some(f);
        }
    }

    /// Start text-based editing for a field (used by "Custom path..." dropdown option)
    pub fn start_text_editing(&mut self, field: SettingsField) {
        self.input_buffer = match &field {
            SettingsField::Browser => self.browser.clone(),
            SettingsField::ExternalEditor => self.external_editor.clone(),
            _ => String::new(),
        };
        self.input_cursor = self.input_buffer.chars().count();
        self.editing = Some(field);
    }

    /// Open dropdown for browser selection
    fn open_browser_dropdown(&mut self) {
        let mut items = vec![DropdownItem {
            display: "(system default)".to_string(),
            value: String::new(),
            is_custom: false,
        }];

        for app in &self.detected_browsers {
            items.push(DropdownItem {
                display: app.display_name.clone(),
                value: app.command.clone(),
                is_custom: false,
            });
        }

        items.push(DropdownItem {
            display: "Custom path...".to_string(),
            value: String::new(),
            is_custom: true,
        });

        // Pre-select the current value
        let selected_idx = items
            .iter()
            .position(|item| !item.is_custom && item.value == self.browser)
            .unwrap_or(0);

        self.dropdown = Some(AppDropdownState {
            field: SettingsField::Browser,
            items,
            selected_idx,
            scroll_offset: 0,
        });
    }

    /// Open dropdown for editor selection
    fn open_editor_dropdown(&mut self) {
        let mut items = vec![DropdownItem {
            display: "(not configured)".to_string(),
            value: String::new(),
            is_custom: false,
        }];

        for app in &self.detected_editors {
            items.push(DropdownItem {
                display: app.display_name.clone(),
                value: app.command.clone(),
                is_custom: false,
            });
        }

        items.push(DropdownItem {
            display: "Custom path...".to_string(),
            value: String::new(),
            is_custom: true,
        });

        // Pre-select the current value
        let selected_idx = items
            .iter()
            .position(|item| !item.is_custom && item.value == self.external_editor)
            .unwrap_or(0);

        self.dropdown = Some(AppDropdownState {
            field: SettingsField::ExternalEditor,
            items,
            selected_idx,
            scroll_offset: 0,
        });
    }

    /// Move dropdown selection up
    pub fn dropdown_move_up(&mut self) {
        if let Some(dd) = &mut self.dropdown {
            dd.move_up();
        }
    }

    /// Move dropdown selection down
    pub fn dropdown_move_down(&mut self) {
        if let Some(dd) = &mut self.dropdown {
            dd.move_down();
        }
    }

    /// Confirm dropdown selection. Returns true if "Custom path..." was selected
    /// (caller should then handle text input mode).
    pub fn dropdown_confirm(&mut self) -> bool {
        if let Some(dd) = self.dropdown.take() {
            if let Some(item) = dd.items.get(dd.selected_idx) {
                if item.is_custom {
                    // Open text input for custom path
                    self.start_text_editing(dd.field);
                    return true;
                }
                match dd.field {
                    SettingsField::Browser => {
                        self.browser = item.value.clone();
                    }
                    SettingsField::ExternalEditor => {
                        self.external_editor = item.value.clone();
                    }
                    _ => {}
                }
                self.has_changes = true;
            }
        }
        false
    }

    /// Toggle boolean field or select template
    pub fn toggle_or_select(&mut self) {
        match self.category {
            SettingsCategory::General => match self.selected_idx {
                2 => {
                    self.show_hidden_files = !self.show_hidden_files;
                    self.has_changes = true;
                }
                3 => {
                    self.autosave = !self.autosave;
                    self.has_changes = true;
                }
                5 => {
                    self.choose_backend_at_startup = !self.choose_backend_at_startup;
                    self.has_changes = true;
                }
                6 => {
                    self.show_claude_start_dialog = !self.show_claude_start_dialog;
                    self.has_changes = true;
                }
                7 => {
                    self.git_check_on_startup = !self.git_check_on_startup;
                    self.has_changes = true;
                }
                _ => self.start_editing(),
            },
            _ => self.start_editing(),
        }
    }

    /// Finish editing and apply value
    pub fn finish_editing(&mut self) {
        if let Some(field) = self.editing.take() {
            let value = self.input_buffer.trim().to_string();
            match field {
                SettingsField::ShellPath => self.shell_path = value,
                SettingsField::ScrollbackLines => {
                    if let Ok(v) = value.parse::<usize>() {
                        self.scrollback_lines = v.clamp(100, 100000);
                    }
                }
                SettingsField::ShowHiddenFiles => {
                    self.show_hidden_files = value.to_lowercase() == "true";
                }
                SettingsField::Autosave => {
                    self.autosave = value.to_lowercase() == "true";
                }
                SettingsField::AutoRefreshMs => {
                    if let Ok(v) = value.parse::<u64>() {
                        self.auto_refresh_ms = v.clamp(0, 60000);
                    }
                }
                SettingsField::FileBrowserWidth => {
                    if let Ok(v) = value.parse::<u16>() {
                        self.file_browser_width = v.clamp(10, 50);
                    }
                }
                SettingsField::PreviewWidth => {
                    if let Ok(v) = value.parse::<u16>() {
                        self.preview_width = v.clamp(20, 80);
                    }
                }
                SettingsField::RightPanelWidth => {
                    if let Ok(v) = value.parse::<u16>() {
                        self.right_panel_width = v.clamp(0, 50);
                    }
                }
                SettingsField::ClaudeHeight => {
                    if let Ok(v) = value.parse::<u16>() {
                        self.claude_height = v.clamp(20, 80);
                    }
                }
                SettingsField::ClaudePath => self.claude_path = value,
                SettingsField::LazygitPath => self.lazygit_path = value,
                SettingsField::OpenCodeCommand => self.opencode_command = value,
                SettingsField::PiCommand => self.pi_command = value,
                SettingsField::CodexCommand => self.codex_command = value,
                SettingsField::AntigravityCommand => self.antigravity_command = value,
                SettingsField::OllamaOpenCodeCommand => self.ollama_opencode_command = value,
                SettingsField::OllamaPiCommand => self.ollama_pi_command = value,
                SettingsField::Browser => self.browser = value,
                SettingsField::ExternalEditor => self.external_editor = value,
                SettingsField::ExportDir => self.export_dir = value,
                SettingsField::RemotePagePort => {
                    // 0 = off; below 1024 would need root on the server.
                    if let Ok(v) = value.trim().parse::<u16>() {
                        if v == 0 || v >= 1024 {
                            self.remote_page_port = v;
                        }
                    }
                }
                SettingsField::CompanyName => self.company_name = value,
                SettingsField::CompanyFooterText => self.company_footer_text = value,
                SettingsField::CompanyAuthor => self.company_author = value,
                SettingsField::CompanyWebsite => self.company_website = value,
                SettingsField::DocBodyFont => self.doc_body_font = value,
                SettingsField::DocBodyFontSize => self.doc_body_font_size = value,
                SettingsField::DocCodeFont => self.doc_code_font = value,
                SettingsField::DocCodeFontSize => self.doc_code_font_size = value,
                SettingsField::DocTableFontSize => self.doc_table_font_size = value,
                SettingsField::DocHeaderFontSize => self.doc_header_font_size = value,
                SettingsField::DocLineHeight => self.doc_line_height = value,
                SettingsField::DocCodeBg => self.doc_code_bg = value,
                SettingsField::DocHeadingSeparator => self.doc_heading_separator = value,
                SettingsField::DocTableCellPadding => self.doc_table_cell_padding = value,
                SettingsField::DocBlockquoteBorder => self.doc_blockquote_border = value,
                SettingsField::DocTableHeaderBg => self.doc_table_header_bg = value,
                SettingsField::DocTableBorder => self.doc_table_border = value,
                SettingsField::DocPageSize => self.doc_page_size = value,
                SettingsField::DocPageMargin => self.doc_page_margin = value,
                SettingsField::DocMarginTop => self.doc_margin_top = value,
                SettingsField::DocMarginRight => self.doc_margin_right = value,
                SettingsField::DocMarginBottom => self.doc_margin_bottom = value,
                SettingsField::DocMarginLeft => self.doc_margin_left = value,
                SettingsField::ReaderFontSize => self.reader_font_size = value,
                SettingsField::ReaderTheme => self.reader_theme = value,
                SettingsField::SshHelperPath => self.ssh_helper_path = value,
                SettingsField::CheckForUpdates => {} // Action, not a field to edit
                SettingsField::SshEnabled | SettingsField::ResetSshHint => {} // Toggled inline above
            }
            self.has_changes = true;
            self.input_buffer.clear();
            self.input_cursor = 0;
        }
    }

    pub fn cancel_editing(&mut self) {
        self.editing = None;
        self.input_buffer.clear();
        self.input_cursor = 0;
    }

    /// Move cursor one character left, clamping at the start.
    pub fn cursor_left(&mut self) {
        if self.input_cursor > 0 {
            self.input_cursor -= 1;
        }
    }

    /// Move cursor one character right, clamping at the end of `input_buffer`.
    pub fn cursor_right(&mut self) {
        let max = self.input_buffer.chars().count();
        if self.input_cursor < max {
            self.input_cursor += 1;
        }
    }

    /// Move cursor to the start of `input_buffer`.
    pub fn cursor_home(&mut self) {
        self.input_cursor = 0;
    }

    /// Move cursor to the end of `input_buffer`.
    pub fn cursor_end(&mut self) {
        self.input_cursor = self.input_buffer.chars().count();
    }

    /// Insert a character at the current cursor position and advance cursor.
    pub fn insert_char(&mut self, c: char) {
        if self.input_cursor >= self.input_buffer.chars().count() {
            self.input_buffer.push(c);
        } else {
            let pos = self
                .input_buffer
                .char_indices()
                .nth(self.input_cursor)
                .map(|(i, _)| i)
                .unwrap_or(self.input_buffer.len());
            self.input_buffer.insert(pos, c);
        }
        self.input_cursor += 1;
    }

    /// Delete the character before the cursor (Backspace).
    pub fn delete_before_cursor(&mut self) {
        if self.input_cursor > 0 {
            self.input_cursor -= 1;
            let pos = self
                .input_buffer
                .char_indices()
                .nth(self.input_cursor)
                .map(|(i, _)| i)
                .unwrap_or(self.input_buffer.len());
            let next = self.input_buffer[pos..].chars().next();
            if let Some(c) = next {
                let len = c.len_utf8();
                self.input_buffer.replace_range(pos..pos + len, "");
            }
        }
    }

    /// Delete the character at the cursor (Delete key).
    pub fn delete_at_cursor(&mut self) {
        let pos = self
            .input_buffer
            .char_indices()
            .nth(self.input_cursor)
            .map(|(i, _)| i)
            .unwrap_or(self.input_buffer.len());
        if pos < self.input_buffer.len() {
            let c = self.input_buffer[pos..].chars().next().unwrap_or('\0');
            let len = c.len_utf8();
            self.input_buffer.replace_range(pos..pos + len, "");
        }
    }

    /// Insert a string at the current cursor position and advance cursor.
    pub fn insert_str(&mut self, text: &str) {
        if self.input_cursor >= self.input_buffer.chars().count() {
            self.input_buffer.push_str(text);
        } else {
            let pos = self
                .input_buffer
                .char_indices()
                .nth(self.input_cursor)
                .map(|(i, _)| i)
                .unwrap_or(self.input_buffer.len());
            self.input_buffer.insert_str(pos, text);
        }
        // Only count actual Unicode characters for the cursor.
        self.input_cursor += text.chars().count();
    }

    /// Get selected template (if any)
    /// Check if dropdown is currently active
    pub fn has_dropdown(&self) -> bool {
        self.dropdown.is_some()
    }
}

/// Render the settings menu
pub fn render(frame: &mut Frame, area: Rect, state: &mut SettingsState) {
    // Create centered popup (70% width, 80% height)
    let popup_width = (area.width as f32 * 0.7) as u16;
    let popup_height = (area.height as f32 * 0.8) as u16;
    let popup_x = (area.width.saturating_sub(popup_width)) / 2;
    let popup_y = (area.height.saturating_sub(popup_height)) / 2;

    let popup_area = Rect::new(popup_x, popup_y, popup_width, popup_height);

    // Clear the popup area
    frame.render_widget(Clear, popup_area);

    // Main container
    let block = Block::default()
        .title(" ⚙ Settings ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = block.inner(popup_area);
    frame.render_widget(block, popup_area);

    // Layout: tabs on top, content below, footer at bottom
    let layout = Layout::vertical([
        Constraint::Length(3), // Category tabs
        Constraint::Min(1),    // Content
        Constraint::Length(3), // Footer
    ])
    .split(inner);

    render_category_tabs(frame, layout[0], state);
    render_category_content(frame, layout[1], state);
    render_footer(frame, layout[2], state);

    // Render dropdown overlay on top if active
    if state.dropdown.is_some() {
        render_app_dropdown(frame, popup_area, state);
    }

    state.hit_areas = hit_areas(state, popup_area, layout[0], layout[1], layout[2]);
}

/// Where the clickable parts were just drawn. Mirrors the geometry of the
/// render functions; `click_areas_sit_on_the_text_they_stand_for` holds the
/// two together.
fn hit_areas(
    state: &SettingsState,
    popup: Rect,
    tabs_area: Rect,
    content: Rect,
    footer: Rect,
) -> HitAreas {
    // Start column of a `width` wide text centered in `area`.
    // Same rounding as ratatui's centered alignment: half minus half.
    let centered = |area: Rect, width: u16| area.x + (area.width / 2).saturating_sub(width / 2);
    let clip = |x: u16, width: u16, y: u16, area: Rect| {
        let end = area.x + area.width;
        let x = x.min(end);
        Rect::new(x, y, width.min(end - x), area.height.min(1))
    };

    let widths: Vec<u16> = SettingsCategory::all()
        .iter()
        .map(|c| c.title().chars().count() as u16 + 2)
        .collect();
    let mut x = centered(tabs_area, widths.iter().sum());
    let mut tabs = Vec::new();
    for width in widths {
        tabs.push(clip(x, width, tabs_area.y, tabs_area));
        x = x.saturating_add(width);
    }

    let (list, list_offset) = match state.category {
        SettingsCategory::About => (Rect::default(), 0),
        // Banner (3 rows) and a blank row above the list, see `render_ssh`.
        SettingsCategory::Ssh => (
            Rect::new(
                content.x,
                content.y.saturating_add(4),
                content.width,
                content.height.saturating_sub(4),
            ),
            0,
        ),
        SettingsCategory::Document => (content, document_offset(state, content)),
        _ => (content, 0),
    };

    let mut areas = HitAreas {
        popup,
        tabs,
        list,
        list_offset,
        rendered: Some((
            state.category,
            state.editing.is_some(),
            state.dropdown.is_some(),
        )),
        ..HitAreas::default()
    };

    if let Some(dropdown) = &state.dropdown {
        areas.dropdown_popup = dropdown_area(popup, dropdown.items.len());
        areas.dropdown_list = Block::default()
            .borders(Borders::ALL)
            .inner(areas.dropdown_popup);
    } else if footer.height >= 2 {
        // The footer text sits below the block's top border, centered.
        let editing = state.editing.is_some();
        let text = if editing {
            FOOTER_EDITING
        } else {
            FOOTER_NORMAL
        };
        let start = centered(footer, text.chars().count() as u16);
        let part = |label: &str| match text.find(label) {
            Some(byte) => clip(
                start.saturating_add(text[..byte].chars().count() as u16),
                label.chars().count() as u16,
                footer.y + 1,
                footer,
            ),
            None => Rect::default(),
        };
        if editing {
            // "Enter: Save" needs no area: any click away from the edited
            // row finishes the edit. Only cancelling is a distinct action.
            areas.close = part("Esc: Cancel");
        } else {
            areas.save = part("s: Save & Close");
            areas.close = part("Esc: Close");
        }
    }
    areas
}

/// First row shown of the Document list. It moves only as far as needed to
/// keep the selection in view, starting from where the last render left it:
/// a row the user just clicked must still be under the pointer for the second
/// click.
fn document_offset(state: &SettingsState, area: Rect) -> usize {
    let visible = (area.height as usize).max(1);
    let previous = match state.hit_areas.rendered {
        Some((SettingsCategory::Document, _, _)) => state.hit_areas.list_offset,
        _ => 0,
    };
    let offset = previous.min(state.item_count().saturating_sub(visible));
    if state.selected_idx < offset {
        state.selected_idx
    } else if state.selected_idx >= offset + visible {
        state.selected_idx + 1 - visible
    } else {
        offset
    }
}

/// Area of the app dropdown, centered over the settings popup.
fn dropdown_area(popup_area: Rect, item_count: usize) -> Rect {
    let width = popup_area.width.saturating_sub(8).min(60);
    let height = item_count.min(AppDropdownState::MAX_VISIBLE) as u16 + 2; // borders
    Rect::new(
        popup_area.x + (popup_area.width.saturating_sub(width)) / 2,
        popup_area.y + (popup_area.height.saturating_sub(height)) / 2,
        width,
        height,
    )
}

fn render_category_tabs(frame: &mut Frame, area: Rect, state: &SettingsState) {
    let tabs: Vec<Span> = SettingsCategory::all()
        .iter()
        .map(|cat| {
            let style = if *cat == state.category {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            Span::styled(format!(" {} ", cat.title()), style)
        })
        .collect();

    let tabs_line = Line::from(tabs);
    let tabs_widget = Paragraph::new(tabs_line)
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::BOTTOM));
    frame.render_widget(tabs_widget, area);
}

fn render_ssh(frame: &mut Frame, area: Rect, state: &SettingsState) {
    let chunks = Layout::vertical([
        Constraint::Length(3), // detection banner
        Constraint::Length(1),
        Constraint::Min(1), // settings list
    ])
    .split(area);

    // Live SSH-session detection banner. Helps the user understand when
    // the settings actually take effect.
    let detected = crate::clipboard::is_ssh_session();
    let banner_text = if detected {
        Line::from(vec![Span::styled(
            "  \u{2713} SSH session detected — image-paste hint is active.",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )])
    } else {
        Line::from(vec![Span::styled(
            "  ℹ Not in an SSH session — these settings only apply when running over SSH.",
            Style::default().fg(Color::DarkGray),
        )])
    };
    let banner = Paragraph::new(vec![Line::from(""), banner_text]);
    frame.render_widget(banner, chunks[0]);

    // Settings list (3 items): Enabled, Helper Path, Reset hint
    let helper_display = if state.ssh_helper_path.is_empty() {
        "(auto-detect on $PATH)".to_string()
    } else {
        state.ssh_helper_path.clone()
    };
    let dismissed_display = if state.ssh_notification_dismissed {
        "dismissed (Enter to reset)"
    } else {
        "active — will fire on next Ctrl+V"
    };

    let items: Vec<ListItem> = [
        ("SSH features enabled", state.ssh_enabled.to_string()),
        ("cc-clip helper path", helper_display),
        ("Image-paste hint state", dismissed_display.to_string()),
    ]
    .iter()
    .enumerate()
    .map(|(i, (label, value))| {
        let style = if i == state.selected_idx {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        let editing_marker = if state
            .editing
            .as_ref()
            .is_some_and(|f| matches!(f, SettingsField::SshHelperPath if i == 1))
        {
            format!(" [editing: {}]", state.input_buffer)
        } else {
            String::new()
        };
        ListItem::new(Line::from(vec![
            Span::styled(format!("  {:24}: ", label), style),
            Span::styled(format!("{}{}", value, editing_marker), style),
        ]))
    })
    .collect();

    let list = List::new(items).block(Block::default());
    frame.render_widget(list, chunks[2]);
}

fn render_category_content(frame: &mut Frame, area: Rect, state: &SettingsState) {
    match state.category {
        SettingsCategory::General => render_general(frame, area, state),
        SettingsCategory::Layout => render_layout(frame, area, state),
        SettingsCategory::Paths => render_paths(frame, area, state),
        SettingsCategory::Document => render_document(frame, area, state),
        SettingsCategory::Ssh => render_ssh(frame, area, state),
        SettingsCategory::About => render_about(frame, area),
    }
}

fn render_general(frame: &mut Frame, area: Rect, state: &SettingsState) {
    let auto_refresh_display = if state.auto_refresh_ms == 0 {
        "disabled".to_string()
    } else {
        format!("{}ms", state.auto_refresh_ms)
    };

    let items = vec![
        format_setting(
            "Shell Path",
            &state.shell_path,
            state.selected_idx == 0,
            state.editing.as_ref() == Some(&SettingsField::ShellPath),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Scrollback Lines",
            &state.scrollback_lines.to_string(),
            state.selected_idx == 1,
            state.editing.as_ref() == Some(&SettingsField::ScrollbackLines),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_bool_setting(
            "Show Hidden Files",
            state.show_hidden_files,
            state.selected_idx == 2,
        ),
        format_bool_setting("Autosave", state.autosave, state.selected_idx == 3),
        format_setting(
            "Auto Refresh (ms)",
            &auto_refresh_display,
            state.selected_idx == 4,
            state.editing.as_ref() == Some(&SettingsField::AutoRefreshMs),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_bool_setting(
            "Ask for AI CLI at Startup",
            state.choose_backend_at_startup,
            state.selected_idx == 5,
        ),
        format_bool_setting(
            "Show Claude Start Dialog",
            state.show_claude_start_dialog,
            state.selected_idx == 6,
        ),
        format_bool_setting(
            "Check Git Remote at Startup",
            state.git_check_on_startup,
            state.selected_idx == 7,
        ),
        format_action_setting("Check for Updates", state.selected_idx == 8),
    ];

    let list = create_settings_list(items);
    frame.render_widget(list, area);
}

fn render_layout(frame: &mut Frame, area: Rect, state: &SettingsState) {
    let items = vec![
        format_setting(
            "File Browser Width %",
            &state.file_browser_width.to_string(),
            state.selected_idx == 0,
            state.editing.as_ref() == Some(&SettingsField::FileBrowserWidth),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Preview Width %",
            &state.preview_width.to_string(),
            state.selected_idx == 1,
            state.editing.as_ref() == Some(&SettingsField::PreviewWidth),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Right Panel Width %",
            &state.right_panel_width.to_string(),
            state.selected_idx == 2,
            state.editing.as_ref() == Some(&SettingsField::RightPanelWidth),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Claude Height %",
            &state.claude_height.to_string(),
            state.selected_idx == 3,
            state.editing.as_ref() == Some(&SettingsField::ClaudeHeight),
            &state.input_buffer,
            state.input_cursor,
        ),
    ];

    let list = create_settings_list(items);
    frame.render_widget(list, area);
}

fn render_paths(frame: &mut Frame, area: Rect, state: &SettingsState) {
    let browser_display = if state.browser.is_empty() {
        "(system default)".to_string()
    } else {
        // Show friendly name if we can match the command to a detected app
        state
            .detected_browsers
            .iter()
            .find(|app| app.command == state.browser)
            .map(|app| format!("{} ({})", app.display_name, app.command))
            .unwrap_or_else(|| state.browser.clone())
    };
    let editor_display = if state.external_editor.is_empty() {
        "(not configured)".to_string()
    } else {
        state
            .detected_editors
            .iter()
            .find(|app| app.command == state.external_editor)
            .map(|app| format!("{} ({})", app.display_name, app.command))
            .unwrap_or_else(|| state.external_editor.clone())
    };
    let page_port_display = if state.remote_page_port == 0 {
        "off".to_string()
    } else {
        state.remote_page_port.to_string()
    };
    let export_dir_display = if state.export_dir.is_empty() {
        "~/Downloads (default)".to_string()
    } else {
        state.export_dir.clone()
    };

    let items = vec![
        format_setting(
            "Claude CLI Path",
            &state.claude_path,
            state.selected_idx == 0,
            state.editing.as_ref() == Some(&SettingsField::ClaudePath),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "LazyGit Path",
            &state.lazygit_path,
            state.selected_idx == 1,
            state.editing.as_ref() == Some(&SettingsField::LazygitPath),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "OpenCode Command",
            &state.opencode_command,
            state.selected_idx == 2,
            state.editing.as_ref() == Some(&SettingsField::OpenCodeCommand),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Pi Command",
            &state.pi_command,
            state.selected_idx == 3,
            state.editing.as_ref() == Some(&SettingsField::PiCommand),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Codex Command",
            &state.codex_command,
            state.selected_idx == 4,
            state.editing.as_ref() == Some(&SettingsField::CodexCommand),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Antigravity Command",
            &state.antigravity_command,
            state.selected_idx == 5,
            state.editing.as_ref() == Some(&SettingsField::AntigravityCommand),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Ollama OpenCode Command",
            &state.ollama_opencode_command,
            state.selected_idx == 6,
            state.editing.as_ref() == Some(&SettingsField::OllamaOpenCodeCommand),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Ollama Pi Command",
            &state.ollama_pi_command,
            state.selected_idx == 7,
            state.editing.as_ref() == Some(&SettingsField::OllamaPiCommand),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_dropdown_setting(
            "Browser",
            &browser_display,
            state.selected_idx == 8,
            state.editing.as_ref() == Some(&SettingsField::Browser),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_dropdown_setting(
            "External Editor",
            &editor_display,
            state.selected_idx == 9,
            state.editing.as_ref() == Some(&SettingsField::ExternalEditor),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Export Directory",
            &export_dir_display,
            state.selected_idx == 10,
            state.editing.as_ref() == Some(&SettingsField::ExportDir),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Page Port over SSH (0 = off)",
            &page_port_display,
            state.selected_idx == 11,
            state.editing.as_ref() == Some(&SettingsField::RemotePagePort),
            &state.input_buffer,
            state.input_cursor,
        ),
    ];

    let list = create_settings_list(items);
    frame.render_widget(list, area);
}

fn render_document(frame: &mut Frame, area: Rect, state: &SettingsState) {
    let items = vec![
        format_setting(
            "Company Name",
            &state.company_name,
            state.selected_idx == 0,
            state.editing.as_ref() == Some(&SettingsField::CompanyName),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Footer Text",
            &state.company_footer_text,
            state.selected_idx == 1,
            state.editing.as_ref() == Some(&SettingsField::CompanyFooterText),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Author",
            &state.company_author,
            state.selected_idx == 2,
            state.editing.as_ref() == Some(&SettingsField::CompanyAuthor),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Website",
            &state.company_website,
            state.selected_idx == 3,
            state.editing.as_ref() == Some(&SettingsField::CompanyWebsite),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Body Font",
            &state.doc_body_font,
            state.selected_idx == 4,
            state.editing.as_ref() == Some(&SettingsField::DocBodyFont),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Body Font Size",
            &state.doc_body_font_size,
            state.selected_idx == 5,
            state.editing.as_ref() == Some(&SettingsField::DocBodyFontSize),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Code Font",
            &state.doc_code_font,
            state.selected_idx == 6,
            state.editing.as_ref() == Some(&SettingsField::DocCodeFont),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Code Font Size",
            &state.doc_code_font_size,
            state.selected_idx == 7,
            state.editing.as_ref() == Some(&SettingsField::DocCodeFontSize),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Table Font Size",
            &state.doc_table_font_size,
            state.selected_idx == 8,
            state.editing.as_ref() == Some(&SettingsField::DocTableFontSize),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Header Font Size",
            &state.doc_header_font_size,
            state.selected_idx == 9,
            state.editing.as_ref() == Some(&SettingsField::DocHeaderFontSize),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Line Height",
            &state.doc_line_height,
            state.selected_idx == 10,
            state.editing.as_ref() == Some(&SettingsField::DocLineHeight),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Code Block BG",
            &state.doc_code_bg,
            state.selected_idx == 11,
            state.editing.as_ref() == Some(&SettingsField::DocCodeBg),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Heading Separator",
            &state.doc_heading_separator,
            state.selected_idx == 12,
            state.editing.as_ref() == Some(&SettingsField::DocHeadingSeparator),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Table Cell Padding",
            &state.doc_table_cell_padding,
            state.selected_idx == 13,
            state.editing.as_ref() == Some(&SettingsField::DocTableCellPadding),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Blockquote Border",
            &state.doc_blockquote_border,
            state.selected_idx == 14,
            state.editing.as_ref() == Some(&SettingsField::DocBlockquoteBorder),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Table Header BG",
            &state.doc_table_header_bg,
            state.selected_idx == 15,
            state.editing.as_ref() == Some(&SettingsField::DocTableHeaderBg),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Table Border",
            &state.doc_table_border,
            state.selected_idx == 16,
            state.editing.as_ref() == Some(&SettingsField::DocTableBorder),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Page Size",
            &state.doc_page_size,
            state.selected_idx == 17,
            state.editing.as_ref() == Some(&SettingsField::DocPageSize),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Page Margin (all sides)",
            &state.doc_page_margin,
            state.selected_idx == 18,
            state.editing.as_ref() == Some(&SettingsField::DocPageMargin),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Margin Top (empty=all)",
            &state.doc_margin_top,
            state.selected_idx == 19,
            state.editing.as_ref() == Some(&SettingsField::DocMarginTop),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Margin Right (empty=all)",
            &state.doc_margin_right,
            state.selected_idx == 20,
            state.editing.as_ref() == Some(&SettingsField::DocMarginRight),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Margin Bottom (empty=all)",
            &state.doc_margin_bottom,
            state.selected_idx == 21,
            state.editing.as_ref() == Some(&SettingsField::DocMarginBottom),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Margin Left (empty=all)",
            &state.doc_margin_left,
            state.selected_idx == 22,
            state.editing.as_ref() == Some(&SettingsField::DocMarginLeft),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Browser Page Font Size (e.g. 17px)",
            &state.reader_font_size,
            state.selected_idx == 23,
            state.editing.as_ref() == Some(&SettingsField::ReaderFontSize),
            &state.input_buffer,
            state.input_cursor,
        ),
        format_setting(
            "Browser Page Theme (auto/light/dark/sepia)",
            &state.reader_theme,
            state.selected_idx == 24,
            state.editing.as_ref() == Some(&SettingsField::ReaderTheme),
            &state.input_buffer,
            state.input_cursor,
        ),
    ];

    // The list has more rows than a small terminal shows: keep the selected
    // row in view instead of letting the tail fall off the dialog.
    let offset = document_offset(state, area);
    let items: Vec<ListItem<'static>> = items.into_iter().skip(offset).collect();

    let list = create_settings_list(items);
    frame.render_widget(list, area);
}

fn render_about(frame: &mut Frame, area: Rect) {
    let text = vec![
        Line::from(""),
        Line::from(Span::styled(
            "AI Workbench",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(format!("Version: {}", env!("CARGO_PKG_VERSION"))),
        Line::from(""),
        Line::from("A TUI multiplexer for Claude Code development"),
        Line::from(""),
        Line::from(Span::styled(
            "Components:",
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from("  • Ratatui - Terminal UI framework"),
        Line::from("  • portable-pty - PTY management"),
        Line::from("  • vt100 - Terminal emulation"),
        Line::from("  • syntect - Syntax highlighting"),
        Line::from(""),
        Line::from(Span::styled(
            "Keyboard Shortcuts:",
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from("  F1-F6: Switch panes"),
        Line::from("  Shift+F8: Open settings"),
        Line::from("  Ctrl+Q: Quit"),
    ];

    let paragraph = Paragraph::new(text).alignment(Alignment::Center);
    frame.render_widget(paragraph, area);
}

fn render_footer(frame: &mut Frame, area: Rect, state: &SettingsState) {
    let text = if state.dropdown.is_some() {
        "j/k: Navigate │ Enter: Select │ Esc: Cancel"
    } else if state.editing.is_some() {
        FOOTER_EDITING
    } else {
        FOOTER_NORMAL
    };

    let footer = Paragraph::new(text)
        .alignment(Alignment::Center)
        .style(Style::default().fg(Color::DarkGray))
        .block(Block::default().borders(Borders::TOP));
    frame.render_widget(footer, area);
}

/// Render the app selection dropdown overlay
fn render_app_dropdown(frame: &mut Frame, popup_area: Rect, state: &SettingsState) {
    let dd = match &state.dropdown {
        Some(dd) => dd,
        None => return,
    };

    let title = match dd.field {
        SettingsField::Browser => " Select Browser ",
        SettingsField::ExternalEditor => " Select Editor ",
        _ => " Select ",
    };

    // Get current value to mark active item
    let current_value = match dd.field {
        SettingsField::Browser => &state.browser,
        SettingsField::ExternalEditor => &state.external_editor,
        _ => &state.browser,
    };

    let visible_items = dd.items.len().min(AppDropdownState::MAX_VISIBLE);
    let dd_area = dropdown_area(popup_area, dd.items.len());

    // Clear and draw border
    frame.render_widget(Clear, dd_area);
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));
    let inner = block.inner(dd_area);
    frame.render_widget(block, dd_area);

    // Build list items with scrolling
    let items: Vec<ListItem> = dd
        .items
        .iter()
        .enumerate()
        .skip(dd.scroll_offset)
        .take(visible_items)
        .map(|(i, item)| {
            let is_selected = i == dd.selected_idx;
            let is_active = !item.is_custom && item.value == *current_value;

            let marker = if is_active { "● " } else { "  " };

            let style = if is_selected {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else if item.is_custom {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::ITALIC)
            } else if is_active {
                Style::default().fg(Color::Green)
            } else {
                Style::default()
            };

            let text = format!("{}{}", marker, item.display);
            ListItem::new(Line::from(text)).style(style)
        })
        .collect();

    let list = List::new(items);
    frame.render_widget(list, inner);
}

/// Build the editing display line with the block cursor at `cursor` char index.
fn format_editing_line(input_buffer: &str, cursor: usize) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let (prefix, cursor_char, suffix) = split_at_cursor(input_buffer, cursor);
    spans.push(Span::raw(prefix));
    spans.push(Span::styled(
        cursor_char.to_string(),
        Style::default().add_modifier(Modifier::REVERSED),
    ));
    spans.push(Span::raw(suffix));
    spans
}

/// Split a string at a char-index cursor. Returns (prefix, cursor_char, suffix).
/// `cursor_char` is the character at the cursor or '█' if cursor is at the end.
fn split_at_cursor(s: &str, cursor: usize) -> (String, char, String) {
    let mut prefix = String::new();
    let mut suffix = String::new();
    let mut cursor_char = '█';
    for (idx, c) in s.chars().enumerate() {
        if idx < cursor {
            prefix.push(c);
        } else if idx == cursor {
            cursor_char = c;
        } else {
            suffix.push(c);
        }
    }
    (prefix, cursor_char, suffix)
}

fn format_setting(
    label: &str,
    value: &str,
    selected: bool,
    editing: bool,
    input_buffer: &str,
    input_cursor: usize,
) -> ListItem<'static> {
    let style = if selected {
        Style::default().fg(Color::Black).bg(Color::Cyan)
    } else {
        Style::default()
    };

    let label_span = Span::raw(format!("{:<25} ", format!("{}:", label)));
    let mut line = vec![label_span];
    if editing {
        line.extend(format_editing_line(input_buffer, input_cursor));
    } else {
        line.push(Span::raw(value.to_string()));
    }

    ListItem::new(Line::from(line)).style(style)
}

/// Format a dropdown-enabled setting (shows ▼ indicator when not editing)
fn format_dropdown_setting(
    label: &str,
    value: &str,
    selected: bool,
    editing: bool,
    input_buffer: &str,
    input_cursor: usize,
) -> ListItem<'static> {
    let style = if selected {
        Style::default().fg(Color::Black).bg(Color::Cyan)
    } else {
        Style::default()
    };

    let label_span = Span::raw(format!("{:<25} ", format!("{}:", label)));
    let mut line = vec![label_span];
    if editing {
        line.extend(format_editing_line(input_buffer, input_cursor));
    } else {
        line.push(Span::raw(format!("{} ▼", value)));
    }

    ListItem::new(Line::from(line)).style(style)
}

fn format_bool_setting(label: &str, value: bool, selected: bool) -> ListItem<'static> {
    let style = if selected {
        Style::default().fg(Color::Black).bg(Color::Cyan)
    } else {
        Style::default()
    };

    let marker = if value { "[✓]" } else { "[ ]" };
    let text = format!("{:<25} {}", format!("{}:", label), marker);
    ListItem::new(Line::from(text)).style(style)
}

fn format_action_setting(label: &str, selected: bool) -> ListItem<'static> {
    let style = if selected {
        Style::default().fg(Color::Black).bg(Color::Cyan)
    } else {
        Style::default().fg(Color::Yellow)
    };

    let text = format!("▶ {}", label);
    ListItem::new(Line::from(text)).style(style)
}

fn create_settings_list(items: Vec<ListItem<'static>>) -> List<'static> {
    List::new(items).block(Block::default().borders(Borders::NONE))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders the settings into a 140×40 buffer; returns its text rows.
    fn draw(state: &mut SettingsState) -> Vec<String> {
        draw_sized(state, 140)
    }

    fn draw_sized(state: &mut SettingsState, width: u16) -> Vec<String> {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, 40)).unwrap();
        terminal.draw(|f| render(f, f.area(), state)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect()
            })
            .collect()
    }

    fn text_at(screen: &[String], rect: Rect) -> String {
        screen[rect.y as usize]
            .chars()
            .skip(rect.x as usize)
            .take(rect.width as usize)
            .collect()
    }

    #[test]
    fn click_areas_sit_on_the_text_they_stand_for() {
        let mut state = SettingsState::new();
        state.visible = true;
        let screen = draw(&mut state);
        let areas = state.hit_areas.clone();
        for (category, rect) in SettingsCategory::all().iter().zip(&areas.tabs) {
            assert_eq!(text_at(&screen, *rect), format!(" {} ", category.title()));
        }
        assert_eq!(text_at(&screen, areas.save), "s: Save & Close");
        assert_eq!(text_at(&screen, areas.close), "Esc: Close");
        // Centering rounds differently for odd and even widths.
        for width in [137, 138, 139, 141, 143] {
            let screen = draw_sized(&mut state, width);
            let areas = state.hit_areas.clone();
            assert_eq!(text_at(&screen, areas.close), "Esc: Close", "width {width}");
            assert_eq!(
                text_at(&screen, areas.tabs[0]),
                " General ",
                "width {width}"
            );
        }
        let first = Rect::new(areas.list.x, areas.list.y, areas.list.width, 1);
        assert!(text_at(&screen, first).contains("Shell Path"));

        state.category = SettingsCategory::Ssh;
        let screen = draw(&mut state);
        let areas = state.hit_areas.clone();
        let second = Rect::new(areas.list.x, areas.list.y + 1, areas.list.width, 1);
        assert!(
            text_at(&screen, second).to_lowercase().contains("helper"),
            "SSH row 1 is the helper path: {:?}",
            text_at(&screen, second)
        );
    }

    #[test]
    fn clicks_select_then_activate_and_switch_tabs() {
        let mut state = SettingsState::new();
        state.visible = true;
        draw(&mut state);
        let areas = state.hit_areas.clone();

        // First click selects row 3, the second asks for activation.
        let (x, y) = (areas.list.x + 5, areas.list.y + 3);
        assert_eq!(state.click(x, y), SettingsClick::Handled);
        assert_eq!(state.selected_idx, 3);
        assert_eq!(state.click(x, y), SettingsClick::Activate);
        // Below the last item: nothing.
        assert_eq!(state.click(x, areas.list.y + 20), SettingsClick::Handled);
        assert_eq!(state.selected_idx, 3);

        let tab = areas.tabs[3];
        assert_eq!(state.click(tab.x + 1, tab.y), SettingsClick::Handled);
        assert_eq!(state.category, SettingsCategory::all()[3]);
        assert_eq!(state.selected_idx, 0);
        // The tab change needs a redraw before further clicks count.
        draw(&mut state);

        assert_eq!(
            state.click(areas.save.x + 1, areas.save.y),
            SettingsClick::Save
        );
        assert_eq!(
            state.click(areas.close.x + 1, areas.close.y),
            SettingsClick::Close
        );
        assert_eq!(state.click(0, 0), SettingsClick::Close);
    }

    #[test]
    fn a_click_in_the_scrolled_document_list_hits_the_row_shown() {
        let mut state = SettingsState::new();
        state.visible = true;
        state.category = SettingsCategory::Document;
        state.selected_idx = 24;
        // 20 rows high: the content area is far shorter than 25 items.
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 20)).unwrap();
        terminal.draw(|f| render(f, f.area(), &mut state)).unwrap();
        let areas = state.hit_areas.clone();
        assert!(areas.list_offset > 0);
        state.click(areas.list.x + 5, areas.list.y);
        assert_eq!(state.selected_idx, areas.list_offset);
    }

    fn areas_close(state: &SettingsState) -> Rect {
        state.hit_areas.close
    }

    #[test]
    fn a_second_click_in_the_scrolled_list_hits_the_same_row() {
        let mut state = SettingsState::new();
        state.visible = true;
        state.category = SettingsCategory::Document;
        state.selected_idx = 24;
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 20)).unwrap();
        let mut redraw = |state: &mut SettingsState| {
            terminal.draw(|f| render(f, f.area(), state)).unwrap();
        };
        redraw(&mut state);
        let areas = state.hit_areas.clone();
        let offset = areas.list_offset;
        assert!(offset > 2);
        // Click the third visible row, redraw, click the same spot again.
        let (x, y) = (areas.list.x + 5, areas.list.y + 2);
        assert_eq!(state.click(x, y), SettingsClick::Handled);
        assert_eq!(state.selected_idx, offset + 2);
        redraw(&mut state);
        assert_eq!(
            state.hit_areas.list_offset, offset,
            "the list must not jump"
        );
        assert_eq!(state.click(x, y), SettingsClick::Activate);
        assert_eq!(state.selected_idx, offset + 2);
    }

    #[test]
    fn a_click_before_the_next_render_is_not_resolved_against_old_areas() {
        let mut state = SettingsState::new();
        state.visible = true;
        draw(&mut state);
        let areas = state.hit_areas.clone();
        state.next_category();
        assert_eq!(
            state.click(areas.list.x + 5, areas.list.y + 3),
            SettingsClick::Handled
        );
        assert_eq!(state.selected_idx, 0);
        assert_eq!(state.click(0, 0), SettingsClick::Handled);
    }

    #[test]
    fn while_editing_a_click_finishes_instead_of_discarding() {
        let mut state = SettingsState::new();
        state.visible = true;
        state.start_editing();
        assert!(state.editing.is_some());
        draw(&mut state);
        let areas = state.hit_areas.clone();
        // Outside the dialog: ignored, the edit stays open.
        assert_eq!(state.click(0, 0), SettingsClick::Handled);
        assert!(state.editing.is_some());
        // "Esc: Cancel" in the footer cancels — it must not save.
        let screen = draw(&mut state);
        assert_eq!(text_at(&screen, areas_close(&state)), "Esc: Cancel");
        let close = areas_close(&state);
        assert_eq!(state.click(close.x + 1, close.y), SettingsClick::Close);
        // On the edited row itself: ignored.
        assert_eq!(
            state.click(areas.list.x + 5, areas.list.y),
            SettingsClick::Handled
        );
        // Another row: finish, as Enter would.
        assert_eq!(
            state.click(areas.list.x + 5, areas.list.y + 2),
            SettingsClick::Activate
        );
        assert_eq!(state.selected_idx, 0);
    }

    #[test]
    fn a_click_picks_a_dropdown_entry() {
        let mut state = SettingsState::new();
        state.visible = true;
        state.dropdown = Some(AppDropdownState {
            field: SettingsField::Browser,
            items: (0..3)
                .map(|i| DropdownItem {
                    display: format!("App {i}"),
                    value: format!("app{i}"),
                    is_custom: false,
                })
                .collect(),
            selected_idx: 0,
            scroll_offset: 0,
        });
        let screen = draw(&mut state);
        let areas = state.hit_areas.clone();
        let row = Rect::new(
            areas.dropdown_list.x,
            areas.dropdown_list.y + 2,
            areas.dropdown_list.width,
            1,
        );
        assert!(text_at(&screen, row).contains("App 2"));
        assert_eq!(state.click(row.x + 3, row.y), SettingsClick::Activate);
        assert_eq!(state.dropdown.as_ref().unwrap().selected_idx, 2);
        // Next to the dropdown: it closes, the settings stay.
        assert_eq!(
            state.click(areas.popup.x + 1, areas.popup.y + 1),
            SettingsClick::Handled
        );
        assert!(state.dropdown.is_none());
    }

    #[test]
    fn test_category_navigation() {
        let mut state = SettingsState::default();
        assert_eq!(state.category, SettingsCategory::General);

        state.next_category();
        assert_eq!(state.category, SettingsCategory::Layout);

        state.prev_category();
        assert_eq!(state.category, SettingsCategory::General);
    }

    #[test]
    fn test_item_navigation() {
        let mut state = SettingsState::default();
        assert_eq!(state.selected_idx, 0);

        state.move_down();
        assert_eq!(state.selected_idx, 1);

        state.move_up();
        assert_eq!(state.selected_idx, 0);
    }

    #[test]
    fn test_paths_item_count() {
        let mut state = SettingsState::default();
        assert_eq!(state.item_count(), 9); // General is default
        state.category = SettingsCategory::Paths;
        // Paths: claude, lazygit, opencode, pi, codex, antigravity, ollama-opencode,
        // ollama-pi, browser, external_editor, export_dir, remote_page_port
        assert_eq!(state.item_count(), 12);
    }

    #[test]
    fn test_split_command_parses_args() {
        assert_eq!(
            split_command("opencode --model glm-5.2:cloud", "opencode"),
            vec!["opencode", "--model", "glm-5.2:cloud"]
        );
    }

    #[test]
    fn test_split_command_blank_falls_back_to_binary() {
        assert_eq!(split_command("   ", "pi"), vec!["pi"]);
        // Unbalanced quote is unparseable → fallback, never a panic.
        assert_eq!(
            split_command("opencode \"unclosed", "opencode"),
            vec!["opencode"]
        );
    }

    #[test]
    fn test_join_command_roundtrip_and_empty() {
        assert_eq!(join_command(&[], "opencode"), "opencode");
        assert_eq!(
            join_command(
                &[
                    "opencode".to_string(),
                    "--model".to_string(),
                    "x".to_string()
                ],
                "opencode"
            ),
            "opencode --model x"
        );
    }

    #[test]
    fn test_dropdown_confirm_sets_browser() {
        let mut state = SettingsState {
            detected_browsers: vec![DetectedApp {
                display_name: "Firefox".to_string(),
                command: "open -a Firefox".to_string(),
            }],
            ..Default::default()
        };

        state.open_browser_dropdown();
        assert!(state.dropdown.is_some());

        // Select Firefox (index 1, after "(system default)")
        if let Some(dd) = &mut state.dropdown {
            dd.selected_idx = 1;
        }
        state.dropdown_confirm();
        assert_eq!(state.browser, "open -a Firefox");
        assert!(state.has_changes);
    }

    #[test]
    fn test_dropdown_custom_returns_true() {
        let mut state = SettingsState {
            detected_browsers: vec![],
            ..Default::default()
        };

        state.open_browser_dropdown();
        // Select "Custom path..." (last item, index 1 since no browsers detected)
        if let Some(dd) = &mut state.dropdown {
            dd.selected_idx = 1; // (system default) + Custom path...
        }
        let is_custom = state.dropdown_confirm();
        assert!(is_custom);
        assert!(state.editing.is_some()); // Text editing mode activated
    }

    /// The "remember choice" checkbox in the launcher turns the launcher off;
    /// Settings → General must be able to turn it back on and persist it.
    #[test]
    fn test_ai_launcher_toggle_round_trips_through_config() {
        let mut config = Config::default();
        config.ui.choose_backend_at_startup = false;

        let mut state = SettingsState::default();
        state.load_from_config(&config);
        assert!(!state.choose_backend_at_startup);

        state.category = SettingsCategory::General;
        state.selected_idx = 5;
        assert!(!state.is_check_updates_selected());
        state.toggle_or_select();
        assert!(state.choose_backend_at_startup);
        assert!(state.has_changes);

        state.apply_to_config(&mut config);
        assert!(config.ui.choose_backend_at_startup);

        state.selected_idx = 8;
        assert!(state.is_check_updates_selected());
    }

    /// The startup remote check is opt-in and must be reachable from the UI —
    /// `git.auto_fetch` deliberately has no switch, this one does.
    #[test]
    fn test_git_startup_check_toggle_round_trips_through_config() {
        let mut config = Config::default();
        assert!(!config.git.check_on_startup);

        let mut state = SettingsState::default();
        state.load_from_config(&config);
        state.category = SettingsCategory::General;
        state.selected_idx = 7;
        assert!(!state.is_check_updates_selected());
        state.toggle_or_select();
        assert!(state.git_check_on_startup);
        assert!(state.has_changes);

        state.apply_to_config(&mut config);
        assert!(config.git.check_on_startup);
        assert!(!config.git.auto_fetch, "navigation fetch stays off");
    }

    /// Off = Claude starts straight away with the values last confirmed in its
    /// start dialog (`claude.default_*`, persisted on Enter).
    #[test]
    fn test_claude_start_dialog_toggle_round_trips_through_config() {
        let mut config = Config::default();
        assert!(config.claude.show_permission_dialog);

        let mut state = SettingsState::default();
        state.load_from_config(&config);
        state.category = SettingsCategory::General;
        state.selected_idx = 6;
        state.toggle_or_select();
        assert!(!state.show_claude_start_dialog);
        assert!(state.has_changes);

        state.apply_to_config(&mut config);
        assert!(!config.claude.show_permission_dialog);
        assert!(config.ui.choose_backend_at_startup, "neighbour untouched");
    }

    #[test]
    fn test_start_editing_places_cursor_at_end() {
        let mut state = SettingsState {
            opencode_command: "opencode --model x".to_string(),
            ..Default::default()
        };
        state.category = SettingsCategory::Paths;
        state.selected_idx = 2; // OpenCode Command
        state.start_editing();
        assert_eq!(state.input_buffer, "opencode --model x");
        assert_eq!(state.input_cursor, 18);
    }

    #[test]
    fn test_cursor_movement_and_insertion() {
        let mut state = SettingsState {
            input_buffer: "hello".to_string(),
            input_cursor: 5,
            ..Default::default()
        };

        state.insert_char('!');
        assert_eq!(state.input_buffer, "hello!");
        assert_eq!(state.input_cursor, 6);

        state.cursor_left();
        state.cursor_left();
        assert_eq!(state.input_cursor, 4);

        state.insert_char('X');
        assert_eq!(state.input_buffer, "hellXo!");
        assert_eq!(state.input_cursor, 5);

        state.cursor_home();
        assert_eq!(state.input_cursor, 0);
        state.insert_char('>');
        assert_eq!(state.input_buffer, ">hellXo!");

        state.cursor_end();
        assert_eq!(state.input_cursor, 8);
    }

    #[test]
    fn test_delete_before_and_at_cursor() {
        let mut state = SettingsState {
            input_buffer: "ab".to_string(),
            input_cursor: 1, // between a and b
            ..Default::default()
        };

        state.delete_before_cursor();
        assert_eq!(state.input_buffer, "b");
        assert_eq!(state.input_cursor, 0);

        state.delete_at_cursor();
        assert_eq!(state.input_buffer, "");
        assert_eq!(state.input_cursor, 0);
    }

    #[test]
    fn test_insert_str_at_cursor() {
        let mut state = SettingsState {
            input_buffer: "opencode ".to_string(),
            input_cursor: 9, // after "opencode "
            ..Default::default()
        };
        state.insert_str("--model qwen3.5:cloud");
        assert_eq!(state.input_buffer, "opencode --model qwen3.5:cloud");
        assert_eq!(state.input_cursor, 30);
    }

    #[test]
    fn test_split_at_cursor_positions() {
        assert_eq!(
            split_at_cursor("abc", 0),
            (String::new(), 'a', "bc".to_string())
        );
        assert_eq!(
            split_at_cursor("abc", 2),
            ("ab".to_string(), 'c', String::new())
        );
        assert_eq!(
            split_at_cursor("abc", 3),
            ("abc".to_string(), '█', String::new())
        );
    }

    #[test]
    fn test_finish_editing_resets_cursor_and_buffer() {
        let mut state = SettingsState {
            category: SettingsCategory::Paths,
            selected_idx: 2,
            ..Default::default()
        };
        state.start_editing();
        state.input_buffer = "opencode --model x".to_string();
        state.input_cursor = 5;
        state.finish_editing();
        assert_eq!(state.opencode_command, "opencode --model x");
        assert!(state.editing.is_none());
        assert_eq!(state.input_buffer, "");
        assert_eq!(state.input_cursor, 0);
    }
}
