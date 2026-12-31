@echo off
setlocal
cd /d "%~dp0"

if not exist ".env" if exist ".env.agent.example" (
    copy ".env.agent.example" ".env" >nul
)

set "EXE=target\release\julleditor.exe"
if not exist "%EXE%" (
    where link.exe >nul 2>nul
    if errorlevel 1 (
        if exist "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" (
            call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
        )
    )
    echo [JullEditor] Compilando editor nativo en Rust...
    cargo build --release
    if errorlevel 1 (
        echo [ERROR] No se pudo compilar. Verifica Rust/Cargo y Visual Studio Build Tools.
        pause
        exit /b 1
    )
)

rem Iniciar Ollama en segundo plano si existe y no esta corriendo
where ollama >nul 2>nul
if not errorlevel 1 (
    tasklist /FI "IMAGENAME eq ollama.exe" 2>NUL | find /I "ollama.exe" >NUL
    if errorlevel 1 (
        start "" /B ollama serve >nul 2>&1
    )
)

echo [JullEditor] Abriendo Editor Nativo IBM Granite v6.0...
start "" "%EXE%" gui
