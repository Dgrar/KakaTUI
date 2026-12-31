use std::{env, time::Duration};

use color_eyre::eyre::{Context, Result, eyre};
use reqwest::{
    Client,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use serde_json::json;
use tokio::sync::mpsc::UnboundedSender;

use async_trait::async_trait;

use crate::{
    agent::{context::ContextInfo, traits::CodingAgent, worker::AgentEvent},
};

const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
pub const DEFAULT_MODEL: &str = "openrouter/free";

#[derive(Debug, Default, Clone, Copy)]
pub struct OpenRouterCodingAgent;

#[async_trait]
impl CodingAgent for OpenRouterCodingAgent {
    async fn run_turn(
        &mut self,
        context: &ContextInfo,
        client: &Client,
        events: &UnboundedSender<AgentEvent>,
    ) -> Result<String> {
        run_turn(context, client, events).await
    }
}

pub async fn run_turn(
    context: &ContextInfo,
    client: &Client,
    events: &UnboundedSender<AgentEvent>,
) -> Result<String> {
    let _ = dotenvy::dotenv();

    let api_key = env::var("OPENROUTER_KEY")
        .wrap_err("No existe OPENROUTER_KEY en el entorno (crea un .env o expórtala)")?;
    let model = env::var("OPENROUTER_MODEL").unwrap_or_else(|_| context.model.clone());

    let body = json!({
        "model": model,
        "messages": &context.to_wire_messages(),
        "stream": true,
        "reasoning": {"effort": "high"}
    });

    let mut response = client
        .post(OPENROUTER_URL)
        .timeout(Duration::from_secs(1200))
        .header(AUTHORIZATION, format!("Bearer {api_key}"))
        .header(CONTENT_TYPE, "application/json")
        .header("X-Title", "kakatui")
        .body(serde_json::to_vec(&body).wrap_err("No se pudo serializar el cuerpo")?)
        .send()
        .await
        .wrap_err("Error de red al contactar OpenRouter")?;

    if !response.status().is_success() {
        let status = response.status();
        let raw = response.text().await?;
        return Err(eyre!("OpenRouter respondió {status}: {raw}"));
    }

    let mut buffer = Vec::new();
    let mut content = String::new();

    'stream: while let Some(chunk) = response.chunk().await? {
        buffer.extend_from_slice(&chunk);

        while let Some(pos) = buffer.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = buffer.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line);

            if process_sse_line(&line, &mut content, events)? {
                break 'stream;
            }
        }
    }

    if !buffer.is_empty() {
        let line = String::from_utf8_lossy(&buffer);
        process_sse_line(&line, &mut content, events)?;
    }

    Ok(content)
}

fn process_sse_line(
    line: &str,
    content: &mut String,
    events: &UnboundedSender<AgentEvent>,
) -> Result<bool> {
    let line = line.trim_end();

    if line.is_empty() || line.starts_with(':') {
        return Ok(false);
    }

    let Some(data) = line.strip_prefix("data:") else {
        return Ok(false);
    };

    let data = data.trim();

    if data.is_empty() {
        return Ok(false);
    }

    if data == "[DONE]" {
        return Ok(true);
    }

    parse_stream(data, content, events)?;

    Ok(false)
}

fn parse_stream(
    data: &str,
    content: &mut String,
    events: &UnboundedSender<AgentEvent>,
) -> Result<()> {
    let value: serde_json::Value = serde_json::from_str(data)?;

    if let Some(err) = value.get("error") {
        return Err(eyre!("Error del stream {err}"));
    }

    let delta = &value["choices"][0]["delta"];

    let mut emitted_reasoning = false;

    if let Some(details) = delta["reasoning_details"].as_array() {
        for detail in details {
            let text = match detail["type"].as_str() {
                Some("reasoning.text") => detail["text"].as_str(),
                Some("reasoning.summary") => detail["summary"].as_str(),
                _ => None,
            };

            if let Some(text) = text {
                let _ = events.send(AgentEvent::ReasoningDelta(text.to_string()));
                emitted_reasoning = true;
            }
        }
    }

    if !emitted_reasoning {
        if let Some(text) = delta["reasoning"]
            .as_str()
            .or_else(|| delta["reasoning_content"].as_str())
        {
            let _ = events.send(AgentEvent::ReasoningDelta(text.to_string()));
        }
    }

    if let Some(text) = delta["content"].as_str() {
        content.push_str(text);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    #[test]
    fn parses_reasoning_details_and_content() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut content = String::new();

        assert!(
            !process_sse_line(
                r#"data: {"choices":[{"delta":{"reasoning_details":[{"type":"reasoning.text","text":"pienso"}]}}]}"#,
                &mut content,
                &tx,
            )
            .unwrap()
        );
        assert!(
            !process_sse_line(
                r#"data: {"choices":[{"delta":{"reasoning":" mas"}}]}"#,
                &mut content,
                &tx,
            )
            .unwrap()
        );
        assert!(
            !process_sse_line(
                r#"data: {"choices":[{"delta":{"content":"hola"}}]}"#,
                &mut content,
                &tx,
            )
            .unwrap()
        );
        assert!(process_sse_line("data: [DONE]", &mut content, &tx).unwrap());

        assert_eq!(content, "hola");

        match rx.try_recv().unwrap() {
            AgentEvent::ReasoningDelta(text) => assert_eq!(text, "pienso"),
            _ => panic!("se esperaba ReasoningDelta"),
        }
        match rx.try_recv().unwrap() {
            AgentEvent::ReasoningDelta(text) => assert_eq!(text, " mas"),
            _ => panic!("se esperaba ReasoningDelta"),
        }
        assert!(rx.try_recv().is_err());
    }
}
