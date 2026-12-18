"""CLI de JullAgent. Uso: python -m backend.jull_agent <comando> …"""

from __future__ import annotations

import argparse
import asyncio
import json
import re
import sys
from pathlib import Path

from backend.jull_agent import __version__
from backend.jull_agent.config import Settings
from backend.jull_agent.llm import GraniteLLM, LLMError

PLANTILLA_DEMANDA = {
    "tipo": "demanda",
    "materia": "Cumplimiento de contrato",
    "tribunal": "Juzgado ___ de Primera Instancia en lo Civil, Mercantil y del Tránsito de la Circunscripción Judicial ___",
    "demandante": {"nombre": "", "cedula": "", "domicilio": "", "persona_juridica": False, "registro": ""},
    "demandado": {"nombre": "", "cedula": "", "domicilio": "", "persona_juridica": False, "registro": ""},
    "apoderado": {"nombre": "", "inpreabogado": "", "poder_consignado": False},
    "hechos": ["Hecho 1 tal como ocurrió, con fechas y montos reales.", "Hecho 2."],
    "pretension": "Que el demandado cumpla … / que se condene a …",
    "demanda_danos": False,
    "detalle_danos": "",
    "cuantia": "Estimo la demanda en ___",
    "instrumentos": ["Contrato de ___ de fecha ___"],
    "pruebas": "",
    "domicilio_procesal": "",
    "ciudad": "",
}
PLANTILLA_DILIGENCIA = {
    "tipo": "diligencia",
    "tribunal": "Juzgado ___",
    "expediente": "",
    "caracter": "apoderado judicial de la parte ___",
    "firmante": {"nombre": ""},
    "solicitud": "Solicito copia certificada de ___ / que se fije oportunidad para ___",
    "ciudad": "",
}


def _slug(text: str) -> str:
    return re.sub(r"[^A-Za-z0-9áéíóúñÁÉÍÓÚÑ ._-]+", "", text).strip().replace(" ", "_")[:90] or "documento"


def _save(settings: Settings, folder: str, name: str, markdown: str, report: dict, *, export_docx: bool = False) -> Path:
    out_dir = settings.output_dir / folder
    out_dir.mkdir(parents=True, exist_ok=True)
    target = out_dir / f"{_slug(name)}.md"
    target.write_text(markdown, encoding="utf-8")
    target.with_suffix(".informe.json").write_text(json.dumps(report, ensure_ascii=False, indent=2, default=str), encoding="utf-8")
    if export_docx:
        from backend.jull_agent.docx_export import save_docx

        save_docx(markdown, target.with_suffix(".docx"), title=name)
    return target


def _print_issues(issues) -> None:
    for issue in issues:
        print(f"  {issue}")


async def cmd_doctor(settings: Settings, *, as_json: bool = False) -> int:
    from backend.jull_agent.doctor import collect_doctor_report

    report = await collect_doctor_report(settings)
    if as_json:
        print(json.dumps(report.to_dict(), ensure_ascii=False, indent=2))
        return 1 if report.critical_failures else 0

    print(f"JullAgent {__version__} · modelo: {settings.model} · air-gapped: {settings.air_gapped}")
    icons = {"ok": "  [OK] ", "warn": "  [!!] ", "error": "  [!!] ", "info": "  [--] "}
    for check in report.checks:
        prefix = icons.get(check.status, "  [--] ")
        suffix = f" -> {check.remediation}" if check.remediation and check.status in {"warn", "error"} else ""
        print(f"{prefix}{check.label}: {check.detail}{suffix}")
    return 1 if report.critical_failures else 0


async def cmd_blog(args, settings: Settings) -> int:
    from backend.jull_agent.modes.blog import fetch_source, run_blog

    if args.url:
        src = await fetch_source(args.url)
        text, title, url = src["text"], src.get("title", ""), src["url"]
    else:
        path = Path(args.archivo)
        text, title, url = path.read_text(encoding="utf-8"), path.stem, args.fuente_url or ""
    res = await run_blog(
        source_text=text,
        source_title=title,
        source_url=url,
        settings=settings,
        llm=GraniteLLM(settings),
        author=args.autor,
        target_words=args.palabras,
        use_agent=not args.sin_agente,
        on_token=(lambda t: print(t, end="", flush=True)) if args.stream else None,
    )
    target = _save(
        settings,
        "blog",
        res.plan.title,
        res.markdown,
        {
            "plan": res.plan.model_dump(),
            "metricas": res.audit,
            "avisos": [str(i) for i in res.issues],
            "notas": res.notes,
        },
        export_docx=args.docx,
    )
    print(f"\n\nGuardado: {target}\nMétricas: {res.audit}")
    if args.docx:
        print(f"Exportado Word: {target.with_suffix('.docx')}")
    _print_issues(res.issues)
    return 0 if res.ok else 2


async def cmd_forense(args, settings: Settings) -> int:
    from backend.jull_agent.modes.forensic import run_forensic

    intake = {
        "expediente": args.expediente,
        "solicitante": args.solicitante,
        "objeto": args.objeto,
        "perito": args.perito,
        "entrega": args.entrega,
    }
    res = await run_forensic(
        [Path(p) for p in args.archivos],
        intake=intake,
        settings=settings,
        llm=GraniteLLM(settings),
        kind=args.tipo,
    )
    name = f"Informe_forense_{Path(args.archivos[0]).stem}"
    target = _save(
        settings,
        "forense",
        name,
        res.markdown,
        {
            "hechos": res.facts,
            "avisos": [str(i) for i in res.issues],
            "notas": res.notes,
            "fuentes": [p.cite() for p in res.passages],
        },
        export_docx=args.docx,
    )
    print(f"Guardado: {target}")
    if args.docx:
        print(f"Exportado Word: {target.with_suffix('.docx')}")
    _print_issues(res.issues)
    return 0 if res.ok else 2


async def cmd_civil(args, settings: Settings) -> int:
    from backend.jull_agent.modes.civil import run_civil

    intake = json.loads(Path(args.datos).read_text(encoding="utf-8"))
    res = await run_civil(intake, settings=settings, llm=GraniteLLM(settings), use_agent=not args.sin_agente)
    name = f"{intake.get('tipo', 'demanda')}_{intake.get('materia', '') or intake.get('expediente', '')}"
    target = _save(
        settings,
        "civil",
        name,
        res.markdown,
        {
            "faltantes": res.missing,
            "avisos": [str(i) for i in res.issues],
            "notas": res.notes,
            "fuentes": [p.cite() for p in res.passages],
        },
        export_docx=args.docx,
    )
    print(f"Guardado: {target}")
    if args.docx:
        print(f"Exportado Word: {target.with_suffix('.docx')}")
    if res.missing:
        print("Datos faltantes:")
        for m in res.missing:
            print(f"  - {m}")
    _print_issues(res.issues)
    return 0 if res.ok else 2


async def cmd_indexar(settings: Settings) -> int:
    from backend.jull_agent.retrieval.openrag_client import OpenRAGUnavailable, ingest_corpus

    if not settings.openrag_enabled:
        print("Define OPENRAG_URL y OPENRAG_API_KEY (ver .env.agent.example).")
        return 1
    try:
        print(await ingest_corpus(settings))
    except OpenRAGUnavailable as exc:
        print(exc)
        return 1
    return 0


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="jull_agent", description="Agente editorial, forense y civil (BeeAI + OpenRAG + Granite).")
    sub = p.add_subparsers(dest="cmd", required=True)
    doc_p = sub.add_parser("doctor", help="Diagnóstico del entorno")
    doc_p.add_argument("--json", action="store_true", help="Imprimir diagnóstico en formato JSON")
    sub.add_parser("indexar", help="Sube el corpus a OpenRAG")

    w = sub.add_parser("web", help="Inicia la estación web local (FastAPI)")
    w.add_argument("--host", default="127.0.0.1")
    w.add_argument("--port", type=int, default=8000)

    b = sub.add_parser("blog", help="Recrear un artículo con SEO para Astro")
    g = b.add_mutually_exclusive_group(required=True)
    g.add_argument("--url")
    g.add_argument("--archivo")
    b.add_argument("--fuente-url", default="")
    b.add_argument("--autor", default="Equipo editorial")
    b.add_argument("--palabras", type=int, default=1200)
    b.add_argument("--sin-agente", action="store_true")
    b.add_argument("--stream", action="store_true")
    b.add_argument("--docx", action="store_true", help="Exportar también copia en formato .docx")

    f = sub.add_parser("forense", help="Informe técnico forense de audio/imagen/captura/WhatsApp")
    f.add_argument("archivos", nargs="+")
    f.add_argument("--tipo", default="auto")
    for flag in ("expediente", "solicitante", "objeto", "perito", "entrega"):
        f.add_argument(f"--{flag}", default="")
    f.add_argument("--docx", action="store_true", help="Exportar también copia en formato .docx para firma")

    c = sub.add_parser("civil", help="Demanda o diligencia civil venezolana desde un JSON de datos")
    c.add_argument("--datos", required=True)
    c.add_argument("--sin-agente", action="store_true")
    c.add_argument("--docx", action="store_true", help="Exportar también copia en formato .docx para firma")

    t = sub.add_parser("plantilla", help="Imprime la plantilla JSON de datos del caso")
    t.add_argument("tipo", choices=["demanda", "diligencia"])
    return p


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    if args.cmd == "plantilla":
        print(json.dumps(PLANTILLA_DEMANDA if args.tipo == "demanda" else PLANTILLA_DILIGENCIA, ensure_ascii=False, indent=2))
        return 0
    if args.cmd == "web":
        import uvicorn

        uvicorn.run("backend.jull_agent.web.app:create_app", factory=True, host=args.host, port=args.port)
        return 0
    settings = Settings.from_env()
    handlers = {
        "doctor": lambda: cmd_doctor(settings, as_json=args.json),
        "indexar": lambda: cmd_indexar(settings),
        "blog": lambda: cmd_blog(args, settings),
        "forense": lambda: cmd_forense(args, settings),
        "civil": lambda: cmd_civil(args, settings),
    }
    try:
        return asyncio.run(handlers[args.cmd]())
    except (LLMError, FileNotFoundError, ValueError) as exc:
        print(f"Error: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
