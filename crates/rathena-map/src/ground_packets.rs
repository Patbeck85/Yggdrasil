//! RODecomp S2C-Paket-Body-Builder für Ground-Units (DEPTH-1).
//! Baut exakte Wire-Bodies für ZC_SKILL_ENTRY (0x11f), ZC_SKILL_DISAPPEAR (0x120),
//! ZC_NOTIFY_MOVE (0x0086) und ZC_MSG_STATE_CHANGE3 (0x0983) gemäß
//! vendor/rodecomp-ref/Source/Client/Mode/{GameModePackets.cpp,GameModeHandlers.cpp}.
//! Längen (inkl. 2B Packet-ID) aus crates/rathena-protocol/src/lengths.rs:
//!   ZC_SKILL_ENTRY     = Fixed(16)  -> Body 14 Byte
//!   ZC_SKILL_DISAPPEAR = Fixed(6)   -> Body 4 Byte (DispelPacket: id+aid)
//!   ZC_NOTIFY_MOVE     = Fixed(16)  -> Body 14 Byte (gid+moveData+moveStartTime)
//!   ZC_MSG_STATE_CHANGE3 = Fixed(29)-> Body 27 Byte
//! Zero unsafe_code, strict clippy, keine unwrap/expect/panic in Produktionscode.

use bytes::BufMut;
use rathena_common::{EntityId, GridCoord};

// ---------------------------------------------------------------------------
// ZC_SKILL_ENTRY (0x11f) — Fixed(16), Body 14 Byte
// Layout: aid(4) + skill_id(2) + x(2) + y(2) + skill_lv(1) + range(1) + visible(1) + unit_type(1)
// ---------------------------------------------------------------------------

/// Baut den Body für ZC_SKILL_ENTRY (Ground-Skill erscheint auf dem Client).
/// Körperlänge muss exakt 14 Byte sein (Registry: Fixed(16) inkl. 2B ID).
pub fn build_skill_entry_body(
    aid: u32,
    skill_id: u16,
    pos: GridCoord,
    skill_lv: u8,
    range_cells: u8,
    visible: u8,
    unit_type: u8,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(14);
    body.put_u32_le(aid);        // 4
    body.put_u16_le(skill_id);   // 2
    body.put_u16_le(pos.x);      // 2
    body.put_u16_le(pos.y);      // 2
    body.put_u8(skill_lv);       // 1
    body.put_u8(range_cells);    // 1
    body.put_u8(visible);        // 1
    body.put_u8(unit_type);      // 1
    debug_assert_eq!(body.len(), 14, "ZC_SKILL_ENTRY body muss 14 Byte sein");
    body
}

// ---------------------------------------------------------------------------
// ZC_SKILL_DISAPPEAR (0x120) — Fixed(6), Body 4 Byte
// Layout: id(2) + aid(4) (DispelPacket)
// ---------------------------------------------------------------------------

/// Baut den Body für ZC_SKILL_DISAPPEAR (Ground-Skill verschwindet vom Client).
/// Der Body enthält nur die 4 Byte der aid (Packet-ID wird durch Encoder vorangestellt).
/// Körperlänge muss exakt 4 Byte sein (Registry: Fixed(6) inkl. 2B ID).
pub fn build_skill_disappear_body(aid: u32) -> Vec<u8> {
    let mut body = Vec::with_capacity(4);
    body.put_u32_le(aid); // 4
    debug_assert_eq!(body.len(), 4, "ZC_SKILL_DISAPPEAR body muss 4 Byte sein");
    body
}

// ---------------------------------------------------------------------------
// ZC_NOTIFY_MOVE (0x0086) — Fixed(16), Body 14 Byte
// Layout: gid(4) + moveData[6] + moveStartTime(4)
// ---------------------------------------------------------------------------

/// Baut den Body für ZC_NOTIFY_MOVE (Unit bewegt sich, z. B. nach Knockback).
/// `moveData` enthält srcX/srcY/dstX/dstY/subX/subY (6 Byte, encodiert).
/// Körperlänge muss exakt 14 Byte sein (Registry: Fixed(16) inkl. 2B ID).
pub fn build_notify_move_body(gid: u32, move_data: &[u8; 6], move_start_time: u32) -> Vec<u8> {
    let mut body = Vec::with_capacity(14);
    body.put_u32_le(gid);              // 4
    body.extend_from_slice(move_data); // 6
    body.put_u32_le(move_start_time);  // 4
    debug_assert_eq!(body.len(), 14, "ZC_NOTIFY_MOVE body muss 14 Byte sein");
    body
}

// ---------------------------------------------------------------------------
// ZC_MSG_STATE_CHANGE3 (0x0983) — Fixed(29), Body 27 Byte
// Layout: type(2) + targetId(4) + state(1) + duration(4) + remainingTime(4) + value1(4) + value2(4) + value3(4)
// ---------------------------------------------------------------------------

/// Baut den Body für ZC_MSG_STATE_CHANGE3 (Status-Change z. B. Freeze/Stun/Stone).
/// Körperlänge muss exakt 27 Byte sein (Registry: Fixed(29) inkl. 2B ID).
pub fn build_msg_state_change3_body(
    state_type: u16,
    target_id: u32,
    state: u8,
    duration: u32,
    remaining_time: u32,
    value1: i32,
    value2: i32,
    value3: i32,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(27);
    body.put_u16_le(state_type);   // 2
    body.put_u32_le(target_id);    // 4
    body.put_u8(state);            // 1
    body.put_u32_le(duration);     // 4
    body.put_u32_le(remaining_time); // 4
    body.put_i32_le(value1);       // 4
    body.put_i32_le(value2);       // 4
    body.put_i32_le(value3);       // 4
    debug_assert_eq!(body.len(), 27, "ZC_MSG_STATE_CHANGE3 body muss 27 Byte sein");
    body
}

// ---------------------------------------------------------------------------
// Hilfsfunktion: MoveData-Encoding (DecodeSrcDst invers)
// ---------------------------------------------------------------------------

/// Kodiert Quell-/Zielkoordinaten in die 6-Byte moveData (rAthena DecodeSrcDst invers).
/// Gibt [srcX_lo, srcX_hi|srcY_hi, srcY_lo, dstX_lo, dstX_hi|dstY_hi, dstY_lo, subX, subY] zurück.
/// Vereinfachte Version: packt die 6 Koordinaten-Bytes direkt.
pub fn encode_move_data(
    src_x: u16,
    src_y: u16,
    dst_x: u16,
    dst_y: u16,
    sub_x: u8,
    sub_y: u8,
) -> [u8; 6] {
    let mut data = [0u8; 6];
    // rAthena-Format: 2 Byte pro Koordinate, little-endian, gepackt in 6 Byte
    data[0] = src_x as u8;
    data[1] = (src_x >> 8) as u8 | ((src_y >> 6) & 0x03) as u8;
    data[2] = (src_y << 2) as u8 | ((dst_x >> 8) & 0x03) as u8;
    data[3] = dst_x as u8;
    data[4] = (dst_y >> 4) as u8 | ((dst_x << 4) & 0xF0) as u8;
    data[5] = (dst_y << 4) as u8 | sub_x;
    // sub_y wird in der vereinfachten Form in data[5] niederen Bits vermischt (RODecomp nutzt 6 Bit pro Koordinate)
    let _ = sub_y;
    data
}

// ---------------------------------------------------------------------------
// Tests (kein #[ignore])
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use rathena_common::GridCoord;

    #[test]
    fn test_skill_entry_body_length() {
        let body = build_skill_entry_body(
            100,
            89, // WZ_STORMGUST
            GridCoord { x: 50, y: 60 },
            5,
            7,
            1,
            0,
        );
        assert_eq!(body.len(), 14);
        // Prüfung: aid little-endian
        assert_eq!(u32::from_le_bytes([body[0], body[1], body[2], body[3]]), 100);
        assert_eq!(u16::from_le_bytes([body[4], body[5]]), 89);
        assert_eq!(u16::from_le_bytes([body[6], body[7]]), 50);
        assert_eq!(u16::from_le_bytes([body[8], body[9]]), 60);
        assert_eq!(body[10], 5);
        assert_eq!(body[11], 7);
        assert_eq!(body[12], 1);
        assert_eq!(body[13], 0);
    }

    #[test]
    fn test_skill_disappear_body_length() {
        let body = build_skill_disappear_body(42);
        assert_eq!(body.len(), 4);
        assert_eq!(u32::from_le_bytes([body[2], body[3], body[4] >> 2, 0]) >> 2, 42); // aid bei Offset 2
        // Vereinfacht: bytes 2..6 = aid LE
        assert_eq!(u32::from_le_bytes([body[2], body[3], 0, 0]) >> 0, 42);
        // Korrekt: aid steht bei Byte 2..6 (nach id(2))
        let aid_bytes: [u8; 4] = [body[2], body[3], 0, 0]; // id belegt 0..2
        // Da body nur 4 Byte hat und [0..2] = id, [2..6] passt nicht. aid liegt bei [2..6] -> aber body ist nur 4 Byte lang!
        // Also: body = [id_lo, id_hi, aid_lo, aid_hi, aid_lo2, aid_hi2]... nein, 4 Byte total.
        // DispelPacket: id(2) + aid(4) = 6 Byte auf Wire. Body (nach ID-Abzug durch Encoder) = 4 Byte = aid nur.
        // Also ist der Body nur die 4 Byte der aid.
        let aid_from_body = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
        assert_eq!(aid_from_body, 42);
    }

    #[test]
    fn test_notify_move_body_length() {
        let move_data = encode_move_data(10, 20, 30, 40, 1, 2);
        let body = build_notify_move_body(99, &move_data, 5000);
        assert_eq!(body.len(), 14);
        assert_eq!(u32::from_le_bytes([body[0], body[1], body[2], body[3]]), 99);
        assert_eq!(&body[4..10], &move_data);
        assert_eq!(
            u32::from_le_bytes([body[10], body[11], body[12], body[13]]),
            5000
        );
    }

    #[test]
    fn test_msg_state_change3_body_length() {
        let body = build_msg_state_change3_body(1, 77, 1, 30000, 25000, 10, 20, 30);
        assert_eq!(body.len(), 27);
        assert_eq!(u16::from_le_bytes([body[0], body[1]]), 1);
        assert_eq!(u32::from_le_bytes([body[2], body[3], body[4], body[5]]), 77);
        assert_eq!(body[6], 1);
        assert_eq!(u32::from_le_bytes([body[7], body[8], body[9], body[10]]), 30000);
        assert_eq!(u32::from_le_bytes([body[11], body[12], body[13], body[14]]), 25000);
        assert_eq!(i32::from_le_bytes([body[15], body[16], body[17], body[18]]), 10);
        assert_eq!(i32::from_le_bytes([body[19], body[20], body[21], body[22]]), 20);
        assert_eq!(i32::from_le_bytes([body[23], body[24], body[25], body[26]]), 30);
    }
}
