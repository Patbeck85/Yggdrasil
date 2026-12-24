---
name: rodecomp-protocol-parity
description: "RODecomp packet parity: PacketRegistrations.inc vs PacketId.h, C2S/S2C direction, generate_lengths.py"
version: "1.0.0"
author: Hermes Agent
license: MIT
trigger: "Packet opcodes, lengths, or direction must be verified 1:1 against vendor/rodecomp-ref/ (RODecomp client PACKETVER 20260219)"
metadata:
  hermes:
    tags: [rodecomp, protocol, packets, parity, generate_lengths, c2s, s2c]
    related_skills: [rathena-dual-source-gameplay, rust-enterprise-zero-cheat-gates]
platforms:
  - windows
always_on_rules:
  - "Direction determined exclusively by PacketId.h prefix: CA_/CH_/CZ_ = C2S, AC_/HC_/ZC_/SC_/CS_/TC_ = S2C — NEVER by PacketRegistrations.inc 'record' field (that is only the replay flag)"
  - "Lengths use strict assert_eq!(actual_len, rodecomp_len) — zero tolerance, no >=/<=/range/skip leniency"
  - "SRPacketR2 handshake packets (0x02BD-S2C, 0x02BE-C2S, 0x02BF-S2C, 0x02C0-C2S) are manual additions: recorded=false, not in PacketRegistrations.inc"
  - "No [0x00, 0x00] double-header: encoder.encode_s2c(PKT_ID, &body) prepends the 2-byte packet ID itself — body must NOT contain packet_id"
  - "cargo test -p rathena-protocol --test packet_registrations_parity must pass: all 1743 recorded entries validated length + direction"
---
# RODecomp Protocol Parity

**Trigger:** Packet opcodes, lengths, or direction must be verified 1:1 against `vendor/rodecomp-ref/` (RODecomp client PACKETVER 20260219). Use when adding/modifying packets, lengths, or direction logic.

## Core Principle

Every packet opcode, length, and C2S/S2C direction is verified against `vendor/rodecomp-ref/Source/Network/Packets/`. Nothing is guessed or invented. Direction comes **exclusively** from `PacketId.h` prefixes — the `record` field in `PacketRegistrations.inc` is only the replay flag, not C2S vs S2C.

## The 5 Verification Pillars

### 1. PacketRegistrations.inc → lengths.rs via generate_lengths.py

Run `python3 scripts/generate_lengths.py` to regenerate `crates/rathena-protocol/src/lengths.rs`. The script:

- Parses all `{record, variable, length, id}` entries from `PacketRegistrations.inc` (1744 entries, 1743 unique IDs)
- Parses all `ID_XXX = 0xHHHH` entries from `PacketId.h` (1714 IDs)
- Maps direction by prefix: `ID_CA_/ID_CH_/ID_CZ_` → C2S, `ID_AC_/ID_HC_/ID_ZC_/ID_SC_/ID_CS_/ID_TC_` → S2C
- Produces `695 C2S + 1052 S2C = 1747` total entries
- Adds 4 manual SRPacketR2 entries as `recorded: false` (not in .inc)

### 2. Two-Stage Framing (No Double Header)

**Rule:** `encoder.encode_s2c(PKT_ID, &body)` prepends the 2-byte packet ID itself. The `body` passed to `encode_s2c` **must not** contain the packet_id field. Verify body length against `lengths.rs` registry.

**Wrong:**
```rust
// body already contains 0x0069 header — DOUBLE HEADER
let body = [0x00, 0x69, ...]; 
encoder.encode_s2c(0x0069, &body);
```

**Right:**
```rust
let body = [/* only payload fields, no packet_id */];
encoder.encode_s2c(0x0069, &body);
```

### 3. Zero Tolerance Length Checks

Never adapt tests to match bugs. Use strict `assert_eq!(actual_len, rodecomp_len)` everywhere. No `>=`, `<=`, range checks, or `if len !=` skips. If RODecomp.exe crashes on 1-byte length deviation, the test must catch it.

### 4. Parity Tests

Both tests must pass with `cargo test -p rathena-protocol --test packet_registrations_parity` and `cargo test -p rathena-map --test verify_full_rodecomp_parity --verify_2a`:

- `packet_registrations_parity` — length parity: all recorded entries match `.inc` lengths exactly (1743 entries)
- `packet_registrations_direction_parity` — direction parity: every entry's C2S/S2C placement matches its `PacketId.h` prefix (1393 entries checked)
- `verify_2a_packet_registrations_parity` — VERIFY-2a: C2S=693, S2C=1050, 0 mismatches, direction verified on 1637 entries

### 5. Known Packet Examples

| ID | Name | Direction | Kind | Length |
|----|------|-----------|------|--------|
| 0x0064 | CZ_REQ_LOGIN | C2S | Fixed | 55 |
| 0x0065 | ZC_ACK_LOGIN | S2C | Fixed | varies |
| 0x0069 | ZC_ACK_REQ_LOGIN | S2C | Variable | -1 |
| 0x006B | HC_ACCEPT_ENTER | S2C | Variable | -1 |
| 0x0067 | CH_MAKE_CHAR | C2S | Fixed | 37 |
| 0x02BD | ZC_SRCRYPTOR2_INIT | S2C | Fixed | 8 |
| 0x02BE | CZ_SRCRYPTOR2_START | C2S | Fixed | 2 |
| 0x0085 | CZ_REQUEST_MOVE | C2S | Fixed | 10 |
| 0x0086 | ZC_NOTIFY_MOVE | S2C | Fixed | 16 |

## Pitfalls

- **`record` field confusion:** `record=0/1` in PacketRegistrations.inc is the replay flag. Do NOT use it for C2S/S2C direction. Use `PacketId.h` prefix only.
- **0x0069/0x006B direction:** These are S2C (AC_ACCEPT_LOGIN, HC_ACCEPT_ENTER), not C2S. Moving them to C2S breaks Login/Char decode sequences.
- **SRPacketR2 recorded flag:** Manual additions (0x02BD-BF) must be `recorded: false` — they are not in PacketRegistrations.inc.
- **Variable-length header:** Variable packets have wire format `[2B ID][2B TotalLen][Body]`. Fixed packets have `[2B ID][Body]`. The decoder reads TotalLen from bytes 2-3 for Variable kind.

## References

- `scripts/generate_lengths.py` — generator for lengths.rs
- `vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc` — source of truth for lengths
- `vendor/rodecomp-ref/Source/Network/Packets/PacketId.h` — source of truth for direction
- `crates/rathena-protocol/tests/packet_registrations_parity.rs` — length + direction parity tests
- `crates/rathena-map/tests/verify_full_rodecomp_parity.rs` — VERIFY-2 E2E parity tests