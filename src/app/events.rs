use color_eyre::Result;
use ratatui::crossterm::event::{
    self, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};
use tokio::sync::mpsc::{UnboundedReceiver, error::TryRecvError};

use crate::{
    agent::worker::AgentEvent,
    app::{message::Message, status::Status},
};

use super::{
    command::{MODELS, SlashCommand},
    exam::{ExamAnswer, QuestionType},
    mention_file::delete_mention_before_cursor,
    mode::Mode,
    popup::ActivePopup,
    state::App,
};

pub enum EventResult {
    Cancel,
    Continue,
}

impl App {
    pub fn handle_events(&mut self) -> Result<EventResult> {
        match event::read()? {
            event::Event::Key(key) => {
                if key.kind != KeyEventKind::Press {
                    return Ok(EventResult::Continue);
                }
                self.handle_key(key)
            }
            event::Event::Mouse(mouse) => {
                self.handle_mouse(mouse);
                Ok(EventResult::Continue)
            }
            _ => Ok(EventResult::Continue),
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> Result<EventResult> {
        let is_exit_key = key.code == KeyCode::Esc
            || (matches!(key.code, KeyCode::Char('c' | 'C'))
                && key.modifiers.contains(KeyModifiers::CONTROL));
        if !is_exit_key {
            self.reset_exit_armed();
        }

        let filtered = self.get_filtered_commands();

        if !filtered.is_empty() {
            if self.handle_command_palette_key(key, &filtered) {
                return Ok(EventResult::Continue);
            }
            self.command_index = 0;
        }

        if self.active_popup != ActivePopup::None {
            self.handle_popup_key(key);
            return Ok(EventResult::Continue);
        }

        if self.is_exam_active() {
            self.handle_exam_key(key)?;
            return Ok(EventResult::Continue);
        }

        if self.mention.is_some() && self.handle_mention_key(key) {
            return Ok(EventResult::Continue);
        }

        match (key.modifiers, key.code) {
            (KeyModifiers::NONE, KeyCode::Esc) => {
                if self.request_exit() {
                    return Ok(EventResult::Cancel);
                }
                return Ok(EventResult::Continue);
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
                Mode::Build | Mode::Plan => {
                    self.send_message()?;
                    //self.start_demo_exam();
                    //self.create_lock()?;
                    //self.create_session_state()?;
                }
                Mode::Shell => {
                    self.send_message()?;
                    self.mode = self.mode.change_to_next();
                }
            },
            (KeyModifiers::SHIFT, KeyCode::Enter) | (KeyModifiers::ALT, KeyCode::Enter) => {
                self.text_area.insert_newline();
            }
            (modifiers, KeyCode::Backspace)
                if !modifiers.contains(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                if !delete_mention_before_cursor(&mut self.text_area) {
                    self.text_area.input(key);
                }
            }
            (modifiers, KeyCode::Char('c' | 'C'))
                if modifiers.contains(KeyModifiers::CONTROL) =>
            {
                if self.status == Status::Working {
                    if let Some(ref tx) = self.turn_cancell_tx {
                        let _ = tx.send(true);
                    }
                    self.reset_exit_armed();
                } else if self.request_exit() {
                    return Ok(EventResult::Cancel);
                } else {
                    return Ok(EventResult::Continue);
                }
            }
            (modifiers, KeyCode::Char(c))
                if modifiers.contains(KeyModifiers::CONTROL)
                    && modifiers.contains(KeyModifiers::ALT) =>
            {
                self.text_area.insert_char(c);
            }
            (_, KeyCode::Char('!'))
                if self
                    .text_area
                    .lines()
                    .iter()
                    .all(|line| line.trim().is_empty()) =>
            {
                self.mode = Mode::Shell;
                self.configure_textarea();
            }
            _ => {
                self.text_area.input(key);
            }
        }

        self.refresh_mentions();

        Ok(EventResult::Continue)
    }

    fn handle_mention_key(&mut self, key: KeyEvent) -> bool {
        match (key.modifiers, key.code) {
            (KeyModifiers::NONE, KeyCode::Esc) => {
                self.dismiss_mentions();
                true
            }
            (KeyModifiers::NONE, KeyCode::Up) => {
                self.move_mention(-1);
                true
            }
            (KeyModifiers::NONE, KeyCode::Down) => {
                self.move_mention(1);
                true
            }
            (KeyModifiers::NONE, KeyCode::Tab) | (KeyModifiers::NONE, KeyCode::Enter) => {
                self.accept_mention();
                true
            }
            _ => false,
        }
    }

    fn handle_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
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
        }
    }

    fn handle_command_palette_key(
        &mut self,
        key: KeyEvent,
        filtered: &[&'static SlashCommand],
    ) -> bool {
        self.command_index = self.command_index.min(filtered.len() - 1);

        match (key.modifiers, key.code) {
            (KeyModifiers::NONE, KeyCode::Esc) => {
                self.reset_input();
                self.command_index = 0;
                true
            }
            (KeyModifiers::NONE, KeyCode::Up) => {
                self.command_index = self.command_index.saturating_sub(1);
                true
            }
            (KeyModifiers::NONE, KeyCode::Down) => {
                if self.command_index + 1 < filtered.len() {
                    self.command_index += 1;
                }
                true
            }
            (KeyModifiers::NONE, KeyCode::Tab) | (KeyModifiers::NONE, KeyCode::Enter) => {
                if let Some(&selected) = filtered.get(self.command_index) {
                    let current = self.text_area.lines()[0].trim().to_string();
                    if current != selected.name {
                        self.reset_input();
                        self.text_area.insert_str(selected.name);
                    } else {
                        self.reset_input();
                        self.execute_command(selected);
                        self.command_index = 0;
                    }
                }
                true
            }
            _ => false,
        }
    }

    fn handle_popup_key(&mut self, key: KeyEvent) {
        match self.active_popup {
            ActivePopup::Mode => match (key.modifiers, key.code) {
                (KeyModifiers::NONE, KeyCode::Esc) => self.close_popup(),
                (KeyModifiers::NONE, KeyCode::Up) => {
                    self.popup_index = self.popup_index.saturating_sub(1);
                }
                (KeyModifiers::NONE, KeyCode::Down) => {
                    if self.popup_index + 1 < Mode::COUNT {
                        self.popup_index += 1;
                    }
                }
                (KeyModifiers::NONE, KeyCode::Enter) => {
                    if let Some(mode) = Mode::from_index(self.popup_index) {
                        self.mode = mode;
                        self.configure_textarea();
                    }
                    self.close_popup();
                }
                _ => {}
            },
            ActivePopup::Models => match (key.modifiers, key.code) {
                (KeyModifiers::NONE, KeyCode::Esc) => self.close_popup(),
                (KeyModifiers::NONE, KeyCode::Up) => {
                    self.popup_index = self.popup_index.saturating_sub(1);
                }
                (KeyModifiers::NONE, KeyCode::Down) => {
                    if self.popup_index + 1 < MODELS.len() {
                        self.popup_index += 1;
                    }
                }
                (KeyModifiers::NONE, KeyCode::Enter) => {
                    if let Some(model) = MODELS.get(self.popup_index) {
                        self.current_model = model.to_string();
                    }
                    self.close_popup();
                }
                _ => {}
            },
            ActivePopup::Help => {
                if let (KeyModifiers::NONE, KeyCode::Esc) = (key.modifiers, key.code) {
                    self.close_popup();
                }
            }
            ActivePopup::Confirmation => match (key.modifiers, key.code) {
                (KeyModifiers::NONE, KeyCode::Esc) => self.resolve_confirmation(false),
                (KeyModifiers::NONE, KeyCode::Up) => {
                    self.popup_index = self.popup_index.saturating_sub(1);
                }
                (KeyModifiers::NONE, KeyCode::Down) => {
                    if self.popup_index < 1 {
                        self.popup_index += 1;
                    }
                }
                (KeyModifiers::NONE, KeyCode::Enter) => {
                    self.resolve_confirmation(self.popup_index == 0);
                }
                (_, KeyCode::Char('y' | 'Y')) => self.resolve_confirmation(true),
                (_, KeyCode::Char('n' | 'N')) => self.resolve_confirmation(false),
                _ => {}
            },
            ActivePopup::Questions => self.handle_tool_questions_key(key),
            ActivePopup::None => {}
        }
    }

    fn handle_tool_questions_key(&mut self, key: KeyEvent) {
        if self.tool_question_editing_other {
            match (key.modifiers, key.code) {
                (KeyModifiers::NONE, KeyCode::Esc) => {
                    self.cancel_tool_question_other_edit();
                }
                (modifiers, KeyCode::Char('c' | 'C'))
                    if modifiers.contains(KeyModifiers::CONTROL) =>
                {
                    if let Some(tx) = &self.turn_cancell_tx {
                        let _ = tx.send(true);
                    }
                    self.cancel_tool_questions();
                }
                (KeyModifiers::NONE, KeyCode::Enter) => {
                    self.confirm_tool_question_other();
                }
                (modifiers, KeyCode::Backspace)
                    if !modifiers.contains(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    self.pop_tool_question_other_char();
                }
                (modifiers, KeyCode::Char(c))
                    if modifiers.contains(KeyModifiers::CONTROL)
                        && modifiers.contains(KeyModifiers::ALT) =>
                {
                    self.push_tool_question_other_char(c);
                }
                (modifiers, KeyCode::Char(c))
                    if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
                {
                    self.push_tool_question_other_char(c);
                }
                _ => {}
            }
            return;
        }

        match (key.modifiers, key.code) {
            (KeyModifiers::NONE, KeyCode::Esc) => self.cancel_tool_questions(),
            (modifiers, KeyCode::Char('c' | 'C'))
                if modifiers.contains(KeyModifiers::CONTROL) =>
            {
                if let Some(tx) = &self.turn_cancell_tx {
                    let _ = tx.send(true);
                }
                self.cancel_tool_questions();
            }
            (KeyModifiers::NONE, KeyCode::Up) => {
                self.move_tool_question_option(-1);
            }
            (KeyModifiers::NONE, KeyCode::Down) => {
                self.move_tool_question_option(1);
            }
            (KeyModifiers::NONE, KeyCode::Left) => {
                self.move_tool_question(-1);
            }
            (KeyModifiers::NONE, KeyCode::Right) => {
                self.move_tool_question(1);
            }
            (KeyModifiers::NONE, KeyCode::Tab) => {
                self.move_tool_question(1);
            }
            (_, KeyCode::BackTab) => {
                self.move_tool_question(-1);
            }
            (KeyModifiers::NONE, KeyCode::Enter) => {
                self.answer_current_tool_question();
            }
            (_, KeyCode::Char(ch)) if ('1'..='9').contains(&ch) => {
                if let Some(index) = ch.to_digit(10).map(|d| (d as usize).saturating_sub(1)) {
                    if self.tool_question_on_review() {
                        self.go_to_tool_question(index);
                    } else {
                        self.answer_tool_question_option(index);
                    }
                }
            }
            _ => {}
        }
    }

    fn close_popup(&mut self) {
        self.active_popup = ActivePopup::None;
        self.popup_index = 0;
    }

    fn handle_exam_key(&mut self, key: KeyEvent) -> Result<()> {
        if self.answers.len() < self.questions.len() {
            self.answers
                .resize(self.questions.len(), ExamAnswer::default());
        }

        let before_index = self.question_index;

        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c' | 'C'))
        {
            if self.exam_responder.is_some() {
                if let Some(tx) = &self.turn_cancell_tx {
                    let _ = tx.send(true);
                }
            }
            return Ok(());
        }

        let (option_count, question_type) = {
            let Some(question) = self.questions.get(self.question_index) else {
                return Ok(());
            };
            (question.option_count(), question.question_type.clone())
        };

        match question_type {
            QuestionType::OneCorrect(_) => match (key.modifiers, key.code) {
                (KeyModifiers::NONE, KeyCode::Esc) => {
                    if self.exam_responder.is_none() {
                        self.close_exam();
                    }
                }
                (KeyModifiers::NONE, KeyCode::Up) => {
                    self.popup_index = self.popup_index.saturating_sub(1);
                }
                (KeyModifiers::NONE, KeyCode::Down) => {
                    if self.popup_index + 1 < option_count {
                        self.popup_index += 1;
                    }
                }
                (KeyModifiers::NONE, KeyCode::Enter) => {
                    if let Some(answer) = self.answers.get_mut(self.question_index) {
                        *answer = ExamAnswer::OneAnswer(self.popup_index);
                        if self.question_index < self.questions.len() - 1 {
                            self.question_index += 1
                        }
                    }
                }
                (KeyModifiers::NONE, KeyCode::Left) => {
                    self.question_index = self.question_index.saturating_sub(1)
                }
                (KeyModifiers::NONE, KeyCode::Right)
                    if self.question_index < self.questions.len() - 1 =>
                {
                    self.question_index += 1
                }
                _ => {}
            },
            QuestionType::MultipleElection(_) => match (key.modifiers, key.code) {
                (KeyModifiers::NONE, KeyCode::Esc) => {
                    if self.exam_responder.is_none() {
                        self.close_exam();
                    }
                }
                (KeyModifiers::NONE, KeyCode::Up) => {
                    self.popup_index = self.popup_index.saturating_sub(1);
                }
                (KeyModifiers::NONE, KeyCode::Down) => {
                    if self.popup_index + 1 < option_count {
                        self.popup_index += 1;
                    }
                }
                (KeyModifiers::NONE, KeyCode::Enter) => {
                    if let Some(answer) = self.answers.get_mut(self.question_index) {
                        if let ExamAnswer::MultipleElection(selected) = answer {
                            if let Some(position) =
                                selected.iter().position(|&index| index == self.popup_index)
                            {
                                selected.remove(position);
                            } else {
                                selected.push(self.popup_index);
                            }
                        } else {
                            *answer = ExamAnswer::MultipleElection(vec![self.popup_index]);
                        }
                    }
                }
                (KeyModifiers::NONE, KeyCode::Left) => {
                    self.question_index = self.question_index.saturating_sub(1)
                }
                (KeyModifiers::NONE, KeyCode::Right)
                    if self.question_index < self.questions.len() - 1 =>
                {
                    self.question_index += 1
                }

                _ => {}
            },
            QuestionType::ShortAnswer => match (key.modifiers, key.code) {
                (KeyModifiers::NONE, KeyCode::Esc) => {
                    if self.exam_responder.is_none() {
                        self.close_exam();
                    }
                }
                (KeyModifiers::NONE, KeyCode::Left) => {
                    self.save_exam_short_answer();
                    self.question_index = self.question_index.saturating_sub(1)
                }
                (KeyModifiers::NONE, KeyCode::Right)
                    if self.question_index < self.questions.len() - 1 =>
                {
                    self.save_exam_short_answer();
                    self.question_index += 1
                }
                (KeyModifiers::NONE, KeyCode::Enter) => {
                    self.save_exam_short_answer();
                    if self.question_index < self.questions.len() - 1 {
                        self.question_index += 1;
                    }
                }
                (modifiers, KeyCode::Backspace)
                    if !modifiers.contains(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    self.exam_short_input.pop();
                }
                (modifiers, KeyCode::Char(c))
                    if modifiers.contains(KeyModifiers::CONTROL)
                        && modifiers.contains(KeyModifiers::ALT) =>
                {
                    self.exam_short_input.push(c);
                }
                (modifiers, KeyCode::Char(c))
                    if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
                {
                    self.exam_short_input.push(c);
                }
                _ => {}
            },
            QuestionType::Submit => match (key.modifiers, key.code) {
                (KeyModifiers::NONE, KeyCode::Esc) => {
                    if self.exam_responder.is_none() {
                        self.close_exam();
                    }
                } // Esto es debug, en el examen real tendrás que completarlo
                (KeyModifiers::NONE, KeyCode::Left) => {
                    self.popup_index = self.popup_index.saturating_sub(1);
                }
                (KeyModifiers::NONE, KeyCode::Right) => {
                    if self.popup_index + 1 < option_count {
                        self.popup_index += 1;
                    }
                }
                (KeyModifiers::NONE, KeyCode::Enter) => {
                    if self.exam_responder.is_some() {
                        if self.popup_index == 0 {
                            self.question_index = self.questions.len().saturating_sub(2);
                        } else {
                            self.submit_tool_exam();
                        }
                    } else if self.current_grade.is_some() {
                        self.close_exam();
                        self.questions.clear();
                        self.create_lock()?;
                        self.create_session_state()?;
                    } else {
                        match self.popup_index {
                            0 => self.question_index = 0,
                            1 => self.current_grade = Some(self.submit_exam()),
                            _ => {}
                        }
                    }
                }
                _ => {}
            },
        }

        if self.question_index != before_index {
            self.sync_exam_short_input();
        }

        Ok(())
    }

    fn apply_agent_event(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::Started => {
                self.flush_reasoning();
                self.flush_pending_finish();
                self.status = Status::Working;
            }
            AgentEvent::ReasoningDelta(text) => self.buffer_reasoning(text),
            AgentEvent::ToolCall(label) => {
                self.flush_reasoning();
                self.messages.push(Message {
                    content: label,
                    message_type: super::MessageType::ToolCall,
                });
            }
            AgentEvent::ToolOutput(text) => {
                self.flush_reasoning();
                self.messages.push(Message {
                    content: text,
                    message_type: super::MessageType::ToolResult,
                });
            }
            AgentEvent::Error(err) => {
                self.flush_reasoning();
                self.clear_tool_questions();
                self.clear_tool_exam();
                self.messages.push(Message {
                    content: err,
                    message_type: super::MessageType::Error,
                });
                self.status = Status::Idle;
            }
            AgentEvent::Finished(output) => self.finish_turn(output),
            AgentEvent::AskConfirmation { command, responder } => {
                self.asked_command = Some(command);
                self.permission_responder = Some(responder);
                self.active_popup = ActivePopup::Confirmation;
                self.popup_index = 0;
                self.mention = None;
            }
            AgentEvent::AskToolQuestions {
                questions,
                responder,
            } => {
                self.flush_reasoning();
                self.start_tool_questions(questions, responder);
            }
            AgentEvent::AskExam {
                questions,
                responder,
            } => {
                self.flush_reasoning();
                self.start_tool_exam(questions, responder);
            }
            AgentEvent::Cancelled => {
                self.flush_reasoning();
                self.pending_finish = None;
                self.permission_responder = None;
                self.clear_tool_questions();
                self.clear_tool_exam();
                self.active_popup = ActivePopup::None;
                self.status = Status::Idle;
                self.turn_cancell_tx = None;
                self.messages.push(Message {
                    content: "Turno cancelado".to_string(),
                    message_type: super::MessageType::Warning,
                });
            }
            _ => {}
        }
    }
}

pub fn drain_agent_events(app: &mut App, recept: &mut UnboundedReceiver<AgentEvent>) {
    loop {
        match recept.try_recv() {
            Ok(event) => {
                app.apply_agent_event(event);
            }

            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => break,
        }
    }
}
