"""Agente investigador BeeAI (RequirementAgent) con suelo determinista.

Qué hace el agente: ampliar la búsqueda normativa (reformula, prueba sinónimos, pide otra norma) usando
la herramienta `buscar_normativa`. Qué NO hace: no redacta el documento final ni decide qué es verdad.

Suelo determinista: las consultas base se ejecutan SIEMPRE en Python. Si el modelo de 8B se atasca,
no llama la herramienta o devuelve basura, el resultado nunca es peor que el recuperador sin agente.
"""

from __future__ import annotations

import asyncio

from backend.jull_agent.config import Settings
from backend.jull_agent.retrieval import KnowledgeBase, Passage

AGENT_INSTRUCTIONS = [
    "Tu única tarea es localizar normas y fragmentos relevantes con la herramienta buscar_normativa.",
    "Haz entre 1 y 4 búsquedas con términos jurídicos o técnicos distintos (sinónimos, número de artículo, nombre de la norma).",
    "No redactes el documento ni resumas normas de memoria: tu respuesta final debe ser sólo 'LISTO'.",
]


def build_search_tool(kb: KnowledgeBase, sink: dict[tuple[str, str, str], Passage]):
    """Herramienta BeeAI ligada a `kb`. Todo lo que encuentra se acumula en `sink` (fuente de verdad)."""
    from beeai_framework.tools import StringToolOutput, tool

    @tool(name="buscar_normativa", description="Busca artículos de leyes venezolanas y normas técnicas (ISO, NIST, RFC) en el corpus local. Entrada: una consulta corta en español.")
    async def buscar_normativa(consulta: str) -> StringToolOutput:
        """Busca en el corpus normativo.

        Args:
            consulta: términos de búsqueda, por ejemplo "requisitos del libelo de la demanda".
        """
        found = await kb.retrieve([consulta], k_per_query=4, max_total=4)
        lines = []
        for p in found:
            sink[(p.source, p.locator, p.text[:80])] = p
            lines.append(f"- {p.cite()}: {p.text[:160].strip()}…")
        return StringToolOutput("\n".join(lines) if lines else "Sin resultados; prueba otros términos.")

    return buscar_normativa


def build_research_agent(settings: Settings, search_tool):
    from beeai_framework.agents.requirement import RequirementAgent
    from beeai_framework.agents.requirement.requirements.conditional import ConditionalRequirement
    from beeai_framework.backend import ChatModel

    llm = ChatModel.from_name(f"ollama:{settings.model}")
    llm.parameters.temperature = 0.1
    return RequirementAgent(
        llm=llm,
        tools=[search_tool],
        requirements=[ConditionalRequirement(search_tool, force_at_step=1, min_invocations=1, max_invocations=4)],
        role="Investigador jurídico y técnico",
        instructions=AGENT_INSTRUCTIONS,
    )


async def agentic_retrieve(
    kb: KnowledgeBase,
    settings: Settings,
    task: str,
    base_queries: list[str],
    *,
    max_total: int = 10,
    timeout_s: float = 240.0,
    use_agent: bool = True,
) -> tuple[list[Passage], list[str]]:
    """Devuelve (pasajes numerados S1…, notas). Siempre incluye los resultados de `base_queries`."""
    notes: list[str] = []
    floor = await kb.retrieve(base_queries, k_per_query=3, max_total=max_total)
    if not use_agent:
        return floor, notes

    sink: dict[tuple[str, str, str], Passage] = {}
    try:
        tool = build_search_tool(kb, sink)
        agent = build_research_agent(settings, tool)
        await asyncio.wait_for(agent.run(f"Tarea del usuario:\n{task}\n\nLocaliza la normativa pertinente."), timeout=timeout_s)
    except Exception as exc:  # el agente es un refuerzo: jamás debe tumbar el flujo
        notes.append(f"Agente investigador no disponible ({type(exc).__name__}); se usaron las consultas base.")

    merged: dict[tuple[str, str, str], Passage] = {(p.source, p.locator, p.text[:80]): p for p in floor}
    for key, passage in sink.items():
        merged.setdefault(key, passage)
    ranked = sorted(merged.values(), key=lambda p: p.score, reverse=True)[:max_total]
    numbered = [Passage(f"S{i}", p.source, p.locator, p.text, p.score, p.category, p.backend, p.meta) for i, p in enumerate(ranked, 1)]
    return numbered, notes + kb.notes
