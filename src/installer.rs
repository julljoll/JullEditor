use reqwest::Client;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::config::{pick_model, total_ram_gb, Settings, ALL_IBM_MODELS, EMBEDDING_MODEL};
use crate::retrieval::LocalCorpusRetriever;

const OLLAMA_SETUP_URL: &str = "https://ollama.com/download/OllamaSetup.exe";

#[derive(Debug, Clone)]
pub struct SetupOptions {
    pub all_ibm_models: bool,
    pub create_shortcut: bool,
}

fn find_ollama_binary() -> Option<PathBuf> {
    if let Ok(out) = Command::new("where").arg("ollama").output() {
        if out.status.success() {
            if let Some(first) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(first.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let candidate = PathBuf::from(local_app)
            .join("Programs")
            .join("Ollama")
            .join("ollama.exe");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

async fn ollama_alive(ollama_url: &str) -> bool {
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .unwrap_or_else(|_| Client::new());
    client
        .get(format!("{ollama_url}/api/tags"))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

async fn install_ollama_windows(log: &mut impl FnMut(String)) -> anyhow::Result<PathBuf> {
    let tmp_path = std::env::temp_dir().join("OllamaSetup.exe");
    log(format!("Descargando instalador oficial de Ollama desde {OLLAMA_SETUP_URL}…"));
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .build()?;
    let resp = client.get(OLLAMA_SETUP_URL).send().await?.error_for_status()?;
    let bytes = resp.bytes().await?;
    fs::write(&tmp_path, &bytes)?;
    log(format!(
        "Instalador descargado ({:.1} MB). Ejecutando instalación silenciosa…",
        bytes.len() as f64 / (1024.0 * 1024.0)
    ));
    let status = Command::new(&tmp_path)
        .arg("/SILENT")
        .status()?;
    if !status.success() {
        anyhow::bail!("OllamaSetup.exe finalizó con código {status}");
    }
    find_ollama_binary()
        .ok_or_else(|| anyhow::anyhow!("Ollama se instaló pero no se localizó ollama.exe."))
}

fn create_desktop_shortcut(log: &mut impl FnMut(String)) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let work_dir = exe
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let ps_cmd = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $lnk = $ws.CreateShortcut([Environment]::GetFolderPath('Desktop') + '\\JullEditor.lnk'); \
         $lnk.TargetPath = '{}'; \
         $lnk.WorkingDirectory = '{}'; \
         $lnk.Description = 'JullEditor v6.0 - Editor IBM Granite (Astro SEO y Dictamenes Forenses)'; \
         $lnk.Save()",
        exe.to_string_lossy().replace('\'', "''"),
        work_dir.replace('\'', "''")
    );
    match Command::new("powershell")
        .args(["-NoProfile", "-Command", &ps_cmd])
        .status()
    {
        Ok(s) if s.success() => log("Acceso directo creado en el Escritorio: JullEditor.lnk".to_string()),
        _ => log("Aviso: no se pudo crear el acceso directo en el Escritorio.".to_string()),
    }
}

pub async fn run_windows_setup(
    settings: &Settings,
    opts: &SetupOptions,
    mut log: impl FnMut(String),
) -> anyhow::Result<String> {
    // 1. Verificar o instalar Ollama
    let ollama_bin = match find_ollama_binary() {
        Some(p) => {
            log(format!("Ollama localizado en {}", p.display()));
            p
        }
        None => {
            if settings.air_gapped {
                anyhow::bail!("Modo air-gapped activo y Ollama no está instalado localmente.");
            }
            install_ollama_windows(&mut log).await?
        }
    };

    // 2. Asegurar servicio Ollama activo
    if !ollama_alive(&settings.ollama_url).await {
        log("Iniciando servidor local Ollama (ollama serve)…".to_string());
        let _ = Command::new(&ollama_bin)
            .arg("serve")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut ready = false;
        for _ in 0..20 {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            if ollama_alive(&settings.ollama_url).await {
                ready = true;
                break;
            }
        }
        if !ready {
            anyhow::bail!(
                "No se pudo iniciar Ollama en {}. Inícialo manualmente e intenta de nuevo.",
                settings.ollama_url
            );
        }
    }
    log(format!("Servidor Ollama activo en {}.", settings.ollama_url));

    // 3. Descargar exclusivamente modelos IBM Granite
    let models_to_pull: Vec<&str> = if opts.all_ibm_models {
        ALL_IBM_MODELS.to_vec()
    } else {
        vec![pick_model(total_ram_gb()), EMBEDDING_MODEL]
    };

    if settings.air_gapped {
        log("Modo air-gapped activo: se omite 'ollama pull' de modelos IBM.".to_string());
    } else {
        for model in &models_to_pull {
            log(format!("Descargando modelo oficial IBM: {model}…"));
            let status = Command::new(&ollama_bin)
                .args(["pull", model])
                .status()?;
            if !status.success() {
                anyhow::bail!("Falló 'ollama pull {model}' (código {status}).");
            }
            log(format!("✔ Modelo IBM listo: {model}"));
        }
    }

    // 4. Pre-indexar corpus Docling local
    if settings.corpus_dir.exists() {
        log("Pre-indexando corpus normativo IBM Docling local…".to_string());
        let cache_dir = settings.corpus_dir.parent().map(|p| p.join(".jull_cache"));
        let retriever = LocalCorpusRetriever::new(settings.corpus_dir.clone(), cache_dir, None);
        let (chunks, sources) = retriever.stats();
        log(format!(
            "✔ Índice RAG local listo: {chunks} fragmentos de {sources} fuentes."
        ));
    } else {
        log(format!(
            "Aviso: no se encontró el corpus en {}.",
            settings.corpus_dir.display()
        ));
    }

    // 5. Acceso directo en el Escritorio de Windows
    if opts.create_shortcut {
        create_desktop_shortcut(&mut log);
    }

    Ok(format!(
        "Instalación completada: Ollama + {} modelo(s) IBM Granite + RAG local listos.",
        models_to_pull.len()
    ))
}
