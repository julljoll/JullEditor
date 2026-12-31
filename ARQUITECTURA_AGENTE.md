# JullEditor v6.0 — Arquitectura 100% Rust + IA Exclusiva IBM Granite

## 1. Principio Anti-Alucinación
1. **Hechos y estructuras en Rust:** Hashes (`SHA-256`/`SHA-512`/`MD5`), magic bytes, metadatos EXIF/`ffprobe`, frontmatter YAML de Astro, tablas de material, hechos constatados, limitaciones, planilla PRCC y firma se construyen de forma determinista en Rust sin LLM.
2. **IA exclusiva IBM Granite:** `config::validate_ibm_model` rechaza cualquier modelo que no pertenezca a la familia **IBM Granite** (`granite4.2:8b`, `granite4.2:3b`, `granite-embedding:278m`).
3. **RAG Híbrido Local con suelo determinista:**
   - Corpus procesado con **IBM Docling** (`Informacion_docling_rag/`).
   - **BM25 a nivel de artículo/sección** (`src/retrieval/local_corpus.rs`) con caché JSON y reparación de artículos partidos.
   - **Re-ranking vectorial con `granite-embedding:278m`** mediante **Reciprocal Rank Fusion (RRF)** (`src/retrieval/hybrid.rs`), con degradación transparente a BM25 si Ollama no está activo.
   - Respaldo opcional de **OpenRAG** (`src/retrieval/openrag_client.rs`).
4. **Verificador determinista (`src/verify.rs`):** Audita citas `[S#]`, artículos mencionados, Gacetas Oficiales, hashes/fechas no respaldadas, frases prohibidas de autenticidad/manipulación y similitud literal por 8-gramas.

## 2. Módulos del Repositorio (`src/`)
- `src/config.rs` — Configuración, detección de RAM y lista blanca IBM Granite.
- `src/llm.rs` — Cliente Ollama con streaming, salida estructurada JSON y `/api/embed` para `granite-embedding:278m`.
- `src/retrieval/` — `base.rs`, `local_corpus.rs`, `hybrid.rs` (RRF), `openrag_client.rs`, `router.rs`.
- `src/agents.rs` — Agente investigador con suelo determinista.
- `src/verify.rs` — Verificador anti-alucinación y similitud por 8-gramas.
- `src/forensics/` — Hashing, patrones WhatsApp, magic bytes, EXIF nativo, `ffprobe` opcional y renderizador de hechos.
- `src/modes/blog.rs` — Editor SEO para Astro (3 perfiles Zod, Scorecard SEO 0–100 en vivo, anti-SSRF, asistente editorial).
- `src/modes/forensic.rs` — Dictamen pericial de informática forense y jurídica (7 materias, 9 secciones, asistente pericial).
- `src/docx_export.rs` — Exportador OOXML `.docx` puro en Rust.
- `src/editor/` — Interfaz gráfica nativa de escritorio (`eframe`/`egui`) de 3 paneles con selector de modo y vistas previas en vivo.
- `src/installer.rs` — Instalador integral en Windows (`setup-windows`).
- `src/doctor.rs`, `src/cli.rs`, `src/main.rs` — Diagnóstico, CLI y punto de entrada.
