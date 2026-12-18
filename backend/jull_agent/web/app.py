"""Aplicación FastAPI local para JullEditor v5 (HU-1 a HU-4 + exportación .docx).

Conecta la interfaz web de operador jurídico/pericial/editorial con los módulos
deterministas y el motor JullAgent v5 sin añadir dependencias Node ni servicios externos.
"""

from __future__ import annotations

import json
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

from fastapi import FastAPI, File, Form, HTTPException, Query, UploadFile
from fastapi.responses import FileResponse, JSONResponse, Response
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel, Field

from backend.jull_agent import __version__
from backend.jull_agent.cli import PLANTILLA_DEMANDA, PLANTILLA_DILIGENCIA, _save, _slug
from backend.jull_agent.config import Settings
from backend.jull_agent.doctor import collect_doctor_report
from backend.jull_agent.docx_export import markdown_to_docx_bytes
from backend.jull_agent.forensics import analyze
from backend.jull_agent.llm import GraniteLLM, LLMError, TextLLM
from backend.jull_agent.modes.blog import fetch_source, run_blog
from backend.jull_agent.modes.civil import LIBELO_REQUISITOS, check_intake, run_civil
from backend.jull_agent.modes.forensic import run_forensic
from backend.jull_agent.retrieval import KnowledgeBase, Passage
from backend.jull_agent.verify import Issue

STATIC_DIR = Path(__file__).resolve().parent / "static"


class CivilValidateRequest(BaseModel):
    intake: dict[str, Any]


class CivilGenerateRequest(BaseModel):
    intake: dict[str, Any]
    use_agent: bool = True
    save: bool = True


class BlogGenerateRequest(BaseModel):
    url: str = ""
    source_text: str = ""
    source_title: str = ""
    source_url: str = ""
    author: str = "Equipo editorial"
    target_words: int = Field(default=1200, ge=150, le=5000)
    use_agent: bool = True
    save: bool = True


class DocxExportRequest(BaseModel):
    markdown: str
    title: str = "Borrador JullEditor"
    filename: str = ""


def _serialize_passage(p: Passage) -> dict[str, Any]:
    return {
        "pid": p.pid,
        "source": p.source,
        "locator": p.locator,
        "cite": p.cite(),
        "text": p.text,
        "score": p.score,
        "category": p.category,
        "backend": p.backend,
        "meta": p.meta,
    }


def _serialize_issue(issue: Issue) -> dict[str, str]:
    return {
        "severity": issue.severity,
        "code": issue.code,
        "message": issue.message,
        "formatted": str(issue),
    }


def _safe_upload_name(raw_name: str | None, idx: int) -> str:
    clean = Path(raw_name or f"evidencia_{idx}").name.strip()
    clean = clean.replace("..", "_")
    return clean or f"evidencia_{idx}"


def create_app(
    settings: Settings | None = None,
    llm_factory: Callable[[Settings], TextLLM] | None = None,
) -> FastAPI:
    app = FastAPI(
        title="JullEditor v5 — Estación Jurídica, Forense y Editorial",
        version=__version__,
        docs_url="/api/docs",
    )

    def get_settings() -> Settings:
        return settings or Settings.from_env()

    def get_llm(s: Settings) -> TextLLM:
        return llm_factory(s) if llm_factory else GraniteLLM(s)

    if STATIC_DIR.exists():
        app.mount("/static", StaticFiles(directory=str(STATIC_DIR)), name="static")

    @app.get("/", include_in_schema=False)
    async def index():
        index_file = STATIC_DIR / "index.html"
        if not index_file.exists():
            return JSONResponse({"service": "JullEditor v5", "version": __version__, "ui": "pending"})
        return FileResponse(index_file)

    # ---------- HU-1: Doctor con semáforo ----------
    @app.get("/api/doctor")
    async def api_doctor() -> dict[str, Any]:
        report = await collect_doctor_report(get_settings())
        return report.to_dict()

    # ---------- Consulta directa del corpus ----------
    @app.get("/api/corpus/search")
    async def api_corpus_search(
        q: str = Query(..., min_length=2, description="Consulta normativa o técnica"),
        mode: str = Query("civil", pattern="^(civil|forense|blog)$"),
        k: int = Query(6, ge=1, le=20),
    ) -> dict[str, Any]:
        s = get_settings()
        kb = KnowledgeBase(s, mode)
        passages = await kb.retrieve([q], k_per_query=k, max_total=k)
        return {
            "query": q,
            "mode": mode,
            "backend": kb.last_backend or "local",
            "notes": kb.notes,
            "passages": [_serialize_passage(p) for p in passages],
        }

    # ---------- HU-2: Civil (Art. 340 CPC) ----------
    @app.get("/api/civil/templates")
    async def api_civil_templates() -> dict[str, Any]:
        return {
            "demanda": PLANTILLA_DEMANDA,
            "diligencia": PLANTILLA_DILIGENCIA,
            "requisitos_art_340": [
                {"ordinal": num, "descripcion": desc} for num, desc, _ in LIBELO_REQUISITOS
            ],
        }

    @app.post("/api/civil/validate")
    async def api_civil_validate(req: CivilValidateRequest) -> dict[str, Any]:
        intake = req.intake or {}
        tipo = intake.get("tipo", "demanda")
        missing = check_intake(intake)
        ordinales = []
        if tipo == "demanda":
            for num, desc, check_fn in LIBELO_REQUISITOS:
                ordinales.append(
                    {
                        "ordinal": num,
                        "descripcion": desc,
                        "cumplido": bool(check_fn(intake)),
                    }
                )
        return {
            "tipo": tipo,
            "complete": len(missing) == 0,
            "missing": missing,
            "ordinales": ordinales,
        }

    @app.post("/api/civil/generate")
    async def api_civil_generate(req: CivilGenerateRequest) -> dict[str, Any]:
        s = get_settings()
        intake = req.intake or {}
        try:
            res = await run_civil(
                intake,
                settings=s,
                llm=get_llm(s),
                use_agent=req.use_agent,
            )
        except LLMError as exc:
            raise HTTPException(status_code=503, detail=str(exc)) from exc
        except ValueError as exc:
            raise HTTPException(status_code=400, detail=str(exc)) from exc

        saved_path = ""
        if req.save:
            name = f"{intake.get('tipo', 'demanda')}_{intake.get('materia', '') or intake.get('expediente', '') or 'borrador'}"
            target = _save(
                s,
                "civil",
                name,
                res.markdown,
                {
                    "faltantes": res.missing,
                    "avisos": [str(i) for i in res.issues],
                    "notas": res.notes,
                    "fuentes": [p.cite() for p in res.passages],
                },
            )
            saved_path = str(target)

        return {
            "ok": res.ok,
            "markdown": res.markdown,
            "missing": res.missing,
            "issues": [_serialize_issue(i) for i in res.issues],
            "notes": res.notes,
            "passages": [_serialize_passage(p) for p in res.passages],
            "saved_path": saved_path,
        }

    # ---------- HU-3: Forense (hechos deterministas + panel dividido) ----------
    @app.post("/api/forense/inspect")
    async def api_forense_inspect(
        files: list[UploadFile] = File(...),
        kind: str = Form("auto"),
    ) -> dict[str, Any]:
        if not files:
            raise HTTPException(status_code=400, detail="Debes adjuntar al menos un archivo para examinar.")
        facts_list: list[dict[str, Any]] = []
        with tempfile.TemporaryDirectory(prefix="jull_forense_") as tmp_dir:
            base = Path(tmp_dir)
            for idx, up in enumerate(files, 1):
                dest = base / _safe_upload_name(up.filename, idx)
                dest.write_bytes(await up.read())
                facts_list.append(analyze(dest, kind=kind))
        return {"count": len(facts_list), "facts": facts_list}

    @app.post("/api/forense/generate")
    async def api_forense_generate(
        files: list[UploadFile] = File(...),
        kind: str = Form("auto"),
        expediente: str = Form(""),
        solicitante: str = Form(""),
        objeto: str = Form(""),
        perito: str = Form(""),
        entrega: str = Form(""),
        save: bool = Form(True),
    ) -> dict[str, Any]:
        if not files:
            raise HTTPException(status_code=400, detail="Debes adjuntar al menos un archivo de evidencia.")
        s = get_settings()
        intake = {
            "expediente": expediente.strip(),
            "solicitante": solicitante.strip(),
            "objeto": objeto.strip(),
            "perito": perito.strip(),
            "entrega": entrega.strip(),
        }
        with tempfile.TemporaryDirectory(prefix="jull_forense_") as tmp_dir:
            base = Path(tmp_dir)
            paths: list[Path] = []
            for idx, up in enumerate(files, 1):
                dest = base / _safe_upload_name(up.filename, idx)
                dest.write_bytes(await up.read())
                paths.append(dest)
            try:
                res = await run_forensic(
                    paths,
                    intake=intake,
                    settings=s,
                    llm=get_llm(s),
                    kind=kind,
                )
            except LLMError as exc:
                raise HTTPException(status_code=503, detail=str(exc)) from exc
            except ValueError as exc:
                raise HTTPException(status_code=400, detail=str(exc)) from exc

        saved_path = ""
        if save:
            first_stem = Path(_safe_upload_name(files[0].filename, 1)).stem
            target = _save(
                s,
                "forense",
                f"Informe_forense_{first_stem}",
                res.markdown,
                {
                    "hechos": res.facts,
                    "avisos": [str(i) for i in res.issues],
                    "notas": res.notes,
                    "fuentes": [p.cite() for p in res.passages],
                },
            )
            saved_path = str(target)

        return {
            "ok": res.ok,
            "markdown": res.markdown,
            "facts": res.facts,
            "issues": [_serialize_issue(i) for i in res.issues],
            "notes": res.notes,
            "passages": [_serialize_passage(p) for p in res.passages],
            "saved_path": saved_path,
        }

    # ---------- Modo Blog (SEO -> Astro + verificación) ----------
    @app.post("/api/blog/generate")
    async def api_blog_generate(req: BlogGenerateRequest) -> dict[str, Any]:
        s = get_settings()
        text = req.source_text.strip()
        title = req.source_title.strip()
        source_url = req.source_url.strip()

        if not text:
            if not req.url.strip():
                raise HTTPException(status_code=400, detail="Proporciona una URL pública o pega el texto fuente.")
            if s.air_gapped:
                raise HTTPException(
                    status_code=400,
                    detail="Modo air-gapped activo: la extracción desde URLs externas está deshabilitada. Usa texto local.",
                )
            try:
                fetched = await fetch_source(req.url.strip())
            except Exception as exc:
                raise HTTPException(status_code=400, detail=f"No se pudo extraer la URL: {exc}") from exc
            text = fetched["text"]
            title = title or fetched.get("title", "")
            source_url = source_url or fetched.get("url", req.url.strip())

        if len(text.split()) < 20:
            raise HTTPException(status_code=400, detail="El texto fuente es demasiado breve (mínimo 20 palabras).")

        try:
            res = await run_blog(
                source_text=text,
                source_title=title,
                source_url=source_url,
                settings=s,
                llm=get_llm(s),
                author=req.author,
                target_words=req.target_words,
                use_agent=req.use_agent,
            )
        except LLMError as exc:
            raise HTTPException(status_code=503, detail=str(exc)) from exc

        saved_path = ""
        if req.save:
            target = _save(
                s,
                "blog",
                res.plan.title,
                res.markdown,
                {
                    "plan": res.plan.model_dump(),
                    "metricas": res.audit,
                    "avisos": [str(i) for i in res.issues],
                    "notas": res.notes,
                },
            )
            saved_path = str(target)

        return {
            "ok": res.ok,
            "markdown": res.markdown,
            "plan": res.plan.model_dump(),
            "audit": res.audit,
            "issues": [_serialize_issue(i) for i in res.issues],
            "notes": res.notes,
            "passages": [_serialize_passage(p) for p in res.passages],
            "saved_path": saved_path,
        }

    # ---------- Exportación .docx para firma ----------
    @app.post("/api/export/docx")
    async def api_export_docx(req: DocxExportRequest) -> Response:
        import unicodedata
        from urllib.parse import quote

        if not req.markdown.strip():
            raise HTTPException(status_code=400, detail="El contenido Markdown está vacío.")
        docx_bytes = markdown_to_docx_bytes(req.markdown, title=req.title)
        raw_name = req.filename.strip() or req.title.strip() or "borrador_julleditor"
        safe_stem = _slug(Path(raw_name).stem)
        ascii_stem = (
            unicodedata.normalize("NFKD", safe_stem).encode("ascii", "ignore").decode("ascii").strip("._- ")
            or "borrador_julleditor"
        )
        utf8_quoted = quote(f"{safe_stem}.docx")
        headers = {
            "Content-Disposition": f"attachment; filename=\"{ascii_stem}.docx\"; filename*=UTF-8''{utf8_quoted}"
        }
        return Response(
            content=docx_bytes,
            media_type="application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            headers=headers,
        )

    # ---------- Historial de borradores generados ----------
    @app.get("/api/history")
    async def api_history() -> dict[str, Any]:
        s = get_settings()
        items: list[dict[str, Any]] = []
        if s.output_dir.exists():
            for mode in ("civil", "forense", "blog"):
                folder = s.output_dir / mode
                if not folder.exists():
                    continue
                for md_path in sorted(folder.glob("*.md"), key=lambda p: p.stat().st_mtime, reverse=True)[:30]:
                    report_path = md_path.with_suffix(".informe.json")
                    meta: dict[str, Any] = {}
                    if report_path.exists():
                        try:
                            meta = json.loads(report_path.read_text(encoding="utf-8"))
                        except (OSError, ValueError):
                            meta = {}
                    items.append(
                        {
                            "mode": mode,
                            "name": md_path.name,
                            "stem": md_path.stem,
                            "mtime": int(md_path.stat().st_mtime),
                            "size_bytes": md_path.stat().st_size,
                            "avisos_count": len(meta.get("avisos", [])),
                        }
                    )
        items.sort(key=lambda x: x["mtime"], reverse=True)
        return {"items": items[:50]}

    @app.get("/api/history/{mode}/{filename}")
    async def api_history_item(mode: str, filename: str) -> dict[str, Any]:
        if mode not in {"civil", "forense", "blog"}:
            raise HTTPException(status_code=400, detail="Modo inválido.")
        s = get_settings()
        safe_name = Path(filename).name
        target = (s.output_dir / mode / safe_name).resolve()
        allowed_root = (s.output_dir / mode).resolve()
        if not str(target).startswith(str(allowed_root)) or not target.exists():
            raise HTTPException(status_code=404, detail="Documento no encontrado.")
        report_path = target.with_suffix(".informe.json")
        report_data = {}
        if report_path.exists():
            try:
                report_data = json.loads(report_path.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                report_data = {}
        return {
            "mode": mode,
            "name": target.name,
            "markdown": target.read_text(encoding="utf-8"),
            "report": report_data,
        }

    return app
