use chrono::Local;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::agents::agentic_retrieve;
use crate::config::Settings;
use crate::forensics::media::analyze;
use crate::forensics::report::{
    render_hechos_files, render_identificacion_files, render_limitaciones_files,
    render_material_files, AVISO,
};
use crate::llm::TextLlm;
use crate::retrieval::{format_context, KnowledgeBase, Passage};
use crate::verify::{has_errors, render_references, verify_citations, Issue};

const TODO: &str = "[POR COMPLETAR";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MateriaForense {
    #[default]
    WhatsApp,
    Audio,
    Imagen,
    Captura,
    DocumentoElectronico,
    CorreoRed,
    SistemaLogs,
}

impl MateriaForense {
    pub fn all() -> &'static [Self] {
        &[
            Self::WhatsApp,
            Self::Audio,
            Self::Imagen,
            Self::Captura,
            Self::DocumentoElectronico,
            Self::CorreoRed,
            Self::SistemaLogs,
        ]
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::WhatsApp => "whatsapp",
            Self::Audio => "audio",
            Self::Imagen => "imagen",
            Self::Captura => "captura",
            Self::DocumentoElectronico => "documento",
            Self::CorreoRed => "correo_red",
            Self::SistemaLogs => "sistema_logs",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::WhatsApp => "WhatsApp / Mensajería instantánea",
            Self::Audio => "Audio / Notas de voz digitales",
            Self::Imagen => "Fotografía digital / EXIF",
            Self::Captura => "Capturas de pantalla",
            Self::DocumentoElectronico => "Documento y Firma Electrónica",
            Self::CorreoRed => "Correo electrónico / Cabeceras IP-DNS",
            Self::SistemaLogs => "Logs de sistema / Incidentes",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        let m = s.to_lowercase();
        if m.contains("audio") {
            Self::Audio
        } else if m.contains("imagen") || m.contains("foto") {
            Self::Imagen
        } else if m.contains("captura") || m.contains("screen") {
            Self::Captura
        } else if m.contains("doc") || m.contains("firma") {
            Self::DocumentoElectronico
        } else if m.contains("correo") || m.contains("email") || m.contains("red") {
            Self::CorreoRed
        } else if m.contains("log") || m.contains("sistema") || m.contains("incidente") {
            Self::SistemaLogs
        } else {
            Self::WhatsApp
        }
    }

    pub fn query(self) -> &'static str {
        match self {
            Self::WhatsApp => "análisis forense dispositivos móviles aplicaciones de mensajería WhatsApp",
            Self::Audio => "evidencia digital audio notas de voz análisis forense",
            Self::Imagen => "evidencia digital imágenes fotografías metadatos análisis forense",
            Self::Captura => "captura de pantalla evidencia digital reproducción",
            Self::DocumentoElectronico => "documento electrónico firma electrónica valor probatorio",
            Self::CorreoRed => "correo electrónico cabeceras dirección IP evidencia digital delitos informáticos",
            Self::SistemaLogs => "registros de auditoría logs incidentes informáticos acceso indebido delitos informáticos",
        }
    }
}

const QUERIES_BASE: &[&str] = &[
    "identificación recolección adquisición y preservación de evidencia digital",
    "cadena de custodia de evidencias integridad hash",
    "mensaje de datos eficacia probatoria",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ForensicCaseInput {
    pub expediente: String,
    pub solicitante: String,
    pub tribunal_fiscalia: String,
    pub objeto: String,
    pub materia_pericial: MateriaForense,
    pub perito_nombre: String,
    pub perito_credenciales: String,
    pub perito_registro: String,
    pub entrega: String,
    pub ciudad: String,
    pub archivos_evidencia: Vec<PathBuf>,
    pub hallazgos_perito: Vec<String>,
    pub herramientas_perito: Vec<String>,
    pub limitaciones_adicionales: Vec<String>,
}

pub fn plantilla_informe() -> Value {
    json!({
        "tipo": "informe_forense",
        "expediente": "",
        "solicitante": "",
        "tribunal_fiscalia": "",
        "objeto": "Puntos periciales solicitados",
        "materia_pericial": "whatsapp",
        "perito": {"nombre": "", "credenciales": "", "registro": ""},
        "material": [{"descripcion": "Nota de voz recibida por WhatsApp", "nombre_archivo": "", "sha256": ""}],
        "hechos_constatados": ["Hecho comprobado por el perito, con su herramienta y valor medido."],
        "herramientas": ["Herramienta y versión usadas por el perito"],
        "limitaciones_adicionales": [],
        "entrega": "",
        "ciudad": ""
    })
}

const SYSTEM_PROMPT: &str = "Eres un asistente de redacción de dictámenes periciales forenses de informática jurídica en español de Venezuela.\nREGLAS INVIOLABLES:\n1. Sólo puedes afirmar lo que conste en los DATOS DEL PERITO / MEDICIONES o en los PASAJES NORMATIVOS entregados.\n2. Cita las normas únicamente con la etiqueta del pasaje, así: [S1]. No cites artículos ni normas que no estén en los pasajes.\n3. No concluyas autenticidad, autoría ni manipulación. Usa lenguaje de compatibilidad: \"es compatible con\", \"no se observan indicios de … en las propiedades examinadas\".\n4. No inventes valores, fechas, hashes ni nombres de herramientas. Si falta un dato, escribe [POR COMPLETAR].\n5. Redacta exactamente tres secciones, con estos encabezados y en este orden:\n## 4. Metodología y normas de referencia\n## 6. Consideraciones técnicas\n## 8. Conclusiones\nEn «8. Conclusiones» enumera conclusiones numeradas y remite a la sección 5 con \"(ver 5.n)\".";

#[derive(Debug, Clone, Serialize)]
pub struct ForensicResult {
    pub markdown: String,
    pub facts: Vec<Value>,
    pub passages: Vec<Passage>,
    pub missing: Vec<String>,
    pub issues: Vec<Issue>,
    pub notes: Vec<String>,
}

impl ForensicResult {
    pub fn ok(&self) -> bool {
        !has_errors(&self.issues) && self.missing.is_empty()
    }
}

pub fn check_consistency(text: &str, allowed_blob: &Value) -> Vec<Issue> {
    static HEX_RE: OnceLock<Regex> = OnceLock::new();
    static DATE_RE: OnceLock<Regex> = OnceLock::new();
    let hex_re = HEX_RE.get_or_init(|| Regex::new(r"(?i)\b[0-9a-f]{32,128}\b").unwrap());
    let date_re = DATE_RE.get_or_init(|| Regex::new(r"\b\d{4}-\d{2}-\d{2}\b").unwrap());

    let blob = serde_json::to_string(allowed_blob)
        .unwrap_or_default()
        .to_lowercase();
    let today = Local::now().format("%Y-%m-%d").to_string();
    let mut out = Vec::new();

    let hexes: HashSet<String> = hex_re
        .find_iter(text)
        .map(|m| m.as_str().to_lowercase())
        .collect();
    for h in hexes {
        if !blob.contains(&h) {
            let preview: String = h.chars().take(16).collect();
            out.push(Issue::new(
                "error",
                "HECHO_NO_RESPALDADO",
                format!("Hash inventado o alterado: {preview}…"),
            ));
        }
    }

    let dates: HashSet<String> = date_re
        .find_iter(text)
        .map(|m| m.as_str().to_string())
        .collect();
    for d in dates {
        if !blob.contains(&d) && d != today {
            out.push(Issue::new(
                "error",
                "HECHO_NO_RESPALDADO",
                format!("Fecha {d} no consta en los datos del perito."),
            ));
        }
    }

    let low = text.to_lowercase();
    for f in [
        "es auténtic",
        "es autentic",
        "ha sido manipulad",
        "no ha sido manipulad",
        "fue editad",
    ] {
        if low.contains(f) {
            out.push(Issue::new(
                "error",
                "CONCLUSION_NO_PERMITIDA",
                format!("El texto afirma «{f}…»: el borrador sólo puede describir compatibilidades."),
            ));
        }
    }
    out
}

fn split_sections(text: &str) -> std::collections::HashMap<String, String> {
    static SEC_HEAD: OnceLock<Regex> = OnceLock::new();
    let re = SEC_HEAD.get_or_init(|| Regex::new(r"(?m)^##\s*(\d+)\.").unwrap());
    let matches: Vec<_> = re.captures_iter(text).collect();
    let mut out = std::collections::HashMap::new();
    for (i, cap) in matches.iter().enumerate() {
        let start = cap.get(0).unwrap().start();
        let end = if i + 1 < matches.len() {
            matches[i + 1].get(0).unwrap().start()
        } else {
            text.len()
        };
        let num = cap.get(1).unwrap().as_str().to_string();
        out.insert(num, format!("{}\n", text[start..end].trim()));
    }
    out
}

fn render_cadena_custodia(intake: &Value) -> String {
    let entrega = match intake["entrega"].as_str() {
        Some(s) if !s.trim().is_empty() => s.trim(),
        _ => "—",
    };
    format!(
        "## 9. Cadena de custodia (PRCC)\n\n_Formato de apoyo; debe ajustarse al Manual Único de Cadena de Custodia de Evidencias aplicable y completarse por quien custodia la evidencia._\n\n| Fecha y hora | Entregado por | Recibido por | Motivo | Estado del embalaje/soporte | Firma |\n|---|---|---|---|---|---|\n| {TODO}] | {entrega} | {TODO}] | Recepción para pericia | {TODO}] | |\n"
    )
}

fn render_firma(intake: &Value) -> String {
    let (nombre, cred) = if let Some(s) = intake["perito"].as_str() {
        (
            if s.trim().is_empty() {
                format!("{TODO}]")
            } else {
                s.to_string()
            },
            format!("{TODO}]"),
        )
    } else {
        let p = &intake["perito"];
        let nom = p["nombre"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("{TODO}]"));
        let creds: Vec<&str> = [p["credenciales"].as_str(), p["registro"].as_str()]
            .into_iter()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .collect();
        let cred_str = if creds.is_empty() {
            format!("{TODO}]")
        } else {
            creds.join(" · ")
        };
        (nom, cred_str)
    };
    let ciudad = intake["ciudad"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{TODO}]"));
    format!(
        "\n---\n\n**Perito responsable:** {nombre}  \n**Credenciales / registro:** {cred}  \n**Firma:** ______________________  \n**Lugar y fecha:** {ciudad}\n"
    )
}

pub async fn run_forensic_unified(
    input: &ForensicCaseInput,
    settings: &Settings,
    llm: &dyn TextLlm,
    use_agent: bool,
    stream_tx: Option<tokio::sync::mpsc::UnboundedSender<String>>,
) -> anyhow::Result<ForensicResult> {
    let mut facts_list = Vec::with_capacity(input.archivos_evidencia.len());
    for p in &input.archivos_evidencia {
        facts_list.push(analyze(p, "auto")?);
    }

    let intake_json = json!({
        "expediente": input.expediente,
        "solicitante": input.solicitante,
        "tribunal_fiscalia": input.tribunal_fiscalia,
        "objeto": input.objeto,
        "materia_pericial": input.materia_pericial.slug(),
        "perito": {
            "nombre": input.perito_nombre,
            "credenciales": input.perito_credenciales,
            "registro": input.perito_registro,
        },
        "hallazgos_perito": input.hallazgos_perito,
        "herramientas": input.herramientas_perito,
        "limitaciones_adicionales": input.limitaciones_adicionales,
        "entrega": input.entrega,
        "ciudad": input.ciudad,
    });

    let mut queries: Vec<String> = QUERIES_BASE.iter().map(|s| s.to_string()).collect();
    queries.push(input.materia_pericial.query().to_string());
    for f in &facts_list {
        if let Some(m) = f["modalidad"].as_str() {
            let q = MateriaForense::from_str_loose(m).query();
            if !queries.iter().any(|x| x == q) {
                queries.push(q.to_string());
            }
        }
    }
    if !input.objeto.trim().is_empty() {
        queries.push(input.objeto.chars().take(140).collect());
    }

    let mut kb = KnowledgeBase::new(settings.clone(), "forense");
    let task = format!(
        "dictamen pericial informático-jurídico: {} {}",
        input.materia_pericial.label(),
        input.objeto
    );
    let (passages, notes) =
        agentic_retrieve(&mut kb, Some(llm), &task, &queries, 8, use_agent).await;

    let combined_data = json!({
        "solicitud": intake_json,
        "hechos_medidos_en_rust": facts_list,
    });
    let ctx = format_context(&passages, 1400);
    let user_prompt = format!(
        "OBJETO DE LA PERICIA: {}\n\nDATOS DEL PERITO Y MEDICIONES DETERMINISTAS (única fuente de hechos, JSON):\n{}\n\nPASAJES NORMATIVOS DEL RAG (única fuente de derecho y norma técnica):\n{}\n\nRedacta las secciones 4, 6 y 8 siguiendo estrictamente las reglas.",
        if input.objeto.trim().is_empty() { "[POR COMPLETAR]" } else { input.objeto.trim() },
        serde_json::to_string_pretty(&combined_data).unwrap_or_default(),
        if ctx.is_empty() { "(ninguno recuperado)" } else { &ctx }
    );

    let text = llm
        .generate_streaming(SYSTEM_PROMPT, &user_prompt, 0.2, 2500, stream_tx)
        .await?;
    let mut issues = verify_citations(&text, &passages, false);
    issues.extend(check_consistency(&text, &combined_data));
    let sec = split_sections(&text);

    let mut hechos_md = if !facts_list.is_empty() {
        render_hechos_files(&facts_list)
    } else {
        "## 5. Hechos constatados\n\n_Transcritos de lo que comprobó el perito; el redactor no los recalculó._\n".to_string()
    };

    if !input.herramientas_perito.is_empty() {
        hechos_md.push_str(&format!(
            "\n**Herramientas declaradas por el perito:** {}.\n",
            input.herramientas_perito.join("; ")
        ));
    }
    if !input.hallazgos_perito.is_empty() {
        let base_idx = facts_list.len();
        hechos_md.push_str("\n### Hallazgos adicionales declarados por el perito\n\n");
        for (i, h) in input.hallazgos_perito.iter().enumerate() {
            hechos_md.push_str(&format!("{}. **5.{}** {h}\n", i + 1, base_idx + i + 1));
        }
    }

    let mut material_md = if !facts_list.is_empty() {
        render_material_files(&facts_list)
    } else {
        format!("## 3. Material examinado\n\n{TODO}: adjuntar archivos de evidencia o consignar hashes SHA-256.]\n")
    };
    if !input.tribunal_fiscalia.trim().is_empty() {
        material_md = format!("_Tribunal / Fiscalía:_ {}\n\n{material_md}", input.tribunal_fiscalia.trim());
    }

    let mut limit_md = render_limitaciones_files(&facts_list);
    for extra in &input.limitaciones_adicionales {
        if !extra.trim().is_empty() {
            limit_md.push_str(&format!("- {extra}\n"));
        }
    }

    let sec4 = sec
        .get("4")
        .cloned()
        .unwrap_or_else(|| format!("## 4. Metodología y normas de referencia\n\n{TODO}]\n"));
    let sec6 = sec
        .get("6")
        .cloned()
        .unwrap_or_else(|| format!("## 6. Consideraciones técnicas\n\n{TODO}]\n"));
    let sec8 = sec
        .get("8")
        .cloned()
        .unwrap_or_else(|| format!("## 8. Conclusiones\n\n{TODO}]\n"));

    let mut missing = Vec::new();
    if input.objeto.trim().is_empty() {
        missing.push("falta el objeto de la pericia".to_string());
    }
    if input.perito_nombre.trim().is_empty() {
        missing.push("falta el nombre del perito responsable".to_string());
    }
    if facts_list.is_empty() && input.hallazgos_perito.is_empty() {
        missing.push("faltan archivos de evidencia o hallazgos constatados por el perito".to_string());
    }

    let doc = [
        "# Dictamen Pericial de Informática Forense y Jurídica — BORRADOR ASISTIDO".to_string(),
        AVISO.to_string(),
        render_identificacion_files(&intake_json),
        format!(
            "## 2. Alcance\n\nExamen técnico en materia de **{}** sobre el material descrito en la sección 3, bajo las herramientas, estándares y límites que se indican.\n",
            input.materia_pericial.label()
        ),
        material_md,
        sec4,
        hechos_md,
        sec6,
        limit_md,
        sec8,
        render_cadena_custodia(&intake_json),
    ]
    .join("\n");

    let mut full_doc = format!("{}{}", render_references(&doc, &passages), render_firma(&intake_json));
    if !missing.is_empty() {
        full_doc.push_str("\n---\n**Datos faltantes antes de firmar:**\n");
        for m in &missing {
            full_doc.push_str(&format!("- {m}\n"));
        }
    }

    Ok(ForensicResult {
        markdown: full_doc,
        facts: facts_list,
        passages,
        missing,
        issues,
        notes,
    })
}

pub async fn run_forensic_files(
    paths: &[&Path],
    intake: &Value,
    settings: &Settings,
    llm: &dyn TextLlm,
    kind: &str,
    use_agent: bool,
) -> anyhow::Result<ForensicResult> {
    let input = ForensicCaseInput {
        expediente: intake["expediente"].as_str().unwrap_or("").to_string(),
        solicitante: intake["solicitante"].as_str().unwrap_or("").to_string(),
        tribunal_fiscalia: intake["tribunal_fiscalia"].as_str().unwrap_or("").to_string(),
        objeto: intake["objeto"].as_str().unwrap_or("").to_string(),
        materia_pericial: if kind == "auto" {
            MateriaForense::from_str_loose(intake["materia_pericial"].as_str().unwrap_or("whatsapp"))
        } else {
            MateriaForense::from_str_loose(kind)
        },
        perito_nombre: intake["perito"]["nombre"]
            .as_str()
            .or_else(|| intake["perito"].as_str())
            .unwrap_or("")
            .to_string(),
        perito_credenciales: intake["perito"]["credenciales"].as_str().unwrap_or("").to_string(),
        perito_registro: intake["perito"]["registro"].as_str().unwrap_or("").to_string(),
        entrega: intake["entrega"].as_str().unwrap_or("").to_string(),
        ciudad: intake["ciudad"].as_str().unwrap_or("").to_string(),
        archivos_evidencia: paths.iter().map(|p| p.to_path_buf()).collect(),
        hallazgos_perito: vec![],
        herramientas_perito: vec![],
        limitaciones_adicionales: vec![],
    };
    run_forensic_unified(&input, settings, llm, use_agent, None).await
}

pub async fn run_forensic_intake(
    intake: &Value,
    settings: &Settings,
    llm: &dyn TextLlm,
    use_agent: bool,
) -> anyhow::Result<ForensicResult> {
    let hallazgos = intake["hechos_constatados"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let herramientas = intake["herramientas"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let limites = intake["limitaciones_adicionales"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let input = ForensicCaseInput {
        expediente: intake["expediente"].as_str().unwrap_or("").to_string(),
        solicitante: intake["solicitante"].as_str().unwrap_or("").to_string(),
        tribunal_fiscalia: intake["tribunal_fiscalia"].as_str().unwrap_or("").to_string(),
        objeto: intake["objeto"].as_str().unwrap_or("").to_string(),
        materia_pericial: MateriaForense::from_str_loose(
            intake["materia_pericial"].as_str().unwrap_or("whatsapp"),
        ),
        perito_nombre: intake["perito"]["nombre"]
            .as_str()
            .or_else(|| intake["perito"].as_str())
            .unwrap_or("")
            .to_string(),
        perito_credenciales: intake["perito"]["credenciales"].as_str().unwrap_or("").to_string(),
        perito_registro: intake["perito"]["registro"].as_str().unwrap_or("").to_string(),
        entrega: intake["entrega"].as_str().unwrap_or("").to_string(),
        ciudad: intake["ciudad"].as_str().unwrap_or("").to_string(),
        archivos_evidencia: vec![],
        hallazgos_perito: hallazgos,
        herramientas_perito: herramientas,
        limitaciones_adicionales: limites,
    };
    run_forensic_unified(&input, settings, llm, use_agent, None).await
}

/// Asistente pericial con IBM Granite sobre un fragmento del dictamen, auditado determinísticamente.
pub async fn assist_forensic_selection(
    action: &str,
    content: &str,
    passages: &[Passage],
    allowed_data: &Value,
    llm: &dyn TextLlm,
) -> anyhow::Result<(String, Vec<Issue>)> {
    let ctx = format_context(passages, 1000);
    let instruction = match action {
        "citar" => "Refuerza la redacción citando únicamente los pasajes [S#] provistos que correspondan. No inventes artículos.",
        "acortar" => "Sintetiza con precisión forense, preservando todos los hechos medidos, hashes y citas [S#].",
        _ => "Reescribe en lenguaje técnico-pericial venezolano riguroso, usando exclusivamente lenguaje de compatibilidad (sin afirmar autenticidad, autoría ni manipulación).",
    };
    let user = format!(
        "INSTRUCCIÓN: {instruction}\n\nPASAJES NORMATIVOS:\n{}\n\nTEXTO A EDITAR:\n{content}",
        if ctx.is_empty() { "(ninguno)" } else { &ctx }
    );
    let out = llm
        .generate(
            "Eres un perito redactor en informática forense. Cumple estrictamente las reglas de compatibilidad y citas [S#]. Devuelve únicamente el fragmento revisado.",
            &user,
            0.2,
            1800,
        )
        .await?;
    let mut issues = verify_citations(&out, passages, false);
    issues.extend(check_consistency(&out, allowed_data));
    Ok((out, issues))
}
