---
name: jull-agent-architecture
description: Arquitectura de JullEditor v6.0 (100% Rust + IBM Granite exclusivo + RAG híbrido Docling + Editor eframe/egui).
---

# JullEditor v6.0 — arquitectura 100% Rust + IBM

**Principio:** el RAG aporta las normas citables y Rust calcula los hechos técnicos; **IBM Granite** sólo redacta sobre ambos; `src/verify.rs` rechaza todo lo que no pueda trazarse.

## Módulos clave
- `src/config.rs` y `src/llm.rs`: lista blanca estricta de modelos IBM (`granite4.2:8b`, `granite4.2:3b`, `granite-embedding:278m`).
- `src/retrieval/local_corpus.rs` + `src/retrieval/hybrid.rs`: BM25 local por artículo + fusión vectorial RRF con `granite-embedding:278m`.
- `src/modes/blog.rs`: Blog SEO para Astro (3 perfiles Zod, Scorecard 0–100 en vivo).
- `src/modes/forensic.rs`: Dictamen pericial informático-jurídico (7 materias, 9 secciones).
- `src/editor/`: Editor gráfico nativo en Windows (`eframe`/`egui`).
- `src/installer.rs`: Comando `setup-windows` para Ollama + modelos IBM + índice RAG + acceso directo.
