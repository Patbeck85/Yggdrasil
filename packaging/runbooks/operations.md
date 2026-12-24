# Operations Runbook
# Yggdrasil rAthena Server — Betriebshandbuch

# ============================================================================
# 1. Starten und Stoppen
# ============================================================================

## 1.1 Docker
```bash
# Alle Services starten
cd packaging/docker
docker-compose up -d

# Alle Services stoppen
docker-compose down

# Einzelnen Service starten
docker-compose start login-server

# Einzelnen Service stoppen
docker-compose stop login-server

# Neustart
docker-compose restart login-server

# Status abfragen
docker-compose ps
```

## 1.2 Windows-Dienste
```powershell
# Alle Yggdrasil-Dienste auflisten
Get-Service | Where-Object { $_.Name -like "Yggdrasil*" }

# Dienst starten
Start-Service YggdrasilMapServer
Start-Service YggdrasilLoginServer
Start-Service YggdrasilCharServer
Start-Service YggdrasilWebServer

# Dienst stoppen
Stop-Service YggdrasilMapServer
Stop-Service YggdrasilLoginServer
Stop-Service YggdrasilCharServer
Stop-Service YggdrasilWebServer
```

## 1.3 Manuell
```bash
# Login-Server
./target/release/login-server --config config/login_athena.conf &

# Char-Server
./target/release/char-server --config config/char_athena.conf &

# Map-Server
./target/release/map-server --config config/map_athena.conf &

# Web-Server
./target/release/web-server --config config/web_athena.conf &

# Alle beenden
pkill -f login-server
pkill -f char-server
pkill -f map-server
pkill -f web-server
```

# ============================================================================
# 2. Status-Überwachung
# ============================================================================

## 2.1 Gesundheitschecks
```bash
# Web-Server Health
curl -f http://localhost:8080/health && echo "OK" || echo "FEHLER"

# Login-Server Health
curl -f http://localhost:6900/health && echo "OK" || echo "FEHLER"

# Char-Server Health
curl -f http://localhost:6901/health && echo "OK" || echo "FEHLER"

# Map-Server Health
curl -f http://localhost:6902/health && echo "OK" || echo "FEHLER"
```

## 2.2 Docker-Status
```bash
# Container-Status
docker-compose ps

# Ressourcennutzung
docker stats

# Logs (letzte 50 Zeilen)
docker-compose logs --tail=50

# Logs in Echtzeit
docker-compose logs -f
```

## 2.3 Log-Dateien (Windows/Manuell)
```
logs/login.log
logs/char.log
logs/map.log
logs/web.log
```

## 2.4 Wichtige Log-Muster
| Muster | Bedeutung | Aktion |
|--------|-----------|--------|
| `ERROR` | Kritischer Fehler | Sofort untersuchen |
| `WARN` | Warnung | Beobachten |
| `INFO` | Normaler Betrieb | Keine Aktion |
| `DEBUG` | Debug-Information | Nur bei Fehlersuche |

# ============================================================================
# 3. Backup und Restore
# ============================================================================

## 3.1 Datenbank-Backup
```bash
# MySQL/MariaDB Backup
mysqldump -u ragnarok -p ragnarok > backup_$(date +%Y%m%d_%H%M%S).sql

# Docker-Container Backup
docker-compose exec db mysqldump -u ragnarok -p ragnarok > backup_$(date +%Y%m%d_%H%M%S).sql
```

## 3.2 Datenbank-Restore
```bash
# MySQL/MariaDB Restore
mysql -u ragnarok -p ragnarok < backup_YYYYMMDD_HHMMSS.sql

# Docker-Container Restore
cat backup_YYYYMMDD_HHMMSS.sql | docker-compose exec -T db mysql -u ragnarok -p ragnarok
```

## 3.3 Konfigurations-Backup
```bash
# Alle Configs sichern
tar czf config_backup_$(date +%Y%m%d).tar.gz config/

# Windows
7z a config_backup_YYYYMMDD.7z "C:\Program Files\Yggdrasil\config\*"
```

## 3.4 Volume-Backup (Docker)
```bash
# Datenbank-Volume sichern
docker run --rm -v yggdrasil-db-data:/source -v $(pwd):/backup alpine tar czf /backup/db_backup.tar.gz -C /source .

# Alle Volumes sichern
docker run --rm -v yggdrasil-db-data:/db -v $(pwd):/backup alpine tar czf /backup/db_backup.tar.gz -C /db .
```

# ============================================================================
# 4. Updates
# ============================================================================

## 4.1 Docker-Update
```bash
cd packaging/docker

# Neue Images bauen
docker-compose build --pull

# Services neu erstellen
docker-compose up -d

# Alte Images entfernen
docker image prune
```

## 4.2 Windows-Update
1. Neuen Installer herunterladen
2. Installer ausführen (automatisches Upgrade)
3. Dienste neu starten

## 4.3 Manuelles Update
```bash
# Neuesten Code abrufen
git pull

# Neu bauen
cargo build --release

# Dienste neu starten
# (Windows: Dienst neu starten, Linux: Prozess neu starten)
```

# ============================================================================
# 5. Skalierung
# ============================================================================

## 5.1 Horizontale Skalierung (Docker)
```bash
# Mehrere Map-Server-Instanzen
docker-compose up --scale map-server=3 -d

# Beachten: Login- und Char-Server sollten einzeln bleiben
# Map-Server benötigen Shared Storage für Maps
```

## 5.2 Vertikale Skalierung
- Erhöhen Sie CPU/RAM Limits in docker-compose.yml
- Erhöhen Sie Datenbank-Verbindungslimits
- Erhöhen Sie Thread-Anzahl in Konfigurationen

# ============================================================================
# 6. Wartungsfenster
# ============================================================================

| Aufgabe | Häufigkeit | Geschätzte Downtime |
|---------|------------|---------------------|
| Log-Rotation | Täglich | Keine |
| Datenbank-Backup | Täglich | Keine |
| Security-Updates | Wöchentlich | 5-10 Minuten |
| Major Release | Monatlich | 30-60 Minuten |
| Vollständiger Restore-Test | Quartalsweise | 60-120 Minuten |

# ============================================================================
# 7. Notfallmaßnahmen
# ============================================================================

## 7.1 Server reagiert nicht
```bash
# Docker: Container neu starten
docker-compose restart login-server char-server map-server web-server

# Windows: Dienst neu starten
Restart-Service YggdrasilMapServer -Force
```

## 7.2 Datenbank nicht erreichbar
```bash
# Docker: DB-Container prüfen
docker-compose logs db
docker-compose restart db

# Verbindungsprüfung
docker-compose exec db mysqladmin ping -u ragnarok -p
```

## 7.3 Port-Konflikt
```bash
# Belegter Port prüfen (Linux)
ss -tlnp | grep 6900

# Belegter Port prüfen (Windows)
netstat -ano | findstr 6900

# Alternativen Port in Konfiguration setzen
```
