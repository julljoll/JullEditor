# JullEditor v6.0 — Especificación de Arquitectura Agéntica

**Estación Nativa 100% Rust · IA Exclusiva IBM Granite · Marco Determinista Anti-Alucinación · RAG Híbrido IBM Docling**

![Version](https://img.shields.io/badge/Version-6.0.0-161616?style=flat-square&labelColor=262626)
![Rust](https://img.shields.io/badge/Runtime-100%25_Rust-161616?style=flat-square&labelColor=262626&logo=rust&logoColor=f4f4f4)
![IBM Granite](https://img.shields.io/badge/IA_Exclusiva-IBM_Granite_4.2-0f62fe?style=flat-square&labelColor=161616)
![Embeddings](https://img.shields.io/badge/Embeddings-granite--embedding%3A278m-0f62fe?style=flat-square&labelColor=161616)
![Corpus](https://img.shields.io/badge/Corpus_IBM_Docling-20%2C257_fragmentos-24a148?style=flat-square&labelColor=161616)
![Anti-Alucinacion](https://img.shields.io/badge/Guardrails-Verificador_Determinista-24a148?style=flat-square&labelColor=161616)
![Zero Legacy](https://img.shields.io/badge/Python_%2F_JS-Eliminados_(0_archivos)-8a3ffc?style=flat-square&labelColor=161616)

> [!IMPORTANT]
> **Invariante Central de Diseño:** Ningún hecho medible ni ninguna estructura formal la genera el modelo de lenguaje. **Rust** produce de forma determinista hashes criptográficos, metadatos, frontmatter YAML de Astro, tablas de evidencia, limitaciones, cadena de custodia (PRCC) y firma. **IBM Granite 4.2** redacta únicamente prosa argumentativa o técnica anclada a los datos de entrada y a los pasajes recuperados `[S1]…[Sn]`, y un verificador sin LLM bloquea cualquier desviación antes de entregar el borrador.

---

## 1. Arquitectura General del Sistema

```mermaid
%%{init: {'theme': 'base', 'themeVariables': {'primaryColor': '#161616', 'primaryTextColor': '#f4f4f4', 'primaryBorderColor': '#0f62fe', 'lineColor': '#4589ff', 'secondaryColor': '#262626', 'tertiaryColor': '#393939', 'fontFamily': 'IBM Plex Sans, Segoe UI, sans-serif'}}}%%
flowchart TD
  subgraph UI["Capa de Interfaz (100% Nativa Windows)"]
    GUI["Editor Gráfico (src/editor/ - eframe / egui / rfd)"]
    CLI["CLI (src/cli.rs - clap)"]
  end

  subgraph MODES["Capa de Modos de Redacción (src/modes/)"]
    BLOG["Blog SEO Astro (blog.rs - Zod / Scorecard 0-100 / Anti-SSRF)"]
    FOR["Dictamen Forense (forensic.rs - 7 Materias / 9 Secciones)"]
  end

  subgraph DET["Capa Determinista Forense (src/forensics/)"]
    HASH["Hashing (hashing.rs - SHA-256 / SHA-512 / MD5)"]
    MEDIA["Inspección (media.rs - Magic Bytes / EXIF / ffprobe)"]
    WA["Heurística WhatsApp (whatsapp.rs)"]
    REP["Render Formal (report.rs - Secciones 1, 2, 3, 5, 7, 9)"]
  end

  subgraph RAG["Capa de Recuperación Híbrida (src/retrieval/ + src/agents.rs)"]
    AG["Agente Investigador (agents.rs - Suelo Determinista)"]
    KB["Router KnowledgeBase (router.rs)"]
    BM25["Índice BM25 Local (local_corpus.rs - 20,257 chunks Docling)"]
    HYB["Re-Ranking Vectorial RRF (hybrid.rs - k=60.0)"]
    OR["OpenRAG Opcional (openrag_client.rs)"]
  end

  subgraph IBM["Capa de Inferencia Exclusiva IBM (src/config.rs + src/llm.rs)"]
    WL["Lista Blanca IBM (validate_ibm_model)"]
    LLM["OllamaLlm (Semaphore(1) / Streaming NDJSON / JSON / strip_thinking)"]
    EMB["IBM Embeddings (/api/embed - granite-embedding:278m)"]
  end

  subgraph AUDIT["Capa de Verificación y Salida"]
    VER["Verificador Anti-Alucinación (src/verify.rs + check_consistency)"]
    DOCX["Exportador OOXML (src/docx_export.rs - .docx)"]
    MD["Salida Markdown (.md + .informe.json)"]
  end

  GUI --> BLOG
  GUI --> FOR
  CLI --> BLOG
  CLI --> FOR

  FOR --> HASH
  FOR --> MEDIA
  FOR --> WA
  FOR --> REP

  BLOG --> AG
  FOR --> AG
  AG --> KB
  KB --> OR
  KB --> BM25
  BM25 --> HYB
  HYB --> EMB

  BLOG --> WL
  FOR --> WL
  WL --> LLM
  AG --> WL

  LLM --> VER
  VER --> DOCX
  VER --> MD
  VER --> GUI
```

---

## 2. Flujo de Ejecución del Pipeline Anti-Alucinación

```mermaid
%%{init: {'theme': 'base', 'themeVariables': {'primaryColor': '#161616', 'primaryTextColor': '#f4f4f4', 'primaryBorderColor': '#0f62fe', 'lineColor': '#4589ff', 'secondaryColor': '#262626', 'tertiaryColor': '#393939', 'actorBkg': '#161616', 'actorBorder': '#0f62fe', 'actorTextColor': '#f4f4f4', 'signalColor': '#4589ff', 'signalTextColor': '#f4f4f4'}}}%%
sequenceDiagram
  autonumber
  actor OP as Operador (GUI / CLI)
  participant M as Modo (blog.rs / forensic.rs)
  participant F as Motor Forense (Rust)
  participant R as KnowledgeBase + Agente
  participant P as Lista Blanca IBM
  participant G as IBM Granite 4.2 (Ollama)
  participant V as Verificador (verify.rs)

  OP->>M: Solicitud (tema/URL o evidencia/expediente)
  opt Modo Dictamen Forense con archivos
    M->>F: analyze() - hashes, magic bytes, EXIF, ffprobe
    F-->>M: Hechos medidos inmutables (JSON)
  end
  M->>R: Consultas base obligatorias (suelo determinista)
  R->>P: validate_ibm_model(embedding_model)
  P-->>R: OK (granite-embedding:278m)
  R-->>M: Pasajes numerados [S1..Sn] (BM25 + RRF coseno)
  opt Expansión agéntica habilitada
    M->>G: Solicitar 1 a 3 consultas complementarias (timeout 60s)
    G-->>R: Sinónimos normativos / artículos
    R-->>M: Fusión y deduplicación [S1..Sn]
  end
  M->>P: validate_ibm_model(model)
  P-->>M: OK (granite4.2:8b o granite4.2:3b)
  M->>G: generate_streaming() con contexto [S1..Sn] y reglas inviolables
  G-->>M: Borrador (stream NDJSON) sin bloques think
  M->>V: verify_citations() + check_consistency() / audit_seo() + 8-gramas
  alt Errores bloqueantes en Blog SEO
    M->>G: Una única pasada de reparación focalizada
    G-->>M: Borrador reparado
    M->>V: Re-auditoría determinista
  end
  V-->>OP: Borrador ensamblado (.md / .docx) + incidencias trazables
```

---

## 3. Las 5 Capas del Marco Anti-Alucinación IBM

| Capa | Mecanismo | Módulo Responsable | Garantía Determinista |
| :--- | :--- | :--- | :--- |
| **1. Lista Blanca IBM** | `is_ibm_granite_model()` y `validate_ibm_model()` | `src/config.rs`, `src/llm.rs` | Sólo admite modelos cuyo identificador base inicie con `granite` o `ibm/granite` (`granite4.2:8b`, `granite4.2:3b`, `granite-embedding:278m`). Cualquier modelo externo es rechazado antes de invocar a Ollama. |
| **2. Renderizado Determinista** | Construcción de hechos y plantillas sin LLM | `src/forensics/report.rs`, `src/modes/blog.rs` | Rust genera hashes `SHA-256`/`SHA-512`/`MD5`, magic bytes, EXIF, frontmatter YAML de Astro, secciones formales 1, 2, 3, 5, 7, 9 (PRCC) y bloque de firma. Todo dato ausente queda rotulado `[POR COMPLETAR]`. |
| **3. Suelo RAG Híbrido (RRF)** | Consultas base obligatorias + BM25 + Coseno RRF | `src/retrieval/`, `src/agents.rs` | El corpus procesado con **IBM Docling** (`Informacion_docling_rag/`, **20,257 fragmentos / 90 fuentes**) se consulta siempre con reglas fijas. Re-ordena top-`k` con `granite-embedding:278m` (`k = 60.0` en RRF), caché en `.jull_cache/` y degradación silenciosa a BM25 puro si Ollama no responde. |
| **4. Auditoría sin LLM** | Verificación de trazabilidad, hechos y plagio | `src/verify.rs`, `src/modes/forensic.rs` | Comprueba cada etiqueta `[S#]`, artículo citado, Gaceta Oficial, hashes/fechas en texto, frases prohibidas de autenticidad/manipulación y similitud literal por 8-gramas. |
| **5. Control de Inferencia** | `Semaphore(1)` y `strip_thinking()` | `src/llm.rs` | Garantiza una sola inferencia local concurrente (evita OOM en GPU/CPU doméstica) y elimina bloques `<think>…</think>` abiertos o cerrados emitidos por Granite 4.2. |

> [!NOTE]
> **Control de Calidad del Corpus (`src/retrieval/local_corpus.rs`):** El indexador excluye automáticamente la carpeta `Colombia/` (proyecto monojurisdiccional Venezuela), deriva los nombres citables mediante la tabla curada `SOURCE_ALIASES`, reconstruye encabezados partidos por OCR/Docling (ej.: `Artículo 1` + `423°` → `Art. 1423` marcado con bandera `repaired`) y clasifica cada fuente como `norma`, `doctrina` o `manual`.

### 3.1 Catálogo de Códigos del Verificador Determinista

| Código | Severidad | Módulo | Regla Evaluada |
| :--- | :---: | :--- | :--- |
| `CITA_INEXISTENTE` | `error` | `src/verify.rs` | Etiqueta `[S#]` en el borrador que no corresponde a ningún pasaje recuperado. |
| `ARTICULO_SIN_RESPALDO` | `error` | `src/verify.rs` | Artículo mencionado (`Art. N`) ausente en todos los localizadores y textos recuperados. |
| `ARTICULO_INDIRECTO` | `warn` | `src/verify.rs` | Artículo mencionado únicamente dentro del cuerpo de otro pasaje, no recuperado directamente. |
| `GACETA_NO_VERIFICADA` | `warn` | `src/verify.rs` | Número de Gaceta Oficial ausente del contexto recuperado. |
| `PARRAFO_SIN_CITA` | `warn` | `src/verify.rs` | Párrafo que cita artículos pero carece de etiqueta `[S#]` (cuando `require_pid_on_articles = true`). |
| `DOCTRINA_COMO_FUNDAMENTO` | `warn` | `src/verify.rs` | Pasaje rotulado `[doctrina]` empleado como fundamento normativo vinculante. |
| `HECHO_NO_RESPALDADO` | `error` | `src/modes/forensic.rs` | Hash hexadecimal (32–128 chars) o fecha `YYYY-MM-DD` ausente en los datos del perito/mediciones. |
| `CONCLUSION_NO_PERMITIDA` | `error` | `src/modes/forensic.rs` | Expresión concluyente prohibida (*«es auténtic…»*, *«ha sido manipulad…»*, *«no ha sido manipulad…»*, *«fue editad…»*). |
| `SIMILITUD_FUENTE` | `warn` / `error` | `src/verify.rs` | Solapamiento literal por 8-gramas frente a la fuente (`> 6%` aviso, `> 12%` error bloqueante y reparación automática). |

---

## 4. Especificación de los Dos Motores de Redacción

### 4.1 Motor Blog SEO → Astro Framework (`src/modes/blog.rs`)

Opera en dos variantes de entrada: **Tema + RAG Local** (artículo original fundamentado en el corpus) o **Reescribir URL / Texto Fuente** (protección anti-SSRF con `is_safe_url`, TLS verificado, máximo **4 redirecciones** y límite de **3 MB**). Si hay errores bloqueantes, ejecuta exactamente **una pasada de reparación** automática (iteraciones adicionales degradan modelos locales de 8B).

#### Perfiles de Frontmatter (`AstroSchemaProfile`)

| Perfil (`--esquema-astro`) | Variante Rust | Campos Generados en YAML |
| :--- | :--- | :--- |
| `forense` *(por defecto)* | `AstroForensicLegal` | `title`, `description`, `pubDate`, `author`, `category`, `tags`, `keywords`, `canonicalURL`, `readingTime`, `normativaCitada`, `lang`, `slug`, `sourceUrl` (si aplica), `draft: true` |
| `estandar` / `standard` / `blog` | `AstroBlogStandard` | `title`, `description`, `pubDate`, `updatedDate`, `slug`, `heroImage`, `tags`, `sourceUrl` (si aplica), `draft: true` |
| `starlight` / `docs` | `AstroStarlightDocs` | `title`, `description`, `sidebar.label`, `tags`, `lastUpdated`, `draft: true` |

#### Scorecard SEO Determinista (`compute_seo_scorecard`, suma = 100 pts)

| # | Criterio Evaluado | Peso | Regla / Umbral Óptimo |
| :---: | :--- | :---: | :--- |
| 1 | Título SEO | `10` | 50–60 chars óptimo (`45–65` sin error; `<25` o `>70` error). |
| 2 | Meta descripción | `10` | 145–160 chars óptimo (`140–160` sin error; `<90` o `>170` error). |
| 3 | Keyword en título | `8` | Coincidencia de `primary_keyword` en `title`. |
| 4 | Keyword en meta descripción | `8` | Coincidencia de `primary_keyword` en `description`. |
| 5 | Keyword en primeras 100 palabras | `8` | Presencia en la apertura del artículo. |
| 6 | Sin H1 en cuerpo (regla Astro) | `12` | Ningún `# Título` en el cuerpo Markdown. |
| 7 | Estructura H2 | `10` | Mínimo 3 encabezados `##` y keyword en al menos uno. |
| 8 | Densidad de keyword | `8` | Entre `0.4%` y `2.5%` (rango orientativo). |
| 9 | Extensión objetivo | `8` | Entre `75%` y `135%` de `target_words`. |
| 10 | Legibilidad de párrafos | `6` | Ningún párrafo de prosa `> 130` palabras. |
| 11 | FAQ Rich Snippets | `6` | Al menos 3 encabezados `###` terminados en `?`. |
| 12 | Sin muletillas de IA | `6` | Ausencia de clichés (`CLICHES`: *«es importante destacar»*, *«cabe señalar»*, etc.). |

> [!TIP]
> **Asistencia Editorial en Vivo (`assist_blog_selection`):** El editor ofrece 4 acciones rápidas con IBM Granite (`reescribir`, `acortar`, `citar`, `faq`) que respetan las citas `[S#]` activas y disparan de inmediato la re-evaluación del Scorecard.

---

### 4.2 Motor Dictamen Forense Informático-Jurídico (`src/modes/forensic.rs`)

Unifica **evidencia digital medida en Rust** (`archivos_evidencia`) con **hallazgos declarados manualmente por el perito** (`hallazgos_perito`, `herramientas_perito`, `limitaciones_adicionales`).

#### Especialidades Periciales (`MateriaForense`)

| Slug (`--materia`) | Especialidad Pericial | Consulta Normativa/Técnica Base |
| :--- | :--- | :--- |
| `whatsapp` | WhatsApp / Mensajería instantánea | Análisis forense dispositivos móviles y aplicaciones de mensajería WhatsApp |
| `audio` | Audio / Notas de voz digitales | Evidencia digital audio, notas de voz, análisis forense |
| `imagen` | Fotografía digital / EXIF | Evidencia digital imágenes, fotografías, metadatos, análisis forense |
| `captura` | Capturas de pantalla | Captura de pantalla, evidencia digital, reproducción |
| `documento` | Documento y Firma Electrónica | Documento electrónico, firma electrónica, valor probatorio |
| `correo_red` | Correo electrónico / Cabeceras IP-DNS | Correo electrónico, cabeceras, dirección IP, delitos informáticos |
| `sistema_logs` | Logs de sistema / Incidentes | Registros de auditoría, logs, incidentes informáticos, acceso indebido |

#### División de Responsabilidades en las 9 Secciones Reglamentarias

| Sección | Título | Responsable | Fuente de Verdad |
| :---: | :--- | :---: | :--- |
| `1` | Identificación del asunto | **Rust** | Datos del expediente, solicitante, perito |
| `2` | Alcance | **Rust** | Especialidad seleccionada (`MateriaForense`) |
| `3` | Material examinado y hashes | **Rust** | `SHA-256`, `SHA-512`, `MD5` medidos en una sola pasada |
| `4` | Metodología y normas de referencia | **IBM Granite 4.2** | Pasajes `[S1]…[Sn]` del RAG (ISO/IEC 27037, NIST, RFC 3227, leyes) |
| `5` | Hechos constatados (`5.1…5.n`) | **Rust** | Magic bytes, EXIF, `ffprobe`, patrón WhatsApp + hallazgos del perito |
| `6` | Consideraciones técnicas | **IBM Granite 4.2** | Sólo hechos de la sección 5 y pasajes `[S#]` |
| `7` | Limitaciones | **Rust** | Límites base + específicos de audio/imagen/WhatsApp + adicionales |
| `8` | Conclusiones de compatibilidad | **IBM Granite 4.2** | Conclusiones numeradas con remisión `(ver 5.n)` |
| `9` | Cadena de custodia (PRCC) + Firma | **Rust** | Formato de apoyo PRCC y campos de firma en blanco |

---

## 5. Editor Gráfico Nativo (`src/editor/`) e Instalador Windows (`src/installer.rs`)

### 5.1 Concurrencia No Bloqueante (60 FPS en Windows)

`JullEditorApp` (`src/editor/mod.rs`) ejecuta un `tokio::runtime::Runtime` dedicado y comunica las tareas pesadas a la interfaz `egui` mediante un canal `tokio::sync::mpsc::UnboundedReceiver<BgMsg>`:

- **Panel Izquierdo (`left_panel.rs`):** Formulario adaptativo según el modo (`Blog SEO → Astro` o `Dictamen Forense`), selector de archivo nativo (`rfd::FileDialog`), tarjetas de evidencia con copiado de `SHA-256` en un clic y contadores de caracteres SEO en vivo.
- **Panel Central (`center_panel.rs` + `markdown_preview.rs`):** Modos *Editor Markdown*, *Vista Previa* y *Vista Dividida*, tarjeta **SERP Google**, resaltado ámbar de `[POR COMPLETAR...]`, etiquetas `[S#]` clicables y exportación directa a `.md` o `.docx`.
- **Panel Derecho (`right_panel.rs`):** Pestaña *Auditoría* (Scorecard SEO 0–100 o Trazabilidad Pericial + errores del verificador) y pestaña *RAG `[S#]`* (buscador instantáneo sobre los 20,257 fragmentos Docling con inserción directa de citas).

### 5.2 Instalador Integral Windows (`src/installer.rs`)

El subcomando `julleditor.exe setup-windows` (invocado también por `instalar_windows.ps1` y desde el botón *Instalar Modelos IBM* de la GUI) ejecuta en secuencia:

1. Localiza `ollama.exe` en `PATH` o `%LOCALAPPDATA%\Programs\Ollama\ollama.exe`; si falta y no está activo `air_gapped`, descarga `OllamaSetup.exe` con TLS y lo instala en modo `/SILENT`.
2. Comprueba `GET /api/tags` en `OLLAMA_BASE_URL` o inicia `ollama serve` en segundo plano esperando hasta 20 s.
3. Ejecuta `ollama pull` exclusivamente para los modelos IBM (`granite4.2:8b`, `granite4.2:3b`, `granite-embedding:278m`, o sólo el recomendado por RAM + embeddings con `--solo-recomendado`).
4. Pre-calienta `.jull_cache/corpus_chunks.json` indexando `Informacion_docling_rag/`.
5. Crea el acceso directo `JullEditor.lnk` en el Escritorio de Windows (omitible con `--sin-acceso-directo`).

---

## 6. Mapa del Repositorio y Cobertura de Pruebas

<details>
<summary><strong>Desplegar árbol completo de módulos Rust (`src/` y `tests/`)</strong></summary>

```text
JullEditor/
├── Cargo.toml                      # Crate julleditor v6.0.0 (eframe, rfd, reqwest, tokio, sha2, image, exif, zip)
├── instalar_windows.ps1            # Instalador integral Windows (MSVC + release + setup-windows + doctor)
├── ejecutar_local.bat              # Lanzador diario (arranca Ollama si falta y abre julleditor.exe gui)
├── .env.agent.example              # Plantilla de variables de entorno
├── Informacion_docling_rag/        # Corpus normativo procesado con IBM Docling (90 fuentes, 20,257 fragmentos)
├── src/
│   ├── lib.rs                      # Exportación de módulos y VERSION
│   ├── main.rs                     # Punto de entrada Tokio + Clap
│   ├── config.rs                   # Settings, detección RAM y lista blanca IBM Granite
│   ├── llm.rs                      # OllamaLlm (Semaphore(1), streaming, JSON estructurado, /api/embed)
│   ├── agents.rs                   # Agente investigador con suelo determinista
│   ├── verify.rs                   # Verificador de citas [S#], artículos, Gacetas y 8-gramas
│   ├── docx_export.rs              # Exportador OOXML .docx puro en Rust
│   ├── doctor.rs                   # Diagnóstico estructurado del entorno
│   ├── installer.rs                # Orquestador Windows (Ollama + modelos IBM + índice + acceso directo)
│   ├── cli.rs                      # Subcomandos gui, doctor, setup-windows, blog, forense, plantilla, buscar
│   ├── forensics/
│   │   ├── hashing.rs              # SHA-256, SHA-512 y MD5 en una sola lectura
│   │   ├── media.rs                # Magic bytes, clasificación, EXIF nativo, ffprobe opcional, capturas
│   │   ├── whatsapp.rs             # Heurística de nombres Android / Web-Desktop y consideraciones
│   │   └── report.rs               # Renderizado determinista de secciones 1, 3, 5 y 7
│   ├── retrieval/
│   │   ├── base.rs                 # Contratos Passage, Retriever y format_context
│   │   ├── local_corpus.rs         # Índice BM25 por artículo/sección con caché JSON
│   │   ├── hybrid.rs               # Similitud coseno, caché de embeddings y fusión RRF (k=60.0)
│   │   ├── openrag_client.rs       # Cliente opcional hacia OpenRAG
│   │   └── router.rs               # KnowledgeBase con degradación OpenRAG -> Híbrido IBM -> BM25
│   ├── modes/
│   │   ├── blog.rs                 # Blog SEO Astro (3 perfiles Zod, Scorecard 0-100, anti-SSRF, asistente)
│   │   └── forensic.rs             # Dictamen forense (7 materias, 9 secciones, check_consistency, asistente)
│   └── editor/
│       ├── mod.rs                  # JullEditorApp (eframe/egui, Tokio runtime, barra superior, modal setup)
│       ├── left_panel.rs           # Formularios Blog Astro y Evidencia Forense
│       ├── center_panel.rs         # Editor Markdown, SERP Google, acciones IA y exportación .md/.docx
│       ├── markdown_preview.rs     # Vista previa con botones [S#] y resaltado [POR COMPLETAR]
│       └── right_panel.rs          # Scorecard SEO / Trazabilidad Pericial e Inspector RAG
└── tests/
    └── rust_suite.rs               # Suite de integración (5 pruebas, 0 advertencias)
```

</details>

### Pruebas Automatizadas (`tests/rust_suite.rs`)

| Prueba | Qué Verifica |
| :--- | :--- |
| `test_ibm_model_whitelist` | Acepta `granite4.2:8b`, `granite4.2:3b`, `granite-embedding:278m`, `ibm/granite-*` y rechaza `llama3:8b`, `gpt-4o`, `mistral:7b` en `OllamaLlm`. |
| `test_local_bm25_and_hybrid_rrf` | Reparación `Art. 1423`, búsqueda BM25, `cosine_similarity` y fusión `reciprocal_rank_fusion`. |
| `test_verify_citations_and_forensic_consistency` | Detección de `CITA_INEXISTENTE`, `ARTICULO_SIN_RESPALDO`, `HECHO_NO_RESPALDADO` y `CONCLUSION_NO_PERMITIDA`. |
| `test_astro_profiles_and_seo_scorecard` | Los 3 perfiles de Astro, Scorecard 0–100, bloqueo de `# H1`, anti-SSRF, control de 8-gramas y `## Fuentes normativas citadas`. |
| `test_forensic_informatics_report_and_docx` | Análisis PNG/WhatsApp, 7 materias periciales, integración evidencia + hallazgos y `.docx` válido (cabecera ZIP `PK`). |

---

> [!NOTE]
> Para instrucciones de instalación en Windows, uso del editor gráfico y referencia rápida de CLI, consulta [README.md](README.md).
