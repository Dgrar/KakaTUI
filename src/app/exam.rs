use crate::app::App;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Clone, Deserialize)]
pub enum QuestionType {
    Submit,
    OneCorrect(([String; 4], usize)),
    MultipleElection(([String; 4], Vec<usize>)),
    ShortAnswer,
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
pub struct Question {
    pub question: String,
    pub question_type: QuestionType,
}

impl Question {
    pub fn option_count(&self) -> usize {
        match &self.question_type {
            QuestionType::OneCorrect((options, _))
            | QuestionType::MultipleElection((options, _)) => options.len(),
            QuestionType::ShortAnswer => 0,
            QuestionType::Submit => 2,
        }
    }
}

#[derive(Debug, Default, PartialEq, Clone, Serialize)]
pub enum ExamAnswer {
    #[default]
    None,
    OneAnswer(usize),
    MultipleElection(Vec<usize>),
    ShortAnswer(String),
}

impl<'a> App<'a> {
    pub fn submit_exam(&mut self) -> f32 {
        let score = self
            .questions
            .iter()
            .zip(&self.answers)
            .map(
                |(question, answer)| match (&question.question_type, answer) {
                    (
                        QuestionType::OneCorrect((_, correct_idx)),
                        ExamAnswer::OneAnswer(answer_idx),
                    ) => {
                        if correct_idx == answer_idx {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    (
                        QuestionType::MultipleElection((_, correct_idxs)),
                        ExamAnswer::MultipleElection(answer_idxs),
                    ) => {
                        let matches = (0..4)
                            .filter(|idx| correct_idxs.contains(idx) == answer_idxs.contains(idx))
                            .count();

                        matches as f32 * 0.25
                    }

                    _ => 0.0,
                },
            )
            .sum::<f32>();

        score / (self.answers.len() - 1) as f32 * 10.0
    }
}
