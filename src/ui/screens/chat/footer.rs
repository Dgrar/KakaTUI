use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{app::App, ui::theme};

pub fn render(app: &App, area: Rect, frame: &mut Frame) {
    let mut spans = vec![
        Span::styled(
            format!("|    {} ", app.mode.as_str_full()),
            Style::default().fg(theme::get_footed_color(&app.mode)),
        ),
        Span::styled("  (tab)", Style::default().fg(Color::DarkGray)),
    ];

    if app.exit_armed() {
        spans.push(Span::styled(
            "  pulsa Esc/Ctrl+C otra vez para salir",
            Style::default().fg(Color::Yellow),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}
