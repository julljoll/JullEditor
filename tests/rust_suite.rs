use async_trait::async_trait;
use serde_json::{json, Value};
use std::fs;
use std::sync::Mutex;
use tempfile::TempDir;

use julleditor::config::{is_ibm_granite_model, validate_ibm_model, Settings};
use julleditor::docx_export::markdown_to_docx_bytes;
use julleditor::forensics::media::analyze;
use julleditor::llm::{LlmError, OllamaLlm, TextLlm};
use julleditor::modes::blog::{
    build_frontmatter_for_profile, compute_seo_scorecard, is_safe_url, run_blog_with_profile,
    AstroSchemaProfile, BlogPlan,
};
use julleditor::modes::forensic::{
    check_consistency, run_forensic_unified, ForensicCaseInput, MateriaForense,
};
use julleditor::retrieval::hybrid::{cosine_similarity, reciprocal_rank_fusion};
use julleditor::retrieval::local_corpus::{chunk_markdown, LocalCorpusRetriever};
use julleditor::retrieval::{Passage, PassageMeta, Retriever};
use julleditor::verify::{similarity_report, verify_citations};

struct MockLlm {
    responses: Mutex<Vec<String>>,
    structured_val: Value,
}

impl MockLlm {
    fn new(responses: Vec<&str>, structured_val: Value) -> Self {
        Self {
            responses: Mutex::new(responses.into_iter().map(|s| s.to_string()).collect()),
            structured_val,
        }
    }
}

#[async_trait]
impl TextLlm for MockLlm {
    fn model_name(&self) -> &str {
        "granite4.2:8b"
    }

    async fn generate(
        &self,
        _system: &str,
        _user: &str,
        _temperature: f32,
        _max_tokens: usize,
    ) -> Result<String, LlmError> {
        let mut guard = self.responses.lock().unwrap();
        if guard.is_empty() {
            Ok("Respuesta simulada.".to_string())
        } else {
            Ok(guard.remove(0))
        }
    }

    async fn structured_json(
        &self,
        _system: &str,
        _user: &str,
        _schema_hint: Value,
        _temperature: f32,
    ) -> Result<Value, LlmError> {
        Ok(self.structured_val.clone())
    }
}

fn test_settings(tmp: &TempDir) -> Settings {
    let corpus = tmp.path().join("Informacion_docling_rag");
    let informatica = corpus.join("Informatica");
    let civil = corpus.join("Civil");
    fs::create_dir_all(&informatica).unwrap();
    fs::create_dir_all(&civil).unwrap();

    fs::write(
        informatica.join("iso iec 27037.md"),
        "## Artículo 5\nLa identificación, recolección, adquisición y preservación de la evidencia digital requiere mantener la integridad mediante hashes criptográficos.\n\n## Artículo 6\nLa cadena de custodia documenta cada transferencia de la evidencia digital.\n",
    )
    .unwrap();
    fs::write(
        civil.join("codigo-de-procedimiento-civil.md"),
        "## Artículo 340\nEl libelo de la demanda deberá expresar la indicación del Tribunal ante el cual se propone la demanda y los hechos y fundamentos de derecho.\n",
    )
    .unwrap();

    Settings {
        ollama_url: "http://127.0.0.1:11434".to_string(),
        model: "granite4.2:8b".to_string(),
        embedding_model: "granite-embedding:278m".to_string(),
        num_ctx: 16384,
        openrag_url: String::new(),
        openrag_api_key: String::new(),
        corpus_dir: corpus,
        output_dir: tmp.path().join("Articulos Generados"),
        air_gapped: true,
        fm_date_field: "pubDate".to_string(),
    }
}

#[tokio::test]
async fn test_ibm_model_whitelist() {
    assert!(is_ibm_granite_model("granite4.2:8b"));
    assert!(is_ibm_granite_model("granite4.2:3b"));
    assert!(is_ibm_granite_model("granite-embedding:278m"));
    assert!(is_ibm_granite_model("ibm/granite-3.3:8b"));

    assert!(!is_ibm_granite_model("llama3:8b"));
    assert!(!is_ibm_granite_model("gpt-4o"));
    assert!(!is_ibm_granite_model("mistral:7b"));
    assert!(validate_ibm_model("llama3:8b").is_err());

    let tmp = TempDir::new().unwrap();
    let mut bad_settings = test_settings(&tmp);
    bad_settings.model = "llama3:8b".to_string();
    let llm = OllamaLlm::new(bad_settings);
    let err = llm
        .generate("sys", "usr", 0.2, 100)
        .await
        .expect_err("Debe rechazar modelos no-IBM");
    assert!(err.to_string().contains("IBM Granite"));
}

#[tokio::test]
async fn test_local_bm25_and_hybrid_rrf() {
    let md = "### Articulo 1\n423° Los documentos públicos hacen plena fe entre las partes.\n";
    let chunks = chunk_markdown(md);
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].0, "Art. 1423");
    assert!(chunks[0].2);

    let tmp = TempDir::new().unwrap();
    let settings = test_settings(&tmp);
    let retriever = LocalCorpusRetriever::new(settings.corpus_dir.clone(), None, None);
    let (n_chunks, sources) = retriever.stats();
    assert!(n_chunks >= 3);
    assert_eq!(sources, 2);

    let res = retriever
        .search("evidencia digital hash", Some(&["Informatica"]), 4)
        .await
        .unwrap();
    assert!(!res.is_empty());

    // Verificar similitud coseno y fusión RRF
    let sim_same = cosine_similarity(&[1.0, 0.0], &[1.0, 0.0]);
    let sim_ortho = cosine_similarity(&[1.0, 0.0], &[0.0, 1.0]);
    assert!((sim_same - 1.0).abs() < 1e-5);
    assert!(sim_ortho.abs() < 1e-5);

    let fused = reciprocal_rank_fusion(&[0, 1, 2], &[(2, 0.95), (0, 0.60), (1, 0.20)]);
    assert_eq!(fused.len(), 3);
    // Los elementos 0 y 2 empatan mejor que el 1
    assert!(fused[0].0 == 0 || fused[0].0 == 2);
}

#[test]
fn test_verify_citations_and_forensic_consistency() {
    let passages = vec![Passage {
        pid: "S1".to_string(),
        source: "ISO/IEC 27037:2012".to_string(),
        locator: "Art. 5".to_string(),
        text: "La preservación de la evidencia digital requiere mantener la integridad.".to_string(),
        score: 10.0,
        category: "Informatica".to_string(),
        backend: "local".to_string(),
        meta: PassageMeta::default(),
    }];

    assert!(verify_citations("Conforme al Art. 5 [S1].", &passages, true).is_empty());

    let bad = verify_citations("Conforme al Art. 999 [S9].", &passages, true);
    assert!(bad.iter().any(|i| i.code == "CITA_INEXISTENTE"));
    assert!(bad.iter().any(|i| i.code == "ARTICULO_SIN_RESPALDO"));

    let allowed = json!({
        "fecha": "2026-01-15",
        "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    });
    let cons_bad = check_consistency(
        "El archivo es auténtico y tiene hash bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb con fecha 2020-05-05.",
        &allowed,
    );
    assert!(cons_bad.iter().any(|i| i.code == "CONCLUSION_NO_PERMITIDA"));
    assert!(cons_bad.iter().any(|i| i.code == "HECHO_NO_RESPALDADO"));
}

#[tokio::test]
async fn test_astro_profiles_and_seo_scorecard() {
    let tmp = TempDir::new().unwrap();
    let settings = test_settings(&tmp);

    let plan = BlogPlan {
        primary_keyword: "evidencia digital".to_string(),
        secondary_keywords: vec!["cadena de custodia".to_string()],
        search_intent: "informacional".to_string(),
        title: "Evidencia digital y cadena de custodia en Venezuela hoy".to_string(),
        description: "Guía práctica y normativa sobre evidencia digital, preservación con hashes criptográficos y cadena de custodia aplicable en procesos judiciales en Venezuela.".to_string(),
        outline: vec![
            "Qué es evidencia digital".to_string(),
            "Preservación técnica".to_string(),
            "Errores frecuentes".to_string(),
        ],
        faq: vec![
            "¿Qué es evidencia digital?".to_string(),
            "¿Cómo se preserva?".to_string(),
            "¿Qué es un hash?".to_string(),
        ],
        legal_relevant: true,
        legal_queries: vec!["evidencia digital cadena de custodia".to_string()],
    };

    // Verificar los 3 perfiles de frontmatter de Astro
    let fm_std = build_frontmatter_for_profile(
        &plan,
        AstroSchemaProfile::AstroBlogStandard,
        "",
        "JullEditor",
        "pubDate",
        "https://mi-blog.com",
        4,
        &[],
    );
    assert!(fm_std.contains("heroImage:"));
    assert!(fm_std.contains("updatedDate:"));

    let fm_star = build_frontmatter_for_profile(
        &plan,
        AstroSchemaProfile::AstroStarlightDocs,
        "",
        "JullEditor",
        "pubDate",
        "https://mi-blog.com",
        4,
        &[],
    );
    assert!(fm_star.contains("sidebar:"));

    let fm_for = build_frontmatter_for_profile(
        &plan,
        AstroSchemaProfile::AstroForensicLegal,
        "https://ejemplo.com/post",
        "JullEditor",
        "pubDate",
        "https://mi-blog.com",
        4,
        &[],
    );
    assert!(fm_for.contains("canonicalURL:"));
    assert!(fm_for.contains("readingTime: 4"));

    // Scorecard SEO detecta H1 prohibido y premia buena estructura
    let body_with_h1 = "# Título Prohibido\n\nTexto breve.";
    let sc_bad = compute_seo_scorecard(&plan, body_with_h1, 300, "", "https://mi-blog.com");
    assert!(sc_bad.checks.iter().any(|c| c.label.contains("Sin H1") && !c.passed));

    let good_article = "## Qué es evidencia digital\n\nLa evidencia digital reúne datos electrónicos que deben preservarse desde el inicio [S1].\n\n## Preservación técnica\n\nLos hashes criptográficos permiten comprobar integridad durante toda la cadena de custodia [S1].\n\n## Errores frecuentes\n\nTrabajar sobre el original sin copia forense compromete el peritaje.\n\n## Preguntas frecuentes\n\n### ¿Qué es evidencia digital?\nEs información probatoria almacenada en soportes electrónicos.\n\n### ¿Cómo se preserva?\nMediante adquisición controlada y cálculo de hashes.\n\n### ¿Qué es un hash?\nEs una huella matemática única de un archivo.\n\n## Conclusión\n\nLa evidencia digital exige rigor técnico y jurídico. [Fuente original](https://ejemplo.com/post)\n";
    let llm = MockLlm::new(vec![good_article], serde_json::to_value(&plan).unwrap());
    let res = run_blog_with_profile(
        "Texto fuente largo sobre informática forense y evidencia digital para verificar reescritura original.",
        "Evidencia digital",
        "https://ejemplo.com/post",
        &settings,
        &llm,
        "JullEditor",
        120,
        false,
        AstroSchemaProfile::AstroForensicLegal,
        "https://mi-blog.com",
        None,
    )
    .await
    .unwrap();

    assert!(res.scorecard.score >= 70, "score was {}", res.scorecard.score);
    assert!(res.markdown.contains("## Fuentes normativas citadas"));
    assert!(res.markdown.contains("canonicalURL:"));

    // Anti-SSRF y similitud literal
    let src = "uno dos tres cuatro cinco seis siete ocho nueve diez once doce";
    assert_eq!(similarity_report(src, src, 8).verdict, "error");
    assert!(!is_safe_url("http://127.0.0.1:8000/admin"));
    assert!(!is_safe_url("file:///etc/passwd"));
}

#[tokio::test]
async fn test_forensic_informatics_report_and_docx() {
    let tmp = TempDir::new().unwrap();
    let settings = test_settings(&tmp);
    let img_path = tmp.path().join("IMG-20260115-WA0004.png");
    let img = image::RgbaImage::new(1080, 2400);
    img.save(&img_path).unwrap();

    let facts = analyze(&img_path, "auto").unwrap();
    assert_eq!(facts["firma_de_archivo"], "png");
    assert_eq!(facts["extension_coincide_con_firma"], true);
    assert_eq!(facts["whatsapp_nombre"]["coincide"], true);
    assert_eq!(facts["modalidad"], "whatsapp_imagen");

    let llm_body = "## 4. Metodología y normas de referencia\n\nSe aplicaron lineamientos de preservación de evidencia digital [S1].\n\n## 6. Consideraciones técnicas\n\nEl archivo PNG examinado presenta propiedades compatibles con una imagen exportada.\n\n## 8. Conclusiones\n\n1. Las propiedades técnicas observadas son compatibles con el archivo recibido (ver 5.1).\n";
    let llm = MockLlm::new(vec![llm_body], json!({}));

    assert_eq!(MateriaForense::all().len(), 7);
    let input = ForensicCaseInput {
        expediente: "MP-2026-099".to_string(),
        solicitante: "Fiscalía Primera".to_string(),
        tribunal_fiscalia: "Ministerio Público".to_string(),
        objeto: "Verificar integridad de imagen WhatsApp".to_string(),
        materia_pericial: MateriaForense::WhatsApp,
        perito_nombre: "Ing. Perito Forense".to_string(),
        perito_credenciales: "CIP 12345".to_string(),
        perito_registro: "RPF-001".to_string(),
        entrega: "Parte solicitante".to_string(),
        ciudad: "Caracas".to_string(),
        archivos_evidencia: vec![img_path],
        hallazgos_perito: vec!["Se verificó que la firma mágica coincide con PNG.".to_string()],
        herramientas_perito: vec!["JullEditor v6.0 Rust Hashing".to_string()],
        limitaciones_adicionales: vec![],
    };

    let res = run_forensic_unified(&input, &settings, &llm, false, None)
        .await
        .unwrap();
    assert!(res.ok(), "issues: {:?}, missing: {:?}", res.issues, res.missing);
    assert!(res.markdown.contains("MP-2026-099"));
    assert!(res.markdown.contains("5.2"));

    let docx = markdown_to_docx_bytes(&res.markdown, "Dictamen Pericial").unwrap();
    assert!(docx.starts_with(b"PK"));
    assert!(docx.len() > 500);
}
