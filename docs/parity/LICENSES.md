# Lizenz-Dokumentation für externe Referenzen

## rAthena (vendor/rathena-ref)

| Attribut | Wert |
|----------|------|
| **Lizenz** | GNU General Public License v3.0 (GPL-3.0) |
| **Fundstelle** | `vendor/rathena-ref/LICENSE` |
| **Submodul-Commit** | `1c3305835acb7387463b9e1395c2b58082bc8a1b` |
| **Pfad im Repo** | `vendor/rathena-ref` (Git-Submodul) |
| **Status** | Eingebunden als Submodul, unverändert |

### Lizenztext-Verweis

Der vollständige Lizenztext befindet sich in `vendor/rathena-ref/LICENSE` (GPL-3.0). Die Datei bleibt im Submodul unverändert erhalten.

## RODecomp (NICHT eingebunden)

| Attribut | Wert |
|----------|------|
| **Lizenz** | Keine Lizenz gefunden (Stand: 2026-12-30) |
| **Repository** | https://github.com/rathena/rodecomp (Referenz-Commit `a048fa97bba7b05ec862b786a8427471cb0941f7`) |
| **Status** | **NICHT eingebunden** — kein Submodul, keine Dateikopie, keine Zitate |

### Begründung der Nicht-Einbindung

1. **Keine explizite Lizenz gefunden** — Bei der Prüfung am 2026-12-30 wurde keine Lizenzdatei im RODecomp-Repository gefunden.
2. **Rekonstruierter Code** — RODecomp enthält aus dem Gravity-Client rekonstruierten Code, was lizenzrechtliche und urheberrechtliche Bedenken aufwirft.
3. **Kein Bedarf für Parity-Matrix** — Die Parity-Matrix (`docs/parity/MATRIX_v2.md`) arbeitet ausschließlich gegen die gepinnte rAthena-Referenz. Für keine Statusbestimmung sind RODecomp-Inhalte erforderlich.

### Was darf dokumentiert werden?

Erlaubt ist nur:
- Verweis auf den Repo-Namen ("RODecomp")
- Verweis auf den Commit-Hash `a048fa97bba7b05ec862b786a8427471cb0941f7`
- Aussage, dass die Matrix keine RODecomp-Inhalte benötigt

**Nicht erlaubt:**
- Zitieren von Code-Inhalten aus RODecomp
- Datei-Kopien aus RODecomp ins Repo
- RODecomp als Git-Submodul

### Falls die Matrix RODecomp bräuchte

Sollte eine Statusbestimmung in der Parity-Matrix RODecomp-Inhalte erfordern, ist dieser Fall als **Blocker** zu melden und **nicht** durch Annahmen zu ersetzen.

## Yggdrasil (dieses Repo)

| Attribut | Wert |
|----------|------|
| **Lizenz** | (Siehe LICENSE im Repo-Stammverzeichnis, falls vorhanden) |
| **Hauptkomponenten** | rathena-map, rathena-login, rathena-char, rathena-protocol, rathena-common, rathena-db, rathena-game, rathena-script, rathena-tools, rathena-web |
| **Externe Abhängigkeiten** | siehe `deny.toml` und `Cargo.lock` |

Alle externen Abhängigkeiten werden durch `cargo deny check` validiert. Die Konfiguration in `deny.toml` ignoriert nur Advisories, die ausschließlich den `yggdrasil-launcher` (egui/eframe GUI-Stack) betreffen, nicht die Kern-Server-Crates.

## Prüfberechtigung

Diese Lizenz-Dokumentation wurde am **2026-12-30** erstellt und geprüft. Bei Änderungen an den externen Referenzen oder neuen Erkenntnissen zur Lizenzierung ist diese Datei zu aktualisieren.