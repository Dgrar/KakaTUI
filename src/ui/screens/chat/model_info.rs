use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::app::App;

pub fn render(app: &App, area: Rect, frame: &mut Frame) {
    let line = Line::from(Span::styled(
        format!("|   Using {} · /models", app.current_model),
        Style::default().fg(Color::DarkGray),
    ));

    frame.render_widget(Paragraph::new(line), area);
}
