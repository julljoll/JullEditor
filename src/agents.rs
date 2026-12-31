use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;

use crate::llm::{structured_typed, TextLlm};
use crate::retrieval::{KnowledgeBase, Passage};

#[derive(Debug, Deserialize)]
struct QueryPlan {
    #[serde(default)]
    consultas: Vec<String>,
}

/// Recuperación con suelo determinista: las consultas base se ejecutan SIEMPRE.
/// Si `use_agent` es true, solicita al LLM hasta 3 consultas complementarias (sinónimos/artículos)
/// y fusiona los resultados en `S1..Sn`. Si el LLM falla, el resultado nunca empeora.
pub async fn agentic_retrieve(
    kb: &mut KnowledgeBase,
    llm: Option<&dyn TextLlm>,
    task: &str,
    base_queries: &[String],
    max_total: usize,
    use_agent: bool,
) -> (Vec<Passage>, Vec<String>) {
    let mut notes = Vec::new();
    let floor = kb.retrieve(base_queries, 3, max_total).await;

    if !use_agent {
        notes.extend(kb.notes.clone());
        return (floor, notes);
    }

    let mut extra_passages = Vec::new();
    if let Some(model) = llm {
        let system = "Eres un investigador jurídico y técnico en Venezuela. Devuelve entre 1 y 3 consultas cortas de búsqueda en español (sinónimos, número de artículo o norma técnica) para ampliar la investigación normativa.";
        let user = format!("Tarea del usuario:\n{task}");
        let schema = json!({
            "type": "object",
            "properties": {
                "consultas": {
                    "type": "array",
                    "items": { "type": "string" }
                }
            },
            "required": ["consultas"]
        });
        match tokio::time::timeout(
            std::time::Duration::from_secs(60),
            structured_typed::<QueryPlan>(model, system, &user, schema, 0.1),
        )
        .await
        {
            Ok(Ok(plan)) => {
                let queries: Vec<String> = plan.consultas.into_iter().take(3).collect();
                if !queries.is_empty() {
                    extra_passages = kb.retrieve(&queries, 3, max_total).await;
                }
            }
            Ok(Err(e)) => {
                notes.push(format!(
                    "Agente investigador no disponible ({e}); se usaron las consultas base."
                ));
            }
            Err(_) => {
                notes.push(
                    "Agente investigador excedió el tiempo; se usaron las consultas base."
                        .to_string(),
                );
            }
        }
    }

    let mut merged: HashMap<(String, String, String), Passage> = HashMap::new();
    for p in floor.into_iter().chain(extra_passages.into_iter()) {
        let prefix: String = p.text.chars().take(80).collect();
        let key = (p.source.clone(), p.locator.clone(), prefix);
        merged.entry(key).or_insert(p);
    }
    let mut ranked: Vec<Passage> = merged.into_values().collect();
    ranked.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    ranked.truncate(max_total);
    let numbered: Vec<Passage> = ranked
        .into_iter()
        .enumerate()
        .map(|(i, mut p)| {
            p.pid = format!("S{}", i + 1);
            p
        })
        .collect();

    notes.extend(kb.notes.clone());
    (numbered, notes)
}
