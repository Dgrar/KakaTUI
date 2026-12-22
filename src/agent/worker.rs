use tokio::sync::{
    mpsc::{UnboundedReceiver, UnboundedSender},
    oneshot,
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
    AskConfirmation {
        command: String,
        responder: oneshot::Sender<bool>,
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
