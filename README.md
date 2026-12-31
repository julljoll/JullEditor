# JullEditor v6.0 — Editor Nativo 100% Rust con IA Exclusiva IBM Granite

Estación de escritorio y CLI **100% en Rust** (sin Python, sin HTML/JS/CSS) para Windows, diseñada bajo el **marco determinista anti-alucinación de IBM** (`Granite 4.2` + `Granite Embedding` + corpus **IBM Docling**).

## Dos Modos Especializados de Redacción

1. **Blog SEO → Astro Framework (`--esquema-astro`):**
   - 3 perfiles de Frontmatter Zod para Astro: **Blog Estándar**, **Starlight Docs** y **Forense-Jurídico**.
   - **Scorecard SEO (0–100)** en tiempo real con 12 criterios ponderados y vista previa **SERP de Google**.
   - Reescritura segura con protección anti-SSRF, control de similitud por **8-gramas** y citas normativas verificadas `[S#]`.
   - Acciones asistidas con IBM Granite (*Reescribir*, *Acortar*, *Citar `[S#]`*, *FAQ*).

2. **Dictamen Pericial de Informática Forense y Jurídica:**
   - 7 especialidades periciales (`whatsapp`, `audio`, `imagen`, `captura`, `documento`, `correo_red`, `sistema_logs`).
   - Análisis determinista en Rust de archivos de evidencia (`SHA-256`, `SHA-512`, `MD5`, magic bytes vs. extensión, metadatos EXIF, patrones WhatsApp y `ffprobe` opcional) + hallazgos declarados por el perito.
   - Bloqueo determinista de hashes/fechas inventadas y de afirmaciones prohibidas de autenticidad o manipulación.
   - Exportación directa a `.md` y **`.docx`** listo para revisión y firma (con `[POR COMPLETAR]` resaltado en amarillo).

## Política Estricta de IA Exclusiva IBM

`src/config.rs` y `src/llm.rs` aplican una **lista blanca estricta**: únicamente se permiten modelos de la familia **IBM Granite** (`granite4.2:8b`, `granite4.2:3b` y `granite-embedding:278m`). Cualquier modelo externo es rechazado antes de invocar a Ollama.

## Instalación Integral en Windows (Binario + Ollama + Modelos IBM + RAG)

```powershell
# Instalación completa (compila release, instala Ollama si falta, descarga los 3 modelos IBM, pre-indexa Docling y crea acceso directo en Escritorio)
.\instalar_windows.ps1

# O sólo el modelo recomendado según tu RAM + embeddings
.\instalar_windows.ps1 -SoloRecomendado

# Abrir el editor gráfico nativo
.\ejecutar_local.bat
```

## Uso por CLI (`julleditor.exe`)

```powershell
# Abrir editor gráfico (también funciona haciendo doble clic en julleditor.exe)
.\target\release\julleditor.exe gui

# Diagnóstico del entorno
.\target\release\julleditor.exe doctor

# Instalar Ollama y modelos IBM desde Rust
.\target\release\julleditor.exe setup-windows

# Redactar artículo SEO para Astro (por tema o URL)
.\target\release\julleditor.exe blog --tema "Cadena de custodia en evidencia digital" --esquema-astro forense --docx
.\target\release\julleditor.exe blog --url https://ejemplo.com/articulo --palabras 1200 --docx

# Redactar dictamen forense (desde archivos de evidencia o JSON del perito)
.\target\release\julleditor.exe forense evidencia.png --materia whatsapp --expediente MP-2026-01 --objeto "Verificar integridad" --docx
.\target\release\julleditor.exe plantilla informe_forense > caso.json
.\target\release\julleditor.exe forense --datos caso.json --docx

# Búsqueda directa en el corpus RAG local (BM25 + RRF IBM Embedding)
.\target\release\julleditor.exe buscar "cadena de custodia hash" --modo forense
```

## Pruebas Automatizadas

```powershell
cargo test
```
