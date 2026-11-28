# Installe le service de transcription local (GPU NVIDIA) dans transcriber\.venv
# Usage : powershell -ExecutionPolicy Bypass -File setup-windows.ps1
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$py = "py"
& $py -3.11 --version 2>$null
if ($LASTEXITCODE -ne 0) { Write-Error "Python 3.11 introuvable (installez-le depuis python.org)"; exit 1 }

if (-not (Test-Path .venv)) { & $py -3.11 -m venv .venv }
$pip = ".\.venv\Scripts\python.exe -m pip"
Invoke-Expression "$pip install --upgrade pip"
Invoke-Expression "$pip install torch==2.8.0 torchaudio==2.8.0 --index-url https://download.pytorch.org/whl/cu128"
Invoke-Expression "$pip install -r requirements.txt"

if (-not (Test-Path .env)) { Copy-Item .env.example .env }
Write-Host ""
Write-Host "Installation terminée. Renseignez HF_TOKEN dans transcriber\.env pour la diarisation,"
Write-Host "puis lancez : powershell -ExecutionPolicy Bypass -File run-local.ps1"
