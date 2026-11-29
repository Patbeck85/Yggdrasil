#!/usr/bin/env pwsh
# start_servers.ps1 - Yggdrasil Server Start Script
# Laedt .env, prueft/startet MariaDB, startet alle 4 Server aus target/release/
# Wartet auf 200 OK bei /healthz & /readyz

param(
    [switch]$NoWait
)

$ErrorActionPreference = "Stop"
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$projectRoot = Split-Path -Parent $scriptDir

Write-Host "=== Yggdrasil Server Start ===" -ForegroundColor Cyan
Write-Host "Projekt-Root: $projectRoot"

# .env laden
$envPath = Join-Path $projectRoot ".env"
if (Test-Path $envPath) {
    Write-Host "Lade .env..." -ForegroundColor Yellow
    Get-Content $envPath | ForEach-Object {
        if ($_ -match '^([^#=]+)=(.*)$') {
            $name = $matches[1].Trim()
            $value = $matches[2].Trim()
            if ($value -match '^"(.*)"$') { $value = $matches[1] }
            [Environment]::SetEnvironmentVariable($name, $value, "Process")
        }
    }
} else {
    Write-Warning ".env nicht gefunden bei $envPath"
}

# MariaDB pruefen (Port 3306)
Write-Host ""
Write-Host "=== MariaDB Check (Port 3306) ===" -ForegroundColor Cyan
$mariaRunning = $false
try {
    $tcp = New-Object System.Net.Sockets.TcpClient
    $tcp.Connect("127.0.0.1", 3306)
    $tcp.Close()
    $mariaRunning = $true
    Write-Host "MariaDB laeuft bereits auf Port 3306" -ForegroundColor Green
} catch {
    Write-Host "MariaDB nicht erreichbar auf Port 3306" -ForegroundColor Yellow
    Write-Host "Stelle sicher, dass MariaDB manuell gestartet wurde." -ForegroundColor Yellow
    Write-Host "z.B.: C:/Program Files/MariaDB 13.0/bin/mysqld.exe --defaults-file=... --skip-grant-tables --console" -ForegroundColor Gray
}

if (-not $mariaRunning) {
    Write-Error "MariaDB nicht verfuegbar auf Port 3306"
    exit 1
}

# Logs-Verzeichnis
$logsDir = Join-Path $projectRoot "logs"
if (-not (Test-Path $logsDir)) { New-Item -ItemType Directory -Path $logsDir | Out-Null }

# Server-Binaries
$releaseDir = Join-Path $projectRoot "target\release"
$servers = @(
    @{ Name = "Login";  Exe = "rathena-login.exe";  Port = 6902; HealthPath = "/healthz"; ReadyPath = "/readyz" },
    @{ Name = "Char";   Exe = "rathena-char.exe";   Port = 6123; HealthPath = "/healthz"; ReadyPath = "/readyz" },
    @{ Name = "Web";    Exe = "rathena-web.exe";    Port = 8888; HealthPath = "/healthz"; ReadyPath = "/readyz" },
    @{ Name = "Map";    Exe = "rathena-map.exe";    Port = 5123; HealthPath = "/healthz"; ReadyPath = "/readyz" }
)

$processes = @()

foreach ($srv in $servers) {
    $exePath = Join-Path $releaseDir $srv.Exe
    if (-not (Test-Path $exePath)) {
        Write-Error "Binary nicht gefunden: $exePath"
        exit 1
    }

    $logFile = Join-Path $logsDir "$($srv.Name.ToLower()).log"
    Write-Host ""
    Write-Host "Starte $($srv.Name)-Server ($($srv.Exe)) auf Port $($srv.Port)..." -ForegroundColor Yellow

    $proc = Start-Process -FilePath $exePath `
            -WorkingDirectory $projectRoot `
            -RedirectStandardOutput $logFile `
            -NoNewWindow `
            -PassThru

    $processes += @{ Name = $srv.Name; Process = $proc; Port = $srv.Port; HealthPath = $srv.HealthPath; ReadyPath = $srv.ReadyPath }
        Write-Host "  PID: $($proc.Id), Log: $logFile" -ForegroundColor Gray
        Start-Sleep -Seconds 3
    }

    # Initial wait for servers to fully start
    Write-Host ""
    Write-Host "Warte 15s auf Server-Start..." -ForegroundColor Cyan
    Start-Sleep -Seconds 15

    # Health-Checks warten (parallel pro Iteration)
Write-Host ""
Write-Host "=== Warte auf Health-Checks ===" -ForegroundColor Cyan
$allHealthy = $true
$serverStatus = @{}  # Name -> healthy bool

# Initialisiere Status
foreach ($srv in $processes) {
    $serverStatus[$srv.Name] = $false
}

for ($attempt = 1; $attempt -le 60; $attempt++) {
    $allDone = $true
    
    foreach ($srv in $processes) {
        if ($serverStatus[$srv.Name]) { continue }  # schon healthy
        
        $baseUrl = "http://127.0.0.1:$($srv.Port)"
                try {
                    $healthResp = Invoke-RestMethod -Uri "$baseUrl$($srv.HealthPath)" -Method Get -TimeoutSec 5 -ErrorAction Stop
                    $readyResp = Invoke-RestMethod -Uri "$baseUrl$($srv.ReadyPath)" -Method Get -TimeoutSec 5 -ErrorAction Stop
                            if ($healthResp.status -eq "ok" -and $readyResp.status -eq "ready") {
                                $serverStatus[$srv.Name] = $true
                                Write-Host "  $($srv.Name): HEALTHY (Port $($srv.Port))" -ForegroundColor Green
                            } else {
                                Write-Host "  $($srv.Name): UNEXPECTED STATUS health=$($healthResp.status) ready=$($readyResp.status)" -ForegroundColor Yellow
                                $allDone = $false
                            }
                        } catch {
                            Write-Host "  $($srv.Name): ERROR $_" -ForegroundColor Red
                            $allDone = $false
                        }
    }
    
    if ($allDone) {
        $allHealthy = $true
        break
    }
    
    # Fortschritt anzeigen
    $pending = @($serverStatus.GetEnumerator() | Where-Object { -not $_.Value } | ForEach-Object { $_.Key })
    if ($pending.Count -gt 0) {
        Write-Host "  Versuch $attempt/60: wartend auf $($pending -join ', ')..." -NoNewline
        Start-Sleep -Seconds 1
        Write-Host "`r" -NoNewline
    }
}

# Finale Prüfung
foreach ($srv in $processes) {
    if (-not $serverStatus[$srv.Name]) {
        Write-Host "  $($srv.Name): UNHEALTHY nach 60s (Port $($srv.Port))" -ForegroundColor Red
        $allHealthy = $false
    }
}

if (-not $allHealthy) {
    Write-Error "Nicht alle Server wurden healthy"
    # Prozesse beenden
    foreach ($srv in $processes) {
        if (-not $srv.Process.HasExited) {
            Stop-Process -Id $srv.Process.Id -Force -ErrorAction SilentlyContinue
        }
    }
    exit 1
}

Write-Host ""
Write-Host "=== ALLE 4 SERVER + ADMIN PANEL LAUFEN UND HEALTHY ===" -ForegroundColor Green
Write-Host "Login:  http://127.0.0.1:6902  (Health: /healthz, Ready: /readyz)"
Write-Host "Char:   http://127.0.0.1:6123  (Health: /healthz, Ready: /readyz)"
Write-Host "Web:    http://127.0.0.1:8888  (Health: /healthz, Ready: /readyz)"
Write-Host "Map:    http://127.0.0.1:5123  (Health: /healthz, Ready: /readyz)"
Write-Host "Admin:  http://127.0.0.1:8890  (GM-99 Control Panel, GET / -> UI)"

# Map-Server Supervisor: Startet rathena-map.exe automatisch neu, wenn es durch
# POST /__admin_reload sauber beendet wurde (außer während Stop-Flag gesetzt ist).
$stopFlag = Join-Path $logsDir ".stopping"
$supervisorJob = Start-Job -ScriptBlock {
    param($releaseDir, $projectRoot, $logsDir, $stopFlag)
    $mapExe = Join-Path $releaseDir "rathena-map.exe"
    $logFile = Join-Path $logsDir "map.log"
    while (-not (Test-Path $stopFlag)) {
        if (-not (Get-Process -Name "rathena-map" -ErrorAction SilentlyContinue)) {
            if (-not (Test-Path $stopFlag)) {
                Write-Host "[Supervisor] rathena-map.exe beendet, starte neu in 2s..." -ForegroundColor Yellow
                Start-Sleep -Seconds 2
                if (-not (Test-Path $stopFlag)) {
                    Start-Process -FilePath $mapExe -WorkingDirectory $projectRoot -RedirectStandardOutput $logFile -NoNewWindow
                }
            }
        }
        Start-Sleep -Seconds 1
    }
} -ArgumentList $releaseDir, $projectRoot, $logsDir, $stopFlag | Out-Null

if ($NoWait) {
    Write-Host ""
    Write-Host "-NoWait angegeben, Script endet. Server laufen im Hintergrund." -ForegroundColor Yellow
    exit 0
}

Write-Host ""
Write-Host "Druecke STRG+C zum Stoppen aller Server..." -ForegroundColor Yellow
try {
    while ($true) { Start-Sleep -Seconds 10 }
finally {
    Write-Host ""
    Write-Host "Stoppe Server und Supervisor..." -ForegroundColor Yellow
    # Supervisor-Job stoppen (verhindert automatischen Neustart)
    if ($supervisorJob) {
        Stop-Job -Id $supervisorJob.Id -ErrorAction SilentlyContinue
        Remove-Job -Id $supervisorJob.Id -ErrorAction SilentlyContinue
    }
    foreach ($srv in $processes) {
        if (-not $srv.Process.HasExited) {
            $pid = $srv.Process.Id
            Stop-Process -Id $pid -Force -ErrorAction SilentlyContinue
            Write-Host "  " + $srv.Name + " (PID " + $pid + ") gestoppt" -ForegroundColor Gray
        }
    }
}
