# ADR-015: Item-Verbrauch über CZ_USE_ITEM / CZ_USE_ITEM2

## Status
Accepted

## Kontext
Der Item-Verbrauch über CZ_USE_ITEM (0x00A7) und CZ_USE_ITEM2 (0x0439) wies mehrere kritische Fehler auf:
1. Slot-Auflösung über `items.get(index)` auf einer ungeordneten Liste aus `find_by_char` (kein ORDER BY in SQL).
2. Race Condition: Zwei gleichzeitige Requests lesen denselben Snapshot und schreiben beide den neuen Wert (verlorenes Update).
3. Effekt vor Verbrauch ohne gemeinsame Transaktion: Skript-Fehler führen zu Item-Verlust.
4. Null-Mengen bleiben in der Datenbank (Zeile nicht gelöscht bei amount == 0).
5. Platzhalter-Funktion `execute_use_item_script` in `item_bonus_engine.rs` statt echter Script-Ausführung.
6. Menge aus dem Paket ignoriert (immer 1 verbraucht).
7. `as`-Casts bei Mengen, IDs und Slots.

## Entscheidungen

### 1. Slot-Auflösung
Der Client-Index aus dem Paket wird als Position in der Inventarliste verwendet (entspricht rAthena `pc.cpp` `inventory.u.items_inventory[]`). Die SQL-Abfrage `find_by_char` verwendet `ORDER BY id ASC` für deterministische Sortierung. Bei ungültigem Index: `Rejected`, kein Seiteneffekt.
Referenz: vendor/rathena-ref/src/map/pc.cpp (pc_useitem, inventory-Slot-Zugriff)

### 2. Race Condition Schutz
Drei Ebenen:
- **Anwendungssperre**: Ein globaler `tokio::sync::Mutex` umschließt den gesamten Verbrauch-Code (`run_use_item`). Verhindert parallele Verarbeitung desselben Charakters.
- **SELECT ... FOR UPDATE**: Innerhalb der Transaktion wird die Inventar-Zeile vor dem Lesen gesperrt.
- **UPDATE ... SET amount = amount - ?**: Atomarer Verbrauch mit Prüfung der betroffenen Zeilen.

### 3. Transaktions-Logik (Verbrauch + Skript)
Verbrauch und Skript-Ausführung erfolgen INNERHALB derselben sqlx-Transaktion:
1. `SELECT ... FOR UPDATE` (Zeile sperren, Menge lesen)
2. Prüfung `amount >= consume_amount`
3. `UPDATE inventory SET amount = amount - ?` (atomarer Verbrauch)
4. Skript ausführen (falls vorhanden)
5. Bei `remaining == 0`: `DELETE FROM inventory WHERE id = ?`
6. `COMMIT`

Bei Skript-Fehler: Transaktion rollbacken, Item bleibt erhalten, `Rejected` zurückgeben.
Entscheidung: Variante (a) aus der Aufgabenstellung - Verbrauch und Skript in einer Transaktion, bei Skriptfehler Rollback.

### 4. Delete at 0
Wenn die Restmenge 0 erreicht, wird die Datenbank-Zeile im selben Schritt wie der Verbrauch gelöscht. Keine Null-Mengen in der DB.

### 5. Menge aus dem Paket
CZ_USE_ITEM liefert eine Menge im Paket (Bytes 2-3, little-endian u16). Diese Menge wird respektiert, nicht fest 1.
CZ_USE_ITEM2 hat keine Menge im Paket → fester Verbrauch von 1.

### 6. Platzhalter-Entfernung
`execute_use_item_script` in `item_bonus_engine.rs` entfernt (war nur Platzhalter mit festem Text). Die echte Script-Ausführung erfolgt über `execute_item_script` in `handlers/items.rs`, das den Script-Host verwendet.

### 7. Keine as-Casts
Alle Konvertierungen verwenden `From::from` (infallible) oder `try_from` mit expliziter Fehlerbehandlung. Keine `as`-Casts bei Mengen, IDs oder Slots.

## Betroffene Dateien
- `crates/rathena-map/src/handlers/items.rs` (run_use_item, handle_cz_use_item, handle_cz_use_item2)
- `crates/rathena-db/src/repositories/inventory.rs` (InventoryRepositoryTrait mit #[allow(dead_code)])
- `crates/rathena-map/src/item_bonus_engine.rs` (execute_use_item_script entfernt)
- `docs/adr/items-consumption-decisions.md` (dieses Dokument)

## Tests
21 Unit-/Integrationstests in `crates/rathena-map/src/handlers/items.rs`:
- Slot-Auflösung (gültig/ungültig)
- Konsumierbarkeitsprüfung (Heiltrank, Ausrüstung abgelehnt)
- Menge aus Paket (3 von 5 → 2 verbleiben)
- Nicht genug Menge (Rejected, keine Änderung)
- Race Condition (2 parallele Requests, Menge 1 → genau einer erfolgreich)
- Consume to zero (Zeile gelöscht)
- CZ_USE_ITEM2 (verbraucht genau 1, ACK mit verbleibender Menge)
- Saturating Sub (kein Underflow)
- ItemId::try_from / Remaining::try_from (kein unwrap_or)
