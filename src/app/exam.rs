#[derive(Debug, PartialEq, Clone)]
pub enum QuestionType {
    OneCorrect([String; 4]),
    MultipleElection([String; 4]),
    ShortAnswer,
}

#[derive(Debug, PartialEq, Clone)]
pub struct Question {
    pub question: String,
    pub question_type: QuestionType,
}

impl Question {
    pub fn option_count(&self) -> usize {
        match &self.question_type {
            QuestionType::OneCorrect(options) | QuestionType::MultipleElection(options) => {
                options.len()
            }
            QuestionType::ShortAnswer => 0,
        }
    }
}

#[derive(Debug, Default, PartialEq, Clone)]
pub enum ExamAnswer {
    #[default]
    None,
    OneAnswer(usize),
    MultipleElection(Vec<usize>),
    ShortAnswer(String),
}
