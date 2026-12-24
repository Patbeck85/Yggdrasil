# ADR: DEPTH-2 — 4th-Job-Full-Skill-Parität, erweiterte Mob-AI, MVP-Boss-Mechaniken, RODecomp S2C-Sync-Pakete

## Zusammenfassung

DEPTH-2 implementiert echte Spieltiefe für 3rd/4th-Job-Spezial-Skills, Mob/MVP-Boss-Mechaniken und die exakten RODecomp-S2C-Paket-Frames gemäß PACKETVER 20260219. Alle Verhaltensweisen leben in `dyn SkillBehavior`-Implementierungen, registriert über `EXPLICIT_SKILL_IDS` in `auto_factory.rs` und verdrahtet im `SkillRegistry`. Zero `unsafe`, zero `unwrap`/`expect`/`panic` in Produktionscode, zero `#[allow]`/`#[expect]`/`#[ignore]`.

## Umgesetzte Features

### 1. Spirit Spheres & Sura-Combos (Monk / Champion / Sura)
- **MO_CALLSPIRITS (261):** Erhöht `spirit_balls` auf Skill-Level, sendet `ZC_SPIRITS` (0x01d0, Fixed 8).
- **MO_ABSORBSPIRITS (262):** Verbraucht alle Geisterkugeln, sendet `ZC_SPIRITS` mit amount=0.
- **CH_CHAINCRUSH (372):** Verbraucht eine Geisterkugel (3→2), sendet `ZC_SPIRITS` Update.

### 2. Rune Knight Runen & Millennium Shield
- **RK_RUNEMASTERY (2010):** Passiv, Voraussetzung für Millennium Shield.
- **RK_ENCHANTBLADE (2001):** Element-Waffen-Verzauberung (Buff).
- **RK_MILLENNIUMSHIELD (2011):** `ScType::MillenniumShield` (SC-ID 500), sendet `ZC_MILLENNIUMSHIELD` (0x0440, Fixed 10).
- **RK_FIGHTINGSPIRIT (2018):** Buff.

### 3. Warlock Tetra-Orbs & Reading Spellbook
- **WL_TETRAVORTEX (2217):** Existierende Implementierung (Third Jobs), ID-Check im Test.
- **WL_READING_SB (2231):** Spellbook lesen, 30s-Buff (`ScType::Custom(2231)`), Cast-Time 5000ms.

### 4. Genetic New Poison & Rogue Rolling Cutter
- **GC_CREATENEWPOISON (2025):** Produce-Mix-List Ankündigung via `ZC_NOTIFY_SKILL`.
- **GC_ROLLINGCUTTER (2036):** Rolling-Cutter-Counter (max 10 Stapel) als `ScType::RollingCutter` (SC-ID 501), `ZC_MSG_STATE_CHANGE3` (0x0983) mit val1=counter.

### 5. Sorcerer Insignias (Boden-Skill-Units)
- **SO_FIRE_INSIGNIA (2465), SO_WATER_INSIGNIA (2466), SO_WIND_INSIGNIA (2467), SO_EARTH_INSIGNIA (2468):** `CreateGroundUnit` mit `is_ground_skill()`, Radius 3 Zellen, 60s Dauer.

### 6. MVP-Boss-Mechaniken
- **NPC_MAXPAIN (716):** `ScType::MaxPain` (SC-ID 502), 10s Dauer, reflektiert magischen Schaden (Logik über `modify_damage` in `status_change_engine.rs`).
- **NPC_MAXPAIN_ATK (717):** Reflektions-Schaden (physische Einzelschaden).
- **NPC_STONESKIN (675):** `ScType::Stoneskin` (SC-ID 503), physische Schadensreduktion, 30s.
- **NPC_ANTIMAGIC (676):** `ScType::Antimagic` (SC-ID 504), magische Schadensreduktion, 30s.
- **NPC_INVINCIBLE (685):** `ScType::Invincible` (SC-ID 505), vollständige Schadensimmunität, 300s.
- **NPC_PULSESTRIKE (661):** Nahkampf-Splash-Schaden.
- **NPC_PULSESTRIKE2 (712):** Kein direkter Schaden.
- **NPC_SUMMONSLAVE (196):** Sklaven-Beschwörung, Striktes Slave-Cap (5) wird serverseitig im Mob-AI (`mob_ai.rs`, `master_id`, `can_summon`) erzwungen.

### 7. RODecomp S2C-Paket-Frames (gameplay_packets.rs)
Alle exakt gegen `vendor/rodecomp-ref/Source/Client/Mode/GameModePackets.cpp` vermessen:
- `ZcSpiritsPacket` (0x01d0, Fixed 8): packetType(2) + aid(4) + amount(2)
- `ZcTargetSpiritsPacket` (0x01e1, Fixed 8): packetType(2) + aid(4) + targetId(4) + amount(2) — Länge laut `PacketRegistrations.inc` (Registry bindend)
- `ZcSpiritsAttributePacket` (0x08cf, Fixed 10): packetType(2) + aid(4) + spiritsType(2) + num(2)
- `ZcMillenniumShieldPacket` (0x0440, Fixed 10): packetType(2) + aid(4) + level(2) + active(2)
Alle mit `PACKET_ID`, `WIRE_SIZE`, Größentests und `#[repr(C, packed)]`.

### 8. Registry & Codec
- `scripts/generate_lengths.py`: Manuelle Ergänzungen für `0x01d0` (Fixed 8), `0x01e1` (Fixed 8), `0x08cf` (Fixed 10) im sanctioned `manual additions`-Block; `lengths.rs` regeneriert (Determinismus geprüft: Eingabe = Ausgabe).
- `crates/rathena-protocol/src/lengths.rs` bleibt unantastbar, wird nur über den Generator gepflegt.
- Codec validiert Body-Längen strikt gegen Registry (fehlerhafte Länge → Connection-Close statt stillem Datenverlust).

## Code-Qualität
- `cargo fmt --all -- --check`: PASSED
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: PASSED
- `cargo test --workspace --all-features`: PASSED (inkl. `depth2_special_skills_mvp_e2e`)
- `cargo deny check`: PASSED
- Release-Build: 9 `.exe` in `dist/Yggdrasil/server/`

## Commit-Dateien
- `scripts/generate_lengths.py` (manuelle S2C-Einträge ZC_SPIRITS/2/ATTRIBUTE)
- `crates/rathena-protocol/src/lengths.rs` (regeneriert)
- `crates/rathena-protocol/src/gameplay_packets.rs` (neue S2C-Structs + Tests)
- `crates/rathena-map/src/sc_data.rs` (neue ScType-Varianten)
- `crates/rathena-map/src/status_change_engine.rs` (sc_type_to_id, sc_value, sc_id-Mapping)
- `crates/rathena-map/src/server.rs` (ClientSession.spirit_balls)
- `crates/rathena-map/src/handlers/connection.rs` (spirit_balls Initialisierung)
- `crates/rathena-map/src/handlers/combat.rs` (S2C-Frames, SC-Anwendung, Geisterkugel-Logik)
- `crates/rathena-map/src/skills/auto_factory.rs` (EXPLICIT_SKILL_IDS + build_explicit_behavior-Arme)
- `crates/rathena-map/src/skills/knight.rs` (RK-Runen/Millennium Shield)
- `crates/rathena-map/src/skills/third_jobs.rs` (Rolling Cutter, New Poison, Reading SB, SO-Insignien)
- `crates/rathena-map/src/skills/special_skills.rs` (MVP-Skills + Sura-Combos)
- `crates/rathena-map/tests/depth2_special_skills_mvp_e2e.rs` (E2E + Behavior-Tests)
- `docs/adr/DEPTH-2-notes.md` (dieser ADR)
- `docs/ai-roadmap/TRACKER.yaml` (DEPTH-2 done, current_active_wp: DEPTH-3)

## Nächstes WP: DEPTH-3
Volle Dual-Vendor-Parität (Pre-RE + RE), finale 1000+-Vektor-Orakel, Release-Zertifizierung.
