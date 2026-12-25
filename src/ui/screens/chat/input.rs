use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

use crate::{
    app::{App, Mode},
    ui::components::{
        command_popup::render_command_popup, mention_popup::render_mention_popup,
    },
};

pub fn render(app: &mut App, area: Rect, frame: &mut Frame) {
    let max_visible_lines = 6;
    let total_lines = app.text_area.lines().len();

    let mut block = Block::default()
        .borders(Borders::TOP.union(Borders::BOTTOM))
        .border_type(BorderType::Plain)
        .border_style(Style::default().fg(Color::White));

    if total_lines > max_visible_lines {
        let hidden_lines = total_lines - max_visible_lines;
        block = block.title_bottom(
            Line::from(Span::styled(
                format!(" +{} líneas ", hidden_lines),
                Style::default().fg(Color::DarkGray),
            ))
            .right_aligned(),
        );
    }

    let inner_area = block.inner(area);
    frame.render_widget(block, area);

    let [prompt_area, text_area_rect] =
        Layout::horizontal([Constraint::Length(2), Constraint::Min(1)]).areas(inner_area);

    let prompt_symbol = Paragraph::new(Span::styled(
        match app.mode {
            Mode::Build | Mode::Plan => "> ",
            Mode::Shell => "$  ",
        },
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD),
    ));
    frame.render_widget(prompt_symbol, prompt_area);

    app.text_area.set_block(Block::default());
    frame.render_widget(&app.text_area, text_area_rect);
    render_command_popup(app, area, frame);
    render_mention_popup(app, area, frame);
}
