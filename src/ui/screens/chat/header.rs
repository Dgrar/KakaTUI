use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::app::App;

pub fn render(app: &App, area: Rect, frame: &mut Frame) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(10), Constraint::Min(1)])
        .spacing(2)
        .split(area);

    let mascot = vec![
        Line::from(vec![
            Span::raw("  "),
            Span::styled("▗▄█", Style::default().fg(Color::Yellow)),
        ]),
        Line::from(vec![
            Span::styled(" ▗▄██", Style::default().fg(Color::White)),
            Span::styled(
                "▸",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  ·"),
        ]),
        Line::from(vec![
            Span::raw("  "),
            Span::styled("▀ ▀", Style::default().fg(Color::DarkGray)),
        ]),
    ];

    let info = vec![
        Line::from(vec![
            Span::styled("KakaTUI", Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(" v0.1.0", Style::default().fg(Color::DarkGray)),
        ]),
        Line::from(Span::styled(
            format!(
                "~/{} · main",
                app.current_dir
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap()
            ),
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(Span::styled(
            app.status.as_str_full(),
            Style::default().fg(Color::DarkGray),
        )),
    ];

    frame.render_widget(Paragraph::new(mascot), cols[0]);
    frame.render_widget(Paragraph::new(info), cols[1]);
}
