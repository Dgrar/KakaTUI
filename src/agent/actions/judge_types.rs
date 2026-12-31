use std::{env, time::Duration};

use async_trait::async_trait;
use color_eyre::eyre::{Context, Result, eyre};
use reqwest::{
    Client,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    agent::traits::Judge,
    app::{
        exam::ExamAnswer,
        types::{
            ExamContext, ExamQuestion, ExamQuestionKind, ExamRequest, ExamResult, ExamSpec,
            ExamSubmission, Veredict,
        },
    },
};

const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
const MAX_JUDGE_DIFF_CHARS: usize = 1000;

#[derive(Debug, Clone)]
pub struct OpenRouterJudge {
    client: Client,
    model: String,
}

impl OpenRouterJudge {
    pub fn new(client: Client, model: impl Into<String>) -> Self {
        Self {
            client,
            model: model.into(),
        }
    }

    pub fn with_model(client: Client, model: impl Into<String>) -> Self {
        Self::new(client, model)
    }

    async fn call_model_json(&self, system: &str, user: &str) -> Result<Value> {
        let _ = dotenvy::dotenv();
        let api_key = env::var("OPENROUTER_KEY")
            .wrap_err("No existe OPENROUTER_KEY en el entorno (crea un .env o expórtala)")?;

        let body = json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
            "stream": false,
        });

        let response = self
            .client
            .post(OPENROUTER_URL)
            .timeout(Duration::from_secs(120))
            .header(AUTHORIZATION, format!("Bearer {api_key}"))
            .header(CONTENT_TYPE, "application/json")
            .header("X-Title", "kakatui-judge")
            .body(serde_json::to_vec(&body).wrap_err("No se pudo serializar el cuerpo")?)
            .send()
            .await
            .wrap_err("Error de red al contactar OpenRouter")?;

        if !response.status().is_success() {
            let status = response.status();
            let raw = response.text().await?;
            return Err(eyre!("OpenRouter respondió {status}: {raw}"));
        }

        let value: Value = response.json().await?;
        if let Some(err) = value.get("error") {
            return Err(eyre!("Error del juez: {err}"));
        }

        let content = value["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| eyre!("La respuesta del juez no contiene contenido"))?;
        parse_json_content(content)
    }
}
#[async_trait]
impl Judge for OpenRouterJudge {
    async fn generate_exam(
        &mut self,
        context: &ExamContext,
        request: &ExamRequest,
    ) -> Result<ExamSpec> {
        let question_count = if request.question_count == 0 {
            3
        } else {
            request.question_count.clamp(1, 5)
        };

        let system = "Eres un juez de exámenes de programación. Generas un examen corto y objetivo sobre el trabajo descrito. \
Responde SOLO con un objeto JSON válido, sin Markdown ni texto adicional. \
Cada pregunta una_correct debe tener exactamente 4 opciones y correct_index entre 0 y 3. \
Cada pregunta multiple debe tener exactamente 4 opciones y correct_indices no vacío. \
Cada pregunta short debe incluir una rubric breve de corrección. \
Esquema: {\"questions\":[{\"title\":\"...\",\"kind\":\"one_correct\",\"options\":[\"...\",\"...\",\"...\",\"...\"],\"correct_index\":0},{\"title\":\"...\",\"kind\":\"multiple\",\"options\":[\"...\",\"...\",\"...\",\"...\"],\"correct_indices\":[0,2]},{\"title\":\"...\",\"kind\":\"short\",\"rubric\":\"...\"}]}";

        let mut user = format!(
            "Genera exactamente {question_count} preguntas.\n\nContexto del trabajo:\n{}",
            context.prompt_summary
        );
        if let Some(topic) = &request.topic {
            user.push_str(&format!("\nTema a evaluar: {topic}"));
        }
        if let Some(reason) = &request.reason {
            user.push_str(&format!("\nMotivo del examen: {reason}"));
        }
        if !context.changes.is_empty() {
            user.push_str("\n\nCambios realizados:");
            for change in &context.changes {
                user.push_str(&format!("\n- {}: {}", change.path, change.summary));
                if !change.diff.is_empty() {
                    let diff: String = change.diff.chars().take(MAX_JUDGE_DIFF_CHARS).collect();
                    user.push_str(&format!("\nDiff:\n{diff}"));
                }
            }
        }

        let mut last_error = String::new();
        for attempt in 0..2 {
            let parsed = match self.call_model_json(system, &user).await {
                Ok(value) => parse_exam_spec(value).and_then(|mut spec| {
                    spec.questions.truncate(question_count);
                    validate_exam_spec(&spec)?;
                    Ok(spec)
                }),
                Err(err) => Err(err),
            };

            match parsed {
                Ok(spec) => return Ok(spec),
                Err(err) => {
                    last_error = err.to_string();
                    if attempt == 0 {
                        user.push_str(&format!(
                            "\n\nTu respuesta anterior no fue válida: {last_error}. \
                             Devuelve SOLO el objeto JSON del esquema, sin Markdown. \
                             kind debe ser exactamente \"one_correct\", \"multiple\" o \"short\"; \
                             las objetivas deben tener exactamente 4 opciones."
                        ));
                    }
                }
            }
        }

        Err(eyre!(
            "El juez no devolvió un examen JSON válido tras reintentar: {last_error}"
        ))
    }

    async fn evaluate_exam(
        &mut self,
        spec: &ExamSpec,
        submission: &ExamSubmission,
    ) -> Result<ExamResult> {
        let mut verdicts: Vec<Option<Veredict>> = vec![None; spec.questions.len()];
        let mut short_indices = Vec::new();

        for (index, question) in spec.questions.iter().enumerate() {
            let answer = submission.answers.get(index);
            match &question.kind {
                ExamQuestionKind::Short { rubric: _ } => short_indices.push(index),
                _ => verdicts[index] = Some(grade_objective(question, answer)),
            }
        }

        if !short_indices.is_empty() {
            let evaluated = self
                .evaluate_short_answers(spec, submission, &short_indices)
                .await?;
            for (index, verdict) in evaluated {
                verdicts[index] = Some(verdict);
            }
        }

        let verdicts: Vec<Veredict> = verdicts
            .into_iter()
            .enumerate()
            .map(|(index, verdict)| {
                verdict.unwrap_or_else(|| Veredict::NeedsImprovement {
                    feedback: format!("Pregunta {} sin evaluar", index + 1),
                    points: 0.0,
                })
            })
            .collect();

        let score = if verdicts.is_empty() {
            0.0
        } else {
            verdicts.iter().map(verdict_points).sum::<f32>() / verdicts.len() as f32
        };
        let passed = score >= 0.5;

        let failures: Vec<String> = verdicts
            .iter()
            .enumerate()
            .filter(|(_, verdict)| verdict_points(verdict) < 1.0)
            .map(|(index, verdict)| format!("P{}: {}", index + 1, verdict_feedback(verdict)))
            .collect();
        let feedback = if failures.is_empty() {
            format!(
                "Aprobado con {:.1}/10. Todas las respuestas son correctas.",
                score * 10.0
            )
        } else if passed {
            format!(
                "Aprobado con {:.1}/10. A mejorar: {}",
                score * 10.0,
                failures.join("; ")
            )
        } else {
            format!(
                "No aprobado ({:.1}/10). Debes repasar: {}",
                score * 10.0,
                failures.join("; ")
            )
        };

        Ok(ExamResult {
            score,
            passed,
            feedback,
            verdicts,
        })
    }
}

impl OpenRouterJudge {
    async fn evaluate_short_answers(
        &self,
        spec: &ExamSpec,
        submission: &ExamSubmission,
        short_indices: &[usize],
    ) -> Result<Vec<(usize, Veredict)>> {
        let system = "Eres un juez que corrige respuestas cortas de programación. \
Responde SOLO con JSON válido: {\"evaluations\":[{\"index\":0,\"points\":0.8,\"feedback\":\"...\"}]}. \
points está entre 0 y 1. index es el número de pregunta que te doy.";

        let mut user = String::from("Evalúa estas respuestas cortas:");
        for &index in short_indices {
            let Some(question) = spec.questions.get(index) else {
                continue;
            };
            let rubric = match &question.kind {
                ExamQuestionKind::Short { rubric } => rubric.as_str(),
                _ => continue,
            };
            let answer = submission
                .answers
                .get(index)
                .map(answer_to_string)
                .unwrap_or_default();
            user.push_str(&format!(
                "\n- index={index}\nPregunta: {}\nRúbrica: {rubric}\nRespuesta del usuario: {answer}",
                question.title
            ));
        }

        let value = self.call_model_json(system, &user).await?;
        let parsed: ShortEvaluations = serde_json::from_value(value)
            .wrap_err("El juez no devolvió evaluaciones JSON válidas")?;

        Ok(parsed
            .evaluations
            .into_iter()
            .map(|evaluation| {
                let points = evaluation.points.clamp(0.0, 1.0);
                let verdict = if points >= 0.5 {
                    Veredict::Approved {
                        reason: evaluation.feedback,
                        points,
                    }
                } else {
                    Veredict::NeedsImprovement {
                        feedback: evaluation.feedback,
                        points,
                    }
                };
                (evaluation.index, verdict)
            })
            .collect())
    }
}

#[derive(Debug, Deserialize)]
struct ShortEvaluations {
    evaluations: Vec<ShortEvaluation>,
}

#[derive(Debug, Deserialize)]
struct ShortEvaluation {
    index: usize,
    points: f32,
    feedback: String,
}

fn parse_exam_spec(mut value: Value) -> Result<ExamSpec> {
    normalize_exam_spec_value(&mut value);
    serde_json::from_value(value)
        .map_err(|e| eyre!("El juez no devolvió un examen JSON válido: {e}"))
}

fn normalize_exam_spec_value(value: &mut Value) {
    let Some(questions) = value.get_mut("questions").and_then(Value::as_array_mut) else {
        return;
    };

    for question in questions {
        let Some(object) = question.as_object_mut() else {
            continue;
        };

        rename_json_field(object, "question", "title");
        rename_json_field(object, "choices", "options");
        rename_json_field(object, "correct_idx", "correct_index");
        rename_json_field(object, "answer_index", "correct_index");
        rename_json_field(object, "correct_indexes", "correct_indices");
        rename_json_field(object, "correct", "correct_indices");
        rename_json_field(object, "correct_answers", "correct_indices");
        rename_json_field(object, "evaluation_criteria", "rubric");
        rename_json_field(object, "criteria", "rubric");

        if let Some(kind) = object.get("kind").and_then(Value::as_str).map(ToString::to_string) {
            let normalized = match kind.trim().to_lowercase().as_str() {
                "una_correct" | "single" | "single_choice" | "one_correct_answer" | "one" => {
                    "one_correct"
                }
                "multiple_choice" | "multiple_election" | "multi" => "multiple",
                "short_answer" | "free_text" | "open" => "short",
                _ => kind.trim(),
            };
            object.insert("kind".to_string(), Value::String(normalized.to_string()));
        }
    }
}

fn rename_json_field(object: &mut serde_json::Map<String, Value>, from: &str, to: &str) {
    if !object.contains_key(to) {
        if let Some(value) = object.remove(from) {
            object.insert(to.to_string(), value);
        }
    }
}

fn parse_json_content(content: &str) -> Result<Value> {
    let content = content.trim();
    if let Ok(value) = serde_json::from_str::<Value>(content) {
        return Ok(value);
    }

    let unfenced = content
        .strip_prefix("```json")
        .or_else(|| content.strip_prefix("```"))
        .and_then(|rest| rest.strip_suffix("```"))
        .map(str::trim)
        .unwrap_or(content);

    if let Ok(value) = serde_json::from_str::<Value>(unfenced) {
        return Ok(value);
    }

    let start = unfenced
        .find('{')
        .ok_or_else(|| eyre!("La respuesta del juez no contiene JSON"))?;
    let end = unfenced
        .rfind('}')
        .ok_or_else(|| eyre!("La respuesta del juez no contiene JSON"))?;
    serde_json::from_str(&unfenced[start..=end]).wrap_err("JSON del juez inválido")
}

fn validate_exam_spec(spec: &ExamSpec) -> Result<()> {
    if spec.questions.is_empty() {
        return Err(eyre!("El examen generado no contiene preguntas"));
    }

    for (index, question) in spec.questions.iter().enumerate() {
        if question.title.trim().is_empty() {
            return Err(eyre!("La pregunta {} no tiene título", index + 1));
        }

        match &question.kind {
            ExamQuestionKind::OneCorrect {
                options,
                correct_index,
            } => {
                validate_objective_options(index, options)?;
                if *correct_index >= options.len() {
                    return Err(eyre!(
                        "La pregunta {} tiene un correct_index fuera de rango",
                        index + 1
                    ));
                }
            }
            ExamQuestionKind::Multiple {
                options,
                correct_indices,
            } => {
                validate_objective_options(index, options)?;
                if correct_indices.is_empty() || correct_indices.iter().any(|i| *i >= options.len())
                {
                    return Err(eyre!(
                        "La pregunta {} tiene correct_indices inválidos",
                        index + 1
                    ));
                }
                let mut sorted = correct_indices.clone();
                sorted.sort_unstable();
                sorted.dedup();
                if sorted.len() != correct_indices.len() {
                    return Err(eyre!(
                        "La pregunta {} tiene correct_indices duplicados",
                        index + 1
                    ));
                }
            }
            ExamQuestionKind::Short { rubric } => {
                if rubric.trim().is_empty() {
                    return Err(eyre!("La pregunta {} no tiene rúbrica", index + 1));
                }
            }
        }
    }

    Ok(())
}

fn validate_objective_options(question_index: usize, options: &[String]) -> Result<()> {
    if options.len() != 4 {
        return Err(eyre!(
            "La pregunta {} debe tener exactamente 4 opciones",
            question_index + 1
        ));
    }
    if options.iter().any(|option| option.trim().is_empty()) {
        return Err(eyre!(
            "La pregunta {} contiene una opción vacía",
            question_index + 1
        ));
    }
    Ok(())
}

fn grade_objective(question: &ExamQuestion, answer: Option<&ExamAnswer>) -> Veredict {
    match &question.kind {
        ExamQuestionKind::OneCorrect {
            options,
            correct_index,
        } => match answer {
            Some(ExamAnswer::OneAnswer(answer_idx)) if answer_idx == correct_index => {
                Veredict::Approved {
                    reason: "Correcta".to_string(),
                    points: 1.0,
                }
            }
            Some(_) => Veredict::NeedsImprovement {
                feedback: format!(
                    "Incorrecta. La correcta es: {}",
                    options
                        .get(*correct_index)
                        .map(String::as_str)
                        .unwrap_or("?")
                ),
                points: 0.0,
            },
            None => Veredict::NeedsImprovement {
                feedback: format!(
                    "Sin responder. La correcta es: {}",
                    options
                        .get(*correct_index)
                        .map(String::as_str)
                        .unwrap_or("?")
                ),
                points: 0.0,
            },
        },
        ExamQuestionKind::Multiple {
            options,
            correct_indices,
        } => match answer {
            Some(ExamAnswer::MultipleElection(answer_indices)) => {
                let matches = (0..options.len())
                    .filter(|idx| correct_indices.contains(idx) == answer_indices.contains(idx))
                    .count();
                let points = matches as f32 / options.len() as f32;
                if points >= 1.0 {
                    Veredict::Approved {
                        reason: "Correcta".to_string(),
                        points,
                    }
                } else {
                    let correct: Vec<&str> = correct_indices
                        .iter()
                        .filter_map(|idx| options.get(*idx).map(String::as_str))
                        .collect();
                    Veredict::NeedsImprovement {
                        feedback: format!("Parcial. Correctas: {}", correct.join(", ")),
                        points,
                    }
                }
            }
            _ => Veredict::NeedsImprovement {
                feedback: "Sin responder o respuesta no válida".to_string(),
                points: 0.0,
            },
        },
        ExamQuestionKind::Short { .. } => Veredict::NeedsImprovement {
            feedback: "Pendiente de evaluación por el juez".to_string(),
            points: 0.0,
        },
    }
}

fn verdict_points(verdict: &Veredict) -> f32 {
    match verdict {
        Veredict::Approved { points, .. } => *points,
        Veredict::NeedsImprovement { points, .. } => *points,
    }
}

fn verdict_feedback(verdict: &Veredict) -> &str {
    match verdict {
        Veredict::Approved { reason, .. } => reason,
        Veredict::NeedsImprovement { feedback, .. } => feedback,
    }
}

fn answer_to_string(answer: &ExamAnswer) -> String {
    match answer {
        ExamAnswer::None => String::new(),
        ExamAnswer::OneAnswer(index) => format!("Opción {index}"),
        ExamAnswer::MultipleElection(indices) => {
            let parts: Vec<String> = indices.iter().map(|i| i.to_string()).collect();
            format!("Opciones {}", parts.join(", "))
        }
        ExamAnswer::ShortAnswer(text) => text.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_correct() -> ExamQuestion {
        ExamQuestion {
            title: "¿Capital?".to_string(),
            kind: ExamQuestionKind::OneCorrect {
                options: vec![
                    "Madrid".to_string(),
                    "París".to_string(),
                    "Roma".to_string(),
                    "Berlín".to_string(),
                ],
                correct_index: 1,
            },
        }
    }

    #[test]
    fn grades_one_correct() {
        let question = one_correct();
        assert_eq!(
            verdict_points(&grade_objective(&question, Some(&ExamAnswer::OneAnswer(1)))),
            1.0
        );
        assert_eq!(
            verdict_points(&grade_objective(&question, Some(&ExamAnswer::OneAnswer(0)))),
            0.0
        );
        assert_eq!(verdict_points(&grade_objective(&question, None)), 0.0);
    }

    #[test]
    fn grades_multiple_with_partial_credit() {
        let question = ExamQuestion {
            title: "¿Cuáles son pares?".to_string(),
            kind: ExamQuestionKind::Multiple {
                options: vec![
                    "1".to_string(),
                    "2".to_string(),
                    "3".to_string(),
                    "4".to_string(),
                ],
                correct_indices: vec![1, 3],
            },
        };

        let verdict = grade_objective(&question, Some(&ExamAnswer::MultipleElection(vec![1])));
        assert_eq!(verdict_points(&verdict), 0.75);
    }

    #[test]
    fn validates_exam_spec() {
        let valid = ExamSpec {
            questions: vec![one_correct()],
        };
        assert!(validate_exam_spec(&valid).is_ok());

        let invalid = ExamSpec {
            questions: vec![ExamQuestion {
                title: "¿?".to_string(),
                kind: ExamQuestionKind::OneCorrect {
                    options: vec!["A".to_string(), "B".to_string()],
                    correct_index: 0,
                },
            }],
        };
        assert!(validate_exam_spec(&invalid).is_err());
    }

    #[test]
    fn parses_embedded_json_content() {
        let value = parse_json_content("Aquí: {\"questions\":[]} gracias").unwrap();
        assert_eq!(value["questions"], json!([]));
    }

    #[test]
    fn parses_exam_spec_with_judge_aliases() {
        let value: Value = serde_json::from_str(
            r#"{"questions":[
                {"question":"¿Capital?","kind":"una_correct","choices":["Madrid","París","Roma","Berlín"],"correct_idx":1},
                {"question":"¿Pares?","kind":"multiple_choice","choices":["1","2","3","4"],"correct_indices":[1,3]},
                {"question":"¿Por qué?","kind":"short_answer","rubric":"Menciona X"}
            ]}"#,
        )
        .unwrap();
        let spec = parse_exam_spec(value).unwrap();

        assert_eq!(spec.questions.len(), 3);
        assert!(matches!(
            spec.questions[0].kind,
            ExamQuestionKind::OneCorrect { correct_index: 1, .. }
        ));
        assert!(matches!(
            spec.questions[1].kind,
            ExamQuestionKind::Multiple { ref correct_indices, .. } if correct_indices == &[1, 3]
        ));
        assert!(matches!(
            spec.questions[2].kind,
            ExamQuestionKind::Short { .. }
        ));
        assert!(validate_exam_spec(&spec).is_ok());
    }
}
