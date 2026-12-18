# Arquitectura y plan de JullEditor

## Estado

JullEditor es una aplicación editorial Python. La interfaz principal es Textual y la generación local utiliza BeeAI Framework con Ollama e IBM Granite 3.3. No se mantiene frontend Astro, código Node ni flujo de publicación Astro. FastAPI permanece como API local opcional.

## Principios

- **Local primero:** BeeAI conecta la interfaz Textual con Ollama local. Granite 3.3 2B es el modelo predeterminado de menor consumo; 8B es opcional.
- **Fuentes preservadas:** no sobrescribir ni descartar documentos fuente ni artículos existentes durante mantenimiento.
- **Fidelidad editorial:** presentar el resultado como borrador; no inventar fuentes ni prometer ausencia de errores.
- **Venezuela:** el corpus jurídico local es material de apoyo, no una certificación de vigencia o aplicabilidad.
- **Alcance de red:** instalar dependencias, preparar el modelo y extraer URLs requieren conectividad; el flujo de fuentes locales puede operar sin conexión una vez instalado.

## Arquitectura

```mermaid
flowchart TD
    U[Persona usuaria] --> T[Textual]
    T --> P[Opciones editoriales y parser Docling]
    P --> R[RAG local y contexto jurídico]
    R --> B[BeeAI Framework]
    B --> O[Ollama]
    O --> G[IBM Granite]
    G --> V[Auditoría SEO y jurídica]
    V --> D[Markdown y HTML en Articulos Generados]
    F[FastAPI opcional] --> W[Scraping, salud e integraciones Python]
```

## Flujo editorial

1. Seleccionar una fuente Markdown/Docling desde la interfaz.
2. Elegir especialidad, modo editorial, tono, jurisdicción, modelo y extensión.
3. Recuperar contexto del corpus local cuando corresponda.
4. Generar con BeeAI/Ollama, mostrar errores reales del modelo y evitar resultados de reemplazo inventados.
5. Ejecutar validaciones SEO y jurídicas, guardar el borrador en Markdown y HTML y conservar la fuente.

La API opcional conserva funciones Python como healthcheck, generación y extracción de URL. Las URLs requieren conexión y están bloqueadas en modo air-gapped.

## Arranque y verificación

- `ejecutar_local.bat` y `ejecutar_local.sh` preparan el entorno y abren la interfaz Python.
- `ejecutar_air_gapped.bat` inicia sin instalar ni descargar; sus dependencias y modelo deben estar preparados previamente.
- `python run.py --api` inicia FastAPI; `python run.py --test` ejecuta la suite.
- Mantener las dependencias Python declaradas en `requirements.txt`; no añadir runtimes web o Node para la interfaz.

## Fuera del alcance actual

No añadir frontend Astro, dependencias Node, publicador Astro, proveedores de IA cloud ni pipeline completo de Granite Guardian sin una solicitud explícita. Los archivos de artículos existentes, incluidos los que conservan nombres históricos, son datos y no deben eliminarse como parte de esta limpieza.
