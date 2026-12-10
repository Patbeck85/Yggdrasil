# WP-9.2 — Atomarer Trade, Vending, BuyingStore, CashShop, Barter, Stylist (0x0BF7)

**Datum:** 2026-11-21
**Work Package:** WP-9.2 — Atomarer Trade, Vending, BuyingStore, CashShop, Barter, Stylist (0x0BF7)
**Status:** in progress
**Referenz-Commits:** rathena-ref: `dd073ca`, rodecomp-ref: `a159180`

---

## 1. Spec-Analyse (C++ Referenz: vendor/rathena-ref/src/map/*, db/*)

### Bestehende DB-Typen (rathena-db::static_db::item_db)
Bereits vorhanden: `ItemId`, `ItemData`, `ComboId`, `ComboData`, `RandomOptId`, `RandomOptData`, `EnchantGradeId`, `EnchantGradeData`, `ReformId`, `ReformData`, `StylistId`, `StylistData`, `BarterId`, `BarterData`.

### Neue DB-Typen & Logik (basierend auf vendor/rathena-ref/src/map/*)

#### Trade (trade.hpp / trade.cpp)
| Feld/Typ | Beschreibung |
|----------|-------------|
| `e_ack_trade_response` | TRADE_ACK_TOOFAR=0, TRADE_ACK_CHARNOTEXIST, TRADE_ACK_FAILED, TRADE_ACK_ACCEPT, TRADE_ACK_CANCEL, TRADE_ACK_BUSY |
| `TRADE_DISTANCE` | 2 (Max-Distanz zwischen Tradern) |
| Trade-Session | Partner-Char-ID, angebotene Items (cart index + amount), angebotene Zeny, beide bestätigt-Flag |

#### Vending (vending.hpp / vending.cpp)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `s_vending.index` | i16 | Cart index (Item-Daten) |
| `s_vending.amount` | i16 | Menge des Items für Vending |
| `s_vending.value` | u32 | Preis |
| `s_autotrader.id` | u32 | Vendor/Buyer ID |
| `s_autotrader.account_id` | u32 | Account ID |
| `s_autotrader.char_id` | u32 | Char ID |
| `s_autotrader.m` | i32 | Map location |
| `s_autotrader.x, y` | u16 | Position |
| `s_autotrader.title` | char[MESSAGE_SIZE] | Shop-Name |
| `s_autotrader.limit` | u32 | Max Zeny (BuyingStore) |
| `s_autotrader.count` | u16 | Anzahl Items im Shop |
| `s_autotrader.entries` | Vec<AutotradeEntry> | Shop-Details |

#### BuyingStore (buyingstore.hpp / buyingstore.cpp)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `MAX_BUYINGSTORE_SLOTS` | 5 | Maximale Slots |
| `s_buyingstore_item.price` | i32 | Preis |
| `s_buyingstore_item.amount` | u16 | Menge |
| `s_buyingstore_item.nameid` | t_itemid | Item-ID |
| `s_buyingstore.items` | [BuyingStoreItem; 5] | Items |
| `s_buyingstore.zenylimit` | i32 | Zeny-Limit |
| `s_buyingstore.slots` | u8 | Belegte Slots |

#### CashShop (cashshop.hpp / cashshop.cpp + item_cash.yml)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `e_cash_shop_tab` | u16 | NEW=0, HOT, LIMITED, RENTAL, PERMANENT, SCROLLS, CONSUMABLES, OTHER, SALE, MAX |
| `CASHSHOP_BUY_RESULT` | u32 | SUCCESS, ERROR_SYSTEM, ERROR_SHORTTAGE_CASH, ERROR_UNKONWN_ITEM, ERROR_INVENTORY_WEIGHT, ERROR_INVENTORY_ITEMCNT, ERROR_PC_STATE, ERROR_OVER_PRODUCT_TOTAL_CNT, ERROR_SOME_BUY_FAILURE, ERROR_RUNE_OVERCOUNT, ERROR_EACHITEM_OVERCOUNT, ERROR_UNKNOWN, ERROR_BUSY |
| `s_cash_item.nameid` | t_itemid | Item-ID |
| `s_cash_item.price` | u32 | Preis in Cash Points |
| `s_cash_item_tab.tab` | e_cash_shop_tab | Tab |
| `s_cash_item_tab.items` | Vec<CashItem> | Items im Tab |

#### Stylist (stylist.yml, Version 1)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `Look` | u16 | Look, der geändert wird |
| `Options` | Vec<StylistOption> | Mögliche Optionen |
| `StylistOption.Index` | u16 | Client-seitiger Index |
| `StylistOption.Value` | u32 | Wert des Looks (Item-ID oder Look-Wert) |
| `StylistOption.CostsHuman.Price` | u32 | Zeny für Menschen |
| `StylistOption.CostsHuman.RequiredItem` | u32 | Erforderliches Item |
| `StylistOption.CostsHuman.RequiredItemBox` | u32 | Erforderliche Item-Box |
| `StylistOption.CostsDoram` | gleich wie CostsHuman | Für Doram |

#### Barter
Nicht in den C++-Referenzen für dieses Packetver vorhanden. Platzhalter-Struktur für zukünftige Erweiterung.

---

## 2. Edge-Cases & Design-Entscheidungen

- **Kein `unsafe`, kein `unwrap()`/`expect()`/`panic!`** (Enterprise-Regel). Alle Arithmetik `saturating_*`, kein Float (`clippy::float_arithmetic`).
- **Kein Index-Panic**: `vec[i]` durch `vec.get(i).copied()` ersetzen (clippy::indexing_slicing).
- **Keine Cast-Warnungen**: `try_from` / `cast_signed` statt `as` für potenziell truncating/wrapping Casts.
- **Alle `pub` Items dokumentiert** (`#[warn(missing_docs)]`).
- **Trade-Ergebnis**: `TradeResult { success: bool, response: TradeResponse, zeny_transferred: u32, items_traded: Vec<(ItemId, u16)> }`.
- **Vending-Ergebnis**: `VendingResult { success: bool, item_sold: Option<ItemId>, amount_sold: u16, zeny_earned: u32 }`.
- **BuyingStore-Ergebnis**: `BuyingStoreResult { success: bool, item_bought: Option<ItemId>, amount_bought: u16, zeny_spent: u32 }`.
- **CashShop-Ergebnis**: `CashShopResult { success: bool, buy_result: CashShopBuyResult, item_purchased: Option<ItemId>, cash_spent: u32 }`.
- **Stylist-Ergebnis**: `StylistResult { success: bool, look_applied: u16, option_index: u16, zeny_spent: u32 }`.
- **Alle DB-Typen hängen nur von `rathena-common` und `rathena-db` ab** (azyklischer DAG gewahrt).
- **`rathena-map::marketplace`** hängt von `rathena-common` und `rathena-db` ab (für ItemId + StaticDb im Test).

---

## 3. Abhängigkeiten (Topologie)

- `rathena-map::marketplace` -> `rathena-common` (EntityId), `rathena-db` (ItemId, StaticDb für CashShop im Test)
- Wird von `rathena-map` (MapServer) verwendet.

---

## 4. Parity-Kriterien (gegen rathena-ref)

- Trade-Distanz: maximal 2 Zellen (TRADE_DISTANCE=2).
- BuyingStore: maximal 5 Slots (MAX_BUYINGSTORE_SLOTS=5).
- CashShop-Tabs: exakt die 10 Tabs aus `e_cash_shop_tab` (inkl. MAX).
- CashShop-Buy-Result: alle 13 Fehler-Codes aus `CASHSHOP_BUY_RESULT`.
- Stylist: Look-Optionen mit Index, Value, CostsHuman/CostsDoram (Price, RequiredItem, RequiredItemBox).
- Trade-Response: alle 6 ACK-Codes aus `e_ack_trade_response`.
