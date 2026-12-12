use serde::Deserialize;

use crate::app::types::MissionStatus;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AgentResponse {
    pub status: MissionStatus,
    pub message: String,
}

impl AgentResponse {
    pub fn from_message(message: &str) -> Option<Self> {
        let message = message.trim();

        if let Ok(response) = serde_json::from_str::<AgentResponse>(message) {
            return Some(response);
        }

        let unfenced = message
            .strip_prefix("```json")
            .or_else(|| message.strip_prefix("```"))
            .and_then(|rest| rest.strip_suffix("```"))
            .map(str::trim)
            .unwrap_or(message);

        if let Ok(response) = serde_json::from_str::<AgentResponse>(unfenced) {
            return Some(response);
        }

        let start = unfenced.find('{')?;
        let end = unfenced.rfind('}')?;
        serde_json::from_str::<AgentResponse>(&unfenced[start..=end]).ok()
    }

    pub fn incomplete(message: impl Into<String>) -> Self {
        Self {
            status: MissionStatus::Incomplete,
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clean_json() {
        let response =
            AgentResponse::from_message(r#"{"status":"completed","message":"listo"}"#).unwrap();

        assert_eq!(response.status, MissionStatus::Completed);
        assert_eq!(response.message, "listo");
    }

    #[test]
    fn parses_incomplete_status() {
        let response =
            AgentResponse::from_message(r#"{"status":"incomplete","message":"falta info"}"#)
                .unwrap();

        assert_eq!(response.status, MissionStatus::Incomplete);
        assert_eq!(response.message, "falta info");
    }

    #[test]
    fn parses_fenced_json() {
        let raw = "```json\n{\"status\":\"completed\",\"message\":\"ok\"}\n```";

        let response = AgentResponse::from_message(raw).unwrap();

        assert_eq!(response.status, MissionStatus::Completed);
        assert_eq!(response.message, "ok");
    }

    #[test]
    fn parses_embedded_json() {
        let raw = "Aquí va:\n{\"status\":\"incomplete\",\"message\":\"dame más datos\"}\nfin";

        let response = AgentResponse::from_message(raw).unwrap();

        assert_eq!(response.status, MissionStatus::Incomplete);
        assert_eq!(response.message, "dame más datos");
    }

    #[test]
    fn rejects_tool_call_json() {
        let raw = r#"{"name":"read","arguments":{"path":"Cargo.toml"}}"#;

        assert!(AgentResponse::from_message(raw).is_none());
    }

    #[test]
    fn rejects_plain_text() {
        assert!(AgentResponse::from_message("texto sin json").is_none());
    }

    #[test]
    fn status_serializes_lowercase() {
        assert_eq!(
            serde_json::to_string(&MissionStatus::Completed).unwrap(),
            "\"completed\""
        );
        assert_eq!(
            serde_json::to_string(&MissionStatus::Incomplete).unwrap(),
            "\"incomplete\""
        );
    }
}
