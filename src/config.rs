use std::env;
use std::path::{Path, PathBuf};
use sysinfo::System;

pub const MODEL_DEFAULT: &str = "granite4.2:8b";
pub const MODEL_LOW_RAM: &str = "granite4.2:3b";
pub const EMBEDDING_MODEL: &str = "granite-embedding:278m";
pub const ALL_IBM_MODELS: &[&str] = &[MODEL_DEFAULT, MODEL_LOW_RAM, EMBEDDING_MODEL];
pub const LOW_RAM_THRESHOLD_GB: f64 = 12.0;

pub fn total_ram_gb() -> Option<f64> {
    let mut sys = System::new();
    sys.refresh_memory();
    let total_bytes = sys.total_memory();
    if total_bytes == 0 {
        None
    } else {
        Some(total_bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn pick_model(total_ram: Option<f64>) -> &'static str {
    match total_ram {
        Some(gb) if gb < LOW_RAM_THRESHOLD_GB => MODEL_LOW_RAM,
        _ => MODEL_DEFAULT,
    }
}

/// Verifica estrictamente que el modelo pertenezca exclusivamente a la familia IBM Granite.
pub fn is_ibm_granite_model(name: &str) -> bool {
    let norm = name.trim().to_ascii_lowercase();
    if norm.is_empty() {
        return false;
    }
    let base = norm.split(':').next().unwrap_or(&norm);
    base.starts_with("granite") || base.starts_with("ibm/granite")
}

pub fn validate_ibm_model(name: &str) -> Result<(), String> {
    if is_ibm_granite_model(name) {
        Ok(())
    } else {
        Err(format!(
            "Política anti-alucinación: JullEditor sólo admite modelos IBM Granite (granite4.2:8b, granite4.2:3b, granite-embedding:278m). Se rechazó '{name}'."
        ))
    }
}

pub fn detect_workspace_root() -> PathBuf {
    if let Ok(ws) = env::var("JULL_WORKSPACE") {
        let trimmed = ws.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(cwd) = env::current_dir() {
        if cwd.join("Informacion_docling_rag").exists() || cwd.join("Cargo.toml").exists() {
            return cwd;
        }
    }
    if let Ok(exe) = env::current_exe() {
        for ancestor in exe.ancestors().skip(1) {
            if ancestor.join("Informacion_docling_rag").exists() {
                return ancestor.to_path_buf();
            }
        }
    }
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub ollama_url: String,
    pub model: String,
    pub embedding_model: String,
    pub num_ctx: usize,
    pub openrag_url: String,
    pub openrag_api_key: String,
    pub corpus_dir: PathBuf,
    pub output_dir: PathBuf,
    pub air_gapped: bool,
    pub fm_date_field: String,
}

impl Settings {
    pub fn openrag_enabled(&self) -> bool {
        !self.openrag_url.is_empty() && !self.openrag_api_key.is_empty()
    }

    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();
        let workspace = detect_workspace_root();
        Self::from_workspace(&workspace)
    }

    pub fn from_workspace(workspace: &Path) -> Self {
        let air_gapped = matches!(
            env::var("JULLEDITOR_AIR_GAPPED")
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "1" | "true" | "yes" | "on"
        );

        let model_env = env::var("JULL_MODEL").unwrap_or_default();
        let candidate_model = if model_env.trim().is_empty() {
            pick_model(total_ram_gb()).to_string()
        } else {
            model_env.trim().to_string()
        };
        let model = if is_ibm_granite_model(&candidate_model) {
            candidate_model
        } else {
            eprintln!(
                "[IBM Policy] Modelo no-IBM ignorado ('{candidate_model}'); usando '{}'.",
                pick_model(total_ram_gb())
            );
            pick_model(total_ram_gb()).to_string()
        };

        let emb_env = env::var("JULL_EMBEDDING_MODEL").unwrap_or_default();
        let candidate_emb = if emb_env.trim().is_empty() {
            EMBEDDING_MODEL.to_string()
        } else {
            emb_env.trim().to_string()
        };
        let embedding_model = if is_ibm_granite_model(&candidate_emb) {
            candidate_emb
        } else {
            eprintln!(
                "[IBM Policy] Embedding no-IBM ignorado ('{candidate_emb}'); usando '{EMBEDDING_MODEL}'."
            );
            EMBEDDING_MODEL.to_string()
        };

        let ollama_url = env::var("OLLAMA_BASE_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:11434".to_string())
            .trim()
            .trim_end_matches('/')
            .to_string();

        let num_ctx = env::var("JULL_NUM_CTX")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(16384);

        let openrag_url = env::var("OPENRAG_URL")
            .unwrap_or_default()
            .trim()
            .trim_end_matches('/')
            .to_string();

        let openrag_api_key = env::var("OPENRAG_API_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();

        let corpus_dir = env::var("JULL_CORPUS_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| workspace.join("Informacion_docling_rag"));

        let output_dir = env::var("JULL_OUTPUT_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| workspace.join("Articulos Generados"));

        let fm_date_field = env::var("JULL_FM_DATE_FIELD")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "pubDate".to_string());

        Self {
            ollama_url,
            model,
            embedding_model,
            num_ctx,
            openrag_url,
            openrag_api_key,
            corpus_dir,
            output_dir,
            air_gapped,
            fm_date_field,
        }
    }
}
