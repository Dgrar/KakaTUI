use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem},
};

use crate::{
    app::{ActivePopup, App},
    ui::theme,
};

const MAX_VISIBLE: usize = 6;

pub fn render_mention_popup(app: &App, input_area: Rect, frame: &mut Frame) {
    if app.active_popup != ActivePopup::None || !app.get_filtered_commands().is_empty() {
        return;
    }

    let Some(mention) = &app.mention else {
        return;
    };
    if mention.entries.is_empty() {
        return;
    }

    let start = (mention.index / MAX_VISIBLE) * MAX_VISIBLE;
    let end = (start + MAX_VISIBLE).min(mention.entries.len());
    let visible = &mention.entries[start..end];
    let popup_height = (visible.len() + 2) as u16;

    let popup_area = Rect {
        x: input_area.x,
        y: input_area.y.saturating_sub(popup_height),
        width: input_area.width.min(60),
        height: popup_height,
    };

    frame.render_widget(Clear, popup_area);

    let items: Vec<ListItem> = visible
        .iter()
        .enumerate()
        .map(|(offset, entry)| {
            let index = start + offset;
            let is_selected = index == mention.index;
            let style = if is_selected {
                Style::default()
                    .bg(theme::get_footed_color(&app.mode))
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD)
            } else if entry.is_dir {
                Style::default().fg(theme::get_footed_color(&app.mode))
            } else {
                Style::default().fg(Color::White)
            };

            let label = if entry.is_dir {
                format!(" {}/ ", entry.path)
            } else {
                format!(" {} ", entry.path)
            };

            ListItem::new(Line::from(Span::styled(label, style))).style(style)
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title(format!(" @{} ", mention.query))
            .border_style(Style::default().fg(theme::get_footed_color(&app.mode))),
    );

    frame.render_widget(list, popup_area);
}
