use serde::Deserialize;
use tokio::sync::{
    mpsc::{UnboundedReceiver, UnboundedSender},
    oneshot, watch,
};

use crate::{
    agent::traits::{CodingAgent, Judge},
    app::{
        exam::Question,
        types::{AgentTurnOutput, Veredict},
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
    QuestionReady(Question),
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
