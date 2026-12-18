"""Adaptador a OpenRAG (Langflow + OpenSearch + Docling Serve) vía `openrag-sdk`.

OpenRAG corre como servicio aparte (`uvx --python 3.13 openrag` o Docker/Podman). Este adaptador es
sólo un CLIENTE: aísla la API del SDK en un punto para que un cambio de versión no toque el resto.

ATENCIÓN: la firma de `openrag-sdk` se documentó contra la 0.3.0rc1; `openrag` (plataforma) ya va por
0.8.x. Si `search.query` o `documents.ingest` cambiaran, el único archivo a ajustar es éste, y el
comando `python -m backend.jull_agent doctor` lo detecta antes de generar nada.
"""

from __future__ import annotations

import os
from pathlib import Path

from backend.jull_agent.config import Settings
from backend.jull_agent.retrieval.base import Passage
from backend.jull_agent.retrieval.local_corpus import kind_of, source_name


class OpenRAGUnavailable(RuntimeError):
    pass


class OpenRAGRetriever:
    name = "openrag"

    def __init__(self, settings: Settings, mode: str = ""):
        self.settings = settings
        # Filtros de conocimiento por modo, creados en la UI de OpenRAG: OPENRAG_FILTER_CIVIL=<id> …
        self.filter_id = os.getenv(f"OPENRAG_FILTER_{mode.upper()}", "").strip() or None if mode else None

    def _client(self):
        try:
            from openrag_sdk import OpenRAGClient
        except ImportError as exc:
            raise OpenRAGUnavailable("Falta `pip install openrag-sdk`.") from exc
        return OpenRAGClient(api_key=self.settings.openrag_api_key, base_url=self.settings.openrag_url)

    async def search(self, query: str, *, categories: list[str] | None = None, k: int = 6) -> list[Passage]:
        # `categories` no aplica aquí: en OpenRAG el recorte temático se hace con knowledge filters.
        try:
            async with self._client() as client:
                kwargs = {"limit": k}
                if self.filter_id:
                    kwargs["filter_id"] = self.filter_id
                response = await client.search.query(query, **kwargs)
        except OpenRAGUnavailable:
            raise
        except Exception as exc:
            raise OpenRAGUnavailable(f"OpenRAG no respondió ({type(exc).__name__}).") from exc

        passages: list[Passage] = []
        for item in getattr(response, "results", []) or []:
            filename = getattr(item, "filename", "") or ""
            name = source_name(Path(filename)) if filename else "OpenRAG"
            passages.append(
                Passage(
                    pid="",
                    source=name,
                    locator="",  # el troceo de OpenRAG no conserva el artículo; el verificador lo exige en el texto
                    text=getattr(item, "text", "") or "",
                    score=float(getattr(item, "score", 0.0) or 0.0),
                    backend=self.name,
                    meta={"kind": kind_of(name), "filename": filename},
                )
            )
        return passages

    async def ping(self) -> str:
        """Devuelve un resumen de configuración o lanza OpenRAGUnavailable."""
        try:
            async with self._client() as client:
                settings = await client.settings.get()
            llm = getattr(getattr(settings, "agent", None), "llm_model", "?")
            emb = getattr(getattr(settings, "knowledge", None), "embedding_model", "?")
            return f"LLM={llm} · embeddings={emb}"
        except OpenRAGUnavailable:
            raise
        except Exception as exc:
            raise OpenRAGUnavailable(f"OpenRAG no respondió ({type(exc).__name__}).") from exc


async def ingest_corpus(settings: Settings, only_dirs: set[str] | None = None) -> dict:
    """Sube el corpus Docling (.md) a OpenRAG. Idempotencia: OpenRAG decide si re-indexa."""
    try:
        from openrag_sdk import OpenRAGClient
    except ImportError as exc:
        raise OpenRAGUnavailable("Falta `pip install openrag-sdk`.") from exc
    ok, failed = [], []
    async with OpenRAGClient(api_key=settings.openrag_api_key, base_url=settings.openrag_url) as client:
        for path in sorted(settings.corpus_dir.rglob("*.md")):
            top = path.relative_to(settings.corpus_dir).parts[0]
            if top == "Colombia" or (only_dirs and top not in only_dirs):
                continue
            try:
                result = await client.documents.ingest(file_path=str(path))
                ok.append(path.name) if getattr(result, "status", "") != "failed" else failed.append(path.name)
            except Exception as exc:
                failed.append(f"{path.name} ({type(exc).__name__})")
    return {"ingested": len(ok), "failed": failed}
