"""Lanzador multiplataforma de JullEditor.

Uso:
  python run.py                 # Bootstrap + interfaz Python Textual
  python run.py --cli           # Generador interactivo en terminal
  python run.py --api           # API Python local (FastAPI)
  python run.py --file fuente.md
  python run.py --test
"""

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

_JSON_STATUS = False
WORKSPACE_ROOT = Path(__file__).resolve().parent


def emit_status(state: str, **extra):
    """Emite estados estructurados para integraciones del lanzador."""
    if not _JSON_STATUS:
        return
    payload = {"state": state, "ts": round(time.time(), 3)}
    payload.update(extra)
    try:
        sys.stdout.write("STATUS_JSON:" + json.dumps(payload, ensure_ascii=False) + "\n")
        sys.stdout.flush()
    except (OSError, TypeError, ValueError):
        pass


def ensure_env_file():
    """Crea .env desde la plantilla si aún no existe."""
    env_file = WORKSPACE_ROOT / ".env"
    env_example = WORKSPACE_ROOT / ".env.example"
    if not env_file.exists() and env_example.exists():
        env_file.write_text(env_example.read_text(encoding="utf-8"), encoding="utf-8")


def run_linters() -> int:
    """Análisis estático con ruff (no bloqueante si no está instalado)."""
    has_ruff = subprocess.run(
        [sys.executable, "-m", "ruff", "--version"], capture_output=True
    ).returncode == 0
    if not has_ruff:
        print("   [AVISO] ruff no está instalado; omite el lint (pip install ruff).")
        return 0
    result = subprocess.run(
        [sys.executable, "-m", "ruff", "check", "backend/", "run.py", "--select", "E9,F"],
        cwd=str(WORKSPACE_ROOT),
    )
    return result.returncode


def run_tests():
    """Ejecuta linters y la suite de pruebas Python."""
    print("=" * 80)
    print("   EJECUTANDO SUITE DE PRUEBAS — JULL EDITOR")
    print("=" * 80)
    run_linters()
    command = [
        sys.executable, "-m", "pytest", "tests/", "-v", "--tb=short", "-p", "no:libtmux"
    ]
    coverage = subprocess.run(
        [sys.executable, "-m", "pytest", "--help"], capture_output=True, text=True
    )
    if "--cov" in coverage.stdout:
        command.extend(["--cov=backend", "--cov-report=term-missing"])
    result = subprocess.run(command, cwd=str(WORKSPACE_ROOT))
    if result.returncode == 0:
        print("\n[OK] TODAS LAS PRUEBAS PASARON")
    else:
        print(f"\n[ERROR] La suite terminó con código {result.returncode}")
    sys.exit(result.returncode)


def run_bootstrap(auto_install: bool = True) -> dict:
    """Prepara dependencias Python, Ollama y el modelo local seleccionado."""
    from backend.bootstrap import run_bootstrap as bootstrap
    from backend.bootstrap import set_status_emitter

    if _JSON_STATUS:
        set_status_emitter(emit_status)
    emit_status("bootstrapping")
    result = bootstrap(auto_install=auto_install)
    emit_status("bootstrap_done")
    return result


def run_indexing():
    """Indexa el corpus jurídico local en la base vectorial."""
    print("=" * 80)
    print("  INDEXACIÓN DEL CORPUS JURÍDICO LOCAL")
    print("=" * 80)
    from backend.rag.vector_store import LegalVectorStore

    corpus_path = WORKSPACE_ROOT / "Informacion_docling_rag"
    store = LegalVectorStore(persist_dir=WORKSPACE_ROOT / ".julleditor_db")
    count = store.index_corpus(corpus_path)
    print(f"[OK] {count:,} fragmentos indexados en .julleditor_db/")


def run_api(host: str, port: int):
    """Inicia el servicio API Python sin depender de un frontend externo."""
    import uvicorn

    emit_status("starting_api", host=host, port=port)
    uvicorn.run("backend.app:app", host=host, port=port)


def main():
    parser = argparse.ArgumentParser(description="JullEditor — editor Python + BeeAI")
    parser.add_argument("--test", action="store_true", help="Ejecutar pruebas Python")
    parser.add_argument("--index", action="store_true", help="Indexar el corpus jurídico")
    parser.add_argument("--cli", action="store_true", help="Generador interactivo por terminal")
    parser.add_argument("--tui", action="store_true", help="Interfaz Python Textual (predeterminada)")
    parser.add_argument("--api", action="store_true", help="Iniciar la API Python local")
    parser.add_argument("--file", type=str, default=None, help="Precargar un archivo Markdown")
    parser.add_argument("--host", default=os.getenv("APP_HOST", "127.0.0.1"), help="Host de la API")
    parser.add_argument("--port", type=int, default=int(os.getenv("APP_PORT", "8000")), help="Puerto de la API")
    parser.add_argument("--no-bootstrap", action="store_true", help="Omitir la preparación automática")
    parser.add_argument("--json-status", action="store_true", help="Emitir estados de arranque como JSON")
    args = parser.parse_args()

    global _JSON_STATUS
    _JSON_STATUS = args.json_status
    mode = "api" if args.api else "cli" if args.cli or args.file else "tui"
    emit_status("launched", mode=mode)
    bootstrap = not args.no_bootstrap

    if args.test:
        run_tests()
    elif args.index:
        run_indexing()
    elif args.api:
        if bootstrap:
            ensure_env_file()
            run_bootstrap()
        run_api(args.host, args.port)
    elif args.cli or args.file:
        if bootstrap:
            ensure_env_file()
            run_bootstrap()
        from backend.cli_generator import main as cli_main

        sys.argv = [sys.argv[0], args.file] if args.file else [sys.argv[0]]
        sys.exit(cli_main())
    else:
        if bootstrap:
            ensure_env_file()
            run_bootstrap()
        from backend.tui_app import main as tui_main

        sys.exit(tui_main([args.file] if args.file else []))


if __name__ == "__main__":
    main()
