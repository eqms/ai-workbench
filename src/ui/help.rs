//! Help screen with scrolling and search support

use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState},
    Frame,
};

use crate::types::HelpState;

/// Extract plain text from a Line for search matching
fn line_to_text(line: &Line) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

/// Check if a line contains the search query (case-insensitive)
fn line_matches(line: &Line, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let text = line_to_text(line).to_lowercase();
    text.contains(&query.to_lowercase())
}

/// Filter help content based on search query
/// Returns indices of matching lines
fn filter_content(content: &[Line], query: &str) -> Vec<usize> {
    if query.is_empty() {
        return (0..content.len()).collect();
    }
    content
        .iter()
        .enumerate()
        .filter(|(_, line)| line_matches(line, query))
        .map(|(i, _)| i)
        .collect()
}

/// Highlight search matches in a line
fn highlight_line(line: &Line, query: &str) -> Line<'static> {
    if query.is_empty() {
        return Line::from(
            line.spans
                .iter()
                .map(|s| Span::raw(s.content.to_string()))
                .collect::<Vec<_>>(),
        );
    }

    let text = line_to_text(line);
    let query_lower = query.to_lowercase();
    let text_lower = text.to_lowercase();

    // If no match in this line, return as-is
    if !text_lower.contains(&query_lower) {
        return Line::from(
            line.spans
                .iter()
                .map(|s| Span::raw(s.content.to_string()))
                .collect::<Vec<_>>(),
        );
    }

    // Build new spans with highlighted matches
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut last_end = 0;

    for (start, _) in text_lower.match_indices(&query_lower) {
        // Add text before match
        if start > last_end {
            spans.push(Span::raw(text[last_end..start].to_string()));
        }
        // Add highlighted match
        let end = start + query.len();
        spans.push(Span::styled(
            text[start..end].to_string(),
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ));
        last_end = end;
    }

    // Add remaining text
    if last_end < text.len() {
        spans.push(Span::raw(text[last_end..].to_string()));
    }

    Line::from(spans)
}

/// The shortcut check as the last help section: workbench keys assigned
/// twice, and keys the Herdr terminal host takes for itself.
///
/// `render` runs on every frame, the check reads a file: the result is kept
/// for a few seconds, short enough that an edited keys file shows up while
/// the help is open.
fn shortcut_check_lines() -> Vec<Line<'static>> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);

    let lines = {
        let mut cache = CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match cache.as_ref() {
            Some((at, lines)) if at.elapsed() < Duration::from_secs(3) => lines.clone(),
            _ => {
                let lines = crate::keymap_check::run().lines();
                *cache = Some((Instant::now(), lines.clone()));
                lines
            }
        }
    };

    let mut out = vec![
        Line::from(""),
        Line::from(Span::styled(
            "Shortcut Check",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("─".repeat(40)),
    ];
    for line in lines {
        let trimmed = line.trim_start();
        let color = if trimmed.starts_with('✗') {
            Color::Red
        } else if trimmed.starts_with('!') {
            Color::Yellow
        } else if trimmed.starts_with('✓') {
            Color::Green
        } else {
            Color::Reset
        };
        out.push(Line::from(Span::styled(
            format!("  {}", line),
            Style::default().fg(color),
        )));
    }
    out.push(Line::from(Span::styled(
        "  Same report from the shell: ai-workbench --shortcut-diag",
        Style::default().fg(Color::DarkGray),
    )));
    out
}

/// Section heading in the help's yellow style
fn heading(text: &'static str) -> Line<'static> {
    Line::from(Span::styled(
        text,
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    ))
}

/// One shortcut row: the key column is padded to 13 cells, as in the
/// hand-written rows; a longer key keeps one space before the text.
fn key_row(key: &'static str, desc: &'static str, color: Color) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {:<12} ", key), Style::default().fg(color)),
        Span::raw(desc),
    ])
}

/// A dimmed explanatory line
fn note(text: &'static str) -> Line<'static> {
    Line::from(Span::styled(text, Style::default().fg(Color::DarkGray)))
}

/// All help content lines
fn help_content() -> Vec<Line<'static>> {
    vec![
        // Title
        Line::from(Span::styled(
            "AI Workbench Help",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("═".repeat(40)),
        Line::from(""),
        // Global Shortcuts
        Line::from(Span::styled(
            "Global Shortcuts (work everywhere)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Ctrl+Q       ", Style::default().fg(Color::Cyan)),
            Span::raw("Quit Application"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+P       ", Style::default().fg(Color::Cyan)),
            Span::raw("Fuzzy Find Files"),
        ]),
        Line::from(vec![
            Span::styled("  F8           ", Style::default().fg(Color::Cyan)),
            Span::raw("Open AI backend menu (F8/↑↓ select, Enter switch, Esc cancel)"),
        ]),
        Line::from(vec![
            Span::styled("  Shift+F8     ", Style::default().fg(Color::Cyan)),
            Span::raw("Open Settings Menu"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+Shift+W ", Style::default().fg(Color::Cyan)),
            Span::raw("Re-run Setup Wizard"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+O       ", Style::default().fg(Color::Cyan)),
            Span::raw("Open Markdown Preview (path dialog with tab-complete)"),
        ]),
        Line::from(vec![
            Span::styled("  Shift+F2     ", Style::default().fg(Color::Cyan)),
            Span::raw("Open in External Editor (configure in Settings)"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+X       ", Style::default().fg(Color::Cyan)),
            Span::raw("Export Markdown/PDF (format chooser)"),
        ]),
        Line::from(vec![
            Span::styled("  F3           ", Style::default().fg(Color::Cyan)),
            Span::raw("Maximize/Restore Preview (fullscreen editor)"),
        ]),
        Line::from(vec![
            Span::styled("  F9           ", Style::default().fg(Color::Cyan)),
            Span::raw("File Menu (n:New, N:Dir, r:Rename,"),
        ]),
        Line::from(vec![
            Span::styled("               ", Style::default().fg(Color::Cyan)),
            Span::raw("u:Dup, c:Copy, m:Move, d:Del, y/Y:Path, x:Export,"),
        ]),
        key_row("", "g:Go to path, i:.gitignore, p:Git pull)", Color::Cyan),
        Line::from(vec![
            Span::styled("  F10          ", Style::default().fg(Color::Cyan)),
            Span::raw("About / License Info"),
        ]),
        Line::from(vec![
            Span::styled("  F11          ", Style::default().fg(Color::Cyan)),
            Span::raw("Universal Paste — inject system clipboard into active pane"),
        ]),
        Line::from(vec![
            Span::styled("  Right-click  ", Style::default().fg(Color::Cyan)),
            Span::raw("Paste into pane under cursor (or clear stuck selection)"),
        ]),
        Line::from(vec![
            Span::styled("               ", Style::default().fg(Color::Cyan)),
            Span::raw("(workaround for XRDP / broken bracketed-paste forwarding)"),
        ]),
        Line::from(vec![
            Span::styled("  F7           ", Style::default().fg(Color::Cyan)),
            Span::raw("Toggle ~/.claude (press again to go back)"),
        ]),
        Line::from(vec![
            Span::styled("  F12          ", Style::default().fg(Color::Cyan)),
            Span::raw("Toggle this Help"),
        ]),
        Line::from(vec![
            Span::styled("  Esc          ", Style::default().fg(Color::Cyan)),
            Span::raw("Close Dialogs / Help / cancel stuck mouse selection (XRDP)"),
        ]),
        key_row("Alt+Shift+←/→", "Shrink / grow the File Browser width", Color::Cyan),
        key_row("Alt+Shift+↑/↓", "Shrink / grow the AI pane height", Color::Cyan),
        key_row("Drag border", "Resize panes with the mouse (saved automatically)", Color::Cyan),
        Line::from(""),
        // Context Shortcuts
        Line::from(Span::styled(
            "Context Shortcuts (FileBrowser/Preview only)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  ?            ", Style::default().fg(Color::Cyan)),
            Span::raw("Toggle Help (not in terminals)"),
        ]),
        Line::from(""),
        // Navigation/Panes
        Line::from(Span::styled(
            "Navigation / Panes",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  F1           ", Style::default().fg(Color::Cyan)),
            Span::raw("Toggle File Browser (show/hide)"),
        ]),
        Line::from(vec![
            Span::styled("  F2           ", Style::default().fg(Color::Cyan)),
            Span::raw("Preview Pane (syntax highlighting)"),
        ]),
        Line::from(vec![
            Span::styled("  F3           ", Style::default().fg(Color::Cyan)),
            Span::raw("Maximize/Restore Preview (hides all other panes)"),
        ]),
        Line::from(vec![
            Span::styled("  F4           ", Style::default().fg(Color::Cyan)),
            Span::raw("Focus AI pane (Claude / Codex / Antigravity / OpenCode / Pi)"),
        ]),
        Line::from(vec![
            Span::styled("  F5           ", Style::default().fg(Color::Cyan)),
            Span::raw("LazyGit (PTY, restarts in current dir)"),
        ]),
        Line::from(vec![
            Span::styled("  F6           ", Style::default().fg(Color::Cyan)),
            Span::raw("User Terminal (PTY, syncs to current dir)"),
        ]),
        Line::from(""),
        // File Browser
        Line::from(Span::styled(
            "File Browser (F1)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  j/k, ↑/↓     ", Style::default().fg(Color::Cyan)),
            Span::raw("Navigate files"),
        ]),
        Line::from(vec![
            Span::styled("  PgUp/PgDn    ", Style::default().fg(Color::Cyan)),
            Span::raw("Move one page"),
        ]),
        Line::from(vec![
            Span::styled("  Home/End g/G ", Style::default().fg(Color::Cyan)),
            Span::raw("First / last entry"),
        ]),
        Line::from(vec![
            Span::styled("  Enter/→/l    ", Style::default().fg(Color::Cyan)),
            Span::raw("Expand/Collapse dir, focus preview on file"),
        ]),
        Line::from(vec![
            Span::styled("  L / H        ", Style::default().fg(Color::Cyan)),
            Span::raw("Selected dir becomes tree root / root up"),
        ]),
        Line::from(vec![
            Span::styled("  Click ▶/▼    ", Style::default().fg(Color::Cyan)),
            Span::raw("Expand/Collapse dir (also double-click)"),
        ]),
        Line::from(vec![
            Span::styled("  Back/←/h     ", Style::default().fg(Color::Cyan)),
            Span::raw("Collapse dir or jump to parent"),
        ]),
        Line::from(vec![
            Span::styled("  o            ", Style::default().fg(Color::Cyan)),
            Span::raw("Open in Browser/Viewer"),
        ]),
        Line::from(vec![
            Span::styled("  O (Shift+O)  ", Style::default().fg(Color::Cyan)),
            Span::raw("Open directory in Finder"),
        ]),
        Line::from(vec![
            Span::styled("  .            ", Style::default().fg(Color::Cyan)),
            Span::raw("Toggle hidden files"),
        ]),
        key_row("i", "Add to .gitignore (also F9 → i)", Color::Cyan),
        key_row("Ctrl+A", "Toggle autosave", Color::Cyan),
        key_row("q", "Quit", Color::Cyan),
        key_row("F9 → g", "Go to path (via File Menu)", Color::Cyan),
        Line::from(vec![
            Span::styled("  F9 → p       ", Style::default().fg(Color::Cyan)),
            Span::raw("Git pull (via File Menu)"),
        ]),
        Line::from(vec![
            Span::styled("  F3           ", Style::default().fg(Color::Cyan)),
            Span::raw("Maximize/Restore Preview"),
        ]),
        Line::from(vec![
            Span::styled("  F9           ", Style::default().fg(Color::Cyan)),
            Span::raw("File Menu (New File/Dir, Rename, etc.)"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  Status bar shows:",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from("  - File size and modification date"),
        Line::from("  - Git branch, modified/untracked/staged counts"),
        Line::from(""),
        Line::from(Span::styled(
            "  Git Status Colors:",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(vec![
            Span::raw("  - "),
            Span::styled("Yellow", Style::default().fg(Color::Yellow)),
            Span::raw(": Untracked (?)"),
        ]),
        Line::from(vec![
            Span::raw("  - "),
            Span::styled("Orange", Style::default().fg(Color::Rgb(255, 165, 0))),
            Span::raw(": Modified (M)"),
        ]),
        Line::from(vec![
            Span::raw("  - "),
            Span::styled("Green", Style::default().fg(Color::Green)),
            Span::raw(": Staged (+)"),
        ]),
        Line::from(vec![
            Span::raw("  - "),
            Span::styled("Gray", Style::default().fg(Color::DarkGray)),
            Span::raw(": Ignored (·)"),
        ]),
        Line::from(vec![
            Span::raw("  - "),
            Span::styled("Red", Style::default().fg(Color::Red)),
            Span::raw(": Conflict (!)"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  Git Remote:",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from("  - Off by default: a fetch runs the repo's own git config"),
        Line::from("  - Settings → General → Check Git Remote at Startup:"),
        Line::from("    one fetch for the launch dir, pull offered when behind"),
        Line::from("  - git.auto_fetch: fetch on every repo switch (opt-in)"),
        Line::from("  - F9 → p pulls on demand (asks first)"),
        Line::from(""),
        // Browser Preview
        Line::from(Span::styled(
            "Browser Preview (o key)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  - HTML/HTM:  Direct browser opening"),
        Line::from("  - Markdown:  Reader page (theme + text size from Settings → Document)"),
        Line::from("  - PDF:       Open in default PDF viewer"),
        Line::from("  - Images:    PNG/JPG/GIF/SVG/WebP in viewer"),
        Line::from("  - Code:      500+ languages, coloured to match the page theme"),
        Line::from("  - Config:    TOML/INI/CONF/CFG/ENV and more"),
        Line::from("  - Text:      LOG/CSV/TSV and other text files"),
        Line::from(""),
        // Fuzzy Finder
        Line::from(Span::styled(
            "Fuzzy Finder (Ctrl+P)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Type         ", Style::default().fg(Color::Cyan)),
            Span::raw("Filter files by name"),
        ]),
        Line::from(vec![
            Span::styled("  ↑/↓          ", Style::default().fg(Color::Cyan)),
            Span::raw("Navigate results"),
        ]),
        Line::from(vec![
            Span::styled("  Enter        ", Style::default().fg(Color::Cyan)),
            Span::raw("Open selected file"),
        ]),
        Line::from(vec![
            Span::styled("  Esc          ", Style::default().fg(Color::Cyan)),
            Span::raw("Close finder"),
        ]),
        Line::from(""),
        // Preview Pane
        Line::from(Span::styled(
            "Preview Pane (F2)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  - Syntax highlighting for 500+ languages"),
        Line::from("  - Markdown rendering with formatting"),
        Line::from(vec![
            Span::styled("  j/k, ↑/↓     ", Style::default().fg(Color::Cyan)),
            Span::raw("Scroll 1 line"),
        ]),
        Line::from(vec![
            Span::styled("  PgUp/PgDn    ", Style::default().fg(Color::Cyan)),
            Span::raw("Scroll 10 lines"),
        ]),
        Line::from(vec![
            Span::styled("  Home/End     ", Style::default().fg(Color::Cyan)),
            Span::raw("Jump to start/end"),
        ]),
        Line::from(vec![
            Span::styled("  h/← , l/→   ", Style::default().fg(Color::Cyan)),
            Span::raw("Scroll horizontally"),
        ]),
        Line::from(vec![
            Span::styled("  Shift+Scroll ", Style::default().fg(Color::Cyan)),
            Span::raw("Horizontal mouse scroll"),
        ]),
        Line::from(vec![
            Span::styled("  Scrollbar    ", Style::default().fg(Color::Cyan)),
            Span::raw("Click & drag to scroll"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  Search & Replace (MC Edit style):",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(vec![
            Span::styled("  / or Ctrl+F  ", Style::default().fg(Color::Green)),
            Span::raw("Start search"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+H       ", Style::default().fg(Color::Green)),
            Span::raw("Search & Replace (Edit mode) / Toggle mode"),
        ]),
        Line::from(vec![
            Span::styled("  Tab          ", Style::default().fg(Color::Green)),
            Span::raw("Switch Find/Replace fields"),
        ]),
        Line::from(vec![
            Span::styled("  n / N        ", Style::default().fg(Color::Green)),
            Span::raw("Next / Previous match"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+N/P     ", Style::default().fg(Color::Green)),
            Span::raw("Navigate while typing"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+I       ", Style::default().fg(Color::Green)),
            Span::raw("Toggle case sensitivity"),
        ]),
        Line::from(vec![
            Span::styled("  Enter        ", Style::default().fg(Color::Green)),
            Span::raw("Confirm / Replace current"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+R       ", Style::default().fg(Color::Green)),
            Span::raw("Replace all matches"),
        ]),
        Line::from(vec![
            Span::styled("  Esc          ", Style::default().fg(Color::Green)),
            Span::raw("Cancel search"),
        ]),
        Line::from(""),
        // Editor Mode
        Line::from(Span::styled(
            "Editor Mode (in Preview Pane)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  E            ", Style::default().fg(Color::Cyan)),
            Span::raw("Enter Edit Mode"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+S       ", Style::default().fg(Color::Cyan)),
            Span::raw("Save File"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+A       ", Style::default().fg(Color::Cyan)),
            Span::raw("Toggle Autosave on/off"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+Z       ", Style::default().fg(Color::Cyan)),
            Span::raw("Undo"),
        ]),
        Line::from(vec![
            Span::styled("  Cmd/Ctrl+C   ", Style::default().fg(Color::Cyan)),
            Span::raw("Copy selection to clipboard"),
        ]),
        Line::from(vec![
            Span::styled("  Cmd/Ctrl+X   ", Style::default().fg(Color::Cyan)),
            Span::raw("Cut selection to clipboard"),
        ]),
        Line::from(vec![
            Span::styled("  Cmd/Ctrl+V   ", Style::default().fg(Color::Cyan)),
            Span::raw("Paste from clipboard"),
        ]),
        Line::from(vec![
            Span::styled("  Esc          ", Style::default().fg(Color::Cyan)),
            Span::raw("Exit (confirm if modified)"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  Edit Mode Shortcuts:",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(vec![
            Span::styled("  Shift+↑/↓/←/→", Style::default().fg(Color::Green)),
            Span::raw("Extend selection"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+C       ", Style::default().fg(Color::Green)),
            Span::raw("Copy selection, or current line if nothing selected"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+X       ", Style::default().fg(Color::Green)),
            Span::raw("Cut selection, or current line if nothing selected"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+V       ", Style::default().fg(Color::Green)),
            Span::raw("Paste from clipboard"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+Z       ", Style::default().fg(Color::Green)),
            Span::raw("Undo last change"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+Shift+Z ", Style::default().fg(Color::Green)),
            Span::raw("Redo"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+Y       ", Style::default().fg(Color::Green)),
            Span::raw("Delete current line"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  Scrollbars (mouse):",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(vec![
            Span::styled("  Click/Drag   ", Style::default().fg(Color::Green)),
            Span::raw("Vertical & horizontal scrollbar navigation"),
        ]),
        Line::from(""),
        // Terminal Panes
        Line::from(Span::styled(
            "Terminal Panes (F4/F5/F6)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  All keys map to PTY (shell input)."),
        Line::from(vec![
            Span::styled("  Shift+Enter  ", Style::default().fg(Color::Cyan)),
            Span::raw("Insert newline in AI pane (F4) — needs kitty keyboard protocol (iTerm2 3.5+, Kitty, WezTerm, Ghostty)"),
        ]),
        Line::from(vec![
            Span::styled("  Alt+Enter    ", Style::default().fg(Color::Cyan)),
            Span::raw("Insert newline in AI pane (F4)"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+J       ", Style::default().fg(Color::Cyan)),
            Span::raw("Insert newline in AI pane (F4) — troubleshoot with `ai-workbench --key-diag`"),
        ]),
        Line::from(vec![
            Span::styled("  \\ + Enter   ", Style::default().fg(Color::Cyan)),
            Span::raw("Insert newline in Claude Code (F4) — universal fallback"),
        ]),
        Line::from(vec![
            Span::styled("  Shift+PgUp   ", Style::default().fg(Color::Cyan)),
            Span::raw("Scroll 10 lines up"),
        ]),
        Line::from(vec![
            Span::styled("  Shift+PgDn   ", Style::default().fg(Color::Cyan)),
            Span::raw("Scroll 10 lines down"),
        ]),
        Line::from(vec![
            Span::styled("  Shift+↑/↓    ", Style::default().fg(Color::Cyan)),
            Span::raw("Scroll 1 line"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+S       ", Style::default().fg(Color::Cyan)),
            Span::raw("Start Selection Mode"),
        ]),
        Line::from(vec![
            Span::styled("  F9           ", Style::default().fg(Color::Cyan)),
            Span::raw("Copy output: Terminal = last command block, AI/LazyGit = last N lines"),
        ]),
        Line::from(vec![
            Span::styled("  Shift+F9     ", Style::default().fg(Color::Cyan)),
            Span::raw("Copy last N lines (interactive: enter custom line count)"),
        ]),
        key_row("Ctrl+F9", "Same as Shift+F9", Color::Cyan),
        Line::from(vec![
            Span::styled("  Shift+F4     ", Style::default().fg(Color::Cyan)),
            Span::raw("Reader view in browser (AI pane: session, Terminal: scrollback)"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+F4      ", Style::default().fg(Color::Cyan)),
            Span::raw("Copy dialog = Copy button (AI pane, Preview; Terminal: Ctrl+B y)"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  User Terminal (F6) — Prefix Key (Ctrl+B):",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from("  Keys go straight to the shell/TUI app (nano, mc, vim)."),
        Line::from(vec![
            Span::styled("  Ctrl+B 1-6   ", Style::default().fg(Color::Cyan)),
            Span::raw("Switch/toggle panes (same as F1-F6)"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+B ?     ", Style::default().fg(Color::Cyan)),
            Span::raw(
                "Help  ·  s Select  ·  c Copy output  ·  y Copy dialog  ·  o Reader view",
            ),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+B Ctrl+B", Style::default().fg(Color::Cyan)),
            Span::raw("Send a literal Ctrl+B to the terminal"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+Q       ", Style::default().fg(Color::Cyan)),
            Span::raw("Quit Workbench (always reserved)"),
        ]),
        Line::from(Span::styled(
            "  (set pty.terminal_prefix: \"\" in config.yaml to disable)",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  CLI Navigation:",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(vec![
            Span::styled("  Alt+← / Alt+→", Style::default().fg(Color::Green)),
            Span::raw("Word navigation (back/forward)"),
        ]),
        Line::from(vec![
            Span::styled("  PageUp       ", Style::default().fg(Color::Green)),
            Span::raw("Jump to line start (Home)"),
        ]),
        Line::from(vec![
            Span::styled("  PageDown     ", Style::default().fg(Color::Green)),
            Span::raw("Jump to line end (End)"),
        ]),
        Line::from(""),
        // Copy button / copy dialog (v1.25)
        heading("Copy Button & Copy Dialog (Ctrl+F4, Terminal: Ctrl+B y)"),
        Line::from(""),
        Line::from("  Click \"Copy\" on the right of the top border of the AI pane,"),
        Line::from("  Terminal or Preview: plain text to the clipboard."),
        key_row("↑/↓  Space", "Move / tick entry (group ticks all its entries)", Color::Green),
        key_row("a / n", "Tick all / none", Color::Green),
        key_row("←/→", "Fold / unfold a group", Color::Green),
        key_row("t", "Time filter: All / Last hour / Today", Color::Green),
        key_row("c", "AI pane: copy Code (default) / Answers / Everything", Color::Green),
        key_row("Enter / Esc", "Copy / cancel", Color::Green),
        note("  Code: Markdown code blocks from answers and tool calls, captioned"),
        note("  with tool and purpose (failed calls left out)."),
        note("  Answers: the final answer of each turn — for passing it on."),
        note("  The footer says what was copied."),
        note("  Preview: Marked selection / Last mouse selection / Visible lines /"),
        note("  Whole file / Lines from–to (type digits, Tab or ←/→ switches field)."),
        Line::from(""),
        // Reader view export dialog (v1.19 / v1.23)
        heading("Reader View (Shift+F4, Terminal: Ctrl+B o)"),
        Line::from(""),
        Line::from("  Opens the pane as a readable page in the browser: AI pane from the"),
        Line::from("  Claude Code session transcript, Terminal as command/output blocks."),
        key_row("Enter", "Export everything (default) or the ticked selection", Color::Green),
        key_row("Space a n t", "Tick / all / none / time filter (as in the Copy dialog)", Color::Green),
        key_row("v", "Look row: theme Auto / Light / Dark / Sepia", Color::Green),
        key_row("+ / -", "Look row: text size (10–32 px, saved for all pages)", Color::Green),
        key_row("Esc", "Cancel", Color::Green),
        note("  Messages and commands carry timestamps; groups by cwd + git branch."),
        Line::from(""),
        // IMPORTANT: Selection Mode (highlighted section)
        Line::from("━".repeat(40)),
        Line::from(Span::styled(
            "★ Keyboard Selection Mode (Ctrl+S) ★",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        )),
        Line::from("━".repeat(40)),
        Line::from(""),
        Line::from(Span::styled(
            "Line-based selection from Terminal or Preview.",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::ITALIC),
        )),
        Line::from(Span::styled(
            "Copy to Claude (Enter/y) or Clipboard (Ctrl+C).",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::ITALIC),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  j/↓          ", Style::default().fg(Color::Green)),
            Span::raw("Extend selection down"),
        ]),
        Line::from(vec![
            Span::styled("  k/↑          ", Style::default().fg(Color::Green)),
            Span::raw("Shrink selection up"),
        ]),
        Line::from(vec![
            Span::styled("  Shift+↓      ", Style::default().fg(Color::Green)),
            Span::raw("Extend by 5 lines"),
        ]),
        Line::from(vec![
            Span::styled("  Shift+↑      ", Style::default().fg(Color::Green)),
            Span::raw("Shrink by 5 lines"),
        ]),
        Line::from(vec![
            Span::styled("  g            ", Style::default().fg(Color::Green)),
            Span::raw("Jump to buffer start"),
        ]),
        Line::from(vec![
            Span::styled("  G            ", Style::default().fg(Color::Green)),
            Span::raw("Jump to buffer end"),
        ]),
        Line::from(vec![
            Span::styled("  Enter / y    ", Style::default().fg(Color::Green)),
            Span::raw("Copy selection to Claude"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+C       ", Style::default().fg(Color::Green)),
            Span::raw("Copy selection to System Clipboard"),
        ]),
        Line::from(vec![
            Span::styled("  Esc          ", Style::default().fg(Color::Green)),
            Span::raw("Cancel selection"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  Intelligent filtering removes shell prompts and",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(Span::styled(
            "  preserves error messages and stack traces.",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Dialogs and Menus (Mouse)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  Every dialog and menu is clickable: rows, tabs,"),
        Line::from("  checkboxes and the keys named in a footer."),
        Line::from("  In a list the first click selects a row, a click on"),
        Line::from("  the selected row activates it. The wheel moves the"),
        Line::from("  selection in Settings and the fuzzy finder."),
        Line::from(""),
        // Mouse Selection
        Line::from(Span::styled(
            "Mouse Selection (Click & Drag)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  Click and drag in the Preview pane, or in a terminal"),
        Line::from("  pane running a plain shell, to select text"),
        Line::from("  character-by-character."),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Release      ", Style::default().fg(Color::Green)),
            Span::raw("Copy selection to System Clipboard"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  In Claude Code and lazygit the mouse belongs to the",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(Span::styled(
            "  application itself — it handles clicks and marking.",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  Selection is constrained to pane boundaries.",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(Span::styled(
            "  Yellow highlight shows selected characters.",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(""),
        Line::from("━".repeat(40)),
        Line::from(""),
        // Drag & Drop
        Line::from(Span::styled(
            "Drag & Drop",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  Drag files from File Browser to"),
        Line::from("  Claude/Terminal panes to insert path."),
        Line::from("  Paths with spaces are auto-quoted."),
        Line::from(""),
        // Remote use over SSH (v1.22 / v1.24)
        heading("Remote over SSH"),
        Line::from(""),
        Line::from("  Image paste: paste an image Base64-encoded (iTerm2: \"Paste"),
        Line::from("  Base64-encoded content\"; else base64 -i shot.png | pbcopy)."),
        Line::from("  It is stored on the server and the pane gets the file path."),
        Line::from(""),
        Line::from("  Page server: o, reader view and Ctrl+X pages are served on"),
        Line::from("  127.0.0.1:8765 of the server. Forward it once per host:"),
        Line::from(Span::styled(
            "    ssh -L 8765:127.0.0.1:8765 user@host",
            Style::default().fg(Color::Green),
        )),
        Line::from("  The footer shows the URL for 12 s and copies it to the clipboard."),
        note("  Port: ui.remote_page_port (Settings → Paths), 0 = off."),
        note("  iTerm2/WezTerm also receive the file in ~/Downloads."),
        Line::from(""),
        // Startup and command line
        heading("Startup & Command Line"),
        Line::from(""),
        key_row("ai-workbench", "Opens the AI CLI chooser (Space: remember choice)", Color::Cyan),
        key_row("ai-workbench claude", "… codex | antigravity | opencode | pi | ollama-*", Color::Cyan),
        Line::from("  Claude start dialog: permission mode, model, effort — remembered"),
        Line::from("  per project (Tab section, Enter start+save, Esc remembered values)."),
        key_row("--config F", "Use this config file (read-only)", Color::Cyan),
        key_row("--trust-local-config", "Approve ./config.yaml of this directory", Color::Cyan),
        key_row("--check-update", "Check for updates and exit", Color::Cyan),
        key_row("--key-diag", "Show which keys the terminal delivers", Color::Cyan),
        key_row("--shortcut-diag", "Shortcut collision check (Herdr)", Color::Cyan),
        key_row("--clipboard-diag", "Clipboard backends + roundtrip test", Color::Cyan),
        key_row("--open-diag", "Remote open/export + page server forward", Color::Cyan),
        key_row("--ssh-paste-diag", "cc-clip image paste readiness", Color::Cyan),
        note("  Crash log: ~/Library/Caches/ai-workbench/crash.log (macOS),"),
        note("  ~/.cache/ai-workbench/crash.log (Linux)."),
        Line::from(""),
        // Configuration
        Line::from(Span::styled(
            "Configuration (config.yaml)",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("  - Shell path and arguments"),
        Line::from("  - Layout percentages"),
        Line::from("  - File browser settings (hidden files, date)"),
        Line::from("  - Claude startup prefixes (optional)"),
        Line::from("  - git.auto_fetch / git.check_on_startup (both off by default)"),
        Line::from("  - document.reader.font_size / .theme (browser pages)"),
        Line::from("  - pty.scrollback_lines, pty.copy_lines_count, pty.terminal_prefix"),
        Line::from("  - ./config.yaml is used only after --trust-local-config"),
        Line::from(""),
        // Footer
        Line::from(Span::styled(
            "Footer: Shows shortcuts, date/time, version.",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(""),
        Line::from("━".repeat(40)),
        Line::from(""),
        // Open Source Components
        Line::from(Span::styled(
            "Open Source Components",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  ratatui       ", Style::default().fg(Color::Cyan)),
            Span::styled("0.30.0  ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  crossterm     ", Style::default().fg(Color::Cyan)),
            Span::styled("0.28.1  ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  tokio         ", Style::default().fg(Color::Cyan)),
            Span::styled("1.44.0  ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  portable-pty  ", Style::default().fg(Color::Cyan)),
            Span::styled("0.8.1   ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  vt100         ", Style::default().fg(Color::Cyan)),
            Span::styled("0.16    ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  syntect       ", Style::default().fg(Color::Cyan)),
            Span::styled("5.2     ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  tui-textarea  ", Style::default().fg(Color::Cyan)),
            Span::styled("0.7.0   ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  tui-markdown  ", Style::default().fg(Color::Cyan)),
            Span::styled("0.3     ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  serde         ", Style::default().fg(Color::Cyan)),
            Span::styled("1.0     ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT/Apache-2.0", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  serde_yaml_ng ", Style::default().fg(Color::Cyan)),
            Span::styled("0.9     ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT/Apache-2.0", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  anyhow        ", Style::default().fg(Color::Cyan)),
            Span::styled("1.0     ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT/Apache-2.0", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  clap          ", Style::default().fg(Color::Cyan)),
            Span::styled("4.5     ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT/Apache-2.0", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  dirs          ", Style::default().fg(Color::Cyan)),
            Span::styled("5.0     ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT/Apache-2.0", Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("  pulldown-cmark", Style::default().fg(Color::Cyan)),
            Span::styled("0.10    ", Style::default().fg(Color::DarkGray)),
            Span::styled("MIT", Style::default().fg(Color::Green)),
        ]),
    ]
}

/// Render the help screen
pub fn render(frame: &mut Frame, state: &mut HelpState) {
    let area = frame.area();

    // Calculate centered popup area (70% width, 80% height)
    let popup_width = (area.width as f32 * 0.7).max(60.0).min(area.width as f32) as u16;
    let popup_height = (area.height as f32 * 0.8).max(20.0).min(area.height as f32) as u16;

    let popup_x = (area.width.saturating_sub(popup_width)) / 2;
    let popup_y = (area.height.saturating_sub(popup_height)) / 2;

    let popup_area = Rect::new(popup_x, popup_y, popup_width, popup_height);

    // Store area for mouse events
    state.popup_area = Some(popup_area);

    // Clear background
    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .title(" Help ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let inner = block.inner(popup_area);
    frame.render_widget(block, popup_area);

    // Store content area
    state.content_area = Some(inner);

    // Layout: search bar + content area + footer
    let chunks = Layout::vertical([
        Constraint::Length(1), // Search bar
        Constraint::Min(1),    // Content
        Constraint::Length(1), // Footer
    ])
    .split(inner);

    let search_area = chunks[0];
    let content_area = chunks[1];
    let footer_area = chunks[2];

    // Get help content
    let mut content_lines = help_content();
    content_lines.extend(shortcut_check_lines());

    // Filter content based on search query
    let filtered_indices = filter_content(&content_lines, &state.search_query);
    state.filtered_lines = filtered_indices.clone();
    state.match_count = filtered_indices.len();

    // Build filtered content with highlighting
    let filtered_content: Vec<Line> = filtered_indices
        .iter()
        .map(|&i| highlight_line(&content_lines[i], &state.search_query))
        .collect();

    let total_lines = filtered_content.len();
    state.total_lines = total_lines;

    // Calculate visible lines
    let visible_height = content_area.height as usize;
    let max_scroll = total_lines.saturating_sub(visible_height);
    let scroll = state.scroll.min(max_scroll);

    // Render search bar
    let search_style = if state.search_active {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let match_info = if !state.search_query.is_empty() {
        format!(" {}/{}", state.match_count, content_lines.len())
    } else {
        String::new()
    };

    let cursor = if state.search_active { "▌" } else { "" };
    let search_text = format!(" / {}{}{}", state.search_query, cursor, match_info);

    let search_bar = Paragraph::new(Line::from(vec![
        Span::styled("🔍", Style::default().fg(Color::Cyan)),
        Span::styled(search_text, search_style),
    ]));
    frame.render_widget(search_bar, search_area);

    // Render content with scroll offset
    let visible_lines: Vec<Line> = filtered_content
        .into_iter()
        .skip(scroll)
        .take(visible_height)
        .collect();

    // Show "No matches" if search has no results
    if visible_lines.is_empty() && !state.search_query.is_empty() {
        let no_match = Paragraph::new(Line::from(vec![Span::styled(
            "No matches found",
            Style::default()
                .fg(Color::Red)
                .add_modifier(Modifier::ITALIC),
        )]))
        .alignment(Alignment::Center);
        frame.render_widget(no_match, content_area);
    } else {
        let paragraph = Paragraph::new(visible_lines);
        frame.render_widget(paragraph, content_area);
    }

    // Render scrollbar if needed
    if total_lines > visible_height {
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .symbols(ratatui::symbols::scrollbar::VERTICAL)
            .begin_symbol(Some("▲"))
            .end_symbol(Some("▼"));

        let mut scrollbar_state = ScrollbarState::new(max_scroll).position(scroll);

        // Render scrollbar in the popup area (right border)
        let scrollbar_area = Rect::new(
            popup_area.x + popup_area.width - 1,
            popup_area.y + 1,
            1,
            popup_area.height - 3, // Leave space for footer
        );

        frame.render_stateful_widget(scrollbar, scrollbar_area, &mut scrollbar_state);

        // Scroll position indicator
        let indicator = format!(" [{}/{}] ", scroll + 1, max_scroll + 1);
        let indicator_area = Rect::new(
            popup_area.x + popup_area.width - indicator.len() as u16 - 2,
            popup_area.y,
            indicator.len() as u16,
            1,
        );
        frame.render_widget(
            Paragraph::new(indicator).style(Style::default().fg(Color::DarkGray)),
            indicator_area,
        );
    }

    // Footer with navigation hints (context-sensitive)
    let footer = if state.search_active {
        Paragraph::new(Line::from(vec![
            Span::styled("Type", Style::default().fg(Color::Yellow)),
            Span::styled(" Filter  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Enter", Style::default().fg(Color::Yellow)),
            Span::styled(" Confirm  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Ctrl+U", Style::default().fg(Color::Yellow)),
            Span::styled(" Clear  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Esc", Style::default().fg(Color::Yellow)),
            Span::styled(" Cancel", Style::default().fg(Color::DarkGray)),
        ]))
    } else {
        Paragraph::new(Line::from(vec![
            Span::styled("/", Style::default().fg(Color::Yellow)),
            Span::styled(" Search  ", Style::default().fg(Color::DarkGray)),
            Span::styled("↑↓ jk", Style::default().fg(Color::Yellow)),
            Span::styled(" Scroll  ", Style::default().fg(Color::DarkGray)),
            Span::styled("g/G", Style::default().fg(Color::Yellow)),
            Span::styled(" Top/End  ", Style::default().fg(Color::DarkGray)),
            Span::styled("u", Style::default().fg(Color::Yellow)),
            Span::styled(" Update  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Esc", Style::default().fg(Color::Yellow)),
            Span::styled(" Close", Style::default().fg(Color::DarkGray)),
        ]))
    };

    frame.render_widget(footer.alignment(Alignment::Center), footer_area);
}
