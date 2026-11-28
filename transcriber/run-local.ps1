# Lance le service local sur http://127.0.0.1:8765 (variables lues dans .env)
Set-Location $PSScriptRoot
if (Test-Path .env) {
  Get-Content .env | ForEach-Object {
    if ($_ -match '^\s*([A-Z_]+)\s*=\s*(.*)\s*$' -and $matches[2] -ne '') {
      [Environment]::SetEnvironmentVariable($matches[1], $matches[2])
    }
  }
}
$env:HOST = "127.0.0.1"
.\.venv\Scripts\python.exe -m transcriber
