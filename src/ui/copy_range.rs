//! Copy dialog of the preview pane (Copy button, Ctrl+F4 in the preview).
//!
//! Four choices put plain text on the clipboard:
//!
//! * **Marked selection** — only when a block is marked in the editor (or a
//!   line selection is active); then it is the default. Without one, the
//!   last mouse selection in the same, unchanged file takes this place as
//!   **Last mouse selection**: a mouse selection is copied and cleared on
//!   release, so it is gone by the time the button is clicked.
//! * **Visible lines** — what the pane shows right now; otherwise the default.
//! * **Whole file** — the file's text.
//! * **Lines from–to** — two number fields, prefilled with the visible range.
//!
//! Line numbers are the ones in the pane's gutter. For a rendered Markdown
//! preview these count the rendered lines, so "visible" and "lines" copy the
//! text as shown, while "whole file" copies the Markdown source.
//!
//! Keys: ↑↓ / j k move, digits type into the line fields (and choose that
//! row), Tab or ← → switch between the fields, Backspace deletes, Enter
//! copies, Esc cancels. Mouse: rows, fields and the footer's Enter / Esc are
//! clickable; a click outside cancels.

use ratatui::{
    layout::{Constraint, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};

/// One choice of the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeChoice {
    Marked,
    Visible,
    Whole,
    Lines,
}

/// Which line field takes the digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Field {
    #[default]
    From,
    To,
}

/// What a mouse click hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeClick {
    Choice(usize),
    Field(Field),
    Confirm,
    Cancel,
    Inside,
    Outside,
}

/// Width of a line-number field's digits.
const FIELD_DIGITS: usize = 6;
const LINES_PREFIX: &str = " ( ) Lines   ";

#[derive(Debug, Clone, Default)]
struct HitAreas {
    popup: Rect,
    list: Rect,
    from: Rect,
    to: Rect,
    confirm: Rect,
    cancel: Rect,
}

fn contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

/// What the preview hands the dialog when it opens.
#[derive(Debug, Clone, Default)]
pub struct CopyRangeSource {
    /// Shown in the title: the file name.
    pub title: String,
    /// The lines as the pane shows them; the gutter numbers index this.
    pub lines: Vec<String>,
    /// The file's text, for "whole file".
    pub whole: String,
    /// The marked text, if something is marked.
    pub marked: Option<String>,
    /// `marked` is the remembered last mouse selection, not a visible mark.
    pub marked_from_mouse: bool,
    /// First visible line (0-based) and the number of visible lines.
    pub first_visible: usize,
    pub visible_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct CopyRangeState {
    pub visible: bool,
    source: CopyRangeSource,
    choices: Vec<RangeChoice>,
    cursor: usize,
    from: String,
    to: String,
    field: Field,
    /// The next digit replaces the field instead of extending it, so a
    /// prefilled number can be overtyped.
    fresh: bool,
    hit_areas: HitAreas,
}

impl CopyRangeState {
    pub fn open(&mut self, source: CopyRangeSource) {
        let total = source.lines.len();
        let first = source.first_visible.min(total.saturating_sub(1));
        let last = (first + source.visible_count.max(1)).min(total.max(1));
        self.from = (first + 1).to_string();
        self.to = last.to_string();
        self.choices = Vec::new();
        if source.marked.is_some() {
            self.choices.push(RangeChoice::Marked);
        }
        self.choices
            .extend([RangeChoice::Visible, RangeChoice::Whole, RangeChoice::Lines]);
        self.cursor = 0;
        self.field = Field::From;
        self.fresh = true;
        self.source = source;
        self.hit_areas = HitAreas::default();
        self.visible = true;
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.source = CopyRangeSource::default();
    }

    pub fn choices(&self) -> &[RangeChoice] {
        &self.choices
    }

    pub fn current(&self) -> RangeChoice {
        self.choices
            .get(self.cursor)
            .copied()
            .unwrap_or(RangeChoice::Visible)
    }

    pub fn move_by(&mut self, delta: isize) {
        let len = self.choices.len() as isize;
        self.cursor = (self.cursor as isize + delta).clamp(0, (len - 1).max(0)) as usize;
    }

    pub fn select(&mut self, index: usize) {
        if index < self.choices.len() {
            self.cursor = index;
        }
    }

    fn select_lines(&mut self) {
        if let Some(pos) = self.choices.iter().position(|c| *c == RangeChoice::Lines) {
            self.cursor = pos;
        }
    }

    /// Focus a line field (and choose the lines row).
    pub fn focus_field(&mut self, field: Field) {
        self.select_lines();
        self.field = field;
        self.fresh = true;
    }

    pub fn switch_field(&mut self) {
        let next = match self.field {
            Field::From => Field::To,
            Field::To => Field::From,
        };
        self.focus_field(next);
    }

    pub fn type_digit(&mut self, digit: char) {
        if !digit.is_ascii_digit() {
            return;
        }
        if self.current() != RangeChoice::Lines {
            self.focus_field(Field::From);
        }
        let fresh = std::mem::replace(&mut self.fresh, false);
        let value = match self.field {
            Field::From => &mut self.from,
            Field::To => &mut self.to,
        };
        if fresh {
            value.clear();
        }
        if value.len() < FIELD_DIGITS {
            value.push(digit);
        }
    }

    pub fn backspace(&mut self) {
        if self.current() != RangeChoice::Lines {
            return;
        }
        self.fresh = false;
        match self.field {
            Field::From => self.from.pop(),
            Field::To => self.to.pop(),
        };
    }

    /// The line range of the fields: 1-based, inclusive, in order and
    /// clamped to the content. `None` when there are no lines.
    pub fn line_bounds(&self) -> Option<(usize, usize)> {
        let total = self.source.lines.len();
        if total == 0 {
            return None;
        }
        let parse = |s: &str, default: usize| s.parse::<usize>().unwrap_or(default).clamp(1, total);
        let a = parse(&self.from, 1);
        let b = parse(&self.to, total);
        Some((a.min(b), a.max(b)))
    }

    /// The text the current choice copies. Empty when there is nothing.
    pub fn text(&self) -> String {
        let lines = &self.source.lines;
        let text = match self.current() {
            RangeChoice::Marked => self.source.marked.clone().unwrap_or_default(),
            RangeChoice::Whole => self.source.whole.clone(),
            RangeChoice::Visible => {
                let first = self.source.first_visible.min(lines.len());
                let end = (first + self.source.visible_count).min(lines.len());
                lines[first..end].join("\n")
            }
            RangeChoice::Lines => match self.line_bounds() {
                Some((a, b)) => lines[a - 1..b].join("\n"),
                None => String::new(),
            },
        };
        text.trim_end_matches(['\n', '\r']).to_string()
    }

    /// What is at `(x, y)`, by the areas of the last render.
    pub fn hit_test(&self, x: u16, y: u16) -> RangeClick {
        let areas = &self.hit_areas;
        if areas.popup.width == 0 {
            return RangeClick::Inside;
        }
        if !contains(areas.popup, x, y) {
            return RangeClick::Outside;
        }
        if contains(areas.confirm, x, y) {
            return RangeClick::Confirm;
        }
        if contains(areas.cancel, x, y) {
            return RangeClick::Cancel;
        }
        if contains(areas.from, x, y) {
            return RangeClick::Field(Field::From);
        }
        if contains(areas.to, x, y) {
            return RangeClick::Field(Field::To);
        }
        if contains(areas.list, x, y) {
            let index = (y - areas.list.y) as usize;
            if index < self.choices.len() {
                return RangeClick::Choice(index);
            }
        }
        RangeClick::Inside
    }
}

fn count_lines(text: &str) -> usize {
    text.lines().count()
}

// ─── Render ──────────────────────────────────────────────────────────────

pub fn render(frame: &mut Frame, area: Rect, state: &mut CopyRangeState) {
    if !state.visible {
        return;
    }
    let popup_width = area.width.saturating_sub(2).min(72);
    // borders(2) + margins(2) + gap and footer(2)
    let popup_height = (state.choices.len() as u16 + 6).min(area.height.saturating_sub(2));
    let popup_area = Rect::new(
        area.x + area.width.saturating_sub(popup_width) / 2,
        area.y + area.height.saturating_sub(popup_height) / 2,
        popup_width,
        popup_height,
    );
    frame.render_widget(Clear, popup_area);
    frame.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(format!(" Copy: {} ", state.source.title))
            .title_style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
        popup_area,
    );
    let chunks = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(popup_area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    }));
    let list = chunks[0];

    let dim = Style::default().fg(Color::DarkGray);
    let normal = Style::default().fg(Color::White);
    let accent = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);
    let total = state.source.lines.len();
    let first = state.source.first_visible.min(total);
    let last = (first + state.source.visible_count).min(total);

    let mut lines: Vec<Line> = Vec::new();
    let mut lines_row = None;
    for (index, choice) in state.choices.iter().enumerate() {
        let on = index == state.cursor;
        let radio = Span::styled(
            format!(" {} ", if on { "(•)" } else { "( )" }),
            if on { accent } else { dim },
        );
        let label_style = if on { accent } else { normal };
        let mut spans = vec![radio];
        match choice {
            RangeChoice::Marked => {
                let n = state.source.marked.as_deref().map_or(0, count_lines);
                let label = if state.source.marked_from_mouse {
                    "Last mouse selection"
                } else {
                    "Marked selection"
                };
                spans.push(Span::styled(format!("{:<22}", label), label_style));
                spans.push(Span::styled(format!("{} lines", n), dim));
            }
            RangeChoice::Visible => {
                spans.push(Span::styled(
                    format!("{:<22}", "Visible lines"),
                    label_style,
                ));
                spans.push(Span::styled(format!("{}–{}", first + 1, last), dim));
            }
            RangeChoice::Whole => {
                spans.push(Span::styled(format!("{:<22}", "Whole file"), label_style));
                spans.push(Span::styled(
                    format!("{} lines", count_lines(&state.source.whole)),
                    dim,
                ));
            }
            RangeChoice::Lines => {
                lines_row = Some(index);
                let field = |value: &str, which: Field| {
                    let focused = on && state.field == which;
                    Span::styled(
                        format!("[{:>width$}]", value, width = FIELD_DIGITS),
                        if focused {
                            Style::default().fg(Color::Black).bg(Color::Yellow)
                        } else if on {
                            normal
                        } else {
                            dim
                        },
                    )
                };
                spans.push(Span::styled("Lines   ", label_style));
                spans.push(field(&state.from, Field::From));
                spans.push(Span::styled(" – ", normal));
                spans.push(field(&state.to, Field::To));
                spans.push(Span::styled(format!("  of {}", total), dim));
            }
        }
        if on {
            for span in &mut spans {
                span.style = span.style.bg(Color::Rgb(50, 50, 70));
            }
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines), list);

    // Field areas, located by the width of what precedes them.
    let (mut from, mut to) = (Rect::default(), Rect::default());
    if let Some(row) = lines_row {
        let y = list.y + row as u16;
        let right = list.x + list.width;
        let w = FIELD_DIGITS as u16 + 2;
        let clip = |x: u16| Rect::new(x.min(right), y, right.saturating_sub(x).min(w), 1);
        let x = list.x + LINES_PREFIX.chars().count() as u16;
        from = clip(x);
        to = clip(x + w + 3);
    }

    let key = Style::default().bg(Color::DarkGray).fg(Color::White);
    let mut footer: Vec<Span> = vec![
        Span::styled(" ↑↓ ", key),
        Span::raw(" Choose "),
        Span::styled(" 0-9 ", key),
        Span::raw(" Lines "),
        Span::styled(" Tab ", key),
        Span::raw(" Field  "),
    ];
    let width_of =
        |spans: &[Span]| -> u16 { spans.iter().map(|s| s.content.chars().count() as u16).sum() };
    let footer_area = chunks[2];
    let rect_at = |from: u16, w: u16| {
        let x = footer_area.x.saturating_add(from);
        let end = (footer_area.x + footer_area.width).max(x);
        Rect::new(x, footer_area.y, w.min(end - x), 1)
    };
    let confirm_from = width_of(&footer);
    footer.push(Span::styled(
        " Enter ",
        Style::default().bg(Color::Cyan).fg(Color::Black),
    ));
    footer.push(Span::raw(" Copy "));
    let cancel_from = width_of(&footer);
    footer.push(Span::styled(" Esc ", key));
    footer.push(Span::raw(" Cancel"));
    frame.render_widget(Paragraph::new(Line::from(footer)), footer_area);

    state.hit_areas = HitAreas {
        popup: popup_area,
        list,
        from,
        to,
        confirm: rect_at(confirm_from, 13),
        cancel: rect_at(cancel_from, 12),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};

    fn source(marked: Option<&str>) -> CopyRangeSource {
        let lines: Vec<String> = (1..=10).map(|n| format!("line {}", n)).collect();
        CopyRangeSource {
            title: "main.rs".into(),
            whole: lines.join("\n") + "\n",
            lines,
            marked: marked.map(String::from),
            marked_from_mouse: false,
            first_visible: 3,
            visible_count: 4,
        }
    }

    fn open(marked: Option<&str>) -> CopyRangeState {
        let mut state = CopyRangeState::default();
        state.open(source(marked));
        state
    }

    #[test]
    fn visible_lines_are_the_default_without_a_marking() {
        let state = open(None);
        assert_eq!(state.current(), RangeChoice::Visible);
        assert_eq!(state.text(), "line 4\nline 5\nline 6\nline 7");
        assert_eq!(state.line_bounds(), Some((4, 7)));
    }

    #[test]
    fn a_marking_comes_first_and_is_chosen() {
        let state = open(Some("fn a() {}\n"));
        assert_eq!(state.choices()[0], RangeChoice::Marked);
        assert_eq!(state.text(), "fn a() {}");
    }

    #[test]
    fn whole_file_drops_the_final_newline() {
        let mut state = open(None);
        state.select(1);
        assert_eq!(state.current(), RangeChoice::Whole);
        assert_eq!(state.text().lines().count(), 10);
        assert!(!state.text().ends_with('\n'));
    }

    #[test]
    fn typing_digits_chooses_lines_and_overtypes_the_prefill() {
        let mut state = open(None);
        state.type_digit('2');
        assert_eq!(state.current(), RangeChoice::Lines);
        state.switch_field();
        state.type_digit('3');
        assert_eq!(state.line_bounds(), Some((2, 3)));
        assert_eq!(state.text(), "line 2\nline 3");
        state.type_digit('0');
        // 30 is clamped to the last line.
        assert_eq!(state.line_bounds(), Some((2, 10)));
        state.backspace();
        state.backspace();
        // An empty "to" means "to the end".
        assert_eq!(state.line_bounds(), Some((2, 10)));
    }

    #[test]
    fn reversed_bounds_are_put_in_order() {
        let mut state = open(None);
        state.focus_field(Field::From);
        state.type_digit('9');
        state.focus_field(Field::To);
        state.type_digit('8');
        assert_eq!(state.text(), "line 8\nline 9");
    }

    #[test]
    fn click_areas_sit_on_the_text_they_stand_for() {
        let mut state = open(Some("x"));
        let backend = TestBackend::new(90, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, f.area(), &mut state)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        let text_at = |rect: Rect| -> String {
            (rect.x..rect.x + rect.width)
                .map(|x| buffer[(x, rect.y)].symbol().to_string())
                .collect()
        };
        let areas = state.hit_areas.clone();
        assert_eq!(text_at(areas.from), "[     4]");
        assert_eq!(text_at(areas.to), "[     7]");
        assert_eq!(text_at(areas.confirm), " Enter  Copy ");
        assert_eq!(text_at(areas.cancel), " Esc  Cancel");
        assert_eq!(
            state.hit_test(areas.to.x + 1, areas.to.y),
            RangeClick::Field(Field::To)
        );
        assert_eq!(
            state.hit_test(areas.list.x + 3, areas.list.y + 2),
            RangeClick::Choice(2)
        );
        assert_eq!(state.hit_test(0, 0), RangeClick::Outside);
    }

    #[test]
    fn a_remembered_mouse_selection_is_labelled_as_such() {
        let mut state = CopyRangeState::default();
        state.open(CopyRangeSource {
            marked_from_mouse: true,
            ..source(Some("let x = 1;"))
        });
        assert_eq!(state.current(), RangeChoice::Marked);
        assert_eq!(state.text(), "let x = 1;");
        let mut terminal = Terminal::new(TestBackend::new(90, 20)).unwrap();
        terminal.draw(|f| render(f, f.area(), &mut state)).unwrap();
        let screen: String = (0..20)
            .flat_map(|y| (0..90).map(move |x| (x, y)))
            .map(|(x, y)| terminal.backend().buffer()[(x, y)].symbol().to_string())
            .collect();
        assert!(screen.contains("Last mouse selection"));
        assert!(!screen.contains("Marked selection"));
    }

    #[test]
    fn empty_content_copies_nothing() {
        let mut state = CopyRangeState::default();
        state.open(CopyRangeSource::default());
        assert_eq!(state.text(), "");
        state.type_digit('1');
        assert_eq!(state.line_bounds(), None);
        assert_eq!(state.text(), "");
    }
}
