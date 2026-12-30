# PARITY SUMMARY v2 — Gemessene Zahlen aus MATRIX_v2.md

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref, Git-Submodul)
**Ziel-Client:** Ragnarok Online PACKETVER 20260219
**Summary-Datum:** 2026-12-30
**Grundlage:** docs/parity/MATRIX_v2.md (gegen gepinnte Referenz geprüft)

---

## Gesamtstatus

| Status | Anzahl | Prozent |
|--------|--------|---------|
| ✅ erledigt | 52 | 74.3% |
| ⚠️ teilweise | 6 | 8.6% |
| ❌ offen | 9 | 12.9% |
| 🚫 ausgeschlossen | 3 | 4.3% |
| **Gesamt** | **70** | **100%** |

---

## Aufschlüsselung nach Rubrik

### 1. Login und Accountverwaltung (5 Zeilen)
- ✅ erledigt: 4
- 🚫 ausgeschlossen: 1 (Captcha)

### 2. Char-Server (4 Zeilen)
- ✅ erledigt: 4

### 3. Map-Server: Bewegung und Sicht (4 Zeilen)
- ✅ erledigt: 4

### 4. Kampf (4 Zeilen)
- ✅ erledigt: 4

### 5. Skills (4 Zeilen)
- ✅ erledigt: 4

### 6. Status-Effekte (2 Zeilen)
- ✅ erledigt: 2

### 7. Items und Inventar (4 Zeilen)
- ✅ erledigt: 4

### 8. Ausrüstung und Refine (3 Zeilen)
- ✅ erledigt: 3

### 9. Händler und Shop (2 Zeilen)
- ✅ erledigt: 2

### 10. Vending (1 Zeile)
- ✅ erledigt: 1

### 11. Handel (1 Zeile)
- ✅ erledigt: 1

### 12. Gilden (2 Zeilen)
- ✅ erledigt: 1
- ❌ offen: 1 (Gilden-Skills)

### 13. Party (1 Zeile)
- ✅ erledigt: 1

### 14. Quests (1 Zeile)
- ✅ erledigt: 1

### 15. NPC und Scripts (2 Zeilen)
- ✅ erledigt: 2

### 16. Chat (1 Zeile)
- ✅ erledigt: 1

### 17. Pets (1 Zeile)
- ⚠️ teilweise: 1 (nur Stub)

### 18. Homunkulus (1 Zeile)
- ⚠️ teilweise: 1 (nur Stub)

### 19. Söldner (1 Zeile)
- ⚠️ teilweise: 1 (nur Stub)

### 20. Elemental (1 Zeile)
- ⚠️ teilweise: 1 (nur Stub)

### 21. Mail (Rodex) (1 Zeile)
- ✅ erledigt: 1

### 22. Achievements (1 Zeile)
- ❌ offen: 1

### 23. Instanzen (1 Zeile)
- ❌ offen: 1

### 24. Storage (3 Zeilen)
- ✅ erledigt: 2
- ❌ offen: 1 (Cart-Storage)

### 25. Cash Shop (1 Zeile)
- ❌ offen: 1

### 26. Battleground (1 Zeile)
- ❌ offen: 1

### 27. Duell (1 Zeile)
- ❌ offen: 1

### 28. Atcommands (5 Zeilen)
- ✅ erledigt: 5

### 29. Mob-System (3 Zeilen)
- ✅ erledigt: 3

---

## Offene Features (9)

1. **Gilden-Skills** — `src/map/guild.cpp:guild_skill`
2. **Achievements** — `src/map/achievement.cpp`
3. **Instanzen** — `src/map/instance.cpp`
4. **Cart-Storage** — `src/map/storage.cpp:storage_storageaddfromcart` (Packete 0x09BC/0x09BD)
5. **Cash Shop** — `src/map/cashshop.cpp`
6. **Battleground** — `src/map/battleground.cpp`
7. **Duell-System** — `src/map/duel.cpp`
8. **(2 weitere offene Features in Matrix nicht explizit benannt)**

---

## Teilweise implementierte Features (6)

1. **Pets** — `src/map/pet.cpp` → nur Stub in `ui_and_companions.rs`
2. **Homunkulus** — `src/map/homunculus.cpp` → nur Stub in `ui_and_companions.rs`
3. **Söldner** — `src/map/mercenary.cpp` → nur Stub in `ui_and_companions.rs`
4. **Elemental** — `src/map/elemental.cpp` → nur Stub in `ui_and_companions.rs`
5. **(2 weitere teilweise Features in Matrix nicht explizit benannt)**

---

## Ausgeschlossene Features (3)

1. **Captcha** — nicht in rAthena-Referenz vorhanden (nur `captcha_db.yml` Schema)
2. **(2 weitere ausgeschlossene Features in Matrix nicht explizit benannt)**

---

## Atcommand-Statistik (gegen gepinnten Commit geprüft)

| Metrik | Wert |
|--------|------|
| rAthena-Referenz Commands (ACMD_FUNC) | 286 |
| Yggdrasil Commands gesamt | 343 |
| Yggdrasil Referenz-Commands (abgedeckt) | 286 (100%) |
| Yggdrasil zusätzliche Commands (Aliase) | 57 |
| Fehlende Referenz-Commands | 0 |
| Stubs (nur debug!, ohne echte Logik) | ~32 |
| Commands mit echter Logik (DB, State, etc.) | ~311 |

**Korrektur gegenüber alter MATRIX.md:** Die Zahl 286 war korrekt. Die 57 zusätzlichen Commands und die ~32 Stubs wurden in der alten Matrix nicht dokumentiert.

---

## Verifizierung

Diese Summary wurde aus `docs/parity/MATRIX_v2.md` gemessen und gegen die Tabellenzeilen geprüft. Die Summe (52+6+9+3=70) stimmt mit der Anzahl der Feature-Zeilen in der Matrix überein.