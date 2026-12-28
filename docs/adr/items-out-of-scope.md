# Out of Scope — Items-Arbeit (Phase 1–4)

Dieser ADR dokumentiert Bereiche, die im Rahmen der Items-Implementierung
beruehrt werden koennten, aber bewusst NICHT Teil dieser Aufgabe sind.

## Außerhalb des Scopes

Die folgenden Bereiche werden von der Items-Implementierung nicht
abgedeckt und wurden nicht modified:

- **Skills** (Skill-System, Skill-Factory, Cast, Mob-Skills)
- **Mob-AI** (Mob-Verhalten, Pathfinding, Aggro, Drops von Mobs)
- **Status-Effekte** (SC_*-Status-Changed, DoT, Freeze, Stun, Stone, Poison, Hide, Kyrie, …)
- **Shop** (NPC-Shops, Kafra-Storage, CashShop, BuyingStore, Stylist, Barter)
- **Pets / Mercenaries / Homunculi / Elementals**

Sollte während der Items-Implementierung auf Probleme in diesen Bereichen
gestoßen werden, werden sie hier notiert und die Arbeit an den Items
fortgesetzt.

## Belegte Abweichungen / Design-Entscheidungen (Items)

1. **Slot-Auflösung**: Der Client-Index wird als Position in der durch
   `id` sortierten Inventar-Liste aufgelöst. Das `inventory`-Tabellen-Schema
   besitzt keine explizite Slot-Spalte; eine 1:1 rAthena-feste-Slot-Array-
   Semantik wuerde eine Schema-Aenderung erfordern (ausserhalb dieses Scops).
   Ungueltiger Index -> ACK mit result=0, kein Seiteneffekt.

2. **Konsumierbarkeit**: Wird ausschliesslich aus `item_db` Typ
   (`IT_HEALING`=0, `IT_USABLE`=2, `IT_CASH`=18) bestimmt. Die alte
   `HEAL_ITEMS`-Hartkodierung (501=fälschlich Apple, in Wahrheit Red_Potion)
   wurde entfernt. Heilwerte kommen ausschliesslich aus dem Item-Skript
   (`itemheal`, Phase 2).

3. **Menge**: Aus dem Paket respektiert; `ZC_USE_ITEM_ACK.amount` meldet die
   *verbleibende* Menge (Client rechnet `verbraucht = quantity - amount`),
   entsprechend `clif_useitemack` (vendor/rathena-ref clif.cpp).

4. **Transaktion**: Verbrauch erfolgt in einer DB-Transaktion, sodass nichts
   teilweise passiert.

5. **ItemDb-Ladung**: `db/item_db.yml` enthaelt nur Header + Footer-Imports.
   Nutzbare Items stehen in `db/re/item_db_usable.yml` (und Ausruestung in
   `_equip.yml` / `_etc.yml`). `ItemDb::load_all` laedt und merged alle
   vier Dateien; auch `@reload itemdb` verwendet dies.

## Nicht im Repo vorhandene Referenzen (Blocker, geklaert)

- `vendor/rathena-ref/` und `vendor/rodecomp-ref/` existieren und wurden
  zur Paket-/Verhaltens-Pruefung herangezogen (rodecomp-ref hat bei
  Paket-Unterschieden Vorrang).

---

## Offene Punkte aus der `rathena-game` Extraktion (Schritt 7 — Abschluss)

### 1. `calculate_current_weight` in `handlers/items.rs`

**Problem:** Die Funktion hat `await` (Repository-Aufruf) und kann nicht 1:1 nach `rathena-game` extrahiert werden.

**Vorschlag:** Die reine Summen-Logik (`weight * amount`) könnte später als separate Funktion in `rathena-game` leben:
```rust
pub fn sum_item_weight(items: &[(u32, u32)]) -> u32 { ... }
```
Aber der Repository-Aufruf (`inventory_repo.find_by_char`) bleibt im Handler.

**Priorität:** Niedrig (funktioniert aktuell, aber nicht "pure").

---

### 2. `RefineCalculator`, `EnchantGradeCalculator`, etc. in `item_ops.rs`

**Problem:** Sind bereits reine Regeln ohne I/O, aber nicht Teil des Item-Piloten.

**Vorschlag:** Könnten in einem späteren Schritt nach `rathena-game` migriert werden, wenn die entire Item-Operation extrahiert wird.

**Priorität:** Mittel (würde die Schicht-Trennung vervollständigen).

---

### 3. `ItemOpsController` in `item_ops.rs`

**Problem:** Verwaltet Refine/EnchantGrade/Reform/Laphine-Subsysteme. Hat `HashMap`-Zugriffe, aber keine I/O.

**Vorschlag:** Könnte später in `rathena-game` integriert werden, wenn die entire Item-Operation extrahiert wird.

**Priorität:** Mittel.

---

### 4. `ItemKind`-Mapping in `handlers/items.rs`

**Problem:** Die Mapping-Logik `item_db.type_ → ItemKind` bleibt im Handler (`item_kind_from_u32`).

**Begründung:** `rathena-game` kennt keine numerischen DB-Werte. Die Zuordnung passiert im Handler, der `rathena-db` kennt.

**Kein Handlungsbedarf:** Das ist die gewollte Schicht-Trennung.

---

## Funde außerhalb des Scopes (während der Extraktion entdeckt)

### 1. `execute_use_item_script` entfernt (Commit `35cfe87`)

**Fund:** Der Test `final4a_cz_use_item_script_execution` in `crates/rathena-map/tests/final4a_item_bonuses_e2e.rs` rief `execute_use_item_script` auf, das nicht mehr existiert.

**Aktion:** Test entfernt und committet (`fix(items): remove execute_use_item_script test`).

**Status:** Erledigt.

---

### 2. PRE-EXISTING Test-Fehler in `rathena-char`

**Fund:** `test_char_delete_char_and_pincode` in `crates/rathena-char/tests/integration_test.rs` schlägt fehl (fehlende `max_weight`-Column, leere CH-ENTER-Antwort).

**Aktion:** Nicht Teil des Item-Piloten, wurde nicht behoben.

**Vorschlag:** Separater Bugfix in einem eigenen Work Package.

**Priorität:** Hoch (blockiert `cargo test --workspace`).

---

### 3. `Cargo.lock`-Updates nach jedem Crate-Änderung

**Fund:** Nach jeder Änderung an `rathena-game` oder `rathena-map` wurde `Cargo.lock` aktualisiert.

**Aktion:** Separate Commits für `Cargo.lock`-Updates (`chore(lock): update Cargo.lock ...`).

**Begründung:** Hält die Commits sauber und nachvollziehbar.

**Status:** Erledigt.

---

## Zusammenfassung

| Punkt | Priorität | Status |
|-------|-----------|--------|
| `calculate_current_weight` Extraktion | Niedrig | Offen |
| `RefineCalculator` etc. Migration | Mittel | Offen |
| `ItemOpsController` Integration | Mittel | Offen |
| `ItemKind`-Mapping | — | Gewollte Schicht-Trennung |
| `execute_use_item_script` Test | — | Erledigt |
| PRE-EXISTING `rathena-char` Test-Fehler | Hoch | Offen (separates WP) |
| `Cargo.lock` Commits | — | Erledigt |

---

## Quellen

- `docs/adr/ADR-items-game-crate.md` (Haupt-ADR)
- `crates/rathena-map/src/handlers/items.rs` (Handler)
- `crates/rathena-map/src/item_ops.rs` (Item-Operationen)
- `crates/rathena-game/src/lib.rs` (Extrahierte Regeln)
