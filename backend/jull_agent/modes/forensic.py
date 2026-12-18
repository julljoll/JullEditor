"""Modo 2: informe técnico forense de audio, fotografías, capturas y archivos de WhatsApp."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path

from backend.jull_agent.config import Settings
from backend.jull_agent.forensics import analyze
from backend.jull_agent.forensics import report as rpt
from backend.jull_agent.llm import TextLLM
from backend.jull_agent.retrieval import KnowledgeBase, Passage, format_context
from backend.jull_agent.verify import Issue, has_errors, render_references, verify_citations

# Consultas fijas por modalidad: el marco metodológico no debe depender de lo que el LLM decida buscar.
_QUERIES = {
    "base": [
        "identificación recolección adquisición y preservación de evidencia digital",
        "cadena de custodia de evidencias integridad hash",
        "mensaje de datos eficacia probatoria",
    ],
    "audio": ["evidencia digital audio notas de voz análisis forense"],
    "imagen": ["evidencia digital imágenes fotografías metadatos análisis forense"],
    "whatsapp": ["análisis forense dispositivos móviles aplicaciones de mensajería WhatsApp"],
    "captura": ["captura de pantalla evidencia digital reproducción"],
}


@dataclass
class ForensicResult:
    markdown: str
    facts: list[dict]
    passages: list[Passage]
    issues: list[Issue] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)

    @property
    def ok(self) -> bool:
        return not has_errors(self.issues)


def _queries_for(facts_list: list[dict]) -> list[str]:
    queries = list(_QUERIES["base"])
    for f in facts_list:
        mod = f["modalidad"]
        if "audio" in mod:
            queries += _QUERIES["audio"]
        if "imagen" in mod:
            queries += _QUERIES["imagen"]
        if mod == "captura":
            queries += _QUERIES["captura"]
        if mod.startswith("whatsapp"):
            queries += _QUERIES["whatsapp"]
    return list(dict.fromkeys(queries))


async def run_forensic(
    files: list[Path],
    *,
    intake: dict,
    settings: Settings,
    llm: TextLLM,
    kb: KnowledgeBase | None = None,
    kind: str = "auto",
    on_token: Callable[[str], None] | None = None,
) -> ForensicResult:
    facts_list = [analyze(Path(p), kind) for p in files]
    kb = kb or KnowledgeBase(settings, "forense")
    passages = await kb.retrieve(_queries_for(facts_list), k_per_query=3, max_total=8)

    llm_text = await llm.generate(
        rpt.SYSTEM_PROMPT,
        rpt.build_user_prompt(facts_list, format_context(passages), intake),
        temperature=0.2,
        max_tokens=2500,
        on_token=on_token,
    )

    issues = verify_citations(llm_text, passages, require_pid_on_articles=False)
    issues += [Issue("error", "HECHO_NO_RESPALDADO", p) for p in rpt.check_facts_consistency(llm_text, facts_list)]
    for forbidden in ("es auténtic", "es autentic", "ha sido manipulad", "no ha sido manipulad", "fue editad"):
        if forbidden in llm_text.lower():
            issues.append(Issue("error", "CONCLUSION_NO_PERMITIDA", f"El texto afirma «{forbidden}…»: el borrador sólo puede describir compatibilidades."))

    sections = _split_sections(llm_text)
    parts = [
        "# Informe técnico forense digital — BORRADOR ASISTIDO",
        rpt.AVISO,
        rpt.render_identificacion(intake),
        "## 2. Alcance\n\nExamen técnico de los archivos listados en la sección 3, con las herramientas y límites que se indican.\n",
        rpt.render_material(facts_list),
        sections.get("4", "## 4. Metodología y normas de referencia\n\n[POR COMPLETAR]\n"),
        rpt.render_hechos(facts_list),
        sections.get("6", "## 6. Consideraciones técnicas\n\n[POR COMPLETAR]\n"),
        rpt.render_limitaciones(facts_list),
        sections.get("8", "## 8. Conclusiones\n\n[POR COMPLETAR]\n"),
        rpt.render_cadena_custodia(facts_list, intake),
    ]
    doc = "\n".join(parts)
    doc = render_references(doc, passages)
    doc += rpt.render_firma(intake)
    return ForensicResult(doc, facts_list, passages, issues, kb.notes)


def _split_sections(text: str) -> dict[str, str]:
    import re

    out: dict[str, str] = {}
    pieces = re.split(r"(?m)^(?=##\s*\d+\.)", text)
    for piece in pieces:
        m = re.match(r"##\s*(\d+)\.", piece)
        if m:
            out[m.group(1)] = piece.strip() + "\n"
    return out
