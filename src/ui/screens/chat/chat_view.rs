use std::time::{SystemTime, UNIX_EPOCH};

use ratatui::{
    Frame,
    layout::Rect,
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Padding, Paragraph},
};

use crate::{
    app::{App, MessageType, status::Status},
    ui::theme::{get_footed_color, get_message_style},
};

const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub fn render(app: &mut App, area: Rect, frame: &mut Frame) {
    let content_width = (area.width.saturating_sub(4) as usize).max(1);
    let thinking_shown = app.thinking_shown;
    let spinner = (app.status == Status::Working).then(|| get_thinking_frame(app));

    sync_caches(app, content_width);

    let mut total_lines = 0usize;
    for (message, cache) in app.messages.iter().zip(app.wrapped_messages.iter()) {
        if !is_visible(thinking_shown, message.message_type) {
            continue;
        }
        total_lines += cache.line_count() + 1;
    }
    if spinner.is_some() {
        total_lines += 1;
    }

    let max_scroll = total_lines.saturating_sub(area.height as usize);
    app.max_scroll = max_scroll.min(u16::MAX as usize) as u16;

    if app.auto_scroll {
        app.scroll_y = app.max_scroll;
    } else {
        app.scroll_y = app.scroll_y.min(app.max_scroll);
    }

    let view_start = app.scroll_y as usize;
    let view_end = view_start + area.height as usize;
    let mut lines = Vec::with_capacity(area.height as usize);
    let mut flat: usize = 0;

    'messages: for (message, cache) in app.messages.iter().zip(app.wrapped_messages.iter()) {
        if !is_visible(thinking_shown, message.message_type) {
            continue;
        }
        let style = get_message_style(&message.message_type);
        let committed = cache.committed_lines();
        let tail = cache.tail_lines();

        for local in 0..committed.len() + tail.len() {
            if flat >= view_end {
                break 'messages;
            }

            if flat >= view_start {
                let raw = if local < committed.len() {
                    &committed[local]
                } else {
                    &tail[local - committed.len()]
                };
                let padded = format!("{raw:<width$}", width = content_width);
                let prefix = match (message.message_type, local) {
                    (MessageType::Reasoning, 0) => "~ ",
                    (_, 0) => "> ",
                    _ => "  ",
                };

                lines.push(
                    Line::from(vec![
                        Span::styled(prefix, Style::default().dark_gray()),
                        Span::raw(padded),
                    ])
                    .style(style),
                );
            }

            flat += 1;
        }

        if flat >= view_end {
            break;
        }

        if flat >= view_start {
            lines.push(Line::default());
        }
        flat += 1;
    }

    if let Some(spinner) = spinner
        && flat < view_end
        && flat >= view_start
    {
        lines.push(spinner);
    }

    let paragraph = Paragraph::new(lines).block(Block::default().padding(Padding::right(2)));
    frame.render_widget(paragraph, area);
}

fn is_visible(thinking_shown: bool, message_type: MessageType) -> bool {
    thinking_shown || message_type != MessageType::Reasoning
}

fn sync_caches(app: &mut App, width: usize) {
    app.wrapped_messages.truncate(app.messages.len());
    app.wrapped_messages
        .resize_with(app.messages.len(), Default::default);

    for (message, cache) in app.messages.iter().zip(app.wrapped_messages.iter_mut()) {
        cache.sync(&message.content, width);
    }
}

fn get_thinking_frame(app: &App) -> Line<'static> {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    let current_frame = SPINNER_FRAMES[(ms / 80) as usize % SPINNER_FRAMES.len()];

    Line::from(format!("{current_frame} Pensando"))
        .style(Style::default().fg(get_footed_color(&app.mode)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{MessageType, message::Message};
    use ratatui::{Terminal, backend::TestBackend};

    fn app_with_messages(count: usize) -> App {
        let mut app = App::default();
        for i in 0..count {
            app.messages.push(Message {
                content: format!("linea-{i}"),
                message_type: MessageType::Message,
            });
        }
        app
    }

    #[test]
    fn scroll_changes_rendered_lines() {
        let mut app = app_with_messages(30);
        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();

        terminal
            .draw(|frame| render(&mut app, frame.area(), frame))
            .unwrap();
        let bottom = terminal.backend().buffer().clone();
        assert!(app.max_scroll > 0, "max_scroll={}", app.max_scroll);
        assert_eq!(app.scroll_y, app.max_scroll);

        app.auto_scroll = false;
        app.scroll_y = 0;
        terminal
            .draw(|frame| render(&mut app, frame.area(), frame))
            .unwrap();
        let top = terminal.backend().buffer().clone();
        assert_ne!(bottom, top, "el buffer no cambio al hacer scroll");
    }

    #[test]
    fn hides_reasoning_without_breaking_scroll() {
        let mut app = App::default();
        app.messages.push(Message {
            content: "SECRETO".to_string(),
            message_type: MessageType::Reasoning,
        });
        app.messages.push(Message {
            content: "VISIBLE".to_string(),
            message_type: MessageType::Message,
        });
        app.thinking_shown = false;

        let mut terminal = Terminal::new(TestBackend::new(40, 2)).unwrap();
        terminal
            .draw(|frame| render(&mut app, frame.area(), frame))
            .unwrap();

        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(!text.contains("SECRETO"), "text={text:?}");
        assert!(text.contains("VISIBLE"), "text={text:?}");
        assert_eq!(app.max_scroll, 0);
    }

    #[test]
    fn growing_reasoning_keeps_scroll_position() {
        let mut app = app_with_messages(20);
        app.messages.push(Message {
            content: "razonando ".repeat(50),
            message_type: MessageType::Reasoning,
        });
        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();

        terminal
            .draw(|frame| render(&mut app, frame.area(), frame))
            .unwrap();
        app.auto_scroll = false;
        app.scroll_y = 5;

        app.messages
            .last_mut()
            .unwrap()
            .content
            .push_str(&"mas ".repeat(100));
        terminal
            .draw(|frame| render(&mut app, frame.area(), frame))
            .unwrap();

        assert_eq!(app.scroll_y, 5);
    }
}
