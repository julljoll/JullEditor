# JullEditor

Editor Python para redactar y revisar artículos técnicos, jurídicos y de ciberseguridad. La interfaz principal usa Textual; la generación local se ejecuta con BeeAI Framework, Ollama e IBM Granite 3.3 2B.

## Inicio rápido

Requiere Python 3.10 o superior. La primera ejecución necesita conexión para instalar dependencias y preparar Ollama y el modelo; después, la redacción con fuentes locales puede ejecutarse sin enviar prompts a proveedores externos.

- **Windows:** haz doble clic en `ejecutar_local.bat`.
- **Linux/macOS:** ejecuta `bash ./ejecutar_local.sh`.
- **Inicio manual:** ejecuta `python run.py`.

Los lanzadores crean el entorno virtual, verifican las dependencias, detectan recursos del equipo y preparan el modelo local predeterminado. `ejecutar_air_gapped.bat` inicia sin instalar ni descargar; requiere que Python, las dependencias, Ollama y el modelo ya estén preparados.

## Uso

La interfaz Textual permite seleccionar una fuente Markdown/Docling, elegir especialidad, estilo, tono, jurisdicción, modelo y extensión, y luego generar, auditar y guardar el borrador. El modo predeterminado usa `granite3.3:2b`; `granite3.3:8b` está disponible para equipos con más memoria.

Los artículos se guardan en `Articulos Generados/` como Markdown y HTML, y las fuentes de trabajo se conservan en `Articulos Generados/inputs/`. La extracción de enlaces externos está disponible mediante la API FastAPI; requiere conexión y no forma parte del flujo air-gapped.

| Comando | Función |
|---|---|
| `python run.py` | Bootstrap e interfaz Textual |
| `python run.py --cli` | Generador interactivo en terminal |
| `python run.py --file ruta\fuente.md` | Abre la fuente en el generador CLI |
| `python run.py --api` | Inicia la API Python local |
| `python run.py --index` | Indexa el corpus jurídico local |
| `python run.py --test` | Ejecuta pruebas y lint disponible |
| `python run.py --no-bootstrap` | Omite el bootstrap automático |

Con la API en marcha, consulta `http://127.0.0.1:8000/docs`; el estado está en `http://127.0.0.1:8000/api/health`.

## Arquitectura

```mermaid
flowchart LR
    U[Persona usuaria] --> T[Textual]
    T --> B[BeeAI Framework]
    B --> O[Ollama local]
    O --> M[IBM Granite 3.3]
    T --> R[Corpus jurídico local y validadores]
    T --> S[Articulos Generados]
    A[FastAPI opcional] --> X[Extracción de URL, estado e integraciones]
```

El frontend Astro/Node y sus rutas de publicación ya no forman parte del proyecto. FastAPI es un servicio opcional, no una interfaz web editorial. La interfaz principal utiliza BeeAI con Ollama local y no requiere claves de proveedores externos.

## Fuentes y límites editoriales

El corpus en `Informacion_docling_rag/` aporta fuentes jurídicas y técnicas para la recuperación local. La extracción de URLs requiere acceso a Internet; en modo air-gapped se deben utilizar documentos locales. El contenido generado es un borrador: verifica vigencia normativa, citas, atribución y conclusiones antes de publicarlo o utilizarlo profesionalmente.

## Estructura principal

| Ruta | Contenido |
|---|---|
| `backend/tui_app.py` | Interfaz Textual |
| `backend/providers.py` | Adaptador BeeAI para Ollama local |
| `backend/app.py` | API FastAPI opcional |
| `backend/rag/` y `Informacion_docling_rag/` | Recuperación y corpus de fuentes |
| `Articulos Generados/` | Artículos, fuentes conservadas y publicaciones |
| `tests/` | Pruebas Python |
| `ejecutar_local.bat`, `ejecutar_local.sh` | Lanzadores multiplataforma |

La versión del proyecto se define en `backend/version.py`.
