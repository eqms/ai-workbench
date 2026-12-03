//! AI backend selection menu (F8).
//!
//! Opened with F8, this modal lets the user pick which AI backend
//! (Claude / Codex / Antigravity / OpenCode / Pi / Ollama variants) drives the
//! primary pane. Unlike the old cycle-on-keypress behaviour, the target is
//! shown and confirmed explicitly: F8 / ↑↓ / j k move the highlight, Enter
//! applies the selection (respawning the AI pane), Esc cancels without a switch.
//!
//! Mouse: a click on a row highlights it, a click on the highlighted row
//! applies it; the checkbox and the footer's Enter / Esc entries are clickable.
//! A click outside cancels the F8 menu but is ignored by the startup launcher,
//! where "cancel" means "start the last-used backend" — not something a stray
//! click should do.
//!
//! State follows the same `visible + selected: usize` pattern as
//! [`crate::ui::permission_mode::PermissionModeState`].

use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph},
    Frame,
};

use crate::backend::AiBackend;

/// What a mouse click in the menu hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuClick {
    /// A backend row, by index into [`AiBackend::all`].
    Backend(usize),
    /// The "remember this choice" checkbox (startup only).
    Remember,
    Confirm,
    Cancel,
    /// Inside the popup, on nothing clickable.
    Inside,
    Outside,
}

/// Screen areas of the clickable controls, recorded by the last render.
#[derive(Debug, Clone, Default)]
struct HitAreas {
    popup: Rect,
    list: Rect,
    remember: Rect,
    confirm: Rect,
    cancel: Rect,
}

fn contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

/// State for the F8 backend-selection menu.
#[derive(Debug, Clone, Default)]
pub struct BackendSwitchState {
    pub visible: bool,
    /// True when the menu is the initial launcher rather than an F8 switch.
    pub startup: bool,
    /// Index into [`AiBackend::all`] of the currently highlighted entry.
    pub selected: usize,
    /// Startup only: "remember this choice" checkbox. When set on confirm, the
    /// launcher is turned off (`ui.choose_backend_at_startup = false`) and later
    /// starts resume the last-used backend directly.
    pub remember: bool,
    hit_areas: HitAreas,
}

impl BackendSwitchState {
    /// Open the menu with the highlight on the currently active backend.
    pub fn open(&mut self, current: AiBackend) {
        self.visible = true;
        self.startup = false;
        self.remember = false;
        // Areas of an earlier menu (the launcher has a checkbox row, F8 has
        // none) must not answer a click before the first render.
        self.hit_areas = HitAreas::default();
        self.selected = AiBackend::all()
            .iter()
            .position(|b| *b == current)
            .unwrap_or(0);
    }

    /// Open as the initial launcher before any AI PTY has been spawned.
    pub fn open_startup(&mut self, suggested: AiBackend) {
        self.open(suggested);
        self.startup = true;
    }

    /// Close the menu (cancel — no switch applied).
    pub fn close(&mut self) {
        self.visible = false;
    }

    /// Toggle the "remember this choice" checkbox. Only meaningful in the
    /// startup launcher; the F8 runtime switch has no checkbox.
    pub fn toggle_remember(&mut self) {
        if self.startup {
            self.remember = !self.remember;
        }
    }

    /// Move the highlight to the next entry (wraps). Drives F8 / ↓ / j.
    pub fn next(&mut self) {
        let len = AiBackend::all().len();
        self.selected = (self.selected + 1) % len;
    }

    /// Move the highlight to the previous entry (wraps). Drives ↑ / k.
    pub fn prev(&mut self) {
        let len = AiBackend::all().len();
        self.selected = (self.selected + len - 1) % len;
    }

    /// What is at screen position `(x, y)`, by the areas of the last render.
    pub fn hit_test(&self, x: u16, y: u16) -> MenuClick {
        let areas = &self.hit_areas;
        if areas.popup.width == 0 {
            // Not rendered yet: nothing to hit, and no reason to cancel.
            return MenuClick::Inside;
        }
        if !contains(areas.popup, x, y) {
            return MenuClick::Outside;
        }
        if contains(areas.list, x, y) {
            let index = (y - areas.list.y) as usize;
            if index < AiBackend::all().len() {
                return MenuClick::Backend(index);
            }
        }
        if contains(areas.remember, x, y) {
            return MenuClick::Remember;
        }
        if contains(areas.confirm, x, y) {
            return MenuClick::Confirm;
        }
        if contains(areas.cancel, x, y) {
            return MenuClick::Cancel;
        }
        MenuClick::Inside
    }

    /// Highlight the clicked row. Returns true when it already was the
    /// highlighted one — the caller then applies it, so a second click on a
    /// row acts like Enter.
    pub fn click_backend(&mut self, index: usize) -> bool {
        if index >= AiBackend::all().len() {
            return false;
        }
        let again = self.selected == index;
        self.selected = index;
        again
    }

    /// The backend currently under the highlight.
    pub fn selected_backend(&self) -> AiBackend {
        AiBackend::all()
            .get(self.selected)
            .copied()
            .unwrap_or_default()
    }
}

/// Short, human-readable description shown next to each backend.
fn backend_description(backend: AiBackend) -> &'static str {
    match backend {
        AiBackend::Claude => "Claude Code · Permission, Model, Effort, Session",
        AiBackend::OpenCode => "OpenCode CLI",
        AiBackend::Pi => "Pi coding agent CLI",
        AiBackend::Codex => "OpenAI Codex CLI",
        AiBackend::Antigravity => "Google Antigravity CLI (agy)",
        AiBackend::OllamaOpenCode => "OpenCode via Ollama launch",
        AiBackend::OllamaPi => "Pi via Ollama launch",
    }
}

// ─── Render ──────────────────────────────────────────────────────────────

/// Render the backend-selection menu. `active` is the backend currently
/// driving the AI pane (marked "← active"); `state.selected` is the highlight.
pub fn render(frame: &mut Frame, area: Rect, state: &mut BackendSwitchState, active: AiBackend) {
    if !state.visible {
        return;
    }

    let backends = AiBackend::all();

    let popup_width = area.width.saturating_sub(2).min(104);
    // title(1) + list(len) + [checkbox(1)] + footer(1) + margins(2) + borders(2)
    let checkbox_rows: u16 = if state.startup { 1 } else { 0 };
    let popup_height: u16 =
        (backends.len() as u16 + 6 + checkbox_rows).min(area.height.saturating_sub(2));

    let popup_x = area.x + (area.width.saturating_sub(popup_width)) / 2;
    let popup_y = area.y + (area.height.saturating_sub(popup_height)) / 2;
    let popup_area = Rect::new(popup_x, popup_y, popup_width, popup_height);

    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan))
        .title(if state.startup {
            " Choose AI CLI "
        } else {
            " Switch AI Backend (F8) "
        })
        .title_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
    frame.render_widget(block, popup_area);

    let chunks = Layout::vertical([
        Constraint::Length(1),                     // Title
        Constraint::Length(backends.len() as u16), // Backend list
        Constraint::Length(checkbox_rows),         // Remember checkbox (startup only)
        Constraint::Min(1),                        // Footer
    ])
    .split(popup_area.inner(ratatui::layout::Margin {
        horizontal: 2,
        vertical: 1,
    }));

    let title = Paragraph::new("Select the AI backend for the primary pane:")
        .style(Style::default().fg(Color::White));
    frame.render_widget(title, chunks[0]);

    let mut items: Vec<ListItem> = Vec::new();
    for (i, backend) in backends.iter().enumerate() {
        let is_selected = i == state.selected;
        let is_active = *backend == active;

        let marker = if is_selected { "(•)" } else { "( )" };
        let marker_style = Style::default().fg(if is_selected {
            Color::Yellow
        } else {
            Color::DarkGray
        });

        let name_style = if is_selected {
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };

        let mut spans = vec![
            Span::styled(format!(" {} ", marker), marker_style),
            Span::styled(format!("{:<14}", backend.short_label()), name_style),
            Span::styled(
                backend_description(*backend),
                Style::default().fg(Color::Gray),
            ),
        ];
        if is_active && !state.startup {
            spans.push(Span::styled(
                "  ← active",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ));
        }
        items.push(ListItem::new(Line::from(spans)));
    }
    frame.render_widget(List::new(items), chunks[1]);
    state.hit_areas.popup = popup_area;
    state.hit_areas.list = chunks[1];
    // Zero-height outside the startup launcher, so it never matches there.
    state.hit_areas.remember = chunks[2];

    if state.startup {
        let (mark, mark_style) = if state.remember {
            (
                "[x]",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            ("[ ]", Style::default().fg(Color::DarkGray))
        };
        let checkbox = Line::from(vec![
            Span::styled(format!(" {} ", mark), mark_style),
            Span::styled(
                "Remember choice — don't ask at startup",
                Style::default().fg(Color::White),
            ),
            Span::styled(
                "  (re-enable: Settings → General)",
                Style::default().fg(Color::DarkGray),
            ),
        ]);
        frame.render_widget(Paragraph::new(checkbox), chunks[2]);
    }

    let mut footer_spans = vec![
        Span::styled(
            " F8/↑↓ ",
            Style::default().bg(Color::DarkGray).fg(Color::White),
        ),
        Span::raw(" Select  "),
    ];
    if state.startup {
        footer_spans.push(Span::styled(
            " Space ",
            Style::default().bg(Color::DarkGray).fg(Color::White),
        ));
        footer_spans.push(Span::raw(" Remember  "));
    }
    // Enter and Esc are clickable: key cap plus label, located by the width
    // of what precedes them in the footer line (all single-width characters).
    let width_of =
        |spans: &[Span]| -> u16 { spans.iter().map(|s| s.content.chars().count() as u16).sum() };
    let footer = chunks[3];
    let footer_rect = |from: u16, width: u16| {
        let x = footer.x.saturating_add(from);
        let end = (footer.x + footer.width).max(x);
        Rect::new(x, footer.y, width.min(end - x), footer.height.min(1))
    };
    let confirm_from = width_of(&footer_spans);
    footer_spans.extend([
        Span::styled(" Enter ", Style::default().bg(Color::Cyan).fg(Color::Black)),
        Span::raw(if state.startup {
            " Continue  "
        } else {
            " Switch  "
        }),
    ]);
    let cancel_from = width_of(&footer_spans);
    state.hit_areas.confirm = footer_rect(confirm_from, cancel_from - confirm_from);
    footer_spans.extend([
        Span::styled(
            " Esc ",
            Style::default().bg(Color::DarkGray).fg(Color::White),
        ),
        Span::raw(if state.startup {
            " Last used"
        } else {
            " Cancel"
        }),
    ]);
    state.hit_areas.cancel = footer_rect(cancel_from, width_of(&footer_spans) - cancel_from);
    frame.render_widget(Paragraph::new(Line::from(footer_spans)), chunks[3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rendered(startup: bool) -> BackendSwitchState {
        use ratatui::{backend::TestBackend, Terminal};
        let mut state = BackendSwitchState::default();
        if startup {
            state.open_startup(AiBackend::Claude);
        } else {
            state.open(AiBackend::Claude);
        }
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| render(frame, frame.area(), &mut state, AiBackend::Claude))
            .unwrap();
        state
    }

    fn center(rect: Rect) -> (u16, u16) {
        (rect.x + rect.width / 2, rect.y)
    }

    #[test]
    fn every_control_of_the_launcher_is_clickable() {
        let state = rendered(true);
        let areas = state.hit_areas.clone();
        for i in 0..AiBackend::all().len() {
            let hit = state.hit_test(areas.list.x + 3, areas.list.y + i as u16);
            assert_eq!(hit, MenuClick::Backend(i));
        }
        let (x, y) = center(areas.remember);
        assert_eq!(state.hit_test(x, y), MenuClick::Remember);
        let (x, y) = center(areas.confirm);
        assert_eq!(state.hit_test(x, y), MenuClick::Confirm);
        let (x, y) = center(areas.cancel);
        assert_eq!(state.hit_test(x, y), MenuClick::Cancel);
        assert_eq!(state.hit_test(0, 0), MenuClick::Outside);
        // Reopened as F8 menu, not yet drawn: the launcher's areas are gone.
        let mut reopened = state.clone();
        reopened.open(AiBackend::Claude);
        let (x, y) = center(areas.remember);
        assert_eq!(reopened.hit_test(x, y), MenuClick::Inside);
        assert_eq!(reopened.hit_test(0, 0), MenuClick::Inside);
        assert_eq!(
            state.hit_test(areas.popup.x, areas.popup.y),
            MenuClick::Inside
        );
    }

    #[test]
    fn the_f8_menu_has_no_checkbox_to_click() {
        let state = rendered(false);
        let areas = state.hit_areas.clone();
        assert_eq!(areas.remember.height, 0);
        let (x, y) = center(areas.confirm);
        assert_eq!(state.hit_test(x, y), MenuClick::Confirm);
    }

    #[test]
    fn a_second_click_on_the_same_row_confirms() {
        let mut state = BackendSwitchState::default();
        state.open(AiBackend::all()[0]);
        assert!(!state.click_backend(2));
        assert_eq!(state.selected, 2);
        assert!(state.click_backend(2));
        assert!(!state.click_backend(99));
        assert_eq!(state.selected, 2);
    }

    #[test]
    fn open_highlights_active_backend() {
        let mut state = BackendSwitchState::default();
        state.open(AiBackend::Pi);
        assert!(state.visible);
        assert_eq!(state.selected_backend(), AiBackend::Pi);

        state.open(AiBackend::OpenCode);
        assert_eq!(state.selected_backend(), AiBackend::OpenCode);
    }

    #[test]
    fn startup_mode_is_distinct_from_runtime_switch() {
        let mut state = BackendSwitchState::default();
        state.open_startup(AiBackend::Codex);
        assert!(state.startup);
        state.open(AiBackend::Claude);
        assert!(!state.startup);
    }

    #[test]
    fn next_wraps_forward() {
        let mut state = BackendSwitchState::default();
        state.open(AiBackend::Claude);
        assert_eq!(state.selected_backend(), AiBackend::Claude);
        state.next();
        assert_eq!(state.selected_backend(), AiBackend::Codex);
        state.next();
        assert_eq!(state.selected_backend(), AiBackend::Antigravity);
        state.next();
        assert_eq!(state.selected_backend(), AiBackend::OpenCode);
        state.next();
        assert_eq!(state.selected_backend(), AiBackend::Pi);
        state.next();
        assert_eq!(state.selected_backend(), AiBackend::OllamaOpenCode);
        state.next();
        assert_eq!(state.selected_backend(), AiBackend::OllamaPi);
        state.next();
        assert_eq!(state.selected_backend(), AiBackend::Claude);
    }

    #[test]
    fn prev_wraps_backward() {
        let mut state = BackendSwitchState::default();
        state.open(AiBackend::Claude);
        state.prev();
        assert_eq!(state.selected_backend(), AiBackend::OllamaPi);
        state.prev();
        assert_eq!(state.selected_backend(), AiBackend::OllamaOpenCode);
    }

    #[test]
    fn remember_toggles_only_in_the_startup_launcher() {
        let mut state = BackendSwitchState::default();
        state.open(AiBackend::Claude);
        state.toggle_remember();
        assert!(!state.remember, "F8 switch has no checkbox");

        state.open_startup(AiBackend::Claude);
        state.toggle_remember();
        assert!(state.remember);
        state.toggle_remember();
        assert!(!state.remember);
    }

    fn render_to_text(state: &BackendSwitchState) -> String {
        let backend = ratatui::backend::TestBackend::new(110, 20);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, f.area(), &mut state.clone(), AiBackend::Claude))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn startup_launcher_shows_checkbox_and_full_footer() {
        let mut state = BackendSwitchState::default();
        state.open_startup(AiBackend::Claude);
        let text = render_to_text(&state);
        assert!(text.contains("[ ] Remember choice"), "{text}");
        assert!(text.contains("Space"), "{text}");
        assert!(text.contains("Last used"), "footer cut off:\n{text}");
        assert!(text.contains("OllamaPi"), "list cut off:\n{text}");

        state.toggle_remember();
        assert!(render_to_text(&state).contains("[x] Remember choice"));
    }

    #[test]
    fn f8_switch_has_no_checkbox() {
        let mut state = BackendSwitchState::default();
        state.open(AiBackend::Claude);
        let text = render_to_text(&state);
        assert!(!text.contains("Remember choice"), "{text}");
        assert!(text.contains("Cancel"), "{text}");
    }

    #[test]
    fn reopening_clears_a_previous_remember() {
        let mut state = BackendSwitchState::default();
        state.open_startup(AiBackend::Claude);
        state.toggle_remember();
        state.open_startup(AiBackend::Claude);
        assert!(!state.remember);
    }

    #[test]
    fn close_hides_menu() {
        let mut state = BackendSwitchState::default();
        state.open(AiBackend::Claude);
        state.close();
        assert!(!state.visible);
    }
}
