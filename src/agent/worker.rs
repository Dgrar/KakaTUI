use serde::Deserialize;
use tokio::sync::{
    mpsc::{UnboundedReceiver, UnboundedSender},
    oneshot, watch,
};

use crate::{
    agent::{
        actions::judge_action::ExamOutcome,
        traits::{CodingAgent, Judge},
    },
    app::{
        exam::Question,
        types::{AgentTurnOutput, ExamSpec, ExamSubmission, Veredict},
    },
};

pub enum AgentRequest {
    RunTurn {
        prompt: String,
        context_files: Vec<String>,
        cancel_rx: watch::Receiver<bool>,
    },
    ChangeModel(String),
    Cancel,
    Shutdown,
    GenerateQuestion,
    EvaluateAnswer,
    ResetContext,
}

pub enum AgentEvent {
    Started,
    Cancelled,
    AskConfirmation {
        command: String,
        responder: oneshot::Sender<bool>,
    },
    AskToolQuestions {
        questions: Vec<ToolQuestion>,
        responder: oneshot::Sender<QuestionAnswerType>,
    },
    ReasoningDelta(String),
    Delta(String),
    ToolCall(String),
    ToolOutput(String),
    Finished(AgentTurnOutput),
    AskExam {
        questions: ExamSpec,
        responder: oneshot::Sender<ExamSubmission>,
    },
    VeredictReady(Veredict),
    Error(String),
}

#[derive(Debug, Deserialize)]
pub struct ToolQuestion {
    pub title: String,
    pub options: Vec<String>,
}

#[derive(Debug)]
pub enum QuestionAnswerType {
    responses(Vec<String>),
    cancell,
}

pub fn to_response_string(titles: Vec<String>, answers: Vec<String>) -> String {
    titles
        .iter()
        .zip(answers)
        .enumerate()
        .map(|(i, (title, answer))| format!("Question {}: {}. Answer:{}\n", i, title, answer))
        .collect()
}

pub async fn wait_for_cancel(cancel_rx: &mut watch::Receiver<bool>) {
    loop {
        if *cancel_rx.borrow() {
            return;
        }
        if cancel_rx.changed().await.is_err() {
            return;
        }
    }
}
