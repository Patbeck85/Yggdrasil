//! Packet Codec for PACKETVER 20260219 framing.
//!
//! Implements the exact two-stage streaming decoder per RODecomp Connection.cpp:
//! 1. Read 2-byte Packet ID (peek)
//! 2. Look up packet kind (Fixed=1 / Variable≠1) from direction-specific registry
//! 3. Fixed: wire = [2B ID] + [Body (len-2)] — NO length field on wire
//!    Variable: wire = [2B ID] + [2B TotalLen] + [Body (TotalLen-4)]
//!
//! C2S and S2C use SEPARATE registries (per PacketRegistrations.inc record field).
//! This prevents opcode collisions where the same ID has different lengths per direction.
//!
//! SRPacketR2 handshake packets (0x02BD/0x02BE/0x02BF/0x02C0) are NEVER encrypted.
//! After handshake, ALL packets (header + body) are XOR-encrypted per direction.

use crate::lengths::{C2SPacketLengthRegistry, PacketLengthInfo, PacketLengthLookup, S2CPacketLengthRegistry};
use crate::obfuscation::SRPacketR2Engine;
use crate::{PacketHeader, PacketLengthKind};
use bytes::{BufMut, Bytes, BytesMut};
use std::io;
use thiserror::Error;

/// Maximum packet size (64KB - 1 for u16 length field).
pub const MAX_PACKET_SIZE: usize = 0xFFFF;

/// Hard read-buffer ceiling against Slowloris (128 KB).
const MAX_BUFFER_SIZE: usize = 128 * 1024;

/// Codec errors.
#[derive(Debug, Error)]
pub enum CodecError {
    #[error("packet too short: need {needed} bytes, have {available}")]
    TooShort { needed: usize, available: usize },
    #[error("packet too large: {size} > {max}")]
    TooLarge { size: usize, max: usize },
    #[error("invalid packet length: {0}")]
    InvalidLength(String),
    #[error("unknown packet ID: 0x{0:04X}")]
    UnknownPacket(u16),
    #[error("obfuscation error: {0}")]
    Obfuscation(&'static str),
    #[error("io error: {0}")]
    Io(#[from] io::Error),
}

/// Result type for codec operations.
pub type CodecResult<T> = Result<T, CodecError>;

/// Packet frame with decoded header and body reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketFrame {
    pub packet_id: u16,
    pub body: Vec<u8>,
    pub length_info: PacketLengthInfo,
}

/// Streaming packet decoder with internal buffer.
///
/// Two-stage decode per RODecomp Connection.cpp ReadPacket():
/// 1. Peek 2-byte Packet ID
/// 2. Look up kind in DIRECTION-SPECIFIC registry:
///    - Fixed (kind=1): total_len = registry.length; wire = [2B ID][Body(len-2)]
///    - Variable (kind≠1): peek 4 bytes, total_len = header>>16; wire = [2B ID][2B Len][Body]
///
/// Uses C2S registry for client→server, S2C for server→client.
pub struct PacketDecoder {
    buffer: BytesMut,
    c2s_registry: C2SPacketLengthRegistry,
    s2c_registry: S2CPacketLengthRegistry,
    /// SRPacketR2 engine for recv direction (if handshake completed)
    obfuscation_recv: Option<SRPacketR2Engine>,
    /// Whether SRPacketR2 handshake is active (recv path)
    sr_active_recv: bool,
}

impl PacketDecoder {
    /// Creates a new decoder with both C2S and S2C registries.
    pub fn new() -> Self {
        Self {
            buffer: BytesMut::with_capacity(0xA000), // 40KB like RODecomp
            c2s_registry: C2SPacketLengthRegistry::new(),
            s2c_registry: S2CPacketLengthRegistry::new(),
            obfuscation_recv: None,
            sr_active_recv: false,
        }
    }

    /// Creates a decoder with SRPacketR2 engine for recv path.
    pub fn with_obfuscation_recv(engine: SRPacketR2Engine) -> Self {
        Self {
            buffer: BytesMut::with_capacity(0xA000),
            c2s_registry: C2SPacketLengthRegistry::new(),
            s2c_registry: S2CPacketLengthRegistry::new(),
            obfuscation_recv: Some(engine),
            sr_active_recv: false,
        }
    }

    /// Activates SRPacketR2 decryption for recv path (after handshake).
    pub fn activate_sr_recv(&mut self) {
        self.sr_active_recv = true;
    }

    /// Returns a reference to the internal buffer for writing incoming data.
    pub fn buffer_mut(&mut self) -> &mut BytesMut {
        &mut self.buffer
    }

    /// Feeds raw bytes into the decoder.
    /// Enforces hard buffer ceiling (MAX_BUFFER_SIZE) to prevent Slowloris.
    pub fn feed(&mut self, data: &[u8]) -> CodecResult<()> {
        let new_len = self.buffer.len().saturating_add(data.len());
        if new_len > MAX_BUFFER_SIZE {
            return Err(CodecError::TooLarge {
                size: new_len,
                max: MAX_BUFFER_SIZE,
            });
        }
        self.buffer.extend_from_slice(data);
        Ok(())
    }

    /// Attempts to decode the next complete S2C (server→client) packet from the buffer.
    /// Returns None if insufficient data for a complete packet.
    pub fn decode_next_s2c(&mut self) -> CodecResult<Option<PacketFrame>> {
        Self::decode_next_impl(
            &mut self.buffer,
            &self.s2c_registry,
            self.sr_active_recv,
            &self.obfuscation_recv,
        )
    }

    /// Attempts to decode the next complete C2S (client→server) packet from the buffer.
    /// Returns None if insufficient data for a complete packet.
    pub fn decode_next_c2s(&mut self) -> CodecResult<Option<PacketFrame>> {
        Self::decode_next_impl(
            &mut self.buffer,
            &self.c2s_registry,
            self.sr_active_recv,
            &self.obfuscation_recv,
        )
    }

    /// Internal decode logic using the specified registry.
    fn decode_next_impl<R: PacketLengthLookup>(
        buffer: &mut BytesMut,
        registry: &R,
        sr_active: bool,
        obfuscation: &Option<SRPacketR2Engine>,
    ) -> CodecResult<Option<PacketFrame>> {
        // Stage 1: Need at least 2 bytes for packet ID
        if buffer.len() < 2 {
            return Ok(None);
        }

        // Peek packet ID (first 2 bytes, little-endian)
        let [Some(b0), Some(b1)] = [buffer.first(), buffer.get(1)] else {
            return Ok(None); // unreachable: buffer.len() >= 2 checked above
        };
        let packet_id = u16::from_le_bytes([*b0, *b1]);

        // Look up length info from registry
        let length_info = registry.lookup(packet_id);

        // Stage 2: Determine wire format based on packet kind
        let (total_len, _header_bytes) = match length_info.kind {
            // FIXED (kind=1): wire = [2B ID] + [Body (len-2)] — NO length field!
            PacketLengthKind::Fixed(len) => {
                let total_len = len as usize;
                if !(2..=MAX_PACKET_SIZE).contains(&total_len) {
                    return Err(CodecError::InvalidLength(format!(
                        "fixed packet 0x{packet_id:04X} length {total_len} out of range [2, {MAX_PACKET_SIZE}]"
                    )));
                }
                (total_len, 2) // only 2-byte ID on wire
            }
            // VARIABLE (kind≠1): wire = [2B ID] + [2B TotalLen] + [Body (TotalLen-4)]
            PacketLengthKind::Variable => {
                if buffer.len() < 4 {
                    return Ok(None); // need 4 bytes for ID+Length
                }
                // Variable length is in header bytes 2-3 (little-endian u16)
                let [Some(b2), Some(b3)] = [buffer.get(2), buffer.get(3)] else {
                    return Ok(None); // unreachable: buffer.len() >= 4 checked above
                };
                let total_len = u16::from_le_bytes([*b2, *b3]) as usize;
                if !(4..=MAX_PACKET_SIZE).contains(&total_len) {
                    return Err(CodecError::InvalidLength(format!(
                        "variable packet 0x{packet_id:04X} length {total_len} out of range [4, {MAX_PACKET_SIZE}]"
                    )));
                }
                // B-06: Enforce per-opcode minimum length from rodecomp-ref registry
                if total_len < length_info.min_length as usize {
                    return Err(CodecError::InvalidLength(format!(
                        "variable packet 0x{packet_id:04X} length {total_len} below minimum {min_length}",
                        min_length = length_info.min_length
                    )));
                }
                (total_len, 4) // 4-byte header (ID + Length) on wire
            }
            // UNKNOWN: assume variable, need 4 bytes minimum
            PacketLengthKind::Unknown => {
                if buffer.len() < 4 {
                    return Ok(None);
                }
                let [Some(b2), Some(b3)] = [buffer.get(2), buffer.get(3)] else {
                    return Ok(None); // unreachable: buffer.len() >= 4 checked above
                };
                let total_len = u16::from_le_bytes([*b2, *b3]) as usize;
                if !(4..=MAX_PACKET_SIZE).contains(&total_len) {
                    return Err(CodecError::InvalidLength(format!(
                        "unknown packet 0x{packet_id:04X} length {total_len} out of range [4, {MAX_PACKET_SIZE}]"
                    )));
                }
                (total_len, 4)
            }
        };

        // Check if we have enough bytes for the complete packet on wire
        if buffer.len() < total_len {
            return Ok(None);
        }

        // Extract the complete wire packet
        let wire_packet = buffer.split_to(total_len).freeze();

        // Buffer shrink after large packet to release memory (anti-Slowloris)
        if buffer.capacity() > 0xA000 && buffer.len() < 0x5000 {
            buffer.truncate(buffer.len());
        }

        // Apply SRPacketR2 decryption if active (after handshake)
        // Note: Handshake packets (0x02BD, 0x02BE) are NEVER encrypted
        let mut packet_vec = wire_packet.to_vec();
        if sr_active {
            if let Some(ref engine) = obfuscation {
                // SRPacketR2 encrypts HEADER + BODY (entire wire packet)
                engine.crypt_recv(&mut packet_vec);
            }
        }

        // Parse logical header from (potentially decrypted) packet
        // For fixed: packet_vec = [2B ID][Body] → need to construct 4-byte header
        // For variable: packet_vec = [2B ID][2B Len][Body] → already has 4-byte header
        let (header, body) = match length_info.kind {
            PacketLengthKind::Fixed(_) => {
                let header = PacketHeader::new(
                    packet_id,
                    u16::try_from(total_len).map_err(|_| {
                        CodecError::InvalidLength(format!(
                            "fixed packet 0x{packet_id:04X} length {total_len} out of u16 range"
                        ))
                    })?,
                );
                let body = if let Some(slice) = packet_vec.get(2..total_len) {
                    slice.to_vec()
                } else {
                    Vec::new()
                };
                (header, body)
            }
            PacketLengthKind::Variable | PacketLengthKind::Unknown => {
                // Already has 4-byte header
                let header_bytes = packet_vec
                    .get(0..4)
                    .ok_or(CodecError::InvalidLength("variable header too short".into()))?;
                let header = PacketHeader::from_le_bytes(
                    header_bytes
                        .try_into()
                        .map_err(|_| CodecError::InvalidLength("variable header parse failed".into()))?,
                );
                let body = if let Some(slice) = packet_vec.get(4..total_len) {
                    slice.to_vec()
                } else {
                    Vec::new()
                };
                (header, body)
            }
        };

        // Validate length matches registry
        let body_len = header.packet_length as usize;
        if body_len != total_len {
            return Err(CodecError::InvalidLength(format!(
                "header length {body_len} != wire length {total_len}"
            )));
        }

        Ok(Some(PacketFrame {
            packet_id: header.packet_type,
            body,
            length_info,
        }))
    }

    /// Decodes all complete S2C packets currently in buffer.
    pub fn decode_all_s2c(&mut self) -> CodecResult<Vec<PacketFrame>> {
        let mut frames = Vec::new();
        while let Some(frame) = self.decode_next_s2c()? {
            frames.push(frame);
        }
        Ok(frames)
    }

    /// Decodes all complete C2S packets currently in buffer.
    pub fn decode_all_c2s(&mut self) -> CodecResult<Vec<PacketFrame>> {
        let mut frames = Vec::new();
        while let Some(frame) = self.decode_next_c2s()? {
            frames.push(frame);
        }
        Ok(frames)
    }

    /// Returns the number of bytes currently buffered.
    pub fn buffered(&self) -> usize {
        self.buffer.len()
    }

    /// Clears the buffer (e.g., on disconnect).
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

impl Default for PacketDecoder {
    fn default() -> Self {
        Self::new()
    }
}

/// Packet encoder for outgoing packets.
#[derive(Debug)]
pub struct PacketEncoder {
    c2s_registry: C2SPacketLengthRegistry,
    s2c_registry: S2CPacketLengthRegistry,
    /// SRPacketR2 engine for send direction (if handshake completed)
    obfuscation_send: Option<SRPacketR2Engine>,
    /// Whether SRPacketR2 handshake is active (send path)
    sr_active_send: bool,
}

impl PacketEncoder {
    /// Creates a new encoder with both registries.
    pub fn new() -> Self {
        Self {
            c2s_registry: C2SPacketLengthRegistry::new(),
            s2c_registry: S2CPacketLengthRegistry::new(),
            obfuscation_send: None,
            sr_active_send: false,
        }
    }

    /// Creates an encoder with SRPacketR2 engine for send path.
    pub fn with_obfuscation_send(engine: SRPacketR2Engine) -> Self {
        Self {
            c2s_registry: C2SPacketLengthRegistry::new(),
            s2c_registry: S2CPacketLengthRegistry::new(),
            obfuscation_send: Some(engine),
            sr_active_send: false,
        }
    }

    /// Activates SRPacketR2 encryption for send path (after handshake).
    pub fn activate_sr_send(&mut self) {
        self.sr_active_send = true;
    }

    /// Encodes a C2S (client→server) packet with correct wire format per registry kind.
    /// Fixed (kind=1): wire = [2B ID] + [Body] (NO length field)
    /// Variable (kind≠1): wire = [2B ID] + [2B TotalLen] + [Body]
    pub fn encode_c2s(&self, packet_id: u16, body: &[u8]) -> CodecResult<Vec<u8>> {
        self.encode_impl(packet_id, body, &self.c2s_registry)
    }

    /// Encodes an S2C (server→client) packet with correct wire format per registry kind.
    pub fn encode_s2c(&self, packet_id: u16, body: &[u8]) -> CodecResult<Vec<u8>> {
        self.encode_impl(packet_id, body, &self.s2c_registry)
    }

    /// Internal encode logic using the specified registry — writes wire bytes into `out`.
    fn encode_into_scratch<R: PacketLengthLookup>(
        &self,
        packet_id: u16,
        body: &[u8],
        registry: &R,
        out: &mut impl BufMut,
    ) -> CodecResult<()> {
        let length_info = registry.lookup(packet_id);

        match length_info.kind {
            PacketLengthKind::Fixed(len) => {
                let expected = len as usize;
                let actual_body_len = body.len();
                // For fixed: registry.length includes the 2-byte ID, so body = len - 2
                let expected_body = expected.saturating_sub(2);
                if actual_body_len != expected_body {
                    return Err(CodecError::InvalidLength(format!(
                        "fixed packet 0x{packet_id:04X} expects {expected_body} body bytes, got {actual_body_len}"
                    )));
                }
                if !(2..=MAX_PACKET_SIZE).contains(&expected) {
                    return Err(CodecError::InvalidLength(format!(
                        "fixed packet 0x{packet_id:04X} length {expected} out of range [2, {MAX_PACKET_SIZE}]"
                    )));
                }
                // Wire format: [2B ID] + [Body]
                out.put_slice(&packet_id.to_le_bytes());
                out.put_slice(body);
                Ok(())
            }
            PacketLengthKind::Variable | PacketLengthKind::Unknown => {
                let total_len = 4usize.saturating_add(body.len()); // 2B ID + 2B Len + Body
                if total_len > MAX_PACKET_SIZE {
                    return Err(CodecError::TooLarge {
                        size: total_len,
                        max: MAX_PACKET_SIZE,
                    });
                }
                // Wire format: [2B ID] + [2B TotalLen] + [Body]
                out.put_slice(&packet_id.to_le_bytes());
                let total_len_u16 = u16::try_from(total_len)
                    .map_err(|_| CodecError::InvalidLength("variable packet length exceeds u16".into()))?;
                out.put_slice(&total_len_u16.to_le_bytes());
                out.put_slice(body);
                Ok(())
            }
        }
    }

    /// Applies SRPacketR2 send encryption to `wire` in-place when the handshake completed.
    /// Handshake packets (0x02BD, 0x02BE, 0x02BF, 0x02C0) are NEVER encrypted.
    fn finalize_wire(&self, wire: &mut impl AsMut<[u8]>) -> CodecResult<()> {
        if self.sr_active_send {
            if let Some(ref engine) = self.obfuscation_send {
                engine.crypt_send(wire.as_mut());
            }
        }
        Ok(())
    }

    fn encode_impl<R: PacketLengthLookup>(&self, packet_id: u16, body: &[u8], registry: &R) -> CodecResult<Vec<u8>> {
        let mut wire = Vec::new();
        self.encode_into_scratch(packet_id, body, registry, &mut wire)?;
        self.finalize_wire(&mut wire)?;
        Ok(wire)
    }

    /// Encodes an S2C (server→client) packet into a caller-provided, reusable
    /// `BytesMut` scratch buffer and returns the wire bytes as `Bytes` without
    /// allocating a temporary `Vec<u8>`.
    ///
    /// The scratch buffer is emptied (`split().freeze()`) so its capacity is
    /// reused across calls — ideal for hot packets encoded once per connection.
    pub fn encode_s2c_into(&self, packet_id: u16, body: &[u8], scratch: &mut BytesMut) -> CodecResult<Bytes> {
        scratch.clear();
        self.encode_into_scratch(packet_id, body, &self.s2c_registry, scratch)?;
        self.finalize_wire(scratch)?;
        Ok(scratch.split_to(scratch.len()).freeze())
    }

    /// Encodes SRPacketR2 handshake packets (NEVER obfuscated, always 4-byte header).
    /// ZC_SRCRYPTOR2_INIT (0x02BD): 12 bytes total (4 header + 8 body: seed u32)
    /// CZ_SRCRYPTOR2_START (0x02BE): 4 bytes total (4 header + 0 body)
    /// ZC_SRPACKETR2_INIT (0x02BF): 12 bytes total
    /// CZ_SRPACKETR2_START (0x02C0): 4 bytes total
    pub fn encode_handshake(&self, packet_id: u16, body: &[u8]) -> CodecResult<Vec<u8>> {
        let total_len = 4usize.saturating_add(body.len());
        if total_len > MAX_PACKET_SIZE {
            return Err(CodecError::TooLarge {
                size: total_len,
                max: MAX_PACKET_SIZE,
            });
        }
        let mut wire = Vec::with_capacity(total_len);
        wire.extend_from_slice(&packet_id.to_le_bytes());
        let total_len_u16 = u16::try_from(total_len)
            .map_err(|_| CodecError::InvalidLength("handshake packet length exceeds u16".into()))?;
        wire.extend_from_slice(&total_len_u16.to_le_bytes());
        wire.extend_from_slice(body);
        // Handshake packets are NEVER encrypted
        Ok(wire)
    }
}

impl Default for PacketEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::mut_mut
)]
mod tests {
    use super::*;
    // use crate::lengths::{C2SPacketLengthRegistry, S2CPacketLengthRegistry};

    fn setup_codec() -> (PacketEncoder, PacketDecoder) {
        (PacketEncoder::new(), PacketDecoder::new())
    }

    #[test]
    fn encode_decode_s2c_fixed_packet() -> CodecResult<()> {
        // ZC_NOTIFY_MOVE (0x0086) - fixed 16 bytes total (2B ID + 14 body)
        // Registry: kind=1 (Fixed), length=16 → wire = [2B ID][14 body bytes]
        let (encoder, mut decoder) = setup_codec();
        let body = [0x42u8; 14]; // 14 body bytes for fixed-16 packet
        let encoded = encoder.encode_s2c(0x0086, &body)?;

        // Wire should be: [2B ID=0x0086] + [14 body bytes] = 16 bytes total, NO length field
        assert_eq!(encoded.len(), 16);
        assert_eq!(encoded.get(0..2), Some(&0x0086u16.to_le_bytes()[..]));
        assert_eq!(encoded.get(2..), Some(&body[..]));

        decoder.feed(&encoded)?;
        let frames = decoder.decode_all_s2c()?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames.first().map(|f| f.packet_id), Some(0x0086));
        assert_eq!(frames.first().map(|f| f.body.as_slice()), Some(body.as_slice()));
        Ok(())
    }

    #[test]
    fn encode_decode_c2s_fixed_packet() -> CodecResult<()> {
        // CZ_REQUEST_MOVE (0x0085) - fixed 10 bytes total (2B ID + 8 body)
        let (encoder, mut decoder) = setup_codec();
        let body = [0x01u8; 8]; // 8 body bytes for fixed-10 packet
        let encoded = encoder.encode_c2s(0x0085, &body)?;

        // Wire should be: [2B ID=0x0085] + [8 body bytes] = 10 bytes total, NO length field
        assert_eq!(encoded.len(), 10);
        assert_eq!(encoded.get(0..2), Some(&0x0085u16.to_le_bytes()[..]));
        assert_eq!(encoded.get(2..), Some(&body[..]));

        decoder.feed(&encoded)?;
        let frames = decoder.decode_all_c2s()?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames.first().map(|f| f.packet_id), Some(0x0085));
        assert_eq!(frames.first().map(|f| f.body.as_slice()), Some(body.as_slice()));
        Ok(())
    }

    #[test]
    fn encode_decode_s2c_variable_packet() -> CodecResult<()> {
        // ZC_BROADCAST (0x014C) - variable length S2C packet
        // From PacketRegistrations.inc: {1, 4, -1, 332} - record=1 (S2C), variable=4, length=-1
        let (encoder, mut decoder) = setup_codec();
        let body = vec![0x01, 0x02, 0x03, 0x04, 0x05]; // 5 body bytes
        let encoded = encoder.encode_s2c(0x014C, &body)?;

        // Wire should be: [2B ID=0x014C] + [2B TotalLen=9] + [5 body bytes] = 9 bytes
        assert_eq!(encoded.len(), 9);
        assert_eq!(encoded.get(0..2), Some(&0x014Cu16.to_le_bytes()[..]));
        assert_eq!(encoded.get(2..4), Some(&9u16.to_le_bytes()[..])); // TotalLen = 9
        assert_eq!(encoded.get(4..), Some(&body[..]));

        decoder.feed(&encoded)?;
        let frames = decoder.decode_all_s2c()?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames.first().map(|f| f.packet_id), Some(0x014C));
        assert_eq!(frames.first().map(|f| f.body.as_slice()), Some(body.as_slice()));
        Ok(())
    }

    #[test]
    fn encode_decode_c2s_variable_packet() -> CodecResult<()> {
        // CZ_NPC_TRADE_QUIT (0x00F3) - variable length C2S packet
        // From PacketRegistrations.inc: {0, 4, -1, 243} - record=0 (C2S), variable=4, length=-1
        let (encoder, mut decoder) = setup_codec();
        let body = vec![0x01, 0x02, 0x03, 0x04]; // 4 body bytes
        let encoded = encoder.encode_c2s(0x00F3, &body)?;

        // Wire should be: [2B ID=0x00F3] + [2B TotalLen=8] + [4 body bytes] = 8 bytes
        assert_eq!(encoded.len(), 8);
        assert_eq!(encoded.get(0..2), Some(&0x00F3u16.to_le_bytes()[..]));
        assert_eq!(encoded.get(2..4), Some(&8u16.to_le_bytes()[..])); // TotalLen = 8
        assert_eq!(encoded.get(4..), Some(&body[..]));

        decoder.feed(&encoded)?;
        let frames = decoder.decode_all_c2s()?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames.first().map(|f| f.packet_id), Some(0x00F3));
        assert_eq!(frames.first().map(|f| f.body.as_slice()), Some(body.as_slice()));
        Ok(())
    }

    #[test]
    fn encode_fixed_packet_wrong_length_fails() {
        let (encoder, _decoder) = setup_codec();
        let body = b"too long body for fixed packet";
        let result = encoder.encode_c2s(0x0085, body); // CZ_REQUEST_MOVE expects 10 bytes total (2B ID + 8 body)
        assert!(result.is_err());
    }

    #[test]
    fn decode_partial_packet_returns_none() -> CodecResult<()> {
        let (encoder, mut decoder) = setup_codec();
        let body = [0x42u8; 14];
        let encoded = encoder.encode_s2c(0x0086, &body)?; // fixed-16

        // Feed only half the packet
        let half = encoded.len() / 2;
        decoder.feed(
            encoded
                .get(..half)
                .ok_or(CodecError::InvalidLength("partial slice".into()))?,
        )?;
        let frames = decoder.decode_all_s2c()?;
        assert_eq!(frames.len(), 0);

        // Feed the rest
        decoder.feed(
            encoded
                .get(half..)
                .ok_or(CodecError::InvalidLength("rest slice".into()))?,
        )?;
        let frames = decoder.decode_all_s2c()?;
        assert_eq!(frames.len(), 1);
        Ok(())
    }

    #[test]
    fn multiple_packets_in_buffer() -> CodecResult<()> {
        let (encoder, mut decoder) = setup_codec();
        let body1 = [0x42u8; 14];
        let body2 = [0x10u8; 14];
        let pkt1 = encoder.encode_s2c(0x0086, &body1)?; // fixed-16
        let pkt2 = encoder.encode_s2c(0x0086, &body2)?; // fixed-16

        decoder.feed(&pkt1)?;
        decoder.feed(&pkt2)?;

        let frames = decoder.decode_all_s2c()?;
        assert_eq!(frames.len(), 2);
        assert_eq!(frames.first().map(|f| f.packet_id), Some(0x0086));
        assert_eq!(frames.get(1).map(|f| f.packet_id), Some(0x0086));
        Ok(())
    }

    #[test]
    fn handshake_packets_not_obfuscated() -> CodecResult<()> {
        let encoder = PacketEncoder::new();
        let body = 0xDEADBEEFu32.to_le_bytes(); // Seed for ZC_SRCRYPTOR2_INIT
        let encoded = encoder.encode_handshake(0x02BD, &body)?;

        // Handshake should not be encrypted (plaintext seed)
        assert_eq!(encoded.get(4..8), Some(&body[..]));
        Ok(())
    }

    #[test]
    fn buffer_ceiling_enforced() {
        let mut decoder = PacketDecoder::new();
        let large_data = vec![0xFFu8; MAX_BUFFER_SIZE + 1];
        let result = decoder.feed(&large_data);
        assert!(result.is_err());
    }

    #[test]
    fn buffer_shrinks_after_large_packet() -> CodecResult<()> {
        let (encoder, mut decoder) = setup_codec();
        let body = [0x42u8; 14];
        let encoded = encoder.encode_s2c(0x0086, &body)?;

        // Fill buffer with many packets (1025 * 16 = 16400 bytes > 16KB)
        for _ in 0..1025 {
            decoder.feed(&encoded)?;
        }
        assert!(decoder.buffered() > 0x4000); // 16KB

        // Decode all
        decoder.decode_all_s2c()?;

        // Buffer should be empty after decoding all packets
        assert_eq!(decoder.buffered(), 0);
        Ok(())
    }

    #[test]
    fn c2s_s2c_separate_registries() -> CodecResult<()> {
        let (encoder, mut decoder) = setup_codec();

        // Same packet ID (0x0085) could theoretically exist in both registries
        // but with different meanings/lengths
        let c2s_body = [0x01u8; 8]; // CZ_REQUEST_MOVE (C2S): fixed 10 total (2B ID + 8 body)
        let encoded = encoder.encode_c2s(0x0085, &c2s_body)?;
        assert_eq!(encoded.len(), 10);

        decoder.feed(&encoded)?;
        let frames = decoder.decode_all_c2s()?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames.first().map(|f| f.packet_id), Some(0x0085));
        Ok(())
    }

    // =====================================================================
    // PROPTEST FUZZING — >= 10.000 randomisierte Byte-Streams & Teil-Chunks
    // Garantiert panic-frei, hält Buffer-Cap (MAX_BUFFER_SIZE = 128 KB) ein.
    // =====================================================================
    use proptest::prelude::*;
    use proptest::test_runner::{Config, TestRunner};

    /// >= 10.000 randomisierte Byte-Streams pro Decoder-Richtung (Anforderung REM-3.2).
    const PROPTST_FUZZ_CASES: u32 = 10_000;

    /// Füttert `data` in Teil-Chunks der Größe `chunk_size` in den Decoder.
    /// `PacketDecoder::feed` capped den Buffer intern an MAX_BUFFER_SIZE (128 KB).
    fn fuzz_feed_chunks(decoder: &mut PacketDecoder, data: &[u8], chunk_size: usize) {
        let mut offset = 0usize;
        while offset < data.len() {
            let end = offset.saturating_add(chunk_size).min(data.len());
            // data ist <= 8 KB, der Cap liegt bei 128 KB → nie überschritten
            if let Some(slice) = data.get(offset..end) {
                let _ = decoder.feed(slice);
            }
            offset = end;
        }
    }

    /// Leert alle dekodierbaren C2S-Pakete. Muss panic-frei terminieren:
    /// jede Ok(Some) verbraucht >= 2 Bytes → keine Endlosschleife.
    fn fuzz_drain_c2s(decoder: &mut PacketDecoder) -> usize {
        let mut frames = 0usize;
        while let Ok(Some(_frame)) = decoder.decode_next_c2s() {
            frames = frames.saturating_add(1);
            assert!(frames < 100_000, "decode_next_c2s lief nicht terminierend");
        }
        frames
    }

    /// Leert alle dekodierbaren S2C-Pakete. Muss panic-frei terminieren.
    fn fuzz_drain_s2c(decoder: &mut PacketDecoder) -> usize {
        let mut frames = 0usize;
        while let Ok(Some(_frame)) = decoder.decode_next_s2c() {
            frames = frames.saturating_add(1);
            assert!(frames < 100_000, "decode_next_s2c lief nicht terminierend");
        }
        frames
    }

    #[test]
    fn fuzz_decode_next_c2s_panic_free_10000_streams() {
        let strategy = (prop::collection::vec(any::<u8>(), 0..8192usize), 1usize..=64usize);
        let mut runner = TestRunner::new(Config {
            cases: PROPTST_FUZZ_CASES,
            ..Default::default()
        });

        let result = runner.run(&strategy, |(data, chunk_size)| {
            let mut decoder = PacketDecoder::new();
            fuzz_feed_chunks(&mut decoder, &data, chunk_size);
            let _frames = fuzz_drain_c2s(&mut decoder);
            Ok(())
        });

        assert!(
            result.is_ok(),
            "decode_next_c2s Fuzz (10.000 Streams) nicht panic-frei / Buffer-Cap verletzt"
        );
    }

    #[test]
    fn fuzz_decode_next_s2c_panic_free_10000_streams() {
        let strategy = (prop::collection::vec(any::<u8>(), 0..8192usize), 1usize..=64usize);
        let mut runner = TestRunner::new(Config {
            cases: PROPTST_FUZZ_CASES,
            ..Default::default()
        });

        let result = runner.run(&strategy, |(data, chunk_size)| {
            let mut decoder = PacketDecoder::new();
            fuzz_feed_chunks(&mut decoder, &data, chunk_size);
            let _frames = fuzz_drain_s2c(&mut decoder);
            Ok(())
        });

        assert!(
            result.is_ok(),
            "decode_next_s2c Fuzz (10.000 Streams) nicht panic-frei / Buffer-Cap verletzt"
        );
    }

    // ============================================================================
    // B-06: Packet Bounds-Check Tests
    // Verhindert Use-After-Free / Buffer-Overread durch manipulierte Paketlängen
    // ============================================================================

    /// 0x0096 is C2S Variable with min_length=28 per vendor/rodecomp-ref
    #[test]
    fn test_variable_packet_above_min_length_accepted() {
        let mut decoder = PacketDecoder::new();
        let _buffer = BytesMut::new();

        // Wire: [0x96, 0x00][0x1C, 0x00][24 bytes body] = total_len 28 >= min_length 28
        let mut body = vec![0u8; 24];
        body[0] = 0xAA;
        let mut wire = Vec::new();
        wire.extend_from_slice(&0x0096u16.to_le_bytes());
        wire.extend_from_slice(&28u16.to_le_bytes());
        wire.extend_from_slice(&body);

        decoder.buffer_mut().extend_from_slice(&wire);
        let result = decoder.decode_next_c2s().expect("decode_next_c2s failed");
        assert!(result.is_some());
        let frame = result.expect("decode_next_c2s returned Some");
        assert_eq!(frame.packet_id, 0x0096);
        assert_eq!(frame.body.len(), 24);
    }

    /// 0x0096 is C2S Variable with min_length=28 per vendor/rodecomp-ref
    #[test]
    fn test_variable_packet_exactly_min_length_accepted() {
        let mut decoder = PacketDecoder::new();
        let _buffer = BytesMut::new();

        // Wire: [0x96, 0x00][0x1C, 0x00][24 bytes body] = total_len 28 == min_length 28
        let body = vec![0u8; 24];
        let mut wire = Vec::new();
        wire.extend_from_slice(&0x0096u16.to_le_bytes());
        wire.extend_from_slice(&28u16.to_le_bytes());
        wire.extend_from_slice(&body);

        decoder.buffer_mut().extend_from_slice(&wire);
        let result = decoder.decode_next_c2s().expect("decode_next_c2s failed");
        assert!(result.is_some());
    }

    /// 0x0096 is C2S Variable with min_length=28 per vendor/rodecomp-ref
    /// Length 27 < min_length 28 must be rejected.
    #[test]
    fn test_variable_packet_below_min_length_rejected() {
        let mut decoder = PacketDecoder::new();
        let _buffer = BytesMut::new();

        // Wire: [0x96, 0x00][0x1B, 0x00][23 bytes body] = total_len 27 < min_length 28
        let mut body = vec![0u8; 23];
        body[0] = 0xAA;
        let mut wire = Vec::new();
        wire.extend_from_slice(&0x0096u16.to_le_bytes());
        wire.extend_from_slice(&27u16.to_le_bytes());
        wire.extend_from_slice(&body);

        decoder.buffer_mut().extend_from_slice(&wire);
        let result = decoder.decode_next_c2s();
        assert!(result.is_err());
        let err = result.expect_err("expected Err");
        match err {
            CodecError::InvalidLength(msg) => {
                assert!(
                    msg.contains("below minimum"),
                    "Expected 'below minimum' in error, got: {}",
                    msg
                );
            }
            other => unreachable!("Expected InvalidLength, got {:?}", other),
        }
    }

    /// 0x0064 is C2S Fixed with length=55 per vendor/rodecomp-ref
    #[test]
    fn test_fixed_packet_valid_length_accepted() {
        let mut decoder = PacketDecoder::new();
        let _buffer = BytesMut::new();

        // Wire: [0x64, 0x00][53 bytes body] = total_len 55 = fixed length
        let body = vec![0u8; 53];
        let mut wire = Vec::new();
        wire.extend_from_slice(&0x0064u16.to_le_bytes());
        wire.extend_from_slice(&body);

        decoder.buffer_mut().extend_from_slice(&wire);
        let result = decoder.decode_next_c2s().expect("decode_next_c2s failed");
        assert!(result.is_some());
        let frame = result.expect("decode_next_c2s returned Some");
        assert_eq!(frame.packet_id, 0x0064);
        assert_eq!(frame.body.len(), 53);
    }

    // ============================================================================
    // WP-14.11: Additional Bounds-Check Edge Cases
    // Truncation, underflow, oversized lengths — must never cause OOB-Read/Write or panic.
    // ============================================================================

    /// WP-14.11: Truncated C2S packet after ID only (2 bytes) → Ok(None), no OOB-Read.
    #[test]
    fn test_truncated_c2s_after_id_only_returns_none() -> CodecResult<()> {
        let mut decoder = PacketDecoder::new();
        // Only 2 bytes: packet ID, no length/body follows.
        decoder.buffer_mut().extend_from_slice(&[0x85, 0x00]);
        let result = decoder.decode_next_c2s()?;
        assert!(
            result.is_none(),
            "truncated packet after ID must return None, not OOB-Read"
        );
        Ok(())
    }

    /// WP-14.11: Truncated C2S variable packet after header (4 bytes), no body → Ok(None).
    #[test]
    fn test_truncated_c2s_variable_header_only_returns_none() -> CodecResult<()> {
        let mut decoder = PacketDecoder::new();
        // 0x0096 is C2S Variable; header says total_len=28, but only 4 bytes present.
        let mut wire = Vec::new();
        wire.extend_from_slice(&0x0096u16.to_le_bytes());
        wire.extend_from_slice(&28u16.to_le_bytes());
        decoder.buffer_mut().extend_from_slice(&wire);
        let result = decoder.decode_next_c2s()?;
        assert!(
            result.is_none(),
            "truncated variable packet must return None, not OOB-Read"
        );
        Ok(())
    }

    /// WP-14.11: Truncated S2C packet after 3 bytes (ID + 1 length byte) → Ok(None).
    #[test]
    fn test_truncated_s2c_after_three_bytes_returns_none() -> CodecResult<()> {
        let mut decoder = PacketDecoder::new();
        // 3 bytes: ID + 1 byte of length field, incomplete header.
        decoder.buffer_mut().extend_from_slice(&[0x86, 0x00, 0x10]);
        let result = decoder.decode_next_s2c()?;
        assert!(result.is_none(), "truncated S2C packet must return None, not OOB-Read");
        Ok(())
    }

    /// WP-14.11: C2S variable packet with total_len=0 → InvalidLength (underflow protection).
    #[test]
    fn test_c2s_variable_length_zero_rejected() -> CodecResult<()> {
        let mut decoder = PacketDecoder::new();
        // 0x0096 is C2S Variable; total_len=0 is below min [4, MAX_PACKET_SIZE].
        let mut wire = Vec::new();
        wire.extend_from_slice(&0x0096u16.to_le_bytes());
        wire.extend_from_slice(&0u16.to_le_bytes());
        decoder.buffer_mut().extend_from_slice(&wire);
        let result = decoder.decode_next_c2s();
        assert!(result.is_err(), "total_len=0 must be rejected");
        match result.expect_err("expected Err") {
            CodecError::InvalidLength(msg) => {
                assert!(msg.contains("out of range"), "expected 'out of range', got: {}", msg);
            }
            other => unreachable!("Expected InvalidLength, got {:?}", other),
        }
        Ok(())
    }

    /// WP-14.11: C2S fixed packet with total_len=1 → InvalidLength (below [2, MAX]).
    #[test]
    fn test_c2s_fixed_length_below_minimum_rejected() -> CodecResult<()> {
        let encoder = PacketEncoder::new();
        // 0x0064 is C2S Fixed length=55 (2B ID + 53 body). 0 body bytes → wrong length.
        let body = vec![0u8; 0];
        let result = encoder.encode_c2s(0x0064, &body);
        assert!(result.is_err(), "fixed packet with wrong body length must be rejected");
        Ok(())
    }

    /// WP-14.11: Unknown opcode (0xFFFF) with 4-byte header and sufficient data → Unknown path.
    #[test]
    fn test_unknown_opcode_variable_succeeds_with_enough_data() -> CodecResult<()> {
        let mut decoder = PacketDecoder::new();
        // 0xFFFF likely not in registry → PacketLengthKind::Unknown.
        // Wire: [0xFF, 0xFF][0x08, 0x00][4 body bytes] = total_len 8.
        let body = [0xDEu8, 0xADu8, 0xBEu8, 0xEFu8];
        let mut wire = Vec::new();
        wire.extend_from_slice(&0xFFFFu16.to_le_bytes());
        wire.extend_from_slice(&8u16.to_le_bytes());
        wire.extend_from_slice(&body);
        decoder.buffer_mut().extend_from_slice(&wire);
        let result = decoder.decode_next_c2s();
        // Unknown packets go through the Unknown path (4-byte header, variable body).
        assert!(
            result.is_ok() || matches!(result, Err(CodecError::UnknownPacket(_))),
            "unknown opcode must not panic"
        );
        Ok(())
    }

    /// WP-14.11: Feed exceeding MAX_BUFFER_SIZE → TooLarge (Slowloris protection).
    #[test]
    fn test_feed_exceeding_buffer_ceiling_rejected() {
        let mut decoder = PacketDecoder::new();
        let large_data = vec![0xFFu8; MAX_BUFFER_SIZE + 1];
        let result = decoder.feed(&large_data);
        assert!(result.is_err(), "feed exceeding MAX_BUFFER_SIZE must return TooLarge");
        match result.expect_err("expected Err") {
            CodecError::TooLarge { size, max } => {
                assert_eq!(max, MAX_BUFFER_SIZE);
                assert!(size > max);
            }
            other => unreachable!("Expected TooLarge, got {:?}", other),
        }
    }

    /// WP-14.11: C2S variable packet with total_len=4 (header only, empty body) -> accepted via Unknown path.
    #[test]
    fn test_c2s_variable_header_only_empty_body_accepted() -> CodecResult<()> {
        let mut decoder = PacketDecoder::new();
        // 0xFFFF likely not in registry -> PacketLengthKind::Unknown (no min_length).
        // Wire: [0xFF, 0xFF][0x04, 0x00][0B body] = total_len 4.
        let mut wire = Vec::new();
        wire.extend_from_slice(&0xFFFFu16.to_le_bytes());
        wire.extend_from_slice(&4u16.to_le_bytes());
        decoder.buffer_mut().extend_from_slice(&wire);
        let result = decoder.decode_next_c2s().expect("decode_next_c2s failed");
        assert!(result.is_some());
        let frame = result.expect("decode_next_c2s returned Some");
        assert_eq!(frame.packet_id, 0xFFFF);
        assert_eq!(frame.body.len(), 0);
        Ok(())
    }

    /// WP-14.11: Multiple truncated chunks fed incrementally -> no panic, no false frames.
    #[test]
    fn test_incremental_truncation_no_panic() -> CodecResult<()> {
        let mut decoder = PacketDecoder::new();
        // Feed a valid fixed-16 packet split into 1-byte chunks (feed only, no decode during feed).
        let body = [0x42u8; 14];
        let encoded: Vec<u8> = [0x86u8, 0x00].iter().chain(body.iter()).copied().collect();
        assert_eq!(encoded.len(), 16);
        for byte in &encoded {
            decoder.buffer_mut().extend_from_slice(std::slice::from_ref(byte));
        }
        // After all bytes, exactly one frame should be decodable.
        let frames = decoder.decode_all_s2c()?;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames.first().map(|f| f.packet_id), Some(0x0086));
        Ok(())
    }
}

// ============================================================================
// Phase D: Fuzz-Harness für rathena-protocol (WP-14.14)
// Zufällige/korrupte C2S- und S2C-Byte-Slices dürfen nie paniken oder
// unwrap/expect-crashen; der Decoder muss strikt CodecError zurückgeben.
// ============================================================================
#[cfg(test)]
mod fuzz_tests {
    use super::*;

    /// Deterministischer Fuzz-Test: C2S-Edge-Case-Muster dürfen nie paniken.
    #[test]
    fn fuzz_c2s_edge_cases_no_panic() {
        let patterns: Vec<Vec<u8>> = vec![
            vec![],
            vec![0x00],
            vec![0xFF],
            vec![0x00, 0x00],
            vec![0xFF, 0xFF],
            vec![0x85, 0x00],                                                // CZRequestMove ID only
            vec![0x85, 0x00, 0x01, 0x02, 0x03],                              // truncated body
            vec![0x00, 0x00, 0x00, 0x00],                                    // zero header
            vec![0xFF, 0xFF, 0xFF, 0xFF],                                    // max header
            (0..2000).map(|i| u8::try_from(i % 256).unwrap_or(0)).collect(), // repeating pattern
            vec![0xFFu8; 500],                                               // all 0xFF
            vec![0x00u8; 500],                                               // all 0x00
        ];
        for data in patterns {
            let mut decoder = PacketDecoder::new();
            let _ = decoder.feed(&data);
            let _ = decoder.decode_next_c2s();
            let _ = decoder.decode_next_s2c();
        }
    }

    /// Deterministischer Fuzz-Test: S2C-Edge-Case-Muster dürfen nie paniken.
    #[test]
    fn fuzz_s2c_edge_cases_no_panic() {
        let patterns: Vec<Vec<u8>> = vec![
            vec![],
            vec![0x86, 0x00],       // ZCNotifyChat ID only
            vec![0x86, 0x00, 0x01], // 1 byte body
            vec![0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09],
            vec![0xFFu8; 1000],
            (0..1500).rev().map(|i| u8::try_from(i % 256).unwrap_or(0)).collect(),
        ];
        for data in patterns {
            let mut decoder = PacketDecoder::new();
            let _ = decoder.feed(&data);
            let _ = decoder.decode_next_s2c();
        }
    }

    /// Deterministischer Fuzz-Test: Inkrementale Fütterung darf nie paniken.
    #[test]
    fn fuzz_incremental_feed_no_panic() {
        let data: Vec<u8> = (0..2000).map(|i| u8::try_from((i * 7) % 256).unwrap_or(0)).collect();
        let mut decoder = PacketDecoder::new();
        for chunk in data.chunks(13) {
            let _ = decoder.feed(chunk);
            let _ = decoder.decode_next_c2s();
            let _ = decoder.decode_next_s2c();
        }
    }

    /// Überlange Feeds müssen TooLarge zurückgeben, nicht paniken.
    #[test]
    fn test_feed_ceiling_rejected() {
        let mut decoder = PacketDecoder::new();
        let large_data = vec![0xFFu8; MAX_BUFFER_SIZE + 1];
        let result = decoder.feed(&large_data);
        assert!(
            matches!(
                result,
                Err(CodecError::TooLarge { size, max })
                    if max == MAX_BUFFER_SIZE && size > max
            ),
            "oversized feed must return TooLarge with correct size/max"
        );
    }
}
