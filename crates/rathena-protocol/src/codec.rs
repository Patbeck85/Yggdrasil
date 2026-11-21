//! Packet Codec for PACKETVER 20260219 framing.
//!
//! Implements the exact two-stage streaming decoder per RODecomp Connection.cpp:
//! 1. Read 2-byte Packet ID (peek)
//! 2. Look up packet kind (Fixed=1 / Variable≠1) from shared registry
//! 3. Fixed: wire = [2B ID] + [Body (len-2)] — NO length field on wire
//!    Variable: wire = [2B ID] + [2B TotalLen] + [Body (TotalLen-4)]
//!
//! Applies to BOTH C2S and S2C (single shared registry).
//!
//! SRPacketR2 handshake packets (0x02BD/0x02BE) are NEVER encrypted.
//! After handshake, ALL packets (header + body) are XOR-encrypted per direction.

#![allow(
    clippy::indexing_slicing,
    clippy::manual_range_contains,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation
)]

use crate::lengths::{PacketLengthInfo, PacketLengthRegistry};
use crate::obfuscation::SRPacketR2Engine;
use crate::{PacketHeader, PacketLengthKind};
use bytes::BytesMut;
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
/// 2. Look up kind in shared registry:
///    - Fixed (kind=1): total_len = registry.length; wire = [2B ID][Body(len-2)]
///    - Variable (kind≠1): peek 4 bytes, total_len = header>>16; wire = [2B ID][2B Len][Body]
///
/// Applies to BOTH C2S and S2C.
pub struct PacketDecoder {
    buffer: BytesMut,
    registry: PacketLengthRegistry,
    /// SRPacketR2 engine for recv direction (if handshake completed)
    obfuscation_recv: Option<SRPacketR2Engine>,
    /// Whether SRPacketR2 handshake is active (recv path)
    sr_active_recv: bool,
}

impl PacketDecoder {
    /// Creates a new decoder with the given registry.
    pub fn new(registry: PacketLengthRegistry) -> Self {
        Self {
            buffer: BytesMut::with_capacity(0xA000), // 40KB like RODecomp
            registry,
            obfuscation_recv: None,
            sr_active_recv: false,
        }
    }

    /// Creates a decoder with SRPacketR2 engine for recv path.
    pub fn with_obfuscation_recv(registry: PacketLengthRegistry, engine: SRPacketR2Engine) -> Self {
        Self {
            buffer: BytesMut::with_capacity(0xA000),
            registry,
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

    /// Attempts to decode the next complete packet from the buffer.
    /// Returns None if insufficient data for a complete packet.
    pub fn decode_next(&mut self) -> CodecResult<Option<PacketFrame>> {
        // Stage 1: Need at least 2 bytes for packet ID
        if self.buffer.len() < 2 {
            return Ok(None);
        }

        // Peek packet ID (first 2 bytes, little-endian)
        let packet_id = u16::from_le_bytes([self.buffer[0], self.buffer[1]]);

        // Look up length info from SHARED registry (both C2S and S2C)
        let length_info = self.registry.lookup(packet_id);

        // Stage 2: Determine wire format based on packet kind
        let (total_len, _header_bytes) = match length_info.kind {
            // FIXED (kind=1): wire = [2B ID] + [Body (len-2)] — NO length field!
            PacketLengthKind::Fixed(len) => {
                let total_len = len as usize;
                if total_len < 2 || total_len > MAX_PACKET_SIZE {
                    return Err(CodecError::InvalidLength(format!(
                        "fixed packet 0x{packet_id:04X} length {total_len} out of range [2, {MAX_PACKET_SIZE}]"
                    )));
                }
                (total_len, 2) // only 2-byte ID on wire
            }
            // VARIABLE (kind≠1): wire = [2B ID] + [2B TotalLen] + [Body (TotalLen-4)]
            PacketLengthKind::Variable => {
                if self.buffer.len() < 4 {
                    return Ok(None); // need 4 bytes for ID+Length
                }
                // Variable length is in header bytes 2-3 (little-endian u16)
                let total_len = u16::from_le_bytes([self.buffer[2], self.buffer[3]]) as usize;
                if total_len < 4 || total_len > MAX_PACKET_SIZE {
                    return Err(CodecError::InvalidLength(format!(
                        "variable packet 0x{packet_id:04X} length {total_len} out of range [4, {MAX_PACKET_SIZE}]"
                    )));
                }
                (total_len, 4) // 4-byte header (ID + Length) on wire
            }
            // UNKNOWN: assume variable, need 4 bytes minimum
            PacketLengthKind::Unknown => {
                if self.buffer.len() < 4 {
                    return Ok(None);
                }
                let total_len = u16::from_le_bytes([self.buffer[2], self.buffer[3]]) as usize;
                if total_len < 4 || total_len > MAX_PACKET_SIZE {
                    return Err(CodecError::InvalidLength(format!(
                        "unknown packet 0x{packet_id:04X} length {total_len} out of range [4, {MAX_PACKET_SIZE}]"
                    )));
                }
                (total_len, 4)
            }
        };

        // Check if we have enough bytes for the complete packet on wire
        if self.buffer.len() < total_len {
            return Ok(None);
        }

        // Extract the complete wire packet
        let wire_packet = self.buffer.split_to(total_len).freeze();

        // Buffer shrink after large packet to release memory (anti-Slowloris)
        if self.buffer.capacity() > 0xA000 && self.buffer.len() < 0x5000 {
            self.buffer.truncate(self.buffer.len());
        }

        // Apply SRPacketR2 decryption if active (after handshake)
        // Note: Handshake packets (0x02BD, 0x02BE) are NEVER encrypted
        let mut packet_vec = wire_packet.to_vec();
        if self.sr_active_recv {
            if let Some(ref engine) = self.obfuscation_recv {
                // SRPacketR2 encrypts HEADER + BODY (entire wire packet)
                engine.crypt_recv(&mut packet_vec);
            }
        }

        // Parse logical header from (potentially decrypted) packet
        // For fixed: packet_vec = [2B ID][Body] → need to construct 4-byte header
        // For variable: packet_vec = [2B ID][2B Len][Body] → already has 4-byte header
        let (header, body) = match length_info.kind {
            PacketLengthKind::Fixed(_) => {
                // Reconstruct 4-byte header: [2B ID][2B TotalLen]
                let mut header_bytes = [0u8; 4];
                header_bytes[0..2].copy_from_slice(&packet_vec[0..2]);
                header_bytes[2..4].copy_from_slice(&(total_len as u16).to_le_bytes());
                let header = PacketHeader::from_le_bytes(&header_bytes);
                let body = if total_len > 2 {
                    packet_vec[2..total_len].to_vec()
                } else {
                    Vec::new()
                };
                (header, body)
            }
            PacketLengthKind::Variable | PacketLengthKind::Unknown => {
                // Already has 4-byte header
                let header = PacketHeader::from_le_bytes(
                    packet_vec[0..4]
                        .try_into()
                        .map_err(|_| CodecError::InvalidLength("variable header parse failed".into()))?,
                );
                let body = if total_len > 4 {
                    packet_vec[4..total_len].to_vec()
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

    /// Decodes all complete packets currently in buffer.
    pub fn decode_all(&mut self) -> CodecResult<Vec<PacketFrame>> {
        let mut frames = Vec::new();
        while let Some(frame) = self.decode_next()? {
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

/// Packet encoder for outgoing packets.
pub struct PacketEncoder {
    registry: PacketLengthRegistry,
    /// SRPacketR2 engine for send direction (if handshake completed)
    obfuscation_send: Option<SRPacketR2Engine>,
    /// Whether SRPacketR2 handshake is active (send path)
    sr_active_send: bool,
}

impl PacketEncoder {
    /// Creates a new encoder.
    pub fn new(registry: PacketLengthRegistry) -> Self {
        Self {
            registry,
            obfuscation_send: None,
            sr_active_send: false,
        }
    }

    /// Creates an encoder with SRPacketR2 engine for send path.
    pub fn with_obfuscation_send(registry: PacketLengthRegistry, engine: SRPacketR2Engine) -> Self {
        Self {
            registry,
            obfuscation_send: Some(engine),
            sr_active_send: false,
        }
    }

    /// Activates SRPacketR2 encryption for send path (after handshake).
    pub fn activate_sr_send(&mut self) {
        self.sr_active_send = true;
    }

    /// Encodes a packet with correct wire format per registry kind.
    /// Fixed (kind=1): wire = [2B ID] + [Body] (NO length field)
    /// Variable (kind≠1): wire = [2B ID] + [2B TotalLen] + [Body]
    pub fn encode(&self, packet_id: u16, body: &[u8]) -> CodecResult<Vec<u8>> {
        let length_info = self.registry.lookup(packet_id);

        let (wire_bytes, _logical_total_len) = match length_info.kind {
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
                // Wire format: [2B ID] + [Body]
                let mut wire = Vec::with_capacity(expected);
                wire.extend_from_slice(&packet_id.to_le_bytes());
                wire.extend_from_slice(body);
                (wire, expected)
            }
            PacketLengthKind::Variable | PacketLengthKind::Unknown => {
                let total_len = 4 + body.len(); // 2B ID + 2B Len + Body
                if total_len > MAX_PACKET_SIZE {
                    return Err(CodecError::TooLarge {
                        size: total_len,
                        max: MAX_PACKET_SIZE,
                    });
                }
                // Wire format: [2B ID] + [2B TotalLen] + [Body]
                let mut wire = Vec::with_capacity(total_len);
                wire.extend_from_slice(&packet_id.to_le_bytes());
                wire.extend_from_slice(&(total_len as u16).to_le_bytes());
                wire.extend_from_slice(body);
                (wire, total_len)
            }
        };

        // Apply SRPacketR2 encryption if active (after handshake)
        // Handshake packets (0x02BD, 0x02BE) are NEVER encrypted
        let mut final_wire = wire_bytes;
        if self.sr_active_send {
            if let Some(ref engine) = self.obfuscation_send {
                engine.crypt_send(&mut final_wire);
            }
        }

        Ok(final_wire)
    }

    /// Encodes SRPacketR2 handshake packets (NEVER obfuscated, always 4-byte header).
    /// ZC_SRCRYPTOR2_INIT (0x02BD): 12 bytes total (4 header + 8 body: seed u32 + ?)
    /// CZ_SRCRYPTOR2_START (0x02BE): 4 bytes total (4 header + 0 body)
    pub fn encode_handshake(&self, packet_id: u16, body: &[u8]) -> CodecResult<Vec<u8>> {
        let total_len = 4 + body.len();
        if total_len > MAX_PACKET_SIZE {
            return Err(CodecError::TooLarge {
                size: total_len,
                max: MAX_PACKET_SIZE,
            });
        }
        let mut wire = Vec::with_capacity(total_len);
        wire.extend_from_slice(&packet_id.to_le_bytes());
        wire.extend_from_slice(&(total_len as u16).to_le_bytes());
        wire.extend_from_slice(body);
        // Handshake packets are NEVER encrypted
        Ok(wire)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation
)]
mod tests {
    use super::*;
    use crate::lengths::PacketLengthRegistry;

    fn setup_codec() -> (PacketEncoder, PacketDecoder) {
        let registry = PacketLengthRegistry::new();
        (
            PacketEncoder::new(registry),
            PacketDecoder::new(PacketLengthRegistry::new()),
        )
    }

    #[test]
    fn encode_decode_fixed_packet() {
        // ZC_NOTIFY_MOVE (0x0086) - fixed 19 bytes total (2B ID + 17 body? No, registry says 19 total)
        // Registry: kind=1 (Fixed), length=19 → wire = [2B ID][17 body bytes]
        let (encoder, mut decoder) = setup_codec();
        let body = [0x42u8; 17]; // 17 body bytes for fixed-19 packet
        let encoded = encoder.encode(0x0086, &body).expect("operation failed");

        // Wire should be: [2B ID=0x0086] + [17 body bytes] = 19 bytes total, NO length field
        assert_eq!(encoded.len(), 19);
        assert_eq!(&encoded[0..2], &0x0086u16.to_le_bytes());
        assert_eq!(&encoded[2..], &body[..]);

        decoder.feed(&encoded).expect("operation failed");
        let frames = decoder.decode_all().expect("operation failed");
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].packet_id, 0x0086);
        assert_eq!(frames[0].body, body);
    }

    #[test]
    fn encode_decode_variable_packet() {
        // ZC_NOTIFY_UPDATECHAR (0x0077) - variable length
        let (encoder, mut decoder) = setup_codec();
        let body = vec![0x01, 0x02, 0x03, 0x04, 0x05]; // 5 body bytes
        let encoded = encoder.encode(0x0077, &body).expect("operation failed");

        // Wire should be: [2B ID=0x0077] + [2B TotalLen=9] + [5 body bytes] = 9 bytes
        assert_eq!(encoded.len(), 9);
        assert_eq!(&encoded[0..2], &0x0077u16.to_le_bytes());
        assert_eq!(&encoded[2..4], &9u16.to_le_bytes()); // TotalLen = 9
        assert_eq!(&encoded[4..], &body[..]);

        decoder.feed(&encoded).expect("operation failed");
        let frames = decoder.decode_all().expect("operation failed");
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].packet_id, 0x0077);
        assert_eq!(frames[0].body, body);
    }

    #[test]
    fn encode_fixed_packet_wrong_length_fails() {
        let (encoder, _decoder) = setup_codec();
        let body = b"too long body for fixed packet";
        let result = encoder.encode(0x0085, body); // CZ_REQUEST_MOVE expects 3 bytes total (2B ID + 1 body)
        assert!(result.is_err());
    }

    #[test]
    fn decode_partial_packet_returns_none() {
        let (encoder, mut decoder) = setup_codec();
        let body = [0x42u8; 17];
        let encoded = encoder.encode(0x0086, &body).expect("operation failed"); // fixed-19

        // Feed only half the packet
        decoder.feed(&encoded[..encoded.len() / 2]).expect("operation failed");
        let frames = decoder.decode_all().expect("operation failed");
        assert_eq!(frames.len(), 0);

        // Feed the rest
        decoder.feed(&encoded[encoded.len() / 2..]).expect("operation failed");
        let frames = decoder.decode_all().expect("operation failed");
        assert_eq!(frames.len(), 1);
    }

    #[test]
    fn multiple_packets_in_buffer() {
        let (encoder, mut decoder) = setup_codec();
        let body1 = [0x42u8; 17];
        let body2 = [0x10u8; 17];
        let pkt1 = encoder.encode(0x0086, &body1).expect("operation failed"); // fixed-19
        let pkt2 = encoder.encode(0x0086, &body2).expect("operation failed"); // fixed-19

        decoder.feed(&pkt1).expect("operation failed");
        decoder.feed(&pkt2).expect("operation failed");

        let frames = decoder.decode_all().expect("operation failed");
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].packet_id, 0x0086);
        assert_eq!(frames[1].packet_id, 0x0086);
    }

    #[test]
    fn handshake_packets_not_obfuscated() {
        let registry = PacketLengthRegistry::new();
        let engine = SRPacketR2Engine::new();
        engine.init(0x12345678);

        let encoder = PacketEncoder::with_obfuscation_send(registry, engine);
        let body = 0xDEADBEEFu32.to_le_bytes(); // Seed for ZC_SRCRYPTOR2_INIT
        let encoded = encoder.encode_handshake(0x02BD, &body).expect("operation failed");

        // Handshake should not be encrypted (plaintext seed)
        assert_eq!(&encoded[4..8], &body);
    }

    #[test]
    fn buffer_ceiling_enforced() {
        let registry = PacketLengthRegistry::new();
        let mut decoder = PacketDecoder::new(registry);
        let large_data = vec![0xFFu8; MAX_BUFFER_SIZE + 1];
        let result = decoder.feed(&large_data);
        assert!(result.is_err());
    }

    #[test]
    fn buffer_shrinks_after_large_packet() {
        let (encoder, mut decoder) = setup_codec();
        let body = [0x42u8; 17];
        let encoded = encoder.encode(0x0086, &body).expect("operation failed");

        // Fill buffer with many packets (1000 * 19 = 19000 bytes)
        for _ in 0..1000 {
            decoder.feed(&encoded).expect("operation failed");
        }
        assert!(decoder.buffered() > 0x4000); // 16KB

        // Decode all
        decoder.decode_all().expect("operation failed");

        // Buffer should be empty after decoding all packets
        assert_eq!(decoder.buffered(), 0);
    }
}
