use async_trait::async_trait;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::UNIX_EPOCH;
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

use crate::retrieval::base::{Passage, PassageMeta, Retriever};

pub const SOURCE_ALIASES: &[(&str, &str)] = &[
    ("codigo-de-procedimiento-civil", "Código de Procedimiento Civil"),
    ("codigo-civil", "Código Civil"),
    (
        "constitucion-nacional",
        "Constitución de la República Bolivariana de Venezuela",
    ),
    (
        "ley-sobre-mensajes-de-datos",
        "Ley sobre Mensajes de Datos y Firmas Electrónicas",
    ),
    (
        "ley especial de delitos inform",
        "Ley Especial contra los Delitos Informáticos",
    ),
    ("ley-de-infogobierno", "Ley de Infogobierno"),
    (
        "manual_único_de_cadena",
        "Manual Único de Cadena de Custodia de Evidencias",
    ),
    ("iso iec 27037", "ISO/IEC 27037:2012"),
    (
        "iso-iec 27042",
        "Alvarez y Loja (2025), Peritaje informático según ISO/IEC 27037 y 27042 [doctrina]",
    ),
    ("el peritaje inform", "El peritaje informático [doctrina]"),
    (
        "cyb_ecu_delitos",
        "Delitos informáticos, doctrina de Ecuador [doctrina no venezolana]",
    ),
    (
        "analisis forense en android",
        "Análisis forense en Android con AVILLA Forensics [doctrina]",
    ),
    ("criminolog", "La criminología, una ciencia dinámica [doctrina]"),
    ("iped-manual", "Manual de IPED (herramienta forense) [manual técnico]"),
    ("nist sp 800-101", "NIST SP 800-101 Rev. 1"),
    ("nist sp 800-86", "NIST SP 800-86"),
    ("rfc 3227", "RFC 3227"),
    (
        "acpo_good_practice",
        "ACPO Good Practice Guide for Digital Evidence v5",
    ),
    ("creación del cenif", "Creación del CENIF (G.O. 39.847)"),
    (
        "suscerte",
        "Normativas SUSCERTE Forense Digital y Firma Electrónica",
    ),
];

const EXCLUDED_DIRS: &[&str] = &["Colombia"];
const MAX_CHUNK_CHARS: usize = 1800;

fn stopwords() -> &'static HashSet<&'static str> {
    static SW: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SW.get_or_init(|| {
        "de la el en y a los las del se que por un una con para al lo como mas o es su sus no si ha son este esta ser sobre entre ya le sin tambien fue haya sea sera podra deber debera todo toda todos todas"
            .split_whitespace()
            .collect()
    })
}

pub fn kind_of(source: &str) -> String {
    let low = source.to_lowercase();
    if low.contains("[doctrina") {
        "doctrina".to_string()
    } else if low.contains("[manual") {
        "manual".to_string()
    } else {
        "norma".to_string()
    }
}

pub fn normalize(text: &str) -> String {
    text.to_lowercase()
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect()
}

pub fn tokenize(text: &str) -> Vec<String> {
    static TOK_RE: OnceLock<Regex> = OnceLock::new();
    let re = TOK_RE.get_or_init(|| Regex::new(r"[a-z0-9]+").unwrap());
    let norm = normalize(text);
    let sw = stopwords();
    let mut out = Vec::new();
    for m in re.find_iter(&norm) {
        let mut tok = m.as_str().to_string();
        if tok.len() < 2 || sw.contains(tok.as_str()) {
            continue;
        }
        if tok.len() > 4 && tok.ends_with("es") {
            tok.truncate(tok.len() - 2);
        } else if tok.len() > 3 && tok.ends_with('s') {
            tok.truncate(tok.len() - 1);
        }
        out.push(tok);
    }
    out
}

pub fn source_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("documento");
    let lowered = stem.to_lowercase();
    for (fragment, alias) in SOURCE_ALIASES {
        if lowered.contains(fragment) {
            return (*alias).to_string();
        }
    }
    static SEP_RE: OnceLock<Regex> = OnceLock::new();
    let sep = SEP_RE.get_or_init(|| Regex::new(r"[-_]+").unwrap());
    let pretty = sep.replace_all(stem, " ").trim().to_string();
    if pretty.is_empty() {
        stem.to_string()
    } else {
        let mut chars = pretty.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => stem.to_string(),
        }
    }
}

fn split_long(text: &str) -> Vec<String> {
    if text.chars().count() <= MAX_CHUNK_CHARS {
        return vec![text.to_string()];
    }
    static PARA_SPLIT: OnceLock<Regex> = OnceLock::new();
    let para_re = PARA_SPLIT.get_or_init(|| Regex::new(r"\n\s*\n").unwrap());
    let mut parts = Vec::new();
    let mut buf = String::new();
    for para in para_re.split(text) {
        if !buf.is_empty() && buf.len() + para.len() > MAX_CHUNK_CHARS {
            parts.push(buf.trim().to_string());
            buf.clear();
        }
        buf.push_str(para);
        buf.push_str("\n\n");
    }
    if !buf.trim().is_empty() {
        parts.push(buf.trim().to_string());
    }
    parts
}

pub fn chunk_markdown(md: &str) -> Vec<(String, String, bool)> {
    static FRONTMATTER: OnceLock<Regex> = OnceLock::new();
    static INDEX_ROW: OnceLock<Regex> = OnceLock::new();
    static ART_HEADING: OnceLock<Regex> = OnceLock::new();
    static ART_INLINE: OnceLock<Regex> = OnceLock::new();
    static HEADING: OnceLock<Regex> = OnceLock::new();
    static SPLIT_THOUSANDS: OnceLock<Regex> = OnceLock::new();
    static EMPTY_HASH: OnceLock<Regex> = OnceLock::new();
    static PARA_SPLIT: OnceLock<Regex> = OnceLock::new();

    let fm_re = FRONTMATTER.get_or_init(|| Regex::new(r"(?s)\A---\r?\n.*?\r?\n---\r?\n").unwrap());
    let idx_re = INDEX_ROW.get_or_init(|| Regex::new(r"(?m)^\|\s*\d+\s*\|.*\.\.\.\s*\|.*$").unwrap());
    let art_head_re = ART_HEADING.get_or_init(|| {
        Regex::new(r"(?mi)^#{2,6}\s*Art[ií]culo\s+([0-9]+(?:[\-\.][0-9A-Za-z]+)?)\b[ºo°]?[^\n]*$")
            .unwrap()
    });
    let art_inl_re = ART_INLINE
        .get_or_init(|| Regex::new(r"(?mi)^Art[ií]culo\s+([0-9]+)\s*[ºo°]?\s*[\.\-–:]").unwrap());
    let head_re = HEADING.get_or_init(|| Regex::new(r"(?m)^(#{1,6})\s+(.+?)\s*$").unwrap());
    let split_th_re = SPLIT_THOUSANDS.get_or_init(|| Regex::new(r"^\s*(\d{3})\s*[°º]\s*").unwrap());
    let empty_hash_re = EMPTY_HASH.get_or_init(|| Regex::new(r"(?m)^#+\s*$").unwrap());
    let para_re = PARA_SPLIT.get_or_init(|| Regex::new(r"\n\s*\n").unwrap());

    let cleaned = fm_re.replace(md, "");
    let cleaned = idx_re.replace_all(&cleaned, "");
    let md_str = cleaned.as_ref();

    let mut chunks = Vec::new();
    let head_matches: Vec<_> = art_head_re.captures_iter(md_str).collect();
    if !head_matches.is_empty() {
        for (i, cap) in head_matches.iter().enumerate() {
            let m = cap.get(0).unwrap();
            let end = if i + 1 < head_matches.len() {
                head_matches[i + 1].get(0).unwrap().start()
            } else {
                md_str.len()
            };
            let raw_body = &md_str[m.end()..end];
            let mut body = empty_hash_re.replace_all(raw_body, "").trim().to_string();
            let mut number = cap.get(1).unwrap().as_str().trim().to_string();
            let mut repaired = false;
            if let Some(fix) = split_th_re.captures(&body) {
                if let Ok(n) = number.parse::<u32>() {
                    if n < 10 {
                        number = format!("{n}{}", fix.get(1).unwrap().as_str());
                        body = body[fix.get(0).unwrap().end()..].trim().to_string();
                        repaired = true;
                    }
                }
            }
            if body.chars().count() < 20 {
                continue;
            }
            for part in split_long(&body) {
                chunks.push((format!("Art. {number}"), part, repaired));
            }
        }
        return chunks;
    }

    let inl_matches: Vec<_> = art_inl_re.captures_iter(md_str).collect();
    if !inl_matches.is_empty() {
        for (i, cap) in inl_matches.iter().enumerate() {
            let m = cap.get(0).unwrap();
            let end = if i + 1 < inl_matches.len() {
                inl_matches[i + 1].get(0).unwrap().start()
            } else {
                md_str.len()
            };
            let raw_body = &md_str[m.start()..end];
            let body = empty_hash_re.replace_all(raw_body, "").trim().to_string();
            let number = cap.get(1).unwrap().as_str().trim().to_string();
            if body.chars().count() < 20 {
                continue;
            }
            for part in split_long(&body) {
                chunks.push((format!("Art. {number}"), part, false));
            }
        }
        return chunks;
    }

    let headings: Vec<(usize, String)> = head_re
        .captures_iter(md_str)
        .map(|c| {
            let start = c.get(0).unwrap().start();
            let title = c
                .get(2)
                .unwrap()
                .as_str()
                .trim_matches(|ch: char| ch == ' ' || ch == '#' || ch == '*')
                .to_string();
            (start, title)
        })
        .collect();

    let mut pos = 0usize;
    let mut h_idx: isize = -1;
    let mut current = "Documento".to_string();
    for block in para_re.split(md_str) {
        if !block.is_empty() {
            if let Some(found) = md_str[pos..].find(block) {
                pos += found;
            }
        }
        while ((h_idx + 1) as usize) < headings.len() && headings[(h_idx + 1) as usize].0 <= pos {
            h_idx += 1;
            current = headings[h_idx as usize].1.chars().take(90).collect();
        }
        let trimmed = block.trim();
        let len = trimmed.chars().count();
        if len < 40 || (trimmed.starts_with('#') && len < 120) {
            continue;
        }
        for part in split_long(trimmed) {
            chunks.push((current.clone(), part, false));
        }
    }
    chunks
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChunkRecord {
    source: String,
    locator: String,
    text: String,
    category: String,
    repaired: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct CorpusCache {
    signature: String,
    chunks: Vec<ChunkRecord>,
}

#[derive(Default)]
struct CorpusIndex {
    built: bool,
    chunks: Vec<ChunkRecord>,
    postings: HashMap<String, Vec<(usize, usize)>>,
    doc_len: Vec<usize>,
    avg_len: f64,
    articles: HashMap<String, HashSet<String>>,
}

pub struct LocalCorpusRetriever {
    pub corpus_dir: PathBuf,
    pub cache_dir: Option<PathBuf>,
    pub include_dirs: Option<HashSet<String>>,
    index: RwLock<CorpusIndex>,
}

impl LocalCorpusRetriever {
    pub fn new(
        corpus_dir: PathBuf,
        cache_dir: Option<PathBuf>,
        include_dirs: Option<HashSet<String>>,
    ) -> Self {
        Self {
            corpus_dir,
            cache_dir,
            include_dirs,
            index: RwLock::new(CorpusIndex::default()),
        }
    }

    fn files(&self) -> Vec<PathBuf> {
        if !self.corpus_dir.exists() {
            return Vec::new();
        }
        let mut files: Vec<PathBuf> = WalkDir::new(&self.corpus_dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .map(|e| e.into_path())
            .filter(|p| {
                p.extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("md"))
                    .unwrap_or(false)
            })
            .filter(|p| {
                if let Ok(rel) = p.strip_prefix(&self.corpus_dir) {
                    let top = rel
                        .components()
                        .next()
                        .and_then(|c| c.as_os_str().to_str())
                        .unwrap_or("");
                    if rel.components().count() > 1 {
                        if EXCLUDED_DIRS.contains(&top) {
                            return false;
                        }
                        if let Some(inc) = &self.include_dirs {
                            if !inc.contains(top) {
                                return false;
                            }
                        }
                    } else if let Some(inc) = &self.include_dirs {
                        if !inc.contains("") {
                            return false;
                        }
                    }
                }
                true
            })
            .collect();
        files.sort();
        files
    }

    fn signature(&self, files: &[PathBuf]) -> String {
        let sig_items: Vec<(String, u64, u64)> = files
            .iter()
            .filter_map(|f| {
                let meta = fs::metadata(f).ok()?;
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                Some((f.to_string_lossy().to_string(), meta.len(), mtime))
            })
            .collect();
        serde_json::to_string(&sig_items).unwrap_or_default()
    }

    pub fn build(&self) {
        {
            let guard = self.index.read().unwrap();
            if guard.built {
                return;
            }
        }
        let mut guard = self.index.write().unwrap();
        if guard.built {
            return;
        }

        let files = self.files();
        let signature = self.signature(&files);
        let cache_file = self
            .cache_dir
            .as_ref()
            .map(|d| d.join("corpus_chunks.json"));

        let mut loaded_chunks: Option<Vec<ChunkRecord>> = None;
        if let Some(cf) = &cache_file {
            if cf.exists() {
                if let Ok(raw) = fs::read_to_string(cf) {
                    if let Ok(cached) = serde_json::from_str::<CorpusCache>(&raw) {
                        if cached.signature == signature {
                            loaded_chunks = Some(cached.chunks);
                        }
                    }
                }
            }
        }

        let chunks = loaded_chunks.unwrap_or_else(|| {
            let mut built = Vec::new();
            for path in &files {
                let rel = path.strip_prefix(&self.corpus_dir).ok();
                let category = rel
                    .and_then(|r| {
                        if r.components().count() > 1 {
                            r.components()
                                .next()
                                .and_then(|c| c.as_os_str().to_str())
                                .map(|s| s.to_string())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_default();
                let Ok(md) = fs::read_to_string(path) else {
                    continue;
                };
                let name = source_name(path);
                for (locator, text, repaired) in chunk_markdown(&md) {
                    built.push(ChunkRecord {
                        source: name.clone(),
                        locator,
                        text,
                        category: category.clone(),
                        repaired,
                    });
                }
            }
            if let Some(cf) = &cache_file {
                if let Some(parent) = cf.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let payload = CorpusCache {
                    signature,
                    chunks: built.clone(),
                };
                if let Ok(json) = serde_json::to_string(&payload) {
                    let _ = fs::write(cf, json);
                }
            }
            built
        });

        let mut postings: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        let mut doc_len = Vec::with_capacity(chunks.len());
        let mut articles: HashMap<String, HashSet<String>> = HashMap::new();

        for (idx, chunk) in chunks.iter().enumerate() {
            let combined = format!("{} {} {}", chunk.source, chunk.locator, chunk.text);
            let tokens = tokenize(&combined);
            doc_len.push(tokens.len());
            let mut tf: HashMap<String, usize> = HashMap::new();
            for tok in tokens {
                *tf.entry(tok).or_insert(0) += 1;
            }
            for (tok, count) in tf {
                postings.entry(tok).or_default().push((idx, count));
            }
            if let Some(num) = chunk.locator.strip_prefix("Art. ") {
                articles
                    .entry(chunk.source.clone())
                    .or_default()
                    .insert(num.trim().to_string());
            }
        }

        let sum_len: usize = doc_len.iter().sum();
        let avg_len = if doc_len.is_empty() {
            1.0
        } else {
            sum_len as f64 / doc_len.len() as f64
        };

        guard.chunks = chunks;
        guard.postings = postings;
        guard.doc_len = doc_len;
        guard.avg_len = avg_len;
        guard.articles = articles;
        guard.built = true;
    }

    pub fn stats(&self) -> (usize, usize) {
        self.build();
        let guard = self.index.read().unwrap();
        let sources: HashSet<&str> = guard.chunks.iter().map(|c| c.source.as_str()).collect();
        (guard.chunks.len(), sources.len())
    }

    pub fn article_exists(&self, source: &str, number: &str) -> bool {
        self.build();
        let guard = self.index.read().unwrap();
        guard
            .articles
            .get(source)
            .map(|set| set.contains(number.trim()))
            .unwrap_or(false)
    }

    pub fn get_article(&self, source: &str, number: &str) -> Option<Passage> {
        self.build();
        let guard = self.index.read().unwrap();
        let target_loc = format!("Art. {}", number.trim());
        let parts: Vec<&ChunkRecord> = guard
            .chunks
            .iter()
            .filter(|c| c.source == source && c.locator == target_loc)
            .collect();
        let first = parts.first()?;
        let joined: String = parts
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
            .chars()
            .take(3000)
            .collect();
        Some(Passage {
            pid: String::new(),
            source: source.to_string(),
            locator: first.locator.clone(),
            text: joined,
            score: 99.0,
            category: first.category.clone(),
            backend: self.name().to_string(),
            meta: PassageMeta {
                kind: kind_of(source),
                repaired: first.repaired,
                pinned: true,
                filename: String::new(),
            },
        })
    }

    fn bm25(&self, guard: &CorpusIndex, query_tokens: &[String]) -> HashMap<usize, f64> {
        let k1 = 1.5;
        let b = 0.75;
        let n_docs = guard.chunks.len() as f64;
        let mut scores: HashMap<usize, f64> = HashMap::new();
        let unique: HashSet<&str> = query_tokens.iter().map(|s| s.as_str()).collect();
        for tok in unique {
            let Some(posting) = guard.postings.get(tok) else {
                continue;
            };
            let df = posting.len() as f64;
            let idf = (1.0 + (n_docs - df + 0.5) / (df + 0.5)).ln();
            for &(idx, tf) in posting {
                let tf_f = tf as f64;
                let dl = guard.doc_len[idx] as f64;
                let norm = tf_f * (k1 + 1.0) / (tf_f + k1 * (1.0 - b + b * dl / guard.avg_len));
                *scores.entry(idx).or_insert(0.0) += idf * norm;
            }
        }
        scores
    }
}

#[async_trait]
impl Retriever for LocalCorpusRetriever {
    fn name(&self) -> &str {
        "local"
    }

    async fn search(
        &self,
        query: &str,
        categories: Option<&[&str]>,
        k: usize,
    ) -> anyhow::Result<Vec<Passage>> {
        self.build();
        let guard = self.index.read().unwrap();
        let scores = self.bm25(&guard, &tokenize(query));
        let wanted: Option<HashSet<String>> = categories.map(|cats| {
            cats.iter()
                .map(|c| c.to_lowercase())
                .collect::<HashSet<String>>()
        });
        let mut ranked: Vec<(usize, f64)> = scores.into_iter().collect();
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let mut out = Vec::new();
        for (idx, score) in ranked {
            let chunk = &guard.chunks[idx];
            if let Some(w) = &wanted {
                if !w.contains(&chunk.category.to_lowercase()) {
                    continue;
                }
            }
            out.push(Passage {
                pid: String::new(),
                source: chunk.source.clone(),
                locator: chunk.locator.clone(),
                text: chunk.text.clone(),
                score: (score * 1000.0).round() / 1000.0,
                category: chunk.category.clone(),
                backend: self.name().to_string(),
                meta: PassageMeta {
                    kind: kind_of(&chunk.source),
                    repaired: chunk.repaired,
                    pinned: false,
                    filename: String::new(),
                },
            });
            if out.len() >= k {
                break;
            }
        }
        Ok(out)
    }
}
