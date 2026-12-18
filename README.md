# JullEditor v5 — Estación Jurídica, Forense y Editorial (JullAgent)

Estación de trabajo local en español para **Derecho Civil venezolano**, **Informática Forense** y **Redacción Editorial SEO para Astro**, construida sobre **BeeAI Framework + IBM Granite 4.2 (vía Ollama) + Corpus Normativo Docling (BM25 local / OpenRAG)**.

## Principio de Diseño (Mitigación de Alucinaciones)

1. **Herramientas deterministas producen hechos y citas:** Python calcula hashes (`SHA-256`, `SHA-512`, `MD5`), firmas mágicas, metadatos EXIF/`ffprobe`, plantillas procesales (Art. 340 y 174 CPC) y frontmatter YAML. Ninguna sección factual la escribe el LLM.
2. **Recuperación con suelo determinista:** `KnowledgeBase` consulta **OpenRAG** si está configurado y activo, o degrada automáticamente al índice **BM25 local por artículo** sobre `Informacion_docling_rag/` (compatible 100 % con modo *air-gapped*).
3. **Verificación trazable (`verify.py`):** Cada cita `[S#]`, artículo mencionado, número de Gaceta Oficial, cifra del caso, hash forense y porcentaje de similitud literal (8-gramas) se audita sin LLM antes de entregar el borrador.

---

## Requisitos e Instalación Rápida

- **Python 3.11 a 3.13** (`beeai-framework` aún no soporta Python 3.14; el proyecto configura `.venv` con **Python 3.12** mediante `uv`).
- **Ollama** activo localmente (`http://127.0.0.1:11434`).
- Opcional para metadatos de audio forense: `ffprobe` (FFmpeg).

```powershell
# 1. Crear entorno Python 3.12 e instalar dependencias
uv venv --python 3.12 .venv
uv pip install --python .venv\Scripts\python.exe -r requirements-agent.txt

# 2. Descargar el modelo IBM Granite recomendado (o granite4.2:3b en equipos < 12 GB RAM)
ollama pull granite4.2:8b

# 3. Diagnosticar el entorno
.venv\Scripts\python.exe -m backend.jull_agent doctor
```

En Windows también puedes hacer doble clic o ejecutar directamente:

```bat
ejecutar_local.bat
```

---

## Uso de la Estación Web Local (HU-1 a HU-4)

```powershell
python run.py --open
# o bien:
.venv\Scripts\python.exe -m backend.jull_agent web --host 127.0.0.1 --port 8000
```

Abre `http://127.0.0.1:8000` en el navegador:

- **1. Diagnóstico (`Doctor` — HU-1):** Semáforo en tiempo real de Python, BeeAI, Ollama, modelo Granite, corpus Docling local, OpenRAG y herramientas forenses, más buscador normativo directo.
- **2. Civil Venezuela (`Art. 340 CPC` — HU-2):** Formulario guiado para **Demandas** y **Diligencias** sin editar JSON, con validación en vivo de los 9 ordinales del artículo 340 del Código de Procedimiento Civil.
- **3. Peritaje Forense Digital (HU-3):** Panel dividido entre los **hechos medidos por Python** (con copiado en un clic de `SHA-256`, `SHA-512` y `MD5`, contraste de firma mágica vs. extensión, EXIF/`ffprobe` y patrones WhatsApp) y el **borrador asistido**.
- **4. Inspector Interactivo de Citas `[S#]` y Firma `.docx` (HU-4):** En todos los modos, hacer clic sobre cualquier etiqueta `[S1]`, `[S2]`… resalta y muestra el pasaje exacto recuperado del corpus, permitiendo exportar el borrador en `.md` o **`.docx` listo para revisión y firma**.

---

## Uso por Línea de Comandos (CLI)

```powershell
# Diagnóstico del entorno (añade --json para salida estructurada)
.venv\Scripts\python.exe -m backend.jull_agent doctor

# Modo Blog SEO -> Markdown para Astro (+ copia .docx opcional)
.venv\Scripts\python.exe -m backend.jull_agent blog --url https://ejemplo.com/post --palabras 1200 --docx
.venv\Scripts\python.exe -m backend.jull_agent blog --archivo fuente.md --fuente-url https://ejemplo.com/post

# Modo Forense (audio, nota de voz, fotografía, captura, WhatsApp)
.venv\Scripts\python.exe -m backend.jull_agent forense evidencia.jpg --expediente MP-2026-01 --objeto "Verificar integridad" --docx

# Modo Civil (generar plantilla JSON y redactar demanda o diligencia)
.venv\Scripts\python.exe -m backend.jull_agent plantilla demanda > caso.json
.venv\Scripts\python.exe -m backend.jull_agent civil --datos caso.json --docx

# Indexar corpus en OpenRAG (opcional, requiere OPENRAG_URL y OPENRAG_API_KEY en .env)
.venv\Scripts\python.exe -m backend.jull_agent indexar
```

---

## Variables de Entorno (`.env`)

Copia [.env.agent.example](.env.agent.example) a `.env` (el lanzador `run.py` lo hace automáticamente si no existe):

| Variable | Valor por defecto | Descripción |
|---|---|---|
| `OLLAMA_BASE_URL` | `http://127.0.0.1:11434` | Endpoint local de Ollama |
| `JULL_MODEL` | *(automático)* | `granite4.2:8b` (≥ 12 GB RAM) o `granite4.2:3b` (< 12 GB RAM) |
| `JULL_NUM_CTX` | `16384` | Ventana de contexto solicitada a Ollama |
| `JULLEDITOR_AIR_GAPPED` | `0` | `1` bloquea descargas web externas y servidores OpenRAG fuera de loopback |
| `OPENRAG_URL` / `OPENRAG_API_KEY` | *(vacío)* | Si se definen y responden, activa recuperación semántica vía OpenRAG |
| `JULL_FM_DATE_FIELD` | `pubDate` | Campo de fecha en el frontmatter YAML de Astro |

---

## Pruebas Automatizadas

```powershell
python run.py --test
# o directamente:
.venv\Scripts\python.exe -m pytest tests/ -v
```
