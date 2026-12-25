#===============================================================================
# scripts/server_readiness_check.ps1
#
# Automatisierter Server-Stack-Readiness-/Smoke-Check für den Yggdrasil
# rAthena-Serverstack. Prueft, ob alle 4 Server (Login/Char/Map/Web) plus
# MariaDB lauschen und die HTTP-Endpunkte gesund sind.
#
# NICHT Teil der Rust-Cargo-Test-Suite -> bricht keine bestehenden Tests.
# Aufruf (nach `scripts/start_servers.ps1` oder einem manuellen Start):
#   powershell -ExecutionPolicy Bypass -File .\scripts\server_readiness_check.ps1
#
# Exit-Code: 0 = alle Checks gruen, 1 = mindestens ein Check rot.
#===============================================================================
[CmdletBinding()]
param()

$ErrorActionPreference = "Continue"
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$projectRoot = Split-Path -Parent $scriptDir
$logsDir     = Join-Path $projectRoot "logs"

Write-Host "=== Yggdrasil Server Stack Readiness / Smoke Check ===" -ForegroundColor Cyan
Write-Host "Projekt-Root: $projectRoot"
Write-Host ""

#-------------------------------------------------------------------------------
# 0. .env laden (DATABASE_URL etc.)
#-------------------------------------------------------------------------------
$envPath = Join-Path $projectRoot ".env"
if (Test-Path $envPath) {
    Get-Content $envPath | ForEach-Object {
        if ($_ -match '^([^#=]+)=(.*)$') {
            $name = $matches[1].Trim()
            $value = $matches[2].Trim()
            if ($value -match '^"(.*)"$') { $value = $matches[1] }
            [Environment]::SetEnvironmentVariable($name, $value, "Process")
        }
    }
    Write-Host ".env geladen." -ForegroundColor Gray
} else {
    Write-Warning ".env nicht gefunden bei $envPath (DATABASEURL moechte fehlen)."
}

$failures = 0
$checks   = 0

function Test-TcpPort([string]$host, [int]$port, [string]$label) {
    $script:checks++
    $tcp = New-Object System.Net.Sockets.TcpClient
    try {
        $result = $tcp.ConnectAsync($host, $port, 1500)
        $ok = $result.Wait(1500)
        $tcp.Close()
        if ($ok) {
            Write-Host "  [OK]   $label ($host:$port) lauscht" -ForegroundColor Green
            return $true
        }
    } catch { /* fall through */ }
    finally {
        if ($tcp.Connected) { $tcp.Close() }
    }
    Write-Host "  [FAIL] $label ($host:$port) NICHT erreichbar" -ForegroundColor Red
    $script:failures++
    return $false
}

function Test-HttpEndpoint([string]$url, [string]$expectStatus, [string]$label, [switch]$ExpectMetrics) {
    $script:checks++
    try {
        $resp = Invoke-RestMethod -Uri $url -Method Get -TimeoutSec 8 -ErrorAction Stop -ContentType "application/json"
        $statusOk = $true
        if ($expectStatus) {
            $actual = ($resp | Select-Object -ExpandProperty status -ErrorAction SilentlyContinue)
            if ($actual -ne $expectStatus) { $statusOk = $false }
        }
        if ($statusOk) {
            Write-Host "  [OK]   $label ($url) -> $expectStatus" -ForegroundColor Green
            return $true
        }
    } catch {
        # fall through to fail
    }
    Write-Host "  [FAIL] $label ($url) -> nicht $expectStatus (oder nicht erreichbar)" -ForegroundColor Red
    $script:failures++
    return $false
}

function Test-HttpRaw([string]$url, [string]$label) {
    $script:checks++
    try {
        $resp = Invoke-WebRequest -Uri $url -Method Get -TimeoutSec 8 -ErrorAction Stop -UseBasicParsing
        $ct = $resp.Headers["Content-Type"] -or ""
        if ($resp.StatusCode -eq 200 -and $ct -like "*text/plain*") {
            Write-Host "  [OK]   $label ($url) -> 200 text/plain" -ForegroundColor Green
            return $true
        }
        Write-Host "  [FAIL] $label ($url) -> $($resp.StatusCode) $ct" -ForegroundColor Red
        $script:failures++
        return $false
    } catch {
        Write-Host "  [FAIL] $label ($url) -> nicht erreichbar" -ForegroundColor Red
        $script:failures++
        return $false
    }
}

#-------------------------------------------------------------------------------
# 1. MariaDB (Port 3306)
#-------------------------------------------------------------------------------
Write-Host "--- 1. MariaDB (Port 3306) ---" -ForegroundColor Yellow
Test-TcpPort "127.0.0.1" 3306 "MariaDB"
Write-Host ""

#-------------------------------------------------------------------------------
# 2. TCP-Ports aller Server (Client + Inter-Server + HTTP)
#-------------------------------------------------------------------------------
Write-Host "--- 2. TCP-Listener aller Server ---" -ForegroundColor Yellow
$ports = @(
    @{ Port = 6900; Label = "Login Client" },
    @{ Port = 6901; Label = "Login Inter-Server" },
    @{ Port = 6902; Label = "Login HTTP" },
    @{ Port = 6121; Label = "Char Client" },
    @{ Port = 6122; Label = "Char Inter-Server" },
    @{ Port = 6123; Label = "Char HTTP" },
    @{ Port = 5121; Label = "Map Client" },
    @{ Port = 6122; Label = "Map Inter-Server" },
    @{ Port = 5123; Label = "Map HTTP" },
    @{ Port = 8888; Label = "Web Client-API" },
    @{ Port = 8890; Label = "Web Admin-Panel" },
)
foreach ($p in $ports) {
    Test-TcpPort "127.0.0.1" $p.Port $p.Label
}
Write-Host ""

#-------------------------------------------------------------------------------
# 3. HTTP Health / Ready / Metrics auf den 4 HTTP-Ports
#-------------------------------------------------------------------------------
Write-Host "--- 3. HTTP /healthz, /readyz, /metrics ---" -ForegroundColor Yellow
$httpServers = @(
    @{ Name = "Login";  Port = 6902 },
    @{ Name = "Char";   Port = 6123 },
    @{ Name = "Map";    Port = 5123 },
    @{ Name = "Web";    Port = 8888 },
)
foreach ($s in $httpServers) {
    $base = "http://127.0.0.1:$($s.Port)"
    Test-HttpEndpoint "$base/healthz"  "ok"   "$($s.Name) /healthz"
    Test-HttpEndpoint "$base/readyz"   "ready" "$($s.Name) /readyz"
    Test-HttpRaw      "$base/metrics"  "$($s.Name) /metrics"
}
Write-Host ""

#-------------------------------------------------------------------------------
# 4. Admin-Panel Root (Port 8890)
#-------------------------------------------------------------------------------
Write-Host "--- 4. Admin-Panel (Port 8890) ---" -ForegroundColor Yellow
Test-HttpRaw "http://127.0.0.1:8890/" "Admin-Panel /"
Write-Host ""

#-------------------------------------------------------------------------------
# 5. Fazit
#-------------------------------------------------------------------------------
Write-Host "=========================================" -ForegroundColor Cyan
if ($failures -eq 0) {
    Write-Host "READINESS CHECK: ALLE $checks CHECKS GRUEN" -ForegroundColor Green
    exit 0
} else {
    Write-Host "READINESS CHECK: $failures VON $checks CHECKS ROT" -ForegroundColor Red
    Write-Host "Logs liegen unter $logsDir (*.log)" -ForegroundColor Gray
    exit 1
}
