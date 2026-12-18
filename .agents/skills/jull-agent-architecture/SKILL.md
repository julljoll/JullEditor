---
name: jull-agent-architecture
description: Arquitectura del JullAgent v5 (BeeAI + OpenRAG + Granite 4.2 + Docling). Úsala antes de tocar backend/jull_agent o al decidir qué modelo, recuperador o agente usar.
---

# JullAgent v5 — arquitectura

**Principio:** las herramientas deterministas producen hechos y citas; el LLM sólo redacta sobre ellos; un verificador rechaza lo que no se pueda trazar.

## Capas
1. **Ingesta:** Docling convierte PDF/DOCX a Markdown → `Informacion_docling_rag/`. OpenRAG (Langflow + OpenSearch + Docling Serve) puede indexar ese mismo corpus.
2. **Recuperación:** `KnowledgeBase` usa OpenRAG si `OPENRAG_URL`/`OPENRAG_API_KEY` responden; si no, `LocalCorpusRetriever` (BM25 por artículo, sin servicios).
3. **Agente investigador:** `RequirementAgent` de BeeAI con la herramienta `buscar_normativa`; obligado a buscar ≥1 vez. Las consultas base se ejecutan siempre (suelo determinista).
4. **Redacción:** `GraniteLLM` (`ChatModel` BeeAI → Ollama). Texto largo = `ChatModel.run`, nunca dentro de `final_answer`.
5. **Verificación:** `verify.py` (citas, artículos, Gacetas, similitud) y, en forense, consistencia de hashes/fechas.

## Modelo
`granite4.2:8b` por defecto; `granite4.2:3b` si hay <12 GB de RAM; `JULL_MODEL` manda. No usar 30B para esto. Embeddings OpenRAG: `granite-embedding:278m` (multilingüe) — confirmar con `ollama show`.

## Comandos
`python -m backend.jull_agent doctor | blog | forense | civil | plantilla | indexar`

## Criterios de aceptación al modificar
- `pytest tests/test_jull_agent_*.py` en verde.
- Ninguna sección factual la escribe el LLM (hashes, metadatos, partes, cuantía).
- Todo fallo del agente/OpenRAG degrada a índice local, nunca aborta.
