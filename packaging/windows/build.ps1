# Empacota o EJM para Windows a partir dos artefatos já compilados no CI.
# Porte de empacotamento mantido por Lynnq-tan. O programa original é de
# Mateus Iuri Rocha; este script não altera regras de negócio do EJM.

param(
    [string]$Version = "0.3.0"
)

$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$Stage = Join-Path $Root "dist\app"

if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
New-Item -ItemType Directory -Path $Stage -Force | Out-Null

$frontend = Get-ChildItem (Join-Path $Root "frontend\build") -Recurse -Filter "ejm-frontend.exe" |
    Select-Object -First 1
if (-not $frontend) { throw "ejm-frontend.exe não encontrado em frontend\build" }
Copy-Item $frontend.FullName (Join-Path $Stage "ejm-frontend.exe")

$windeployqt = Get-Command windeployqt.exe -ErrorAction SilentlyContinue
if (-not $windeployqt) { throw "windeployqt.exe não encontrado no PATH" }
& $windeployqt.Source --release --compiler-runtime --no-translations (Join-Path $Stage "ejm-frontend.exe")
if ($LASTEXITCODE -ne 0) { throw "windeployqt falhou com código $LASTEXITCODE" }

$rust = Join-Path $Root "rust-service\target\release\ejm-rust-service.exe"
if (-not (Test-Path $rust)) { throw "ejm-rust-service.exe não encontrado em $rust" }
Copy-Item $rust (Join-Path $Stage "ejm-rust-service.exe")

$backendStage = Join-Path $Stage "backend"
New-Item -ItemType Directory -Path $backendStage -Force | Out-Null
& robocopy.exe (Join-Path $Root "backend") $backendStage /E /NFL /NDL /NJH /NJS /NP `
    /XD tmp log storage vendor .bundle `
    /XF master.key *.sqlite3 *.sqlite3-journal *.sqlite3-shm *.sqlite3-wal | Out-Null
if ($LASTEXITCODE -ge 8) { throw "Falha ao copiar o backend" }

Push-Location $backendStage
try {
    & bundle lock --add-platform x64-mingw-ucrt
    if ($LASTEXITCODE -ne 0) { throw "bundle lock falhou" }
    & bundle config set --local deployment true
    & bundle config set --local path vendor/bundle
    & bundle config set --local without "development test"
    & bundle install --jobs 4
    if ($LASTEXITCODE -ne 0) { throw "bundle install falhou" }
    & bundle clean --force
} finally {
    Pop-Location
}

$rubyPrefix = (& ruby -rrbconfig -e "print RbConfig::CONFIG['prefix']").Trim()
if (-not (Test-Path (Join-Path $rubyPrefix "bin\ruby.exe"))) {
    throw "Prefixo Ruby inválido: $rubyPrefix"
}
$rubyStage = Join-Path $Stage "ruby"
New-Item -ItemType Directory -Path $rubyStage -Force | Out-Null
& robocopy.exe $rubyPrefix $rubyStage /E /NFL /NDL /NJH /NJS /NP `
    /XD doc ri man | Out-Null
if ($LASTEXITCODE -ge 8) { throw "Falha ao copiar o runtime Ruby" }

Copy-Item (Join-Path $PSScriptRoot "EJM.ps1") (Join-Path $Stage "EJM.ps1")
Set-Content -Path (Join-Path $Stage "VERSION") -Value $Version -Encoding ascii -NoNewline

Write-Host "Aplicação Windows preparada em $Stage"

exit 0
