# Launcher Windows do EJM.
#
# Porte mantido por Lynnq-tan a partir do EJM original de Mateus Iuri Rocha.
# Este script só traduz o launcher do AppImage para Windows: prepara dados,
# sobe o backend Rails local, abre o frontend Qt e encerra os dois juntos.

$ErrorActionPreference = "Stop"

$AppRoot = $PSScriptRoot
$DataDir = if ($env:EJM_DATA_DIR) { $env:EJM_DATA_DIR } else { Join-Path $env:LOCALAPPDATA "EJM" }
$BackendSrc = Join-Path $AppRoot "backend"
$BackendDir = Join-Path $DataDir "backend"
$DbFile = Join-Path $DataDir "ejm.sqlite3"
$LogFile = Join-Path $DataDir "backend.log"
$FrontendBin = Join-Path $AppRoot "ejm-frontend.exe"
$RubyBin = Join-Path $AppRoot "ruby\bin"
$RubyExe = Join-Path $RubyBin "ruby.exe"
$BundleBat = Join-Path $RubyBin "bundle.bat"
$Port = if ($env:EJM_PORT) { [int]$env:EJM_PORT } else { 3000 }
$SmokeTest = $env:EJM_SMOKE_TEST -eq "1"
$ScreenshotDir = $env:EJM_SCREENSHOT_DIR
$PumaProcess = $null

function Show-Error {
    param([string]$Message)
    Write-Error $Message
    if (-not $SmokeTest -and -not $ScreenshotDir) {
        Add-Type -AssemblyName PresentationFramework
        [System.Windows.MessageBox]::Show($Message, "EJM", "OK", "Error") | Out-Null
    }
}

function New-LocalSecret {
    param([string]$Path)
    if ((Test-Path $Path) -and (Get-Item $Path).Length -gt 0) {
        return (Get-Content $Path -Raw).Trim()
    }
    $bytes = New-Object byte[] 64
    $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
    try { $rng.GetBytes($bytes) } finally { $rng.Dispose() }
    $secret = -join ($bytes | ForEach-Object { $_.ToString("x2") })
    Set-Content -Path $Path -Value $secret -Encoding ascii -NoNewline
    return $secret
}

function Invoke-BackendCommand {
    param([string[]]$Arguments)
    $stdout = Join-Path $DataDir "backend-command.out.log"
    $stderr = Join-Path $DataDir "backend-command.err.log"
    $process = Start-Process -FilePath $BundleBat -ArgumentList $Arguments `
        -WorkingDirectory $BackendDir -Wait -PassThru -WindowStyle Hidden `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    if ($process.ExitCode -ne 0) {
        throw "Comando do backend falhou: bundle $($Arguments -join ' '). Veja $stderr"
    }
}

function Stop-ProcessTree {
    param($Process)
    if ($null -ne $Process -and -not $Process.HasExited) {
        & taskkill.exe /PID $Process.Id /T /F 2>$null | Out-Null
    }
}

try {
    New-Item -ItemType Directory -Path $DataDir -Force | Out-Null
    $DataDir = (Resolve-Path $DataDir).Path
    $BackendDir = Join-Path $DataDir "backend"
    $DbFile = Join-Path $DataDir "ejm.sqlite3"
    $LogFile = Join-Path $DataDir "backend.log"

    if (-not (Test-Path $RubyExe)) { throw "Ruby privado não encontrado em $RubyExe" }
    if (-not (Test-Path $BackendSrc)) { throw "Backend não encontrado em $BackendSrc" }
    if (-not (Test-Path $FrontendBin)) { throw "Frontend não encontrado em $FrontendBin" }

    $env:PATH = "$RubyBin;$env:PATH"
    $env:RAILS_ENV = "production"
    $env:EJM_RUST_BIN = Join-Path $AppRoot "ejm-rust-service.exe"

    $versionFile = Join-Path $AppRoot "VERSION"
    $version = if (Test-Path $versionFile) { (Get-Content $versionFile -Raw).Trim() } else { "desconhecida" }
    $marker = Join-Path $BackendDir ".ejm-versao"
    $installedVersion = if (Test-Path $marker) { (Get-Content $marker -Raw).Trim() } else { "" }

    if ($installedVersion -ne $version) {
        if (Test-Path $BackendDir) { Remove-Item $BackendDir -Recurse -Force }
        New-Item -ItemType Directory -Path $BackendDir -Force | Out-Null
        & robocopy.exe $BackendSrc $BackendDir /E /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { throw "Falha ao copiar o backend para $BackendDir" }
        New-Item -ItemType Directory -Path (Join-Path $BackendDir "log") -Force | Out-Null
        New-Item -ItemType Directory -Path (Join-Path $BackendDir "tmp") -Force | Out-Null
        Set-Content -Path $marker -Value $version -Encoding ascii -NoNewline
    }

    $dbYamlPath = $DbFile.Replace("\", "/").Replace("'", "''")
    $databaseYaml = @"
default: &default
  adapter: sqlite3
  pool: 5
  timeout: 5000
  pragmas:
    journal_mode: WAL
    synchronous: NORMAL
    foreign_keys: true
    busy_timeout: 5000

production:
  <<: *default
  database: '$dbYamlPath'
"@
    Set-Content -Path (Join-Path $BackendDir "config\database.yml") -Value $databaseYaml -Encoding utf8

    if (-not $env:EJM_JWT_SECRET) {
        $env:EJM_JWT_SECRET = New-LocalSecret (Join-Path $DataDir "jwt.secret")
    }
    if (-not $env:SECRET_KEY_BASE) {
        $env:SECRET_KEY_BASE = New-LocalSecret (Join-Path $DataDir "rails.secret")
    }

    $dbNovo = -not (Test-Path $DbFile)
    Invoke-BackendCommand @("exec", "rake", "db:create", "db:migrate")
    if ($dbNovo) {
        Invoke-BackendCommand @("exec", "rake", "db:seed")
    }

    $pumaOut = Join-Path $DataDir "puma.out.log"
    $pumaErr = Join-Path $DataDir "puma.err.log"
    $PumaProcess = Start-Process -FilePath $BundleBat `
        -ArgumentList @("exec", "puma", "-b", "tcp://127.0.0.1:$Port", "-e", "production") `
        -WorkingDirectory $BackendDir -PassThru -WindowStyle Hidden `
        -RedirectStandardOutput $pumaOut -RedirectStandardError $pumaErr

    $ready = $false
    foreach ($attempt in 1..60) {
        if ($PumaProcess.HasExited) { break }
        try {
            $response = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/up" -UseBasicParsing -TimeoutSec 2
            if ($response.StatusCode -ge 200 -and $response.StatusCode -lt 300) {
                $ready = $true
                break
            }
        } catch {
            Start-Sleep -Seconds 1
        }
    }
    if (-not $ready) {
        throw "O backend não respondeu em 60s. Veja $pumaErr"
    }

    if ($SmokeTest) {
        $body = @{ ra = "2024001"; senha = "123456" } | ConvertTo-Json
        $login = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/v1/auth/login" `
            -Method Post -ContentType "application/json" -Body $body -TimeoutSec 10
        if (-not $login.token) { throw "Smoke test não recebeu token de login." }
        $headers = @{ Authorization = "Bearer $($login.token)" }
        Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/v1/graficos" `
            -Headers $headers -TimeoutSec 10 | Out-Null
        $inteligencia = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/v1/inteligencia" `
            -Headers $headers -TimeoutSec 30
        if (-not $inteligencia.resumo) { throw "Smoke test não recebeu o resumo de Inteligência." }
        Write-Host "Smoke test Windows do EJM passou."
        exit 0
    }

    $env:EJM_API_URL = "http://127.0.0.1:$Port/api/v1"
    if ($ScreenshotDir) {
        New-Item -ItemType Directory -Path $ScreenshotDir -Force | Out-Null
        $body = @{ ra = "2024001"; senha = "123456" } | ConvertTo-Json
        $login = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/v1/auth/login" `
            -Method Post -ContentType "application/json" -Body $body -TimeoutSec 10
        $env:EJM_SCREENSHOT_TOKEN = $login.token
        $env:EJM_SCREENSHOT_USER = $login.diretor | ConvertTo-Json -Compress
    }
    $frontend = Start-Process -FilePath $FrontendBin -WorkingDirectory $AppRoot -PassThru
    $frontend.WaitForExit()
    exit $frontend.ExitCode
} catch {
    Show-Error $_.Exception.Message
    exit 1
} finally {
    Stop-ProcessTree $PumaProcess
}
