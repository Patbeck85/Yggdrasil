# WP-9.1 — Item Ops, Refine, Grade, Reform, Random Options & Laphine

**Datum:** 2026-11-21
**Work Package:** WP-9.1 — Item Ops, Refine, Grade, Reform, Random Options & Laphine UIs
**Status:** in progress
**Referenz-Commits:** rathena-ref: `dd073ca`, rodecomp-ref: `a159180`

---

## 1. Spec-Analyse (C++ Referenz: vendor/rathena-ref/src/map/itemdb.hpp, itemdb.cpp, db/*.yml)

### Bestehende DB-Typen (rathena-db::static_db::item_db)
Bereits vorhanden: `ItemId`, `ItemData`, `ComboId`, `ComboData`, `RandomOptId`, `RandomOptData`, `EnchantGradeId`, `EnchantGradeData`, `ReformId`, `ReformData`, `StylistId`, `StylistData`, `BarterId`, `BarterData`.
Fehlende Felder für WP-9.1 (nach C++ `itemdb.hpp` und YAML-Specs):
- `ItemData`: `refineable`, `gradable`, `view`, `attack`, `magic_attack`, `defense`, `range`, `slots`, `weapon_level`, `armor_level`, `locations`, `gender`, `jobs`, `classes`

### Neue DB-Typen (basierend auf vendor/rathena-ref/db/*.yml)

#### Refine DB (refine.yml, Version 2)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `Group` | u16 | Refine item type |
| `Levels` | Vec<RefineLevel> | Refinement settings per item level |
| `RefineLevel.Level` | u16 | Item level |
| `RefineLevel.RefineLevels` | Vec<RefineLevelEntry> | Per refine level |
| `RefineLevelEntry.Level` | u16 | Refine level |
| `RefineLevelEntry.Bonus` | i32 | Refinement bonus |
| `RefineLevelEntry.RandomBonus` | i32 | Extra bonus 0..=RandomBonus |
| `RefineLevelEntry.BlacksmithBlessingAmount` | u32 | Blessing amount |
| `RefineLevelEntry.BroadcastSuccess` | bool | |
| `RefineLevelEntry.BroadcastFailure` | bool | |
| `RefineLevelEntry.Chances` | Vec<RefineChance> | |
| `RefineChance.Type` | u16 | Ore cost type |
| `RefineChance.Rate` | u32 | Success rate out of 10000 |
| `RefineChance.Price` | u32 | Zeny required |
| `RefineChance.Material` | u32 | Ore item ID |
| `RefineChance.BreakingRate` | u32 | Break rate out of 10000 |
| `RefineChance.DowngradeAmount` | u16 | Levels reduced on failure |

#### EnchantGrade DB (enchantgrade.yml, Version 3)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `Type` | u16 | Item type |
| `Levels` | Vec<EnchantGradeLevel> | Per item level |
| `EnchantGradeLevel.Level` | u16 | Item level |
| `EnchantGradeLevel.Grades` | Vec<EnchantGradeEntry> | Per grade |
| `EnchantGradeEntry.Grade` | u16 | Enchantgrade level |
| `EnchantGradeEntry.Chances` | Vec<EnchantGradeChance> | Per refine level |
| `EnchantGradeChance.Refine` | u16 | Refine level |
| `EnchantGradeChance.Chance` | u32 | Base chance out of 10000 |
| `EnchantGradeEntry.Bonus` | i32 | Enchantgrade bonus |
| `EnchantGradeEntry.AnnounceSuccess` | bool | |
| `EnchantGradeEntry.AnnounceFail` | bool | |
| `EnchantGradeEntry.Catalyst` | Option<Catalyst> | |
| `Catalyst.Item` | u32 | Catalyst item ID |
| `Catalyst.AmountPerStep` | u32 | Amount per step |
| `Catalyst.MaximumSteps` | u32 | Max uses |
| `Catalyst.ChanceIncrease` | u32 | Chance increase per use |
| `EnchantGradeEntry.Options` | Vec<EnchantGradeOption> | |
| `EnchantGradeOption.Option` | u16 | Client option index |
| `EnchantGradeOption.Item` | u32 | Required item |
| `EnchantGradeOption.Amount` | u32 | Item amount |
| `EnchantGradeOption.Zeny` | u32 | Zeny required |
| `EnchantGradeOption.BreakingRate` | u32 | Break rate out of 10000 |
| `EnchantGradeOption.DowngradeAmount` | u16 | Levels reduced on failure |

#### Item Reform DB (item_reform.yml, Version 1)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `Item` | u32 | Item triggering reform UI |
| `BaseItems` | Vec<ReformBaseItem> | |
| `ReformBaseItem.BaseItem` | u32 | Item that can be reformed |
| `ReformBaseItem.MinimumRefine` | u16 | Min refine level |
| `ReformBaseItem.MaximumRefine` | u16 | Max refine level |
| `ReformBaseItem.RequiredRandomOptions` | u16 | Amount of random options |
| `ReformBaseItem.CardsAllowed` | bool | |
| `ReformBaseItem.Materials` | Vec<ReformMaterial> | |
| `ReformMaterial.Material` | u32 | Material item ID |
| `ReformMaterial.Amount` | u32 | Material amount |
| `ReformBaseItem.ResultItem` | u32 | Item after reform |
| `ReformBaseItem.ChangeRefine` | i32 | Refine change |
| `ReformBaseItem.RandomOptionGroup` | Option<String> | |
| `ReformBaseItem.ClearSlots` | bool | |
| `ReformBaseItem.RemoveEnchantgrade` | bool | |

#### Laphine Synthesis DB (laphine_synthesis.yml, Version 1)
| Feld | Typ | Beschreibung |
|------|-----|-------------|
| `Item` | u32 | Item triggering Laphine Synthesis |
| `RewardGroup` | u32 | Item group for reward |
| `RequiredRequirementsCount` | u16 | Requirements to fulfill |
| `MinimumRefine` | u16 | Min refine |
| `MaximumRefine` | u16 | Max refine |
| `Requirements` | Vec<LaphineRequirement> | |
| `LaphineRequirement.Item` | u32 | Required item name/ID |
| `LaphineRequirement.Amount` | u32 | Amount |

#### Laphine Upgrade DB (laphine_upgrade.yml)
Ähnliche Struktur wie Synthesis.

---

## 2. Edge-Cases & Design-Entscheidungen

- **Kein `unsafe`, kein `unwrap()`/`expect()`/`panic!`** (Enterprise-Regel). Alle Arithmetik `saturating_*`, kein Float (`clippy::float_arithmetic` im map crate).
- **Kein Index-Panic**: `vec[i]` durch `vec.get(i)` ersetzen (clippy::indexing_slicing).
- **Keine Cast-Warnungen**: `try_from` / `cast_signed` statt `as` für potenziell truncating/wrapping Casts.
- **Alle `pub` Items dokumentiert** (`#[warn(missing_docs)]`).
- **Refine-Ergebnis**: `RefineResult { success: bool, broke: bool, downgraded: u16, new_level: u16, bonus_applied: i32, zeny_consumed: u32 }`.
- **EnchantGrade-Ergebnis**: `EnchantGradeResult { success: bool, broke: bool, new_grade: u16, bonus_applied: i32, catalyst_consumed: u32 }`.
- **Reform-Ergebnis**: `ReformResult { success: bool, result_item: Option<ItemId>, zeny_consumed: u32 }`.
- **Alle DB-Typen hängen nur von `rathena-common` und `rathena-db` ab** (azyklischer DAG gewahrt).
- **`rathena-map::item_ops`** hängt von `rathena-common` und `rathena-db` ab (für ItemId + DB-Typen im Test).

---

## 3. Abhängigkeiten (Topologie)

- `rathena-map::item_ops` -> `rathena-common` (EntityId, GridCoord, MapId), `rathena-db` (ItemId, StaticDb, YamlDb im Test)
- Wird von `rathena-map` (MapServer) verwendet.

---

## 4. Parity-Kriterien (gegen rathena-ref)

- Refine-Chance-Rate basiert auf 0..=10000 Skala (exakt wie C++ `refine.yml`).
- EnchantGrade-Chance basiert auf 0..=10000 Skala.
- Blacksmith Blessing reduziert BreakingRate und DowngradeAmount (C++ Logik).
- Refine-Levels maximal bis MAX_REFINE (20 für Renewal, 10 für Pre-Renewal).
- Item Reform benötigt MinimumRefine / MaximumRefine Prüfung.
- Laphine Synthesis prüft RequiredRequirementsCount gegen erfüllte Requirements.
