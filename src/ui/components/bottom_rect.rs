use ratatui::layout::{Constraint, Layout, Rect};

pub fn bottom_rect(height: u16, r: Rect) -> Rect {
    Layout::default()
        .direction(ratatui::layout::Direction::Vertical)
        .constraints([Constraint::Fill(1), Constraint::Percentage(height)])
        .split(r)[1]
}
