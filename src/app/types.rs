use serde::{Deserialize, Serialize};

use super::exam::ExamAnswer;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChange {
    pub path: String,
    pub diff: String,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MissionStatus {
    Completed,
    Incomplete,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentTurnOutput {
    pub reply: String,
    pub changes: Vec<FileChange>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamContext {
    pub prompt_summary: String,
    pub changes: Vec<FileChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Veredict {
    Approved { reason: String, points: f32 },
    NeedsImprovement { feedback: String, points: f32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamRequest {
    pub reason: Option<String>,
    pub topic: Option<String>,
    pub question_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamSpec {
    pub questions: Vec<ExamQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamQuestion {
    #[serde(alias = "question")]
    pub title: String,
    #[serde(flatten)]
    pub kind: ExamQuestionKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExamQuestionKind {
    OneCorrect {
        #[serde(alias = "choices")]
        options: Vec<String>,
        #[serde(alias = "correct_idx", alias = "answer_index")]
        correct_index: usize,
    },
    Multiple {
        #[serde(alias = "choices")]
        options: Vec<String>,
        #[serde(
            alias = "correct_indexes",
            alias = "correct",
            alias = "correct_answers"
        )]
        correct_indices: Vec<usize>,
    },
    Short {
        #[serde(alias = "evaluation_criteria", alias = "criteria")]
        rubric: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct ExamSubmission {
    pub answers: Vec<ExamAnswer>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExamResult {
    pub score: f32,
    pub passed: bool,
    pub feedback: String,
    pub verdicts: Vec<Veredict>,
}
