use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem},
};

use crate::{app::App, ui::theme};

pub fn render_command_popup(app: &App, input_area: Rect, frame: &mut Frame) {
    let filtered = app.get_filtered_commands();

    if filtered.is_empty() {
        return;
    }

    let popup_height = (filtered.len().min(6) + 2) as u16;

    let popup_area = Rect {
        x: input_area.x,
        y: input_area.y.saturating_sub(popup_height),
        width: input_area.width.min(60), // Ancho máximo de 60 columnas
        height: popup_height,
    };

    frame.render_widget(Clear, popup_area);

    let items: Vec<ListItem> = filtered
        .iter()
        .enumerate()
        .map(|(i, cmd)| {
            let is_selected = i == app.command_index;
            let style = if is_selected {
                Style::default()
                    .bg(theme::get_footed_color(&app.mode))
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            let content = Line::from(vec![
                Span::styled(format!(" {:<10} ", cmd.name), style),
                Span::styled(
                    cmd.description,
                    if is_selected {
                        style
                    } else {
                        Style::default().fg(Color::DarkGray)
                    },
                ),
            ]);

            ListItem::new(content).style(style)
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title(" Comandos ")
            .border_style(Style::default().fg(theme::get_footed_color(&app.mode))),
    );

    frame.render_widget(list, popup_area);
}
