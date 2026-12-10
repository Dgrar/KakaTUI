use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::agent::prompts::SYSTEM_PROMPT;

pub const DEFAULT_MODEL: &str = "openrouter/free";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatMessage {
    User { content: String },
    Assistant { content: String },
    ToolCall { name: String, raw: String },
    ToolResult { name: String, content: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WireMessage {
    pub role: Role,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct ContextInfo {
    pub system_prompt: String,
    pub messages: Vec<ChatMessage>,
    pub session_summary: Option<String>,
    pub model: String,
}

impl ContextInfo {
    pub fn new(root: &Path, model: impl Into<String>) -> Self {
        let system_prompt = format!(
            "{SYSTEM_PROMPT}\nDirectorio de trabajo actual: {}",
            root.display()
        );

        Self {
            system_prompt,
            messages: Vec::new(),
            session_summary: None,
            model: model.into(),
        }
    }
    // impl Into<String> transforma cualquier objeto en un string sin necesidad de to_string en el cuerpo
    pub fn push_user(&mut self, content: impl Into<String>) {
        self.messages.push(ChatMessage::User {
            content: content.into(),
        });
    }

    pub fn push_agent(&mut self, content: impl Into<String>) {
        self.messages.push(ChatMessage::Assistant {
            content: content.into(),
        });
    }

    pub fn push_tool_call(&mut self, name: impl Into<String>, raw: impl Into<String>) {
        self.messages.push(ChatMessage::ToolCall {
            name: name.into(),
            raw: raw.into(),
        });
    }

    pub fn push_tool_result(&mut self, name: impl Into<String>, content: impl Into<String>) {
        self.messages.push(ChatMessage::ToolResult {
            name: name.into(),
            content: content.into(),
        });
    }

    pub fn to_wire_messages(&self) -> Vec<WireMessage> {
        let mut system = self.system_prompt.clone();
        if let Some(summary) = &self.session_summary {
            system.push_str("\n\nResumen de la conversación previa:\n");
            system.push_str(summary);
        }

        let mut out = Vec::with_capacity(self.messages.len() + 1);
        out.push(WireMessage {
            role: Role::System,
            content: system,
        });

        for message in &self.messages {
            out.push(match message {
                ChatMessage::User { content } => WireMessage {
                    role: Role::User,
                    content: content.clone(),
                },
                ChatMessage::Assistant { content } => WireMessage {
                    role: Role::Assistant,
                    content: content.clone(),
                },
                ChatMessage::ToolCall { raw, .. } => WireMessage {
                    role: Role::Assistant,
                    content: raw.clone(),
                },
                ChatMessage::ToolResult { name, content } => WireMessage {
                    role: Role::User,
                    content: format!("Resultado de la herramienta `{name}`:\n{content}"),
                },
            });
        }

        out
    }

    pub fn clear(&mut self) {
        self.messages.clear();
        self.session_summary = None;
    }

    pub fn set_model(&mut self, model: impl Into<String>) {
        self.model = model.into();
    }
}

pub fn model_from_env() -> String {
    std::env::var("OPENROUTER_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string())
}

pub fn build_user_content(prompt: &str, context_files: &[String]) -> String {
    if context_files.is_empty() {
        return prompt.to_string();
    }

    let mut content = String::from(prompt);
    content.push_str("\n\nArchivos de contexto:\n");
    for file in context_files {
        content.push_str("- ");
        content.push_str(file);
        content.push('\n');
    }
    content
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> ContextInfo {
        ContextInfo::new(Path::new("/tmp/kakatui"), DEFAULT_MODEL)
    }

    #[test]
    fn roles_serialize_lowercase() {
        assert_eq!(serde_json::to_string(&Role::System).unwrap(), "\"system\"");
        assert_eq!(serde_json::to_string(&Role::User).unwrap(), "\"user\"");
        assert_eq!(
            serde_json::to_string(&Role::Assistant).unwrap(),
            "\"assistant\""
        );
    }

    #[test]
    fn system_prompt_is_first_and_includes_cwd() {
        let mut ctx = context();
        ctx.push_user("hola");

        let wire = ctx.to_wire_messages();

        assert_eq!(wire.len(), 2);
        assert_eq!(wire[0].role, Role::System);
        assert!(wire[0].content.contains("Directorio de trabajo actual"));
        assert_eq!(wire[1].role, Role::User);
        assert_eq!(wire[1].content, "hola");
    }

    #[test]
    fn agent_message_maps_to_assistant() {
        let mut ctx = context();
        ctx.push_agent("respuesta");

        let wire = ctx.to_wire_messages();

        assert_eq!(wire[1].role, Role::Assistant);
        assert_eq!(wire[1].content, "respuesta");
    }

    #[test]
    fn tool_call_maps_to_assistant_with_raw_json() {
        let mut ctx = context();
        let raw = r#"{"name":"read","arguments":{"path":"Cargo.toml"}}"#;
        ctx.push_tool_call("read", raw);

        let wire = ctx.to_wire_messages();

        assert_eq!(wire[1].role, Role::Assistant);
        assert_eq!(wire[1].content, raw);
    }

    #[test]
    fn tool_result_maps_to_user_and_mentions_tool() {
        let mut ctx = context();
        ctx.push_tool_result("read", "1: hola");

        let wire = ctx.to_wire_messages();

        assert_eq!(wire[1].role, Role::User);
        assert!(
            wire[1]
                .content
                .contains("Resultado de la herramienta `read`")
        );
        assert!(wire[1].content.contains("1: hola"));
    }

    #[test]
    fn tool_call_and_result_stay_paired_and_ordered() {
        let mut ctx = context();
        ctx.push_user("lee Cargo.toml");
        ctx.push_tool_call(
            "read",
            r#"{"name":"read","arguments":{"path":"Cargo.toml"}}"#,
        );
        ctx.push_tool_result("read", "contenido");

        let wire = ctx.to_wire_messages();

        assert_eq!(wire.len(), 4);
        assert_eq!(wire[1].role, Role::User);
        assert_eq!(wire[2].role, Role::Assistant);
        assert_eq!(wire[3].role, Role::User);
    }

    #[test]
    fn clear_empties_history_and_summary() {
        let mut ctx = context();
        ctx.push_user("hola");
        ctx.session_summary = Some("resumen".to_string());

        ctx.clear();

        assert!(ctx.messages.is_empty());
        assert!(ctx.session_summary.is_none());
        assert_eq!(ctx.to_wire_messages().len(), 1);
    }

    #[test]
    fn summary_is_injected_into_system_message() {
        let mut ctx = context();
        ctx.session_summary = Some("el usuario se llama Roberto".to_string());
        ctx.push_user("¿cómo me llamo?");

        let wire = ctx.to_wire_messages();

        assert_eq!(wire[0].role, Role::System);
        assert!(
            wire[0]
                .content
                .contains("Resumen de la conversación previa")
        );
        assert!(wire[0].content.contains("el usuario se llama Roberto"));
    }

    #[test]
    fn set_model_updates_model() {
        let mut ctx = context();
        ctx.set_model("openrouter/test");

        assert_eq!(ctx.model, "openrouter/test");
    }

    #[test]
    fn build_user_content_appends_context_files() {
        let content = build_user_content("mira esto", &["src/main.rs".into(), "Cargo.toml".into()]);

        assert!(content.starts_with("mira esto"));
        assert!(content.contains("Archivos de contexto"));
        assert!(content.contains("- src/main.rs"));
        assert!(content.contains("- Cargo.toml"));
    }

    #[test]
    fn build_user_content_without_files_returns_prompt() {
        assert_eq!(build_user_content("solo prompt", &[]), "solo prompt");
    }
}
