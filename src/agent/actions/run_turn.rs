use std::{env, time::Duration};

use color_eyre::eyre::{Context, Result, eyre};
use reqwest::{
    Client,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use serde_json::json;

use crate::agent::{context::ContextInfo, prompts::SYSTEM_PROMPT};

const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
pub const DEFAULT_MODEL: &str = "openrouter/free";

pub async fn run_turn(context: &ContextInfo, client: &Client) -> Result<String> {
    let _ = dotenvy::dotenv();

    let api_key = env::var("OPENROUTER_KEY")
        .wrap_err("No existe OPENROUTER_KEY en el entorno (crea un .env o expórtala)")?;
    let model = env::var("OPENROUTER_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string());

    let cwd = env::current_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "desconocido".to_string());
    let system_prompt = format!("{SYSTEM_PROMPT}\nDirectorio de trabajo actual: {cwd}");

    let body = json!({
        "model": context.model,
        "messages": &context.to_wire_messages()
    });

    let response = client
        .post(OPENROUTER_URL)
        .timeout(Duration::from_secs(120))
        .header(AUTHORIZATION, format!("Bearer {api_key}"))
        .header(CONTENT_TYPE, "application/json")
        .header("X-Title", "kakatui")
        .body(serde_json::to_vec(&body).wrap_err("No se pudo serializar el cuerpo")?)
        .send()
        .await
        .wrap_err("Error de red al contactar OpenRouter")?;

    let status = response.status();
    let raw = response
        .text()
        .await
        .wrap_err("Error al leer la respuesta de OpenRouter")?;

    if !status.is_success() {
        return Err(eyre!("OpenRouter respondió {status}: {raw}"));
    }

    let parsed: serde_json::Value =
        serde_json::from_str(&raw).wrap_err("OpenRouter no devolvió JSON válido")?;

    parsed["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| eyre!("Respuesta inesperada de OpenRouter: {raw}"))
}
