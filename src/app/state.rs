use std::{
    env,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use color_eyre::eyre::Result;
use ratatui::style::{Color, Modifier, Style};
use tokio::sync::{mpsc::UnboundedSender, oneshot::Sender, watch};
use tui_textarea::TextArea;

use crate::agent::worker::{AgentRequest, QuestionAnswerType, ToolQuestion};

use super::{
    command::{COMMANDS, MODELS, SlashCommand},
    exam::{ExamAnswer, Question, QuestionType},
    mention_file::{MentionState, complete_entry, filter_correct, find_mention_token},
    message::{Message, MessageType},
    mode::Mode,
    popup::ActivePopup,
    status::Status,
    types::{AgentTurnOutput, ExamQuestion, ExamQuestionKind, ExamSpec, ExamSubmission},
    wrap::WrappedMessage,
};

const REASONING_CHARS_PER_TICK: usize = 12;
const EXIT_CONFIRM_WINDOW: Duration = Duration::from_secs(2);

fn exam_options_array(options: &[String]) -> [String; 4] {
    let mut array = [String::new(), String::new(), String::new(), String::new()];
    for (index, option) in options.iter().take(4).enumerate() {
        array[index] = option.clone();
    }
    array
}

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
    pub exam_responder: Option<Sender<ExamSubmission>>,
    pub exam_short_input: String,
    pub tool_questions: Vec<ToolQuestion>,
    pub tool_question_index: usize,
    pub tool_question_option_index: usize,
    pub tool_question_answers: Vec<Option<String>>,
    pub tool_question_custom_answers: Vec<Option<String>>,
    pub tool_question_editing_other: bool,
    pub tool_question_other_input: String,
    pub tool_questions_responder: Option<Sender<QuestionAnswerType>>,
    pub reasoning_pending: String,
    pub pending_finish: Option<AgentTurnOutput>,
    pub wrapped_messages: Vec<WrappedMessage>,
    pub thinking_shown: bool,
    pub mention: Option<MentionState>,
    pub turn_cancell_tx: Option<watch::Sender<bool>>,
    pub exit_time: Option<Instant>,
    last_exit_press: Option<(Instant, bool)>,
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
            exam_responder: None,
            exam_short_input: String::new(),
            tool_questions: Vec::new(),
            tool_question_index: 0,
            tool_question_option_index: 0,
            tool_question_answers: Vec::new(),
            tool_question_custom_answers: Vec::new(),
            tool_question_editing_other: false,
            tool_question_other_input: String::new(),
            tool_questions_responder: None,
            reasoning_pending: String::new(),
            pending_finish: None,
            wrapped_messages: Vec::new(),
            thinking_shown: true,
            mention: None,
            turn_cancell_tx: None,
            exit_time: None,
            last_exit_press: None,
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

        match self.mode {
            Mode::Build | Mode::Plan => {
                let _ = self.text_area.set_search_pattern(r"(?:^|\s)@\S*");
                self.text_area.set_search_style(
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                );
            }
            Mode::Shell => {
                let _ = self.text_area.set_search_pattern("");
                self.text_area.set_search_style(Style::default());
            }
        }
    }

    pub fn reset_input(&mut self) {
        self.text_area = TextArea::default();
        self.mention = None;
        self.configure_textarea();
    }

    pub fn request_exit(&mut self) -> bool {
        self.request_exit_inner(false)
    }

    pub fn request_exit_from_signal(&mut self) -> bool {
        self.request_exit_inner(true)
    }

    fn request_exit_inner(&mut self, from_signal: bool) -> bool {
        let now = Instant::now();

        if let Some((last_at, last_from_signal)) = self.last_exit_press {
            let duplicate = last_from_signal != from_signal
                && now.duration_since(last_at) < Duration::from_millis(250);
            if duplicate {
                return false;
            }
        }
        self.last_exit_press = Some((now, from_signal));

        if let Some(armed_at) = self.exit_time {
            if now.duration_since(armed_at) <= EXIT_CONFIRM_WINDOW {
                self.exit_time = None;
                self.last_exit_press = None;
                return true;
            }
        }

        self.exit_time = Some(now);
        false
    }

    pub fn reset_exit_armed(&mut self) {
        self.exit_time = None;
        self.last_exit_press = None;
    }

    pub fn exit_armed(&self) -> bool {
        self.exit_time
            .is_some_and(|armed_at| armed_at.elapsed() <= EXIT_CONFIRM_WINDOW)
    }

    pub fn refresh_mentions(&mut self) {
        self.mention = None;

        if self.mode == Mode::Shell
            || self.active_popup != ActivePopup::None
            || self.is_exam_active()
        {
            return;
        }

        let (row, cursor_col) = self.text_area.cursor();
        let Some(line) = self.text_area.lines().get(row) else {
            return;
        };
        let Some(token) = find_mention_token(line, cursor_col) else {
            return;
        };
        let Ok(entries) = filter_correct(&self.current_dir, &token.query) else {
            return;
        };
        if entries.is_empty() {
            return;
        }

        self.mention = Some(MentionState {
            start_col: token.start_col,
            query: token.query,
            entries,
            index: 0,
        });
    }

    pub fn move_mention(&mut self, delta: isize) {
        let Some(mention) = &mut self.mention else {
            return;
        };
        if mention.entries.is_empty() {
            return;
        }

        if delta < 0 {
            mention.index = mention.index.saturating_sub(1);
        } else {
            mention.index = (mention.index + 1).min(mention.entries.len() - 1);
        }
    }

    pub fn accept_mention(&mut self) -> bool {
        let Some(state) = self.mention.take() else {
            return false;
        };
        let Some(entry) = state.entries.get(state.index) else {
            return false;
        };

        let is_dir = complete_entry(&mut self.text_area, state.start_col, entry);
        if is_dir {
            self.refresh_mentions();
        }
        true
    }

    pub fn dismiss_mentions(&mut self) {
        self.mention = None;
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
        let (cancel_tx, cancel_rx) = watch::channel(false);
        self.turn_cancell_tx = Some(cancel_tx);
        self.reset_input();
        let context_files = self.extract_context_files();
        if let Some(tx) = &mut self.agent_tx {
            let _ = tx.send(AgentRequest::RunTurn {
                prompt,
                context_files,
                cancel_rx,
            });
        }

        self.auto_scroll = true;
        Ok(())
    }

    fn extract_context_files(&self) -> Vec<String> {
        if let Some(ref mention) = self.mention {
            return mention
                .entries
                .iter()
                .map(|entry| entry.path.clone())
                .collect();
        }

        vec![]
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
                self.wrapped_messages.clear();
                if let Some(tx) = &self.agent_tx {
                    let _ = tx.send(AgentRequest::ResetContext);
                }
            }
            "/thinking" => self.thinking_shown = !self.thinking_shown,
            _ => {}
        }
    }

    pub fn buffer_reasoning(&mut self, text: impl Into<String>) {
        self.reasoning_pending.push_str(&text.into());
    }

    pub fn flush_reasoning(&mut self) {
        if self.reasoning_pending.is_empty() {
            return;
        }

        let pending = std::mem::take(&mut self.reasoning_pending);
        self.append_reasoning(&pending);
    }

    fn append_reasoning(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }

        if let Some(last) = self.messages.last_mut()
            && last.message_type == MessageType::Reasoning
        {
            last.content.push_str(text);
        } else {
            self.messages.push(Message {
                content: text.to_string(),
                message_type: MessageType::Reasoning,
            });
        }
    }

    pub fn flush_pending_finish(&mut self) {
        if let Some(output) = self.pending_finish.take() {
            self.messages.push(Message {
                content: output.reply,
                message_type: MessageType::Message,
            });
            self.status = Status::Idle;
        }
    }

    pub fn tick_reasoning(&mut self) {
        if !self.reasoning_pending.is_empty() {
            let take_chars =
                (self.reasoning_pending.len() / 40).clamp(REASONING_CHARS_PER_TICK, 64);
            let take = self
                .reasoning_pending
                .char_indices()
                .nth(take_chars)
                .map(|(index, _)| index)
                .unwrap_or(self.reasoning_pending.len());
            let chunk: String = self.reasoning_pending.drain(..take).collect();
            self.append_reasoning(&chunk);
        }

        if self.reasoning_pending.is_empty() {
            self.flush_pending_finish();
        }
    }

    pub fn finish_turn(&mut self, output: AgentTurnOutput) {
        if self.reasoning_pending.is_empty() {
            self.messages.push(Message {
                content: output.reply,
                message_type: MessageType::Message,
            });
            self.status = Status::Idle;
        } else {
            self.pending_finish = Some(output);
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

    pub fn start_tool_exam(&mut self, spec: ExamSpec, responder: Sender<ExamSubmission>) {
        let mut questions: Vec<Question> = spec
            .questions
            .into_iter()
            .map(|question| {
                let question_type = match question.kind {
                    ExamQuestionKind::OneCorrect {
                        options,
                        correct_index,
                    } => QuestionType::OneCorrect((exam_options_array(&options), correct_index)),
                    ExamQuestionKind::Multiple {
                        options,
                        correct_indices,
                    } => QuestionType::MultipleElection((
                        exam_options_array(&options),
                        correct_indices,
                    )),
                    ExamQuestionKind::Short { .. } => QuestionType::ShortAnswer,
                };
                Question {
                    question: question.title,
                    question_type,
                }
            })
            .collect();
        questions.push(Question {
            question: "Submit".to_string(),
            question_type: QuestionType::Submit,
        });

        self.answers = vec![ExamAnswer::None; questions.len()];
        self.questions = questions;
        self.question_index = 0;
        self.popup_index = 0;
        self.current_grade = None;
        self.exam_short_input.clear();
        self.exam_responder = Some(responder);
        self.status = Status::Examining;
        self.mention = None;
    }

    pub fn submit_tool_exam(&mut self) {
        let Some(responder) = self.exam_responder.take() else {
            return;
        };

        let real_len = self.questions.len().saturating_sub(1);
        let answers = self.answers.iter().take(real_len).cloned().collect();
        let _ = responder.send(ExamSubmission { answers });

        self.clear_tool_exam_state();
        self.status = Status::Working;
    }

    pub fn clear_tool_exam(&mut self) {
        self.exam_responder = None;
        self.clear_tool_exam_state();
        if self.status == Status::Examining {
            self.status = Status::Idle;
        }
    }

    fn clear_tool_exam_state(&mut self) {
        self.questions.clear();
        self.answers.clear();
        self.question_index = 0;
        self.popup_index = 0;
        self.current_grade = None;
        self.exam_short_input.clear();
    }

    pub fn sync_exam_short_input(&mut self) {
        self.exam_short_input = match self.current_answer() {
            Some(ExamAnswer::ShortAnswer(text)) => text.clone(),
            _ => String::new(),
        };
    }

    pub fn save_exam_short_answer(&mut self) {
        if let Some(answer) = self.answers.get_mut(self.question_index) {
            *answer = ExamAnswer::ShortAnswer(self.exam_short_input.clone());
        }
    }

    pub fn start_tool_questions(
        &mut self,
        questions: Vec<ToolQuestion>,
        responder: Sender<QuestionAnswerType>,
    ) {
        if questions.is_empty() {
            let _ = responder.send(QuestionAnswerType::cancell);
            return;
        }

        self.tool_question_answers = vec![None; questions.len()];
        self.tool_question_custom_answers = vec![None; questions.len()];
        self.tool_question_editing_other = false;
        self.tool_question_other_input.clear();
        self.tool_questions = questions;
        self.tool_question_index = 0;
        self.tool_question_option_index = 0;
        self.tool_questions_responder = Some(responder);
        self.active_popup = ActivePopup::Questions;
        self.popup_index = 0;
        self.mention = None;
    }

    pub fn current_tool_question(&self) -> Option<&ToolQuestion> {
        self.tool_questions.get(self.tool_question_index)
    }

    pub fn clear_tool_questions(&mut self) {
        self.tool_questions.clear();
        self.tool_question_answers.clear();
        self.tool_question_custom_answers.clear();
        self.tool_question_editing_other = false;
        self.tool_question_other_input.clear();
        self.tool_question_index = 0;
        self.tool_question_option_index = 0;
        self.tool_questions_responder = None;
        if self.active_popup == ActivePopup::Questions {
            self.active_popup = ActivePopup::None;
        }
        self.popup_index = 0;
    }

    pub fn cancel_tool_questions(&mut self) {
        if let Some(responder) = self.tool_questions_responder.take() {
            let _ = responder.send(QuestionAnswerType::cancell);
        }
        self.clear_tool_questions();
    }

    pub fn tool_question_on_review(&self) -> bool {
        !self.tool_questions.is_empty()
            && self.tool_question_index >= self.tool_questions.len()
    }

    pub fn tool_question_option_count(&self, question: &ToolQuestion) -> usize {
        question.options.len()
            + if Self::tool_question_has_other_option(question) {
                0
            } else {
                1
            }
    }

    pub fn tool_question_is_other_option(&self, question: &ToolQuestion, index: usize) -> bool {
        if let Some(option) = question.options.get(index) {
            Self::tool_question_is_other_label(option)
        } else {
            index == question.options.len()
                && !Self::tool_question_has_other_option(question)
        }
    }

    pub fn tool_question_option_label(&self, question: &ToolQuestion, index: usize) -> String {
        question
            .options
            .get(index)
            .cloned()
            .unwrap_or_else(|| "Other...".to_string())
    }

    fn tool_question_is_other_label(option: &str) -> bool {
        let label = option.trim().to_lowercase();
        matches!(label.as_str(), "other" | "other..." | "otro" | "otro...")
            || label.starts_with("other:")
            || label.starts_with("otro:")
    }

    fn tool_question_has_other_option(question: &ToolQuestion) -> bool {
        question
            .options
            .iter()
            .any(|option| Self::tool_question_is_other_label(option))
    }

    fn tool_question_other_index(&self, question: &ToolQuestion) -> usize {
        question
            .options
            .iter()
            .position(|option| Self::tool_question_is_other_label(option))
            .unwrap_or(question.options.len())
    }

    pub fn move_tool_question_option(&mut self, delta: isize) {
        if self.tool_question_on_review() {
            let max = self.tool_questions.len();
            if delta < 0 {
                self.tool_question_option_index =
                    self.tool_question_option_index.saturating_sub(1);
            } else {
                self.tool_question_option_index =
                    (self.tool_question_option_index + 1).min(max);
            }
            return;
        }

        let Some(question) = self.current_tool_question() else {
            return;
        };
        let count = self.tool_question_option_count(question);
        if count == 0 {
            return;
        }

        if delta < 0 {
            self.tool_question_option_index = self.tool_question_option_index.saturating_sub(1);
        } else {
            self.tool_question_option_index =
                (self.tool_question_option_index + 1).min(count - 1);
        }
    }

    pub fn move_tool_question(&mut self, delta: isize) {
        if self.tool_questions.is_empty() {
            return;
        }

        let next = if delta < 0 {
            self.tool_question_index.saturating_sub(1)
        } else {
            (self.tool_question_index + 1).min(self.tool_questions.len())
        };
        self.move_tool_question_to(next);
    }

    fn move_tool_question_to(&mut self, index: usize) {
        self.tool_question_editing_other = false;
        self.tool_question_other_input.clear();

        if index >= self.tool_questions.len() {
            self.tool_question_index = self.tool_questions.len();
            self.tool_question_option_index = 0;
            return;
        }

        self.tool_question_index = index;
        let answer = self.tool_question_answers.get(index).and_then(|a| a.as_ref());
        let custom = self.tool_question_custom_answers.get(index).and_then(|a| a.as_ref());
        self.tool_question_option_index = match (answer, custom) {
            (_, Some(_)) => self
                .tool_questions
                .get(index)
                .map(|question| self.tool_question_other_index(question))
                .unwrap_or(0),
            (Some(answer), None) => self
                .tool_questions
                .get(index)
                .and_then(|question| {
                    question.options.iter().position(|option| option == answer)
                })
                .unwrap_or(0),
            _ => 0,
        };
        if let Some(custom) = self.tool_question_custom_answers.get(index).and_then(|a| a.as_ref())
        {
            self.tool_question_other_input = custom.clone();
        }
    }

    pub fn answer_current_tool_question(&mut self) {
        if self.tool_question_on_review() {
            self.activate_tool_question_review_row();
            return;
        }
        self.answer_tool_question_option(self.tool_question_option_index);
    }

    pub fn answer_tool_question_option(&mut self, option_index: usize) {
        if self.tool_question_on_review() {
            return;
        }

        let current = self.tool_question_index;
        let (is_other, option) = {
            let Some(question) = self.current_tool_question() else {
                return;
            };
            (
                self.tool_question_is_other_option(question, option_index),
                question.options.get(option_index).cloned(),
            )
        };

        self.ensure_tool_question_answer_slots();

        if is_other {
            self.tool_question_option_index = option_index;
            self.tool_question_editing_other = true;
            self.tool_question_other_input = self
                .tool_question_custom_answers
                .get(current)
                .and_then(|answer| answer.clone())
                .unwrap_or_default();
            return;
        }

        let Some(option) = option else {
            return;
        };

        self.tool_question_option_index = option_index;
        self.tool_question_editing_other = false;
        self.tool_question_custom_answers[current] = None;
        self.tool_question_answers[current] = Some(option);
        self.after_tool_question_answered();
    }

    pub fn go_to_tool_question(&mut self, index: usize) {
        self.move_tool_question_to(index);
    }

    pub fn activate_tool_question_review_row(&mut self) {
        if !self.tool_question_on_review() {
            return;
        }

        let selected = self.tool_question_option_index;
        if selected >= self.tool_questions.len() {
            if self
                .tool_question_answers
                .iter()
                .all(|answer| answer.is_some())
            {
                self.submit_tool_question_answers();
            } else if let Some(next) = self
                .tool_question_answers
                .iter()
                .position(|answer| answer.is_none())
            {
                self.move_tool_question_to(next);
            }
            return;
        }

        self.move_tool_question_to(selected);
    }

    pub fn push_tool_question_other_char(&mut self, c: char) {
        if self.tool_question_editing_other {
            self.tool_question_other_input.push(c);
        }
    }

    pub fn pop_tool_question_other_char(&mut self) {
        if self.tool_question_editing_other {
            self.tool_question_other_input.pop();
        }
    }

    pub fn cancel_tool_question_other_edit(&mut self) {
        self.tool_question_editing_other = false;
    }

    pub fn confirm_tool_question_other(&mut self) {
        if !self.tool_question_editing_other || self.tool_question_on_review() {
            return;
        }

        let text = self.tool_question_other_input.trim().to_string();
        self.tool_question_editing_other = false;
        if text.is_empty() {
            return;
        }

        self.ensure_tool_question_answer_slots();
        let current = self.tool_question_index;
        self.tool_question_custom_answers[current] = Some(text.clone());
        self.tool_question_answers[current] = Some(text);
        self.after_tool_question_answered();
    }

    pub fn submit_tool_question_answers(&mut self) {
        let answers: Vec<String> = self
            .tool_question_answers
            .iter()
            .map(|answer| answer.clone().unwrap_or_default())
            .collect();

        if let Some(responder) = self.tool_questions_responder.take() {
            let _ = responder.send(QuestionAnswerType::responses(answers));
        }
        self.clear_tool_questions();
    }

    fn ensure_tool_question_answer_slots(&mut self) {
        if self.tool_question_answers.len() != self.tool_questions.len() {
            self.tool_question_answers
                .resize_with(self.tool_questions.len(), || None);
        }
        if self.tool_question_custom_answers.len() != self.tool_questions.len() {
            self.tool_question_custom_answers
                .resize_with(self.tool_questions.len(), || None);
        }
    }

    fn after_tool_question_answered(&mut self) {
        if self
            .tool_question_answers
            .iter()
            .all(|answer| answer.is_some())
        {
            self.tool_question_index = self.tool_questions.len();
            self.tool_question_option_index = 0;
            self.tool_question_editing_other = false;
            self.tool_question_other_input.clear();
            return;
        }

        if let Some(next) = self
            .tool_question_answers
            .iter()
            .position(|answer| answer.is_none())
        {
            self.move_tool_question_to(next);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveals_reasoning_gradually_and_finishes_after_drain() {
        let mut app = App::default();
        app.status = Status::Working;
        app.buffer_reasoning("abcdefghijklmnopqrstuvwxyz");
        app.tick_reasoning();

        let first = &app.messages.last().unwrap().content;
        assert!(first.len() < 26);
        assert_eq!(
            app.messages.last().unwrap().message_type,
            MessageType::Reasoning
        );

        app.finish_turn(AgentTurnOutput {
            reply: "respuesta".to_string(),
            changes: vec![],
            summary: String::new(),
        });
        assert!(app.pending_finish.is_some());
        assert_eq!(app.status, Status::Working);

        for _ in 0..10 {
            app.tick_reasoning();
        }

        assert_eq!(app.messages.last().unwrap().content, "respuesta");
        assert_eq!(app.status, Status::Idle);
    }

    #[test]
    fn tool_question_flow_submits_all_answers() {
        let mut app = App::default();
        let (tx, mut rx) = tokio::sync::oneshot::channel();
        app.start_tool_questions(
            vec![
                ToolQuestion {
                    title: "¿Base de datos?".to_string(),
                    options: vec!["PostgreSQL".to_string(), "MySQL".to_string()],
                },
                ToolQuestion {
                    title: "¿Qué verificamos?".to_string(),
                    options: vec!["Tests".to_string(), "Build".to_string()],
                },
            ],
            tx,
        );

        assert_eq!(app.active_popup, ActivePopup::Questions);
        app.move_tool_question_option(1);
        app.answer_current_tool_question();
        assert_eq!(app.tool_question_index, 1);

        app.answer_current_tool_question();
        assert!(app.tool_question_on_review());
        assert_eq!(app.active_popup, ActivePopup::Questions);

        app.move_tool_question_option(1);
        app.move_tool_question_option(1);
        app.activate_tool_question_review_row();
        assert_eq!(app.active_popup, ActivePopup::None);
        match rx.try_recv() {
            Ok(QuestionAnswerType::responses(answers)) => {
                assert_eq!(answers, vec!["MySQL".to_string(), "Tests".to_string()]);
            }
            _ => panic!("se esperaban respuestas de las tool questions"),
        }
    }

    #[test]
    fn tool_question_other_allows_custom_answer() {
        let mut app = App::default();
        let (tx, mut rx) = tokio::sync::oneshot::channel();
        app.start_tool_questions(
            vec![ToolQuestion {
                title: "¿Base de datos?".to_string(),
                options: vec!["PostgreSQL".to_string(), "MySQL".to_string()],
            }],
            tx,
        );

        app.answer_tool_question_option(2);
        assert!(app.tool_question_editing_other);
        assert_eq!(app.tool_question_answers[0], None);

        for c in "SQLite".chars() {
            app.push_tool_question_other_char(c);
        }
        app.confirm_tool_question_other();

        assert!(!app.tool_question_editing_other);
        assert!(app.tool_question_on_review());
        assert_eq!(app.tool_question_custom_answers[0].as_deref(), Some("SQLite"));

        app.move_tool_question_option(1);
        app.activate_tool_question_review_row();
        assert!(matches!(
            rx.try_recv(),
            Ok(QuestionAnswerType::responses(ref answers)) if answers == &["SQLite".to_string()]
        ));
    }

    #[test]
    fn tool_question_cancel_sends_cancell() {
        let mut app = App::default();
        let (tx, mut rx) = tokio::sync::oneshot::channel();
        app.start_tool_questions(
            vec![ToolQuestion {
                title: "¿Seguimos?".to_string(),
                options: vec!["Sí".to_string(), "No".to_string()],
            }],
            tx,
        );

        app.cancel_tool_questions();

        assert_eq!(app.active_popup, ActivePopup::None);
        assert!(matches!(rx.try_recv(), Ok(QuestionAnswerType::cancell)));
    }

    #[test]
    fn tool_exam_submission_excludes_submit_page() {
        let mut app = App::default();
        let (tx, mut rx) = tokio::sync::oneshot::channel();
        app.start_tool_exam(
            ExamSpec {
                questions: vec![ExamQuestion {
                    title: "¿Capital?".to_string(),
                    kind: ExamQuestionKind::OneCorrect {
                        options: vec![
                            "Madrid".to_string(),
                            "París".to_string(),
                            "Roma".to_string(),
                            "Berlín".to_string(),
                        ],
                        correct_index: 1,
                    },
                }],
            },
            tx,
        );

        assert_eq!(app.status, Status::Examining);
        assert_eq!(app.questions.len(), 2);
        app.answers[0] = ExamAnswer::OneAnswer(1);
        app.question_index = 1;
        app.submit_tool_exam();

        assert_eq!(app.status, Status::Working);
        assert!(app.questions.is_empty());
        match rx.try_recv() {
            Ok(submission) => {
                assert_eq!(submission.answers, vec![ExamAnswer::OneAnswer(1)]);
            }
            _ => panic!("se esperaba la submission del examen"),
        }
    }

    #[test]
    fn exit_requires_second_press_within_window() {
        let mut app = App::default();

        assert!(!app.request_exit());
        assert!(app.exit_armed());
        assert!(!app.request_exit_from_signal());
        assert!(app.exit_armed());
        assert!(app.request_exit());
        assert!(!app.exit_armed());

        assert!(!app.request_exit());
        app.reset_exit_armed();
        assert!(!app.exit_armed());
        assert!(!app.request_exit());
    }
}
