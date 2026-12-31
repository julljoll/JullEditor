use async_trait::async_trait;
use futures_util::StreamExt;
use regex::Regex;
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use thiserror::Error;
use tokio::sync::{mpsc::UnboundedSender, Semaphore};

use crate::config::{validate_ibm_model, Settings};

static INFERENCE_LOCK: OnceLock<Arc<Semaphore>> = OnceLock::new();

fn semaphore() -> &'static Arc<Semaphore> {
    INFERENCE_LOCK.get_or_init(|| Arc::new(Semaphore::new(1)))
}

#[derive(Debug, Error)]
#[error("{0}")]
pub struct LlmError(pub String);

pub fn strip_thinking(text: &str) -> String {
    static THINK_RE: OnceLock<Regex> = OnceLock::new();
    static THINK_OPEN_RE: OnceLock<Regex> = OnceLock::new();
    let think_re = THINK_RE.get_or_init(|| Regex::new(r"(?is)<think>.*?</think>").unwrap());
    let think_open_re = THINK_OPEN_RE.get_or_init(|| Regex::new(r"(?is)<think>.*\z").unwrap());
    let cleaned = think_re.replace_all(text, "");
    let cleaned = think_open_re.replace_all(&cleaned, "");
    cleaned.trim().to_string()
}

pub fn extract_json_object(raw: &str) -> Option<String> {
    let trimmed = strip_thinking(raw);
    if serde_json::from_str::<Value>(&trimmed).is_ok() {
        return Some(trimmed);
    }
    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    if end > start {
        let slice = &trimmed[start..=end];
        if serde_json::from_str::<Value>(slice).is_ok() {
            return Some(slice.to_string());
        }
    }
    None
}

#[async_trait]
pub trait TextLlm: Send + Sync {
    fn model_name(&self) -> &str;

    async fn generate(
        &self,
        system: &str,
        user: &str,
        temperature: f32,
        max_tokens: usize,
    ) -> Result<String, LlmError>;

    async fn generate_streaming(
        &self,
        system: &str,
        user: &str,
        temperature: f32,
        max_tokens: usize,
        tx: Option<UnboundedSender<String>>,
    ) -> Result<String, LlmError> {
        let out = self.generate(system, user, temperature, max_tokens).await?;
        if let Some(sender) = tx {
            let _ = sender.send(out.clone());
        }
        Ok(out)
    }

    async fn structured_json(
        &self,
        system: &str,
        user: &str,
        schema_hint: Value,
        temperature: f32,
    ) -> Result<Value, LlmError>;
}

pub async fn structured_typed<T: DeserializeOwned>(
    llm: &dyn TextLlm,
    system: &str,
    user: &str,
    schema_hint: Value,
    temperature: f32,
) -> Result<T, LlmError> {
    let val = llm
        .structured_json(system, user, schema_hint, temperature)
        .await?;
    serde_json::from_value(val)
        .map_err(|e| LlmError(format!("El modelo no devolvió el esquema esperado: {e}")))
}

#[derive(Clone)]
pub struct OllamaLlm {
    pub settings: Settings,
    pub client: Client,
}

impl OllamaLlm {
    pub fn new(settings: Settings) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(300))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { settings, client }
    }

    /// Calcula embeddings locales usando exclusivamente IBM Granite Embedding vía Ollama `/api/embed`.
    pub async fn embed_texts(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, LlmError> {
        validate_ibm_model(&self.settings.embedding_model).map_err(LlmError)?;
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let url = format!("{}/api/embed", self.settings.ollama_url);
        let payload = json!({
            "model": self.settings.embedding_model,
            "input": inputs,
        });
        let resp = self
            .client
            .post(&url)
            .timeout(std::time::Duration::from_secs(30))
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                LlmError(format!(
                    "No se pudo conectar con Ollama para embeddings IBM {} ({e}).",
                    self.settings.embedding_model
                ))
            })?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(LlmError(format!(
                "Ollama /api/embed respondió {} para {}: {}",
                status, self.settings.embedding_model, body
            )));
        }
        let data: Value = resp
            .json()
            .await
            .map_err(|e| LlmError(format!("Respuesta inválida de embeddings: {e}")))?;
        let arr = data["embeddings"]
            .as_array()
            .ok_or_else(|| LlmError("Ollama no devolvió el arreglo 'embeddings'.".to_string()))?;
        let mut out = Vec::with_capacity(arr.len());
        for item in arr {
            let vec_f32: Vec<f32> = item
                .as_array()
                .map(|vals| {
                    vals.iter()
                        .filter_map(|v| v.as_f64().map(|f| f as f32))
                        .collect()
                })
                .unwrap_or_default();
            out.push(vec_f32);
        }
        Ok(out)
    }
}

#[async_trait]
impl TextLlm for OllamaLlm {
    fn model_name(&self) -> &str {
        &self.settings.model
    }

    async fn generate(
        &self,
        system: &str,
        user: &str,
        temperature: f32,
        max_tokens: usize,
    ) -> Result<String, LlmError> {
        validate_ibm_model(&self.settings.model).map_err(LlmError)?;
        let _permit = semaphore()
            .acquire()
            .await
            .map_err(|e| LlmError(e.to_string()))?;
        let url = format!("{}/api/chat", self.settings.ollama_url);
        let payload = json!({
            "model": self.settings.model,
            "stream": false,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user}
            ],
            "options": {
                "temperature": temperature,
                "num_predict": max_tokens,
                "num_ctx": self.settings.num_ctx
            }
        });

        let resp = self
            .client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                LlmError(format!(
                    "No se pudo conectar con {} en {} ({}). ¿Está Ollama activo? Prueba: ollama pull {}",
                    self.settings.model, self.settings.ollama_url, e, self.settings.model
                ))
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(LlmError(format!(
                "Ollama respondió {} para {}: {}",
                status, self.settings.model, body
            )));
        }

        let data: Value = resp
            .json()
            .await
            .map_err(|e| LlmError(format!("Respuesta JSON inválida de Ollama: {e}")))?;
        let raw = data["message"]["content"].as_str().unwrap_or("");
        let text = strip_thinking(raw);
        if text.is_empty() {
            return Err(LlmError(
                "El modelo IBM Granite devolvió una respuesta vacía.".to_string(),
            ));
        }
        Ok(text)
    }

    async fn generate_streaming(
        &self,
        system: &str,
        user: &str,
        temperature: f32,
        max_tokens: usize,
        tx: Option<UnboundedSender<String>>,
    ) -> Result<String, LlmError> {
        validate_ibm_model(&self.settings.model).map_err(LlmError)?;
        let _permit = semaphore()
            .acquire()
            .await
            .map_err(|e| LlmError(e.to_string()))?;
        let url = format!("{}/api/chat", self.settings.ollama_url);
        let payload = json!({
            "model": self.settings.model,
            "stream": true,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user}
            ],
            "options": {
                "temperature": temperature,
                "num_predict": max_tokens,
                "num_ctx": self.settings.num_ctx
            }
        });

        let resp = self
            .client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                LlmError(format!(
                    "No se pudo iniciar streaming con {} en {} ({}).",
                    self.settings.model, self.settings.ollama_url, e
                ))
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(LlmError(format!(
                "Ollama respondió {} para {}: {}",
                status, self.settings.model, body
            )));
        }

        let mut full = String::new();
        let mut line_buf = String::new();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|e| LlmError(format!("Error en streaming: {e}")))?;
            line_buf.push_str(&String::from_utf8_lossy(&bytes));
            while let Some(pos) = line_buf.find('\n') {
                let line = line_buf[..pos].trim().to_string();
                line_buf.drain(..=pos);
                if line.is_empty() {
                    continue;
                }
                if let Ok(val) = serde_json::from_str::<Value>(&line) {
                    if let Some(piece) = val["message"]["content"].as_str() {
                        if !piece.is_empty() {
                            full.push_str(piece);
                            if let Some(sender) = &tx {
                                let _ = sender.send(piece.to_string());
                            }
                        }
                    }
                }
            }
        }
        let cleaned = strip_thinking(&full);
        if cleaned.is_empty() {
            return Err(LlmError(
                "El modelo IBM Granite devolvió una respuesta vacía.".to_string(),
            ));
        }
        Ok(cleaned)
    }

    async fn structured_json(
        &self,
        system: &str,
        user: &str,
        schema_hint: Value,
        temperature: f32,
    ) -> Result<Value, LlmError> {
        validate_ibm_model(&self.settings.model).map_err(LlmError)?;
        let _permit = semaphore()
            .acquire()
            .await
            .map_err(|e| LlmError(e.to_string()))?;
        let url = format!("{}/api/chat", self.settings.ollama_url);
        let sys_with_json = format!(
            "{system}\n\nResponde ÚNICAMENTE con un objeto JSON válido que cumpla este esquema:\n{}",
            serde_json::to_string(&schema_hint).unwrap_or_default()
        );
        let payload = json!({
            "model": self.settings.model,
            "stream": false,
            "format": schema_hint,
            "messages": [
                {"role": "system", "content": sys_with_json},
                {"role": "user", "content": user}
            ],
            "options": {
                "temperature": temperature,
                "num_ctx": self.settings.num_ctx
            }
        });

        let resp = self
            .client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                LlmError(format!(
                    "Salida estructurada fallida con {} ({e}).",
                    self.settings.model
                ))
            })?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(LlmError(format!(
                "Ollama respondió {} en salida estructurada: {}",
                status, body
            )));
        }

        let data: Value = resp
            .json()
            .await
            .map_err(|e| LlmError(format!("Respuesta JSON inválida de Ollama: {e}")))?;
        let raw = data["message"]["content"].as_str().unwrap_or("");
        let json_str = extract_json_object(raw)
            .ok_or_else(|| LlmError("El modelo no devolvió un JSON válido.".to_string()))?;
        serde_json::from_str::<Value>(&json_str)
            .map_err(|e| LlmError(format!("JSON inválido devuelto por el modelo: {e}")))
    }
}
