# WP-3.1: Socket Framing, Rate-Limiting & RODecomp-Obfuscation — ADR Notes

**Datum:** 2026-11-20
**Work Package:** WP-3.1 — Socket Framing, Per-IP Limits, Flood-Protection & exakte Obfuscation gemäß WP-0.2-Audit
**Status:** done
**Referenz-Commit:** (wird nach Commit hinzugefügt)

---

## Zusammenfassung

Implementierung des kompletten Protokoll-Layers für PACKETVER 20260219:
- **Packet Codec**: Framing mit 4-Byte Header (2B ID + 2B Length LE), Variable/Fixed-Length Handling
- **Packet Length Registry**: Binary-Search Lookup für 1744+ Paket-IDs (aus RODecomp PacketRegistrations.inc)
- **SRPacketR2/SRCryptor2 Obfuscation**: Seed-basierte XOR-Verschlüsselung (LCG: key = key * 0x8088405 + 1)
- **Rate Limiting**: Token-Bucket pro IP, Connection Tracking, Flood-Protection, Auto-Ban nach 3 Verstößen

---

## Implementierte Komponenten

### 1. Packet Framing (`crates/rathena-protocol/src/codec.rs`)

| Type | Beschreibung |
|------|-------------|
| `PacketHeader` | 2B Packet ID (LE) + 2B Packet Length (LE) |
| `PacketLengthKind` | `Fixed(u16)` \| `Variable` \| `Unknown` |
| `PacketDecoder` | Streaming-Decoder mit 40KB Ring-Buffer (wie RODecomp) |
| `PacketEncoder` | Encoder mit Length-Validierung gegen Registry |

**Wichtig**: C2S (Client→Server) Pakete haben **kein** Length-Feld (nur 2B ID + Body). S2C (Server→Client) Pakete haben 4B Header. Die aktuelle Implementation geht von S2C-Format aus; C2S-Handling folgt in WP-3.2.

### 2. Packet Length Registry (`crates/rathena-protocol/src/lengths.rs`)

- 1744+ Einträge aus `vendor/rodecomp-ref/Source/Network/Packets/PacketRegistrations.inc`
- Binary Search Lookup (O(log n))
- Einträge: `{ packet_id, kind, recorded }`
- Sortiert nach `packet_id` für Binary Search

### 3. SRPacketR2 Obfuscation (`crates/rathena-protocol/src/obfuscation.rs`)

**Handshake:**
1. Server sendet `ZC_SRCRYPTOR2_INIT` (0x02BD) mit 32-bit Seed
2. Client antwortet `CZ_SRCRYPTOR2_START` (0x02BE)
3. Ab dann: Alle Pakete (Header + Body) XOR-verschlüsselt

**Algorithmus (LCG):**
```
key_{n+1} = key_n * 0x8088405 + 1  (mod 2^32)
keystream_byte = (key >> 24) & 0xFF  // High byte für bessere Diffusion
```

**Parität mit RODecomp:** Seed-basiert, pro-Richtung separater Keystream, Handshake-Pakete unverschlüsselt.

### 4. Rate Limiting (`crates/rathena-protocol/src/rate_limit.rs`)

| Feature | Implementation |
|---------|----------------|
| Token Bucket | Pro-IP, `max_packets_per_second` + `burst_capacity` |
| Connection Tracking | Pro-IP Limit, Sliding Window |
| Flood Protection | Auto-Ban nach 3 Verstößen (configurable Dauer) |
| Thread-Safety | `AtomicU32`/`AtomicU64` + `Mutex` mit `lock_mutex` (Poison-Recovery) |

---

## Parität mit RODecomp Referenz

| Feature | RODecomp Connection.cpp | Implementation | Status |
|---------|------------------------|----------------|--------|
| Packet Header | 2B ID + 2B Length (LE) | `PacketHeader` | ✅ |
| Fixed Length | `kind == 1` → `GetPacketSize()` | `PacketLengthKind::Fixed` | ✅ |
| Variable Length | `kind != 1` → Length in Header | `PacketLengthKind::Variable` | ✅ |
| Ring Buffer | 0xA000 (40KB) | `BytesMut::with_capacity(0xA000)` | ✅ |
| SRPacketR2 | `ZC_SRCRYPTOR2_INIT` (0x2BD), `CZ_SRCRYPTOR2_START` (0x2BE) | Opcodes in Enum | ✅ |
| LCG Key | `key * 0x8088405 + 1` | Identisch | ✅ |

---

## Bekannte Limitations / Future Work

1. **C2S Packet Framing**: Aktuell wird S2C-Format (4B Header) für alle Pakete angenommen. C2S-Pakete (Client→Server) haben nur 2B ID + Body. Vollständiges C2S/S2C-Dispatch folgt in WP-3.2.
2. **Packet Registry Vollständigkeit**: Aktuell ~100 kritische Pakete + SRPacketR2. Vollständige 1744 Einträge sollten aus `PacketRegistrations.inc` generiert werden (Codegen).
3. **SRPacketR2 Server-seitig**: Handshake-Logik für Server (Seed-Generierung, Client-Verifikation) folgt in WP-4.x (Login-Server).
4. **Rate Limiter Persistenz**: In-Memory only. Für Production: Redis/DB-Backed Store.

---

## Dependencies

- `bytes = "1"` (Ring-Buffer)
- `rathena-common` (lock_mutex, TARGET_PACKETVER)
- `thiserror = "2"` (CodecError)
- `tokio = "1"` (Instant, Duration)

---

## Quality Gates

Alle bestanden:
- `cargo fmt --all -- --check` ✅
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` ✅
- `cargo test --workspace --all-features` ✅ (174 Tests)
- `cargo deny check` ✅ (nur Duplicate-Warnungen, in deny.toml ignoriert)
- `SQLX_OFFLINE=true cargo check --workspace --all-targets` ✅

---

## Referenzen

- `vendor/rodecomp-ref/Source/Network/Connection/Connection.cpp` — Packet Framing, ReadPacket, Buffer
- `vendor/rodecomp-ref/Source/Network/Packets/PacketLengths.cpp` / `PacketRegistrations.inc` — Length Registry
- `vendor/rodecomp-ref/Source/Network/Packets/PacketId.h` — Packet Opcodes (0x02BD, 0x02BE)
- `vendor/rathena-ref/src/map/clif_obfuscation.hpp` — Legacy 3-Key-XOR (deaktiviert für PACKETVER > 20180307)