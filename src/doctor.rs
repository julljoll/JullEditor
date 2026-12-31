use reqwest::Client;
use serde::Serialize;
use serde_json::{json, Value};
use std::process::Command;

use crate::config::{is_ibm_granite_model, Settings};
use crate::retrieval::openrag_client::OpenRagRetriever;
use crate::retrieval::LocalCorpusRetriever;
use crate::VERSION;

#[derive(Debug, Clone, Serialize)]
pub struct DoctorCheck {
    pub key: String,
    pub label: String,
    pub status: String, // ok | warn | error | info
    pub detail: String,
    pub critical: bool,
    pub remediation: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorReport {
    pub version: String,
    pub model: String,
    pub embedding_model: String,
    pub ollama_url: String,
    pub air_gapped: bool,
    pub openrag_enabled: bool,
    pub overall_status: String, // ok | degraded | critical
    pub checks: Vec<DoctorCheck>,
    pub corpus_stats: Value,
    pub ollama_models: Vec<String>,
    pub critical_failures: usize,
}

pub async fn collect_doctor_report(settings: &Settings) -> DoctorReport {
    let mut checks = Vec::new();
    let mut corpus_stats = json!({
        "chunks": 0,
        "sources": 0,
        "path": settings.corpus_dir.to_string_lossy().to_string(),
    });
    let mut ollama_models = Vec::new();

    // 1. Motor nativo Rust + política exclusiva IBM
    let ibm_ok = is_ibm_granite_model(&settings.model)
        && is_ibm_granite_model(&settings.embedding_model);
    checks.push(DoctorCheck {
        key: "runtime".to_string(),
        label: "Motor Nativo Rust + Política IBM".to_string(),
        status: if ibm_ok { "ok" } else { "error" }.to_string(),
        detail: format!(
            "JullEditor v{VERSION} 100% Rust (sin Python ni JS) · Modelos IBM exclusivos"
        ),
        critical: true,
        remediation: String::new(),
    });

    // 2. Ollama + Modelos IBM Granite
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap_or_else(|_| Client::new());
    let tags_url = format!("{}/api/tags", settings.ollama_url);
    match client.get(&tags_url).send().await {
        Ok(resp) if resp.status().is_success() => {
            let data: Value = resp.json().await.unwrap_or_default();
            if let Some(arr) = data["models"].as_array() {
                for m in arr {
                    if let Some(name) = m["name"].as_str() {
                        ollama_models.push(name.to_string());
                    }
                }
            }
            checks.push(DoctorCheck {
                key: "ollama".to_string(),
                label: "Servidor Ollama".to_string(),
                status: "ok".to_string(),
                detail: format!(
                    "Ollama activo en {} ({} modelo(s))",
                    settings.ollama_url,
                    ollama_models.len()
                ),
                critical: false,
                remediation: String::new(),
            });
            let model_ready = ollama_models
                .iter()
                .any(|n| n == &settings.model || n.starts_with(&settings.model));
            checks.push(DoctorCheck {
                key: "model".to_string(),
                label: "Modelo Generativo IBM Granite".to_string(),
                status: if model_ready { "ok" } else { "error" }.to_string(),
                detail: format!(
                    "Modelo {} {}",
                    settings.model,
                    if model_ready {
                        "disponible"
                    } else {
                        "no descargado"
                    }
                ),
                critical: true,
                remediation: if model_ready {
                    String::new()
                } else {
                    format!("julleditor.exe setup-windows  # o: ollama pull {}", settings.model)
                },
            });
            let emb_prefix = settings
                .embedding_model
                .split(':')
                .next()
                .unwrap_or(&settings.embedding_model);
            let emb_ready = ollama_models.iter().any(|n| n.starts_with(emb_prefix));
            checks.push(DoctorCheck {
                key: "embeddings".to_string(),
                label: "IBM Granite Embedding (RAG Híbrido)".to_string(),
                status: if emb_ready { "ok" } else { "warn" }.to_string(),
                detail: format!(
                    "{} ({})",
                    settings.embedding_model,
                    if emb_ready {
                        "descargado · fusión RRF activa"
                    } else {
                        "no descargado · degradando a BM25 local"
                    }
                ),
                critical: false,
                remediation: if emb_ready {
                    String::new()
                } else {
                    format!("ollama pull {}", settings.embedding_model)
                },
            });
        }
        _ => {
            checks.push(DoctorCheck {
                key: "ollama".to_string(),
                label: "Servidor Ollama".to_string(),
                status: "error".to_string(),
                detail: format!("Ollama no responde en {}", settings.ollama_url),
                critical: true,
                remediation: "julleditor.exe setup-windows  # o: ollama serve".to_string(),
            });
        }
    }

    // 3. Corpus normativo IBM Docling local (BM25)
    if settings.corpus_dir.exists() {
        let cache_dir = settings.corpus_dir.parent().map(|p| p.join(".jull_cache"));
        let retriever = LocalCorpusRetriever::new(settings.corpus_dir.clone(), cache_dir, None);
        let (chunks, sources) = retriever.stats();
        corpus_stats = json!({
            "chunks": chunks,
            "sources": sources,
            "path": settings.corpus_dir.to_string_lossy().to_string(),
        });
        let ok = chunks > 0;
        checks.push(DoctorCheck {
            key: "corpus".to_string(),
            label: "Corpus IBM Docling Local".to_string(),
            status: if ok { "ok" } else { "error" }.to_string(),
            detail: format!(
                "{chunks} fragmentos indexados de {sources} fuentes en {}/",
                settings
                    .corpus_dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("corpus")
            ),
            critical: true,
            remediation: if ok {
                String::new()
            } else {
                format!("Verifica archivos .md en {}", settings.corpus_dir.display())
            },
        });
    } else {
        checks.push(DoctorCheck {
            key: "corpus".to_string(),
            label: "Corpus IBM Docling Local".to_string(),
            status: "error".to_string(),
            detail: format!(
                "No existe el directorio del corpus en {}",
                settings.corpus_dir.display()
            ),
            critical: true,
            remediation: "Restaura Informacion_docling_rag/ o define JULL_CORPUS_DIR".to_string(),
        });
    }

    // 4. OpenRAG (opcional)
    if settings.openrag_enabled() {
        let openrag = OpenRagRetriever::new(settings.clone(), "");
        match openrag.ping().await {
            Ok(info) => checks.push(DoctorCheck {
                key: "openrag".to_string(),
                label: "Servidor OpenRAG".to_string(),
                status: "ok".to_string(),
                detail: format!("OpenRAG activo · {info}"),
                critical: false,
                remediation: String::new(),
            }),
            Err(e) => checks.push(DoctorCheck {
                key: "openrag".to_string(),
                label: "Servidor OpenRAG".to_string(),
                status: "warn".to_string(),
                detail: format!("Configurado pero no disponible ({e}); se usa índice híbrido local"),
                critical: false,
                remediation: String::new(),
            }),
        }
    } else {
        checks.push(DoctorCheck {
            key: "openrag".to_string(),
            label: "Servidor OpenRAG".to_string(),
            status: "info".to_string(),
            detail: "No configurado: operando con RAG híbrido local IBM Docling".to_string(),
            critical: false,
            remediation: String::new(),
        });
    }

    // 5. FFprobe (audio forense)
    let has_ffprobe = Command::new("ffprobe")
        .arg("-version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    checks.push(DoctorCheck {
        key: "ffprobe".to_string(),
        label: "FFprobe (audio forense)".to_string(),
        status: if has_ffprobe { "ok" } else { "warn" }.to_string(),
        detail: if has_ffprobe {
            "ffprobe disponible para inspección de audio/notas de voz".to_string()
        } else {
            "ffprobe no detectado en PATH (metadatos de audio limitados)".to_string()
        },
        critical: false,
        remediation: if has_ffprobe {
            String::new()
        } else {
            "winget install Gyan.FFmpeg".to_string()
        },
    });

    // 6. Análisis de imagen y EXIF nativo
    checks.push(DoctorCheck {
        key: "image_exif".to_string(),
        label: "Imagen, Hashes y EXIF (nativo Rust)".to_string(),
        status: "ok".to_string(),
        detail: "SHA-256/512/MD5, magic bytes y EXIF integrados en el binario".to_string(),
        critical: false,
        remediation: String::new(),
    });

    let critical_failures = checks
        .iter()
        .filter(|c| c.critical && c.status == "error")
        .count();
    let warn_count = checks.iter().filter(|c| c.status == "warn").count();
    let overall_status = if critical_failures > 0 {
        "critical"
    } else if warn_count > 0 {
        "degraded"
    } else {
        "ok"
    }
    .to_string();

    DoctorReport {
        version: VERSION.to_string(),
        model: settings.model.clone(),
        embedding_model: settings.embedding_model.clone(),
        ollama_url: settings.ollama_url.clone(),
        air_gapped: settings.air_gapped,
        openrag_enabled: settings.openrag_enabled(),
        overall_status,
        checks,
        corpus_stats,
        ollama_models,
        critical_failures,
    }
}
