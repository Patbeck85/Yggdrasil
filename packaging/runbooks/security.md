# Security Runbook
# Yggdrasil rAthena Server — Sicherheitshandbuch

# ============================================================================
# 1. Netzwerksicherheit
# ============================================================================

## 1.1 Firewall-Regeln
Nur notwendige Ports öffnen:

| Port | Dienst | Quelle | Beschreibung |
|------|--------|--------|--------------|
| 6900/tcp | Login-Server | Intern/VPN | Client-Login |
| 6901/tcp | Char-Server | Intern | Charakter-Auswahl |
| 6902/tcp | Map-Server | Intern | Spielverlauf |
| 8080/tcp | Web-Server | Intern | Web-Interface |
| 3306/tcp | MariaDB | Intern nur | Datenbank (NICHT extern!) |

### Linux (ufw)
```bash
sudo ufw default deny incoming
sudo ufw default allow outgoing
sudo ufw allow from 10.0.0.0/8 to any port 6900 proto tcp
sudo ufw allow from 10.0.0.0/8 to any port 6901 proto tcp
sudo ufw allow from 10.0.0.0/8 to any port 6902 proto tcp
sudo ufw allow from 10.0.0.0/8 to any port 8080 proto tcp
sudo ufw enable
```

### Windows (PowerShell)
```powershell
# Alte Regeln entfernen
Remove-NetFirewallRule -DisplayName "Yggdrasil*" -ErrorAction SilentlyContinue

# Neue Regeln hinzufügen
New-NetFirewallRule -DisplayName "Yggdrasil Login" -LocalPort 6900 -Protocol TCP -Action Allow -Profile Domain,Private
New-NetFirewallRule -DisplayName "Yggdrasil Char" -LocalPort 6901 -Protocol TCP -Action Allow -Profile Domain,Private
New-NetFirewallRule -DisplayName "Yggdrasil Map" -LocalPort 6902 -Protocol TCP -Action Allow -Profile Domain,Private
New-NetFirewallRule -DisplayName "Yggdrasil Web" -LocalPort 8080 -Protocol TCP -Action Allow -Profile Domain,Private
```

## 1.2 TLS/SSL
Für Produktionsumgebungen sollte TLS verwendet werden:

```bash
# Let's Encrypt Zertifikat erstellen
certbot certonly --standalone -d gameserver.example.com

# In docker-compose.yml hinzufügen:
volumes:
  - /etc/letsencrypt:/etc/letsencrypt:ro

# Web-Server auf HTTPS umstellen (siehe web_athena.conf)
```

# ============================================================================
# 2. Authentifizierung und Autorisierung
# ============================================================================

## 2.1 Passwort-Richtlinien
- Mindestlänge: 8 Zeichen
- Komplexität: Großbuchstaben, Kleinbuchstaben, Zahlen, Sonderzeichen
- Passwort-Historie: Letzte 5 Passwörter nicht wiederverwenden
- Passwort-Änderung alle 90 Tage empfohlen

## 2.2 Benutzerrechte (GM-Level)
| Level | Bezeichnung | Rechte |
|-------|-------------|--------|
| 0 | Spieler | Normale Spielrechte |
| 1 | Guide | Spieler helfen, einfache Befehle |
| 2 | GM | Spieler verwalten, Events |
| 3 | Admin | Server-Konfiguration, Datenbank |
| 99 | Owner | Voller Zugriff, alle Befehle |

## 2.3 Standard-Accounts ändern
Nach der Installation müssen Standard-Passwörter geändert werden:
```sql
-- Admin-Passwort ändern
UPDATE login SET user_pass = SHA2('neues_sicheres_passwort', 256) WHERE userid = 'admin';

-- Datenbank-Benutzer Passwort ändern
ALTER USER 'ragnarok'@'%' IDENTIFIED BY 'sicheres_datenbank_passwort';
FLUSH PRIVILEGES;
```

# ============================================================================
# 3. Datenschutz (DSGVO)
# ============================================================================

## 3.1 Gespeicherte Daten
| Tabelle | Enthält personenbezogene Daten? | Aufbewahrung |
|---------|--------------------------------|--------------|
| `login` | Ja (Email, IP, UserID) | Solange Konto besteht |
| `char` | Nein (Charaktername nur) | Solange Konto besteht |
| Log-Dateien | Ja (IP-Adressen) | 30 Tage |

## 3.2 Datenlöschung auf Anfrage
```sql
-- Konto und alle Charaktere löschen
DELETE FROM \`char\` WHERE account_id = 12345;
DELETE FROM login WHERE account_id = 12345;

-- IP-Adressen in Logs anonymisieren (manuell erforderlich)
```

## 3.3 Daten-Export
```sql
-- Alle Daten eines Benutzers exportieren
SELECT * FROM login WHERE account_id = 12345;
SELECT * FROM \`char\` WHERE account_id = 12345;
```

# ============================================================================
# 4. Geheimnis-Management (Secrets)
# ============================================================================

## 4.1 Passwörter nicht im Klartext
Verwenden Sie Environment-Variablen oder Secret-Manager:

```yaml
# docker-compose.yml (sicher)
services:
  db:
    environment:
      - MYSQL_ROOT_PASSWORD=${DB_ROOT_PASSWORD}
      - MYSQL_PASSWORD=${DB_PASSWORD}
```

```bash
# .env Datei (nicht ins Git committen!)
DB_ROOT_PASSWORD=geheimes_root_passwort
DB_PASSWORD=geheimes_db_passwort
```

```bash
# .env Datei erstellen
cat > packaging/docker/.env << 'EOF'
DB_ROOT_PASSWORD=change_this_in_production
DB_PASSWORD=change_this_in_production
EOF

# .env zu .gitignore hinzufügen
echo "packaging/docker/.env" >> .gitignore
```

## 4.2 Verschlüsselte Konfiguration
Sensible Konfigurationswerte sollten verschlüsselt gespeichert werden:
- Verwendung von HashiCorp Vault empfohlen
- Alternativ: Datei-Berechtigungen einschränken (`chmod 600`)

# ============================================================================
# 5. Audit-Logging
# ============================================================================

## 5.1 Protokollierte Ereignisse
| Ereignis | Log-Datei | Aufbewahrung |
|----------|-----------|--------------|
| Login-Erfolg | login.log | 90 Tage |
| Login-Fehler | login.log | 90 Tage |
| Charakter-Erstellung | char.log | 90 Tage |
| Item-Transfer | map.log | 90 Tage |
| GM-Befehle | map.log | 365 Tage |
| Datenbank-Änderungen | db-audit.log | 365 Tage |

## 5.2 Log-Rotation
```bash
# Linux (logrotate)
/var/log/yggdrasil/*.log {
    daily
    rotate 30
    compress
    delaycompress
    missingok
    notifempty
    create 0640 rathena rathena
}
```

# ============================================================================
# 6. Incident Response
# ============================================================================

## 6.1 Verdacht auf Kompromittierung
1. Server sofort vom Netzwerk trennen
2. Logs sichern (Kopie erstellen)
3. Datenbank-Backup erstellen
4. Alle Passwörter zurücksetzen
5. Forensische Analyse durchführen
6. Behörden informieren (falls erforderlich)

## 6.2 Datenleck
1. Ausmaß des Lecks bestimmen
2. Betroffene Benutzer benachrichtigen
3. Datenschutzbehörde informieren (DSGVO: 72 Stunden)
4. Sicherheitslücke schließen
5. Post-Mortem durchführen

# ============================================================================
# 7. Regelmäßige Sicherheitsprüfungen
# ============================================================================

| Prüfung | Häufigkeit | Verantwortlich |
|---------|------------|----------------|
| Passwort-Stärke prüfen | Monatlich | Administrator |
| Firewall-Regeln überprüfen | Monatlich | Administrator |
| Security-Updates installieren | Wöchentlich | Administrator |
| Penetrationstest | Jährlich | Externer Dienstleister |
| Backup-Restore-Test | Quartalsweise | Administrator |
| Zugriffsrechte überprüfen | Quartalsweise | Administrator |
