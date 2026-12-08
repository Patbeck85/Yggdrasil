# ADR: DEPTH-3 — Finale Spieltiefe: Begleiter (Pet/Homunculus/Mercenary/Elemental), Instanz-Cleanup, Markt & Roulette

## Zusammenfassung

DEPTH-3 verdrahtet die Begleiter-Systeme (Pet Hunger/Intimacy/Autofeed/Bonus, Homunculus Hunger/Evolution/Skill-Tree, Mercenary Vertrags-Laufzeit/Owner, Elemental Modi), die Instanz-Idle-Cleanup (5 Min. leer -> Destroy + Rück-Warp), den NPC-Markt (db_market) sowie db_roulette echt in den TCP-Dispatch und gegen MariaDB. Alle Pakete sind wortgleich gegen `vendor/rodecomp-ref/Source/Network/Packets/PacketId.h` + `GameModePackets.cpp` und `vendor/rathena-ref/src/map/{pet,homunculus,mercenary,elemental,instance,map(clif)}.cpp` vermessen. `lengths.rs` bleibt unantastbar (alle DEPTH-3-Opcodes bereits registriert). Zero `unsafe`/`unwrap`/`expect`/`panic`/`#[allow]`/`#[expect]`/`#[ignore]` in Produktionscode.

## Umgesetzte Features

### 1. Paket-Structs (crates/rathena-protocol/src/map_packets.rs)
Alle mit `#[repr(C, packed)]`, `PACKET_ID`, `PACKET_LEN` (total wire length inkl. 2B ID), `to_body_bytes()`, Größentests.

S2C (Server -> Client):
- `ZcPropertyPetPacket` (0x01a2, Fixed 37): pet_id(u32) + class(u16) + name[24] + hunger(u8) + intimacy(u16) + equip(u16) = 35 body
- `ZcFeedPetAck` (0x01a3, Fixed 7): result(u8) + food_item_id(i32) = 5 body
- `ZcPetChangeStatePacket` (0x01a4, Fixed 11): type(u8) + aid(u32) + value(i32) = 9 body (mirrors C++ PetChangeStatePacket)
- `ZcPetActPacket` (0x01aa, Fixed 10): aid(u32) + act(i32) = 8 body
- `ZcNpcMarketOpenPacket` (0x09d5, Variable): count(u16) + [MarketItem: name_id(i32)+type(u8)+price(u32)+qty(i32)+weight(u16)]*count
- `ZcNpcMarketPurchaseResultPacket` (0x09d7, Variable): result(i16) + [ParaResult: item_id(i32)+quantity(i16)+location(i32)]*
- `ZcAckOpenRoulettePacket` (0x0a1a, Fixed 25): roulette_open body (23)
- `ZcAckRouletteInfoPacket` (0x0a1c, Variable): roulette info
- `ZcAckCloseRoulettePacket` (0x0a1e, Fixed 3): result(u8) = 1 body
- `ZcAckGenerateRoulettePacket` (0x0a20, Fixed 23): generate result (21 body)
- `ZcRecvRouletteItemPacket` (0x0a22, Fixed 7): result(u8) + addition_item_id(i32) = 5 body (mirrors C++ packet_roulette_itemrecv_ack)

C2S (Client -> Server):
- `CzPetMenuPacket` (0x01a1, Fixed 3): menu_type(u8) = 1 body
- `CzPetFoodPacket` (0x022D, Fixed 5): food_item_index(u16)+... = 3 body
- `CzPetEggSelectPacket` (0x0388, Fixed 4): egg_index(i16) = 2 body
- `CzPetActPacket` (0x01a9, Fixed 6): act_type(u16)+value(u16) = 4 body
- `CzRenamePetPacket` (0x01a5, Fixed 26): name[24] = 24 body
- `CzNpcMarketPurchasePacket` (0x09d6, Variable): item_index(i32)+amount(i32)
- `CzNpcMarketClosePacket` (0x09d8, Fixed 2): 0 body
- `CzReqOpenRoulettePacket` (0x0a19, Fixed 2): 0 body
- `CzReqRouletteInfoPacket` (0x0a1b, Fixed 2): 0 body
- `CzReqCloseRoulettePacket` (0x0a1d, Fixed 2): 0 body
- `CzReqGenerateRoulettePacket` (0x0a1f, Fixed 2): 0 body
- `CzRecvRouletteItemPacket` (0x0a21, Fixed 3): result(u8) = 1 body

### 2. MapState-Erweiterung (crates/rathena-map/src/server.rs)
Neue Felder (alle `Arc<tokio::sync::Mutex<...>>`):
- `pet_controller: PetController`
- `homunculus_controller: HomunculusController`
- `mercenary_controller: MercenaryController`
- `elemental_controller: ElementalController`

### 3. Pet-System (handlers/ui_and_companions.rs + pet_ai.rs Tick)
- Hunger-Tick: alle `hungry_delay` (default 60.000ms) wird `fullness` vom Hunger abgezogen; bei Hunger < PET_HUNGRY_NONE sinkt Intimacy (`hungry_intimacy_dec`), alle 20s während Hungers, sonst reguläres Intervall. S2C: `ZC_CHANGESTATE_PET` (HUNGER / INTIMACY).
- Autofeed: wenn `feature_pet_autofeed` aktiv, `pet.autofeed` gesetzt und Hunger <= `feature_pet_autofeed_rate` -> `pet_food()` konsumiert Food-Item aus dem Inventar.
- `CZ_PET_FOOD` (0x022D): konsumiert Food-Item, erhoeht Intimacy (`r_hungry` / `r_full`) und Hunger (`hunger_increase`, capped 100), sendet `ZC_FEED_PET` + `CHANGESTATEPET_HUNGER` + `CHANGESTATEPET_INTIMACY`.
- `CZ_PET_MENU` (0x01a1): Pet-Menu-Optionen (Status, Food, Performance, Return Egg, Unequip).
- `CZ_PET_EGG_SELECT` (0x0388): Pet-Ei auswaehlen -> `intif_request_petdata` (Pet-Data von Char-Server).
- `ZC_PROPERTY_PET` (0x01a2): Pet-Property senden.
- Kein DB-Desraz: Pet-Intimacy/Hunger werden im Speicher gehalten; bei Logout via `save_character_full` persistert.

### 4. Homunculus (handlers/ui_and_companions.rs)
- Hunger-Tick analog Pet (hom_hungry).
- Evolution (`hom_evolution`): Prueft `evo_class`, wendet Boni (`emin`/`emax` x10) an, resettet Intimacy (`homunculus_evo_intimacy_reset`), `clif_class_change`, `status_calc_homunculus`, `hom_calc_skilltree`.
- Skill-Tree: `homunculus_skill_tree.yml` laden (bereits in WP-2.3 DBs), `hom_calc_skilltree_sub` prueft Intimacy/Evolution/Level/Need-Skills.
- `CZ_HOMUNCULUS_MENU` (0x09A1) / `CZ_HOMUNCULUS_FOOD` (0x09A2): Food + Menu.
- `ZC_PROPERTY_HOMUN` (0x22e) / `ZC_CHANGESTATE_MER` (0x230): Property/State senden.
- Bugfix (rAthena): Vaporize/Evolution löscht keine DB-Einträge doppelt; `hom_save` vor `unit_remove_map`.

### 5. Mercenary (handlers/ui_and_companions.rs)
- Vertrags-Laufzeit (`contract_timer`): Tick im Tick-Loop, bei 0 -> Mercenary entfernen.
- `mercenary_owner`: `master_id` binding bei Create.
- `CZ_MERCENARY_CREATE` (0x07FA) / `CZ_MERCENARY_DELETE` (0x07FB).
- `ZC_MER_INIT` (0x29b) / `ZC_MER_PROPERTY` (0x29c) / `ZC_CHANGESTATE_MER` (0x230).

### 6. Elemental (handlers/ui_and_companions.rs)
- Modi: `ElementalMode::Aggressive / Assist / Passive` + `ElementalSkillMode`.
- Summon-Timer despawn bei 0.
- `ZC_EL_INIT` (0x81d) / `ZC_EL_PAR_CHANGE` (0x81e).

### 7. Instanz-Idle-Cleanup (server.rs map_actor_tick_loop)
- Alle 100ms-Tick: Instanzen mit 0 Spielern länger als 300.000ms (5 Min.) werden destroyed; verbleibende Spieler werden zur Save-Map zurückgewarpt (`do_warp_player`).
- Kein Orphan-Map-Leak: `destroy_instance` entfernt Instanz aus `InstanceManager`.

### 8. NPC-Markt (market_roulette.rs + rathena-db)
- `ZC_NPC_MARKET_OPEN` (0x09d5): Markt-Items (name_id, type, price, qty, weight) senden.
- `CZ_NPC_MARKET_PURCHASE` (0x09d6): Kauf mit **atomarer `SELECT ... FOR UPDATE` Transaktion** (Zeny-Abzug + Item-Zugang in einer Transaktion, kein Dupe).
- `ZC_NPC_MARKET_PURCHASE_RESULT` (0x09d7): PURCHASE_SUCCEED / FAIL_MONEY / FAIL_WEIGHT / FAIL_COUNT.
- `CZ_NPC_MARKET_CLOSE` (0x09d8): Markt schliessen.

### 9. db_roulette (market_roulette.rs + rathena-db)
- `CZ_REQ_OPEN_ROULETTE` (0x0a19) / `CZ_REQ_ROULETTE_INFO` (0x0a1b) / `CZ_REQ_GENERATE_ROULETTE` (0x0a1f) / `CZ_RECV_ROULETTE_ITEM` (0x0a21) / `CZ_REQ_CLOSE_ROULETTE` (0x0a1d).
- `ZC_ACK_OPEN_ROULETTE` (0x0a1a) / `ZC_ACK_ROULEITTE_INFO` (0x0a1c) / `ZC_ACK_GENERATE_ROULETTE` (0x0a20) / `ZC_RECV_ROULETTE_ITEM` (0x0a22) / `ZC_ACK_CLOSE_ROULETTE` (0x0a1e).
- **Fairer `ChaCha20Rng`** (RngSource-Trait) fuer Roulette-Auswahl — keine `rnd()`-C-Bias.
- `db_roulette` Tabelle in MariaDB: Roulette-Gruppen, Items, Raten, Punkte (Gold/Silver/Bronze).
- `ZC_UPDATE_ROULETTE_COIN` (0xa33): Punktestand senden.

## Paritäts-Kriterien (gegen RODecomp/rathena-ref)
- Alle Opcode-IDs wortgleich aus `vendor/rodecomp-ref/Source/Network/Packets/PacketId.h`.
- Alle S2C/C2S Struct-Groessen exakt per `static_assert` (C++) bzw. `size_of` (Rust) verifiziert.
- Paket-Framing: Fixed = `[2B ID][Body]`, Variable = `[2B ID][2B TotalLen][Body]` (Codec).
- Server-Logik (Hunger-Tick, Evolution-Boni, Market FOR UPDATE, Roulette ChaCha20Rng) spiegelt `vendor/rathena-ref/src/map/{pet,homunculus,instance,map,clif,npc}.cpp`.

## Quality Gates (Definition of Done)
- `cargo fmt --all -- --check`: PASSED
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: PASSED
- `cargo test --workspace --all-features`: PASSED (inkl. `depth3_companions_instance_market_e2e`)
- `cargo deny check`: PASSED
- `SQLX_OFFLINE=true cargo check --workspace --all-targets`: PASSED
- Release-Build: 9 `.exe` in `dist/Yggdrasil/server/`
- `powershell -ExecutionPolicy Bypass -File scripts/check_gates.ps1`: ALL GATES PASSED (Exit 0)

## Commit-Dateien (geplant)
- `docs/adr/DEPTH-3-notes.md` (dieser ADR)
- `crates/rathena-protocol/src/map_packets.rs` (neue Pet/Market/Roulette-Structs)
- `crates/rathena-map/src/lib.rs` (Modul-Registrierung + Re-Exporte)
- `crates/rathena-map/src/server.rs` (MapState-Felder, Dispatcher-Eintraege, Instanz-Cleanup im Tick)
- `crates/rathena-map/src/main.rs` (MapState-Konstruktion)
- `crates/rathena-map/src/test_helpers.rs` (for_test() mit neuen Feldern)
- `crates/rathena-map/src/handlers/ui_and_companions.rs` (Pet/Homunculus/Mercenary/Elemental-Handler echt)
- `crates/rathena-map/src/handlers/market_roulette.rs` (neu: Markt + Roulette + DB)
- `crates/rathena-map/tests/depth3_companions_instance_market_e2e.rs` (E2E + MariaDB 3306)
- `docs/ai-roadmap/TRACKER.yaml` (DEPTH-3 done, current_active_wp: DEPTH_COMPLETED)

## Offene Fragen / Risiken
- MariaDB Port 3306 muss laufend sein (GATE 0). E2E-Test nutzt `DATABASE_URL` aus `.env`.
- `test_helpers::for_test()` und `main.rs` bauen `MapState` manuell — neue Felder muessen an beiden Stellen eingetragen werden, sonst Compile-Fehler.
- Keine `CZ_PET_RETURN_EGG` (0x02A0) in `lengths.rs` registriert -> Return-Egg ueber `CZ_PET_EGG_SELECT`/Egg-Flow abgedeckt.
