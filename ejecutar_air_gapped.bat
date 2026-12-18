@echo off
setlocal
chcp 65001 >nul
title JullEditor - Modo Air-Gapped
cd /d "%~dp0"

set "JULLEDITOR_AIR_GAPPED=1"
set "OLLAMA_BASE_URL=http://127.0.0.1:11435"
set "OLLAMA_HOST=127.0.0.1:11435"
set "OLLAMA_NO_CLOUD=1"
set "OLLAMA_NUM_PARALLEL=1"
set "OLLAMA_MAX_LOADED_MODELS=1"
set "CUDA_VISIBLE_DEVICES=-1"
set "ROCR_VISIBLE_DEVICES=-1"
set "GRANITE_MODEL=granite3.3:2b"
set "OLLAMA_MODEL=granite3.3:2b"
set "PYTHON=.venv\Scripts\python.exe"

if not exist "%PYTHON%" (
    echo [ERROR] Falta .venv\Scripts\python.exe.
    echo Prepara Python y las dependencias desde un wheelhouse antes de aislar el equipo.
    goto error
)

"%PYTHON%" -c "import fastapi, uvicorn, beeai_framework" >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Faltan dependencias locales, incluido BeeAI Framework.
    echo Instala requirements.txt desde un wheelhouse offline y vuelve a iniciar.
    goto error
)

if not exist "frontend\node_modules\astro\bin\astro.mjs" (
    echo [ERROR] No se encontro Astro instalado en frontend\node_modules.
    echo Instala las dependencias npm antes de desconectar el equipo.
    goto error
)

where node.exe >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Node.js no esta instalado o no esta disponible en PATH.
    goto error
)

if exist "%LOCALAPPDATA%\Programs\Ollama\ollama.exe" (
    set "PATH=%LOCALAPPDATA%\Programs\Ollama;%PATH%"
)
if exist "%PROGRAMFILES%\Ollama\ollama.exe" (
    set "PATH=%PROGRAMFILES%\Ollama;%PATH%"
)
where ollama.exe >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Ollama no esta instalado localmente.
    goto error
)

powershell -NoProfile -Command "try { $r = Invoke-WebRequest -Uri 'http://127.0.0.1:11435/api/tags' -TimeoutSec 2 -UseBasicParsing; exit 0 } catch { exit 1 }" >nul 2>&1
if errorlevel 1 (
    echo [INFO] Iniciando un servicio Ollama dedicado a CPU, loopback y sin nube...
    start "" /B ollama serve
    powershell -NoProfile -Command "$until = (Get-Date).AddSeconds(20); do { try { $r = Invoke-WebRequest -Uri 'http://127.0.0.1:11435/api/tags' -TimeoutSec 1 -UseBasicParsing; if ($r.StatusCode -eq 200) { exit 0 } } catch {}; Start-Sleep -Milliseconds 500 } while ((Get-Date) -lt $until); exit 1" >nul 2>&1
    if errorlevel 1 (
        echo [ERROR] Ollama no respondio en http://127.0.0.1:11435.
        goto error
    )
)

ollama list 2>nul | findstr /i "granite3.3:2b" >nul 2>&1
if errorlevel 1 (
    echo [ERROR] El modelo granite3.3:2b no esta instalado.
    echo Descarga y verifica el modelo antes de desconectar el equipo.
    goto error
)

echo [OK] BeeAI + Granite local listos. La extraccion de URLs externas esta deshabilitada.
"%PYTHON%" run.py --no-bootstrap
if errorlevel 1 goto error
exit /b 0

:error
echo.
echo JullEditor no se inicio en modo air-gapped. No se realizaron descargas.
pause
exit /b 1
