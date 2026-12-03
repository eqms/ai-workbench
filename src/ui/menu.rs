use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuAction {
    None,
    NewFile,
    NewDirectory,
    RenameFile,
    DuplicateFile,
    CopyFileTo,
    MoveFileTo,
    DeleteFile,
    CopyAbsolutePath,
    CopyRelativePath,
    GoToPath,
    AddToGitignore,
    ExportFile,
    GitPull,
}

/// Number of selectable entries. Kept next to the `action()` mapping and the
/// `items` list in `render` — all three must agree, and a mismatch here silently
/// makes the last entry unreachable.
const ITEM_COUNT: usize = 13;

#[derive(Default)]
pub struct MenuBar {
    pub visible: bool,
    pub selected: usize,
    /// Popup and item rows of the last render, for mouse clicks.
    popup_area: Rect,
    list_area: Rect,
}

/// What a mouse click in the menu hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuClick {
    /// An entry: it is now the selected one, run it.
    Item,
    /// Inside the popup, on no entry.
    Inside,
    Outside,
}

fn contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

impl MenuBar {
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        self.selected = 0;
        self.popup_area = Rect::default();
        self.list_area = Rect::default();
    }

    pub fn next(&mut self) {
        self.selected = (self.selected + 1) % ITEM_COUNT;
    }

    pub fn prev(&mut self) {
        if self.selected == 0 {
            self.selected = ITEM_COUNT - 1;
        } else {
            self.selected -= 1;
        }
    }

    /// Resolve a click at `(x, y)` by the areas of the last render. A click
    /// on an entry selects it; the caller then runs [`Self::action`].
    pub fn click(&mut self, x: u16, y: u16) -> MenuClick {
        if self.popup_area.width == 0 {
            // Not rendered yet.
            return MenuClick::Inside;
        }
        if !contains(self.popup_area, x, y) {
            return MenuClick::Outside;
        }
        if contains(self.list_area, x, y) {
            let index = (y - self.list_area.y) as usize;
            if index < ITEM_COUNT {
                self.selected = index;
                return MenuClick::Item;
            }
        }
        MenuClick::Inside
    }

    pub fn action(&self) -> MenuAction {
        match self.selected {
            0 => MenuAction::NewFile,
            1 => MenuAction::NewDirectory,
            2 => MenuAction::RenameFile,
            3 => MenuAction::DuplicateFile,
            4 => MenuAction::CopyFileTo,
            5 => MenuAction::MoveFileTo,
            6 => MenuAction::DeleteFile,
            7 => MenuAction::CopyAbsolutePath,
            8 => MenuAction::CopyRelativePath,
            9 => MenuAction::GoToPath,
            10 => MenuAction::AddToGitignore,
            11 => MenuAction::ExportFile,
            12 => MenuAction::GitPull,
            _ => MenuAction::None,
        }
    }
}

pub fn render(f: &mut Frame, area: Rect, menu: &mut MenuBar) {
    if !menu.visible {
        return;
    }

    let items = vec![
        ("n", "New File"),
        ("N", "New Directory"),
        ("r", "Rename"),
        ("u", "Duplicate"),
        ("c", "Copy to..."),
        ("m", "Move to..."),
        ("d", "Delete"),
        ("y", "Copy Abs Path"),
        ("Y", "Copy Rel Path"),
        ("g", "Go to Path"),
        ("i", "Add to .gitignore"),
        ("x", "Export Markdown/PDF"),
        ("p", "Git Pull"),
    ];
    debug_assert_eq!(items.len(), ITEM_COUNT, "menu items and ITEM_COUNT drifted");

    // Menu popup in center-top
    let width = 40u16;
    let height = (items.len() + 2) as u16;
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + 2;
    let popup_area = Rect::new(x, y, width, height);

    // Clear background
    f.render_widget(Clear, popup_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" File Menu (Esc to close) ")
        .style(Style::default().bg(Color::DarkGray));

    let inner = block.inner(popup_area);
    f.render_widget(block, popup_area);
    menu.popup_area = popup_area;
    menu.list_area = inner;

    for (i, (key, label)) in items.iter().enumerate() {
        let style = if i == menu.selected {
            Style::default()
                .bg(Color::Blue)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };

        let line = Line::from(vec![
            Span::styled(format!(" [{}] ", key), Style::default().fg(Color::Yellow)),
            Span::styled(*label, style),
        ]);

        let item_area = Rect::new(inner.x, inner.y + i as u16, inner.width, 1);
        f.render_widget(
            Paragraph::new(line).style(Style::default().bg(Color::DarkGray)),
            item_area,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `next`/`prev` wrap over `ITEM_COUNT`, so every index must map to a real
    /// action — an off-by-one here makes the last entry silently unreachable.
    #[test]
    fn every_index_maps_to_an_action() {
        for i in 0..ITEM_COUNT {
            let menu = MenuBar {
                visible: true,
                selected: i,
                ..MenuBar::default()
            };
            assert_ne!(menu.action(), MenuAction::None, "index {i} has no action");
        }
    }

    #[test]
    fn a_click_on_an_entry_selects_it() {
        let mut menu = MenuBar {
            visible: true,
            ..MenuBar::default()
        };
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
        terminal.draw(|f| render(f, f.area(), &mut menu)).unwrap();
        let list = menu.list_area;
        assert_eq!(list.height as usize, ITEM_COUNT);
        assert_eq!(menu.click(list.x + 8, list.y + 6), MenuClick::Item);
        assert_eq!(menu.action(), MenuAction::DeleteFile);
        assert_eq!(menu.click(list.x + 1, list.y + 12), MenuClick::Item);
        assert_eq!(menu.action(), MenuAction::GitPull);
        // The border is inside the popup but no entry.
        assert_eq!(
            menu.click(menu.popup_area.x, menu.popup_area.y),
            MenuClick::Inside
        );
        assert_eq!(menu.click(0, 0), MenuClick::Outside);
        assert_eq!(menu.action(), MenuAction::GitPull);
    }

    #[test]
    fn wrapping_covers_the_full_list() {
        let mut menu = MenuBar {
            visible: true,
            selected: 0,
            ..MenuBar::default()
        };
        menu.prev();
        assert_eq!(menu.selected, ITEM_COUNT - 1);
        assert_eq!(menu.action(), MenuAction::GitPull);
        menu.next();
        assert_eq!(menu.selected, 0);
        assert_eq!(menu.action(), MenuAction::NewFile);
    }
}
