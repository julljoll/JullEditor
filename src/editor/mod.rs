pub mod center_panel;
pub mod left_panel;
pub mod markdown_preview;
pub mod right_panel;

use eframe::egui;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

use crate::config::{Settings, MODEL_DEFAULT, MODEL_LOW_RAM};
use crate::doctor::{collect_doctor_report, DoctorReport};
use crate::forensics::media::analyze;
use crate::installer::{run_windows_setup, SetupOptions};
use crate::llm::OllamaLlm;
use crate::modes::blog::{
    assist_blog_selection, compute_seo_scorecard, fetch_source, run_blog_with_profile,
    split_frontmatter_and_body, AstroSchemaProfile, BlogPlan, SeoScorecard,
};
use crate::modes::forensic::{
    assist_forensic_selection, check_consistency, run_forensic_unified, ForensicCaseInput,
    MateriaForense,
};
use crate::retrieval::{KnowledgeBase, Passage};
use crate::verify::{verify_citations, Issue};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    BlogAstro,
    ForensicReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewLayout {
    Edit,
    Preview,
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    Audit,
    RagInspector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlogInputKind {
    TopicWithRag,
    UrlOrSource,
}

pub enum BgMsg {
    DoctorDone(DoctorReport),
    RagSearchDone(Vec<Passage>, String, Vec<String>),
    StreamChunk(String),
    BlogDone(Result<crate::modes::blog::BlogResult, String>),
    ForensicDone(Result<crate::modes::forensic::ForensicResult, String>),
    AssistDone(Result<(String, Vec<Issue>), String>),
    SetupLog(String),
    SetupDone(Result<String, String>),
    StatusError(String),
}

pub struct BlogFormState {
    pub input_kind: BlogInputKind,
    pub profile: AstroSchemaProfile,
    pub topic_or_title: String,
    pub source_url: String,
    pub source_text: String,
    pub primary_keyword: String,
    pub secondary_keywords: String,
    pub meta_description: String,
    pub author: String,
    pub base_domain: String,
    pub target_words: usize,
    pub use_agent: bool,
}

impl Default for BlogFormState {
    fn default() -> Self {
        Self {
            input_kind: BlogInputKind::TopicWithRag,
            profile: AstroSchemaProfile::AstroForensicLegal,
            topic_or_title: String::new(),
            source_url: String::new(),
            source_text: String::new(),
            primary_keyword: String::new(),
            secondary_keywords: String::new(),
            meta_description: String::new(),
            author: "Equipo Editorial Forense".to_string(),
            base_domain: "https://tudominio.com".to_string(),
            target_words: 1200,
            use_agent: true,
        }
    }
}

pub struct ForensicFormState {
    pub materia: MateriaForense,
    pub expediente: String,
    pub solicitante: String,
    pub tribunal_fiscalia: String,
    pub objeto: String,
    pub perito_nombre: String,
    pub perito_credenciales: String,
    pub perito_registro: String,
    pub entrega: String,
    pub ciudad: String,
    pub evidence_paths: Vec<PathBuf>,
    pub evidence_facts: Vec<Value>,
    pub hallazgos_text: String,
    pub herramientas_text: String,
    pub limitaciones_text: String,
    pub use_agent: bool,
}

impl Default for ForensicFormState {
    fn default() -> Self {
        Self {
            materia: MateriaForense::WhatsApp,
            expediente: String::new(),
            solicitante: String::new(),
            tribunal_fiscalia: String::new(),
            objeto: String::new(),
            perito_nombre: String::new(),
            perito_credenciales: String::new(),
            perito_registro: String::new(),
            entrega: String::new(),
            ciudad: String::new(),
            evidence_paths: Vec::new(),
            evidence_facts: Vec::new(),
            hallazgos_text: String::new(),
            herramientas_text: String::new(),
            limitaciones_text: String::new(),
            use_agent: true,
        }
    }
}

pub struct JullEditorApp {
    pub settings: Settings,
    pub rt: Arc<Runtime>,
    pub tx: mpsc::UnboundedSender<BgMsg>,
    pub rx: mpsc::UnboundedReceiver<BgMsg>,

    pub mode: EditorMode,
    pub layout: ViewLayout,
    pub right_tab: RightTab,

    pub blog_form: BlogFormState,
    pub forensic_form: ForensicFormState,

    pub markdown: String,
    pub busy: bool,
    pub busy_label: String,
    pub toast: Option<(String, bool)>, // (message, is_error)
    pub setup_logs: Vec<String>,
    pub show_setup_modal: bool,

    pub doctor: Option<DoctorReport>,
    pub passages: Vec<Passage>,
    pub rag_results: Vec<Passage>,
    pub rag_query: String,
    pub rag_backend: String,
    pub selected_pid: Option<String>,
    pub notes: Vec<String>,

    pub issues: Vec<Issue>,
    pub last_scorecard: Option<SeoScorecard>,
    pub last_copied_ratio: f64,
    pub pending_todos_count: usize,
}

impl JullEditorApp {
    pub fn new(settings: Settings) -> Self {
        let rt = Arc::new(
            Runtime::new().expect("No se pudo inicializar el runtime Tokio para JullEditor"),
        );
        let (tx, rx) = mpsc::unbounded_channel();
        let app = Self {
            settings,
            rt,
            tx,
            rx,
            mode: EditorMode::BlogAstro,
            layout: ViewLayout::Split,
            right_tab: RightTab::Audit,
            blog_form: BlogFormState::default(),
            forensic_form: ForensicFormState::default(),
            markdown: String::new(),
            busy: false,
            busy_label: String::new(),
            toast: None,
            setup_logs: Vec::new(),
            show_setup_modal: false,
            doctor: None,
            passages: Vec::new(),
            rag_results: Vec::new(),
            rag_query: String::new(),
            rag_backend: "local".to_string(),
            selected_pid: None,
            notes: Vec::new(),
            issues: Vec::new(),
            last_scorecard: None,
            last_copied_ratio: 0.0,
            pending_todos_count: 0,
        };
        app.trigger_doctor();
        app
    }

    pub fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error));
    }

    pub fn current_blog_plan(&self) -> BlogPlan {
        let sec_kws: Vec<String> = self
            .blog_form
            .secondary_keywords
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        BlogPlan {
            primary_keyword: self.blog_form.primary_keyword.trim().to_string(),
            secondary_keywords: sec_kws,
            search_intent: "informacional".to_string(),
            title: self.blog_form.topic_or_title.trim().to_string(),
            description: self.blog_form.meta_description.trim().to_string(),
            outline: vec![],
            faq: vec![],
            legal_relevant: true,
            legal_queries: vec![],
        }
    }

    pub fn recompute_live_audit(&mut self) {
        let (_, body) = split_frontmatter_and_body(&self.markdown);
        self.pending_todos_count = self.markdown.matches("[POR COMPLETAR").count();

        match self.mode {
            EditorMode::BlogAstro => {
                let plan = self.current_blog_plan();
                let mut sc = compute_seo_scorecard(
                    &plan,
                    &body,
                    self.blog_form.target_words,
                    self.blog_form.source_url.trim(),
                    self.blog_form.base_domain.trim(),
                );
                sc.audit.copied_ratio = self.last_copied_ratio;
                self.last_scorecard = Some(sc);
                self.issues = verify_citations(&body, &self.passages, false);
            }
            EditorMode::ForensicReport => {
                let mut issues = verify_citations(&body, &self.passages, false);
                let allowed = self.forensic_allowed_blob();
                issues.extend(check_consistency(&body, &allowed));
                self.issues = issues;
                self.last_scorecard = None;
            }
        }
    }

    pub fn forensic_allowed_blob(&self) -> Value {
        json!({
            "expediente": self.forensic_form.expediente,
            "solicitante": self.forensic_form.solicitante,
            "tribunal_fiscalia": self.forensic_form.tribunal_fiscalia,
            "objeto": self.forensic_form.objeto,
            "perito": self.forensic_form.perito_nombre,
            "hallazgos": self.forensic_form.hallazgos_text,
            "herramientas": self.forensic_form.herramientas_text,
            "hechos_medidos": self.forensic_form.evidence_facts,
        })
    }

    pub fn trigger_doctor(&self) {
        let settings = self.settings.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let report = collect_doctor_report(&settings).await;
            let _ = tx.send(BgMsg::DoctorDone(report));
        });
    }

    pub fn trigger_rag_search(&mut self) {
        let q = self.rag_query.trim().to_string();
        if q.chars().count() < 2 {
            self.set_toast("Escribe al menos 2 caracteres para buscar en el corpus.", true);
            return;
        }
        let settings = self.settings.clone();
        let mode_str = match self.mode {
            EditorMode::BlogAstro => "blog",
            EditorMode::ForensicReport => "forense",
        };
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let mut kb = KnowledgeBase::new(settings, mode_str);
            let hits = kb.retrieve(&[q], 8, 8).await;
            let backend = if kb.last_backend.is_empty() {
                "local".to_string()
            } else {
                kb.last_backend.clone()
            };
            let _ = tx.send(BgMsg::RagSearchDone(hits, backend, kb.notes));
        });
    }

    pub fn trigger_generate_blog(&mut self) {
        if self.busy {
            return;
        }
        let settings = self.settings.clone();
        let llm = OllamaLlm::new(settings.clone());
        let tx = self.tx.clone();
        let input_kind = self.blog_form.input_kind;
        let topic_or_title = self.blog_form.topic_or_title.trim().to_string();
        let source_url = self.blog_form.source_url.trim().to_string();
        let source_text = self.blog_form.source_text.trim().to_string();
        let author = self.blog_form.author.trim().to_string();
        let target_words = self.blog_form.target_words;
        let use_agent = self.blog_form.use_agent;
        let profile = self.blog_form.profile;
        let base_domain = self.blog_form.base_domain.trim().to_string();

        if input_kind == BlogInputKind::TopicWithRag && topic_or_title.is_empty() && source_text.is_empty() {
            self.set_toast("Indica un tema jurídico-forense o pega texto base.", true);
            return;
        }
        if input_kind == BlogInputKind::UrlOrSource && source_url.is_empty() && source_text.is_empty() {
            self.set_toast("Indica una URL pública o pega el texto fuente.", true);
            return;
        }

        self.busy = true;
        self.busy_label = format!("Redactando artículo Astro con {}…", self.settings.model);
        self.markdown.clear();
        self.notes.clear();

        self.rt.spawn(async move {
            let (final_text, final_title, final_url) = match input_kind {
                BlogInputKind::TopicWithRag => {
                    let brief = if source_text.is_empty() {
                        format!(
                            "Artículo técnico-jurídico y de informática forense original para blog en Astro sobre: {topic_or_title}. Fundamenta las normas citables usando exclusivamente el corpus local."
                        )
                    } else {
                        source_text
                    };
                    (brief, topic_or_title, String::new())
                }
                BlogInputKind::UrlOrSource => {
                    if !source_text.is_empty() {
                        (source_text, topic_or_title, source_url)
                    } else {
                        match fetch_source(&source_url, settings.air_gapped).await {
                            Ok(fetched) => (
                                fetched["text"].as_str().unwrap_or("").to_string(),
                                if topic_or_title.is_empty() {
                                    fetched["title"].as_str().unwrap_or("").to_string()
                                } else {
                                    topic_or_title
                                },
                                fetched["url"].as_str().unwrap_or(&source_url).to_string(),
                            ),
                            Err(e) => {
                                let _ = tx.send(BgMsg::StatusError(format!("Error extrayendo URL: {e}")));
                                return;
                            }
                        }
                    }
                }
            };

            let (stx, mut srx) = mpsc::unbounded_channel::<String>();
            let tx_fwd = tx.clone();
            tokio::spawn(async move {
                while let Some(piece) = srx.recv().await {
                    let _ = tx_fwd.send(BgMsg::StreamChunk(piece));
                }
            });

            let res = run_blog_with_profile(
                &final_text,
                &final_title,
                &final_url,
                &settings,
                &llm,
                if author.is_empty() { "Equipo editorial" } else { &author },
                target_words,
                use_agent,
                profile,
                &base_domain,
                Some(stx),
            )
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::BlogDone(res));
        });
    }

    pub fn add_forensic_files(&mut self, paths: Vec<PathBuf>) {
        for p in paths {
            match analyze(&p, "auto") {
                Ok(facts) => {
                    self.forensic_form.evidence_paths.push(p);
                    self.forensic_form.evidence_facts.push(facts);
                    self.set_toast("Evidencia analizada determinísticamente en Rust.", false);
                }
                Err(e) => {
                    self.set_toast(format!("No se pudo analizar {}: {e}", p.display()), true);
                }
            }
        }
        self.recompute_live_audit();
    }

    pub fn trigger_generate_forensic(&mut self) {
        if self.busy {
            return;
        }
        let hallazgos: Vec<String> = self
            .forensic_form
            .hallazgos_text
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        let herramientas: Vec<String> = self
            .forensic_form
            .herramientas_text
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        let limites: Vec<String> = self
            .forensic_form
            .limitaciones_text
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();

        if self.forensic_form.evidence_paths.is_empty() && hallazgos.is_empty() {
            self.set_toast(
                "Agrega al menos un archivo de evidencia o un hallazgo constatado por el perito.",
                true,
            );
            return;
        }

        let input = ForensicCaseInput {
            expediente: self.forensic_form.expediente.trim().to_string(),
            solicitante: self.forensic_form.solicitante.trim().to_string(),
            tribunal_fiscalia: self.forensic_form.tribunal_fiscalia.trim().to_string(),
            objeto: self.forensic_form.objeto.trim().to_string(),
            materia_pericial: self.forensic_form.materia,
            perito_nombre: self.forensic_form.perito_nombre.trim().to_string(),
            perito_credenciales: self.forensic_form.perito_credenciales.trim().to_string(),
            perito_registro: self.forensic_form.perito_registro.trim().to_string(),
            entrega: self.forensic_form.entrega.trim().to_string(),
            ciudad: self.forensic_form.ciudad.trim().to_string(),
            archivos_evidencia: self.forensic_form.evidence_paths.clone(),
            hallazgos_perito: hallazgos,
            herramientas_perito: herramientas,
            limitaciones_adicionales: limites,
        };

        let settings = self.settings.clone();
        let llm = OllamaLlm::new(settings.clone());
        let use_agent = self.forensic_form.use_agent;
        let tx = self.tx.clone();

        self.busy = true;
        self.busy_label = format!(
            "Redactando dictamen forense con {} bajo marco anti-alucinación…",
            self.settings.model
        );
        self.markdown.clear();
        self.notes.clear();

        self.rt.spawn(async move {
            let (stx, mut srx) = mpsc::unbounded_channel::<String>();
            let tx_fwd = tx.clone();
            tokio::spawn(async move {
                while let Some(piece) = srx.recv().await {
                    let _ = tx_fwd.send(BgMsg::StreamChunk(piece));
                }
            });
            let res = run_forensic_unified(&input, &settings, &llm, use_agent, Some(stx))
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::ForensicDone(res));
        });
    }

    pub fn trigger_assist(&mut self, action: &'static str) {
        if self.busy {
            return;
        }
        if self.markdown.trim().is_empty() {
            self.set_toast("No hay texto en el editor para asistir.", true);
            return;
        }
        let settings = self.settings.clone();
        let llm = OllamaLlm::new(settings);
        let content = self.markdown.clone();
        let passages = self.passages.clone();
        let mode = self.mode;
        let allowed = self.forensic_allowed_blob();
        let tx = self.tx.clone();

        self.busy = true;
        self.busy_label = format!("Aplicando acción '{action}' con IBM Granite…");

        self.rt.spawn(async move {
            let result = match mode {
                EditorMode::BlogAstro => assist_blog_selection(action, &content, &passages, &llm)
                    .await
                    .map(|text| {
                        let (_, body) = split_frontmatter_and_body(&text);
                        let iss = verify_citations(&body, &passages, false);
                        (text, iss)
                    })
                    .map_err(|e| e.to_string()),
                EditorMode::ForensicReport => {
                    assist_forensic_selection(action, &content, &passages, &allowed, &llm)
                        .await
                        .map_err(|e| e.to_string())
                }
            };
            let _ = tx.send(BgMsg::AssistDone(result));
        });
    }

    pub fn trigger_windows_setup(&mut self, all_ibm: bool) {
        if self.busy {
            return;
        }
        self.show_setup_modal = true;
        self.setup_logs.clear();
        self.setup_logs
            .push("Iniciando instalación/verificación integral de Ollama + Modelos IBM Granite…".to_string());
        self.busy = true;
        self.busy_label = "Instalando/verificando modelos IBM Granite…".to_string();

        let settings = self.settings.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let opts = SetupOptions {
                all_ibm_models: all_ibm,
                create_shortcut: true,
            };
            let tx_log = tx.clone();
            let res = run_windows_setup(&settings, &opts, |line| {
                let _ = tx_log.send(BgMsg::SetupLog(line));
            })
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(BgMsg::SetupDone(res));
        });
    }

    fn drain_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgMsg::DoctorDone(report) => {
                    self.doctor = Some(report);
                }
                BgMsg::RagSearchDone(hits, backend, notes) => {
                    self.rag_results = hits;
                    self.rag_backend = backend;
                    self.notes = notes;
                    self.right_tab = RightTab::RagInspector;
                }
                BgMsg::StreamChunk(piece) => {
                    self.markdown.push_str(&piece);
                }
                BgMsg::BlogDone(Ok(res)) => {
                    self.busy = false;
                    self.markdown = res.markdown;
                    self.blog_form.topic_or_title = res.plan.title.clone();
                    self.blog_form.primary_keyword = res.plan.primary_keyword.clone();
                    self.blog_form.secondary_keywords = res.plan.secondary_keywords.join(", ");
                    self.blog_form.meta_description = res.plan.description.clone();
                    self.last_copied_ratio = res.audit.copied_ratio;
                    self.last_scorecard = Some(res.scorecard);
                    self.passages = res.passages;
                    self.issues = res.issues;
                    self.notes = res.notes;
                    self.pending_todos_count = self.markdown.matches("[POR COMPLETAR").count();
                    self.right_tab = RightTab::Audit;
                    self.set_toast("Artículo SEO para Astro redactado y auditado.", false);
                }
                BgMsg::BlogDone(Err(e)) => {
                    self.busy = false;
                    self.set_toast(format!("Error al redactar artículo: {e}"), true);
                }
                BgMsg::ForensicDone(Ok(res)) => {
                    self.busy = false;
                    self.markdown = res.markdown;
                    self.passages = res.passages;
                    self.issues = res.issues;
                    self.notes = res.notes;
                    if !res.facts.is_empty() {
                        self.forensic_form.evidence_facts = res.facts;
                    }
                    self.pending_todos_count = self.markdown.matches("[POR COMPLETAR").count();
                    self.right_tab = RightTab::Audit;
                    self.set_toast(
                        "Dictamen pericial forense redactado bajo marco anti-alucinación.",
                        false,
                    );
                }
                BgMsg::ForensicDone(Err(e)) => {
                    self.busy = false;
                    self.set_toast(format!("Error al redactar dictamen: {e}"), true);
                }
                BgMsg::AssistDone(Ok((text, issues))) => {
                    self.busy = false;
                    self.markdown = text;
                    self.issues = issues;
                    self.recompute_live_audit();
                    self.set_toast("Asistencia IBM Granite aplicada y verificada.", false);
                }
                BgMsg::AssistDone(Err(e)) => {
                    self.busy = false;
                    self.set_toast(format!("Error en asistencia IA: {e}"), true);
                }
                BgMsg::SetupLog(line) => {
                    self.setup_logs.push(line);
                }
                BgMsg::SetupDone(Ok(summary)) => {
                    self.busy = false;
                    self.setup_logs.push(format!("✔ {summary}"));
                    self.set_toast(summary, false);
                    self.trigger_doctor();
                }
                BgMsg::SetupDone(Err(e)) => {
                    self.busy = false;
                    self.setup_logs.push(format!("✖ {e}"));
                    self.set_toast(format!("Error en setup Windows: {e}"), true);
                }
                BgMsg::StatusError(e) => {
                    self.busy = false;
                    self.set_toast(e, true);
                }
            }
        }
    }

    fn render_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .exact_height(56.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.label(
                        egui::RichText::new("⚖ JullEditor")
                            .strong()
                            .size(18.0)
                            .color(egui::Color32::from_rgb(130, 180, 255)),
                    );
                    ui.label(
                        egui::RichText::new("v6.0 · IBM Granite")
                            .small()
                            .color(egui::Color32::GRAY),
                    );
                    ui.separator();

                    let blog_selected = self.mode == EditorMode::BlogAstro;
                    if ui
                        .selectable_label(blog_selected, "✍ Blog SEO → Astro")
                        .clicked()
                    {
                        self.mode = EditorMode::BlogAstro;
                        self.recompute_live_audit();
                    }
                    if ui
                        .selectable_label(!blog_selected, "⚖ Dictamen Forense Informático")
                        .clicked()
                    {
                        self.mode = EditorMode::ForensicReport;
                        self.recompute_live_audit();
                    }

                    ui.separator();
                    egui::ComboBox::from_id_salt("ibm_model_combo")
                        .selected_text(format!("IBM: {}", self.settings.model))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.settings.model,
                                MODEL_DEFAULT.to_string(),
                                "granite4.2:8b (Recomendado ≥12 GB)",
                            );
                            ui.selectable_value(
                                &mut self.settings.model,
                                MODEL_LOW_RAM.to_string(),
                                "granite4.2:3b (Ligero <12 GB)",
                            );
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("⚙ Instalar Modelos IBM").clicked() {
                            self.trigger_windows_setup(true);
                        }
                        if ui.button("⟳ Doctor").clicked() {
                            self.trigger_doctor();
                        }
                        let (status_txt, status_col) = match &self.doctor {
                            Some(d) if d.overall_status == "ok" => (
                                format!(
                                    "● RAG OK ({} frags)",
                                    d.corpus_stats["chunks"].as_u64().unwrap_or(0)
                                ),
                                egui::Color32::from_rgb(80, 210, 120),
                            ),
                            Some(d) if d.overall_status == "degraded" => (
                                "● Degradado (sin Ollama/ffprobe)".to_string(),
                                egui::Color32::from_rgb(240, 190, 70),
                            ),
                            Some(_) => (
                                "● Revisar Ollama/IBM".to_string(),
                                egui::Color32::from_rgb(240, 100, 90),
                            ),
                            None => (
                                "● Verificando…".to_string(),
                                egui::Color32::GRAY,
                            ),
                        };
                        ui.label(egui::RichText::new(status_txt).color(status_col).small());
                    });
                });
            });
    }
}

impl eframe::App for JullEditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_messages();
        if self.busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }

        self.render_top_bar(ctx);

        // Barra inferior de estado
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(26.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if self.busy {
                        ui.spinner();
                        ui.label(&self.busy_label);
                    } else if let Some((msg, is_err)) = &self.toast {
                        let col = if *is_err {
                            egui::Color32::from_rgb(255, 115, 115)
                        } else {
                            egui::Color32::from_rgb(100, 220, 140)
                        };
                        ui.label(egui::RichText::new(msg).color(col));
                    } else {
                        ui.label(
                            egui::RichText::new(
                                "Marco anti-alucinación activo · Sólo modelos IBM Granite + RAG local Docling",
                            )
                            .small()
                            .color(egui::Color32::GRAY),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let words = self.markdown.split_whitespace().count();
                        ui.label(
                            egui::RichText::new(format!(
                                "{words} palabras · {} [POR COMPLETAR]",
                                self.pending_todos_count
                            ))
                            .small()
                            .color(egui::Color32::GRAY),
                        );
                    });
                });
            });

        // Panel izquierdo adaptativo
        egui::SidePanel::left("left_panel")
            .resizable(true)
            .default_width(330.0)
            .min_width(270.0)
            .show(ctx, |ui| {
                left_panel::render_left_panel(self, ui);
            });

        // Panel derecho: Auditoría + RAG Inspector
        egui::SidePanel::right("right_panel")
            .resizable(true)
            .default_width(330.0)
            .min_width(260.0)
            .show(ctx, |ui| {
                right_panel::render_right_panel(self, ui);
            });

        // Panel central: Editor Markdown + Vista Previa
        egui::CentralPanel::default().show(ctx, |ui| {
            center_panel::render_center_panel(self, ui);
        });

        // Ventana de progreso de instalación de modelos IBM en Windows
        if self.show_setup_modal {
            let mut open = self.show_setup_modal;
            egui::Window::new("Instalación Integral Windows — Ollama y Modelos IBM Granite")
                .open(&mut open)
                .default_width(560.0)
                .show(ctx, |ui| {
                    ui.label("Descarga/verifica Ollama, granite4.2:8b, granite4.2:3b, granite-embedding:278m e índice RAG local:");
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &self.setup_logs {
                                ui.monospace(line);
                            }
                        });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!self.busy, egui::Button::new("Instalar Todos los Modelos IBM")).clicked() {
                            self.trigger_windows_setup(true);
                        }
                        if ui.add_enabled(!self.busy, egui::Button::new("Sólo Modelo Recomendado + Embeddings")).clicked() {
                            self.trigger_windows_setup(false);
                        }
                    });
                });
            self.show_setup_modal = open;
        }
    }
}

pub fn launch_gui(settings: Settings) -> anyhow::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("JullEditor v6.0 — Editor IBM Granite (Astro SEO & Dictámenes Forenses)")
            .with_inner_size([1380.0, 840.0])
            .with_min_inner_size([980.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "JullEditor",
        options,
        Box::new(move |cc| {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = egui::Color32::from_rgb(20, 23, 30);
            visuals.window_fill = egui::Color32::from_rgb(26, 30, 39);
            cc.egui_ctx.set_visuals(visuals);
            Ok(Box::new(JullEditorApp::new(settings)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("No se pudo iniciar la interfaz gráfica nativa: {e}"))
}
