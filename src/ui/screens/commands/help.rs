use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph, Wrap},
};

use crate::ui::components::bottom_rect::bottom_rect;

pub fn render_help_window(frame: &mut Frame) {
    let rect = bottom_rect(50, frame.area());

    let block = Block::default()
        .borders(Borders::TOP)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::LightBlue))
        .padding(Padding::horizontal(2));

    frame.render_widget(Clear, rect);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .vertical_margin(1)
        .split(inner);

    let title = Paragraph::new("Help").add_modifier(Modifier::BOLD);
    frame.render_widget(title, layout[0]);

    let description =
        Paragraph::new("KakaTUI understands your codebase and makes you understand it too.")
            .dark_gray()
            .wrap(Wrap { trim: true });
    frame.render_widget(description, layout[1]);

    let cols = Layout::horizontal([
        Constraint::Ratio(1, 3),
        Constraint::Ratio(1, 3),
        Constraint::Ratio(1, 3),
    ])
    .spacing(2)
    .split(layout[2]);

    let shortcuts = [
        ("!", "Activate shell mode"),
        ("/", "Open commands menu"),
        ("Tab", "Switch Build / Plan"),
        ("Enter", "Send prompt / confirm"),
        ("Alt+Enter", "Insert new line"),
        ("Ctrl+End", "Jump to bottom"),
        ("Scroll", "Navigate chat history"),
        ("/models", "Change AI model"),
        ("Esc", "Close popup / exit"),
    ];

    for (col_idx, chunk) in shortcuts.chunks(3).enumerate() {
        let lines: Vec<Line> = chunk
            .iter()
            .map(|(key, desc)| {
                Line::from(vec![
                    Span::styled(
                        format!("{:<10} ", key),
                        Style::default()
                            .fg(Color::LightBlue)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(*desc, Style::default().fg(Color::White)),
                ])
            })
            .collect();

        let col_widget = Paragraph::new(lines).wrap(Wrap { trim: true });
        frame.render_widget(col_widget, cols[col_idx]);
    }

    let footer = Paragraph::new("Esc to close").dark_gray();
    frame.render_widget(footer, layout[3]);
}
