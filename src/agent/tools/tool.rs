use serde::{Deserialize, Serialize};
use serde_json::from_str;

use crate::agent::worker::ToolQuestion;

#[derive(Debug, Deserialize)]
#[serde(tag = "name", content = "arguments", rename_all = "snake_case")]
pub enum ToolArgs {
    Read {
        path: String,
        start_line: Option<usize>,
        end_line: Option<usize>,
    },
    Shell {
        cmd: String,
        args: Vec<String>,
        timeout_secs: Option<u64>,
    },
    Write {
        path: String,
        content: String,
    },
    Questions {
        questions: Vec<ToolQuestion>,
    },
    #[serde(rename = "exam")]
    CreateExam {
        reason: Option<String>,
        topic: Option<String>,
        question_count: Option<usize>,
    },
}

impl ToolArgs {
    pub fn name(&self) -> String {
        match self {
            ToolArgs::Read {
                path: _,
                start_line: _,
                end_line: _,
            } => "read".to_string(),
            ToolArgs::Shell {
                cmd: _,
                args: _,
                timeout_secs: _,
            } => "shell".to_string(),
            ToolArgs::Write {
                path: _,
                content: _,
            } => "write".to_string(),
            Self::Questions { questions: _ } => "questions".to_string(),
            Self::CreateExam {
                reason: _,
                topic: _,
                question_count: _,
            } => "exam".to_string(),
        }
    }

    pub fn label(&self) -> String {
        match self {
            ToolArgs::Read {
                path,
                start_line,
                end_line,
            } => match (start_line, end_line) {
                (Some(start), Some(end)) => format!("read {path} (lines {start}-{end})"),
                (Some(start), None) => format!("read {path} (from line {start})"),
                (None, Some(end)) => format!("read {path} (up to line {end})"),
                (None, None) => format!("read {path}"),
            },
            ToolArgs::Shell {
                cmd,
                args,
                timeout_secs: _,
            } => format!("bash {cmd} args {}", args.join(" ")),
            ToolArgs::Write { path, content } => format!("Write {path}"),
            ToolArgs::Questions { questions } => questions
                .iter()
                .enumerate()
                .map(|(i, question)| {
                    format!(
                        "Question {}: {} Options: {}\n",
                        i + 1,
                        question.title,
                        question.options.join(", ")
                    )
                })
                .collect::<String>(),
            Self::CreateExam {
                reason,
                topic,
                question_count,
            } => format!(
                "Reason:{}. Topic:{}, question_count: {}",
                reason.clone().unwrap_or("None".to_string()),
                topic.clone().unwrap_or("None".to_string()),
                question_count.unwrap_or(5)
            ),
        }
    }

    pub async fn from_tool_call(message: &str) -> Option<ToolArgs> {
        let message = message.trim();

        if let Ok(args) = from_str::<ToolArgs>(message) {
            return Some(args);
        }

        let unfenced = message
            .strip_prefix("```json")
            .or_else(|| message.strip_prefix("```"))
            .and_then(|rest| rest.strip_suffix("```"))
            .map(str::trim)
            .unwrap_or(message);

        if let Ok(args) = from_str::<ToolArgs>(unfenced) {
            return Some(args);
        }

        let start = unfenced.find('{')?;
        let end = unfenced.rfind('}')?;
        from_str::<ToolArgs>(&unfenced[start..=end]).ok()
    }
}

#[derive(Serialize, Debug)]
pub struct ToolOutput {
    pub for_agent: String,
    pub for_tui: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_from_message() {
        // 1. JSON limpio (Con todos los campos)
        let msg_read = r#"{"name": "read", "arguments": {"path": "src/main.rs", "start_line": 1, "end_line": 20}}"#;
        let parsed = ToolArgs::from_tool_call(msg_read).await;
        assert!(matches!(
            parsed,
            Some(ToolArgs::Read {
                ref path,
                start_line: Some(1),
                end_line: Some(20)
            }) if path == "src/main.rs"
        ));

        // 2. JSON limpio (Sin campos opcionales)
        let msg_read_opt = r#"{"name": "read", "arguments": {"path": "Cargo.toml"}}"#;
        let parsed = ToolArgs::from_tool_call(msg_read_opt).await;
        assert!(matches!(
            parsed,
            Some(ToolArgs::Read {
                ref path,
                start_line: None,
                end_line: None
            }) if path == "Cargo.toml"
        ));

        // 3. Envuelto en bloque Markdown json
        let msg_md_json =
            "```json\n{\"name\": \"bash\", \"arguments\": {\"cmd\": \"cargo test\"}}\n```";
        let parsed = ToolArgs::from_tool_call(msg_md_json).await;
        assert!(matches!(
            parsed,
            Some(ToolArgs::Shell { ref cmd, ref args, ref timeout_secs }) if cmd == "cargo test"
        ));

        // 4. Envuelto en bloque markdown normal
        let msg_md_plain = "```\n{\"name\": \"bash\", \"arguments\": {\"cmd\": \"ls -la\"}}\n```";
        let parsed = ToolArgs::from_tool_call(msg_md_plain).await;
        assert!(matches!(
            parsed,
            Some(ToolArgs::Shell { ref cmd, ref args, ref timeout_secs }) if cmd == "ls -la"
        ));

        // 5. JSON incrustado dentro de texto normal
        let msg_chatty = "Aquí tienes el comando:\n{\"name\": \"bash\", \"arguments\": {\"cmd\": \"git status\"}}\nAvísame si falla.";
        let parsed = ToolArgs::from_tool_call(msg_chatty).await;
        assert!(matches!(
            parsed,
            Some(ToolArgs::Shell { ref cmd, ref args, ref timeout_secs }) if cmd == "git status"
        ));

        // Entradas inválidas -> None
        assert!(ToolArgs::from_tool_call("texto sin json").await.is_none());
        assert!(
            ToolArgs::from_tool_call(r#"{"name": "unknown", "arguments": {}}"#)
                .await
                .is_none()
        );
        assert!(
            ToolArgs::from_tool_call(r#"{"name":"bash"}"#)
                .await
                .is_none()
        );
    }

    #[tokio::test]
    async fn parses_questions_tool() {
        let msg = r#"{"name":"questions","arguments":{"questions":[{"title":"¿Qué base de datos usamos?","options":["PostgreSQL","MySQL"]}]}}"#;
        let parsed = ToolArgs::from_tool_call(msg).await;

        assert!(matches!(
            parsed,
            Some(ToolArgs::Questions { ref questions })
                if questions.len() == 1
                    && questions[0].title == "¿Qué base de datos usamos?"
                    && questions[0].options == ["PostgreSQL", "MySQL"]
        ));
        assert_eq!(parsed.unwrap().name(), "questions");
    }

    #[tokio::test]
    async fn parses_exam_tool() {
        let msg = r#"{"name":"exam","arguments":{"reason":"He cambiado la autenticación","topic":"login y sesiones","question_count":3}}"#;
        let parsed = ToolArgs::from_tool_call(msg).await;

        assert!(matches!(
            parsed,
            Some(ToolArgs::CreateExam {
                ref reason,
                ref topic,
                question_count: Some(3),
            }) if reason.as_deref() == Some("He cambiado la autenticación")
                && topic.as_deref() == Some("login y sesiones")
        ));
        assert_eq!(parsed.unwrap().name(), "exam");
    }
}
