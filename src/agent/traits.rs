use async_trait::async_trait;
use color_eyre::eyre::Result;
use futures::channel::mpsc::UnboundedSender;

use crate::app::{
    ExamAnswer,
    exam::Question,
    types::{AgentTurnOutput, ExamContext, Veredict},
};
#[async_trait]
pub trait CodingAgent {
    async fn run_turn(
        &mut self,
        prompt: &str,
        context_files: &[String],
    ) -> &UnboundedSender<AgentTurnOutput>;
}
#[async_trait]
pub trait Judge {
    async fn generate_question(&mut self, context: &ExamContext) -> Result<Question>;

    async fn evaluate_answer(&mut self, question: Question, answer: &str) -> Result<Veredict>;
}
