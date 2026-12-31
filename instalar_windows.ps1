# Instalador Integral de JullEditor v6.0 (100% Rust + IA Exclusiva IBM Granite) para Windows
param(
    [switch]$SoloRecomendado,
    [switch]$SinAccesoDirecto
)

$ErrorActionPreference = "Stop"

Write-Host "=== JullEditor v6.0 (Rust + IBM Granite) - Instalador Integral Windows ===" -ForegroundColor Cyan

# 1. Verificar Rust / Cargo
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "[!] No se detectó Rust/Cargo en PATH." -ForegroundColor Yellow
    Write-Host "    Instala Rust desde https://rustup.rs/ o ejecuta: winget install Rustlang.Rustup" -ForegroundColor Yellow
    exit 1
}

# 2. Cargar entorno MSVC (vcvars64.bat) si link.exe no está en PATH
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $vcvars = @(
        "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat"
    ) | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($vcvars) {
        Write-Host "[..] Cargando MSVC Build Tools desde $vcvars..." -ForegroundColor Cyan
        cmd /c "`"$vcvars`" && set" | ForEach-Object {
            if ($_ -match "^([^=]+)=(.*)$") {
                [System.Environment]::SetEnvironmentVariable($matches[1], $matches[2], "Process")
            }
        }
    } else {
        Write-Host "[!] No se encontró link.exe. Instala 'Visual Studio Build Tools' con 'Desarrollo para el escritorio con C++'." -ForegroundColor Yellow
    }
}

# 3. Crear .env si no existe
if (-not (Test-Path ".env") -and (Test-Path ".env.agent.example")) {
    Copy-Item ".env.agent.example" ".env"
    Write-Host "[OK] Archivo .env creado desde .env.agent.example" -ForegroundColor Green
}

# 4. Compilar binario nativo release (Editor GUI + CLI)
Write-Host "[..] Compilando target\release\julleditor.exe..." -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Falló la compilación de Cargo." -ForegroundColor Red
    exit 1
}

$exePath = (Resolve-Path "target\release\julleditor.exe").Path
Write-Host "[OK] Binario compilado en: $exePath" -ForegroundColor Green

# 5. Ejecutar instalación integral (Ollama + Modelos IBM Granite + Índice RAG + Acceso Directo)
$setupArgs = @("setup-windows")
if ($SoloRecomendado) { $setupArgs += "--solo-recomendado" }
if ($SinAccesoDirecto) { $setupArgs += "--sin-acceso-directo" }

Write-Host "[..] Configurando Ollama, modelos IBM Granite e índice RAG local..." -ForegroundColor Cyan
& $exePath @setupArgs
if ($LASTEXITCODE -ne 0) {
    Write-Host "[AVISO] El setup de modelos IBM reportó un error. Revisa tu conexión o ejecuta 'julleditor.exe doctor'." -ForegroundColor Yellow
}

Write-Host ""
Write-Host "[OK] Instalación finalizada. Ejecutando diagnóstico final..." -ForegroundColor Green
& $exePath doctor

Write-Host ""
Write-Host "Para abrir el Editor Nativo JullEditor v6.0:" -ForegroundColor Cyan
Write-Host "  Doble clic en el acceso directo 'JullEditor' del Escritorio" -ForegroundColor White
Write-Host "  o ejecuta: .\ejecutar_local.bat" -ForegroundColor White
