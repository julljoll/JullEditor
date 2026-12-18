"""Lanzador multiplataforma de JullEditor v5 (JullAgent + Estación Web Local).

Uso:
  python run.py                 # Inicia la estación web local en http://127.0.0.1:8000
  python run.py --doctor        # Ejecuta diagnóstico del entorno
  python run.py --test          # Ejecuta la suite completa de pruebas pytest
  python run.py --cli ...       # Reenvía argumentos al CLI de backend.jull_agent
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
import webbrowser
from pathlib import Path

WORKSPACE_ROOT = Path(__file__).resolve().parent


def _venv_python() -> Path | None:
    candidates = [
        WORKSPACE_ROOT / ".venv" / "Scripts" / "python.exe",
        WORKSPACE_ROOT / ".venv" / "bin" / "python",
    ]
    for candidate in candidates:
        if candidate.exists():
            return candidate
    return None


def _reexec_in_venv_if_needed() -> None:
    venv_py = _venv_python()
    if venv_py is None:
        return
    try:
        current = Path(sys.executable).resolve()
        if current != venv_py.resolve() and os.getenv("JULL_NO_REEXEC") != "1":
            env = dict(os.environ, JULL_NO_REEXEC="1")
            raise SystemExit(subprocess.call([str(venv_py), str(Path(__file__).resolve()), *sys.argv[1:]], env=env))
    except OSError:
        pass


def ensure_env_file() -> None:
    env_file = WORKSPACE_ROOT / ".env"
    example = WORKSPACE_ROOT / ".env.agent.example"
    if not env_file.exists() and example.exists():
        env_file.write_text(example.read_text(encoding="utf-8"), encoding="utf-8")


def main() -> int:
    _reexec_in_venv_if_needed()
    ensure_env_file()

    parser = argparse.ArgumentParser(description="JullEditor v5 — Estación Web Local y CLI JullAgent")
    parser.add_argument("--doctor", action="store_true", help="Ejecutar diagnóstico del entorno (doctor)")
    parser.add_argument("--test", action="store_true", help="Ejecutar suite de pruebas pytest")
    parser.add_argument("--host", default=os.getenv("JULL_HOST", "127.0.0.1"), help="Host del servidor web local")
    parser.add_argument("--port", type=int, default=int(os.getenv("JULL_PORT", "8000")), help="Puerto del servidor web local")
    parser.add_argument("--open", action="store_true", help="Abrir el navegador automáticamente al iniciar")
    parser.add_argument("--cli", nargs=argparse.REMAINDER, help="Reenviar argumentos al CLI de backend.jull_agent")
    args = parser.parse_args()

    if args.test:
        return subprocess.call([sys.executable, "-m", "pytest", "tests/", "-v", "--tb=short"], cwd=str(WORKSPACE_ROOT))

    if args.doctor:
        from backend.jull_agent.cli import main as cli_main

        return cli_main(["doctor"])

    if args.cli is not None:
        from backend.jull_agent.cli import main as cli_main

        return cli_main(args.cli)

    import uvicorn

    url = f"http://{args.host}:{args.port}"
    print(f"JullEditor v5 · Estación Web Local activa en {url}")
    if args.open:
        webbrowser.open(url)
    uvicorn.run("backend.jull_agent.web.app:create_app", factory=True, host=args.host, port=args.port)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
