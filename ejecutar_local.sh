#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT_DIR"

find_python() {
    local candidate
    for candidate in python3.12 python3.11 python3.10 python3 python; do
        if command -v "$candidate" >/dev/null 2>&1 \
            && "$candidate" -c 'import sys; raise SystemExit(0 if sys.version_info >= (3, 10) else 1)' >/dev/null 2>&1; then
            printf '%s\n' "$candidate"
            return 0
        fi
    done
    return 1
}

install_python() {
    if [[ "$(uname -s)" == "Darwin" ]] && command -v brew >/dev/null 2>&1; then
        brew install python@3.12
    elif command -v apt-get >/dev/null 2>&1; then
        sudo apt-get update
        sudo apt-get install -y python3 python3-venv python3-pip
    elif command -v dnf >/dev/null 2>&1; then
        sudo dnf install -y python3 python3-pip
    elif command -v pacman >/dev/null 2>&1; then
        sudo pacman -Sy --needed --noconfirm python python-pip
    else
        echo "[ERROR] Instala Python 3.10+ y vuelve a ejecutar este lanzador." >&2
        return 1
    fi
}

PYTHON_CMD="$(find_python || true)"
if [[ -z "$PYTHON_CMD" ]]; then
    echo "[INFO] Python 3.10+ no esta instalado; intentando instalarlo con el gestor del sistema."
    install_python
    PYTHON_CMD="$(find_python || true)"
fi

if [[ -z "$PYTHON_CMD" ]]; then
    echo "[ERROR] No se encontro Python 3.10 o superior." >&2
    exit 1
fi

if [[ ! -x ".venv/bin/python" ]]; then
    echo "[INFO] Creando entorno virtual .venv..."
    "$PYTHON_CMD" -m venv .venv
fi

export OLLAMA_HOST="${OLLAMA_HOST:-127.0.0.1:11434}"
export OLLAMA_BASE_URL="${OLLAMA_BASE_URL:-http://127.0.0.1:11434}"
export OLLAMA_NO_CLOUD="${OLLAMA_NO_CLOUD:-1}"
export OLLAMA_NUM_PARALLEL="${OLLAMA_NUM_PARALLEL:-1}"
export OLLAMA_MAX_LOADED_MODELS="${OLLAMA_MAX_LOADED_MODELS:-1}"
export OLLAMA_KEEP_ALIVE="${OLLAMA_KEEP_ALIVE:-10m}"
export GRANITE_MODEL="${GRANITE_MODEL:-granite3.3:2b}"
export OLLAMA_MODEL="${OLLAMA_MODEL:-granite3.3:2b}"

echo "[INFO] Analizando recursos, verificando dependencias y preparando Ollama/Granite..."
echo "[INFO] La primera ejecucion puede descargar paquetes y el modelo local."
echo "[INFO] Se usara la interfaz editorial Python Textual."

exec ".venv/bin/python" run.py "$@"
