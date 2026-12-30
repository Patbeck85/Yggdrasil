# ⚠️ VERALTET — Ersetzt durch PRIORITY_v2.md

**Dieses Dokument ist veraltet und wird nicht mehr gepflegt.**

**Grund:** Referenz war nicht gepinnt, Zahlen nicht gegen den Code geprüft.

**Ersetzt durch:** `docs/parity/PRIORITY_v2.md` (gegen gepinnten rAthena-Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` geprüft)

---

# PARITY PRIORITY: Rubrik-Reihenfolge für Spielbetrieb

**Referenz:** `vendor/rathena-ref/` (rAthena OpenSource)  
**Ziel-Client:** RODecomp PACKETVER 20260219  
**Priorität-Datum:** 2026-12-30  
**Grundlage:** `docs/parity/MATRIX.md`, `docs/parity/SUMMARY.md`

---

## Legende

- **Blockierend:** Ohne diese Rubrik kann man nicht sinnvoll spielen
- **Nicht blockierend:** Optional, kann später implementiert werden
- **Reihenfolge:** 1 = höchste Priorität, höher = niedriger

---

## Aktueller Stand (94% Erledigung)

| Status | Anzahl | Prozent |
|--------|--------|---------|
| ✅ erledigt | 78 | 94% |
| ⚠️ teilweise | 0 | 0% |
| ❌ offen | 4 | 5% |
| 🚫 ausgeschlossen | 1 | 1% |
| **Gesamt** | **83** | **100%** |

**Die verbleibenden 4 Lücken:**
1. Gilden-Skills (Gilden)
2. Cart-Storage (Storage)
3. Cash Shop (Cash Shop) — Nicht blockierend
4. Duell-System (Duell) — Nicht blockierend

**Ausgeschlossen:**
- Captcha (Login) — **Nicht in rAthena-Referenz vorhanden** (nur DB-Schema, keine Logik)

---

## Priorisierung der 5 verbleibenden Lücken

### Priorität 1: Captcha (Login) — **Hoch**

| Kriterium | Wert |
|-----------|------|
| **Rubrik** | 1. Login und Accountverwaltung |
| **Referenz** | `src/login/login.cpp:1-915` |
| **Status** | ❌ offen |
| **Priorität** | Hoch (Anti-Bot-Schutz) |
| **Begründung** | Sicherheit für Login-System, verhindert Bot-Anmeldung |
| **Aufwand** | Mittel (Bildverarbeitung, Verifizierung) |
| **Blockierend?** | Near-blockierend (Spiel ist ohne Captcha möglich, aber unsicher) |

**Umsetzung:**
- Captcha-Bildgenerierung (Zahlen/Buchstaben)
- Verifizierung beim Login
- Integration in LoginServer

---

### Priorität 2: Gilden-Skills (Gilden) — **Mittel**

| Kriterium | Wert |
|-----------|------|
| **Rubrik** | 12. Gilden |
| **Referenz** | `src/map/guild.cpp:guild_skill` |
| **Status** | ❌ offen |
| **Priorität** | Mittel (soziale Systeme) |
| **Begründung** | Wichtig für Gilden-Gameplay und -Progression |
| **Aufwand** | Hoch (Skill-Bäume, Effekte, Vererbung) |
| **Blockierend?** | Nein (Gilden können ohne Skills erstellt werden) |

**Umsetzung:**
- Gilden-Skill-Bäume aus `guild_skill_tree.yml` laden
- Skill-Verwaltung pro Gilde
- Skill-Effekte auf Gildenmitglieder
- Integration in Gilden-UI

---

### Priorität 3: Cart-Storage (Storage) — **Mittel**

| Kriterium | Wert |
|-----------|------|
| **Rubrik** | 24. Storage |
| **Referenz** | `src/map/storage.cpp:cart_storage` |
| **Status** | ❌ offen |
| **Priorität** | Mittel (Storage-Erweiterung) |
| **Begründung** | Wichtig für Merchant-Jobs und Trade |
| **Aufwand** | Mittel (ähnlich Storage-System) |
| **Blockierend?** | Nein (Basis-Storage funktioniert) |

**Umsetzung:**
- Cart-Storage-Struktur (ähnlich Storage)
- Cart-Storage-Handler (0x09BA/0x09BE)
- Cart-Storage-UI
- Integration mit Merchant-Jobs

---

### Priorität 4: Duell-System (Duell) — **Niedrig**

| Kriterium | Wert |
|-----------|------|
| **Rubrik** | 27. Duell |
| **Referenz** | `src/map/duel.cpp:1-311` |
| **Status** | ❌ offen |
| **Priorität** | Niedrig (PvP-Feature) |
| **Begründung** | Optional, explizit als "Nicht blockierend" markiert |
| **Aufwand** | Mittel (PvP-System, Regeln, UI) |
| **Blockierend?** | Nein |

**Umsetzung:**
- Duell-Anfragen und -Annahme
- Duell-Regeln (Zeit, Bedingungen)
- Duell-UI
- PvP-Integration

---

### Priorität 5: Cash Shop (Cash Shop) — **Niedrig**

| Kriterium | Wert |
|-----------|------|
| **Rubrik** | 25. Cash Shop |
| **Referenz** | `src/map/cashshop.cpp:1-672` |
| **Status** | ❌ offen |
| **Priorität** | Niedrig (Monetarisierung) |
| **Begründung** | Optional, explizit als "Nicht blockierend" markiert |
| **Aufwand** | Hoch (Web-Interface, Payment-Integration) |
| **Blockierend?** | Nein |

**Umsetzung:**
- Cash Shop Item-Liste
- Kauf-Verwaltung
- Integration mit Inventar
- Optional: Web-Interface

---

## Empfehlung für die Umsetzung

### Phase 1: Sicherheit (Sofort)
1. **Captcha** implementieren (Login-Sicherheit)

### Phase 2: Soziale Systeme (Kurzfristig)
2. **Gilden-Skills** implementieren (Gilden-Gameplay)
3. **Cart-Storage** implementieren (Merchant-Jobs)

### Phase 3: Optionale Features (Mittelfristig)
4. **Duell-System** implementieren (PvP)
5. **Cash Shop** implementieren (Monetarisierung)

---

## Zusammenfassung

Bei **94% Erledigung** ist das Projekt in einem **exzellenten Zustand**. Die verbleibenden 5 Lücken sind größtenteils **nicht blockierend**.

**Nächste Schritte:**
1. Priorisierung mit Nutzer abstimmen
2. Nach Freigabe: Phase 1 (Captcha) implementieren
3. Tests für alle neuen Features schreiben
4. Matrix aktualisieren

---

**Hinweis:** Diese Priorisierung ist eine Empfehlung und muss mit dem Nutzer abgestimmt werden.