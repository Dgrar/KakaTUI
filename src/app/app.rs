use color_eyre::Result;
use ratatui::{
    crossterm::event::{self, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEventKind},
    style::Style,
};
use tui_textarea::{Key, TextArea};

#[derive(Debug, Default)]
pub enum Status {
    Working,
    #[default]
    Idle,
    Examining,
    CORRECTING,
}
impl Status {
    pub fn as_str_full(&self) -> String {
        match self {
            Self::Examining => "EXAM LOCK · respond to keep building".to_string(),
            Self::Idle => "IDLE · start building now".to_string(),
            Self::Working => "WORKING · your agent is working".to_string(),
            Self::CORRECTING => "CORRECTING · Your exam is being corrected".to_string(),
        }
    }
}

#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub enum Mode {
    #[default]
    Build,
    Plan,
    Shell,
}
impl Mode {
    pub fn as_str_full(&self) -> String {
        match self {
            Self::Build => "BUILD MODE · files can be modified".to_string(),
            Self::Plan => "PLAN MODE · create your ultimate plan".to_string(),
            Self::Shell => "SHELL · execute your command".to_string(),
        }
    }
    pub fn change_to_next(&self) -> Mode {
        match self {
            Self::Build => Mode::Plan,
            Self::Plan => Mode::Build,
            Self::Shell => Mode::Build,
        }
    }
}
#[derive(Debug, Default)]
pub enum MessageType {
    #[default]
    Message,
    Promt,
    CommandResult,
    Warning,
    Error,
}

#[derive(Debug, Default)]
pub struct Message {
    pub content: String,
    pub message_type: MessageType,
}

pub struct SlashCommand {
    pub name: &'static str,
    pub description: &'static str,
}

pub const COMMANDS: &[SlashCommand] = &[
    SlashCommand {
        name: "/models",
        description: "Cambiar el modelo de IA",
    },
    SlashCommand {
        name: "/clear",
        description: "Limpiar el historial del chat",
    },
    SlashCommand {
        name: "/mode",
        description: "Alternar entre Build, Plan y Shell",
    },
    SlashCommand {
        name: "/help",
        description: "Mostrar ayuda y atajos",
    },
];
#[derive(Debug, Default, PartialEq)]
pub enum ActivePopup {
    #[default]
    None,
    Help,
    Models,
    Mode,
}

#[derive(Debug, Default)]
pub struct App<'a> {
    pub messages: Vec<Message>,
    pub scroll_y: u16,
    pub auto_scroll: bool,
    pub max_scroll: u16,
    pub text_area: TextArea<'a>,
    pub status: Status,
    pub mode: Mode,
    pub current_model: String,
    pub command_index: usize,
    pub active_popup: ActivePopup,
    pub popup_index: usize,
}

impl<'a> App<'a> {
    pub fn configure_textarea(&mut self) {
        self.text_area.set_placeholder_text(match self.mode {
            Mode::Build | Mode::Plan => "Write your prompt",
            Mode::Shell => "Write your command",
        });
        self.text_area.set_cursor_line_style(Style::default());
    }

    fn send_message(&mut self) {
        let prompt = self.text_area.lines().join("\n");
        if prompt.trim().is_empty() {
            return;
        }

        self.messages.push(Message {
            content: prompt,
            message_type: MessageType::Promt,
        });

        self.messages.push(Message {
            content: "Agente respondiendo...".to_string(),
            message_type: MessageType::Message,
        });

        self.text_area = TextArea::default();
        self.configure_textarea();
    }

    pub fn get_filtered_commands(&self) -> Vec<&'static SlashCommand> {
        if self.mode == Mode::Shell {
            return vec![];
        }

        let lines = self.text_area.lines();

        if lines.len() == 1 && lines[0].starts_with('/') {
            let query = lines[0].trim();
            COMMANDS
                .iter()
                .filter(|cmd| cmd.name.starts_with(query))
                .collect()
        } else {
            vec![]
        }
    }

    pub fn execute_command(&mut self, command: &SlashCommand) {
        match command.name {
            "/models" => self.active_popup = ActivePopup::Models,
            "/help" => self.active_popup = ActivePopup::Help,
            "/mode" => self.active_popup = ActivePopup::Mode,
            "/clear" => {
                self.messages.clear();
            }
            _ => {}
        }
    }

    pub fn handle_events(&mut self) -> Result<EventResult> {
        match event::read()? {
            event::Event::Key(key) => {
                if key.kind != KeyEventKind::Press {
                    return Ok(EventResult::Continue);
                }

                let filtered = self.get_filtered_commands();

                if !filtered.is_empty() {
                    match (key.modifiers, key.code) {
                        (KeyModifiers::NONE, KeyCode::Esc) => {
                            self.text_area = TextArea::default();
                            self.configure_textarea();
                            self.command_index = 0;
                            return Ok(EventResult::Continue);
                        }
                        (KeyModifiers::NONE, KeyCode::Up) => {
                            self.command_index = self.command_index.saturating_sub(1);
                            return Ok(EventResult::Continue);
                        }
                        (KeyModifiers::NONE, KeyCode::Down) => {
                            if self.command_index + 1 < filtered.len() {
                                self.command_index += 1;
                            }
                            return Ok(EventResult::Continue);
                        }
                        (KeyModifiers::NONE, KeyCode::Tab)
                        | (KeyModifiers::NONE, KeyCode::Enter) => {
                            if let Some(&selected) = filtered.get(self.command_index) {
                                if self.text_area.lines()[0].trim() != selected.name {
                                    self.text_area = TextArea::default();
                                    self.configure_textarea();
                                    self.text_area.insert_str(selected.name);
                                } else {
                                    self.text_area = TextArea::default();
                                    self.configure_textarea();
                                    self.execute_command(selected);
                                    self.command_index = 0;
                                }
                            }
                            return Ok(EventResult::Continue);
                        }
                        _ => {
                            self.command_index = 0;
                        }
                    }
                } else {
                    if self.active_popup != ActivePopup::None {
                        return self.handle_command_events(key);
                    }
                }

                match (key.modifiers, key.code) {
                    (KeyModifiers::NONE, KeyCode::Esc) => {
                        if self.active_popup == ActivePopup::None {
                            return Ok(EventResult::Cancell);
                        } else {
                            self.active_popup = ActivePopup::None;
                        }
                    }
                    (_, KeyCode::Tab) => {
                        self.mode = self.mode.change_to_next();
                        self.configure_textarea();
                    }
                    (KeyModifiers::CONTROL, KeyCode::End) => {
                        self.scroll_y = self.max_scroll;
                        self.auto_scroll = true;
                    }
                    (KeyModifiers::NONE, KeyCode::Enter) => match self.mode {
                        Mode::Build | Mode::Plan => self.send_message(),
                        Mode::Shell => {
                            self.send_message();
                            self.mode = self.mode.change_to_next();
                        }
                    },
                    (KeyModifiers::SHIFT, KeyCode::Enter) | (KeyModifiers::ALT, KeyCode::Enter) => {
                        self.text_area.insert_newline();
                    }
                    (KeyModifiers::SHIFT, KeyCode::Char('!'))
                        if self.text_area.lines()[0].trim().is_empty() =>
                    {
                        self.mode = Mode::Shell;
                        self.configure_textarea();
                    }
                    (KeyModifiers::NONE, KeyCode::Up) => {
                        self.popup_index = self.popup_index.saturating_sub(1)
                    }
                    (KeyModifiers::NONE, KeyCode::Down) => self.popup_index += 1,
                    _ => {
                        self.text_area.input(key);
                    }
                }
            }
            event::Event::Mouse(m) => match m.kind {
                MouseEventKind::ScrollUp => {
                    self.auto_scroll = false;
                    self.scroll_y = self.scroll_y.saturating_sub(3);
                }
                MouseEventKind::ScrollDown => {
                    self.scroll_y = (self.scroll_y + 3).min(self.max_scroll);
                    if self.scroll_y == self.max_scroll {
                        self.auto_scroll = true;
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Ok(EventResult::Continue)
    }
    fn handle_command_events(&mut self, key: KeyEvent) -> Result<EventResult> {
        match self.active_popup {
            ActivePopup::Mode => {
                match (key.modifiers, key.code) {
                    (KeyModifiers::NONE, KeyCode::Esc) => {
                        self.active_popup = ActivePopup::None;
                    }
                    (KeyModifiers::NONE, KeyCode::Up) => {
                        self.popup_index = self.popup_index.saturating_sub(1);
                    }
                    (KeyModifiers::NONE, KeyCode::Down) => {
                        if self.popup_index < 2 {
                            self.popup_index += 1;
                        }
                    }
                    (KeyModifiers::NONE, KeyCode::Enter) => {
                        self.mode = match self.popup_index {
                            0 => Mode::Build,
                            1 => Mode::Plan,
                            2 => Mode::Shell,
                            _ => self.mode,
                        };

                        self.configure_textarea();

                        self.active_popup = ActivePopup::None;
                    }
                    _ => {}
                }
                return Ok(EventResult::Continue);
            }
            ActivePopup::Models => match (key.modifiers, key.code) {
                (KeyModifiers::NONE, KeyCode::Esc) => {
                    self.active_popup = ActivePopup::None;
                }
                (KeyModifiers::NONE, KeyCode::Up) => {
                    self.popup_index = self.popup_index.saturating_sub(1);
                }
                (KeyModifiers::NONE, KeyCode::Down) => {
                    if self.popup_index < MODELS.len() - 1 {
                        self.popup_index += 1;
                    }
                }
                (KeyModifiers::NONE, KeyCode::Enter) => {
                    self.current_model = match MODELS.get(self.popup_index) {
                        Some(model) => model.to_string(),
                        None => self.current_model.clone(),
                    };

                    self.configure_textarea();

                    self.active_popup = ActivePopup::None;
                }
                _ => {}
            },
            _ => {}
        }
        Ok(EventResult::Continue)
    }
}

pub enum EventResult {
    Cancell,
    Continue,
}

pub const MODELS: [&str; 4] = [
    "Claude Fable 5.2",
    "ChatGPT 6 Astra",
    "Gemini 4 Neon",
    "Meta Muse Wonder",
];
