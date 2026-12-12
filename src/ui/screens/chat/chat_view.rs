use std::time::{SystemTime, UNIX_EPOCH};

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    symbols::line,
    text::{Line, Span},
    widgets::{Block, Padding, Paragraph},
};

use crate::{
    app::{App, status::Status},
    ui::theme::{get_footed_color, get_message_style},
};

const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub fn render(app: &mut App, area: Rect, frame: &mut Frame) {
    let content_width = (area.width.saturating_sub(4) as usize).max(1);

    let mut lines: Vec<Line<'_>> = app
        .messages
        .iter()
        .flat_map(|message| {
            let style = get_message_style(&message.message_type);

            let mut message_lines: Vec<Line<'_>> = textwrap::wrap(&message.content, content_width)
                .into_iter()
                .enumerate()
                .map(|(index, wrapped_line)| {
                    let padded = format!("{:<width$}", wrapped_line, width = content_width);
                    let prefix = if index == 0 { "> " } else { "  " };
                    Line::from(vec![
                        Span::styled(prefix, Style::default().dark_gray()),
                        Span::raw(padded),
                    ])
                    .style(style)
                })
                .collect();

            message_lines.push(Line::default());
            message_lines
        })
        .collect();
    if app.status == Status::Working {
        lines.push(get_thinking_frame(app));
    }

    let paragraph = Paragraph::new(lines).block(Block::default().padding(Padding::right(2)));

    let total_lines = paragraph.line_count(area.width) as u16;
    app.max_scroll = total_lines.saturating_sub(area.height);

    if app.auto_scroll {
        app.scroll_y = app.max_scroll;
    } else {
        app.scroll_y = app.scroll_y.min(app.max_scroll);
    }

    frame.render_widget(paragraph.scroll((app.scroll_y, 0)), area);
}

fn get_thinking_frame<'a>(app: &mut App) -> Line<'a> {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let current_frame = SPINNER_FRAMES[(ms / 80) as usize % SPINNER_FRAMES.len()];

    Line::from(format!("{current_frame} Pensando"))
        .style(Style::default().fg(get_footed_color(&app.mode)))
}
