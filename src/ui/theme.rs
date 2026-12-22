use ratatui::style::{Color, Modifier, Style};

use crate::app::{MessageType, Mode};

pub fn get_footed_color(mode: &Mode) -> Color {
    match mode {
        Mode::Build => Color::LightYellow,
        Mode::Plan => Color::Blue,
        Mode::Shell => Color::LightMagenta,
    }
}

pub fn get_message_style(message_type: &MessageType) -> Style {
    match message_type {
        MessageType::Message => Style::default().fg(Color::White),
        MessageType::Prompt => Style::default().bg(Color::Rgb(50, 50, 50)).fg(Color::White),
        MessageType::Warning => Style::default().fg(Color::Yellow),
        MessageType::Error => Style::default().fg(Color::Red),
        MessageType::CommandResult => Style::default().fg(Color::DarkGray),
        MessageType::ToolCall => Style::default().fg(Color::Cyan),
        MessageType::ToolResult => Style::default().fg(Color::DarkGray),
        MessageType::Reasoning => Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::ITALIC),
    }
}

pub fn get_grade_color(grade: f32) -> Color {
    if grade < 5.0 {
        Color::Rgb(200, 10, 10)
    } else {
        Color::Rgb(10, 240, 10)
    }
}
