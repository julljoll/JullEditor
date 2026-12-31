# JullEditor v6.0

**Editor Nativo 100% Rust para Windows · IA Exclusiva IBM Granite · Marco Anti-Alucinación · Blog SEO Astro y Dictámenes Forenses**

![Version](https://img.shields.io/badge/Version-6.0.0-161616?style=flat-square&labelColor=262626)
![Rust](https://img.shields.io/badge/100%25_Rust-Native_Windows-161616?style=flat-square&labelColor=262626&logo=rust&logoColor=f4f4f4)
![IBM Granite](https://img.shields.io/badge/IA_Exclusiva-IBM_Granite_4.2-0f62fe?style=flat-square&labelColor=161616)
![Embeddings](https://img.shields.io/badge/RAG_H%C3%ADbrido-granite--embedding%3A278m-0f62fe?style=flat-square&labelColor=161616)
![Corpus](https://img.shields.io/badge/IBM_Docling-20%2C257_fragmentos-24a148?style=flat-square&labelColor=161616)
![GUI](https://img.shields.io/badge/Desktop_GUI-eframe_%2F_egui_0.29-8a3ffc?style=flat-square&labelColor=161616)
![Tests](https://img.shields.io/badge/cargo_test-5%2F5_passing-24a148?style=flat-square&labelColor=161616)

> [!NOTE]
> **Cero Python · Cero Node.js · Cero HTML/JS/CSS.** `julleditor.exe` es un único binario nativo de Windows (`x86_64-pc-windows-msvc`) que incluye la interfaz gráfica de escritorio, el motor forense determinista, el índice RAG local BM25 + RRF y el exportador Word `.docx`, operando **exclusivamente** con modelos oficiales de **IBM Granite** ejecutados en local vía Ollama.

---

## Matriz de Capacidades

| Dimensión | ✍ Modo Blog SEO → Astro Framework | ⚖ Modo Dictamen Forense Informático-Jurídico |
| :--- | :--- | :--- |
| **Entrada** | Tema original con RAG local, texto base o URL pública (anti-SSRF, máx. 3 MB, 4 saltos). | Archivos de evidencia digital (audio, imagen, captura, WhatsApp) + hallazgos y herramientas del perito. |
| **Hechos / Estructura (Rust)** | Frontmatter YAML validado para **3 perfiles Astro** (`forense`, `estandar`, `starlight`), `slug`, `readingTime` y `draft: true`. | Hashes `SHA-256` / `SHA-512` / `MD5`, magic bytes vs. extensión, EXIF nativo, `ffprobe` opcional, secciones **1, 2, 3, 5, 7, 9 (PRCC)** y firma. |
| **Redacción (IBM Granite 4.2)** | Artículo original o reescrito sin H1, con H2 ordenados, bloque FAQ (`### ...?`) y citas `[S#]`. | Únicamente secciones **4** (metodología y normas `[S#]`), **6** (consideraciones técnicas) y **8** (conclusiones de compatibilidad `(ver 5.n)`). |
| **Auditoría Determinista** | **SEO Scorecard 0–100** en tiempo real (12 criterios), vista previa **SERP Google** y control literal por **8-gramas** (`>6%` aviso, `>12%` reparación). | Bloqueo de `[S#]` inexistentes, artículos sin respaldo, hashes/fechas inventadas y frases prohibidas de autenticidad o manipulación. |
| **Exportación** | `.md` listo para **Astro Content Collections** + copia `.docx` opcional. | `.md` + **`.docx` para revisión y firma** (resalta `[POR COMPLETAR]` en amarillo) + `.informe.json`. |

---

## Flujo de Trabajo

```mermaid
%%{init: {'theme': 'base', 'themeVariables': {'primaryColor': '#161616', 'primaryTextColor': '#f4f4f4', 'primaryBorderColor': '#0f62fe', 'lineColor': '#4589ff', 'secondaryColor': '#262626', 'tertiaryColor': '#393939', 'fontFamily': 'IBM Plex Sans, Segoe UI, sans-serif'}}}%%
flowchart LR
  A["1. Instalar Windows (instalar_windows.ps1)"] --> B["2. Elegir Modo (GUI / CLI)"]
  B --> C["3. RAG Híbrido Local (IBM Docling + Granite Embedding)"]
  C --> D["4. Redacción Exclusiva (IBM Granite 4.2)"]
  D --> E["5. Verificador Determinista (Citas / SEO / Hashes)"]
  E --> F["6. Exportar (.md Astro / .docx Firma)"]
```

---

## Instalación Integral en Windows

### Requisitos
- **Windows 10 / 11 (x64)**.
- **Rust (`rustup`)** y **Visual Studio 2022 Build Tools** (carga de trabajo *Desarrollo para el escritorio con C++*) para compilar desde el código fuente.
- **RAM recomendada:** `≥ 12 GB` para `granite4.2:8b` (en equipos `< 12 GB`, JullEditor selecciona automáticamente `granite4.2:3b`).
- **Opcional (audio forense):** `ffprobe` (`winget install Gyan.FFmpeg`).

### Instalación Automática (Binario + Ollama + Modelos IBM + Índice RAG)

```powershell
# Instalación completa: compila release, instala Ollama si falta, descarga granite4.2:8b,
# granite4.2:3b y granite-embedding:278m, pre-indexa Docling y crea acceso directo JullEditor.lnk
.\instalar_windows.ps1

# Variante ligera: descarga únicamente el modelo acorde a tu RAM + granite-embedding:278m
.\instalar_windows.ps1 -SoloRecomendado

# Omitir acceso directo en el Escritorio
.\instalar_windows.ps1 -SinAccesoDirecto
```

### Arranque Diario

```powershell
# Doble clic o ejecutar desde PowerShell (inicia Ollama en segundo plano si no corre)
.\ejecutar_local.bat

# O abrir directamente el ejecutable nativo (también desde el acceso directo 'JullEditor')
.\target\release\julleditor.exe
```

---

## Editor Gráfico Nativo (3 Paneles)

1. **Panel Izquierdo (Entrada Dinámica):** Cambia automáticamente según el modo seleccionado en la barra superior (`✍ Blog SEO → Astro` o `⚖ Dictamen Forense Informático`):
   - **Blog Astro:** selector de perfil Astro, *Tema + RAG* o *Reescribir URL/Fuente*, contadores en vivo para título (`50–60`) y meta descripción (`145–160`), keywords, dominio base y palabras objetivo.
   - **Dictamen Forense:** selector de **7 materias periciales** (`whatsapp`, `audio`, `imagen`, `captura`, `documento`, `correo_red`, `sistema_logs`), carga nativa de evidencias con cálculo instantáneo de hashes y botón *Copiar SHA-256*, datos del expediente y hallazgos/herramientas del perito.
2. **Panel Central (Área de Redacción):** Modos *Editor Markdown*, *Vista Previa* y *Vista Dividida*, tarjeta **Vista Previa SERP Google**, resaltado amarillo de `[POR COMPLETAR]`, etiquetas `[S#]` clicables, barra de acciones IA (*Reescribir*, *Acortar*, *Citar `[S#]`*, *FAQ*) y exportación directa a `.md` / `.docx`.
3. **Panel Derecho (Auditoría e Inspector RAG):** Pestaña *Auditoría* (**Scorecard SEO 0–100** en vivo o trazabilidad pericial + errores anti-alucinación) y pestaña *RAG `[S#]`* (buscador instantáneo sobre los **20,257 fragmentos** del corpus IBM Docling con inserción directa de citas).

---

## Referencia de Comandos CLI (`julleditor.exe`)

| Subcomando | Descripción | Ejemplo en PowerShell |
| :--- | :--- | :--- |
| `gui` *(default)* | Abre el editor gráfico nativo de escritorio. | `.\target\release\julleditor.exe gui` |
| `doctor` | Diagnostica motor Rust, Ollama, modelos IBM, corpus Docling y `ffprobe` (`--json` disponible). | `.\target\release\julleditor.exe doctor` |
| `setup-windows` | Instala/verifica Ollama, modelos IBM Granite, caché RAG y acceso directo (`--solo-recomendado`, `--sin-acceso-directo`). | `.\target\release\julleditor.exe setup-windows` |
| `blog` | Redacta artículo SEO para Astro (`--tema`, `--url` o `--archivo`, `--esquema-astro forense\|estandar\|starlight`, `--dominio`, `--palabras`, `--autor`, `--sin-agente`, `--docx`). | `.\target\release\julleditor.exe blog --tema "Cadena de custodia en evidencia digital" --esquema-astro forense --docx` |
| `forense` | Genera dictamen pericial de informática jurídica con archivos de evidencia o `--datos <caso.json>` (`--materia`, `--expediente`, `--solicitante`, `--tribunal`, `--objeto`, `--perito`, `--sin-agente`, `--docx`). | `.\target\release\julleditor.exe forense evidencia.png --materia whatsapp --expediente MP-2026-01 --objeto "Verificar integridad" --docx` |
| `plantilla` | Imprime la plantilla JSON base `informe_forense`. | `.\target\release\julleditor.exe plantilla informe_forense > caso.json` |
| `buscar` | Consulta el corpus RAG local (BM25 + RRF IBM Embedding) sin consumir inferencia generativa. | `.\target\release\julleditor.exe buscar "cadena de custodia hash" --modo forense --k 6` |

> [!TIP]
> **Política Estricta de IA Exclusiva IBM:** Si defines un modelo distinto a la familia **IBM Granite** en `JULL_MODEL` o `JULL_EMBEDDING_MODEL`, `src/config.rs` lo ignora con aviso e impone el modelo IBM válido, y `src/llm.rs` bloquea cualquier solicitud directa no-IBM.

---

## Variables de Entorno (`.env`)

Copia [`.env.agent.example`](.env.agent.example) a `.env` (el instalador y `ejecutar_local.bat` lo hacen automáticamente si no existe):

| Variable | Valor por defecto | Descripción |
| :--- | :--- | :--- |
| `OLLAMA_BASE_URL` | `http://127.0.0.1:11434` | Endpoint local del servidor Ollama. |
| `JULL_MODEL` | *(auto por RAM)* | `granite4.2:8b` (`≥ 12 GB RAM`) o `granite4.2:3b` (`< 12 GB RAM`). |
| `JULL_EMBEDDING_MODEL` | `granite-embedding:278m` | Modelo de embeddings IBM para re-ranking vectorial RRF. |
| `JULL_NUM_CTX` | `16384` | Ventana de contexto enviada a Ollama. |
| `JULL_FM_DATE_FIELD` | `pubDate` | Nombre del campo de fecha en el frontmatter YAML de Astro. |
| `JULLEDITOR_AIR_GAPPED` | `0` | `1` bloquea descargas web externas, `ollama pull` y OpenRAG fuera de loopback. |
| `JULL_CORPUS_DIR` | `Informacion_docling_rag` | Ruta del corpus normativo en Markdown procesado con IBM Docling. |
| `JULL_OUTPUT_DIR` | `Articulos Generados` | Carpeta de salida para borradores `.md`, `.informe.json` y `.docx`. |
| `OPENRAG_URL` / `OPENRAG_API_KEY` | *(vacío)* | Activa recuperación remota OpenRAG opcional (con respaldo automático local). |
| `OPENRAG_FILTER_FORENSE` / `OPENRAG_FILTER_BLOG` | *(vacío)* | IDs de *knowledge filters* opcionales en OpenRAG por modo. |

---

## Guías Rápidas

<details>
<summary><strong>1. Perfiles de Frontmatter para Astro Content Collections (`content.config.ts`)</strong></summary>

El perfil por defecto (`forense`) emite metadatos completos listos para validación Zod en Astro:

```yaml
---
title: "Evidencia digital y cadena de custodia en Venezuela hoy"
description: "Guía práctica y normativa sobre evidencia digital, preservación con hashes criptográficos y cadena de custodia en procesos judiciales."
pubDate: 2026-12-31
author: "Equipo Editorial Forense"
category: "Informática Forense y Derecho"
tags: ["evidencia digital", "cadena de custodia"]
keywords: ["evidencia digital", "cadena de custodia"]
canonicalURL: "https://tudominio.com/blog/evidencia-digital-y-cadena-de-custodia-en-venezuela-hoy"
readingTime: 6
normativaCitada: ["ISO/IEC 27037:2012, Art. 5"]
lang: "es"
slug: "evidencia-digital-y-cadena-de-custodia-en-venezuela-hoy"
draft: true
---
```

Si usas la plantilla oficial de blog de Astro, pasa `--esquema-astro estandar` (emite `pubDate`, `updatedDate`, `heroImage`, `tags`, `slug`, `draft`). Si usas documentación con Astro Starlight, pasa `--esquema-astro starlight`.

</details>

<details>
<summary><strong>2. Solución de Problemas Frecuentes en Windows</strong></summary>

- **Error `linker link.exe not found`:** `instalar_windows.ps1` y `ejecutar_local.bat` cargan automáticamente `vcvars64.bat` de Visual Studio 2022 Build Tools. Si compilas manualmente con `cargo`, abre *Developer PowerShell for VS 2022* o asegúrate de tener instalada la carga de trabajo *Desarrollo para el escritorio con C++*.
- **Error `Ollama no responde en http://127.0.0.1:11434`:** Ejecuta `ollama serve` o corre `.\target\release\julleditor.exe setup-windows`.
- **Operación *air-gapped*:** Define `JULLEDITOR_AIR_GAPPED=1` en `.env`. El modo Blog bloqueará la extracción de URLs externas (usa `--archivo` o `--tema`), `setup-windows` omitirá descargas y el RAG operará 100% con el índice local.
- **Metadatos de audio limitados:** Instala FFmpeg (`winget install Gyan.FFmpeg`) para habilitar `ffprobe` en el análisis forense de notas de voz `.opus` / `.m4a` / `.mp3`.

</details>

---

## Pruebas Automatizadas y Documentación Técnica

```powershell
# Ejecutar suite completa de pruebas en Rust (5/5 pruebas, 0 advertencias)
cargo test --offline

# Compilar binario optimizado de producción
cargo build --release --offline
```

Para el diseño interno, el diagrama de secuencia del marco anti-alucinación, los 12 pesos del Scorecard SEO y los códigos del verificador determinista, consulta [**ARQUITECTURA_AGENTE.md**](ARQUITECTURA_AGENTE.md).
