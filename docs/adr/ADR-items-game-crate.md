# ADR: Item-Regeln in separates Crate `rathena-game` auslagern

**Status:** Abgeschlossen (Schritt 7 von 7)  
**Ziel-Crate:** `crates/rathena-game`  
**Pilot-Bereich:** ausschließlich Item-Regeln  
**Zielzustand:** `rathena-game` hat keine Abhängigkeiten auf Tokio, sqlx, rathena-db, rathena-protocol oder Netzwerk. Nur `serde` und `thiserror`.

---

## 1. Motivation

Die Item-Regeln sind aktuell in `crates/rathena-map/src/handlers/items.rs` und `crates/rathena-map/src/item_ops.rs` mit I/O (sqlx-Repository, Session, Packet-Encoding, Tokio-Mutex) verwoben. Das Ziel ist eine klare Schicht-Trennung:

- **`rathena-game`** — reine, deterministische Regeln (kein `await`, kein Repository, keine Session, kein Packet-Encoding).
- **Handler in `rathena-map`** — orchestrieren I/O, rufen Regeln aus `rathena-game` auf, schreiben in DB / senden Pakete.

---

## 2. Reine Item-Regeln (kandidat für Extraktion in `rathena-game`)

Diese Funktionen enthalten keine `await`, keine Repository-Aufrufe, keine Session und kein Packet-Encoding. Sie sind reine Regeln über Item-Daten und Charakter-Daten.

### 2.1 Konsumierbarkeit (`handlers/items.rs`, Zeile ~100)

```rust
let consumable = matches!(data.type_.unwrap_or(IT_ETC), IT_HEALING | IT_USABLE | IT_CASH);
```

Prüft, ob ein Item-Typ konsumierbar ist. Reiner Eingabewert: `ItemData.type_` (Option<u32>).  
→ **Schritt 4:** `pub fn is_consumable(item_type: ItemKind) -> bool` in `rathena-game`.

### 2.2 Ausrüstbarkeitsprüfung `check_equipable` (`handlers/items.rs`, Zeile 396–453)

Prüft:
- Item nicht bereits ausgerüstet (`item_equip != 0` → abgelehnt)
- Typ ist ausrüstbar (`IT_ARMOR | IT_WEAPON | IT_AMMO`)
- `equip_level_min` / `equip_level_max` gegen Charakter-Level
- Geschlechts-Restriktion aus `item_data.gender`
- Gewicht (Platzhalter 25000, TODO im Code)

Eingaben: `&Character`, `&ItemData`, `item_equip: u8`.  
→ **Schritt 5:** `pub fn check_equipable(char: &CharacterData, item: &ItemData) -> EquipTakeoffOutcome` in `rathena-game`, mit eigenen Structs statt `rathena-db`-Typen.

C++-Referenz: `vendor/rathena-ref/src/map/pc.cpp`, `pc_isequip` ab Zeile 1850 (Level, Geschlecht, bereits ausgerüstet, erlaubter Typ).

### 2.3 Menge-Validierung und Restbetrag (`handlers/items.rs`, Zeile 105–125)

```rust
if item.amount < consume_amount { return Rejected; }
let remaining = item.amount.saturating_sub(consume_amount);
```

- `amount >= consume_amount` Prüfung
- Restbetrag mit `saturating_sub` (kein Underflow)

→ **Schritt 6:** Reine Funktion mit checked Arithmetik und thiserror-Fehlertyp.

### 2.4 Refine-Wahrscheinlichkeit (`item_ops.rs`, Zeile 102–157)

`RefineCalculator::attempt(entry, chance, rate_roll, blacksmith_blessing, current_level)` — reine Funktion, keine I/O.  
Bereits gut gekapselt, bleibt in `item_ops.rs` (kann später nach `rathena-game` migriert werden, ist aber nicht Teil des Piloten).

### 2.5 EnchantGrade, Reform, Laphine (`item_ops.rs`)

Alle `*Calculator::attempt` / `qualifies` / `reform` / `synthesize` / `upgrade` Funktionen sind reine Regeln ohne I/O. Bleiben in `item_ops.rs` (nicht Teil des Piloten).

### 2.6 Zuordnung ItemType zu Verhalten

Die `IT_*`-Konstanten leben in `crates/rathena-db/src/static_db/item_db.rs` (Zeile 210–232). `rathena-game` definiert ein eigenes `ItemKind`-Enum (Schritt 4), die Zuordnung `item_db → ItemKind` passiert im Handler.

---

## 3. Stellen, an denen Item-Regeln mit I/O verwoben sind (bleiben im Handler)

Diese Orte orchestrieren I/O und rufen (nach Extraktion) die Regeln aus `rathena-game` auf. Sie bleiben in `crates/rathena-map/src/handlers/items.rs`:

| Stelle | I/O-Bestandteil | Regel-Teil (wird extrahiert) |
|--------|----------------|------------------------------|
| `run_use_item` (Zeile 70–193) | `inventory_repo.find_by_char`, `item_db.read()`, Skript-Execution, DB-Transaktion (`SELECT FOR UPDATE`, `UPDATE`, `DELETE`), `ITEM_USE_GLOBAL_LOCK` | Konsumierbarkeitsprüfung, Menge-Validierung, Restbetrag (Schritt 4 & 6) |
| `handle_cz_use_item` / `handle_cz_use_item2` (Zeile 269–376) | Packet-Parsing, Session, `run_use_item`-Aufruf, ACK-Encoding | ruft extrahierte Regeln auf |
| `handle_cz_req_wear_equip` (Zeile 457–571) | `inventory_repo.find_by_char`, `item_db.read()`, `inventory_repo.update_equip`, `character_repo.update_stats`, ACK-Encoding | `check_equipable` (Schritt 5) |
| `handle_cz_req_takeoff_equip` (Zeile 575–654) | `inventory_repo.find_by_char`, `inventory_repo.update_equip`, `character_repo.update_stats` | keine reine Regel (nur I/O) |
| `handle_cz_req_weapon_refine` (Zeile 658–795) | `inventory_repo.find_by_char`, `item_db.read()`, `inventory_repo.update_refine`, RNG, ACK-Encoding | Refine-Regeln (vereinfacht, Platzhalter) — nicht Teil des Piloten |
| `handle_cz_item_throw` (Zeile 799–965) | `inventory_repo.find_by_char`, `inventory_repo.delete`/`update_amount`, `log_batcher.insert_picklog`, FloorItem-Spawn, `player_manager.mark_dirty`, Paket-Encoding | Menge-Validierung (Teil von Schritt 6) |
| `handle_cz_item_pickup` / `handle_cz_item_pickup2` (Zeile 987–1453) | `inventory_repo.find_by_char_and_nameid`, `calculate_current_weight` (hat await), `inventory_repo.insert`/`update_amount`, FloorItem-Entnahme, `mark_dirty`, `picklog`, AOI-Broadcast | Stack-Logik, Gewichtsprüfung (Teil von Schritt 6) |
| `handle_cz_move_item_from_body_to_cart` / `handle_cz_move_item_from_cart_to_body` (Zeile 1686–2054) | `inventory_repo`/`cart_repo` Find/Insert/Update/Delete, Paket-Encoding | Menge-Validierung, Stack-Logik (Teil von Schritt 6) |
| `calculate_current_weight` (Zeile 969–984) | `inventory_repo.find_by_char`, `item_db.read()` | reine Summe `weight * amount` (könnte extrahiert werden, hat aber await) |

---

## 4. Grenze der Extraktion

**Extrahiert nach `rathena-game` (Pilot):**
1. `is_consumable(item_type: ItemKind) -> bool` — Typprüfung auf IT_HEALING / IT_USABLE / IT_CASH.
2. `check_equipable(char: &CharacterData, item: &ItemData) -> EquipTakeoffOutcome` — Level, Geschlecht, bereits ausgerüstet, erlaubter Typ.
3. Stack-Arithmetik: `amount >= consume_amount` Prüfung + Restbetrag mit checked Arithmetik + thiserror-Fehlertyp.

**Bleibt bewusst im Handler (`rathena-map`):**
- Alle DB-Operationen (`inventory_repo`, `character_repo`, `cart_repo`, `log_batcher`) — bleiben in `rathena-db` (Schritt 2 routet sqlx durch Repository).
- Paket-Encoding (`PacketEncoder`, `encode_fixed_packet`, `encode_s2c`) — bleibt im Handler.
- Session/Client-Zustand (`ClientSession`, `MapState`) — bleibt im Handler.
- Skript-Execution (`execute_item_script`, `MapScriptHost`, `ScriptCoroutine`) — bleibt im Handler (braucht Tokio, sqlx, Session).
- RNG für Refine/Skripte — bleibt im Handler (braucht Tokio).
- FloorItem-Spawn, AOI-Broadcast, `mark_dirty` — bleibt im Handler.

**Begründung:** `rathena-game` darf keine Tokio-, sqlx- oder Netzwerk-Abhängigkeiten haben. Alles, was `await`, eine Datenbank, ein Paket oder eine Session braucht, kann nicht in `rathena-game` leben. Die Extraktion beschränkt sich auf rein funktionale Regeln über Item- und Charakter-Daten.

---

## 5. Offene Punkte (nach Schritt 1)

- `calculate_current_weight` hat `await` (Repository-Aufruf) und kann nicht 1:1 extrahiert werden; die reine Summen-Logik könnte später als separate Funktion extrahiert werden.
- `RefineCalculator` und die anderen Calculator in `item_ops.rs` sind bereits reine Regeln, aber nicht Teil des Piloten (Schritt 4–6 fokussieren auf Consumable / Equip / Stack).
- Das `ItemKind`-Enum in `rathena-game` ist ein eigener Typ (kein Re-Export von `rathena-db`); die Mapping-Logik `item_db.type_ → ItemKind` bleibt im Handler.

---

## 6. Quellen

- `crates/rathena-map/src/handlers/items.rs` (vollständig gelesen, 2804 Zeilen)
- `crates/rathena-map/src/item_ops.rs` (vollständig gelesen, 1211 Zeilen)
- `crates/rathena-db/src/repositories/inventory.rs` (vollständig gelesen, 408 Zeilen)
- `crates/rathena-db/src/static_db/item_db.rs` (IT_-Konstanten Zeile 210–232, `ItemData` Zeile 16–80)
- `vendor/rathena-ref/src/map/pc.cpp`, `pc_isequip` ab Zeile 1850
- `vendor/rathena-ref/src/common/mmo.hpp`, `e_item_type` ab Zeile 224

---

## 7. Ergebnis (Schritt 7 — Abschluss)

### Extrahierte Regeln in `rathena-game`

| Regel | Funktion | Signatur | Schritte |
|-------|----------|----------|----------|
| **Konsumierbarkeit** | `is_consumable` | `pub fn is_consumable(kind: ItemKind) -> bool` | Schritt 4 |
| **Ausrüstbarkeit** | `check_equipable` | `pub fn check_equipable(char: &CharacterData, item: &ItemEquipData, item_equip: u8, max_weight: u32) -> EquipOutcome` | Schritt 5 |
| **Stack-Arithmetik** | `consume_amount` | `pub fn consume_amount(amount: u32, consume: u32) -> Result<u32, StackError>` | Schritt 6 |

Zusätzliche Typen in `rathena-game`:
- `ItemKind` (Enum, 12 Varianten, entspricht rAthena `e_item_type`)
- `Gender` (Enum: Male, Female, Both)
- `CharacterData` (Struct: base_level, sex)
- `ItemEquipData` (Struct: item_kind, equip_level_min/max, gender, weight)
- `EquipOutcome` (Enum: Equipped { sprite }, Rejected)
- `StackError` (Enum mit thiserror: InsufficientAmount { available, requested }, Overflow)

### Bewusst im Handler verblieben

| Komponente | Grund |
|------------|-------|
| DB-Operationen (`inventory_repo`, `character_repo`, `cart_repo`) | Brauchen sqlx/Tokio |
| Paket-Encoding (`PacketEncoder`, `encode_fixed_packet`) | Braucht rathena-protocol |
| Session/Client-Zustand (`ClientSession`, `MapState`) | Braucht Tokio/Netzwerk |
| Skript-Execution (`execute_item_script`, `MapScriptHost`) | Braucht Tokio/sqlx/Session |
| RNG für Refine/Skripte | Braucht Tokio |
| FloorItem-Spawn, AOI-Broadcast, `mark_dirty` | Braucht MapState/Netzwerk |
| `calculate_current_weight` | Hat `await` (Repository-Aufruf), reine Summen-Logik könnte später extrahiert werden |
| `RefineCalculator`, `EnchantGradeCalculator`, etc. in `item_ops.rs` | Bereits reine Regeln, aber nicht Teil des Piloten |

### Offene Punkte (nach Schritt 7)

1. **`calculate_current_weight`**: Hat `await` und kann nicht 1:1 extrahiert werden. Die reine Summen-Logik (`weight * amount`) könnte später als separate Funktion in `rathena-game` leben, aber der Repository-Aufruf bleibt im Handler.
2. **`RefineCalculator` und andere Calculator in `item_ops.rs`**: Sind bereits reine Regeln ohne I/O, aber nicht Teil des Item-Piloten. Könnten in einem späteren Schritt nach `rathena-game` migriert werden.
3. **`ItemKind`-Mapping**: Die Mapping-Logik `item_db.type_ → ItemKind` bleibt im Handler (`item_kind_from_u32` in `items.rs`). `rathena-game` kennt keine numerischen DB-Werte.
4. **`ItemOpsController` in `item_ops.rs`**: Verwaltet Refine/EnchantGrade/Reform/Laphine-Subsysteme. Könnte später in `rathena-game` integriert werden, wenn die entire Item-Operation extrahiert wird.

### Verifizierte Qualitätsgrenzen

- `cargo tree -p rathena-game`: Nur `serde` und `thiserror` — keine verbotenen Abhängigkeiten (tokio, sqlx, rathena-db, rathena-protocol, Netzwerk).
- `grep unsafe`: Kein `unsafe` in `rathena-game/src/`.
- `grep unwrap`: Kein `.unwrap()` in `rathena-game/src/`.
- `grep expect`: Kein `.expect(` in `rathena-game/src/`.
- `grep panic`: Kein `panic!` in `rathena-game/src/`.
- `grep as-Casts`: Keine `as u8/u16/u32/u64/i8/i16/i32/i64/f32/f64/usize/isize` in `rathena-game/src/`.

### C++-Referenz-Abweichungen (dokumentiert)

Die extrahierten Regeln in `rathena-game` sind bewusst vereinfacht gegenüber der vollständigen rAthena-Implementierung:

| Regel | rAthena-Referenz | Abweichung in `rathena-game` |
|-------|------------------|------------------------------|
| `check_equipable` | `pc_isequip` (vendor/rathena-ref/src/map/pc.cpp, Zeile 1850+) | Kein Spirit-of-Super-Novice-Bonus, kein "broken equip" Check (`attribute == 1`), kein `itemdb_isNoEquip` Check, kein Ammo-spezifischer Weapon-Typ-Check (`W_BOW` etc.) |
| `is_consumable` | `pc_useitem` / `pc_isUseitem` | Identisch: nur `IT_HEALING`, `IT_USABLE`, `IT_CASH` sind konsumierbar |
| `consume_amount` | `pc_useitem` (Mengenprüfung) | Identisch: `amount >= consume` Prüfung, Restbetrag mit `checked_sub` |

Diese Abweichungen sind dokumentiert und bewusst gewählt, um die Pilot-Extraktion klein und fokussiert zu halten. Sie können in späteren Iterationen verfeinert werden.
