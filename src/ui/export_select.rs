//! Export selection for the reader view (Shift+F4, `Ctrl+B o`).
//!
//! Lists the pane's content as groups of sections (see
//! [`crate::browser::pane_export`]) and lets the user choose between
//! "Export everything" (the default, so a plain Enter behaves as before) and a
//! selection of groups and single sections. A time filter (all / last hour /
//! today) narrows either choice. The look row sets the page theme and text
//! size; both are stored in the settings (`document.reader`) and apply to
//! every browser page the workbench opens, `o` included.
//!
//! Keys: ↑↓ / j k move, PgUp/PgDn/Home/End jump, Space toggles the row under
//! the cursor, `a` / `n` select all / none, `t` cycles the time filter,
//! ← → (h l) fold and unfold a group, Enter exports, Esc cancels.
//!
//! Mouse: a click on a row does what Space does there; a click on a group's
//! arrow folds it; the time options and the footer's Enter / Esc are
//! clickable; a click outside cancels (nothing is lost by that).
//!
//! The same dialog serves the Copy button of the Terminal and AI panes
//! ([`SelectMode::Copy`], Ctrl+F4): it is opened on its own path, puts plain
//! text on the clipboard instead of opening a page, has no look row and, for
//! an agent transcript, a content row (`c` cycles): **Code** (default — the
//! fenced blocks of the answers plus the code of the tool calls, as captioned
//! Markdown code blocks), **Answers** (the agent's answers only) or
//! **Everything**.

use ratatui::{
    layout::{Constraint, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};

use crate::browser::pane_export::{CopyContent, ExportSource};
use crate::browser::pane_view::format_local_time;
use crate::config::ReaderConfig;
use crate::types::PaneId;

/// Which sections the time filter lets through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeFilter {
    #[default]
    All,
    LastHour,
    Today,
}

impl TimeFilter {
    const ALL: [TimeFilter; 3] = [TimeFilter::All, TimeFilter::LastHour, TimeFilter::Today];

    fn label(self) -> &'static str {
        match self {
            TimeFilter::All => "All",
            TimeFilter::LastHour => "Last hour",
            TimeFilter::Today => "Today",
        }
    }

    fn next(self) -> Self {
        match self {
            TimeFilter::All => TimeFilter::LastHour,
            TimeFilter::LastHour => TimeFilter::Today,
            TimeFilter::Today => TimeFilter::All,
        }
    }

    /// A section without a time passes only "All": nothing says it is recent.
    fn passes(self, at: Option<i64>, now: i64, today: &str) -> bool {
        match (self, at) {
            (TimeFilter::All, _) => true,
            (_, None) => false,
            (TimeFilter::LastHour, Some(at)) => now - at <= 3600,
            (TimeFilter::Today, Some(at)) => format_local_time(at).starts_with(today),
        }
    }
}

/// What the dialog was opened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectMode {
    /// Reader view: build an HTML page and open it in the browser.
    #[default]
    Reader,
    /// Copy button: put plain text on the clipboard.
    Copy,
}

/// One line of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Everything,
    Selection,
    Filter,
    /// Theme and text size of the page (remembered in the settings).
    /// Reader mode only.
    Look,
    /// What to copy: code / answers / everything — copy mode with an agent
    /// transcript only.
    Content,
    Group(usize),
    Section(usize),
}

/// What a mouse click hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectClick {
    Row(usize),
    Fold(usize),
    Filter(TimeFilter),
    /// A content option of the copy dialog.
    Content(CopyContent),
    /// A theme option, by name ([`ReaderConfig::THEMES`]).
    Theme(&'static str),
    SizeDown,
    SizeUp,
    Confirm,
    Cancel,
    Inside,
    Outside,
}

/// Columns inside a row (relative to the list's left edge).
const GROUP_ARROW_COL: u16 = 6;
const FILTER_PREFIX: &str = " Time:   ";
const LOOK_PREFIX: &str = " Look:   ";
const CONTENT_PREFIX: &str = " Copy:   ";

#[derive(Debug, Clone, Default)]
struct HitAreas {
    popup: Rect,
    list: Rect,
    /// First row index shown at `list.y`.
    scroll: usize,
    filters: [Rect; 3],
    contents: [Rect; 3],
    themes: [Rect; 4],
    size_down: Rect,
    size_up: Rect,
    confirm: Rect,
    cancel: Rect,
}

fn contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

#[derive(Debug, Clone, Default)]
pub struct ExportSelectState {
    pub visible: bool,
    pub mode: SelectMode,
    /// Copy mode with a transcript: which part of the turns is copied.
    pub content: CopyContent,
    /// The pane the content came from.
    pub pane: Option<PaneId>,
    pub source: Option<ExportSource>,
    /// "Export everything" (true) or the selection (false).
    pub everything: bool,
    pub filter: TimeFilter,
    checked: Vec<bool>,
    collapsed: Vec<bool>,
    cursor: usize,
    scroll: usize,
    /// Unix seconds and local date (`dd.mm.yyyy`) when the dialog opened.
    now: i64,
    today: String,
    hit_areas: HitAreas,
}

impl ExportSelectState {
    /// Open with everything chosen and every section ticked. With several
    /// groups only the newest is unfolded.
    pub fn open(&mut self, pane: PaneId, source: ExportSource, now: i64) {
        self.open_as(SelectMode::Reader, pane, source, now);
    }

    /// Open for the Copy button. With a transcript the content starts at
    /// "Code": copying what the agent wrote is the common case.
    pub fn open_copy(&mut self, pane: PaneId, source: ExportSource, now: i64) {
        self.open_as(SelectMode::Copy, pane, source, now);
    }

    fn open_as(&mut self, mode: SelectMode, pane: PaneId, source: ExportSource, now: i64) {
        self.mode = mode;
        self.content = if mode == SelectMode::Copy && source.is_transcript() {
            CopyContent::Code
        } else {
            CopyContent::Everything
        };
        let groups = source.groups.len();
        self.checked = vec![true; source.sections.len()];
        self.collapsed = (0..groups).map(|g| groups > 1 && g + 1 < groups).collect();
        self.pane = Some(pane);
        self.source = Some(source);
        self.everything = true;
        self.filter = TimeFilter::All;
        self.cursor = 0;
        self.scroll = 0;
        self.now = now;
        self.today = format_local_time(now).chars().take(10).collect();
        self.hit_areas = HitAreas::default();
        self.visible = true;
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.source = None;
        self.pane = None;
    }

    fn sections_len(&self) -> usize {
        self.source.as_ref().map_or(0, |s| s.sections.len())
    }

    /// Whether section `i` passes the time filter.
    fn visible_section(&self, i: usize) -> bool {
        let at = self
            .source
            .as_ref()
            .and_then(|s| s.sections.get(i))
            .and_then(|s| s.at);
        self.filter.passes(at, self.now, &self.today)
    }

    /// Sections of group `g` that pass the time filter.
    fn group_sections(&self, g: usize) -> Vec<usize> {
        let Some(source) = &self.source else {
            return Vec::new();
        };
        (0..source.sections.len())
            .filter(|&i| source.sections[i].group == g && self.visible_section(i))
            .collect()
    }

    /// The list as shown: the two choices, the filter, then every group with
    /// visible sections, unfolded ones followed by their sections.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = vec![Row::Everything, Row::Selection, Row::Filter];
        match self.mode {
            SelectMode::Reader => rows.push(Row::Look),
            SelectMode::Copy if self.source.as_ref().is_some_and(|s| s.is_transcript()) => {
                rows.push(Row::Content)
            }
            SelectMode::Copy => {}
        }
        let groups = self.source.as_ref().map_or(0, |s| s.groups.len());
        for g in 0..groups {
            let sections = self.group_sections(g);
            if sections.is_empty() {
                continue;
            }
            rows.push(Row::Group(g));
            if !self.collapsed.get(g).copied().unwrap_or(false) {
                rows.extend(sections.into_iter().map(Row::Section));
            }
        }
        rows
    }

    /// Per section: does it go into the page.
    pub fn included(&self) -> Vec<bool> {
        (0..self.sections_len())
            .map(|i| self.visible_section(i) && (self.everything || self.checked[i]))
            .collect()
    }

    fn current_row(&self) -> Option<Row> {
        self.rows().get(self.cursor).copied()
    }

    fn clamp_cursor(&mut self) {
        let len = self.rows().len();
        self.cursor = self.cursor.min(len.saturating_sub(1));
    }

    pub fn move_by(&mut self, delta: isize) {
        let len = self.rows().len() as isize;
        let next = (self.cursor as isize + delta).clamp(0, (len - 1).max(0));
        self.cursor = next as usize;
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.rows().len().saturating_sub(1);
    }

    /// Rows a page key moves: the list height of the last render.
    pub fn page_size(&self) -> isize {
        (self.hit_areas.list.height.max(2) - 1) as isize
    }

    /// Whether the cursor is on the look row (Space there cycles the theme).
    pub fn on_look_row(&self) -> bool {
        self.current_row() == Some(Row::Look)
    }

    /// Space on the row under the cursor.
    pub fn toggle_current(&mut self) {
        if let Some(row) = self.current_row() {
            self.toggle_row(row);
        }
    }

    fn toggle_row(&mut self, row: Row) {
        match row {
            Row::Everything => self.everything = true,
            Row::Selection => self.everything = false,
            Row::Filter => self.cycle_filter(),
            // The look lives in the settings; the app changes it.
            Row::Look => {}
            Row::Content => self.content = self.content.next(),
            Row::Group(g) => {
                let sections = self.group_sections(g);
                let all = sections.iter().all(|&i| self.checked[i]);
                for i in sections {
                    self.checked[i] = !all;
                }
                self.everything = false;
            }
            Row::Section(i) => {
                if let Some(c) = self.checked.get_mut(i) {
                    *c = !*c;
                }
                self.everything = false;
            }
        }
    }

    /// Tick every visible section (`true`) or none.
    pub fn set_all(&mut self, on: bool) {
        for i in 0..self.sections_len() {
            if self.visible_section(i) {
                self.checked[i] = on;
            }
        }
        self.everything = false;
    }

    /// `c` in copy mode: next content choice (transcripts only).
    pub fn cycle_content(&mut self) {
        if self.rows().contains(&Row::Content) {
            self.content = self.content.next();
        }
    }

    /// A click on a content option (transcripts only).
    pub fn set_content(&mut self, content: CopyContent) {
        if self.rows().contains(&Row::Content) {
            self.content = content;
        }
    }

    pub fn cycle_filter(&mut self) {
        self.set_filter(self.filter.next());
    }

    pub fn set_filter(&mut self, filter: TimeFilter) {
        self.filter = filter;
        self.clamp_cursor();
    }

    /// Fold (`true`) or unfold the group under the cursor; on a section, fold
    /// its group and move the cursor onto it.
    pub fn fold_current(&mut self, fold: bool) {
        let group = match self.current_row() {
            Some(Row::Group(g)) => g,
            Some(Row::Section(i)) if fold => match &self.source {
                Some(source) => source.sections[i].group,
                None => return,
            },
            _ => return,
        };
        self.set_folded(group, fold);
    }

    fn set_folded(&mut self, group: usize, fold: bool) {
        if let Some(c) = self.collapsed.get_mut(group) {
            *c = fold;
        }
        if let Some(pos) = self.rows().iter().position(|r| *r == Row::Group(group)) {
            self.cursor = pos;
        }
    }

    /// What is at `(x, y)`, by the areas of the last render.
    pub fn hit_test(&self, x: u16, y: u16) -> SelectClick {
        let areas = &self.hit_areas;
        if areas.popup.width == 0 {
            return SelectClick::Inside;
        }
        if !contains(areas.popup, x, y) {
            return SelectClick::Outside;
        }
        if contains(areas.confirm, x, y) {
            return SelectClick::Confirm;
        }
        if contains(areas.cancel, x, y) {
            return SelectClick::Cancel;
        }
        for (rect, filter) in areas.filters.iter().zip(TimeFilter::ALL) {
            if contains(*rect, x, y) {
                return SelectClick::Filter(filter);
            }
        }
        for (rect, content) in areas.contents.iter().zip(CopyContent::ALL) {
            if contains(*rect, x, y) {
                return SelectClick::Content(content);
            }
        }
        for (rect, theme) in areas.themes.iter().zip(ReaderConfig::THEMES) {
            if contains(*rect, x, y) {
                return SelectClick::Theme(theme);
            }
        }
        if contains(areas.size_down, x, y) {
            return SelectClick::SizeDown;
        }
        if contains(areas.size_up, x, y) {
            return SelectClick::SizeUp;
        }
        if contains(areas.list, x, y) {
            let index = areas.scroll + (y - areas.list.y) as usize;
            let rows = self.rows();
            if let Some(row) = rows.get(index) {
                let col = x - areas.list.x;
                if let Row::Group(_) = row {
                    if (GROUP_ARROW_COL..GROUP_ARROW_COL + 2).contains(&col) {
                        return SelectClick::Fold(index);
                    }
                }
                return SelectClick::Row(index);
            }
        }
        SelectClick::Inside
    }

    /// Apply a click on list row `index`: move there and toggle it. A click
    /// on the filter row's text is handled by its option areas instead.
    pub fn click_row(&mut self, index: usize) {
        self.cursor = index;
        match self.current_row() {
            Some(Row::Filter) | Some(Row::Look) | Some(Row::Content) | None => {}
            Some(row) => self.toggle_row(row),
        }
    }

    /// Fold or unfold the group in list row `index`.
    pub fn click_fold(&mut self, index: usize) {
        if let Some(Row::Group(g)) = self.rows().get(index).copied() {
            let folded = self.collapsed.get(g).copied().unwrap_or(false);
            self.set_folded(g, !folded);
        }
    }

    /// `HH:MM` today, `dd.mm. HH:MM` on another day, blanks without a time.
    fn short_time(&self, at: Option<i64>) -> String {
        let Some(at) = at else {
            return "     ".to_string();
        };
        let full = format_local_time(at);
        let time: String = full.chars().skip(11).take(5).collect();
        if full.starts_with(&self.today) {
            time
        } else {
            format!("{} {}", full.chars().take(6).collect::<String>(), time)
        }
    }
}

/// "auto" → "Auto".
fn theme_label(name: &str) -> String {
    let mut label = name.to_string();
    if let Some(first) = label.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    label
}

/// Cut `text` to `max` characters, with an ellipsis when something was cut.
fn fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let keep: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", keep)
}

// ─── Render ──────────────────────────────────────────────────────────────

/// `reader` is the page look from the settings, shown in the look row.
pub fn render(frame: &mut Frame, area: Rect, state: &mut ExportSelectState, reader: &ReaderConfig) {
    if !state.visible {
        return;
    }
    let Some(source) = state.source.as_ref() else {
        return;
    };
    let rows = state.rows();

    let popup_width = area.width.saturating_sub(2).min(110);
    // borders(2) + margins(2) + gap and footer(2)
    let popup_height = (rows.len() as u16 + 6).min(area.height.saturating_sub(2));
    let popup_area = Rect::new(
        area.x + area.width.saturating_sub(popup_width) / 2,
        area.y + area.height.saturating_sub(popup_height) / 2,
        popup_width,
        popup_height,
    );
    frame.render_widget(Clear, popup_area);
    let copying = state.mode == SelectMode::Copy;
    let verb = if copying { "Copy" } else { "Export" };
    let title = format!(" {}: {} ", verb, source.title);
    frame.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(title)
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
    let width = list.width as usize;

    // Keep the cursor in view.
    let height = list.height as usize;
    if state.cursor < state.scroll {
        state.scroll = state.cursor;
    } else if height > 0 && state.cursor >= state.scroll + height {
        state.scroll = state.cursor + 1 - height;
    }

    let included = state.included();
    let chosen = included.iter().filter(|&&b| b).count();
    let total = source.sections.len();
    let dim = Style::default().fg(Color::DarkGray);
    let normal = Style::default().fg(Color::White);
    let accent = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);
    let mark = |on: bool, active: bool| -> (String, Style) {
        let text = if on { "[x]" } else { "[ ]" };
        (text.to_string(), if active { accent } else { dim })
    };

    let mut lines: Vec<Line> = Vec::new();
    let mut filter_line_index = None;
    let mut look_line_index = None;
    let mut content_line_index = None;
    let theme = reader.theme_name();
    let size_label = reader.css_font_size();
    for (index, row) in rows.iter().enumerate().skip(state.scroll).take(height) {
        let mut spans: Vec<Span> = match *row {
            Row::Everything | Row::Selection => {
                let on = state.everything == (*row == Row::Everything);
                let (label, count) = if *row == Row::Everything {
                    (
                        format!("{} everything", verb),
                        format!("{} {}", total, source.unit),
                    )
                } else {
                    let ticked = (0..total)
                        .filter(|&i| state.checked[i] && state.visible_section(i))
                        .count();
                    (
                        format!("{} selection", verb),
                        format!("{} of {}", ticked, total),
                    )
                };
                vec![
                    Span::styled(
                        format!(" {} ", if on { "(•)" } else { "( )" }),
                        if on { accent } else { dim },
                    ),
                    Span::styled(format!("{:<22}", label), if on { accent } else { normal }),
                    Span::styled(count, dim),
                ]
            }
            Row::Filter => {
                filter_line_index = Some(index - state.scroll);
                let mut spans = vec![Span::styled(FILTER_PREFIX, normal)];
                for filter in TimeFilter::ALL {
                    let text = format!("[{}]", filter.label());
                    let style = if filter == state.filter { accent } else { dim };
                    spans.push(Span::styled(text, style));
                    spans.push(Span::raw("  "));
                }
                spans
            }
            Row::Look => {
                look_line_index = Some(index - state.scroll);
                let mut spans = vec![Span::styled(LOOK_PREFIX, normal)];
                for name in ReaderConfig::THEMES {
                    spans.push(Span::styled(
                        format!("[{}]", theme_label(name)),
                        if name == theme { accent } else { dim },
                    ));
                    spans.push(Span::raw("  "));
                }
                spans.extend([
                    Span::styled("  Size: ", normal),
                    Span::styled("[−]", accent),
                    Span::styled(format!(" {} ", size_label), normal),
                    Span::styled("[+]", accent),
                    Span::styled("   v theme · +/− size · remembered", dim),
                ]);
                spans
            }
            Row::Content => {
                content_line_index = Some(index - state.scroll);
                let mut spans = vec![Span::styled(CONTENT_PREFIX, normal)];
                for content in CopyContent::ALL {
                    spans.push(Span::styled(
                        format!("[{}]", content.label()),
                        if content == state.content {
                            accent
                        } else {
                            dim
                        },
                    ));
                    spans.push(Span::raw("  "));
                }
                spans.push(Span::styled(format!("c · {}", state.content.hint()), dim));
                spans
            }
            Row::Group(g) => {
                let sections = state.group_sections(g);
                let ticked = sections.iter().filter(|&&i| state.checked[i]).count();
                let box_text = match ticked {
                    0 => "[ ]",
                    n if n == sections.len() => "[x]",
                    _ => "[-]",
                };
                let folded = state.collapsed.get(g).copied().unwrap_or(false);
                let times: Vec<i64> = sections
                    .iter()
                    .filter_map(|&i| source.sections[i].at)
                    .collect();
                let range = match (times.first(), times.last()) {
                    (Some(&a), Some(&b)) => {
                        let (a, b) = (state.short_time(Some(a)), state.short_time(Some(b)));
                        if a == b {
                            format!(" · {}", a)
                        } else {
                            format!(" · {}–{}", a, b)
                        }
                    }
                    _ => String::new(),
                };
                let info = format!("  {} {}{}", sections.len(), source.unit, range);
                let label_room = width.saturating_sub(8 + info.chars().count());
                vec![
                    Span::raw("  "),
                    Span::styled(box_text, if state.everything { dim } else { accent }),
                    Span::raw(" "),
                    Span::styled(
                        if folded { "▸ " } else { "▾ " },
                        Style::default().fg(Color::Cyan),
                    ),
                    Span::styled(
                        fit(&source.groups[g], label_room),
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(info, dim),
                ]
            }
            Row::Section(i) => {
                let section = &source.sections[i];
                let (box_text, box_style) = mark(state.checked[i], !state.everything);
                let time = state.short_time(section.at);
                let room = width.saturating_sub(12 + time.chars().count());
                vec![
                    Span::raw("      "),
                    Span::styled(box_text, box_style),
                    Span::raw(" "),
                    Span::styled(time, dim),
                    Span::raw("  "),
                    Span::styled(fit(&section.label, room), normal),
                ]
            }
        };
        if index == state.cursor {
            for span in &mut spans {
                span.style = span.style.bg(Color::Rgb(50, 50, 70));
            }
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines), list);

    // Filter option areas, located by the width of what precedes them.
    let mut filters = [Rect::default(); 3];
    if let Some(line) = filter_line_index {
        let mut x = list.x + FILTER_PREFIX.chars().count() as u16;
        for (slot, filter) in filters.iter_mut().zip(TimeFilter::ALL) {
            let w = filter.label().chars().count() as u16 + 2;
            let end = (list.x + list.width).min(x + w);
            *slot = Rect::new(x, list.y + line as u16, end.saturating_sub(x), 1);
            x += w + 2;
        }
    }

    // Content options of the copy dialog, located the same way.
    let mut contents = [Rect::default(); 3];
    if let Some(line) = content_line_index {
        let mut x = list.x + CONTENT_PREFIX.chars().count() as u16;
        for (slot, content) in contents.iter_mut().zip(CopyContent::ALL) {
            let w = content.label().chars().count() as u16 + 2;
            let end = (list.x + list.width).min(x + w);
            *slot = Rect::new(x, list.y + line as u16, end.saturating_sub(x), 1);
            x += w + 2;
        }
    }

    // Theme options and size buttons, located the same way.
    let mut themes = [Rect::default(); 4];
    let (mut size_down, mut size_up) = (Rect::default(), Rect::default());
    if let Some(line) = look_line_index {
        let y = list.y + line as u16;
        let right = list.x + list.width;
        let clip = |x: u16, w: u16| Rect::new(x.min(right), y, right.saturating_sub(x).min(w), 1);
        let mut x = list.x + LOOK_PREFIX.chars().count() as u16;
        for (slot, name) in themes.iter_mut().zip(ReaderConfig::THEMES) {
            let w = theme_label(name).chars().count() as u16 + 2;
            *slot = clip(x, w);
            x += w + 2;
        }
        x += "  Size: ".chars().count() as u16;
        size_down = clip(x, 3);
        x += 3 + size_label.chars().count() as u16 + 2;
        size_up = clip(x, 3);
    }

    // Footer: key help, then the clickable Enter / Esc.
    let key = Style::default().bg(Color::DarkGray).fg(Color::White);
    let mut footer: Vec<Span> = vec![
        Span::styled(" ↑↓ ", key),
        Span::raw(" Move "),
        Span::styled(" Space ", key),
        Span::raw(" Toggle "),
        Span::styled(" a/n ", key),
        Span::raw(" All/None "),
        Span::styled(" t ", key),
        Span::raw(" Time "),
        Span::styled(" ←→ ", key),
        Span::raw(" Fold  "),
    ];
    if rows.contains(&Row::Content) {
        footer.extend([Span::styled(" c ", key), Span::raw(" Content  ")]);
    }
    let width_of =
        |spans: &[Span]| -> u16 { spans.iter().map(|s| s.content.chars().count() as u16).sum() };
    let footer_area = chunks[2];
    let rect_at = |from: u16, w: u16| {
        let x = footer_area.x.saturating_add(from);
        let end = (footer_area.x + footer_area.width).max(x);
        Rect::new(x, footer_area.y, w.min(end - x), 1)
    };
    let confirm_from = width_of(&footer);
    let confirm_label = format!(" {} ({}) ", verb, chosen);
    footer.push(Span::styled(
        " Enter ",
        Style::default().bg(Color::Cyan).fg(Color::Black),
    ));
    footer.push(Span::raw(confirm_label.clone()));
    let cancel_from = width_of(&footer);
    footer.push(Span::styled(" Esc ", key));
    footer.push(Span::raw(" Cancel"));
    frame.render_widget(Paragraph::new(Line::from(footer)), footer_area);

    state.hit_areas = HitAreas {
        popup: popup_area,
        list,
        scroll: state.scroll,
        filters,
        contents,
        themes,
        size_down,
        size_up,
        confirm: rect_at(confirm_from, 7 + confirm_label.chars().count() as u16),
        cancel: rect_at(cancel_from, 12),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::pane_view::{Entry, Transcript};
    use ratatui::{backend::TestBackend, Terminal};

    const NOW: i64 = 1_796_374_488;

    fn source() -> ExportSource {
        let transcript = Transcript {
            entries: vec![
                Entry::User("old one".into(), Some(NOW - 7200)),
                Entry::User("old two".into(), Some(NOW - 7000)),
                Entry::User("recent".into(), Some(NOW - 60)),
                Entry::User("undated".into(), None),
            ],
            places: vec![
                Some("~/a".into()),
                Some("~/a".into()),
                Some("~/b".into()),
                Some("~/b".into()),
            ],
        };
        ExportSource::transcript(transcript, "Agent session", "agent", None)
    }

    fn open() -> ExportSelectState {
        let mut state = ExportSelectState::default();
        state.open(PaneId::Claude, source(), NOW);
        state
    }

    #[test]
    fn opens_with_everything_and_only_the_newest_group_unfolded() {
        let state = open();
        assert!(state.everything);
        assert_eq!(state.included(), vec![true; 4]);
        assert_eq!(
            state.rows(),
            vec![
                Row::Everything,
                Row::Selection,
                Row::Filter,
                Row::Look,
                Row::Group(0),
                Row::Group(1),
                Row::Section(2),
                Row::Section(3),
            ]
        );
    }

    #[test]
    fn toggling_a_group_switches_to_the_selection() {
        let mut state = open();
        state.cursor = 4; // Group(0)
        state.toggle_current();
        assert!(!state.everything);
        assert_eq!(state.included(), vec![false, false, true, true]);
        state.cursor = 6; // Section(2)
        state.toggle_current();
        assert_eq!(state.included(), vec![false, false, false, true]);
    }

    #[test]
    fn time_filter_narrows_both_choices_and_hides_undated_sections() {
        let mut state = open();
        state.set_filter(TimeFilter::LastHour);
        assert_eq!(state.included(), vec![false, false, true, false]);
        assert_eq!(
            state.rows(),
            vec![
                Row::Everything,
                Row::Selection,
                Row::Filter,
                Row::Look,
                Row::Group(1),
                Row::Section(2)
            ]
        );
        state.set_all(false);
        assert_eq!(state.included(), vec![false; 4]);
    }

    #[test]
    fn folding_moves_the_cursor_to_the_group() {
        let mut state = open();
        state.cursor = 7; // Section(3), group 1
        state.fold_current(true);
        assert_eq!(state.rows().get(state.cursor), Some(&Row::Group(1)));
        assert_eq!(state.rows().len(), 6);
        state.fold_current(false);
        assert_eq!(state.rows().len(), 8);
    }

    #[test]
    fn click_areas_sit_on_the_text_they_stand_for() {
        let mut state = open();
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        let reader = ReaderConfig::default();
        terminal
            .draw(|f| render(f, f.area(), &mut state, &reader))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        let text_at = |rect: Rect| -> String {
            (rect.x..rect.x + rect.width)
                .map(|x| buffer[(x, rect.y)].symbol().to_string())
                .collect()
        };
        let areas = state.hit_areas.clone();
        assert_eq!(text_at(areas.filters[0]), "[All]");
        assert_eq!(text_at(areas.filters[1]), "[Last hour]");
        assert_eq!(text_at(areas.filters[2]), "[Today]");
        assert!(text_at(areas.confirm).starts_with(" Enter  Export (4)"));
        assert_eq!(text_at(areas.cancel), " Esc  Cancel");

        assert_eq!(text_at(areas.themes[0]), "[Auto]");
        assert_eq!(text_at(areas.themes[3]), "[Sepia]");
        assert_eq!(text_at(areas.size_down), "[−]");
        assert_eq!(text_at(areas.size_up), "[+]");
        assert_eq!(
            state.hit_test(areas.themes[2].x, areas.themes[2].y),
            SelectClick::Theme("dark")
        );

        // Row 4 is Group(0); its arrow sits at GROUP_ARROW_COL.
        let y = areas.list.y + 4;
        let arrow = buffer[(areas.list.x + GROUP_ARROW_COL, y)]
            .symbol()
            .to_string();
        assert_eq!(arrow, "▸");
        assert_eq!(
            state.hit_test(areas.list.x + GROUP_ARROW_COL, y),
            SelectClick::Fold(4)
        );
        assert_eq!(state.hit_test(areas.list.x + 20, y), SelectClick::Row(4));
        assert_eq!(state.hit_test(0, 0), SelectClick::Outside);
    }

    #[test]
    fn copy_mode_swaps_the_look_row_for_the_content_row_and_starts_with_code() {
        let mut state = ExportSelectState::default();
        state.open_copy(PaneId::Claude, source(), NOW);
        assert_eq!(state.mode, SelectMode::Copy);
        assert_eq!(state.content, CopyContent::Code);
        assert_eq!(state.rows()[3], Row::Content);
        assert!(!state.rows().contains(&Row::Look));
        state.cursor = 3;
        state.toggle_current();
        assert_eq!(state.content, CopyContent::Answers);
        state.cycle_content();
        assert_eq!(state.content, CopyContent::Everything);
        state.cycle_content();
        assert_eq!(state.content, CopyContent::Code);
        state.set_content(CopyContent::Answers);
        assert_eq!(state.content, CopyContent::Answers);
        // Reopening for the reader view brings the look row back.
        state.open(PaneId::Claude, source(), NOW);
        assert_eq!(state.content, CopyContent::Everything);
        assert_eq!(state.rows()[3], Row::Look);
    }

    #[test]
    fn copy_mode_on_screen_lines_has_no_content_row() {
        let lines: Vec<String> = ["❯ ls", "a"].iter().map(|s| s.to_string()).collect();
        let source = ExportSource::terminal(
            &lines,
            &[],
            std::path::Path::new("/"),
            "Terminal",
            "terminal",
            None,
        );
        let mut state = ExportSelectState::default();
        state.open_copy(PaneId::Terminal, source, NOW);
        assert_eq!(state.content, CopyContent::Everything);
        assert_eq!(
            &state.rows()[..3],
            &[Row::Everything, Row::Selection, Row::Filter]
        );
        assert!(!state.rows().contains(&Row::Content));
        state.cycle_content();
        state.set_content(CopyContent::Code);
        assert_eq!(state.content, CopyContent::Everything);
    }

    #[test]
    fn copy_mode_renders_copy_labels_and_clickable_content_options() {
        let mut state = ExportSelectState::default();
        state.open_copy(PaneId::Claude, source(), NOW);
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        let reader = ReaderConfig::default();
        terminal
            .draw(|f| render(f, f.area(), &mut state, &reader))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        let text_at = |r: Rect| -> String {
            (r.x..r.x + r.width)
                .map(|x| buffer[(x, r.y)].symbol().to_string())
                .collect()
        };
        let screen: String = (0..30)
            .map(|y| {
                (0..100)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(screen.contains("Copy: Agent session"));
        assert!(screen.contains("Copy everything"));
        assert!(screen.contains("[Code]  [Answers]  [Everything]"));
        assert!(!screen.contains("Look:"));
        let areas = state.hit_areas.clone();
        assert_eq!(areas.themes[0], Rect::default());
        assert_eq!(
            state.hit_test(areas.confirm.x, areas.confirm.y),
            SelectClick::Confirm
        );
        // Each content option's area sits on its own label.
        for (rect, content) in areas.contents.iter().zip(CopyContent::ALL) {
            assert_eq!(text_at(*rect), format!("[{}]", content.label()));
            assert_eq!(
                state.hit_test(rect.x + 1, rect.y),
                SelectClick::Content(content)
            );
        }
        // A click on the row's own text changes nothing.
        state.click_row(3);
        assert_eq!(state.content, CopyContent::Code);
    }
}
