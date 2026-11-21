# Deployment Runbook
# Yggdrasil rAthena Server — Enterprise Deployment Guide

# ============================================================================
# 1. Übersicht
# ============================================================================

Dieses Runbook beschreibt die Bereitstellung des Yggdrasil rAthena-Servers
in verschiedenen Umgebungen: Windows (Installer), Docker (Container) und
manuelle Installation von Quellcode.

# ============================================================================
# 2. Windows-Installation
# ============================================================================

## 2.1 Voraussetzungen
- Windows 10 / Windows 11 (64-Bit)
- Mindestens 4 GB RAM
- Mindestens 10 GB freier Speicherplatz
- Administrator-Rechte für Installation

## 2.2 Installation via MSI/EXE
1. Installer herunterladen: `RoSpriteEnhancer-Setup-x64.msi`
2. Installer ausführen als Administrator
3. Lizenzbedingungen akzeptieren
4. Installationsverzeichnis wählen (Standard: `C:\Program Files\Yggdrasil\`)
5. Komponenten auswählen:
   - [x] Login Server
   - [x] Char Server
   - [x] Map Server
   - [x] Web Server
   - [x] Konfigurationsdateien
   - [ ] Beispiel-Datenbank (nur für Tests)
6. Port-Konfiguration bestätigen:
   - Login: 6900
   - Char: 6901
   - Map: 6902
   - Web: 8080
7. Installation abschließen

## 2.3 Windows-Dienst
Nach der Installation wird der Map-Server als Windows-Dienst registriert:
- Dienstname: `YggdrasilMapServer`
- Starttyp: Automatisch
- Konto: Lokales System

Steuerung über `services.msc` oder PowerShell:
```powershell
# Dienst starten
Start-Service YggdrasilMapServer

# Dienst stoppen
Stop-Service YggdrasilMapServer

# Dienststatus abfragen
Get-Service YggdrasilMapServer
```

## 2.4 Konfigurationsdateien
Konfigurationsdateien befinden sich unter:
- `C:\Program Files\Yggdrasil\config\login_athena.conf`
- `C:\Program Files\Yggdrasil\config\char_athena.conf`
- `C:\Program Files\Yggdrasil\config\map_athena.conf`
- `C:\Program Files\Yggdrasil\config\web_athena.conf`

Änderungen erfordern einen Neustart des jeweiligen Dienstes.

# ============================================================================
# 3. Docker-Installation
# ============================================================================

## 3.1 Voraussetzungen
- Docker Engine 24.0+
- Docker Compose v2+
- Mindestens 4 GB RAM für Docker
- Mindestens 20 GB freier Speicherplatz

## 3.2 Schnellstart (Development)
```bash
# In das Packaging-Verzeichnis wechseln
cd packaging/docker

# Alle Services bauen und starten
docker-compose up --build -d

# Status prüfen
docker-compose ps

# Logs anzeigen
docker-compose logs -f

# Alle Services stoppen
docker-compose down

# Volumes löschen (Daten löschen!)
docker-compose down -v
```

## 3.3 Produktion
```bash
# In das Packaging-Verzeichnis wechseln
cd packaging/docker

# Produktions-Environment setzen
export COMPOSE_PROFILES=production

# Mit Produktions-Konfiguration starten
docker-compose -f docker-compose.yml -f docker-compose.prod.yml up --build -d

# Gesundheitscheck
docker-compose ps
curl -f http://localhost:8080/health || echo "Web-Server nicht erreichbar"
```

## 3.3 Individuelle Services starten
```bash
# Nur Login-Server starten
docker-compose up --build -d login-server

# Login und Char-Server starten
docker-compose up --build -d login-server char-server

# Alle Services neu starten
docker-compose restart
```

# ============================================================================
# 4. Manuelle Installation (Quellcode)
# ============================================================================

## 4.1 Voraussetzungen
- Rust Toolchain (1.75+)
- SQLite3 oder MySQL/MariaDB
- Git

## 4.2 Build
```bash
# Repository klonen
git clone https://github.com/Patbeck85/Yggdrasil.git
cd Yggdrasil

# Alle Crates bauen
cargo build --release

# Einzelne Crates bauen
cargo build --release -p rathena-login
cargo build --release -p rathena-char
cargo build --release -p rathena-map
cargo build --release -p rathena-web

# Binärdateien befinden sich unter:
# target/release/login-server
# target/release/char-server
# target/release/map-server
# target/release/web-server
```

## 4.3 Konfiguration
```bash
# Konfigurationsbeispiele kopieren
cp packaging/docker/config/*.conf.example config/
cp packaging/docker/config/init.sql config/

# Konfiguration bearbeiten
nano config/login_athena.conf
nano config/char_athena.conf
nano config/map_athena.conf
nano config/web_athena.conf
```

## 4.4 Starten
```bash
# Login-Server starten (Terminal 1)
./target/release/login-server --config config/login_athena.conf

# Char-Server starten (Terminal 2)
./target/release/char-server --config config/char_athena.conf

# Map-Server starten (Terminal 3)
./target/release/map-server --config config/map_athena.conf

# Web-Server starten (Terminal 4)
./target/release/web-server --config config/web_athena.conf
```

# ============================================================================
# 5. Überprüfung nach Installation
# ============================================================================

```bash
# Alle Ports prüfen
netstat -tlnp | grep -E '6900|6901|6902|8080'

# Gesundheitschecks
curl -f http://localhost:8080/health
curl -f http://localhost:6900/health
curl -f http://localhost:6901/health
curl -f http://localhost:6902/health

# Container-Status (Docker)
docker-compose ps

# Logs prüfen
docker-compose logs --tail=100
```

# ============================================================================
# 6. Deinstallation
# ============================================================================

## 6.1 Windows
1. Systemsteuerung → Programme deinstallieren
2. "Yggdrasil rAthena Server" auswählen
3. Deinstallation bestätigen
4. Konfigurationsdateien optional behalten oder löschen

## 6.2 Docker
```bash
cd packaging/docker
docker-compose down -v
docker rmi yggdrasil-login yggdrasil-char yggdrasil-map yggdrasil-web
docker volume prune
```

## 6.3 Manuell
```bash
# Binärdateien löschen
rm -rf target/release/login-server target/release/char-server
rm -rf target/release/map-server target/release/web-server

# Konfiguration optional behalten
# rm -rf config/
```

# ============================================================================
# 7. Unterstützung
# ============================================================================

- Dokumentation: https://github.com/Patbeck85/Yggdrasil/wiki
- Issues: https://github.com/Patbeck85/Yggdrasil/issues
- E-Mail: admin@yggdrasil.example.com
