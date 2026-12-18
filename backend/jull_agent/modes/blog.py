"""Modo 1: recrear un artículo de otro blog con SEO profesional → Markdown listo para Astro.

Flujo: fuente (URL segura o archivo) → plan SEO (salida estructurada) → [contexto normativo si aplica]
→ redacción → auditoría determinista (SEO + similitud + citas) → UNA pasada de reparación → ensamblado.

Cuidado ético/legal: reescribir un artículo ajeno es obra derivada. Por eso se mide la similitud literal con la
fuente, se bloquea por encima del umbral y se añade atribución con enlace. No sustituye el criterio editorial.
"""

from __future__ import annotations

import asyncio
import json
import os
import re
import unicodedata
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import date
from urllib.parse import urljoin, urlparse

from pydantic import BaseModel, Field

from backend.jull_agent.agents import agentic_retrieve
from backend.jull_agent.config import Settings
from backend.jull_agent.llm import TextLLM
from backend.jull_agent.retrieval import KnowledgeBase, Passage, format_context
from backend.jull_agent.verify import Issue, has_errors, similarity_report, verify_citations

MAX_BYTES = 3 * 1024 * 1024
MAX_REDIRECTS = 4
CLICHES = ["es importante destacar", "cabe señalar", "en conclusión,", "es fundamental mencionar", "como modelo de lenguaje", "en el vertiginoso mundo"]


class BlogPlan(BaseModel):
    """Plan SEO producido por el modelo (salida estructurada)."""

    primary_keyword: str = Field(description="Palabra clave principal, 2-4 palabras, en español")
    secondary_keywords: list[str] = Field(default_factory=list, description="3 a 6 palabras clave relacionadas")
    search_intent: str = Field(default="informacional", description="informacional, comparativa, transaccional o navegacional")
    title: str = Field(description="Título SEO de 50 a 60 caracteres que contenga la palabra clave")
    description: str = Field(description="Meta descripción de 145 a 160 caracteres con la palabra clave")
    outline: list[str] = Field(description="4 a 6 títulos H2, en orden")
    faq: list[str] = Field(default_factory=list, description="3 preguntas frecuentes reales de los lectores")
    legal_relevant: bool = Field(default=False, description="True si el tema exige citar normativa venezolana")
    legal_queries: list[str] = Field(default_factory=list, description="Consultas para buscar esa normativa")


@dataclass
class BlogResult:
    markdown: str
    plan: BlogPlan
    audit: dict
    issues: list[Issue] = field(default_factory=list)
    passages: list[Passage] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)

    @property
    def ok(self) -> bool:
        return not has_errors(self.issues)


# ---------- Fuente ----------
async def fetch_source(url: str) -> dict:
    """Descarga segura: valida cada salto (SSRF), verifica TLS, limita tamaño y tipo de contenido.

    Reutiliza `is_safe_url` y el extractor de `backend.scraper`.
    """
    if os.getenv("JULLEDITOR_AIR_GAPPED", "").strip().lower() in {"1", "true", "yes", "on"}:
        raise ValueError("Modo air-gapped activo: la descarga de URLs externas está bloqueada.")
    try:
        import httpx
        from backend.scraper import is_safe_url, parse_html_to_clean_article
    except ImportError as exc:
        raise RuntimeError("Falta backend.scraper/httpx: usa --archivo con el texto de la fuente.") from exc

    current = url.strip()
    if not current.startswith(("http://", "https://")):
        current = "https://" + current
    headers = {"User-Agent": "JullEditor/5 (+lectura editorial)", "Accept": "text/html,application/xhtml+xml"}
    async with httpx.AsyncClient(timeout=httpx.Timeout(connect=8, read=20, write=5, pool=10), follow_redirects=False) as client:
        for _ in range(MAX_REDIRECTS + 1):
            if not await asyncio.to_thread(is_safe_url, current):
                raise ValueError("URL rechazada: apunta a una dirección interna o no permitida.")
            async with client.stream("GET", current, headers=headers) as resp:
                if resp.is_redirect:
                    current = urljoin(current, resp.headers.get("location", ""))
                    continue
                resp.raise_for_status()
                if "html" not in resp.headers.get("content-type", "").lower():
                    raise ValueError("La URL no devuelve una página HTML.")
                body = bytearray()
                async for chunk in resp.aiter_bytes():
                    body.extend(chunk)
                    if len(body) > MAX_BYTES:
                        raise ValueError("La página supera el tamaño máximo permitido (3 MB).")
                html = body.decode(resp.encoding or "utf-8", errors="ignore")
                return parse_html_to_clean_article(html, current)
    raise ValueError("Demasiadas redirecciones.")


# ---------- Utilidades SEO ----------
def slugify(text: str, max_len: int = 60) -> str:
    text = unicodedata.normalize("NFD", text.lower())
    text = "".join(c for c in text if unicodedata.category(c) != "Mn")
    text = re.sub(r"[^a-z0-9]+", "-", text).strip("-")
    return text[:max_len].rstrip("-")


def heuristic_plan(source_title: str, source_text: str) -> BlogPlan:
    """Plan de emergencia sin LLM: mantiene el flujo vivo si la salida estructurada falla."""
    words = [w for w in re.findall(r"[a-záéíóúñ]{5,}", source_text.lower())]
    common = [w for w, _ in sorted(((w, words.count(w)) for w in set(words)), key=lambda t: -t[1])[:2]]
    kw = " ".join(common) or (source_title.lower()[:30] or "tema")
    title = (source_title or kw.title())[:60]
    return BlogPlan(primary_keyword=kw, title=title, description=(f"Guía clara sobre {kw}: qué es, cómo aplicarlo y qué errores evitar. Revisa los puntos clave.")[:160],
                    outline=["Qué es y por qué importa", "Cómo funciona en la práctica", "Errores frecuentes", "Cómo empezar"], faq=[f"¿Qué es {kw}?", f"¿Cómo se aplica {kw}?", f"¿Qué errores evitar con {kw}?"])


def split_frontmatter_body(md: str) -> tuple[str, str]:
    m = re.match(r"\A---\n.*?\n---\n", md, re.S)
    return (m.group(0), md[m.end():]) if m else ("", md)


def yaml_str(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)  # JSON es YAML válido: sin sorpresas con ':' ni comillas


def build_frontmatter(plan: BlogPlan, *, source_url: str, author: str, lang: str = "es") -> str:
    date_field = os.getenv("JULL_FM_DATE_FIELD", "").strip() or "pubDate"  # Astro (plantilla blog) usa pubDate; ajusta a tu esquema
    tags = [t for t in dict.fromkeys([plan.primary_keyword, *plan.secondary_keywords]) if t][:6]
    lines = [
        "---",
        f"title: {yaml_str(plan.title)}",
        f"description: {yaml_str(plan.description)}",
        f"{date_field}: {date.today().isoformat()}",
        f"author: {yaml_str(author)}",
        f"tags: {json.dumps(tags, ensure_ascii=False)}",
        f"keywords: {json.dumps([plan.primary_keyword, *plan.secondary_keywords], ensure_ascii=False)}",
        f"lang: {yaml_str(lang)}",
        f"slug: {yaml_str(slugify(plan.title))}",
    ]
    if source_url:
        lines.append(f"sourceUrl: {yaml_str(source_url)}")
    lines += ["draft: true", "---", ""]
    return "\n".join(lines)


# ---------- Auditoría determinista ----------
def audit_seo(plan: BlogPlan, body: str, *, target_words: int, source_url: str = "") -> tuple[dict, list[Issue]]:
    issues: list[Issue] = []
    kw = plan.primary_keyword.lower().strip()
    text = re.sub(r"[#>*`_\[\]\(\)|]", " ", body)
    words = re.findall(r"\w+", text.lower())
    n = len(words)
    first100 = " ".join(words[:100])
    h1 = re.findall(r"(?m)^#\s+.+$", body)
    h2 = re.findall(r"(?m)^##\s+(.+)$", body)
    h3 = re.findall(r"(?m)^###\s+(.+)$", body)
    kw_count = len(re.findall(re.escape(kw), " ".join(words))) if kw else 0
    density = round(100 * kw_count * max(1, len(kw.split())) / n, 2) if n else 0.0

    def add(sev: str, code: str, msg: str) -> None:
        issues.append(Issue(sev, code, msg))

    t, d = len(plan.title), len(plan.description)
    if t > 70 or t < 25:
        add("error", "TITULO_LONGITUD", f"Título de {t} caracteres (ideal 50-60).")
    elif not 45 <= t <= 65:
        add("warn", "TITULO_LONGITUD", f"Título de {t} caracteres (ideal 50-60).")
    if d > 170 or d < 90:
        add("error", "DESCRIPCION_LONGITUD", f"Meta descripción de {d} caracteres (ideal 145-160).")
    elif not 140 <= d <= 160:
        add("warn", "DESCRIPCION_LONGITUD", f"Meta descripción de {d} caracteres (ideal 145-160).")
    if kw and kw not in plan.title.lower():
        add("warn", "KW_EN_TITULO", "La palabra clave principal no aparece en el título.")
    if kw and kw not in plan.description.lower():
        add("warn", "KW_EN_DESCRIPCION", "La palabra clave principal no aparece en la meta descripción.")
    if kw and kw not in first100:
        add("warn", "KW_PRIMERAS_100", "La palabra clave no aparece en las primeras 100 palabras.")
    if h1:
        add("error", "H1_EN_CUERPO", "El cuerpo contiene un H1; en Astro el título lo pinta el layout desde el frontmatter.")
    if len(h2) < 3:
        add("error", "POCOS_H2", f"Sólo {len(h2)} encabezados H2 (mínimo 3).")
    if kw and not any(kw in h.lower() for h in h2):
        add("warn", "KW_EN_H2", "Ningún H2 contiene la palabra clave principal.")
    if n and not 0.4 <= density <= 2.5:
        add("warn", "DENSIDAD_KW", f"Densidad de palabra clave {density}% (rango orientativo 0.5-2.5%).")
    if target_words and not 0.75 * target_words <= n <= 1.35 * target_words:
        add("warn", "EXTENSION", f"{n} palabras frente a objetivo de {target_words}.")
    long_paras = [p for p in re.split(r"\n\s*\n", body) if not p.lstrip().startswith(("#", "-", "*", ">", "|", "1.")) and len(p.split()) > 130]
    if long_paras:
        add("warn", "PARRAFOS_LARGOS", f"{len(long_paras)} párrafo(s) de más de 130 palabras.")
    faq_q = [q for q in h3 if q.strip().endswith("?")]
    if len(faq_q) < 3:
        add("warn", "FAQ", f"{len(faq_q)} preguntas frecuentes como H3 con '?' (mínimo 3).")
    if source_url and source_url not in body:
        add("warn", "SIN_ATRIBUCION", "El texto no enlaza la fuente original.")
    for c in CLICHES:
        if c in body.lower():
            add("warn", "MULETILLA", f"Muletilla de IA detectada: «{c}».")
    metrics = {"palabras": n, "h2": len(h2), "h3": len(h3), "densidad_kw_pct": density, "titulo_chars": t, "descripcion_chars": d,
               "tiempo_lectura_min": max(1, round(n / 200))}
    return metrics, issues


# ---------- Prompts ----------
PLAN_SYSTEM = """Eres un editor SEO senior de blogs en español. Analiza la fuente y devuelve un plan para un artículo NUEVO, con enfoque propio.
El título debe tener 50-60 caracteres y la meta descripción 145-160, ambos con la palabra clave principal. Marca legal_relevant=true sólo si el tema
requiere citar leyes venezolanas (derecho, evidencia digital, ciberseguridad con implicaciones legales)."""

WRITE_SYSTEM = """Eres un redactor editorial en español (tono claro, técnico y cercano). Escribe un artículo NUEVO en Markdown.
REGLAS:
1. Reescribe con tus propias palabras y estructura nueva; NO copies frases de la fuente. Conserva sus hechos y cifras tal cual; no inventes estadísticas, citas ni nombres.
2. NO uses H1 (el título va en el frontmatter). Empieza con 2-3 líneas que respondan directamente la pregunta central e incluyan la palabra clave principal en las primeras 100 palabras.
3. Usa los H2 del esquema, en orden, con H3 si aportan. Párrafos de 2-4 oraciones. Listas sólo cuando ayuden a escanear.
4. Cierra con «## Preguntas frecuentes» con las preguntas dadas como H3 terminados en «?» y respuestas de 2-3 oraciones, y luego «## Conclusión».
5. Si recibes PASAJES NORMATIVOS, cita las normas sólo como [S1], [S2]… y nunca cites una norma que no esté allí. Si no hay pasajes, no cites leyes.
6. Incluye un enlace a la fuente original con el texto «Fuente original» si se te da la URL.
7. Prohibido: «es importante destacar», «cabe señalar», «en conclusión,», «en el vertiginoso mundo». Devuelve SOLO el Markdown del cuerpo."""


def _write_user(plan: BlogPlan, source_title: str, source_text: str, source_url: str, passages: list[Passage], target_words: int) -> str:
    return (
        f"PALABRA CLAVE PRINCIPAL: {plan.primary_keyword}\nSECUNDARIAS: {', '.join(plan.secondary_keywords)}\n"
        f"EXTENSIÓN OBJETIVO: ~{target_words} palabras\nESQUEMA H2: {json.dumps(plan.outline, ensure_ascii=False)}\n"
        f"PREGUNTAS FAQ: {json.dumps(plan.faq, ensure_ascii=False)}\nURL FUENTE: {source_url or '(texto local)'}\n\n"
        f"PASAJES NORMATIVOS:\n{format_context(passages) if passages else '(sin pasajes: no cites leyes)'}\n\n"
        f"FUENTE «{source_title}»:\n{source_text[:12000]}"
    )


async def run_blog(
    *,
    source_text: str,
    source_title: str = "",
    source_url: str = "",
    settings: Settings,
    llm: TextLLM,
    kb: KnowledgeBase | None = None,
    author: str = "Equipo editorial",
    target_words: int = 1200,
    use_agent: bool = True,
    on_token: Callable[[str], None] | None = None,
) -> BlogResult:
    notes: list[str] = []
    try:
        plan = await llm.structured(PLAN_SYSTEM, f"TÍTULO FUENTE: {source_title}\n\nTEXTO:\n{source_text[:9000]}", BlogPlan)
    except Exception as exc:
        notes.append(f"Plan SEO por heurística ({type(exc).__name__}); revisa título y descripción.")
        plan = heuristic_plan(source_title, source_text)

    passages: list[Passage] = []
    if plan.legal_relevant:
        kb = kb or KnowledgeBase(settings, "blog")
        passages, kb_notes = await agentic_retrieve(kb, settings, f"{plan.title}. {plan.primary_keyword}", plan.legal_queries or [plan.primary_keyword], max_total=6, use_agent=use_agent)
        notes += kb_notes

    body = await llm.generate(WRITE_SYSTEM, _write_user(plan, source_title, source_text, source_url, passages, target_words),
                              temperature=0.5, max_tokens=4000, on_token=on_token)

    def evaluate(text: str) -> tuple[dict, list[Issue]]:
        metrics, issues = audit_seo(plan, text, target_words=target_words, source_url=source_url)
        sim = similarity_report(source_text, text)
        metrics["copied_ratio"] = sim["copied_ratio"]
        if sim["verdict"] != "ok":
            issues.append(Issue(sim["verdict"], "SIMILITUD_FUENTE", f"{sim['copied_ratio']:.0%} de las secuencias de {sim['ngram']} palabras coinciden literalmente con la fuente."))
        issues += verify_citations(text, passages, require_pid_on_articles=False)
        return metrics, issues

    metrics, issues = evaluate(body)
    blocking = [i for i in issues if i.severity == "error"]
    if blocking:  # una sola pasada de reparación: más iteraciones con un 8B tienden a empeorar el texto
        fix = "Corrige SOLO estos problemas y devuelve el Markdown completo:\n" + "\n".join(f"- {i}" for i in issues if i.severity != "ok")
        body = await llm.generate(WRITE_SYSTEM, f"{fix}\n\nBORRADOR ACTUAL:\n{body}\n\nFUENTE (para no copiarla):\n{source_text[:6000]}", temperature=0.4, max_tokens=4000)
        metrics, issues = evaluate(body)
        notes.append("Se aplicó una pasada de reparación automática.")

    if source_url and source_url not in body:
        host = urlparse(source_url).netloc or source_url
        body = body.rstrip() + f"\n\n---\n\n*Artículo elaborado a partir de [Fuente original]({source_url}) ({host}); contenido reescrito y verificado editorialmente.*\n"
        metrics, issues = evaluate(body)

    front = build_frontmatter(plan, source_url=source_url, author=author)
    return BlogResult(front + body.strip() + "\n", plan, metrics, issues, passages, notes)
