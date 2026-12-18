"""Configuración central del agente (variables de entorno con valores por defecto seguros)."""

from __future__ import annotations

import os
from dataclasses import dataclass
from pathlib import Path

# Modelo por defecto: Granite 4.2 8B (Apache 2.0, 128K de contexto, tool calling,
# español entre los idiomas evaluados). La variante 3B sólo es respaldo para equipos
# con poca RAM; la 30B no se justifica para redacción asistida con RAG.
MODEL_DEFAULT = "granite4.2:8b"
MODEL_LOW_RAM = "granite4.2:3b"
# Embeddings multilingües (incluye español) para el índice vectorial de OpenRAG.
EMBEDDING_MODEL = "granite-embedding:278m"

# Umbral heurístico: con < 12 GB de RAM total el 8B (5.3 GB en disco + KV cache) queda justo.
LOW_RAM_THRESHOLD_GB = 12.0

WORKSPACE_ROOT = Path(os.getenv("JULL_WORKSPACE", "")).resolve() if os.getenv("JULL_WORKSPACE") else Path(
    __file__
).resolve().parents[2]


def _total_ram_gb() -> float | None:
    """RAM total en GB sin dependencias externas (Linux/macOS/Windows); None si no se puede."""
    try:
        if hasattr(os, "sysconf") and "SC_PHYS_PAGES" in os.sysconf_names:
            return os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE") / 1024**3
    except (OSError, ValueError):
        pass
    try:  # Windows
        import ctypes

        class _MemStatus(ctypes.Structure):
            _fields_ = [
                ("dwLength", ctypes.c_ulong),
                ("dwMemoryLoad", ctypes.c_ulong),
                ("ullTotalPhys", ctypes.c_ulonglong),
                ("ullAvailPhys", ctypes.c_ulonglong),
                ("ullTotalPageFile", ctypes.c_ulonglong),
                ("ullAvailPageFile", ctypes.c_ulonglong),
                ("ullTotalVirtual", ctypes.c_ulonglong),
                ("ullAvailVirtual", ctypes.c_ulonglong),
                ("sullAvailExtendedVirtual", ctypes.c_ulonglong),
            ]

        status = _MemStatus()
        status.dwLength = ctypes.sizeof(_MemStatus)
        ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status))  # type: ignore[attr-defined]
        return status.ullTotalPhys / 1024**3
    except Exception:
        return None


def pick_model(total_ram_gb: float | None) -> str:
    """Elige 8B salvo que se detecte poca RAM. `JULL_MODEL` siempre tiene prioridad."""
    if total_ram_gb is not None and total_ram_gb < LOW_RAM_THRESHOLD_GB:
        return MODEL_LOW_RAM
    return MODEL_DEFAULT


@dataclass(frozen=True)
class Settings:
    ollama_url: str
    model: str
    num_ctx: int
    openrag_url: str
    openrag_api_key: str
    corpus_dir: Path
    output_dir: Path
    air_gapped: bool

    @property
    def openrag_enabled(self) -> bool:
        return bool(self.openrag_url and self.openrag_api_key)

    @classmethod
    def from_env(cls, *, load_dotenv_file: bool = True) -> Settings:
        if load_dotenv_file:
            try:
                from dotenv import load_dotenv

                env_path = WORKSPACE_ROOT / ".env"
                if env_path.exists():
                    load_dotenv(env_path, override=False)
            except ImportError:
                pass
        air_gapped = os.getenv("JULLEDITOR_AIR_GAPPED", "").strip().lower() in {"1", "true", "yes", "on"}
        model = os.getenv("JULL_MODEL", "").strip() or pick_model(_total_ram_gb())
        ollama_raw = os.getenv("OLLAMA_BASE_URL", "").strip() or "http://127.0.0.1:11434"
        num_ctx_raw = os.getenv("JULL_NUM_CTX", "").strip() or "16384"
        corpus_raw = os.getenv("JULL_CORPUS_DIR", "").strip()
        output_raw = os.getenv("JULL_OUTPUT_DIR", "").strip()
        return cls(
            ollama_url=ollama_raw.rstrip("/"),
            model=model,
            # 128K es el máximo del modelo, pero cada token de contexto cuesta RAM: 16K basta
            # para una fuente + 8-12 pasajes normativos + borrador.
            num_ctx=int(num_ctx_raw),
            openrag_url=os.getenv("OPENRAG_URL", "").strip().rstrip("/"),
            openrag_api_key=os.getenv("OPENRAG_API_KEY", "").strip(),
            corpus_dir=Path(corpus_raw) if corpus_raw else (WORKSPACE_ROOT / "Informacion_docling_rag"),
            output_dir=Path(output_raw) if output_raw else (WORKSPACE_ROOT / "Articulos Generados"),
            air_gapped=air_gapped,
        )
