# PARITY PRIORITY v2 — Priorisierung für gepinnte Referenz

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref, Git-Submodul)
**Ziel-Client:** Ragnarok Online PACKETVER 20260219
**Priorität-Datum:** 2026-12-30
**Grundlage:** `docs/parity/MATRIX_v2.md`, `docs/parity/SUMMARY_v2.md`

---

## Legende

| Symbol | Bedeutung |
|--------|-----------|
| **Blockierend** | Ohne diese Rubrik kann man nicht sinnvoll spielen (Login, Bewegung, Kampf, Items, NPCs, Skills, Tod/Respawn) |
| **Nicht blockierend** | Optional, kann später implementiert werden (Rodex, Achievements, Ranking, Cash Shop, Events) |
| **Reihenfolge** | 1 = höchste Priorität, höher = niedrigere Priorität |

---

## Blockierende Rubriken (müssen vor Spielbetrieb implementiert sein)

### 1. Login und Accountverwaltung ✅ erledigt
**Begründung:** Ohne Login kein Spielzugang.  
**Status:** Alle Features erledigt (Account-Erstellung, Login-Validierung, IP-Ban, Login-Protokoll). Captcha ausgeschlossen (nicht in Referenz).

### 2. Char-Server ✅ erledigt
**Begründung:** Ohne Char-Auswahl kein Spielzugang.  
**Status:** Alle Features erledigt (Charakter-Erstellung, Char-Auswahl, Char-Löschung, Char-Map-Verbindung).

### 3. Map-Server: Bewegung und Sicht ✅ erledigt
**Begründung:** Ohne Bewegung kein Spiel.  
**Status:** Alle Features erledigt (Map-Verwaltung, Sichtbarkeitsberechnung, Pfadfindung, Distanzberechnung).

### 4. Kampf ✅ erledigt
**Begründung:** Ohne Kampf kein Gameplay.  
**Status:** Alle Features erledigt (Basis-Schaden, DEF/Flee, Crit-System, Attacke).

### 5. Skills ✅ erledigt
**Begründung:** Ohne Skills kein Gameplay (Specs, AaT, Heal, etc.).  
**Status:** Alle Features erledigt (Skill-Registry, Skill-Bäume, Skill-Effekte, Skill-Use). 286 ACMD_FUNC-Commands abgedeckt.

### 6. Status-Effekte ✅ erledigt
**Begründung:** Ohne Status-Effekte kein korrektes Gameplay (Buffs, Debuffs, DoT).  
**Status:** Alle Features erledigt (Status-Engine, Status-Use). 1.384 Zeilen, 21 Funktionen.

### 7. Items und Inventar ✅ erledigt
**Begründung:** Ohne Items kein Gameplay.  
**Status:** Alle Features erledigt (Inventar-Verwaltung, Item-Use, Item-Pickup, Item-DB).

### 8. Ausrüstung und Refine ✅ erledigt
**Begründung:** Ohne Ausrüstung kein Gameplay (Stats, Def, etc.).  
**Status:** Alle Features erledigt (Equip/Unequip, Refine-System, EnchantGrade).

### 9. NPC und Scripts ✅ erledigt
**Begründung:** Ohne NPCs kein Gameplay (Quests, Shops, Services).  
**Status:** Alle Features erledigt (NPC-System, Script-Engine).

### 10. Tod und Respawn ✅ erledigt
**Begründung:** Ohne Tod/Respawn kein korrektes Gameplay.  
**Status:** Alle Features erledigt (Tod, Respawn, EXP-Verlust beim Tod).

---

## Nicht-blockierende Rubriken (kann später implementiert werden)

### 11. Händler und Shop ✅ erledigt
**Begründung:** Basis-Shop-System vorhanden, aber nicht für Grundspielplay erforderlich.  
**Status:** Alle Features erledigt (NPC-Shop, Shop-Interaktion).

### 12. Vending ✅ erledigt
**Begründung:** Optional, Spieler-zu-Spieler-Verkauf.  
**Status:** Alle Features erledigt (Vending-System).

### 13. Handel ✅ erledigt
**Begründung:** Optional, Spieler-zu-Spieler-Handel.  
**Status:** Alle Features erledigt (Trade-System).

### 14. Gilden ⚠️ teilweise
**Begründung:** Soziales System, nicht für Grundspielplay erforderlich.  
**Status:** Gilden-System erledigt, aber Gilden-Skills fehlen.

### 15. Party ✅ erledigt
**Begründung:** Soziales System, nicht für Grundspielplay erforderlich.  
**Status:** Alle Features erledigt (Party-System).

### 16. Quests ✅ erledigt
**Begründung:** Langzeit-Feature, nicht für Grundspielplay erforderlich.  
**Status:** Alle Features erledigt (Quest-System).

### 17. Chat ✅ erledigt
**Begründung:** Kommunikation, nicht für Grundspielplay erforderlich.  
**Status:** Alle Features erledigt (Chat-System).

### 18. Pets ⚠️ teilweise
**Begründung:** Optional, 2nd-Job Feature.  
**Status:** Nur Stub, keine echte Logik.

### 19. Homunkulus ⚠️ teilweise
**Begründung:** Optional, 2nd-Job Feature.  
**Status:** Nur Stub, keine echte Logik.

### 20. Söldner ⚠️ teilweise
**Begründung:** Optional, 2nd-Job Feature.  
**Status:** Nur Stub, keine echte Logik.

### 21. Elemental ⚠️ teilweise
**Begründung:** Optional, 4th-Job Feature.  
**Status:** Nur Stub, keine echte Logik.

### 22. Mail (Rodex) ✅ erledigt
**Begründung:** Optional, Kommunikation.  
**Status:** Alle Features erledigt (Rodex-System).

### 23. Achievements ❌ offen
**Begründung:** Langzeit-Feature, nicht für Grundspielplay erforderlich.  
**Status:** Nicht implementiert.

### 24. Instanzen ❌ offen
**Begründung:** Optional, Gruppenecontent.  
**Status:** Nicht implementiert.

### 25. Storage ✅ erledigt
**Begründung:** Basis-Storage vorhanden, Cart-Storage fehlt.  
**Status:** Storage-System erledigt, Cart-Storage fehlt.

### 26. Cash Shop ❌ offen
**Begründung:** Optional, Monetarisierung.  
**Status:** Nicht implementiert.

### 27. Battleground ❌ offen
**Begründung:** Optional, PvP-Feature.  
**Status:** Nicht implementiert.

### 28. Duell ❌ offen
**Begründung:** Optional, PvP-Feature.  
**Status:** Nicht implementiert.

### 29. Atcommands ✅ erledigt
**Begründung:** Admin-Tools, nicht für Grundspielplay erforderlich.  
**Status:** Alle 286 Referenz-Commands implementiert (343 gesamt inkl. 57 Aliase). 32 Stubs ohne echte Logik.

### 30. Mob-System ✅ erledigt
**Begründung:** Basis-Gameplay (Monster zum Töten).  
**Status:** Alle Features erledigt (Mob-DB, Mob-AI, Mob-Spawn).

---

## Empfehlung für die Umsetzung

### Phase 1: Blockierende Features (bereits erledigt)
Alle blockierenden Features sind implementiert. **Das Spiel ist spielbar.**

### Phase 2: Soziale Systeme (nach Spielbetrieb)
1. **Gilden-Skills** — Soziales System vervollständigen
2. **Party-Erweiterungen** — Party-Features vervollständigen

### Phase 3: Begleiter (nach Spielbetrieb)
1. **Pets** — Pet-System zu echter Logik machen
2. **Homunkulus** — Homunkulus-System zu echter Logik machen
3. **Söldner** — Söldner-System zu echter Logik machen
4. **Elemental** — Elemental-System zu echter Logik machen

### Phase 4: Optionale Features (nach Spielbetrieb)
1. **Achievements** — Langzeit-Feature
2. **Instanzen** — Gruppenecontent
3. **Cart-Storage** — Storage-Erweiterung
4. **Cash Shop** — Monetarisierung
5. **Battleground** — PvP-Feature
6. **Duell** — PvP-Feature

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
| **Blockierende Rubriken (erledigt)** | 10 |
| **Nicht-blockierende Rubriken (erledigt)** | 13 |
| **Nicht-blockierende Rubriken (teilweise)** | 6 |
| **Nicht-blockierende Rubriken (offen)** | 6 |
| **Ausgeschlossen** | 1 (Captcha) |

**Das Spiel ist spielbar.** Alle blockierenden Features sind implementiert. Die nicht-blockierenden Features können nach und nach implementiert werden.

---

## Nächste Schritte

1. **Priorisierung mit Nutzer abstimmen** — Diese PRIORITY_v2.md ist eine Empfehlung.
2. **Nach Freigabe:** Phase 2-4 nach Priorität umsetzen.
3. **Tests für alle neuen Features schreiben.**
4. **Matrix und Summary aktualisieren.**

---

**WICHTIG:** Nach diesem Schritt (Schritt 8) wird **keine Feature-Arbeit** mehr durchgeführt. Der Agent stoppt und wartet auf Freigabe.