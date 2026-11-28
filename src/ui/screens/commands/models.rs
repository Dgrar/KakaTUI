use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap,
    },
};

use crate::{
    app::app::{App, MODELS},
    ui::components::bottom_rect::bottom_rect,
};

pub fn render_models_window(frame: &mut Frame, app: &mut App) {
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

    let title = Paragraph::new("Models").add_modifier(Modifier::BOLD);
    frame.render_widget(title, layout[0]);

    let description = Paragraph::new("Choose what model do you want to use.")
        .dark_gray()
        .wrap(Wrap { trim: true });
    frame.render_widget(description, layout[1]);

    let items: Vec<ListItem> = MODELS
        .iter()
        .map(|name| {
            ListItem::new(Line::from(vec![Span::styled(
                format!("{:<8}", name),
                Style::default().bold(),
            )]))
        })
        .collect();

    let list = List::new(items).highlight_symbol("> ").highlight_style(
        Style::default()
            .bg(Color::LightBlue)
            .fg(Color::Black)
            .add_modifier(Modifier::BOLD),
    );
    app.popup_index = app.popup_index.min(3);
    let mut list_state = ListState::default().with_selected(Some(app.popup_index));
    frame.render_stateful_widget(list, layout[2], &mut list_state);

    let footer = Paragraph::new("Esc to close").dark_gray();
    frame.render_widget(footer, layout[3]);
}
