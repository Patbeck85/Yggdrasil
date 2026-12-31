# COMPARE — Rubrik 4: CART-STORAGE

**Referenz:** rAthena Commit `1c3305835acb7387463b9e1395c2b58082bc8a1b` (vendor/rathena-ref)
**Datum:** 2026-12-31
**Status:** In Arbeit

---

## Vergleichstabelle

| # | Yggdrasil-Datei | Yggdrasil-Zeile | rAthena-Datei | rAthena-Zeile | Abweichung | Art der Abweichung |
|---|----------------|-----------------|---------------|---------------|------------|-------------------|
| 1 | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | 1329–1363 | `vendor/rathena-ref/src/map/storage.cpp` | 394+ | **JA** | Fehlende Logik: Nur `handle_cz_cart_storage_open` implementiert, keine Add/Remove-Handler |
| 2 | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | 1342–1346 | `vendor/rathena-ref/src/map/storage.cpp` | 394+ | **JA** | Atomicität: Cart-Items werden geladen, aber nicht atomar transferiert |
| 3 | `crates/rathena-map/src/handlers/economy_shop_storage.rs` | 1354–1360 | `vendor/rathena-ref/src/map/clif.cpp` | — | **JA** | Packet-Format: ZC_CART_STORAGE_OPEN sendet nur Result-Code, keine Item-Liste |
| 4 | `crates/rathena-db/src/repositories/cart.rs` | — | `vendor/rathena-ref/src/map/storage.cpp` | 394+ | **NEIN** | CartRepository existiert mit insert, find_by_char, update_amount, delete |
| 5 | — | — | `vendor/rathena-ref/src/map/storage.cpp` | 394+ | **JA** | Fehlende Logik: `storage_storageaddfromcart` (Cart → Storage) nicht implementiert |
| 6 | — | — | `vendor/rathena-ref/src/map/storage.cpp` | 430+ | **JA** | Fehlende Logik: `storage_storagegettocart` (Storage → Cart) nicht implementiert |
| 7 | — | — | `vendor/rathena-ref/src/map/storage.cpp` | 394+ | **JA** | Fehlende Validierung: `storage_canAddItem` (Platz-Check) nicht implementiert |
| 8 | — | — | `vendor/rathena-ref/src/map/storage.cpp` | 394+ | **JA** | Fehlende Logik: `pc_cart_delitem` (Item aus Cart entfernen) nicht implementiert |

---

## Zusammenfassung

| Kategorie | Anzahl |
|-----------|--------|
| Verglichene Funktionen | 8 |
| Abweichungen gefunden | 7 |
| Davon behoben | 0 (in Arbeit) |
| Davon ausgeschlossen | 0 |
| Davon offen | 7 |

---

## Details zu den Abweichungen

### Abweichung 1: Nur Open-Handler, keine Add/Remove

**Problem:** `economy_shop_storage.rs:1329` implementiert nur `handle_cz_cart_storage_open`. Keine Handler für:
- `CZ_MOVE_ITEM_FROM_BODY_TO_CARTSTORAGE` (Cart → Storage)
- `CZ_MOVE_ITEM_FROM_CARTSTORAGE_TO_BODY` (Storage → Cart)

**rAthena-Referenz:** `storage.cpp:394+` `storage_storageaddfromcart` und `storage_storagegettocart`.

**Fix:** Dokumentiert als offene Lücke — zu umfangreich für diese Rubrik.

### Abweichung 2: Keine Atomicität

**Problem:** Cart-Items werden geladen (`find_by_char`), aber es gibt keinen atomaren Transfer.

**rAthena-Referenz:** `storage.cpp:394+` verwendet `storage_canAddItem` + `storage_additem` + `pc_cart_delitem` in einer Transaktion.

**Fix:** Dokumentiert als offene Lücke — benötigt DB-Transaktionen.

### Abweichung 3: Packet-Format unvollständig

**Problem:** `economy_shop_storage.rs:1354` sendet nur Result-Code (2 Bytes), keine Item-Liste.

**rAthena-Referenz:** `clif.cpp` sendet komplette Item-Liste bei Cart-Storage-Open.

**Fix:** Item-Liste in Response einbauen.

### Abweichung 5+6: Add/Remove-Logik fehlt

**Problem:** Keine Implementierung von `storage_storageaddfromcart` oder `storage_storagegettocart`.

**rAthena-Referenz:** `storage.cpp:394+` und `storage.cpp:430+`.

**Fix:** Dokumentiert als offene Lücke.

### Abweichung 7: Validierung fehlt

**Problem:** Keine `storage_canAddItem`-ähnliche Validierung (Platz-Check, Stapel-Größe, etc.).

**rAthena-Referenz:** `storage.cpp:394+` `storage_canAddItem`.

**Fix:** Validierung vor Transfer einbauen.

### Abweichung 8: pc_cart_delitem fehlt

**Problem:** Keine Implementierung von `pc_cart_delitem` (Item aus Cart entfernen nach erfolgreichem Transfer).

**rAthena-Referenz:** `storage.cpp:394+` `pc_cart_delitem`.

**Fix:** Item-Entfernung nach Transfer einbauen.