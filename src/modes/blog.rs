use chrono::Local;
use regex::Regex;
use reqwest::redirect::Policy;
use reqwest::Client;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;
use url::Url;

use crate::agents::agentic_retrieve;
use crate::config::Settings;
use crate::llm::{structured_typed, TextLlm};
use crate::retrieval::{format_context, KnowledgeBase, Passage};
use crate::verify::{has_errors, render_references, similarity_report, verify_citations, Issue};

const MAX_BYTES: usize = 3 * 1024 * 1024;
const MAX_REDIRECTS: usize = 4;
const CLICHES: &[&str] = &[
    "es importante destacar",
    "cabe señalar",
    "en conclusión,",
    "es fundamental mencionar",
    "como modelo de lenguaje",
    "en el vertiginoso mundo",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AstroSchemaProfile {
    AstroBlogStandard,
    AstroStarlightDocs,
    #[default]
    AstroForensicLegal,
}

impl AstroSchemaProfile {
    pub fn label(self) -> &'static str {
        match self {
            Self::AstroBlogStandard => "Astro Blog Estándar",
            Self::AstroStarlightDocs => "Astro Starlight Docs",
            Self::AstroForensicLegal => "Astro Forense-Jurídico",
        }
    }

    pub fn from_slug(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "standard" | "blog" | "estandar" => Self::AstroBlogStandard,
            "starlight" | "docs" => Self::AstroStarlightDocs,
            _ => Self::AstroForensicLegal,
        }
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::AstroForensicLegal,
            Self::AstroBlogStandard,
            Self::AstroStarlightDocs,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlogPlan {
    pub primary_keyword: String,
    #[serde(default)]
    pub secondary_keywords: Vec<String>,
    #[serde(default = "default_intent")]
    pub search_intent: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub outline: Vec<String>,
    #[serde(default)]
    pub faq: Vec<String>,
    #[serde(default)]
    pub legal_relevant: bool,
    #[serde(default)]
    pub legal_queries: Vec<String>,
}

fn default_intent() -> String {
    "informacional".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct BlogAudit {
    pub palabras: usize,
    pub h2: usize,
    pub h3: usize,
    pub densidad_kw_pct: f64,
    pub titulo_chars: usize,
    pub descripcion_chars: usize,
    pub tiempo_lectura_min: usize,
    pub copied_ratio: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SeoCheckItem {
    pub label: String,
    pub passed: bool,
    pub severity: String, // "ok" | "warn" | "error"
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SeoScorecard {
    pub score: u8,
    pub checks: Vec<SeoCheckItem>,
    pub audit: BlogAudit,
    pub serp_title: String,
    pub serp_url: String,
    pub serp_description: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BlogResult {
    pub markdown: String,
    pub plan: BlogPlan,
    pub audit: BlogAudit,
    pub scorecard: SeoScorecard,
    pub issues: Vec<Issue>,
    pub passages: Vec<Passage>,
    pub notes: Vec<String>,
}

impl BlogResult {
    pub fn ok(&self) -> bool {
        !has_errors(&self.issues)
    }
}

fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_unspecified()
                || v4.octets()[0] == 0
        }
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_multicast() || v6.is_unspecified(),
    }
}

pub fn is_safe_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let h_low = host.trim().to_ascii_lowercase();
    if h_low.is_empty()
        || matches!(
            h_low.as_str(),
            "localhost" | "127.0.0.1" | "::1" | "0.0.0.0"
        )
        || h_low.ends_with(".local")
    {
        return false;
    }
    if let Ok(ip) = h_low.parse::<IpAddr>() {
        return !is_forbidden_ip(ip);
    }
    let port = parsed.port_or_known_default().unwrap_or(80);
    let Ok(addrs) = (h_low.as_str(), port).to_socket_addrs() else {
        return false;
    };
    let mut any = false;
    for addr in addrs {
        any = true;
        if is_forbidden_ip(addr.ip()) {
            return false;
        }
    }
    any
}

pub fn parse_html_to_clean_article(html: &str, url: &str) -> Value {
    let doc = Html::parse_document(html);
    let mut title = String::new();
    if let Ok(sel) = Selector::parse("meta[property='og:title'], meta[name='twitter:title']") {
        if let Some(el) = doc.select(&sel).next() {
            if let Some(c) = el.value().attr("content") {
                title = c.trim().to_string();
            }
        }
    }
    if title.is_empty() {
        if let Ok(sel) = Selector::parse("h1, title") {
            if let Some(el) = doc.select(&sel).next() {
                title = el.text().collect::<Vec<_>>().join(" ").trim().to_string();
            }
        }
    }

    let body_sel = Selector::parse("article, main, body").unwrap();
    let p_sel = Selector::parse("p, h2, h3, li").unwrap();
    let mut parts = Vec::new();
    if let Some(root) = doc.select(&body_sel).next() {
        for el in root.select(&p_sel) {
            let txt = el
                .text()
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if txt.chars().count() >= 20 {
                parts.push(txt);
            }
        }
    }
    let text = parts.join("\n\n");
    json!({
        "url": url,
        "title": title,
        "text": text,
    })
}

pub async fn fetch_source(url: &str, air_gapped: bool) -> anyhow::Result<Value> {
    if air_gapped {
        anyhow::bail!("Modo air-gapped activo: la descarga de URLs externas está bloqueada.");
    }
    let mut current = url.trim().to_string();
    if !current.starts_with("http://") && !current.starts_with("https://") {
        current = format!("https://{current}");
    }

    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("JullEditor/6.0 (+lectura-editorial-local)")
        .build()?;

    for _ in 0..=MAX_REDIRECTS {
        if !is_safe_url(&current) {
            anyhow::bail!("URL rechazada: apunta a una dirección interna o no permitida.");
        }
        let resp = client
            .get(&current)
            .header("Accept", "text/html,application/xhtml+xml")
            .send()
            .await?;
        if resp.status().is_redirection() {
            if let Some(loc) = resp.headers().get("location").and_then(|v| v.to_str().ok()) {
                let base = Url::parse(&current)?;
                current = base.join(loc)?.to_string();
                continue;
            }
        }
        let resp = resp.error_for_status()?;
        let ctype = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        if !ctype.contains("html") {
            anyhow::bail!("La URL no devuelve una página HTML.");
        }
        let bytes = resp.bytes().await?;
        if bytes.len() > MAX_BYTES {
            anyhow::bail!("La página supera el tamaño máximo permitido (3 MB).");
        }
        let html = String::from_utf8_lossy(&bytes).to_string();
        return Ok(parse_html_to_clean_article(&html, &current));
    }
    anyhow::bail!("Demasiadas redirecciones.")
}

pub fn slugify(text: &str, max_len: usize) -> String {
    static NON_ALNUM: OnceLock<Regex> = OnceLock::new();
    let re = NON_ALNUM.get_or_init(|| Regex::new(r"[^a-z0-9]+").unwrap());
    let norm: String = text
        .to_lowercase()
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect();
    let slug = re.replace_all(&norm, "-").trim_matches('-').to_string();
    slug.chars()
        .take(max_len)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string()
}

pub fn split_frontmatter_and_body(markdown: &str) -> (String, String) {
    static FM_RE: OnceLock<Regex> = OnceLock::new();
    let re = FM_RE.get_or_init(|| Regex::new(r"(?s)\A---\r?\n.*?\r?\n---\r?\n").unwrap());
    if let Some(m) = re.find(markdown) {
        (m.as_str().to_string(), markdown[m.end()..].to_string())
    } else {
        (String::new(), markdown.to_string())
    }
}

pub fn heuristic_plan(source_title: &str, source_text: &str) -> BlogPlan {
    static WORD_RE: OnceLock<Regex> = OnceLock::new();
    let re = WORD_RE.get_or_init(|| Regex::new(r"[a-záéíóúñ]{5,}").unwrap());
    let low = source_text.to_lowercase();
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for m in re.find_iter(&low) {
        *counts.entry(m.as_str()).or_insert(0) += 1;
    }
    let mut pairs: Vec<(&str, usize)> = counts.into_iter().collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1));
    let common: Vec<&str> = pairs.into_iter().take(2).map(|(w, _)| w).collect();
    let kw = if !common.is_empty() {
        common.join(" ")
    } else if !source_title.is_empty() {
        source_title.to_lowercase().chars().take(30).collect()
    } else {
        "evidencia digital".to_string()
    };
    let title: String = if !source_title.is_empty() {
        source_title.chars().take(60).collect()
    } else {
        kw.chars().take(60).collect()
    };
    let desc: String = format!(
        "Guía técnica sobre {kw}: marco normativo, preservación forense y criterios clave para su aplicación práctica."
    )
    .chars()
    .take(160)
    .collect();
    BlogPlan {
        primary_keyword: kw.clone(),
        secondary_keywords: vec![],
        search_intent: "informacional".to_string(),
        title,
        description: desc,
        outline: vec![
            format!("Qué es {kw} y por qué es clave"),
            "Marco normativo y técnico aplicable".to_string(),
            "Procedimiento práctico y errores frecuentes".to_string(),
        ],
        faq: vec![
            format!("¿Qué es {kw}?"),
            format!("¿Cómo se aplica {kw}?"),
            format!("¿Qué errores evitar con {kw}?"),
        ],
        legal_relevant: true,
        legal_queries: vec![kw],
    }
}

pub fn build_frontmatter(
    plan: &BlogPlan,
    source_url: &str,
    author: &str,
    date_field: &str,
) -> String {
    build_frontmatter_for_profile(
        plan,
        AstroSchemaProfile::AstroForensicLegal,
        source_url,
        author,
        date_field,
        "https://tudominio.com",
        0,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_frontmatter_for_profile(
    plan: &BlogPlan,
    profile: AstroSchemaProfile,
    source_url: &str,
    author: &str,
    date_field: &str,
    base_domain: &str,
    reading_time_min: usize,
    passages: &[Passage],
) -> String {
    let mut tags = Vec::new();
    let mut seen = HashSet::new();
    for t in std::iter::once(&plan.primary_keyword).chain(plan.secondary_keywords.iter()) {
        if !t.trim().is_empty() && seen.insert(t.trim().to_string()) {
            tags.push(t.trim().to_string());
            if tags.len() >= 6 {
                break;
            }
        }
    }
    let mut all_kw = vec![plan.primary_keyword.clone()];
    all_kw.extend(plan.secondary_keywords.clone());
    let slug = slugify(&plan.title, 60);
    let today = Local::now().format("%Y-%m-%d").to_string();
    let domain = base_domain.trim().trim_end_matches('/');
    let canonical = if domain.is_empty() {
        format!("https://tudominio.com/blog/{slug}")
    } else {
        format!("{domain}/blog/{slug}")
    };

    let mut lines = vec![
        "---".to_string(),
        format!("title: {}", serde_json::to_string(&plan.title).unwrap()),
        format!(
            "description: {}",
            serde_json::to_string(&plan.description).unwrap()
        ),
    ];

    match profile {
        AstroSchemaProfile::AstroBlogStandard => {
            lines.push(format!("{date_field}: {today}"));
            lines.push(format!("updatedDate: {today}"));
            lines.push(format!("slug: {}", serde_json::to_string(&slug).unwrap()));
            lines.push(format!(
                "heroImage: {}",
                serde_json::to_string(&format!("/images/blog/{slug}.webp")).unwrap()
            ));
            lines.push(format!("tags: {}", serde_json::to_string(&tags).unwrap()));
            if !source_url.is_empty() {
                lines.push(format!(
                    "sourceUrl: {}",
                    serde_json::to_string(source_url).unwrap()
                ));
            }
            lines.push("draft: true".to_string());
        }
        AstroSchemaProfile::AstroStarlightDocs => {
            lines.push("sidebar:".to_string());
            lines.push(format!(
                "  label: {}",
                serde_json::to_string(&plan.title.chars().take(36).collect::<String>()).unwrap()
            ));
            lines.push(format!("tags: {}", serde_json::to_string(&tags).unwrap()));
            lines.push(format!("lastUpdated: {today}"));
            lines.push("draft: true".to_string());
        }
        AstroSchemaProfile::AstroForensicLegal => {
            let cited: Vec<String> = passages.iter().map(|p| p.cite()).collect();
            lines.push(format!("{date_field}: {today}"));
            lines.push(format!("author: {}", serde_json::to_string(author).unwrap()));
            lines.push("category: \"Informática Forense y Derecho\"".to_string());
            lines.push(format!("tags: {}", serde_json::to_string(&tags).unwrap()));
            lines.push(format!(
                "keywords: {}",
                serde_json::to_string(&all_kw).unwrap()
            ));
            lines.push(format!(
                "canonicalURL: {}",
                serde_json::to_string(&canonical).unwrap()
            ));
            lines.push(format!("readingTime: {}", reading_time_min.max(1)));
            if !cited.is_empty() {
                lines.push(format!(
                    "normativaCitada: {}",
                    serde_json::to_string(&cited).unwrap()
                ));
            }
            lines.push("lang: \"es\"".to_string());
            lines.push(format!("slug: {}", serde_json::to_string(&slug).unwrap()));
            if !source_url.is_empty() {
                lines.push(format!(
                    "sourceUrl: {}",
                    serde_json::to_string(source_url).unwrap()
                ));
            }
            lines.push("draft: true".to_string());
        }
    }

    lines.push("---".to_string());
    lines.push(String::new());
    lines.join("\n")
}

pub fn audit_seo(
    plan: &BlogPlan,
    body: &str,
    target_words: usize,
    source_url: &str,
) -> (BlogAudit, Vec<Issue>) {
    static STRIP_MD: OnceLock<Regex> = OnceLock::new();
    static WORD_RE: OnceLock<Regex> = OnceLock::new();
    static H1_RE: OnceLock<Regex> = OnceLock::new();
    static H2_RE: OnceLock<Regex> = OnceLock::new();
    static H3_RE: OnceLock<Regex> = OnceLock::new();
    static PARA_SPLIT: OnceLock<Regex> = OnceLock::new();

    let strip_md = STRIP_MD.get_or_init(|| Regex::new(r"[#>*`_\[\]\(\)\|]").unwrap());
    let word_re = WORD_RE.get_or_init(|| Regex::new(r"\w+").unwrap());
    let h1_re = H1_RE.get_or_init(|| Regex::new(r"(?m)^#\s+.+$").unwrap());
    let h2_re = H2_RE.get_or_init(|| Regex::new(r"(?m)^##\s+(.+)$").unwrap());
    let h3_re = H3_RE.get_or_init(|| Regex::new(r"(?m)^###\s+(.+)$").unwrap());
    let para_split = PARA_SPLIT.get_or_init(|| Regex::new(r"\n\s*\n").unwrap());

    let mut issues = Vec::new();
    let kw = plan.primary_keyword.to_lowercase().trim().to_string();
    let clean_text = strip_md.replace_all(body, " ").to_lowercase();
    let words: Vec<&str> = word_re.find_iter(&clean_text).map(|m| m.as_str()).collect();
    let n = words.len();
    let first100 = words.iter().take(100).copied().collect::<Vec<_>>().join(" ");
    let joined_words = words.join(" ");

    let h1_found = h1_re.is_match(body);
    let h2: Vec<String> = h2_re
        .captures_iter(body)
        .map(|c| c.get(1).unwrap().as_str().to_string())
        .collect();
    let h3: Vec<String> = h3_re
        .captures_iter(body)
        .map(|c| c.get(1).unwrap().as_str().to_string())
        .collect();

    let kw_count = if kw.is_empty() {
        0
    } else {
        Regex::new(&regex::escape(&kw))
            .map(|r| r.find_iter(&joined_words).count())
            .unwrap_or(0)
    };
    let kw_words = kw.split_whitespace().count().max(1);
    let density = if n > 0 {
        ((100.0 * (kw_count * kw_words) as f64 / n as f64) * 100.0).round() / 100.0
    } else {
        0.0
    };

    let t = plan.title.chars().count();
    let d = plan.description.chars().count();
    if t > 70 || t < 25 {
        issues.push(Issue::new(
            "error",
            "TITULO_LONGITUD",
            format!("Título de {t} caracteres (ideal 50-60)."),
        ));
    } else if !(45..=65).contains(&t) {
        issues.push(Issue::new(
            "warn",
            "TITULO_LONGITUD",
            format!("Título de {t} caracteres (ideal 50-60)."),
        ));
    }

    if d > 170 || d < 90 {
        issues.push(Issue::new(
            "error",
            "DESCRIPCION_LONGITUD",
            format!("Meta descripción de {d} caracteres (ideal 145-160)."),
        ));
    } else if !(140..=160).contains(&d) {
        issues.push(Issue::new(
            "warn",
            "DESCRIPCION_LONGITUD",
            format!("Meta descripción de {d} caracteres (ideal 145-160)."),
        ));
    }

    if !kw.is_empty() {
        if !plan.title.to_lowercase().contains(&kw) {
            issues.push(Issue::new(
                "warn",
                "KW_EN_TITULO",
                "La palabra clave principal no aparece en el título.",
            ));
        }
        if !plan.description.to_lowercase().contains(&kw) {
            issues.push(Issue::new(
                "warn",
                "KW_EN_DESCRIPCION",
                "La palabra clave principal no aparece en la meta descripción.",
            ));
        }
        if !first100.contains(&kw) {
            issues.push(Issue::new(
                "warn",
                "KW_PRIMERAS_100",
                "La palabra clave no aparece en las primeras 100 palabras.",
            ));
        }
        if !h2.iter().any(|h| h.to_lowercase().contains(&kw)) {
            issues.push(Issue::new(
                "warn",
                "KW_EN_H2",
                "Ningún H2 contiene la palabra clave principal.",
            ));
        }
    }

    if h1_found {
        issues.push(Issue::new(
            "error",
            "H1_EN_CUERPO",
            "El cuerpo contiene un H1; en Astro el título lo pinta el layout desde el frontmatter.",
        ));
    }
    if h2.len() < 3 {
        issues.push(Issue::new(
            "error",
            "POCOS_H2",
            format!("Sólo {} encabezados H2 (mínimo 3).", h2.len()),
        ));
    }
    if n > 0 && !(0.4..=2.5).contains(&density) {
        issues.push(Issue::new(
            "warn",
            "DENSIDAD_KW",
            format!("Densidad de palabra clave {density}% (rango orientativo 0.5-2.5%)."),
        ));
    }
    if target_words > 0 {
        let min_w = (0.75 * target_words as f64) as usize;
        let max_w = (1.35 * target_words as f64) as usize;
        if n < min_w || n > max_w {
            issues.push(Issue::new(
                "warn",
                "EXTENSION",
                format!("{n} palabras frente a objetivo de {target_words}."),
            ));
        }
    }

    let long_paras = para_split
        .split(body)
        .filter(|p| {
            let l = p.trim_start();
            !l.starts_with('#')
                && !l.starts_with('-')
                && !l.starts_with('*')
                && !l.starts_with('>')
                && !l.starts_with('|')
                && !l.starts_with("1.")
                && p.split_whitespace().count() > 130
        })
        .count();
    if long_paras > 0 {
        issues.push(Issue::new(
            "warn",
            "PARRAFOS_LARGOS",
            format!("{long_paras} párrafo(s) de más de 130 palabras."),
        ));
    }

    let faq_q = h3.iter().filter(|q| q.trim().ends_with('?')).count();
    if faq_q < 3 {
        issues.push(Issue::new(
            "warn",
            "FAQ",
            format!("{faq_q} preguntas frecuentes como H3 con '?' (mínimo 3)."),
        ));
    }
    if !source_url.is_empty() && !body.contains(source_url) {
        issues.push(Issue::new(
            "warn",
            "SIN_ATRIBUCION",
            "El texto no enlaza la fuente original.",
        ));
    }
    let body_low = body.to_lowercase();
    for c in CLICHES {
        if body_low.contains(c) {
            issues.push(Issue::new(
                "warn",
                "MULETILLA",
                format!("Muletilla de IA detectada: «{c}»."),
            ));
        }
    }

    let audit = BlogAudit {
        palabras: n,
        h2: h2.len(),
        h3: h3.len(),
        densidad_kw_pct: density,
        titulo_chars: t,
        descripcion_chars: d,
        tiempo_lectura_min: ((n as f64 / 200.0).round() as usize).max(1),
        copied_ratio: 0.0,
    };
    (audit, issues)
}

/// Calcula un Scorecard SEO profesional 0-100 en tiempo real (determinista, sin LLM).
pub fn compute_seo_scorecard(
    plan: &BlogPlan,
    body: &str,
    target_words: usize,
    source_url: &str,
    base_domain: &str,
) -> SeoScorecard {
    let (audit, issues) = audit_seo(plan, body, target_words, source_url);
    let has_code = |code: &str| issues.iter().any(|i| i.code == code);
    let sev_of = |code: &str| -> String {
        issues
            .iter()
            .find(|i| i.code == code)
            .map(|i| i.severity.clone())
            .unwrap_or_else(|| "ok".to_string())
    };
    let msg_of = |code: &str, ok_msg: &str| -> String {
        issues
            .iter()
            .find(|i| i.code == code)
            .map(|i| i.message.clone())
            .unwrap_or_else(|| ok_msg.to_string())
    };

    let kw_set = !plan.primary_keyword.trim().is_empty();
    let specs: Vec<(&str, u8, bool, String, String)> = vec![
        (
            "Título SEO (50-60 chars)",
            10,
            !has_code("TITULO_LONGITUD"),
            sev_of("TITULO_LONGITUD"),
            msg_of("TITULO_LONGITUD", &format!("{} caracteres (óptimo).", audit.titulo_chars)),
        ),
        (
            "Meta descripción (145-160 chars)",
            10,
            !has_code("DESCRIPCION_LONGITUD"),
            sev_of("DESCRIPCION_LONGITUD"),
            msg_of(
                "DESCRIPCION_LONGITUD",
                &format!("{} caracteres (óptimo).", audit.descripcion_chars),
            ),
        ),
        (
            "Keyword en título",
            8,
            kw_set && !has_code("KW_EN_TITULO"),
            if kw_set { sev_of("KW_EN_TITULO") } else { "warn".into() },
            msg_of("KW_EN_TITULO", "Keyword presente en el título."),
        ),
        (
            "Keyword en meta descripción",
            8,
            kw_set && !has_code("KW_EN_DESCRIPCION"),
            if kw_set { sev_of("KW_EN_DESCRIPCION") } else { "warn".into() },
            msg_of("KW_EN_DESCRIPCION", "Keyword presente en meta descripción."),
        ),
        (
            "Keyword en primeras 100 palabras",
            8,
            kw_set && !has_code("KW_PRIMERAS_100"),
            if kw_set { sev_of("KW_PRIMERAS_100") } else { "warn".into() },
            msg_of("KW_PRIMERAS_100", "Keyword ubicada al inicio del artículo."),
        ),
        (
            "Sin H1 en cuerpo (regla Astro)",
            12,
            !has_code("H1_EN_CUERPO"),
            sev_of("H1_EN_CUERPO"),
            msg_of("H1_EN_CUERPO", "Correcto: Astro renderiza el H1 desde el frontmatter."),
        ),
        (
            "Estructura H2 (>=3 y con KW)",
            10,
            !has_code("POCOS_H2") && !has_code("KW_EN_H2"),
            if has_code("POCOS_H2") { "error".into() } else { sev_of("KW_EN_H2") },
            if has_code("POCOS_H2") {
                msg_of("POCOS_H2", "")
            } else {
                msg_of("KW_EN_H2", &format!("{} encabezados H2 bien estructurados.", audit.h2))
            },
        ),
        (
            "Densidad keyword (0.5%-2.5%)",
            8,
            !has_code("DENSIDAD_KW"),
            sev_of("DENSIDAD_KW"),
            msg_of("DENSIDAD_KW", &format!("Densidad actual: {}%.", audit.densidad_kw_pct)),
        ),
        (
            "Extensión objetivo",
            8,
            !has_code("EXTENSION"),
            sev_of("EXTENSION"),
            msg_of("EXTENSION", &format!("{} palabras redactadas.", audit.palabras)),
        ),
        (
            "Legibilidad (párrafos <=130 palabras)",
            6,
            !has_code("PARRAFOS_LARGOS"),
            sev_of("PARRAFOS_LARGOS"),
            msg_of("PARRAFOS_LARGOS", "Párrafos ágiles y escaneables."),
        ),
        (
            "FAQ Rich Snippets (>=3 H3 con '?')",
            6,
            !has_code("FAQ"),
            sev_of("FAQ"),
            msg_of("FAQ", "Bloque FAQ listo para Schema.org / Rich Snippets."),
        ),
        (
            "Sin muletillas de IA",
            6,
            !has_code("MULETILLA"),
            sev_of("MULETILLA"),
            msg_of("MULETILLA", "Redacción limpia sin clichés de IA."),
        ),
    ];

    let mut score: u16 = 0;
    let mut checks = Vec::with_capacity(specs.len());
    for (label, weight, passed, severity, detail) in specs {
        if passed {
            score += weight as u16;
        } else if severity == "warn" {
            score += (weight / 3) as u16;
        }
        checks.push(SeoCheckItem {
            label: label.to_string(),
            passed,
            severity,
            detail,
        });
    }

    let slug = slugify(&plan.title, 60);
    let domain = base_domain.trim().trim_end_matches('/');
    let serp_url = if domain.is_empty() {
        format!("https://tudominio.com/blog/{slug}")
    } else {
        format!("{domain}/blog/{slug}")
    };
    let serp_title: String = if plan.title.chars().count() > 60 {
        format!("{}…", plan.title.chars().take(59).collect::<String>())
    } else {
        plan.title.clone()
    };
    let serp_description: String = if plan.description.chars().count() > 160 {
        format!("{}…", plan.description.chars().take(159).collect::<String>())
    } else {
        plan.description.clone()
    };

    SeoScorecard {
        score: score.min(100) as u8,
        checks,
        audit,
        serp_title,
        serp_url,
        serp_description,
    }
}

const PLAN_SYSTEM: &str = "Eres un editor SEO senior de blogs jurídicos y de informática forense en español. Analiza la fuente o el tema y devuelve un plan para un artículo NUEVO listo para Astro.\nEl título debe tener 50-60 caracteres y la meta descripción 145-160, ambos con la palabra clave principal. Marca legal_relevant=true si el tema aborda derecho, evidencia digital, informática forense, ciberseguridad o normativa.";

const WRITE_SYSTEM: &str = "Eres un redactor editorial forense-jurídico en español (tono claro, técnico y riguroso). Escribe un artículo NUEVO en Markdown compatible con Astro Framework.\nREGLAS:\n1. Si recibes una fuente, reescribe con tus propias palabras y estructura nueva; NO copies frases de la fuente. Conserva hechos y cifras; no inventes estadísticas ni nombres.\n2. NO uses H1 (# Título): en Astro el título viene del frontmatter. Empieza con 2-3 líneas directas que incluyan la palabra clave principal en las primeras 100 palabras.\n3. Usa los H2 del esquema en orden, con H3 si aportan. Párrafos de 2-4 oraciones.\n4. Cierra con «## Preguntas frecuentes» usando las preguntas como H3 terminados en «?» y respuestas de 2-3 oraciones, y luego «## Conclusión».\n5. Si recibes PASAJES NORMATIVOS, cita las normas únicamente como [S1], [S2]… y nunca inventes artículos fuera de esos pasajes.\n6. Si se entrega URL fuente, incluye un enlace «Fuente original».\n7. Prohibido: «es importante destacar», «cabe señalar», «en conclusión,», «en el vertiginoso mundo». Devuelve SOLO el Markdown del cuerpo.";

#[allow(clippy::too_many_arguments)]
pub async fn run_blog(
    source_text: &str,
    source_title: &str,
    source_url: &str,
    settings: &Settings,
    llm: &dyn TextLlm,
    author: &str,
    target_words: usize,
    use_agent: bool,
) -> anyhow::Result<BlogResult> {
    run_blog_with_profile(
        source_text,
        source_title,
        source_url,
        settings,
        llm,
        author,
        target_words,
        use_agent,
        AstroSchemaProfile::AstroForensicLegal,
        "https://tudominio.com",
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn run_blog_with_profile(
    source_text: &str,
    source_title: &str,
    source_url: &str,
    settings: &Settings,
    llm: &dyn TextLlm,
    author: &str,
    target_words: usize,
    use_agent: bool,
    profile: AstroSchemaProfile,
    base_domain: &str,
    stream_tx: Option<tokio::sync::mpsc::UnboundedSender<String>>,
) -> anyhow::Result<BlogResult> {
    let mut notes = Vec::new();
    let plan_schema = json!({
        "type": "object",
        "properties": {
            "primary_keyword": {"type": "string"},
            "secondary_keywords": {"type": "array", "items": {"type": "string"}},
            "search_intent": {"type": "string"},
            "title": {"type": "string"},
            "description": {"type": "string"},
            "outline": {"type": "array", "items": {"type": "string"}},
            "faq": {"type": "array", "items": {"type": "string"}},
            "legal_relevant": {"type": "boolean"},
            "legal_queries": {"type": "array", "items": {"type": "string"}}
        },
        "required": ["primary_keyword", "title", "description", "outline", "faq", "legal_relevant"]
    });

    let src_preview: String = source_text.chars().take(9000).collect();
    let plan = match structured_typed::<BlogPlan>(
        llm,
        PLAN_SYSTEM,
        &format!("TÍTULO / TEMA: {source_title}\n\nTEXTO BASE:\n{src_preview}"),
        plan_schema,
        0.1,
    )
    .await
    {
        Ok(p) => p,
        Err(e) => {
            notes.push(format!(
                "Plan SEO por heurística ({e}); revisa título y descripción."
            ));
            heuristic_plan(source_title, source_text)
        }
    };

    let mut passages = Vec::new();
    if plan.legal_relevant {
        let mut kb = KnowledgeBase::new(settings.clone(), "blog");
        let queries = if plan.legal_queries.is_empty() {
            vec![plan.primary_keyword.clone()]
        } else {
            plan.legal_queries.clone()
        };
        let (found, kb_notes) = agentic_retrieve(
            &mut kb,
            Some(llm),
            &format!("{}. {}", plan.title, plan.primary_keyword),
            &queries,
            6,
            use_agent,
        )
        .await;
        passages = found;
        notes.extend(kb_notes);
    }

    let ctx = format_context(&passages, 1400);
    let src_body: String = source_text.chars().take(12000).collect();
    let user_prompt = format!(
        "PALABRA CLAVE PRINCIPAL: {}\nSECUNDARIAS: {}\nEXTENSIÓN OBJETIVO: ~{target_words} palabras\nESQUEMA H2: {}\nPREGUNTAS FAQ: {}\nURL FUENTE: {}\n\nPASAJES NORMATIVOS:\n{}\n\nFUENTE / BRIEF «{source_title}»:\n{src_body}",
        plan.primary_keyword,
        plan.secondary_keywords.join(", "),
        serde_json::to_string(&plan.outline).unwrap_or_default(),
        serde_json::to_string(&plan.faq).unwrap_or_default(),
        if source_url.is_empty() { "(artículo original / texto local)" } else { source_url },
        if ctx.is_empty() { "(sin pasajes: no cites leyes)" } else { &ctx }
    );

    let mut body = llm
        .generate_streaming(WRITE_SYSTEM, &user_prompt, 0.45, 4000, stream_tx)
        .await?;

    let evaluate = |text: &str| -> (BlogAudit, Vec<Issue>) {
        let (mut audit, mut issues) = audit_seo(&plan, text, target_words, source_url);
        let sim = similarity_report(source_text, text, 8);
        audit.copied_ratio = sim.copied_ratio;
        if !source_url.is_empty() && sim.verdict != "ok" {
            issues.push(Issue::new(
                &sim.verdict,
                "SIMILITUD_FUENTE",
                format!(
                    "{:.0}% de las secuencias de {} palabras coinciden literalmente con la fuente.",
                    sim.copied_ratio * 100.0,
                    sim.ngram
                ),
            ));
        }
        issues.extend(verify_citations(text, &passages, false));
        (audit, issues)
    };

    let (mut audit, mut issues) = evaluate(&body);
    if has_errors(&issues) {
        let fix_list = issues
            .iter()
            .map(|i| format!("- {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let src_short: String = source_text.chars().take(6000).collect();
        let repair_prompt = format!(
            "Corrige SOLO estos problemas y devuelve el Markdown completo sin H1:\n{fix_list}\n\nBORRADOR ACTUAL:\n{body}\n\nFUENTE (para no copiarla):\n{src_short}"
        );
        body = llm.generate(WRITE_SYSTEM, &repair_prompt, 0.35, 4000).await?;
        let res2 = evaluate(&body);
        audit = res2.0;
        issues = res2.1;
        notes.push("Se aplicó una pasada automática de reparación anti-alucinación/SEO.".to_string());
    }

    if !source_url.is_empty() && !body.contains(source_url) {
        let host = Url::parse(source_url)
            .ok()
            .and_then(|u| u.host_str().map(|s| s.to_string()))
            .unwrap_or_else(|| source_url.to_string());
        body = format!(
            "{}\n\n---\n\n*Artículo elaborado a partir de [Fuente original]({source_url}) ({host}); contenido reescrito y verificado editorialmente.*\n",
            body.trim_end()
        );
        let res3 = evaluate(&body);
        audit = res3.0;
        issues = res3.1;
    }

    if !passages.is_empty() {
        body = render_references(&body, &passages);
    }

    let mut scorecard = compute_seo_scorecard(&plan, &body, target_words, source_url, base_domain);
    scorecard.audit.copied_ratio = audit.copied_ratio;

    let front = build_frontmatter_for_profile(
        &plan,
        profile,
        source_url,
        author,
        &settings.fm_date_field,
        base_domain,
        audit.tiempo_lectura_min,
        &passages,
    );
    Ok(BlogResult {
        markdown: format!("{front}{}\n", body.trim()),
        plan,
        audit,
        scorecard,
        issues,
        passages,
        notes,
    })
}

/// Asistente editorial con IBM Granite sobre un fragmento o borrador del editor.
pub async fn assist_blog_selection(
    action: &str,
    content: &str,
    passages: &[Passage],
    llm: &dyn TextLlm,
) -> anyhow::Result<String> {
    let ctx = format_context(passages, 1000);
    let instruction = match action {
        "acortar" => "Divide y acorta los párrafos largos (>120 palabras) en párrafos ágiles de 2-3 oraciones, manteniendo todos los hechos y citas [S#].",
        "citar" => "Integra de forma precisa y rigurosa únicamente las citas normativas [S#] provistas que correspondan al contenido. No inventes artículos.",
        "faq" => "Genera una sección '## Preguntas frecuentes' con 3 preguntas reales como encabezados H3 terminados en '?' y respuestas concisas de 2-3 oraciones.",
        _ => "Reescribe con tono editorial forense-jurídico profesional, claro y preciso, sin muletillas de IA y sin H1.",
    };
    let user = format!(
        "INSTRUCCIÓN: {instruction}\n\nPASAJES NORMATIVOS DISPONIBLES:\n{}\n\nTEXTO A EDITAR:\n{content}",
        if ctx.is_empty() { "(ninguno: no cites leyes)" } else { &ctx }
    );
    Ok(llm.generate(WRITE_SYSTEM, &user, 0.35, 2500).await?)
}
