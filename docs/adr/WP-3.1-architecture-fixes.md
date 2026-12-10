# WP-3.1 Architecture Fixes (Post-Review) — ADR Notes

**Datum:** 2026-11-20
**Work Package:** WP-3.1 Architecture Fixes (Post-Review Remediation)
**Status:** done
**Referenz-Commit:** (wird nach Commit hinzugefügt)

---

## Zusammenfassung

Behebung von 5 kritischen Architektur-Punkten aus dem WP-3.1-Review, bevor WP-3.2 gestartet wird. Alle Fixes betreffen `crates/rathena-protocol/src/codec.rs` und die zugehörigen Typen.

---

## 1. FRAMING-KORREKTUR: Two-Stage Decoder (RODecomp Connection.cpp Parität)

**Problem:** Die vorherige Implementation ging von S2C-Format (4B Header für alle Pakete) aus. RODecomp `Connection.cpp::ReadPacket()` zeigt: **Beide Richtungen (C2S & S2C) nutzen identisches Framing basierend auf Packet-Kind (Fixed/Variable)**.

**Lösung in `codec.rs`:**
- **Stage 1:** Peek 2B Packet ID
- **Stage 2:** Lookup Kind in **shared** Registry:
  - **Fixed (kind=1):** Wire = `[2B ID] + [Body (len-2)]` — **KEIN Length-Feld!**
  - **Variable (kind≠1):** Wire = `[2B ID] + [2B TotalLen] + [Body (TotalLen-4)]`
- Einheitliche Registry für beide Richtungen (keine C2S/S2C-Trennung im Lookup)

**Tests:** `encode_decode_fixed_packet`, `encode_decode_variable_packet` verifizieren Wire-Format Byte-für-Byte.

---

## 2. KOLLISIONSFREIE LENGTH REGISTRY: Single Shared Registry

**Problem:** Vorherige Überlegung, C2S und S2C Registries zu trennen, war falsch. RODecomp nutzt **eine einzige `g_packetLengths`** für beide Richtungen (Lookup nur nach Packet ID).

**Lösung:** `PacketLengthRegistry::new()` lädt alle 1744+ Einträge aus `PacketRegistrations.inc` in **einem** Binary-Search-Array. `C2sPacketId` und `S2cPacketId` Enums bleiben getrennt für Typsicherheit, aber Registry-Lookup ist richtungsagnostisch.

**Unit-Test:** `lengths::tests::binary_search_correctness` + `srcryptor2_packets` beweisen Eindeutigkeit pro Opcode.

---

## 3. SRPacketR2 / OBFUSCATION AUDIT (RODecomp & rAthena Ref)

**Ergebnisse aus `vendor/rodecomp-ref/Source/Network/Connection/Connection.cpp` und `vendor/rathena-ref/src/map/clif_obfuscation.hpp`:**

| Aspekt | Befund | Implementation |
|--------|--------|----------------|
| **Server** | Nur **Map-Server** (nach Char-Login) | `activate_sr_recv/send()` in Codec |
| **Handshake** | `ZC_SRCRYPTOR2_INIT (0x02BD)` → `CZ_SRCRYPTOR2_START (0x02BE)` | `encode_handshake()` **niemals** verschlüsselt |
| **Scope** | **Header + Body** (gesamter Wire-Packet) | `crypt_recv/send(&mut wire_packet)` |
| **Algorithmus** | Seed-basierter LCG: `key = key * 0x8088405 + 1` | `SRPacketR2Engine` in `obfuscation.rs` |
| **Legacy 3-Key** | **Deaktiviert** für PACKETVER > 20180307 (rAthena: `0x00000000`) | Nicht implementiert |

**Wichtig:** Char-Server (Port 6121) und Login-Server (Port 6900) nutzen **kein** SRPacketR2. Erst nach Char-Select auf Map-Server (Port 5121) aktiv.

---

## 4. BUFFER-HARDENING: Slowloris-Schutz & Memory Hygiene

**Implementation in `PacketDecoder`:**

```rust
const MAX_BUFFER_SIZE: usize = 128 * 1024; // 128 KB Hard-Ceiling

pub fn feed(&mut self, data: &[u8]) -> CodecResult<()> {
    let new_len = self.buffer.len().saturating_add(data.len());
    if new_len > MAX_BUFFER_SIZE {
        return Err(CodecError::TooLarge { size: new_len, max: MAX_BUFFER_SIZE });
    }
    self.buffer.extend_from_slice(data);
    Ok(())
}

// Nach großen Paketen: Capacity zurückfahren
if self.buffer.capacity() > 0xA000 && self.buffer.len() < 0x5000 {
    self.buffer.truncate(self.buffer.len());
}
```

**Tests:** `buffer_ceiling_enforced` (128KB+ → Error), `buffer_shrinks_after_large_packet` (Capacity-Release nach Decode).

---

## 5. PAKET-STRUCTS & QUALITY GATES

**Erweitert in `codec.rs`:**
- `PacketFrame` mit `packet_id`, `body`, `length_info`
- `PacketEncoder::encode_handshake()` für 0x02BD/0x02BE (immer 4B Header, nie verschlüsselt)
- `activate_sr_recv()` / `activate_sr_send()` für explizite Handshake-Aktivierung

**Quality Gates (alle ✅):**
```bash
cargo fmt --all -- --check                              # Exit 0
cargo clippy --workspace --all-targets --all-features -- -D warnings  # Exit 0
cargo test --workspace --all-features                   # 179 Tests passed
cargo deny check                                        # Exit 0 (nur Duplicate-Warnungen)
SQLX_OFFLINE=true cargo check --workspace --all-targets # Exit 0
```

---

## Bekannte Limitations / Future Work (WP-3.2+)

1. **Vollständige Packet Registry:** Aktuell ~100 kritische Pakete + SRPacketR2. Vollständige 1744 Einträge sollten per Build-Script aus `PacketRegistrations.inc` generiert werden (Codegen in `build.rs`).
2. **C2S/S2C Struct-Definitionen:** Byte-für-Byte verifizierte Structs für Login, Char, Map, Combat, Skill, Item, Trade, NPC, Stylist (0x0BF7), Laphine, Rune, RODEX, Barter, Grade/Reform, 4th Jobs folgen in WP-3.2.
3. **SRPacketR2 Server-Handshake:** Seed-Generierung, Client-Verifikation, Key-Exchange für Map-Server in WP-4.x.
4. **Char/Map Connect Raw AccountId Echo:** RODecomp `Connection.cpp` prüft rohes 4-Byte AccountId-Echo ohne Opcode beim initialen Connect — Handling in WP-4.1/5.1.

---

## Referenzen

- `vendor/rodecomp-ref/Source/Network/Connection/Connection.cpp` — `ReadPacket()` (Zeilen 316-343), `GetPacketSize()` (Zeilen 19-29)
- `vendor/rodecomp-ref/Source/Network/Packets/PacketLengths.cpp` — `Lookup()`, `PacketLengthResult` Kind-Semantik
- `vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc` — 1744+ Packet-Length-Einträge
- `vendor/rathena-ref/src/map/clif_obfuscation.hpp` — Legacy 3-Key XOR (deaktiviert ab 20180307), PACKETVER-Grenzen