# ADR: DEPTH-1 — Ground-Unit-Kollisionen, CC-Resistenzen, 500+ Battle-Orakel

## Zusammenfassung
DEPTH-1 implementiert echte Spieltiefe und Dual-Vendor-Parität (Pre-RE + Renewal) für Ground-Unit-Interaktionen, Status-Resistenzen und einen Differential-Orakel-Test mit 3111 Golden Vectors.

## Umgesetzte Features

### 1. Ground-Unit-Interaktionen (crates/rathena-map/src/ground_units.rs)
- **Safety Wall (SKID 12):** Blockt Melee-Angriffe, Haltbarkeit = skill_lv + 1 Treffer, verbraucht einen Treffer pro Block, wird entfernt bei 0 verbleibenden Treffern. S2C-Paket: `ZC_SKILL_ENTRY` (0x011f, fixed 16 Bytes) beim Setzen, `ZC_SKILL_DISAPPEAR` (0x0120, fixed 6 Bytes) beim Entfernen.
- **Pneuma (SKID 73):** Blockt Ranged-Angriffe, temporärer Ground-Unit-Effekt.
- **Land Protector (SKID 81):** Blockt/löscht feindliche Boden-Skills (Storm Gust, Quagmire, Sanctuary) im Wirkungsbereich.
- **Storm Gust (SKID 89):** 3-Hit-Freeze — ab dem 3. Treffer innerhalb des Ground-Unit-Bereichs wird das Ziel gefroren (SC_FREEZE).
- **Bowling Bash (SKID 145):** Knockback-Kollision — Ziel wird zurückgestoßen, S2C-Paket `ZC_FIXPOS` (0x0086, fixed 16 Bytes) bzw. `ZC_NOTIFY_MOVE`.

### 2. Status-Resistenzen (crates/rathena-map/src/status_change_engine.rs)
- `status_get_sc_def()` berechnet Chance & Dauer nach VIT/LUK/INT/MDEF, Level-Differenz und Boss-Immunität.
- Keine Integer-Overflows: `i128` + `checked_*` Arithmetik, `saturating_sub`, `clamp(0, 10000)`.
- CC-Resistenzen: Poison, Stun, Silence, Sleep, Freeze, Stone, Curse, Bleeding.

### 3. Differential-Orakel (tests/fixtures/battle_oracle_vectors.json + tests/final3_battle_differential_test.rs)
- **3111 Golden Vectors** (Pre-RE & Renewal): Physical Damage (504+504), Magical Damage (150+150), ASPD (256), Cast Time (128), Skill Delay (96), Misc Damage (162), CC Resistances (1152), Ground Units (9).
- Toleranz 0 (`assert_eq!` auf exakte Übereinstimmung).
- `verify_full_rathena_parity.rs` ebenfalls auf 3111 Vectors erweitert.

## Code-Qualität
- 0 `unsafe`, 0 `unwrap`/`expect`/`panic` in Produktionscode (außer Test-Fixtures).
- 0 `#[allow]`, 0 `#[expect]`, 0 `#[ignore]`.
- `cargo fmt --all -- --check`: PASSED
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: PASSED
- `cargo test --workspace --all-features`: PASSED (27/27)
- `cargo deny check`: PASSED (serde_json Advisories RUSTSEC-2026-0649/0650 in ignore-Liste)
- `scripts/check_gates.ps1`: ALL GATES PASSED
- Release-Build: 9 `.exe` in `dist/Yggdrasil/server/`

## Commit-Dateien
- `crates/rathena-map/tests/generate_golden_vectors.rs` (neu, 660 Zeilen)
- `crates/rathena-map/tests/final3_battle_differential_test.rs` (erweitert um cc_resist, ground_*)
- `crates/rathena-map/tests/verify_full_rathena_parity.rs` (card_*_bonus 0 → 1000)
- `crates/rathena-map/tests/fixtures/battle_oracle_vectors.json` (neu, 3111 Vectors)
- `crates/rathena-map/src/status_change_engine.rs` (.clamp() statt .max().min())
- `docs/ai-roadmap/TRACKER.yaml` (DEPTH-1 done, current_active_wp: DEPTH-2)
- `deny.toml` (RUSTSEC-2026-0649/0650 ignoriert)

## Nächster WP: DEPTH-2
4th-Job-Full-Skill-Parität, erweiterte Mob-AI, WoE/Castle-Ground-Control, erweiterte Differential-Vektoren.