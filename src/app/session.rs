use std::fs;

use crate::app::{App, Mode, QuestionType};
use color_eyre::eyre::{Context, ContextCompat, Result};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct SessionOut {
    mode: Mode,
    repo_label: String,
    active_exam: Vec<QuestionInformation>,
    current_grade: Option<f32>,
}

#[derive(Serialize, Deserialize)]
struct QuestionInformation {
    question: String,
    question_type: QuestionType,
}

impl App {
    pub fn create_session_state(&self) -> Result<()> {
        let questions_info = self
            .questions
            .iter()
            .map(|q| QuestionInformation {
                question: q.question.clone(),
                question_type: q.question_type.clone(),
            })
            .collect();

        let current_dir = self.current_dir.to_str().wrap_err_with(|| {
            format!("Error al convertir ruta '{:?}' a texto", self.current_dir)
        })?;

        let session_out = SessionOut {
            mode: self.mode,
            repo_label: current_dir.to_string(),
            active_exam: questions_info,
            current_grade: self.current_grade,
        };

        let json_path = self.current_dir.join(".kakatui").join("session_info.json");

        let mut pretty_json = serde_json::to_string_pretty(&session_out)
            .wrap_err("Error al serializar el estado de la sesión a JSON")?;
        pretty_json.push('\n');

        fs::write(&json_path, pretty_json)
            .wrap_err_with(|| format!("Error al escribir en '{:?}'", json_path))?;

        Ok(())
    }
}
