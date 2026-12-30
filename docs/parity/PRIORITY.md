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

## Blockierende Rubriken (müssen vor Spielbetrieb implementiert sein)

### Priorität 1: Grundlegender Spielzugang

| Rubrik | Status | Begründung |
|--------|--------|------------|
| **1. Login und Accountverwaltung** | ⚠️ teilweise | Ohne Login kein Spielzugang. IP-Ban und Captcha fehlen. |
| **2. Char-Server** | ✅ erledigt | Char-Erstellung und -Auswahl funktionieren. Char-Löschung teilweise. |
| **3. Map-Server: Bewegung und Sicht** | ✅ erledigt | Bewegung und Sicht funktionieren. |

### Priorität 2: Kern-Gameplay

| Rubrik | Status | Begründung |
|--------|--------|------------|
| **4. Kampf** | ✅ erledigt | Schadensformeln funktionieren. |
| **5. Skills** | ⚠️ teilweise | Nur MVP-Skills implementiert (ca. 20/500). Basis-Skills für alle Jobs nötig. |
| **6. Status-Effekte** | ⚠️ teilweise | Nur basis Status-Effekte (ca. 50/500). Basis-Status-Effekte nötig. |
| **7. Items und Inventar** | ✅ erledigt | Items und Inventar funktionieren. |
| **30. Tod und Respawn** | ✅ erledigt | Tod und Respawn funktionieren. |

### Priorität 3: Interaktion und Fortschritt

| Rubrik | Status | Begründung |
|--------|--------|------------|
| **8. Ausrüstung und Refine** | ⚠️ teilweise | Equipment funktioniert, Refine fehlt. |
| **14. Quests** | ✅ erledigt | Quests funktionieren. |
| **15. NPC und Scripts** | ✅ erledigt | NPCs und Scripts funktionieren. |
| **29. Mob-System** | ✅ erledigt | Mobs funktionieren. |

### Priorität 4: Soziale Systeme

| Rubrik | Status | Begründung |
|--------|--------|------------|
| **12. Gilden** | ⚠️ teilweise | Nur basis Gilden-Features. Gilden-Skills fehlen. |
| **13. Party** | ✅ erledigt | Parties funktionieren. |
| **16. Chat** | ✅ erledigt | Chat funktioniert. |

### Priorität 5: Weitere Systeme

| Rubrik | Status | Begründung |
|--------|--------|------------|
| **9. Händler und Shop** | ⚠️ teilweise | BuyingStore funktioniert, Shop-Suche fehlt. |
| **10. Vending** | ✅ erledigt | Vending funktioniert. |
| **11. Handel** | ✅ erledigt | Handel funktioniert. |
| **24. Storage** | ✅ erledigt | Storage funktioniert, Cart-Storage fehlt. |

---

## Nicht-blockierende Rubriken (können später implementiert werden)

### Priorität 6: Optionale Systeme

| Rubrik | Status | Begründung |
|--------|--------|------------|
| **17. Pets** | ⚠️ teilweise | Pets sind optional, nicht für Grundspielplay nötig. |
| **18. Homunkulus** | ⚠️ teilweise | Homunkulus ist 2nd-Job Feature, optional. |
| **19. Söldner** | ⚠️ teilweise | Söldner ist 2nd-Job Feature, optional. |
| **23. Instanzen** | ⚠️ teilweise | Instanzen sind optional, nicht für Grundspielplay nötig. |
| **26. Battleground** | ⚠️ teilweise | Battleground ist PvP-Feature, optional. |
| **28. Atcommands** | ⚠️ teilweise | Atcommands sind Admin-Features, nicht für Spieler nötig. |

### Priorität 7: Später implementieren

| Rubrik | Status | Begründung |
|--------|--------|------------|
| **20. Elemental** | ❌ offen | Elemental ist 4th-Job Feature, sehr optional. |
| **21. Mail (Rodex)** | ✅ erledigt | Mail ist bereits implementiert, aber nicht blockierend. |
| **22. Achievements** | ✅ erledigt | Achievements sind bereits implementiert, aber nicht blockierend. |
| **25. Cash Shop** | ❌ offen | Cash Shop ist optional, nicht für Grundspielplay nötig. |
| **27. Duell** | ❌ offen | Duell ist PvP-Feature, optional. |

---

## Empfehlung für die Umsetzung

### Phase 1: Blockierende Lücken schließen (Sofort)

1. **Login:** IP-Ban und Captcha implementieren
2. **Char-Server:** Char-Löschung vervollständigen
3. **Skills:** Basis-Skills für alle Jobs implementieren (mind. 50/500)
4. **Status-Effekte:** Basis-Status-Effekte implementieren (mind. 50/500)
5. **Ausrüstung:** Refine implementieren

### Phase 2: Soziale Systeme vervollständigen (Kurzfristig)

6. **Gilden:** Gilden-Skills implementieren
7. **Händler:** Shop-Suche implementieren
8. **Storage:** Cart-Storage implementieren

### Phase 3: Optionale Systeme (Mittelfristig)

9. **Pets:** Pet-System vervollständigen
10. **Homunkulus:** Homunkulus-System vervollständigen
11. **Söldner:** Söldner-System vervollständigen
12. **Instanzen:** Instanz-System vervollständigen
13. **Battleground:** Battleground-System vervollständigen

### Phase 4: Später implementieren (Langfristig)

14. **Elemental:** Elemental-System implementieren
15. **Cash Shop:** Cash Shop implementieren
16. **Duell:** Duell-System implementieren
17. **Atcommands:** Alle Atcommands implementieren

---

## Blockierende Kriterien

Eine Rubrik ist **blockierend**, wenn:
- Ohne sie kann man sich nicht einloggen
- Ohne sie kann man keinen Charakter auswählen
- Ohne sie kann man sich nicht bewegen
- Ohne sie kann man nicht kämpfen
- Ohne sie kann man keine Items verwenden
- Ohne sie kann man keine NPCs ansprechen
- Ohne sie kann man nicht sterben und respawnen

Eine Rubrik ist **nicht blockierend**, wenn:
- Sie optional ist und das Grundspielplay nicht beeinflusst
- Sie für Langzeit-Features nötig ist (Achievements, Ranking)
- Sie für 2nd-Job oder 4th-Job Features nötig ist (Homunkulus, Elemental)
- Sie für PvP-Features nötig ist (Duell, Battleground)

---

## Nächste Schritte

1. **Freigabe:** Diese Priorisierung muss mit dem Nutzer abgestimmt werden
2. **Umsetzung:** Nach Freigabe wird Phase 1 implementiert
3. **Tests:** Für alle neuen Features Tests schreiben
4. **Matrix aktualisieren:** Status in MATRIX.md aktualisieren

---

**Hinweis:** Diese Priorisierung ist eine Empfehlung und muss mit dem Nutzer abgestimmt werden. Der Agent stoppt nach diesem Schritt und wartet auf Freigabe.