use ratatui::style::{Color, Style};

use crate::app::app::{MessageType, Mode};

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
        MessageType::Promt => Style::default().bg(Color::Rgb(50, 50, 50)).fg(Color::White),
        MessageType::Warning => Style::default().fg(Color::Yellow),
        MessageType::Error => Style::default().fg(Color::Red),
        MessageType::CommandResult => Style::default().fg(Color::DarkGray),
    }
}
