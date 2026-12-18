"""Contratos de recuperación: todo pasaje lleva fuente + localizador para poder verificarlo."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Protocol


@dataclass(frozen=True)
class Passage:
    """Fragmento recuperado. `locator` es el artículo/sección ('Art. 340', '§ 5.2') o ''."""

    pid: str  # identificador estable para citar: S1, S2, …
    source: str  # nombre de la norma o documento
    locator: str
    text: str
    score: float = 0.0
    category: str = ""  # carpeta del corpus (Civil, Informatica, …)
    backend: str = ""  # 'openrag' | 'local'
    meta: dict = field(default_factory=dict)

    def cite(self) -> str:
        return f"{self.source}{', ' + self.locator if self.locator else ''}"


class Retriever(Protocol):
    name: str

    async def search(self, query: str, *, categories: list[str] | None = None, k: int = 6) -> list[Passage]: ...


def format_context(passages: list[Passage], max_chars_each: int = 1400) -> str:
    """Bloque de contexto numerado que se inyecta en el prompt. El modelo sólo puede citar [S#]."""
    blocks = []
    for p in passages:
        body = p.text.strip()
        if len(body) > max_chars_each:
            body = body[:max_chars_each].rsplit(" ", 1)[0] + " […]"
        blocks.append(f"[{p.pid}] {p.cite()}\n{body}")
    return "\n\n".join(blocks)
