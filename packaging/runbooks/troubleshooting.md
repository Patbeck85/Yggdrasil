# Troubleshooting Runbook
# Yggdrasil rAthena Server — Fehlerbehebung

# ============================================================================
# 1. Häufige Probleme und Lösungen
# ============================================================================

## 1.1 Server startet nicht

### Symptom
Der Server-Prozess beendet sich sofort nach dem Start.

### Mögliche Ursachen
- Konfigurationsdatei nicht gefunden
- Port bereits belegt
- Datenbank nicht erreichbar
- Fehlende Berechtigungen

### Lösung
```bash
# Logs prüfen
docker-compose logs login-server char-server map-server web-server

# Oder bei Windows/Manuell:
cat logs/login.log
cat logs/char.log
cat logs/map.log
cat logs/web.log

# Port-Belegung prüfen (Linux)
ss -tlnp | grep -E '6900|6901|6902|8080'

# Port-Belegung prüfen (Windows)
netstat -ano | findstr 6900

# Datenbank-Verbindung testen
docker-compose exec db mysqladmin ping -u ragnarok -p
```

## 1.2 Client kann sich nicht verbinden

### Symptom
Der Spiel-Client kann keine Verbindung zum Server aufbauen.

### Mögliche Ursachen
- Falsche IP-Adresse im Client
- Firewall blockiert Ports
- Server läuft nicht

### Lösung
```bash
# Server-Status prüfen
docker-compose ps

# Firewall-Regeln (Linux)
sudo ufw status
sudo ufw allow 6900/tcp
sudo ufw allow 6901/tcp
sudo ufw allow 6902/tcp
sudo ufw allow 8080/tcp

# Firewall-Regeln (Windows PowerShell)
Get-NetFirewallRule | Where-Object { $_.LocalPort -eq "6900" }
New-NetFirewallRule -DisplayName "Yggdrasil Login" -LocalPort 6900 -Protocol TCP -Action Allow
```

## 1.3 Charakter-Daten verschwunden

### Symptom
Erstellte Charaktere sind nach Neustart weg.

### Mögliche Ursachen
- Docker-Volume nicht persistent
- Datenbank nicht korrekt konfiguriert
- Falscher Datenbank-Pfad

### Lösung
```bash
# Volumes prüfen
docker volume ls | grep yggdrasil

# Datenbank-Integrität prüfen
docker-compose exec db mysql -u ragnarok -p -e "SELECT COUNT(*) FROM ragnarok.\`char\`;"

# Volume-Mounts in docker-compose.yml prüfen
```

## 1.4 Hohe Latenz / Lag

### Symptom
Spieler erleben Verzögerungen im Spiel.

### Mögliche Ursachen
- Netzwerk-Probleme
- CPU/RAM überlastet
- Datenbank-Abfragen langsam

### Lösung
```bash
# Ressourcennutzung prüfen
docker stats

# Datenbank-Slow-Query-Log aktivieren
docker-compose exec db mysql -u ragnarok -p -e "SHOW VARIABLES LIKE 'slow_query_log';"

# Server-Logs auf Warnungen prüfen
docker-compose logs map-server | grep -i "warn\|error\|lag"
```

## 1.5 Item-Duplikation

### Symptom
Spieler haben mehr Items als sie sollten.

### Mögliche Ursachen
- Race-Condition bei Item-Transfers
- Netzwerk-Unterbrechung während Transaktion
- Datenbank-Transaktionsfehler

### Lösung
```bash
# Item-Integrität prüfen
docker-compose exec db mysql -u ragnarok -p -e "
  SELECT char_id, item_id, SUM(amount) as total
  FROM character_inventory
  GROUP BY char_id, item_id
  HAVING total > 9999;
"

# Duplizierte Items entfernen (vorsichtig!)
# Erst Backup machen, dann manuell korrigieren
```

# ============================================================================
# 2. Debugging-Anleitung
# ============================================================================

## 2.1 Log-Level erhöhen
```bash
# In Konfigurationsdateien ändern:
log_level: "debug"

# Oder über Environment-Variable (Docker):
export RUST_LOG=debug
```

## 2.2 Einzelnen Container debuggen
```bash
# In Container einsteigen
docker-compose exec login-server bash

# Prozesse auflisten
ps aux

# Netzwerkverbindungen
netstat -tlnp

# Dateisystem prüfen
ls -la /app/
```

## 2.3 Rust-Panic abfangen
```bash
# RUST_BACKTRACE=1 für detaillierte Stack-Traces
export RUST_BACKTRACE=1

# Oder in docker-compose.yml environment hinzufügen:
environment:
  - RUST_BACKTRACE=1
```

## 2.4 Speicher-Leaks finden
```bash
# Docker: Speichernutzung überwachen
docker stats --format "table {{.Name}}\t{{.MemUsage}}"

# Valgrind (nur bei manueller Installation):
valgrind --tool=memcheck ./target/debug/login-server
```

# ============================================================================
# 3. Escalation-Path
# ============================================================================

| Schweregrad | Symptom | Reaktionszeit | Eskalation an |
|-------------|---------|---------------|---------------|
| S1 Critical | Server abgestürzt, Datenverlust | 15 Minuten | Lead Developer |
| S2 High | Wichtige Funktion defekt | 1 Stunde | Senior Developer |
| S3 Medium | Kleinere Fehler, Performance | 4 Stunden | Entwickler |
| S4 Low | Kosmetische Probleme | 24 Stunden | Support |

## 3.1 Kontakt
- Lead Developer: dev@yggdrasil.example.com
- Support: support@yggdrasil.example.com
- Notfall-Telefon: +49-XXX-XXX-XXXX
