use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap,
    },
};

use crate::{app::App, ui::components::bottom_rect::bottom_rect};

pub fn render_bash_confirm(frame: &mut Frame, app: &App) {
    let Some(command) = &app.asked_command else {
        return;
    };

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
            Constraint::Length(2),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .vertical_margin(1)
        .split(inner);

    let title = Paragraph::new("Confirm command").add_modifier(Modifier::BOLD);
    frame.render_widget(title, layout[0]);

    let description = Paragraph::new("The agent wants to run a command that needs your permission.")
        .dark_gray()
        .wrap(Wrap { trim: true });
    frame.render_widget(description, layout[1]);

    let command_line = Paragraph::new(Line::from(Span::styled(
        command.as_str(),
        Style::default()
            .fg(Color::LightBlue)
            .add_modifier(Modifier::BOLD),
    )))
    .wrap(Wrap { trim: true });
    frame.render_widget(command_line, layout[2]);

    let options = [
        ("Allow", "Run the command"),
        ("Deny", "Do not run it and tell the agent"),
    ];

    let items: Vec<ListItem> = options
        .iter()
        .map(|(name, desc)| {
            ListItem::new(Line::from(vec![
                Span::styled(format!("{:<8}", name), Style::default().bold()),
                Span::styled(*desc, Style::default().dark_gray()),
            ]))
        })
        .collect();

    let list = List::new(items).highlight_symbol("> ").highlight_style(
        Style::default()
            .bg(Color::LightBlue)
            .fg(Color::Black)
            .add_modifier(Modifier::BOLD),
    );
    let mut list_state = ListState::default().with_selected(Some(app.popup_index.min(1)));
    frame.render_stateful_widget(list, layout[3], &mut list_state);

    let footer = Paragraph::new("Enter to select · y/n · Esc to deny").dark_gray();
    frame.render_widget(footer, layout[4]);
}
