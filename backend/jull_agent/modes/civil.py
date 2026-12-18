"""Modo 3: demandas y diligencias civiles conforme a normativa venezolana.

Plantillas deterministas para lo formal (encabezado, partes, petitorio, firma) y LLM sólo para
«Hechos» (reordenados a partir de lo que suministra el usuario) y «Derecho» (con citas [S#]).
Todo dato faltante se marca [POR COMPLETAR]; el modelo tiene prohibido rellenarlo.

Requisitos del libelo: Código de Procedimiento Civil, art. 340, ordinales 1.º a 9.º (texto verificado
contra el corpus local; el verificador exige que el artículo aparezca recuperado al citarlo).
"""

from __future__ import annotations

import re
from collections.abc import Callable
from dataclasses import dataclass, field

from backend.jull_agent.agents import agentic_retrieve
from backend.jull_agent.config import Settings
from backend.jull_agent.llm import TextLLM
from backend.jull_agent.retrieval import KnowledgeBase, Passage, format_context
from backend.jull_agent.verify import Issue, has_errors, render_references, verify_citations

TODO = "[POR COMPLETAR"

AVISO = (
    "> **Borrador asistido por IA para revisión del abogado.** Verifique la vigencia de cada norma citada, "
    "la competencia (materia, cuantía y territorio), la procedencia del procedimiento y los datos de las partes "
    "antes de firmar o consignar. La firma y la responsabilidad profesional corresponden al abogado que lo suscribe."
)

# Art. 340 CPC: (ordinal, descripción, función que dice si el intake lo cubre)
LIBELO_REQUISITOS = [
    ("1º", "Indicación del Tribunal ante el cual se propone la demanda", lambda d: bool(d.get("tribunal"))),
    ("2º", "Nombre, apellido y domicilio del demandante y del demandado, y su carácter",
     lambda d: all((d.get(k) or {}).get(f) for k in ("demandante", "demandado") for f in ("nombre", "domicilio"))),
    ("3º", "Denominación o razón social y datos de registro, si alguna parte es persona jurídica",
     lambda d: not any((d.get(k) or {}).get("persona_juridica") and not (d.get(k) or {}).get("registro") for k in ("demandante", "demandado"))),
    ("4º", "Objeto de la pretensión, determinado con precisión", lambda d: bool(d.get("pretension"))),
    ("5º", "Relación de los hechos y fundamentos de derecho", lambda d: bool(d.get("hechos"))),
    ("6º", "Instrumentos fundamentales de la pretensión, producidos con el libelo", lambda d: bool(d.get("instrumentos"))),
    ("7º", "Especificación de los daños y perjuicios y sus causas, si se demandan",
     lambda d: not d.get("demanda_danos") or bool(d.get("detalle_danos"))),
    ("8º", "Nombre y apellido del mandatario y consignación del poder",
     lambda d: bool((d.get("apoderado") or {}).get("nombre")) and bool((d.get("apoderado") or {}).get("poder_consignado"))),
    ("9º", "Sede o dirección del demandante (art. 174)", lambda d: bool(d.get("domicilio_procesal"))),
]

SYSTEM_PROMPT = """Eres un asistente de redacción jurídica para abogados venezolanos (materia civil).
REGLAS INVIOLABLES:
1. Hechos: usa SOLO los hechos del DATO DEL CASO. No agregues fechas, montos, nombres, lugares ni circunstancias que no estén allí. Si falta algo esencial, escribe [POR COMPLETAR: qué falta].
2. Derecho: fundamenta SOLO con los PASAJES NORMATIVOS entregados, citándolos como [S1], [S2]… No cites artículos, leyes, sentencias ni Gacetas que no estén en los pasajes. Los pasajes marcados (doctrina) ilustran pero no fundamentan.
3. No inventes jurisprudencia. Si no hay pasaje para sostener un argumento, di que falta y marca [POR COMPLETAR: fundamento normativo].
4. Estilo forense venezolano, sobrio y preciso. Hechos numerados con ordinales (PRIMERO, SEGUNDO, …).
5. Responde exactamente con estas dos secciones, en este orden:
## I. DE LOS HECHOS
## II. DEL DERECHO"""

SYSTEM_PROMPT_DILIGENCIA = """Eres un asistente de redacción jurídica para abogados venezolanos (materia civil).
Redacta SOLO el cuerpo de una diligencia judicial: un párrafo de exposición y uno de petición, en estilo forense sobrio.
REGLAS: usa únicamente los datos suministrados; no inventes fechas, folios ni normas; cita una norma sólo si figura en los
PASAJES con su etiqueta [S#]; lo que falte, escríbelo [POR COMPLETAR: …]. Responde con una sola sección:
## EXPOSICIÓN Y PETICIÓN"""


@dataclass
class CivilResult:
    markdown: str
    passages: list[Passage]
    missing: list[str]
    issues: list[Issue] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)

    @property
    def ok(self) -> bool:
        return not has_errors(self.issues) and not self.missing


def check_intake(intake: dict) -> list[str]:
    """Qué ordinales del art. 340 CPC no están cubiertos por los datos suministrados."""
    if intake.get("tipo", "demanda") != "demanda":
        return [f"{k}: falta {name}" for k, name in (("tribunal", "tribunal"), ("expediente", "n.º de expediente"), ("solicitud", "solicitud")) if not intake.get(k)]
    return [f"Art. 340 CPC, ord. {num}: falta {desc}" for num, desc, ok in LIBELO_REQUISITOS if not ok(intake)]


def _p(intake: dict, key: str, field_: str, hint: str) -> str:
    value = (intake.get(key) or {}).get(field_)
    return str(value) if value else f"{TODO}: {hint}]"


def _persona(intake: dict, key: str, rol: str) -> str:
    d = intake.get(key) or {}
    nombre = d.get("nombre") or f"{TODO}: nombre del {rol}]"
    ident = d.get("cedula") or f"{TODO}: cédula o RIF]"
    dom = d.get("domicilio") or f"{TODO}: domicilio]"
    extra = f" (persona jurídica; registro: {d['registro']})" if d.get("persona_juridica") and d.get("registro") else (" (persona jurídica)" if d.get("persona_juridica") else "")
    return f"**{nombre}**, titular de la identificación {ident}, domiciliado en {dom}{extra}"


def render_demanda_header(intake: dict) -> str:
    tribunal = intake.get("tribunal") or f"{TODO}: tribunal competente por materia, cuantía y territorio]"
    mat = intake.get("materia") or f"{TODO}: materia / tipo de acción]"
    apo = intake.get("apoderado") or {}
    apoderado = (
        f"{apo.get('nombre')}, abogado inscrito en el Inpreabogado bajo el n.º {apo.get('inpreabogado') or TODO + ': Inpreabogado]'}"
        if apo.get("nombre") else f"{TODO}: apoderado judicial]"
    )
    poder = "consigno en copia certificada el poder que acredita mi representación" if apo.get("poder_consignado") else f"{TODO}: consignar poder (art. 340, ord. 8º)]"
    return (
        f"# {mat.upper()}\n\n{AVISO}\n\n"
        f"**CIUDADANO JUEZ DEL {tribunal.upper()}**\nSu Despacho.-\n\n"
        f"Yo, {apoderado}, actuando en nombre y representación de {_persona(intake, 'demandante', 'demandante')}, "
        f"carácter que acredito: {poder}; ocurro ante su competente autoridad para proponer formal demanda contra "
        f"{_persona(intake, 'demandado', 'demandado')}, en los términos siguientes:\n"
    )


def render_demanda_footer(intake: dict) -> str:
    pet = intake.get("pretension") or f"{TODO}: pretensión concreta (art. 340, ord. 4º)]"
    cuantia = intake.get("cuantia") or f"{TODO}: estimación de la demanda y su base legal]"
    instr = intake.get("instrumentos") or []
    instr_txt = "\n".join(f"{i}. {x}" for i, x in enumerate(instr, 1)) or f"{TODO}: instrumentos fundamentales]"
    pruebas = intake.get("pruebas")
    dom = intake.get("domicilio_procesal") or f"{TODO}: dirección para citaciones y notificaciones (art. 174)]"
    return (
        f"\n## III. DEL PETITORIO\n\nPor las razones expuestas, solicito respetuosamente a este Tribunal:\n\n{pet}\n\n"
        f"## IV. DE LA ESTIMACIÓN DE LA DEMANDA\n\n{cuantia}\n\n"
        f"## V. DE LOS INSTRUMENTOS FUNDAMENTALES\n\nSe producen con el libelo:\n\n{instr_txt}\n"
        + (f"\n## VI. DE LAS PRUEBAS\n\n{pruebas}\n" if pruebas else "")
        + f"\n## DOMICILIO PROCESAL\n\n{dom}\n\n"
        f"Es justicia que espero en {intake.get('ciudad') or TODO + ': ciudad]'}, a la fecha de su presentación.\n\n"
        f"______________________\n{(intake.get('apoderado') or {}).get('nombre') or TODO + ': firma del abogado]'}\n"
    )


def render_diligencia(intake: dict, body: str) -> str:
    tribunal = intake.get("tribunal") or f"{TODO}: tribunal]"
    expediente = intake.get("expediente") or f"{TODO}: n.º de expediente]"
    firmante = intake.get("firmante") or intake.get("apoderado") or {}
    nombre = firmante.get("nombre") if isinstance(firmante, dict) else None
    return (
        f"# DILIGENCIA\n\n{AVISO}\n\n**CIUDADANO JUEZ DEL {tribunal.upper()}**\nSu Despacho.-\n\n"
        f"**Expediente:** {expediente}\n\n"
        f"Yo, {nombre or TODO + ': nombre]'}, en mi carácter de {intake.get('caracter') or TODO + ': apoderado / parte]'}, "
        f"ocurro ante su competente autoridad en el expediente de la referencia, y respetuosamente expongo:\n\n{body}\n\n"
        f"Es justicia que espero en {intake.get('ciudad') or TODO + ': ciudad]'}, a la fecha de su presentación.\n\n______________________\n{nombre or TODO + ': firma]'}\n"
    )


def _queries(intake: dict) -> list[str]:
    if intake.get("tipo", "demanda") == "diligencia":
        return [intake.get("solicitud", "")[:120], "actuaciones en el expediente diligencias ante el tribunal", "copias certificadas"]
    base = [
        "El libelo de la demanda deberá expresar",  # redacción literal del art. 340 CPC: el BM25 la encuentra de primera
        intake.get("materia", ""),
        intake.get("pretension", "")[:140],
        "estimación de la demanda cuantía competencia por el valor",
    ]
    if intake.get("demanda_danos"):
        base.append("indemnización de daños y perjuicios")
    return [q for q in base if q]


# Artículos que SIEMPRE deben estar en el contexto de una demanda, con independencia de la relevancia léxica.
PINNED = {"demanda": [("Código de Procedimiento Civil", "340"), ("Código de Procedimiento Civil", "174")]}


def _pin_articles(passages: list[Passage], kb: KnowledgeBase, tipo: str) -> list[Passage]:
    getter = getattr(kb.local, "get_article", None)
    pinned = [p for src, num in PINNED.get(tipo, []) if getter and (p := getter(src, num))]
    if not pinned:
        return passages
    seen = {(p.source, p.locator) for p in pinned}
    rest = [p for p in passages if (p.source, p.locator) not in seen][: max(0, 8 - len(pinned))]
    return [Passage(f"S{i}", p.source, p.locator, p.text, p.score, p.category, p.backend, p.meta) for i, p in enumerate(pinned + rest, 1)]


_FIGURES = re.compile(r"\b\d[\d\.,]{2,}\b")


def check_invented_figures(text: str, intake: dict) -> list[Issue]:
    """Cifras (montos, fechas, cédulas) que el modelo escribió y que no están en el dato del caso."""
    allowed = re.sub(r"\D", "", repr(intake))
    scrub = re.sub(r"\[S\d+\]", "", re.sub(r"\bart(?:[ií]culos?|s?\.)\s*[\d\.,\sy]+", "", text, flags=re.I))
    out = []
    for fig in set(_FIGURES.findall(scrub)):
        digits = re.sub(r"\D", "", fig)
        if digits and digits not in allowed:
            out.append(Issue("error", "CIFRA_NO_SUMINISTRADA", f"La cifra «{fig}» no figura en los datos del caso."))
    return out


async def run_civil(
    intake: dict,
    *,
    settings: Settings,
    llm: TextLLM,
    kb: KnowledgeBase | None = None,
    use_agent: bool = True,
    on_token: Callable[[str], None] | None = None,
) -> CivilResult:
    kb = kb or KnowledgeBase(settings, "civil")
    tipo = intake.get("tipo", "demanda")
    missing = check_intake(intake)
    task = f"{tipo}: {intake.get('materia', '')} {intake.get('pretension', '') or intake.get('solicitud', '')}"
    passages, notes = await agentic_retrieve(kb, settings, task, _queries(intake), max_total=8, use_agent=use_agent)
    passages = _pin_articles(passages, kb, tipo)

    system = SYSTEM_PROMPT_DILIGENCIA if tipo == "diligencia" else SYSTEM_PROMPT
    user = (
        f"DATO DEL CASO (única fuente de hechos):\n{_case_blob(intake)}\n\n"
        f"PASAJES NORMATIVOS (única fuente de derecho):\n{format_context(passages) or '(ninguno)'}\n"
    )
    text = await llm.generate(system, user, temperature=0.2, max_tokens=2200 if tipo == "demanda" else 700, on_token=on_token)

    issues = verify_citations(text, passages) + check_invented_figures(text, intake)
    if tipo == "diligencia":
        body = re.sub(r"^##\s*EXPOSICI[ÓO]N Y PETICI[ÓO]N\s*", "", text.strip(), flags=re.I)
        doc = render_diligencia(intake, body)
    else:
        doc = render_demanda_header(intake) + "\n" + text.strip() + "\n" + render_demanda_footer(intake)
    doc = render_references(doc, passages)
    if missing:
        doc += "\n---\n**Datos faltantes antes de presentar:**\n" + "\n".join(f"- {m}" for m in missing) + "\n"
    return CivilResult(doc, passages, missing, issues, notes)


def _case_blob(intake: dict) -> str:
    import json

    keep = {k: v for k, v in intake.items() if k not in {"tipo"}}
    return json.dumps(keep, ensure_ascii=False, indent=1)
