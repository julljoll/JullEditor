@echo off
setlocal EnableExtensions
chcp 65001 >nul
title JullEditor - Inicio Python + BeeAI
cd /d "%~dp0"

echo ============================================================
echo   JullEditor - Preparacion local de Python + BeeAI
echo ============================================================
echo.

set "PYTHON_CMD="
where py.exe >nul 2>&1
if not errorlevel 1 (
    py -3 -c "import sys; raise SystemExit(0 if sys.version_info >= (3,10) else 1)" >nul 2>&1
    if not errorlevel 1 set "PYTHON_CMD=py -3"
)
if not defined PYTHON_CMD if exist "%LOCALAPPDATA%\Programs\Python\Python312\python.exe" set "PYTHON_CMD="%LOCALAPPDATA%\Programs\Python\Python312\python.exe""
if not defined PYTHON_CMD if exist "%PROGRAMFILES%\Python312\python.exe" set "PYTHON_CMD="%PROGRAMFILES%\Python312\python.exe""

if not defined PYTHON_CMD (
    where python.exe >nul 2>&1
    if not errorlevel 1 (
        python -c "import sys; raise SystemExit(0 if sys.version_info >= (3,10) else 1)" >nul 2>&1
        if not errorlevel 1 set "PYTHON_CMD=python"
    )
)

if not defined PYTHON_CMD (
    echo [INFO] Python 3.10+ no esta instalado. Intentando instalar Python 3.12 con winget...
    where winget.exe >nul 2>&1
    if errorlevel 1 (
        echo [ERROR] winget no esta disponible. Instala Python 3.10+ y vuelve a ejecutar este archivo.
        echo https://www.python.org/downloads/
        goto failed
    )
    winget install --id Python.Python.3.12 -e --accept-package-agreements --accept-source-agreements
    if errorlevel 1 (
        echo [ERROR] No se pudo instalar Python con winget.
        goto failed
    )
    where py.exe >nul 2>&1
    if not errorlevel 1 (
        py -3 -c "import sys; raise SystemExit(0 if sys.version_info >= (3,10) else 1)" >nul 2>&1
        if not errorlevel 1 set "PYTHON_CMD=py -3"
    )
)

if not defined PYTHON_CMD (
    echo [ERROR] No se encontro Python 3.10 o superior.
    goto failed
)

if not exist ".venv\Scripts\python.exe" (
    echo [INFO] Creando entorno virtual .venv...
    %PYTHON_CMD% -m venv .venv
    if errorlevel 1 (
        echo [ERROR] No se pudo crear .venv.
        goto failed
    )
)

set "OLLAMA_HOST=127.0.0.1:11434"
set "OLLAMA_BASE_URL=http://127.0.0.1:11434"
set "OLLAMA_NO_CLOUD=1"
set "OLLAMA_NUM_PARALLEL=1"
set "OLLAMA_MAX_LOADED_MODELS=1"
set "OLLAMA_KEEP_ALIVE=10m"
set "GRANITE_MODEL=granite3.3:2b"
set "OLLAMA_MODEL=granite3.3:2b"

echo.
echo [INFO] Analizando recursos, verificando dependencias y preparando Ollama/Granite...
echo [INFO] La primera ejecucion puede descargar paquetes y el modelo local.
echo [INFO] Se usara la interfaz editorial Python Textual.
echo.
".venv\Scripts\python.exe" run.py %*
set "APP_EXIT=%ERRORLEVEL%"
if not "%APP_EXIT%"=="0" (
    echo.
    echo [ERROR] JullEditor termino con codigo %APP_EXIT%.
    goto failed
)
exit /b 0

:failed
echo.
echo No se pudo completar el inicio automatico. Revisa el error anterior.
pause
exit /b 1
