use async_trait::async_trait;
use color_eyre::eyre::Result;
use reqwest::Client;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    agent::{context::ContextInfo, worker::AgentEvent},
    app::types::{ExamContext, ExamRequest, ExamResult, ExamSpec, ExamSubmission},
};

#[async_trait]
pub trait CodingAgent {
    async fn run_turn(
        &mut self,
        context: &ContextInfo,
        client: &Client,
        events: &UnboundedSender<AgentEvent>,
    ) -> Result<String>;
}

#[async_trait]
pub trait Judge {
    async fn generate_exam(
        &mut self,
        context: &ExamContext,
        request: &ExamRequest,
    ) -> Result<ExamSpec>;

    async fn evaluate_exam(
        &mut self,
        spec: &ExamSpec,
        submission: &ExamSubmission,
    ) -> Result<ExamResult>;
}
