use std::collections::HashMap;
use std::sync::Arc;

use crate::config::Settings;
use crate::retrieval::base::{Passage, Retriever};
use crate::retrieval::hybrid::rerank_with_ibm_embeddings;
use crate::retrieval::local_corpus::LocalCorpusRetriever;
use crate::retrieval::openrag_client::OpenRagRetriever;

pub fn mode_categories(mode: &str) -> Option<&'static [&'static str]> {
    match mode {
        "forense" => Some(&["Informatica", "Penal", "Constitucion", "Jurisprudencias"]),
        // Blog SEO forense-jurídico: acceso a todo el corpus venezolano y técnico ISO/NIST/RFC (excluye Colombia)
        _ => None,
    }
}

pub struct KnowledgeBase {
    pub settings: Settings,
    pub mode: String,
    pub categories: Option<&'static [&'static str]>,
    pub local: Arc<LocalCorpusRetriever>,
    pub remote: Option<Arc<dyn Retriever>>,
    pub last_backend: String,
    pub notes: Vec<String>,
    pub use_hybrid_ibm: bool,
}

impl KnowledgeBase {
    pub fn new(settings: Settings, mode: &str) -> Self {
        let cache_dir = settings
            .corpus_dir
            .parent()
            .map(|p| p.join(".jull_cache"));
        let local = Arc::new(LocalCorpusRetriever::new(
            settings.corpus_dir.clone(),
            cache_dir,
            None,
        ));
        let remote: Option<Arc<dyn Retriever>> = if settings.openrag_enabled() {
            Some(Arc::new(OpenRagRetriever::new(settings.clone(), mode)))
        } else {
            None
        };
        Self {
            settings,
            mode: mode.to_string(),
            categories: mode_categories(mode),
            local,
            remote,
            last_backend: String::new(),
            notes: Vec::new(),
            use_hybrid_ibm: true,
        }
    }

    pub fn with_hybrid(mut self, enabled: bool) -> Self {
        self.use_hybrid_ibm = enabled;
        self
    }

    pub async fn retrieve(
        &mut self,
        queries: &[String],
        k_per_query: usize,
        max_total: usize,
    ) -> Vec<Passage> {
        let mut pool: HashMap<(String, String, String), Passage> = HashMap::new();
        for query in queries.iter().filter(|q| !q.trim().is_empty()) {
            let found = self.search_one(query, k_per_query).await;
            for p in found {
                let prefix: String = p.text.chars().take(80).collect();
                let key = (p.source.clone(), p.locator.clone(), prefix);
                let replace = match pool.get(&key) {
                    Some(existing) => p.score > existing.score,
                    None => true,
                };
                if replace {
                    pool.insert(key, p);
                }
            }
        }
        let mut ranked: Vec<Passage> = pool.into_values().collect();
        ranked.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        ranked.truncate(max_total);
        ranked
            .into_iter()
            .enumerate()
            .map(|(i, mut p)| {
                p.pid = format!("S{}", i + 1);
                p
            })
            .collect()
    }

    async fn search_one(&mut self, query: &str, k: usize) -> Vec<Passage> {
        let remote_allowed =
            self.remote.is_some() && (!self.settings.air_gapped || self.is_loopback());
        if remote_allowed {
            if let Some(remote) = &self.remote {
                match remote.search(query, self.categories, k).await {
                    Ok(found) if !found.is_empty() => {
                        self.last_backend = "openrag".to_string();
                        return found;
                    }
                    Ok(_) => {
                        self.note("OpenRAG no devolvió resultados; se usó el índice local.");
                    }
                    Err(exc) => {
                        self.note(&format!("{exc} Se usó el índice local."));
                    }
                }
            }
        }

        let candidate_k = if self.use_hybrid_ibm { k.max(12) } else { k };
        let bm25_hits = self
            .local
            .search(query, self.categories, candidate_k)
            .await
            .unwrap_or_default();

        if self.use_hybrid_ibm && bm25_hits.len() >= 2 {
            match rerank_with_ibm_embeddings(&self.settings, query, bm25_hits.clone()).await {
                Ok(Some(mut fused)) => {
                    self.last_backend = "hybrid-ibm".to_string();
                    fused.truncate(k);
                    return fused;
                }
                Ok(None) => {}
                Err(_) => {
                    self.note("Embeddings IBM Granite no activos; operando con BM25 local determinista.");
                }
            }
        }

        self.last_backend = "local".to_string();
        bm25_hits.into_iter().take(k).collect()
    }

    fn is_loopback(&self) -> bool {
        let url = self.settings.openrag_url.to_lowercase();
        url.contains("://localhost") || url.contains("://127.0.0.1") || url.contains("://[::1]")
    }

    fn note(&mut self, message: &str) {
        if !self.notes.iter().any(|n| n == message) {
            self.notes.push(message.to_string());
        }
    }
}
