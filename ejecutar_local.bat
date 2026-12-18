@echo off
setlocal
cd /d "%~dp0"

if not exist ".venv\Scripts\python.exe" (
    echo [JullEditor v5] Creando entorno virtual Python 3.12 con uv...
    uv venv --python 3.12 .venv
    if errorlevel 1 (
        echo [ERROR] No se pudo crear .venv con Python 3.12. Instala uv o Python 3.12.
        pause
        exit /b 1
    )
    uv pip install --python .venv\Scripts\python.exe -r requirements-agent.txt
)

if not exist ".env" (
    if exist ".env.agent.example" copy /Y ".env.agent.example" ".env" >nul
)

echo [JullEditor v5] Iniciando estacion web local en http://127.0.0.1:8000 ...
".venv\Scripts\python.exe" run.py --open %*
