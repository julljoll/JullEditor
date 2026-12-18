"""Verificador de trazabilidad: lo que el modelo no pueda respaldar con el contexto, se marca.

Marco: los estudios sobre herramientas de investigación jurídica con RAG (Stanford RegLab/HAI)
muestran que recuperar documentos no elimina las alucinaciones: el modelo puede citar una norma real
con un contenido falso, o un artículo que nunca recuperó. Por eso este módulo comprueba, de forma
determinista y sin LLM, que cada cita del texto generado se apoye en un pasaje realmente recuperado.
"""

from __future__ import annotations

import re
from dataclasses import dataclass

from backend.jull_agent.retrieval.base import Passage

_PID = re.compile(r"\[(S\d+)\]")
_ART_RUN = re.compile(
    r"\bart(?:[ií]culos?|s?\.)\s*((?:\d{1,2}\.\d{3}|\d{1,4})(?:\s*(?:,|y|e|al|a|o)\s*(?:\d{1,2}\.\d{3}|\d{1,4}))*)",
    re.I,
)
_NUM = re.compile(r"\d{1,2}\.\d{3}|\d{1,4}")
_GACETA = re.compile(r"Gaceta\s+Oficial\s+(?:Extraordinaria\s+)?(?:N[º°o\.]*\s*)?(\d{1,2}\.\d{3}(?:\.\d{3})?|\d{4,6})", re.I)


@dataclass(frozen=True)
class Issue:
    severity: str  # 'error' bloquea; 'warn' se muestra al revisor
    code: str
    message: str

    def __str__(self) -> str:
        return f"[{self.severity.upper()}:{self.code}] {self.message}"


def _norm_article(raw: str) -> str:
    return raw.replace(".", "").strip()


def article_mentions(text: str) -> list[str]:
    found: list[str] = []
    for run in _ART_RUN.finditer(text):
        for num in _NUM.findall(run.group(1)):
            found.append(_norm_article(num))
    return found


def verify_citations(text: str, passages: list[Passage], *, require_pid_on_articles: bool = True) -> list[Issue]:
    """Comprueba [S#] inexistentes, artículos sin respaldo y Gacetas que no constan en el contexto."""
    issues: list[Issue] = []
    by_pid = {p.pid: p for p in passages}
    corpus_text = "\n".join(p.text for p in passages)

    for pid in sorted(set(_PID.findall(text))):
        if pid not in by_pid:
            issues.append(Issue("error", "CITA_INEXISTENTE", f"Cita [{pid}] sin pasaje recuperado."))

    locators = {_norm_article(p.locator[5:]) for p in passages if p.locator.startswith("Art. ")}
    for number in sorted(set(article_mentions(text)), key=int):
        in_locator = number in locators
        in_text = re.search(rf"\bart(?:[ií]culo|\.)\s*{number[0]}\.?{number[1:]}\b", corpus_text, re.I) if len(number) > 3 else re.search(
            rf"\bart(?:[ií]culo|\.)\s*{number}\b", corpus_text, re.I
        )
        if in_locator:
            continue
        if in_text:
            issues.append(
                Issue("warn", "ARTICULO_INDIRECTO", f"Art. {number} sólo aparece mencionado dentro de otro pasaje, no recuperado.")
            )
        else:
            issues.append(
                Issue("error", "ARTICULO_SIN_RESPALDO", f"Art. {number} no figura en ningún pasaje recuperado: verificar o eliminar.")
            )

    for gaceta in sorted(set(_GACETA.findall(text))):
        if gaceta not in corpus_text and gaceta.replace(".", "") not in corpus_text.replace(".", ""):
            issues.append(Issue("warn", "GACETA_NO_VERIFICADA", f"Gaceta Oficial {gaceta} no consta en el contexto recuperado."))

    if require_pid_on_articles:
        for para in re.split(r"\n\s*\n", text):
            if article_mentions(para) and not _PID.search(para):
                issues.append(Issue("warn", "PARRAFO_SIN_CITA", f"Párrafo con artículos pero sin [S#]: «{para.strip()[:70]}…»"))

    doctrine = [p.pid for p in passages if p.meta.get("kind") == "doctrina"]
    for pid in doctrine:
        if re.search(rf"\[{pid}\]", text) and re.search(rf"(fundamento|conforme|según)[^\n]*\[{pid}\]", text, re.I):
            issues.append(Issue("warn", "DOCTRINA_COMO_FUNDAMENTO", f"[{pid}] es doctrina; no puede fundar una pretensión como si fuera norma."))
    return issues


def has_errors(issues: list[Issue]) -> bool:
    return any(i.severity == "error" for i in issues)


def render_references(text: str, passages: list[Passage]) -> str:
    """Añade la lista de fuentes realmente citadas al final del documento."""
    used = [p for p in passages if re.search(rf"\[{p.pid}\]", text)]
    if not used:
        return text
    lines = ["", "## Fuentes normativas citadas", ""]
    for p in used:
        flag = " ⚠ numeración reconstruida del corpus; verificar contra Gaceta" if p.meta.get("repaired") else ""
        kind = " (doctrina)" if p.meta.get("kind") == "doctrina" else ""
        lines.append(f"- **[{p.pid}]** {p.cite()}{kind}{flag}")
    return text.rstrip() + "\n" + "\n".join(lines) + "\n"


# ---------- Similitud con la fuente (modo blog) ----------
def _words(text: str) -> list[str]:
    return re.findall(r"\w+", text.lower())


def similarity_report(source: str, generated: str, n: int = 8) -> dict:
    """Proporción de n-gramas del texto nuevo que aparecen literalmente en la fuente.

    Umbrales heurísticos (no jurídicos): > 0.12 se trata como demasiado cercano a la fuente.
    """
    src, gen = _words(source), _words(generated)
    if len(gen) < n or len(src) < n:
        return {"copied_ratio": 0.0, "ngram": n, "verdict": "ok"}
    src_grams = {tuple(src[i : i + n]) for i in range(len(src) - n + 1)}
    gen_grams = [tuple(gen[i : i + n]) for i in range(len(gen) - n + 1)]
    copied = sum(1 for g in gen_grams if g in src_grams)
    ratio = copied / len(gen_grams)
    verdict = "error" if ratio > 0.12 else "warn" if ratio > 0.06 else "ok"
    return {"copied_ratio": round(ratio, 3), "ngram": n, "verdict": verdict}
