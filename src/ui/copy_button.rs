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
    let x = (area.x + area.width).checked_sub(2 + width)?;
    // Corner, title, and at least two border cells before the label.
    let title_end = area.x + 1 + title_width;
    if x < title_end + 2 {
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

/// Width of a title string in cells (titles are plain text).
pub fn title_width(title: &str) -> u16 {
    title.chars().count() as u16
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
    fn disappears_when_the_title_would_touch_it() {
        // 1 corner + 30 title + 2 gap + 6 label + 1 border + 1 corner = 41.
        assert!(rect(Rect::new(0, 0, 41, 10), 30).is_some());
        assert!(rect(Rect::new(0, 0, 40, 10), 30).is_none());
        assert!(rect(Rect::new(0, 0, 5, 10), 0).is_none());
        assert!(rect(Rect::new(0, 0, 40, 2), 0).is_none());
        assert!(rect(Rect::default(), 0).is_none());
    }
}
