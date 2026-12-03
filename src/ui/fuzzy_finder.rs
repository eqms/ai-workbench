use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
    Frame,
};
use std::path::{Path, PathBuf};

pub struct FuzzyFinder {
    pub visible: bool,
    pub query: String,
    pub all_files: Vec<PathBuf>,
    pub filtered: Vec<PathBuf>,
    pub list_state: ListState,
    pub base_dir: PathBuf,
    /// Popup and result rows of the last render, for mouse clicks.
    popup_area: Rect,
    list_area: Rect,
}

/// What a mouse click in the finder hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinderClick {
    /// The already selected result was clicked again: open it.
    Open,
    /// A result was selected, or the click hit nothing clickable.
    Inside,
    Outside,
}

fn contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

impl Default for FuzzyFinder {
    fn default() -> Self {
        Self {
            visible: false,
            query: String::new(),
            all_files: Vec::new(),
            filtered: Vec::new(),
            list_state: ListState::default(),
            base_dir: PathBuf::new(),
            popup_area: Rect::default(),
            list_area: Rect::default(),
        }
    }
}

impl FuzzyFinder {
    pub fn open(&mut self, base_dir: &Path) {
        self.visible = true;
        self.query.clear();
        self.base_dir = base_dir.to_path_buf();
        self.all_files = collect_files(base_dir, 5); // Max depth 5
        self.filtered = self.all_files.clone();
        self.list_state.select(Some(0));
        self.popup_area = Rect::default();
        self.list_area = Rect::default();
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.query.clear();
        self.all_files.clear();
        self.filtered.clear();
    }

    pub fn push_char(&mut self, c: char) {
        self.query.push(c);
        self.update_filter();
    }

    pub fn pop_char(&mut self) {
        self.query.pop();
        self.update_filter();
    }

    fn update_filter(&mut self) {
        if self.query.is_empty() {
            self.filtered = self.all_files.clone();
        } else {
            let query_lower = self.query.to_lowercase();
            self.filtered = self
                .all_files
                .iter()
                .filter(|p| {
                    let name = p.to_string_lossy().to_lowercase();
                    fuzzy_match(&name, &query_lower)
                })
                .cloned()
                .collect();
        }

        // Reset selection
        if !self.filtered.is_empty() {
            self.list_state.select(Some(0));
        } else {
            self.list_state.select(None);
        }
    }

    pub fn next(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let i = self.list_state.selected().unwrap_or(0);
        let next = if i >= self.filtered.len() - 1 {
            0
        } else {
            i + 1
        };
        self.list_state.select(Some(next));
    }

    pub fn prev(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let i = self.list_state.selected().unwrap_or(0);
        let prev = if i == 0 {
            self.filtered.len() - 1
        } else {
            i - 1
        };
        self.list_state.select(Some(prev));
    }

    /// Resolve a click at `(x, y)` by the areas of the last render: a click on
    /// a result selects it, a second click on the selected result opens it.
    pub fn click(&mut self, x: u16, y: u16) -> FinderClick {
        if self.popup_area.width == 0 {
            // Not rendered yet.
            return FinderClick::Inside;
        }
        if !contains(self.popup_area, x, y) {
            return FinderClick::Outside;
        }
        if contains(self.list_area, x, y) {
            let index = self.list_state.offset() + (y - self.list_area.y) as usize;
            if index < self.filtered.len() {
                if self.list_state.selected() == Some(index) {
                    return FinderClick::Open;
                }
                self.list_state.select(Some(index));
            }
        }
        FinderClick::Inside
    }

    /// Move the selection by `delta` results without wrapping (mouse wheel).
    pub fn scroll(&mut self, delta: isize) {
        if self.filtered.is_empty() {
            return;
        }
        let last = self.filtered.len() - 1;
        let current = self.list_state.selected().unwrap_or(0) as isize;
        self.list_state
            .select(Some((current + delta).clamp(0, last as isize) as usize));
    }

    pub fn selected(&self) -> Option<PathBuf> {
        self.list_state
            .selected()
            .and_then(|i| self.filtered.get(i).cloned())
    }
}

// Simple fuzzy matching: all query chars must appear in order
fn fuzzy_match(text: &str, query: &str) -> bool {
    let mut text_chars = text.chars().peekable();
    for qc in query.chars() {
        loop {
            match text_chars.next() {
                Some(tc) if tc == qc => break,
                Some(_) => continue,
                None => return false,
            }
        }
    }
    true
}

fn collect_files(dir: &Path, max_depth: usize) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files_recursive(dir, dir, max_depth, 0, &mut files);
    files.sort();
    files
}

fn collect_files_recursive(
    base: &Path,
    dir: &Path,
    max_depth: usize,
    depth: usize,
    files: &mut Vec<PathBuf>,
) {
    if depth > max_depth {
        return;
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        // Skip hidden files and common ignore patterns
        if name.starts_with('.')
            || name == "node_modules"
            || name == "target"
            || name == "__pycache__"
        {
            continue;
        }

        if path.is_file() {
            // Store relative path
            if let Ok(rel) = path.strip_prefix(base) {
                files.push(rel.to_path_buf());
            }
        } else if path.is_dir() {
            collect_files_recursive(base, &path, max_depth, depth + 1, files);
        }
    }
}

pub fn render(f: &mut Frame, area: Rect, finder: &mut FuzzyFinder) {
    if !finder.visible {
        return;
    }

    // Modal size
    let width = (area.width * 70 / 100).min(80);
    let height = (area.height * 70 / 100).min(30);
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    let popup_area = Rect::new(x, y, width, height);

    f.render_widget(Clear, popup_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Fuzzy Find (Ctrl+P) ")
        .style(Style::default().bg(Color::Black).fg(Color::White));

    let inner = block.inner(popup_area);
    f.render_widget(block, popup_area);

    // Input line
    let input_area = Rect::new(inner.x, inner.y, inner.width, 1);
    let input_line = Line::from(vec![
        Span::styled("> ", Style::default().fg(Color::Cyan)),
        Span::styled(&finder.query, Style::default().fg(Color::Yellow)),
        Span::styled(
            "_",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::SLOW_BLINK),
        ),
    ]);
    f.render_widget(Paragraph::new(input_line), input_area);

    // Results count
    let count_area = Rect::new(inner.x, inner.y + 1, inner.width, 1);
    let count_text = format!("{}/{} files", finder.filtered.len(), finder.all_files.len());
    f.render_widget(
        Paragraph::new(count_text).style(Style::default().fg(Color::DarkGray)),
        count_area,
    );

    // File list
    let list_area = Rect::new(
        inner.x,
        inner.y + 2,
        inner.width,
        inner.height.saturating_sub(2),
    );

    finder.popup_area = popup_area;
    finder.list_area = list_area;

    // All results, not just the first screenful: the list scrolls with the
    // selection. Cutting it off left every result below the fold selectable
    // but invisible.
    let items: Vec<ListItem> = finder
        .filtered
        .iter()
        .map(|p| {
            let display = p.to_string_lossy().to_string();
            ListItem::new(display)
        })
        .collect();

    let list = List::new(items)
        .highlight_style(
            Style::default()
                .bg(Color::Blue)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    f.render_stateful_widget(list, list_area, &mut finder.list_state);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finder_with(count: usize) -> FuzzyFinder {
        let mut finder = FuzzyFinder {
            visible: true,
            ..FuzzyFinder::default()
        };
        finder.all_files = (0..count)
            .map(|i| PathBuf::from(format!("file{i:03}.rs")))
            .collect();
        finder.filtered = finder.all_files.clone();
        finder.list_state.select(Some(0));
        finder
    }

    fn draw(finder: &mut FuzzyFinder) {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
        terminal.draw(|f| render(f, f.area(), finder)).unwrap();
    }

    #[test]
    fn a_click_selects_and_a_second_click_opens() {
        let mut finder = finder_with(5);
        draw(&mut finder);
        let list = finder.list_area;
        assert_eq!(finder.click(list.x + 4, list.y + 3), FinderClick::Inside);
        assert_eq!(finder.selected(), Some(PathBuf::from("file003.rs")));
        assert_eq!(finder.click(list.x + 4, list.y + 3), FinderClick::Open);
        // Below the last result: nothing changes.
        assert_eq!(finder.click(list.x + 4, list.y + 8), FinderClick::Inside);
        assert_eq!(finder.selected(), Some(PathBuf::from("file003.rs")));
        assert_eq!(finder.click(0, 0), FinderClick::Outside);
    }

    #[test]
    fn a_click_in_a_scrolled_list_hits_the_row_shown_there() {
        let mut finder = finder_with(100);
        finder.scroll(60);
        draw(&mut finder);
        let offset = finder.list_state.offset();
        assert!(offset > 0, "the list must have scrolled to the selection");
        let list = finder.list_area;
        finder.click(list.x + 4, list.y);
        assert_eq!(
            finder.selected(),
            Some(PathBuf::from(format!("file{offset:03}.rs")))
        );
        finder.scroll(-1000);
        assert_eq!(finder.selected(), Some(PathBuf::from("file000.rs")));
        finder.scroll(1000);
        assert_eq!(finder.selected(), Some(PathBuf::from("file099.rs")));
    }
}
