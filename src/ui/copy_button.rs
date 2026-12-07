//! The `Copy` button in the top border of the Terminal, AI and preview panes.
//!
//! It sits right-aligned in the border line (`──── Copy ─┐`) and opens the
//! pane's copy dialog. The render functions of the panes return the area they
//! drew it in; `App::draw` keeps those areas, so the mouse handler tests a
//! click against exactly what is on screen — not against a layout recomputed
//! after a resize.

use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::Span,
    Frame,
};

pub const LABEL: &str = " Copy ";

/// Where the button goes in a pane at `area` whose left title is
/// `title_width` cells wide, or `None` when the pane is too small to show
/// both with some border in between.
pub fn rect(area: Rect, title_width: u16) -> Option<Rect> {
    let width = LABEL.chars().count() as u16;
    if area.height < 3 {
        return None;
    }
    // Corner + one border cell to the right of the label.
    let x = area.x.saturating_add(area.width).checked_sub(2 + width)?;
    // Corner, title, and at least two border cells before the label.
    let title_end = area.x.saturating_add(1).saturating_add(title_width);
    if x < title_end.saturating_add(2) {
        return None;
    }
    Some(Rect::new(x, area.y, width, 1))
}

/// Draw the button at `rect` (from [`rect`]). Highlighted in the focused pane,
/// dimmed elsewhere.
pub fn render(frame: &mut Frame, rect: Rect, focused: bool) {
    let style = if focused {
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    frame.render_widget(Span::styled(LABEL, style), rect);
}

/// Width of a title string in terminal cells, as the border draws it: a
/// wide character (CJK, most emoji) takes two cells, a combining mark none.
/// Counting characters instead let the button cover the end of a preview
/// title with such a file name.
pub fn title_width(title: &str) -> u16 {
    u16::try_from(Span::raw(title).width()).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sits_right_aligned_inside_the_corner() {
        let r = rect(Rect::new(10, 5, 40, 10), 10).unwrap();
        assert_eq!(r, Rect::new(10 + 40 - 2 - 6, 5, 6, 1));
    }

    #[test]
    fn title_width_counts_cells_not_characters() {
        assert_eq!(title_width(" main.rs "), 9);
        // Two CJK characters and an emoji: three characters, six cells.
        assert_eq!(title_width("日本🦀"), 6);
        // e + combining acute accent: two characters, one cell.
        assert_eq!(title_width("e\u{301}"), 1);
    }

    #[test]
    fn a_wide_title_keeps_its_last_cell_visible() {
        use ratatui::{backend::TestBackend, widgets::Block, Terminal};
        let title = " 設定ファイル_日本語.rs [Rust] ";
        let width = title_width(title);
        // Just wide enough for title, gap and button.
        let area = Rect::new(0, 0, 1 + width + 2 + 6 + 2, 5);
        let mut terminal = Terminal::new(TestBackend::new(area.width, area.height)).unwrap();
        terminal
            .draw(|f| {
                f.render_widget(Block::bordered().title(title), area);
                let r = rect(area, width).expect("button fits");
                render(f, r, true);
            })
            .unwrap();
        let top: String = (0..area.width)
            .map(|x| terminal.backend().buffer()[(x, 0)].symbol().to_string())
            .collect();
        assert!(top.contains("[Rust]"), "title cut: {top}");
        assert!(top.contains(" Copy "), "button missing: {top}");
        // One cell narrower and the button has to give way.
        assert!(rect(Rect::new(0, 0, area.width - 1, 5), width).is_none());
    }

    #[test]
    fn disappears_when_the_title_would_touch_it() {
        // 1 corner + 30 title + 2 gap + 6 label + 1 border + 1 corner = 41.
        assert!(rect(Rect::new(0, 0, 41, 10), 30).is_some());
        assert!(rect(Rect::new(0, 0, 40, 10), 30).is_none());
        assert!(rect(Rect::new(0, 0, 5, 10), 0).is_none());
        assert!(rect(Rect::new(0, 0, 40, 2), 0).is_none());
        assert!(rect(Rect::default(), 0).is_none());
    }
}
