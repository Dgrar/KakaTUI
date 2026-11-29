use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{app::App, ui::theme};

pub fn render(app: &App, area: Rect, frame: &mut Frame) {
    let line = Line::from(vec![
        Span::styled(
            format!("|    {} ", app.mode.as_str_full()),
            Style::default().fg(theme::get_footed_color(&app.mode)),
        ),
        Span::styled("  (tab)", Style::default().fg(Color::DarkGray)),
    ]);

    frame.render_widget(Paragraph::new(line), area);
}
