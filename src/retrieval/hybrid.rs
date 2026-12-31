use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::config::Settings;
use crate::llm::OllamaLlm;
use crate::retrieval::base::Passage;

const RRF_K: f64 = 60.0;

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom == 0.0 {
        0.0
    } else {
        dot / denom
    }
}

pub fn passage_cache_key(p: &Passage) -> String {
    let mut hasher = Sha256::new();
    hasher.update(p.source.as_bytes());
    hasher.update(b"|");
    hasher.update(p.locator.as_bytes());
    hasher.update(b"|");
    hasher.update(p.text.as_bytes());
    hex::encode(hasher.finalize())[..16].to_string()
}

/// Fusión determinista Reciprocal Rank Fusion (RRF) entre el ranking BM25 y el ranking vectorial coseno.
pub fn reciprocal_rank_fusion(
    bm25_order: &[usize],
    vec_scores: &[(usize, f32)],
) -> Vec<(usize, f64)> {
    let mut rrf: HashMap<usize, f64> = HashMap::new();
    for (rank, &idx) in bm25_order.iter().enumerate() {
        *rrf.entry(idx).or_insert(0.0) += 1.0 / (RRF_K + (rank as f64) + 1.0);
    }

    let mut vec_sorted = vec_scores.to_vec();
    vec_sorted.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    for (rank, &(idx, _)) in vec_sorted.iter().enumerate() {
        *rrf.entry(idx).or_insert(0.0) += 1.0 / (RRF_K + (rank as f64) + 1.0);
    }

    let mut out: Vec<(usize, f64)> = rrf.into_iter().collect();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn load_embedding_cache(cache_file: &Path) -> HashMap<String, Vec<f32>> {
    fs::read_to_string(cache_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_embedding_cache(cache_file: &Path, map: &HashMap<String, Vec<f32>>) {
    if let Some(parent) = cache_file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(map) {
        let _ = fs::write(cache_file, json);
    }
}

/// Re-ordena candidatos BM25 con embeddings IBM Granite (`granite-embedding:278m`) y fusión RRF.
/// Si Ollama o el modelo de embeddings no responden, devuelve `Ok(None)` para degradar a BM25 puro.
pub async fn rerank_with_ibm_embeddings(
    settings: &Settings,
    query: &str,
    candidates: Vec<Passage>,
) -> Result<Option<Vec<Passage>>, String> {
    if candidates.len() < 2 {
        return Ok(None);
    }
    let llm = OllamaLlm::new(settings.clone());
    let cache_file = settings
        .corpus_dir
        .parent()
        .map(|p| p.join(".jull_cache").join("ibm_embeddings.json"));

    let mut cache = cache_file
        .as_ref()
        .map(|p| load_embedding_cache(p))
        .unwrap_or_default();

    let mut missing_indices = Vec::new();
    let mut missing_texts = Vec::new();
    let keys: Vec<String> = candidates.iter().map(passage_cache_key).collect();

    for (i, key) in keys.iter().enumerate() {
        if !cache.contains_key(key) {
            missing_indices.push(i);
            let txt = format!("{}. {}\n{}", candidates[i].source, candidates[i].locator, candidates[i].text);
            let clipped: String = txt.chars().take(1200).collect();
            missing_texts.push(clipped);
        }
    }

    // Consultamos embedding de la query + cualquier pasaje no cacheado en una llamada
    let mut batch = vec![query.to_string()];
    batch.extend(missing_texts);

    let embeddings = match llm.embed_texts(&batch).await {
        Ok(vecs) if vecs.len() == batch.len() => vecs,
        Ok(_) => return Err("Respuesta incompleta de granite-embedding.".to_string()),
        Err(e) => return Err(e.to_string()),
    };

    let query_vec = &embeddings[0];
    let mut dirty = false;
    for (offset, &cand_idx) in missing_indices.iter().enumerate() {
        cache.insert(keys[cand_idx].clone(), embeddings[offset + 1].clone());
        dirty = true;
    }
    if dirty {
        if let Some(cf) = &cache_file {
            save_embedding_cache(cf, &cache);
        }
    }

    let bm25_order: Vec<usize> = (0..candidates.len()).collect();
    let vec_scores: Vec<(usize, f32)> = keys
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let sim = cache
                .get(k)
                .map(|v| cosine_similarity(query_vec, v))
                .unwrap_or(0.0);
            (i, sim)
        })
        .collect();

    let fused = reciprocal_rank_fusion(&bm25_order, &vec_scores);
    let mut out = Vec::with_capacity(candidates.len());
    for (idx, rrf_score) in fused {
        let mut p = candidates[idx].clone();
        p.score = (rrf_score * 1000.0).round() / 1000.0;
        p.backend = "hybrid-ibm".to_string();
        out.push(p);
    }
    Ok(Some(out))
}
