use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::OnceLock;

use crate::retrieval::Passage;

#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub severity: String, // "error" | "warn"
    pub code: String,
    pub message: String,
}

impl Issue {
    pub fn new(severity: &str, code: &str, message: impl Into<String>) -> Self {
        Self {
            severity: severity.to_string(),
            code: code.to_string(),
            message: message.into(),
        }
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}:{}] {}",
            self.severity.to_uppercase(),
            self.code,
            self.message
        )
    }
}

fn norm_article(raw: &str) -> String {
    raw.replace('.', "").trim().to_string()
}

pub fn article_mentions(text: &str) -> Vec<String> {
    static ART_RUN: OnceLock<Regex> = OnceLock::new();
    static NUM: OnceLock<Regex> = OnceLock::new();
    let art_run = ART_RUN.get_or_init(|| {
        Regex::new(r"(?i)\bart(?:[ií]culos?|s?\.)\s*((?:\d{1,2}\.\d{3}|\d{1,4})(?:\s*(?:,|y|e|al|a|o)\s*(?:\d{1,2}\.\d{3}|\d{1,4}))*)").unwrap()
    });
    let num_re = NUM.get_or_init(|| Regex::new(r"\d{1,2}\.\d{3}|\d{1,4}").unwrap());

    let mut found = Vec::new();
    for cap in art_run.captures_iter(text) {
        if let Some(m) = cap.get(1) {
            for nm in num_re.find_iter(m.as_str()) {
                found.push(norm_article(nm.as_str()));
            }
        }
    }
    found
}

pub fn verify_citations(
    text: &str,
    passages: &[Passage],
    require_pid_on_articles: bool,
) -> Vec<Issue> {
    static PID_RE: OnceLock<Regex> = OnceLock::new();
    static GACETA_RE: OnceLock<Regex> = OnceLock::new();
    static PARA_SPLIT: OnceLock<Regex> = OnceLock::new();

    let pid_re = PID_RE.get_or_init(|| Regex::new(r"\[(S\d+)\]").unwrap());
    let gaceta_re = GACETA_RE.get_or_init(|| {
        Regex::new(r"(?i)Gaceta\s+Oficial\s+(?:Extraordinaria\s+)?(?:N[º°o\.]*\s*)?(\d{1,2}\.\d{3}(?:\.\d{3})?|\d{4,6})").unwrap()
    });
    let para_split = PARA_SPLIT.get_or_init(|| Regex::new(r"\n\s*\n").unwrap());

    let mut issues = Vec::new();
    let by_pid: HashMap<&str, &Passage> = passages.iter().map(|p| (p.pid.as_str(), p)).collect();
    let corpus_text = passages
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let corpus_nodot = corpus_text.replace('.', "");

    let mut used_pids = BTreeSet::new();
    for cap in pid_re.captures_iter(text) {
        used_pids.insert(cap.get(1).unwrap().as_str().to_string());
    }
    for pid in &used_pids {
        if !by_pid.contains_key(pid.as_str()) {
            issues.push(Issue::new(
                "error",
                "CITA_INEXISTENTE",
                format!("Cita [{pid}] sin pasaje recuperado."),
            ));
        }
    }

    let locators: HashSet<String> = passages
        .iter()
        .filter_map(|p| p.locator.strip_prefix("Art. ").map(norm_article))
        .collect();

    let mut unique_articles: Vec<String> = article_mentions(text)
        .into_iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    unique_articles.sort_by_key(|s| s.parse::<u32>().unwrap_or(u32::MAX));

    for number in unique_articles {
        if locators.contains(&number) {
            continue;
        }
        let pat = if number.len() > 3 {
            let mut chars = number.chars();
            let first = chars.next().unwrap();
            let rest: String = chars.collect();
            format!(r"(?i)\bart(?:[ií]culo|\.)\s*{first}\.?{rest}\b")
        } else {
            format!(r"(?i)\bart(?:[ií]culo|\.)\s*{number}\b")
        };
        let in_text = Regex::new(&pat)
            .map(|r| r.is_match(&corpus_text))
            .unwrap_or(false);
        if in_text {
            issues.push(Issue::new(
                "warn",
                "ARTICULO_INDIRECTO",
                format!("Art. {number} sólo aparece mencionado dentro de otro pasaje, no recuperado."),
            ));
        } else {
            issues.push(Issue::new(
                "error",
                "ARTICULO_SIN_RESPALDO",
                format!("Art. {number} no figura en ningún pasaje recuperado: verificar o eliminar."),
            ));
        }
    }

    let mut gacetas = BTreeSet::new();
    for cap in gaceta_re.captures_iter(text) {
        gacetas.insert(cap.get(1).unwrap().as_str().to_string());
    }
    for gaceta in gacetas {
        if !corpus_text.contains(&gaceta) && !corpus_nodot.contains(&gaceta.replace('.', "")) {
            issues.push(Issue::new(
                "warn",
                "GACETA_NO_VERIFICADA",
                format!("Gaceta Oficial {gaceta} no consta en el contexto recuperado."),
            ));
        }
    }

    if require_pid_on_articles {
        for para in para_split.split(text) {
            if !article_mentions(para).is_empty() && !pid_re.is_match(para) {
                let preview: String = para.trim().chars().take(70).collect();
                issues.push(Issue::new(
                    "warn",
                    "PARRAFO_SIN_CITA",
                    format!("Párrafo con artículos pero sin [S#]: «{preview}…»"),
                ));
            }
        }
    }

    for p in passages.iter().filter(|p| p.meta.kind == "doctrina") {
        let tag_pat = format!(r"\[{}\]", regex::escape(&p.pid));
        let fund_pat = format!(
            r"(?i)(fundamento|conforme|según)[^\n]*\[{}\]",
            regex::escape(&p.pid)
        );
        if let (Ok(r_tag), Ok(r_fund)) = (Regex::new(&tag_pat), Regex::new(&fund_pat)) {
            if r_tag.is_match(text) && r_fund.is_match(text) {
                issues.push(Issue::new(
                    "warn",
                    "DOCTRINA_COMO_FUNDAMENTO",
                    format!(
                        "[{}] es doctrina; no puede fundar una pretensión como si fuera norma.",
                        p.pid
                    ),
                ));
            }
        }
    }

    issues
}

pub fn has_errors(issues: &[Issue]) -> bool {
    issues.iter().any(|i| i.severity == "error")
}

pub fn render_references(text: &str, passages: &[Passage]) -> String {
    let used: Vec<&Passage> = passages
        .iter()
        .filter(|p| text.contains(&format!("[{}]", p.pid)))
        .collect();
    if used.is_empty() {
        return text.to_string();
    }
    let mut lines = vec![
        String::new(),
        "## Fuentes normativas citadas".to_string(),
        String::new(),
    ];
    for p in used {
        let flag = if p.meta.repaired {
            " ⚠ numeración reconstruida del corpus; verificar contra Gaceta"
        } else {
            ""
        };
        let kind = if p.meta.kind == "doctrina" {
            " (doctrina)"
        } else {
            ""
        };
        lines.push(format!("- **[{}]** {}{}{}", p.pid, p.cite(), kind, flag));
    }
    format!("{}\n{}\n", text.trim_end(), lines.join("\n"))
}

#[derive(Debug, Clone, Serialize)]
pub struct SimilarityReport {
    pub copied_ratio: f64,
    pub ngram: usize,
    pub verdict: String,
}

fn words(text: &str) -> Vec<String> {
    static WORD_RE: OnceLock<Regex> = OnceLock::new();
    let re = WORD_RE.get_or_init(|| Regex::new(r"\w+").unwrap());
    let low = text.to_lowercase();
    re.find_iter(&low).map(|m| m.as_str().to_string()).collect()
}

pub fn similarity_report(source: &str, generated: &str, n: usize) -> SimilarityReport {
    let src = words(source);
    let gen = words(generated);
    if gen.len() < n || src.len() < n {
        return SimilarityReport {
            copied_ratio: 0.0,
            ngram: n,
            verdict: "ok".to_string(),
        };
    }
    let src_grams: HashSet<Vec<String>> = src.windows(n).map(|w| w.to_vec()).collect();
    let gen_grams: Vec<&[String]> = gen.windows(n).collect();
    let copied = gen_grams
        .iter()
        .filter(|g| src_grams.contains(&g.to_vec()))
        .count();
    let ratio = copied as f64 / gen_grams.len() as f64;
    let verdict = if ratio > 0.12 {
        "error"
    } else if ratio > 0.06 {
        "warn"
    } else {
        "ok"
    };
    SimilarityReport {
        copied_ratio: (ratio * 1000.0).round() / 1000.0,
        ngram: n,
        verdict: verdict.to_string(),
    }
}
