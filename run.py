"""
Lanzador y Gestor Principal Multiplataforma en Python Puro para JullEditor v3.4.0.
Sustituye completamente scripts de PowerShell (.ps1) y Batch (.bat),
ofreciendo auto-arranque inteligente (backend/bootstrap.py): análisis de la
computadora, instalación automática de dependencias Python y de Ollama, y
descarga del modelo IBM Granite acorde al hardware detectado; además de
control del ciclo de vida de Ollama, gestión de puertos y pruebas.

Uso:
  python run.py              # Auto-arranque + interfaz Python Textual
  python run.py --web        # Auto-arranque + Astro y FastAPI
  python run.py --test       # Ejecuta la suite de pruebas completa con pytest
  python run.py --cli        # Auto-arranque + generador interactivo por terminal (TSJ)
  python run.py --tui        # Auto-arranque + Interfaz TUI Textual canónica
  python run.py --file <md>  # Inicia CLI precargando el archivo especificado
  python run.py --port 8000  # Especifica un puerto personalizado
  python run.py --no-bootstrap  # Omite verificación/auto-instalación del entorno
"""

import argparse
import json
import os
import platform
import shutil
import socket
import subprocess
import sys
import time
import webbrowser
from pathlib import Path

# ---------------------------------------------------------------------------
# Modo desktop (Electron): --json-status hace que cada línea de estado se
# emita como JSON compacto a stdout, prefijada con el marcador STATUS_JSON:
# para que el shell Electron la parsee y muestre progreso en el splash.
# ---------------------------------------------------------------------------
_JSON_STATUS = False


def emit_status(state: str, **extra):
    """Emite una línea de estado estructurada para el contenedor Electron."""
    if not _JSON_STATUS:
        return
    payload = {"state": state, "ts": round(time.time(), 3)}
    payload.update(extra)
    try:
        sys.stdout.write("STATUS_JSON:" + json.dumps(payload, ensure_ascii=False) + "\n")
        sys.stdout.flush()
    except Exception:
        pass

WORKSPACE_ROOT = Path(__file__).resolve().parent
DEFAULT_PORT = 8000
DEFAULT_STUDIO_PORT = 3000
FRONTEND_DIR = WORKSPACE_ROOT / "frontend"
ASTRO_DIR = FRONTEND_DIR if (FRONTEND_DIR / "astro.config.mjs").is_file() else WORKSPACE_ROOT / "blog"
DEFAULT_MODEL = os.getenv("GRANITE_MODEL", "granite3.3:2b")
OLLAMA_BASE_URL = os.getenv("OLLAMA_BASE_URL", "http://localhost:11434")


def resolve_astro_runtime() -> tuple[str, Path]:
    """Localiza Node.js y el CLI Astro instalado en el workspace (frontend/ o blog/)."""
    node = shutil.which("node")
    if not node:
        raise RuntimeError(
            "Astro requiere Node.js 22 o superior. Instálalo y ejecuta "
            "`npm install` dentro de `frontend/`."
        )

    cli_candidates = (
        ASTRO_DIR / "node_modules" / "astro" / "bin" / "astro.mjs",
        WORKSPACE_ROOT / "frontend" / "node_modules" / "astro" / "bin" / "astro.mjs",
        WORKSPACE_ROOT / "blog" / "node_modules" / "astro" / "bin" / "astro.mjs",
        WORKSPACE_ROOT / "node_modules" / "astro" / "bin" / "astro.mjs",
    )
    astro_cli = next((path for path in cli_candidates if path.is_file()), None)
    if astro_cli is None:
        raise RuntimeError(
            "No se encontró Astro en las dependencias del proyecto. "
            "Ejecuta `npm install` dentro de `frontend/`."
        )
    return node, astro_cli


def print_header(title: str):
    print("=" * 80)
    print(f"   {title}")
    print("=" * 80)
    print()


def diagnose_hardware():
    """Diagnóstico rápido del sistema y recomendación de modelo IBM Granite.

    Delgado envoltorio sobre backend.system_profiler (fuente única de verdad)
    para mantener retrocompatibilidad de la API interna de run.py.
    """
    from backend.system_profiler import detect_system_resources
    profile = detect_system_resources()
    print(f"[HARDWARE] Hilos CPU: {profile['cpu_count']} | Memoria RAM: {profile['ram_gb']} GB | SO: {profile['os']}")
    print(f"[RECOMENDACIÓN] Perfil ligero para redacción: '{profile['recommended_model']}'.")
    print("[INFO] Granite 3.3 8B sigue disponible como alternativa manual para equipos con más memoria.")
    print()
    return profile


def is_port_in_use(port: int) -> bool:
    """Verifica si un puerto TCP local está en uso."""
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.settimeout(0.5)
        return s.connect_ex(("127.0.0.1", port)) == 0


def wait_for_service(process: subprocess.Popen, port: int, name: str,
                     timeout: float = 60.0):
    """Espera a que un proceso abra su puerto o falla con su estado de salida."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        exit_code = process.poll()
        if exit_code is not None:
            raise RuntimeError(f"{name} terminó durante el arranque (código {exit_code}).")
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.25):
                return
        except OSError:
            time.sleep(0.25)
    raise RuntimeError(f"{name} no abrió el puerto {port} en {timeout:.0f} segundos.")


def stop_process(process: subprocess.Popen | None):
    """Detiene un proceso hijo y fuerza su cierre si no responde."""
    if process is None or process.poll() is not None:
        return
    process.terminate()
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def free_port(port: int):
    """Intenta liberar el puerto cerrando procesos de uvicorn/python en conflicto (Windows)."""
    if not is_port_in_use(port):
        return

    if platform.system() == "Windows":
        try:
            cmd = f'powershell -Command "Get-NetTCPConnection -LocalPort {port} -State Listen -ErrorAction SilentlyContinue | Select-Object -ExpandProperty OwningProcess"'
            res = subprocess.run(cmd, shell=True, capture_output=True, text=True)
            pids = res.stdout.strip().split()
            current_pid = os.getpid()
            for pid_str in pids:
                if pid_str.isdigit():
                    pid = int(pid_str)
                    if pid != 0 and pid != current_pid:
                        print(f"[INFO] Liberando puerto {port} ocupado por proceso previo (PID {pid})...")
                        subprocess.run(f"taskkill /PID {pid} /F", shell=True, capture_output=True)
                        time.sleep(0.6)
        except Exception:
            pass


def ensure_env_file():
    """Asegura que exista un archivo .env válido en la raíz."""
    env_file = WORKSPACE_ROOT / ".env"
    env_example = WORKSPACE_ROOT / ".env.example"
    if not env_file.exists() and env_example.exists():
        print("[INFO] Creando archivo .env a partir de .env.example...")
        env_file.write_text(env_example.read_text(encoding="utf-8"), encoding="utf-8")


def check_ollama_service() -> bool:
    """Verifica si Ollama está en línea; si no, intenta arrancarlo."""
    import urllib.request
    try:
        with urllib.request.urlopen(f"{OLLAMA_BASE_URL}/api/tags", timeout=2.0) as resp:
            if resp.status == 200:
                print(f"[OK] Servicio de Ollama activo en {OLLAMA_BASE_URL}.")
                return True
    except Exception:
        pass

    print("[PASO 1] Iniciando servicio de Ollama en segundo plano (ollama serve)...")
    try:
        creation_flag = subprocess.CREATE_NO_WINDOW if platform.system() == "Windows" else 0
        subprocess.Popen(["ollama", "serve"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=creation_flag)
        for _ in range(12):
            time.sleep(1)
            try:
                with urllib.request.urlopen(f"{OLLAMA_BASE_URL}/api/tags", timeout=1.5) as r:
                    if r.status == 200:
                        print("[OK] Servicio de Ollama iniciado correctamente.")
                        return True
            except Exception:
                pass
    except Exception as e:
        print(f"[AVISO] No se pudo lanzar 'ollama serve' automáticamente: {e}")

    return False


def run_linters() -> int:
    """Análisis estático con ruff (no bloqueante si no está instalado)."""
    try:
        import ruff  # noqa: F401
        has_ruff = True
    except ImportError:
        has_ruff = subprocess.run(
            [sys.executable, "-m", "ruff", "--version"],
            capture_output=True,
        ).returncode == 0
    if not has_ruff:
        print("   [AVISO] ruff no está instalado; omite el lint (pip install ruff).")
        return 0
    res = subprocess.run(
        [sys.executable, "-m", "ruff", "check", "backend/", "run.py", "--select", "E9,F"],
        cwd=str(WORKSPACE_ROOT),
    )
    return res.returncode


def run_tests():
    """Ejecuta linters + suite de pruebas completa en Pytest con cobertura."""
    print_header("EJECUTANDO SUITE COMPLETA DE PRUEBAS — JULL EDITOR v3.4.0")
    run_linters()
    cmd = [sys.executable, "-m", "pytest", "tests/", "-v", "--tb=short", "-p", "no:libtmux"]
    # Cobertura opcional (solo si pytest-cov está disponible)
    cov_probe = subprocess.run(
        [sys.executable, "-m", "pytest", "--help"], capture_output=True, text=True
    )
    if "--cov" in cov_probe.stdout:
        cmd += ["--cov=backend", "--cov-report=term-missing"]
    res = subprocess.run(cmd, cwd=str(WORKSPACE_ROOT))
    if res.returncode == 0:
        print("\n" + "=" * 80)
        print("   [OK] TODAS LAS PRUEBAS PASARON EXITOSAMENTE (0 FALLOS)")
        print("=" * 80)
    else:
        print("\n" + "=" * 80)
        print(f"   [ERROR] ALGUNAS PRUEBAS FALLARON (Código de salida: {res.returncode})")
        print("=" * 80)
    sys.exit(res.returncode)


def run_bootstrap(auto_install: bool = True) -> dict:
    """Auto-arranque completo delegando en backend.bootstrap (100% Python):
    analiza la computadora, instala dependencias Python y Ollama si faltan,
    y descarga el modelo Granite acorde al hardware detectado."""
    from backend.bootstrap import run_bootstrap as _bootstrap
    from backend.bootstrap import set_status_emitter
    if _JSON_STATUS:
        set_status_emitter(emit_status)
    emit_status("bootstrapping")
    result = _bootstrap(auto_install=auto_install)
    emit_status("bootstrap_done")
    return result


def run_web(port: int = DEFAULT_PORT, studio_port: int = DEFAULT_STUDIO_PORT,
            bootstrap: bool = True, no_browser: bool = False, skip_deps: bool = False):
    """Lanza FastAPI y Astro juntos y abre la interfaz editorial.

    FastAPI conserva la API local; Astro sirve la interfaz y el blog.
    no_browser=True suprime webbrowser.open. Con --json-status además emite
    estados granulares para el launcher.
    skip_deps=True omite la verificación pip del bootstrap (el runtime
    embebido del instalador ya trae las dependencias preinstaladas).
    """
    node, astro_cli = resolve_astro_runtime()
    if port == studio_port:
        raise ValueError("Los puertos de la API y de Astro deben ser distintos.")
    if is_port_in_use(studio_port):
        raise RuntimeError(f"El puerto de Astro {studio_port} ya está ocupado.")

    print_header("INICIANDO JULL EDITOR — ASTRO + FASTAPI")
    ensure_env_file()
    if bootstrap:
        if skip_deps:
            from backend.bootstrap import set_status_emitter
            if _JSON_STATUS:
                set_status_emitter(emit_status)
            emit_status("bootstrapping", skip_deps=True)
            # Ollama + modelo sí se verifican; pip se salta (runtime embebido)
            profile = analyze_computer()
            profile["deps_ok"] = True
            from backend.bootstrap import ensure_ollama_installed, ensure_ollama_service_running
            import os as _os
            base_url = _os.getenv("OLLAMA_BASE_URL", "http://localhost:11434")
            profile["ollama_ok"] = ensure_ollama_installed(True)
            if profile["ollama_ok"]:
                profile["ollama_ok"] = ensure_ollama_service_running(base_url)
            from backend.bootstrap import download_granite_model
            profile["model_ready"] = False
            if profile["ollama_ok"]:
                profile["model_ready"] = download_granite_model(profile["recommended_model"], base_url)
            emit_status("bootstrap_done")
        else:
            run_bootstrap()
    else:
        diagnose_hardware()
        check_ollama_service()
    free_port(port)

    api_process = None
    astro_process = None
    try:
        api_cmd = [
            sys.executable, "-m", "uvicorn", "backend.app:app",
            "--host", "127.0.0.1", "--port", str(port),
            "--reload", "--reload-dir", str(WORKSPACE_ROOT / "backend"),
        ]
        astro_cmd = [
            node, str(astro_cli), "dev", "--host", "127.0.0.1",
            "--port", str(studio_port),
        ]
        astro_env = os.environ.copy()
        astro_env["BACKEND_API_URL"] = f"http://127.0.0.1:{port}"
        astro_env["ASTRO_BASE_URL"] = f"http://127.0.0.1:{studio_port}"
        api_process = subprocess.Popen(
            api_cmd, cwd=str(WORKSPACE_ROOT), env=astro_env
        )
        astro_process = subprocess.Popen(astro_cmd, cwd=str(ASTRO_DIR), env=astro_env)

        wait_for_service(api_process, port, "FastAPI")
        wait_for_service(astro_process, studio_port, "Astro")

        print("\n=========================================================================")
        print(f"   Interfaz Astro: http://127.0.0.1:{studio_port}")
        print(f"   API FastAPI:    http://127.0.0.1:{port}")
        print("   Presiona CTRL+C para detener ambos servicios")
        print("=========================================================================\n")
        emit_status("starting_server", port=port, studio_port=studio_port)
        if not no_browser:
            webbrowser.open(f"http://127.0.0.1:{studio_port}")

        while True:
            for name, process in (("FastAPI", api_process), ("Astro", astro_process)):
                exit_code = process.poll()
                if exit_code is not None:
                    raise RuntimeError(f"{name} terminó inesperadamente (código {exit_code}).")
            time.sleep(0.5)
    except KeyboardInterrupt:
        print("\n[OK] Servicios de JullEditor detenidos.")
    finally:
        stop_process(astro_process)
        stop_process(api_process)


def run_indexing():
    """Indexa todo Informacion_docling_rag/ en .julleditor_db/."""
    print("=========================================================================")
    print("  INDEXACIÓN VECTORIAL & HÍBRIDA DEL CORPUS JURÍDICO VENEZOLANO (RAG)")
    print("=========================================================================")
    from backend.rag.vector_store import LegalVectorStore
    corpus_path = WORKSPACE_ROOT / "Informacion_docling_rag"
    vs = LegalVectorStore(persist_dir=WORKSPACE_ROOT / ".julleditor_db")
    print(f"[INFO] Procesando archivos en {corpus_path}...")
    count = vs.index_corpus(corpus_path)
    print(f"[OK] {count:,} fragmentos normativos indexados exitosamente en .julleditor_db/")
    print("=========================================================================\n")


def main():
    parser = argparse.ArgumentParser(description="JullEditor — interfaz Python y servicios locales")
    parser.add_argument("--test", action="store_true", help="Ejecutar la suite de pruebas unitarias y de integración")
    parser.add_argument("--index", action="store_true", help="(Re)construir el índice vectorial del corpus jurídico")
    parser.add_argument("--cli", action="store_true", help="Ejecutar el generador interactivo por terminal (modo Sentencia TSJ)")
    parser.add_argument("--tui", action="store_true", help="Interfaz editorial Python Textual (predeterminada)")
    parser.add_argument("--web", action="store_true", help="Iniciar interfaz Astro opcional junto a FastAPI")
    parser.add_argument("--file", type=str, default=None, help="Ruta de un archivo .md para precargar en el CLI o la web")
    parser.add_argument("--port", type=int, default=DEFAULT_PORT, help=f"Puerto TCP de FastAPI (por defecto {DEFAULT_PORT})")
    parser.add_argument("--studio-port", type=int, default=DEFAULT_STUDIO_PORT, help=f"Puerto TCP de Astro (por defecto {DEFAULT_STUDIO_PORT})")
    parser.add_argument("--no-bootstrap", action="store_true", help="Omitir análisis de hardware y auto-instalación de dependencias/Ollama/modelo")
    parser.add_argument("--no-browser", action="store_true", help="No abrir el navegador automáticamente")
    parser.add_argument("--json-status", action="store_true", help="Emitir estados de arranque como JSON")
    parser.add_argument("--skip-deps", action="store_true", help="Omitir verificación pip del bootstrap (runtime embebido con dependencias preinstaladas)")

    args = parser.parse_args()
    bootstrap = not args.no_bootstrap

    global _JSON_STATUS
    _JSON_STATUS = args.json_status
    emit_status("launched", port=args.port)

    if args.test:
        run_tests()
    elif args.index:
        run_indexing()
        sys.exit(0)
    elif args.tui:
        if bootstrap:
            ensure_env_file()
            run_bootstrap()
        from backend.tui_app import main as tui_main
        sys.exit(tui_main([args.file] if args.file else []))
    elif args.cli or args.file:
        if bootstrap:
            ensure_env_file()
            run_bootstrap()
        from backend.cli_generator import main as cli_main
        if args.file:
            sys.argv = [sys.argv[0], args.file]
        else:
            sys.argv = [sys.argv[0]]
        sys.exit(cli_main())
    elif args.web:
        run_web(port=args.port, studio_port=args.studio_port, bootstrap=bootstrap,
                no_browser=args.no_browser, skip_deps=args.skip_deps)
    else:
        if bootstrap:
            ensure_env_file()
            run_bootstrap()
        from backend.tui_app import main as tui_main
        sys.exit(tui_main([args.file] if args.file else []))


if __name__ == "__main__":
    main()
