use clap::{Parser, Subcommand};
use regex::Regex;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::config::Settings;
use crate::doctor::collect_doctor_report;
use crate::docx_export::markdown_to_docx_bytes;
use crate::editor::launch_gui;
use crate::installer::{run_windows_setup, SetupOptions};
use crate::llm::OllamaLlm;
use crate::modes::blog::{fetch_source, run_blog_with_profile, AstroSchemaProfile};
use crate::modes::forensic::{plantilla_informe, run_forensic_files, run_forensic_intake};
use crate::retrieval::KnowledgeBase;

#[derive(Parser)]
#[command(
    name = "julleditor",
    version,
    about = "JullEditor v6.0 — Editor nativo en Rust con IA exclusiva IBM Granite (Astro SEO y Dictámenes Forenses)"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Abre el editor gráfico nativo de escritorio (por defecto si no se pasan argumentos)
    Gui,
    /// Diagnostica el entorno (motor Rust, Ollama, modelos IBM Granite, corpus Docling, ffprobe)
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Instalación integral en Windows: Ollama + todos los modelos IBM Granite + índice RAG + acceso directo
    SetupWindows {
        #[arg(long)]
        solo_recomendado: bool,
        #[arg(long)]
        sin_acceso_directo: bool,
    },
    /// Redacta un artículo SEO para blog forense-jurídico (Astro Markdown)
    Blog {
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        archivo: Option<PathBuf>,
        #[arg(long)]
        tema: Option<String>,
        #[arg(long)]
        fuente_url: Option<String>,
        #[arg(long, default_value = "forense")]
        esquema_astro: String,
        #[arg(long, default_value = "https://tudominio.com")]
        dominio: String,
        #[arg(long, default_value_t = 1200)]
        palabras: usize,
        #[arg(long, default_value = "Equipo editorial")]
        autor: String,
        #[arg(long)]
        sin_agente: bool,
        #[arg(long)]
        docx: bool,
    },
    /// Redacta un dictamen pericial de informática forense y jurídica basado en RAG local
    Forense {
        /// Archivos de evidencia a analizar (opcional si usas --datos)
        archivos: Vec<PathBuf>,
        #[arg(long)]
        datos: Option<PathBuf>,
        #[arg(long, default_value = "whatsapp")]
        materia: String,
        #[arg(long, default_value = "")]
        expediente: String,
        #[arg(long, default_value = "")]
        solicitante: String,
        #[arg(long, default_value = "")]
        tribunal: String,
        #[arg(long, default_value = "")]
        objeto: String,
        #[arg(long, default_value = "")]
        perito: String,
        #[arg(long)]
        sin_agente: bool,
        #[arg(long)]
        docx: bool,
    },
    /// Imprime la plantilla JSON del dictamen forense
    Plantilla {
        #[arg(default_value = "informe_forense", value_parser = ["informe_forense"])]
        tipo: String,
    },
    /// Busca directamente en el corpus normativo local (Docling BM25 + RRF IBM)
    Buscar {
        consulta: String,
        #[arg(long, default_value = "forense")]
        modo: String,
        #[arg(long, default_value_t = 6)]
        k: usize,
    },
}

pub fn slug_filename(text: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"[^A-Za-z0-9áéíóúñÁÉÍÓÚÑ ._-]+").unwrap());
    let cleaned = re.replace_all(text, "").trim().replace(' ', "_");
    let clipped: String = cleaned.chars().take(90).collect();
    if clipped.is_empty() {
        "documento".to_string()
    } else {
        clipped
    }
}

pub fn save_draft(
    settings: &Settings,
    folder: &str,
    name: &str,
    markdown: &str,
    report: &Value,
) -> std::io::Result<PathBuf> {
    let out_dir = settings.output_dir.join(folder);
    fs::create_dir_all(&out_dir)?;
    let target = out_dir.join(format!("{}.md", slug_filename(name)));
    fs::write(&target, markdown)?;
    let report_path = target.with_extension("informe.json");
    let json_str = serde_json::to_string_pretty(report).unwrap_or_else(|_| "{}".to_string());
    fs::write(report_path, json_str)?;
    Ok(target)
}

pub async fn run_cli(cli: Cli) -> anyhow::Result<i32> {
    let settings = Settings::from_env();
    let Some(command) = cli.command else {
        launch_gui(settings)?;
        return Ok(0);
    };

    match command {
        Commands::Gui => {
            launch_gui(settings)?;
            Ok(0)
        }
        Commands::Doctor { json: as_json } => {
            let report = collect_doctor_report(&settings).await;
            if as_json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "JullEditor v{} · IBM Granite: {} · Embeddings: {} · air-gapped: {}",
                    report.version, report.model, settings.embedding_model, report.air_gapped
                );
                for c in &report.checks {
                    let tag = match c.status.as_str() {
                        "ok" => "[OK]",
                        "warn" => "[!!]",
                        "error" => "[XX]",
                        _ => "[--]",
                    };
                    println!("  {tag} {}: {}", c.label, c.detail);
                    if !c.remediation.is_empty() {
                        println!("       -> {}", c.remediation);
                    }
                }
            }
            Ok(if report.critical_failures > 0 { 1 } else { 0 })
        }
        Commands::SetupWindows {
            solo_recomendado,
            sin_acceso_directo,
        } => {
            let opts = SetupOptions {
                all_ibm_models: !solo_recomendado,
                create_shortcut: !sin_acceso_directo,
            };
            let summary = run_windows_setup(&settings, &opts, |line| {
                println!("[setup] {line}");
            })
            .await?;
            println!("{summary}");
            Ok(0)
        }
        Commands::Plantilla { .. } => {
            println!("{}", serde_json::to_string_pretty(&plantilla_informe())?);
            Ok(0)
        }
        Commands::Buscar { consulta, modo, k } => {
            let mut kb = KnowledgeBase::new(settings, &modo);
            let passages = kb.retrieve(&[consulta], k, k).await;
            for p in passages {
                println!("[{}] {} ({}, score={}):", p.pid, p.cite(), p.backend, p.score);
                let preview: String = p.text.chars().take(280).collect();
                println!("  {}\n", preview.replace('\n', " "));
            }
            Ok(0)
        }
        Commands::Blog {
            url,
            archivo,
            tema,
            fuente_url,
            esquema_astro,
            dominio,
            palabras,
            autor,
            sin_agente,
            docx,
        } => {
            let (text, title, src_url) = if let Some(path) = archivo {
                let raw = fs::read_to_string(&path)?;
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("articulo")
                    .to_string();
                (raw, tema.unwrap_or(stem), fuente_url.unwrap_or_default())
            } else if let Some(u) = url {
                let fetched = fetch_source(&u, settings.air_gapped).await?;
                (
                    fetched["text"].as_str().unwrap_or("").to_string(),
                    tema.unwrap_or_else(|| fetched["title"].as_str().unwrap_or("").to_string()),
                    fuente_url.unwrap_or(u),
                )
            } else if let Some(t) = tema {
                (
                    format!("Artículo técnico-jurídico original para Astro sobre: {t}. Fundamenta las normas citables con el corpus local."),
                    t,
                    String::new(),
                )
            } else {
                anyhow::bail!("Indica --tema, --url o --archivo.");
            };

            let profile = AstroSchemaProfile::from_slug(&esquema_astro);
            let llm = OllamaLlm::new(settings.clone());
            let res = run_blog_with_profile(
                &text,
                &title,
                &src_url,
                &settings,
                &llm,
                &autor,
                palabras,
                !sin_agente,
                profile,
                &dominio,
                None,
            )
            .await?;
            let report = json!({
                "plan": res.plan,
                "scorecard": res.scorecard,
                "metricas": res.audit,
                "avisos": res.issues.iter().map(|i| i.to_string()).collect::<Vec<_>>(),
                "notas": res.notes,
            });
            let target = save_draft(&settings, "blog", &res.plan.title, &res.markdown, &report)?;
            println!(
                "Guardado: {} (SEO Scorecard: {}/100)",
                target.display(),
                res.scorecard.score
            );
            if docx {
                let bytes = markdown_to_docx_bytes(&res.markdown, &res.plan.title)?;
                let docx_path = target.with_extension("docx");
                fs::write(&docx_path, bytes)?;
                println!("DOCX: {}", docx_path.display());
            }
            for i in &res.issues {
                println!("  {i}");
            }
            Ok(if res.ok() { 0 } else { 2 })
        }
        Commands::Forense {
            archivos,
            datos,
            materia,
            expediente,
            solicitante,
            tribunal,
            objeto,
            perito,
            sin_agente,
            docx,
        } => {
            let llm = OllamaLlm::new(settings.clone());
            let (res, label) = if let Some(datos_path) = datos {
                let raw = fs::read_to_string(&datos_path)?;
                let intake: Value = serde_json::from_str(&raw)?;
                let exp = intake["expediente"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("borrador")
                    .to_string();
                let r = run_forensic_intake(&intake, &settings, &llm, !sin_agente).await?;
                (r, format!("Dictamen_forense_{exp}"))
            } else if !archivos.is_empty() {
                let intake = json!({
                    "expediente": expediente,
                    "solicitante": solicitante,
                    "tribunal_fiscalia": tribunal,
                    "objeto": objeto,
                    "perito": perito,
                    "materia_pericial": materia,
                });
                let refs: Vec<&Path> = archivos.iter().map(|p| p.as_path()).collect();
                let stem = archivos[0]
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("evidencia")
                    .to_string();
                let r = run_forensic_files(&refs, &intake, &settings, &llm, &materia, !sin_agente)
                    .await?;
                (r, format!("Dictamen_forense_{stem}"))
            } else {
                anyhow::bail!("Indica archivos de evidencia o --datos <caso.json>.");
            };

            let report = json!({
                "faltantes": res.missing,
                "hechos": res.facts,
                "avisos": res.issues.iter().map(|i| i.to_string()).collect::<Vec<_>>(),
                "notas": res.notes,
                "fuentes": res.passages.iter().map(|p| p.cite()).collect::<Vec<_>>(),
            });
            let target = save_draft(&settings, "forense", &label, &res.markdown, &report)?;
            println!("Guardado: {}", target.display());
            if docx {
                let bytes = markdown_to_docx_bytes(&res.markdown, &label)?;
                let docx_path = target.with_extension("docx");
                fs::write(&docx_path, bytes)?;
                println!("DOCX: {}", docx_path.display());
            }
            for m in &res.missing {
                println!("  - Falta: {m}");
            }
            for i in &res.issues {
                println!("  {i}");
            }
            Ok(if res.ok() { 0 } else { 2 })
        }
    }
}
