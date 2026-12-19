use std::{
    env,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use color_eyre::eyre::Result;
use ratatui::style::Style;
use tokio::sync::{mpsc::UnboundedSender, oneshot::Sender};
use tui_textarea::TextArea;

use crate::agent::worker::AgentRequest;

use super::{
    command::{COMMANDS, MODELS, SlashCommand},
    exam::{ExamAnswer, Question, QuestionType},
    message::{Message, MessageType},
    mode::Mode,
    popup::ActivePopup,
    status::Status,
};

#[derive(Debug)]
pub struct App {
    pub messages: Vec<Message>,
    pub scroll_y: u16,
    pub auto_scroll: bool,
    pub max_scroll: u16,
    pub text_area: TextArea<'static>,
    pub status: Status,
    pub mode: Mode,
    pub current_model: String,
    pub command_index: usize,
    pub active_popup: ActivePopup,
    pub popup_index: usize,
    pub question_index: usize,
    pub questions: Vec<Question>,
    pub answers: Vec<ExamAnswer>,
    pub current_grade: Option<f32>,
    pub current_dir: PathBuf,
    pub agent_tx: Option<UnboundedSender<AgentRequest>>,
    pub asked_command: Option<String>,
    pub permission_responder: Option<Sender<bool>>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            messages: Vec::new(),
            scroll_y: 0,
            auto_scroll: true,
            max_scroll: 0,
            text_area: TextArea::default(),
            status: Status::Idle,
            mode: Mode::default(),
            current_model: MODELS[0].to_string(),
            command_index: 0,
            active_popup: ActivePopup::None,
            popup_index: 0,
            question_index: 0,
            questions: Vec::new(),
            answers: Vec::new(),
            current_grade: None,
            current_dir: env::current_dir().unwrap(),
            agent_tx: None,
            asked_command: None,
            permission_responder: None,
        }
    }
}

impl App {
    pub fn start_demo_exam(&mut self) {
        self.questions = vec![Question {
            question: "¿Que framework he usado?".to_string(),
            question_type: QuestionType::OneCorrect((
                [
                    "Django".to_string(),
                    "FastAPI".to_string(),
                    "SpringBoot".to_string(),
                    "Axum".to_string(),
                ],
                0,
            )),
        }];
        self.answers = vec![ExamAnswer::default()];
        self.question_index = 0;
        self.popup_index = 0;
        self.status = Status::Examining;
        self.questions.push(Question {
            question: "¿Que medidas hemos usado para evitar DDOS en el login?".to_string(),
            question_type: QuestionType::MultipleElection((
                [
                    "Logins lentos".to_string(),
                    "Cachear intentos".to_string(),
                    "Bloquear IPs sospechosas".to_string(),
                    "Ninguna de las anteriores".to_string(),
                ],
                vec![0, 1, 2],
            )),
        });

        self.questions.push(Question {
            question: "¿Que lenguaje de programación usa este proyecto?".to_string(),
            question_type: QuestionType::OneCorrect((
                [
                    "Rust".to_string(),
                    "Go".to_string(),
                    "C++".to_string(),
                    "Zig".to_string(),
                ],
                0,
            )),
        });

        self.questions.push(Question {
            question: "¿Que librería se usa para dibujar la interfaz en la terminal?".to_string(),
            question_type: QuestionType::OneCorrect((
                [
                    "Ratatui".to_string(),
                    "Tauri".to_string(),
                    "Egui".to_string(),
                    "Slint".to_string(),
                ],
                0,
            )),
        });

        self.questions.push(Question {
            question: "¿Que características debe tener un buen TUI?".to_string(),
            question_type: QuestionType::MultipleElection((
                [
                    "Respuesta rápida".to_string(),
                    "Atajos de teclado".to_string(),
                    "Interfaz clara".to_string(),
                    "Ninguna de las anteriores".to_string(),
                ],
                vec![0, 1, 2],
            )),
        });

        self.questions.push(Question {
            question: "Submit".to_string(),
            question_type: QuestionType::Submit,
        });
        self.current_grade = None;
    }

    pub fn configure_textarea(&mut self) {
        self.text_area.set_placeholder_text(match self.mode {
            Mode::Build | Mode::Plan => "Write your prompt",
            Mode::Shell => "Write your command",
        });
        self.text_area.set_cursor_line_style(Style::default());
    }

    pub fn reset_input(&mut self) {
        self.text_area = TextArea::default();
        self.configure_textarea();
    }

    pub(crate) fn send_message(&mut self) -> Result<()> {
        let prompt = self.text_area.lines().join("\n");
        if prompt.trim().is_empty() {
            return Ok(());
        }
        self.status = Status::Working;
        self.messages.push(Message {
            content: prompt.clone(),
            message_type: MessageType::Prompt,
        });

        self.reset_input();

        if let Some(tx) = &mut self.agent_tx {
            let _ = tx.send(AgentRequest::RunTurn {
                prompt,
                context_files: vec![],
            });
        }

        self.auto_scroll = true;

        Ok(())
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
        self.popup_index = 0;

        match command.name {
            "/models" => self.active_popup = ActivePopup::Models,
            "/help" => self.active_popup = ActivePopup::Help,
            "/mode" => self.active_popup = ActivePopup::Mode,
            "/clear" => {
                self.messages.clear();
                if let Some(tx) = &self.agent_tx {
                    let _ = tx.send(AgentRequest::ResetContext);
                }
            }
            _ => {}
        }
    }

    pub fn resolve_confirmation(&mut self, accept: bool) {
        if let Some(responder) = self.permission_responder.take() {
            let _ = responder.send(accept);
        }
        self.asked_command = None;
        self.active_popup = ActivePopup::None;
        self.popup_index = 0;
    }

    pub fn is_exam_active(&self) -> bool {
        self.status == Status::Examining && self.question_index < self.questions.len()
    }

    pub fn current_question(&self) -> Option<&Question> {
        self.questions.get(self.question_index)
    }

    pub fn current_answer(&self) -> Option<&ExamAnswer> {
        self.answers.get(self.question_index)
    }

    pub fn close_exam(&mut self) {
        self.status = Status::Idle;
    }
}
