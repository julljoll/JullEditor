---
name: openrag-integration
description: Instalar, configurar y conectar OpenRAG (servidor de recuperación) al JullAgent, con respaldo local. Úsala al desplegar o depurar la recuperación.
---

# OpenRAG

## Instalación del servidor (aparte del agente)
OpenRAG exige Python 3.13 y Docker/Podman (Langflow + OpenSearch + Docling Serve): `uvx --python 3.13 openrag`. En la UI: proveedor Ollama, LLM `granite4.2:8b`, embeddings `granite-embedding:278m`; crear API key y, opcional, *knowledge filters* por modo.

## Conectar
Copiar `.env.agent.example` → `.env`: `OPENRAG_URL`, `OPENRAG_API_KEY`, `OPENRAG_FILTER_*`. Luego `python -m backend.jull_agent doctor` y `python -m backend.jull_agent indexar`.

## Contrato
`retrieval/openrag_client.py` es el único archivo que conoce el SDK. Se escribió contra `openrag-sdk` 0.3.0rc1 y la plataforma ya va en 0.8.x: si `doctor` marca fallo tras actualizar, ajustar `search.query`, `settings.get` o `documents.ingest` allí. Ante cualquier error el sistema cae al índice local.

## Air-gapped
Con `JULLEDITOR_AIR_GAPPED=1` sólo se admite OpenRAG en loopback.

## Pendiente
OpenRAG no conserva el artículo como metadato: el verificador lo exige en el texto del pasaje. Mejora futura: ingestar por artículo (un archivo/chunk por artículo) para conservar el localizador.
