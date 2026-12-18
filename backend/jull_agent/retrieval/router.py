"""Base de conocimiento: OpenRAG si está configurado y responde; índice local en caso contrario."""

from __future__ import annotations

from backend.jull_agent.config import Settings
from backend.jull_agent.retrieval.base import Passage, Retriever
from backend.jull_agent.retrieval.local_corpus import LocalCorpusRetriever
from backend.jull_agent.retrieval.openrag_client import OpenRAGRetriever, OpenRAGUnavailable

# Qué carpetas del corpus alimentan cada modo (el modo 'blog' usa todo).
MODE_CATEGORIES: dict[str, list[str] | None] = {
    "blog": None,
    "forense": ["Informatica", "Penal", "Constitucion", "Jurisprudencias"],
    "civil": ["Civil", "Constitucion", "Jurisprudencias", "Abogados", "Mercantil", "Otras"],
}


class KnowledgeBase:
    def __init__(self, settings: Settings, mode: str, local: Retriever | None = None, remote: Retriever | None = None):
        self.settings = settings
        self.mode = mode
        self.categories = MODE_CATEGORIES.get(mode)
        self.local: Retriever = local or LocalCorpusRetriever(settings.corpus_dir, cache_dir=settings.corpus_dir.parent / ".jull_cache")
        self.remote: Retriever | None = remote or (OpenRAGRetriever(settings, mode) if settings.openrag_enabled else None)
        self.last_backend = ""
        self.notes: list[str] = []

    async def retrieve(self, queries: list[str], *, k_per_query: int = 4, max_total: int = 10) -> list[Passage]:
        """Ejecuta las consultas, deduplica y numera los pasajes como S1…Sn (ya ordenados por score)."""
        pool: dict[tuple[str, str, str], Passage] = {}
        for query in [q for q in queries if q and q.strip()]:
            found = await self._search_one(query, k_per_query)
            for p in found:
                key = (p.source, p.locator, p.text[:80])
                if key not in pool or p.score > pool[key].score:
                    pool[key] = p
        ranked = sorted(pool.values(), key=lambda p: p.score, reverse=True)[:max_total]
        return [
            Passage(f"S{i}", p.source, p.locator, p.text, p.score, p.category, p.backend, p.meta)
            for i, p in enumerate(ranked, start=1)
        ]

    async def _search_one(self, query: str, k: int) -> list[Passage]:
        # En modo air-gapped sólo se admite un OpenRAG en loopback (mismo criterio que providers.py).
        remote_allowed = self.remote is not None and (not self.settings.air_gapped or self._is_loopback())
        if remote_allowed and self.remote is not None:
            try:
                found = await self.remote.search(query, categories=self.categories, k=k)
                if found:
                    self.last_backend = "openrag"
                    return found
                self._note("OpenRAG no devolvió resultados; se usó el índice local.")
            except OpenRAGUnavailable as exc:
                self._note(f"{exc} Se usó el índice local.")
        self.last_backend = "local"
        return await self.local.search(query, categories=self.categories, k=k)

    def _is_loopback(self) -> bool:
        url = self.settings.openrag_url.lower()
        return any(h in url for h in ("://localhost", "://127.0.0.1", "://[::1]"))

    def _note(self, message: str) -> None:
        if message not in self.notes:
            self.notes.append(message)
