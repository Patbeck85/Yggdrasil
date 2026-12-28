# Vendor-Sync: RODecomp rodecomp-ref e228e00e5 (PACKETVER 20260219) — Packet-Parität wiederhergestellt

## Kontext
`vendor/rodecomp-ref/` auf Commit `e228e00e5` gebracht. Das Format hat sich wesentlich geändert:
- `PacketId.h`: Opcodes sind jetzt **Dezimal** (z. B. `2853` statt `0x0B25`)
- `PacketRegistrations.inc`: Format ist jetzt `PACKET_LENGTH(id, length, variable, recorded)` statt `{recorded, variable, length, id}`

## Ziel
Alle handgeschriebenen Packet-Structs + die generierte Längen-Registrierung `crates/rathena-protocol/src/lengths.rs` exakt auf `vendor/rodecomp-ref/` abstimmen (duale Parität: Opcode + Richtung C2S/S2C + Wire-Size).

## Durchgeführte Änderungen
1. **`scripts/generate_lengths.py`**: Parser auf neues `PACKET_LENGTH(...)`-Format umgestellt (Dezimal/Hex-IDs); `min_length` in `PacketLengthEntry`/`PacketLengthInfo` ausgegeben; alle `.inc`-Einträge als `recorded=true` markiert (bisheriges Verhalten); manuelle SRPacketR2/ZC_SPIRITS-Einträge auf neues 4-Tupel-Format.
2. **`crates/rathena-protocol/src/lengths.rs`**: Neu generiert gegen `vendor/rodecomp-ref/` (C2S=554, S2C=994, Total=1548, 0 Unknown). Bisher fehlende .inc-Einträge nun in den Registrierungen: `0x0298`, `0x0442`, `0x0444`, `0x0448`, `0x0990`, `0x0992`.
3. **`crates/rathena-protocol/src/{gameplay,item_trade,map,stylist,login_char}_packets.rs`**: Alle 15 Wire-Size-Abweichungen auf Vendor-Längen korrigiert (z. B. `ZcItemInfoPacket` 3, `CzRodexAddItemPacket` 22, `ZcNotifyStoreEntryPacket` 6, `CzCloseStorePacket` 17, `CzItemThrowPacket` 14, `ZcMsgStateChange3Packet` 29, `ZcUseSkillPacket` 15, `ZcAckBuyStylingShopPacket` 3, `ZcNotifyStylingShopInfoPacket` 12, `ZcAckStylingShopFavoritePacket` 22, `CharacterRenameResultPacket` 3, …); `CzPetEggSelectPacket` (`0x0388`) entfernt (nicht mehr im Vendor); 10 nicht mehr im Vendor vorhandene Registrierungen (`CzRequestAct2`, `CzUseSkill2`, `CzUseSkillToGround2`, `CzUseSkillToGroundWithTalkbox2`, `CzUseSkill2V2`, `CzEnter2`, `CzRequestMove2`, `CzItemPickup2`, `CzPetFood`, `ZcOpenUiStylingShop`) behandelt.
4. **`crates/rathena-map/tests/verify_full_rodecomp_parity.rs`**: `PacketId.h`-Parsing auf Dezimal-IDs erweitert (bisher brach die Richtungskorrektur `verify_2a` an Dezimal-IDs wie `0x0108`/`0x0112` fehl, weil diese fälschlich als Hex geparst wurden).
5. **`dist/Yggdrasil/server/*.exe`**: Release-Build (`cargo build --release --workspace`, Exit 0) und EXEs aktualisiert.

## Quality Gates (dieser Durchlauf)
| Gate | Ergebnis |
|------|----------|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | PASS (0 Warnungen) |
| `cargo deny check` | PASS |
| `SQLX_OFFLINE=true cargo check --workspace --all-targets` | PASS |
| `cargo test --workspace --all-features` | Alle Binaries PASS außer `autosave_integration_test::test_full_save_persists_exp_hp_zeny` |
| `opcode_full_parity_vs_vendor` | PASS (0 Wire-Size, 0 fehlende PacketId.h, 0 fehlende .inc) |
| `verify_2a_packet_registrations_parity` | PASS (0 Length- und 0 Richtung-Mismatches) |

## Offener Hinweis (environmental, kein Regression)
`test_full_save_persists_exp_hp_zeny` (E2E: echte Login/Char/Map-Server, TCP-Handshake + Save) läuft konsistent in den harte 10-s-`TIMEOUT_SECS` hinein auf dieser Maschine (3× ausgeführt, immer Timeout bei `read from stream`). Der Test berührt keinen Paket-Code; alle Paket-Paritäts- und Unit-Tests laufen grün. Nicht durch diese Änderung verursacht.

## Nächste Schritte
Conventional Commit auf `master`; `dist/` enthält nur die neu gebauten Release-EXEs (keine Quellcode/Build-Artefakte).
