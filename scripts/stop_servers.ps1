#!/usr/bin/env pwsh
# stop_servers.ps1 - Yggdrasil Server Stop Script
# Beendet alle rathena-* Prozesse sauber

$ErrorActionPreference = "Continue"

Write-Host "=== Yggdrasil Server Stop ===" -ForegroundColor Cyan

# Stop-Flag setzen, damit der Map-Server-Supervisor nicht neu startet
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$projectRoot = Split-Path -Parent $scriptDir
$logsDir = Join-Path $projectRoot "logs"
if (-not (Test-Path $logsDir)) { New-Item -ItemType Directory -Path $logsDir | Out-Null }
$stopFlag = Join-Path $logsDir ".stopping"
New-Item -ItemType File -Path $stopFlag -Force | Out-Null
Write-Host "Stop-Flag gesetzt: $stopFlag" -ForegroundColor Gray

$servers = @("rathena-login", "rathena-char", "rathena-web", "rathena-map")
$anyStopped = $false

foreach ($name in $servers) {
    $procs = Get-Process -Name $name -ErrorAction SilentlyContinue
    if ($procs) {
        foreach ($proc in $procs) {
            Write-Host "Beende $name (PID $($proc.Id))..." -ForegroundColor Yellow
            try {
                $proc.CloseMainWindow()
                $proc.WaitForExit(5000)
                if (-not $proc.HasExited) {
                    Write-Host "  Force Kill..." -ForegroundColor Red
                    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
                }
                Write-Host "  $name gestoppt" -ForegroundColor Green
                $anyStopped = $true
            } catch {
                $err = $_
                Write-Warning ("Fehler beim Stoppen von {0}: {1}" -f $name, $err)
            }
        }
    } else {
        Write-Host "$name läuft nicht" -ForegroundColor Gray
    }
}

# Auch über Ports prüfen (falls Prozesse anders heißen)
$ports = @(6900, 6901, 6902, 6121, 6123, 8888, 5121, 5123)
foreach ($port in $ports) {
    try {
        $listener = [System.Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object { $_.Port -eq $port }
        if ($listener) {
            Write-Host "WARNUNG: Port $port noch belegt nach Stop!" -ForegroundColor Red
        }
    } catch {}
}

if ($anyStopped) {
    Write-Host "`n=== Alle Server gestoppt ===" -ForegroundColor Green
} else {
    Write-Host "`n=== Keine Server liefen ===" -ForegroundColor Yellow
}

# Stop-Flag entfernen, damit Supervisor beim nächsten Start wieder arbeitet
if (Test-Path $stopFlag) {
    Remove-Item -Path $stopFlag -Force
    Write-Host "Stop-Flag entfernt." -ForegroundColor Gray
}