# Referenz-Pinning für Parity-Prüfung

## rAthena-Referenz (Submodul)

| Attribut | Wert |
|----------|------|
| **URL** | https://github.com/rathena/rathena.git |
| **Commit-Hash** | `1c3305835acb7387463b9e1395c2b58082bc8a1b` |
| **Branch** | master (zum Zeitpunkt der Entscheidung, 2026-12-30) |
| **Lizenz** | GPL-3.0 (siehe vendor/rathena-ref/LICENSE) |
| **Pfad im Repo** | `vendor/rathena-ref` (Git-Submodul) |
| **Datum des Pinnings** | 2026-12-30 |

### Begründung des Pinnings

Der exakte Commit-Hash `1c3305835acb7387463b9e1395c2b58082bc8a1b` ist auf `refs/heads/master` des rAthena-Repositories gepinnt. Dieser Stand wird **nicht** auf einen neueren master-Zweig gezogen. Alle Parity-Prüfungen gegen rAthena-Code beziehen sich ausschließlich auf diesen Commit.

### Verifizierung

```bash
git ls-remote https://github.com/rathena/rathena.git 1c3305835acb7387463b9e1395c2b58082bc8a1b
# Erwartet: 1c3305835acb7387463b9e1395c2b58082bc8a1b  refs/heads/master
```

## RODecomp (NICHT eingebunden)

RODecomp wurde am 2026-12-30 geprüft und **nicht in das Repository aufgenommen**.

### Begründung

1. **Keine Lizenz gefunden** — Stand der Prüfung am 2026-12-30 wurde keine explizite Lizenzdatei im RODecomp-Repository gefunden.
2. **Rekonstruierter Code** — Der RODecomp-Client enthält aus dem Gravity-Client rekonstruierten Code, was rechtliche und lizenzrechtliche Bedenken aufwirft.
3. **Kein Submodul, keine Kopie** — Es werden keine Dateien aus RODecomp in das Yggdrasil-Repository übernommen.
4. **Referenz-Commit** — Nur der Name des Repositories und der Commit `a048fa97bba7b05ec862b786a8427471cb0941f7` werden als Referenz dokumentiert, ohne Code-Inhalte zu zitieren.
5. **Parity-Matrix benötigt RODecomp nicht** — Die Parity-Matrix (MATRIX_v2.md) arbeitet ausschließlich gegen die gepinnte rAthena-Referenz. Für keine Statusbestimmung der Matrix sind RODecomp-Inhalte erforderlich.

### Falls die Matrix RODecomp bräuchte

Sollte eine Statusbestimmung in der Matrix RODecomp-Inhalte erfordern, ist dieser Fall als **Blocker** zu melden und **nicht** durch Annahmen zu ersetzen.

## Zielversion

| Attribut | Wert |
|----------|------|
| **Ziel-Client** | Ragnarok Online (RODecomp) |
| **PACKETVER** | 20260219 |
| **Betriebsmodus** | Single-Server-Betrieb |

Die Matrix prüft die Yggdrasil-Implementierung gegen die gepinnte rAthena-Referenz (Commit `1c33058…`) mit Blick auf Kompatibilität zum Ziel-Client PACKETVER 20260219.

## Lizenz-Hinweis

rAthena steht unter der **GPL-3.0-Lizenz**. Die LICENSE-Datei des Submoduls (`vendor/rathena-ref/LICENSE`) bleibt unverändert erhalten. Details siehe `docs/parity/LICENSES.md`.