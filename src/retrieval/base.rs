use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PassageMeta {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub repaired: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub filename: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Passage {
    pub pid: String,
    pub source: String,
    pub locator: String,
    pub text: String,
    pub score: f64,
    pub category: String,
    pub backend: String,
    pub meta: PassageMeta,
}

impl Passage {
    pub fn cite(&self) -> String {
        if self.locator.is_empty() {
            self.source.clone()
        } else {
            format!("{}, {}", self.source, self.locator)
        }
    }
}

#[async_trait]
pub trait Retriever: Send + Sync {
    fn name(&self) -> &str;
    async fn search(
        &self,
        query: &str,
        categories: Option<&[&str]>,
        k: usize,
    ) -> anyhow::Result<Vec<Passage>>;
}

pub fn format_context(passages: &[Passage], max_chars_each: usize) -> String {
    let mut blocks = Vec::with_capacity(passages.len());
    for p in passages {
        let mut body = p.text.trim().to_string();
        if body.chars().count() > max_chars_each {
            let truncated: String = body.chars().take(max_chars_each).collect();
            let cut = truncated
                .rfind(' ')
                .map(|idx| &truncated[..idx])
                .unwrap_or(&truncated);
            body = format!("{cut} […]");
        }
        blocks.push(format!("[{}] {}\n{}", p.pid, p.cite(), body));
    }
    blocks.join("\n\n")
}
