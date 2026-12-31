use async_trait::async_trait;
use reqwest::Client;
use serde_json::{json, Value};
use std::path::Path;
use thiserror::Error;

use crate::config::Settings;
use crate::retrieval::base::{Passage, PassageMeta, Retriever};
use crate::retrieval::local_corpus::{kind_of, source_name};

#[derive(Debug, Error)]
#[error("{0}")]
pub struct OpenRagUnavailable(pub String);

pub struct OpenRagRetriever {
    pub settings: Settings,
    pub filter_id: Option<String>,
    client: Client,
}

impl OpenRagRetriever {
    pub fn new(settings: Settings, mode: &str) -> Self {
        let filter_id = if mode.is_empty() {
            None
        } else {
            let key = format!("OPENRAG_FILTER_{}", mode.to_uppercase());
            std::env::var(key)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            settings,
            filter_id,
            client,
        }
    }

    pub async fn ping(&self) -> Result<String, OpenRagUnavailable> {
        let url = format!("{}/api/v1/settings", self.settings.openrag_url);
        let resp = self
            .client
            .get(&url)
            .bearer_auth(&self.settings.openrag_api_key)
            .send()
            .await
            .map_err(|e| OpenRagUnavailable(format!("OpenRAG no respondió ({e}).")))?;
        if !resp.status().is_success() {
            return Err(OpenRagUnavailable(format!(
                "OpenRAG respondió HTTP {}.",
                resp.status()
            ))
            .into());
        }
        let data: Value = resp.json().await.unwrap_or_default();
        let llm = data["agent"]["llm_model"].as_str().unwrap_or("?");
        let emb = data["knowledge"]["embedding_model"]
            .as_str()
            .unwrap_or("?");
        Ok(format!("LLM={llm} · embeddings={emb}"))
    }
}

#[async_trait]
impl Retriever for OpenRagRetriever {
    fn name(&self) -> &str {
        "openrag"
    }

    async fn search(
        &self,
        query: &str,
        _categories: Option<&[&str]>,
        k: usize,
    ) -> anyhow::Result<Vec<Passage>> {
        let url = format!("{}/api/v1/search", self.settings.openrag_url);
        let mut body = json!({
            "query": query,
            "limit": k
        });
        if let Some(fid) = &self.filter_id {
            body["filter_id"] = json!(fid);
        }
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.settings.openrag_api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| OpenRagUnavailable(format!("OpenRAG no respondió ({e}).")))?;
        if !resp.status().is_success() {
            return Err(OpenRagUnavailable(format!(
                "OpenRAG respondió HTTP {}.",
                resp.status()
            ))
            .into());
        }
        let data: Value = resp.json().await.unwrap_or_default();
        let mut passages = Vec::new();
        if let Some(results) = data["results"].as_array() {
            for item in results {
                let filename = item["filename"].as_str().unwrap_or("").to_string();
                let name = if filename.is_empty() {
                    "OpenRAG".to_string()
                } else {
                    source_name(Path::new(&filename))
                };
                passages.push(Passage {
                    pid: String::new(),
                    source: name.clone(),
                    locator: String::new(),
                    text: item["text"].as_str().unwrap_or("").to_string(),
                    score: item["score"].as_f64().unwrap_or(0.0),
                    category: String::new(),
                    backend: self.name().to_string(),
                    meta: PassageMeta {
                        kind: kind_of(&name),
                        repaired: false,
                        pinned: false,
                        filename,
                    },
                });
            }
        }
        Ok(passages)
    }
}
