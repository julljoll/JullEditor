"""Diagnóstico estructurado del entorno JullAgent v5 (reutilizado por CLI `doctor` y Web UI HU-1)."""

from __future__ import annotations

import importlib.metadata as md
import shutil
import sys
from dataclasses import asdict, dataclass, field

import httpx

from backend.jull_agent import __version__
from backend.jull_agent.config import EMBEDDING_MODEL, Settings
from backend.jull_agent.retrieval import LocalCorpusRetriever
from backend.jull_agent.retrieval.openrag_client import OpenRAGRetriever, OpenRAGUnavailable


@dataclass(frozen=True)
class DoctorCheck:
    key: str
    label: str
    status: str  # 'ok' | 'warn' | 'error' | 'info'
    detail: str
    critical: bool = False
    remediation: str = ""


@dataclass
class DoctorReport:
    version: str
    model: str
    ollama_url: str
    air_gapped: bool
    openrag_enabled: bool
    overall_status: str  # 'ok' | 'degraded' | 'critical'
    checks: list[DoctorCheck] = field(default_factory=list)
    corpus_stats: dict = field(default_factory=dict)
    ollama_models: list[str] = field(default_factory=list)

    @property
    def critical_failures(self) -> int:
        return sum(1 for c in self.checks if c.critical and c.status == "error")

    def to_dict(self) -> dict:
        data = asdict(self)
        data["critical_failures"] = self.critical_failures
        return data


async def collect_doctor_report(settings: Settings) -> DoctorReport:
    """Evalúa todos los componentes locales y opcionales sin lanzar excepciones fatales."""
    checks: list[DoctorCheck] = []
    corpus_stats: dict = {"chunks": 0, "sources": 0, "path": str(settings.corpus_dir)}
    ollama_models: list[str] = []

    # 1. Versión de Python
    py_ok = (3, 11) <= sys.version_info[:2] <= (3, 13)
    py_ver = f"{sys.version_info.major}.{sys.version_info.minor}.{sys.version_info.micro}"
    checks.append(
        DoctorCheck(
            key="python",
            label="Intérprete Python",
            status="ok" if py_ok else "error",
            detail=f"Python {py_ver} (beeai-framework exige 3.11–3.13)",
            critical=True,
            remediation="" if py_ok else "uv venv --python 3.12 .venv",
        )
    )

    # 2. BeeAI Framework
    try:
        bee_ver = md.version("beeai-framework")
        checks.append(DoctorCheck(key="beeai", label="BeeAI Framework", status="ok", detail=f"beeai-framework {bee_ver}"))
    except md.PackageNotFoundError:
        checks.append(
            DoctorCheck(
                key="beeai",
                label="BeeAI Framework",
                status="error",
                detail="beeai-framework no instalado",
                critical=True,
                remediation="uv pip install -r requirements-agent.txt",
            )
        )

    # 3. Ollama + Modelo Granite
    try:
        async with httpx.AsyncClient(timeout=5.0) as client:
            resp = await client.get(f"{settings.ollama_url}/api/tags")
            resp.raise_for_status()
            tags = resp.json().get("models", [])
        ollama_models = [m.get("name", "") for m in tags if m.get("name")]
        checks.append(
            DoctorCheck(
                key="ollama",
                label="Servidor Ollama",
                status="ok",
                detail=f"Ollama activo en {settings.ollama_url} ({len(ollama_models)} modelo(s))",
            )
        )
        model_ready = any(n == settings.model or n.startswith(settings.model) for n in ollama_models)
        checks.append(
            DoctorCheck(
                key="model",
                label="Modelo LLM Granite",
                status="ok" if model_ready else "error",
                detail=f"Modelo {settings.model} {'disponible' if model_ready else 'no descargado'}",
                critical=True,
                remediation="" if model_ready else f"ollama pull {settings.model}",
            )
        )
        emb_ready = any(n.startswith(EMBEDDING_MODEL.split(":")[0]) for n in ollama_models)
        checks.append(
            DoctorCheck(
                key="embeddings",
                label="Embeddings OpenRAG",
                status="ok" if emb_ready else "info",
                detail=f"{EMBEDDING_MODEL} ({'descargado' if emb_ready else 'opcional; sólo requerido si usas OpenRAG'})",
                remediation="" if emb_ready else f"ollama pull {EMBEDDING_MODEL}",
            )
        )
    except Exception:
        checks.append(
            DoctorCheck(
                key="ollama",
                label="Servidor Ollama",
                status="error",
                detail=f"Ollama no responde en {settings.ollama_url}",
                critical=True,
                remediation=f"ollama serve  # y luego: ollama pull {settings.model}",
            )
        )

    # 4. Corpus normativo Docling local (BM25)
    if settings.corpus_dir.exists():
        retriever = LocalCorpusRetriever(settings.corpus_dir, cache_dir=settings.corpus_dir.parent / ".jull_cache")
        st = retriever.stats()
        corpus_stats = {"chunks": st["chunks"], "sources": st["sources"], "path": str(settings.corpus_dir)}
        corpus_ok = st["chunks"] > 0
        checks.append(
            DoctorCheck(
                key="corpus",
                label="Corpus Normativo Local",
                status="ok" if corpus_ok else "error",
                detail=f"{st['chunks']} fragmentos indexados de {st['sources']} fuentes en {settings.corpus_dir.name}/",
                critical=True,
                remediation="" if corpus_ok else f"Verifica archivos .md en {settings.corpus_dir}",
            )
        )
    else:
        checks.append(
            DoctorCheck(
                key="corpus",
                label="Corpus Normativo Local",
                status="error",
                detail=f"No existe el directorio del corpus en {settings.corpus_dir}",
                critical=True,
                remediation="Restaura Informacion_docling_rag/ o define JULL_CORPUS_DIR",
            )
        )

    # 5. OpenRAG (opcional, degrada a local)
    if settings.openrag_enabled:
        try:
            ping_info = await OpenRAGRetriever(settings).ping()
            checks.append(
                DoctorCheck(
                    key="openrag",
                    label="Servidor OpenRAG",
                    status="ok",
                    detail=f"OpenRAG activo · {ping_info}",
                )
            )
        except OpenRAGUnavailable as exc:
            checks.append(
                DoctorCheck(
                    key="openrag",
                    label="Servidor OpenRAG",
                    status="warn",
                    detail=f"Configurado pero no disponible ({exc}); se usa índice BM25 local",
                    remediation="uvx --python 3.13 openrag",
                )
            )
    else:
        checks.append(
            DoctorCheck(
                key="openrag",
                label="Servidor OpenRAG",
                status="info",
                detail="No configurado (OPENRAG_URL / OPENRAG_API_KEY): operando con índice BM25 local",
            )
        )

    # 6. Herramientas forenses deterministas
    has_ffprobe = bool(shutil.which("ffprobe"))
    checks.append(
        DoctorCheck(
            key="ffprobe",
            label="FFprobe (audio forense)",
            status="ok" if has_ffprobe else "warn",
            detail="ffprobe disponible para inspección de audio/notas de voz" if has_ffprobe else "ffprobe no detectado en PATH (metadatos de audio limitados)",
            remediation="" if has_ffprobe else "winget install Gyan.FFmpeg",
        )
    )

    try:
        import PIL  # noqa: F401

        checks.append(DoctorCheck(key="pillow", label="Pillow (imagen/EXIF)", status="ok", detail="Pillow activo para análisis de imagen y EXIF"))
    except ImportError:
        checks.append(
            DoctorCheck(
                key="pillow",
                label="Pillow (imagen/EXIF)",
                status="warn",
                detail="Pillow no instalado",
                remediation="uv pip install pillow",
            )
        )

    has_exiftool = bool(shutil.which("exiftool"))
    checks.append(
        DoctorCheck(
            key="exiftool",
            label="ExifTool (opcional)",
            status="ok" if has_exiftool else "info",
            detail="exiftool disponible" if has_exiftool else "no instalado (opcional; se usa Pillow)",
        )
    )

    crit_count = sum(1 for c in checks if c.critical and c.status == "error")
    warn_count = sum(1 for c in checks if c.status == "warn")
    overall = "critical" if crit_count > 0 else ("degraded" if warn_count > 0 else "ok")

    return DoctorReport(
        version=__version__,
        model=settings.model,
        ollama_url=settings.ollama_url,
        air_gapped=settings.air_gapped,
        openrag_enabled=settings.openrag_enabled,
        overall_status=overall,
        checks=checks,
        corpus_stats=corpus_stats,
        ollama_models=ollama_models,
    )
