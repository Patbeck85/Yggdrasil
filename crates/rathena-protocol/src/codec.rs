//! Packet Codec for PACKETVER 20260219 framing.
//!
//! Handles encoding/decoding of packets with variable/fixed length handling
//! per the RODecomp Connection.cpp logic.
//!
//! # Clippy Allowances
//!
//! - `indexing_slicing`: Buffer access after explicit length validation is safe.
//! - `manual_range_contains`: Explicit comparison is clearer for packet size bounds.
//! - `arithmetic_side_effects`: Packet sizes are bounded by MAX_PACKET_SIZE (64KB).
//! - `cast_possible_truncation`: Packet lengths fit in u16 by protocol definition.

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
/// Handles both fixed and variable length packets per RODecomp logic:
/// - Fixed length: length from registry, read exactly that many bytes
/// - Variable length: read 4-byte header, extract length from bytes 2-3, read remaining
pub struct PacketDecoder {
    buffer: BytesMut,
    registry: PacketLengthRegistry,
    obfuscation: Option<SRPacketR2Engine>,
}

impl PacketDecoder {
    /// Creates a new decoder with the given registry.
    pub fn new(registry: PacketLengthRegistry) -> Self {
        Self {
            buffer: BytesMut::with_capacity(0xA000), // 40KB like RODecomp
            registry,
            obfuscation: None,
        }
    }

    /// Creates a decoder with obfuscation engine.
    pub fn with_obfuscation(registry: PacketLengthRegistry, engine: SRPacketR2Engine) -> Self {
        Self {
            buffer: BytesMut::with_capacity(0xA000),
            registry,
            obfuscation: Some(engine),
        }
    }

    /// Returns a reference to the internal buffer for writing incoming data.
    pub fn buffer_mut(&mut self) -> &mut BytesMut {
        &mut self.buffer
    }

    /// Feeds raw bytes into the decoder.
    pub fn feed(&mut self, data: &[u8]) {
        self.buffer.extend_from_slice(data);
    }

    /// Attempts to decode the next complete packet from the buffer.
    /// Returns None if insufficient data for a complete packet.
    pub fn decode_next(&mut self) -> CodecResult<Option<PacketFrame>> {
        // Need at least 2 bytes for packet ID
        if self.buffer.len() < 2 {
            return Ok(None);
        }

        // Peek packet ID (first 2 bytes, little-endian)
        let packet_id = u16::from_le_bytes([self.buffer[0], self.buffer[1]]);

        // Look up length info
        let length_info = self.registry.lookup(packet_id);

        // Determine required bytes based on length kind
        let required = match length_info.kind {
            PacketLengthKind::Fixed(len) => len as usize,
            PacketLengthKind::Variable => {
                // Need 4 bytes for header (ID + length)
                if self.buffer.len() < 4 {
                    return Ok(None);
                }
                // Variable length is in header bytes 2-3 (little-endian)
                let total_len = u16::from_le_bytes([self.buffer[2], self.buffer[3]]) as usize;
                if total_len < 4 || total_len > MAX_PACKET_SIZE {
                    return Err(CodecError::InvalidLength(format!(
                        "variable packet length {total_len} out of range [4, {MAX_PACKET_SIZE}]"
                    )));
                }
                total_len
            }
            PacketLengthKind::Unknown => {
                // Unknown packet: assume variable length, need 4 bytes minimum
                if self.buffer.len() < 4 {
                    return Ok(None);
                }
                let total_len = u16::from_le_bytes([self.buffer[2], self.buffer[3]]) as usize;
                if total_len < 4 || total_len > MAX_PACKET_SIZE {
                    return Err(CodecError::InvalidLength(format!(
                        "unknown packet length {total_len} out of range [4, {MAX_PACKET_SIZE}]"
                    )));
                }
                total_len
            }
        };

        // Check if we have enough bytes
        if self.buffer.len() < required {
            return Ok(None);
        }

        // Extract packet bytes
        let packet_bytes = self.buffer.split_to(required).freeze();

        // Apply obfuscation if active
        let mut packet_vec = packet_bytes.to_vec();
        if let Some(ref engine) = self.obfuscation {
            if engine.is_active() {
                engine.crypt_recv(&mut packet_vec);
            }
        }

        // Parse header from (potentially decrypted) packet
        let header = PacketHeader::from_le_bytes(
            packet_vec[0..4]
                .try_into()
                .map_err(|_| CodecError::InvalidLength("header parse failed".into()))?,
        );

        // Validate length matches
        let body_len = header.packet_length as usize;
        if body_len != required {
            return Err(CodecError::InvalidLength(format!(
                "header length {body_len} != expected {required}"
            )));
        }

        // Extract body (skip 4-byte header)
        let body = if body_len > 4 {
            packet_vec[4..body_len].to_vec()
        } else {
            Vec::new()
        };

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
    obfuscation: Option<SRPacketR2Engine>,
}

impl PacketEncoder {
    /// Creates a new encoder.
    pub fn new(registry: PacketLengthRegistry) -> Self {
        Self {
            registry,
            obfuscation: None,
        }
    }

    /// Creates an encoder with obfuscation.
    pub fn with_obfuscation(registry: PacketLengthRegistry, engine: SRPacketR2Engine) -> Self {
        Self {
            registry,
            obfuscation: Some(engine),
        }
    }

    /// Encodes a packet (header + body) with optional obfuscation.
    pub fn encode(&self, packet_id: u16, body: &[u8]) -> CodecResult<Vec<u8>> {
        let length_info = self.registry.lookup(packet_id);

        // Determine total length
        let total_len = match length_info.kind {
            PacketLengthKind::Fixed(len) => {
                let expected = len as usize;
                let actual = PacketHeader::size() + body.len();
                if actual != expected {
                    return Err(CodecError::InvalidLength(format!(
                        "fixed packet 0x{packet_id:04X} expects {expected} bytes, got {actual}"
                    )));
                }
                expected
            }
            PacketLengthKind::Variable | PacketLengthKind::Unknown => {
                let actual = PacketHeader::size() + body.len();
                if actual > MAX_PACKET_SIZE {
                    return Err(CodecError::TooLarge {
                        size: actual,
                        max: MAX_PACKET_SIZE,
                    });
                }
                actual
            }
        };

        // Build packet
        let mut packet = Vec::with_capacity(total_len);
        let header = PacketHeader::new(packet_id, total_len as u16);
        packet.extend_from_slice(&header.to_le_bytes());
        packet.extend_from_slice(body);

        // Apply obfuscation if active
        if let Some(ref engine) = self.obfuscation {
            if engine.is_active() {
                engine.crypt_send(&mut packet);
            }
        }

        Ok(packet)
    }

    /// Encodes SRPacketR2 handshake packets (never obfuscated).
    pub fn encode_handshake(&self, packet_id: u16, body: &[u8]) -> CodecResult<Vec<u8>> {
        // Handshake packets are never obfuscated
        let total_len = PacketHeader::size() + body.len();
        if total_len > MAX_PACKET_SIZE {
            return Err(CodecError::TooLarge {
                size: total_len,
                max: MAX_PACKET_SIZE,
            });
        }
        let mut packet = Vec::with_capacity(total_len);
        let header = PacketHeader::new(packet_id, total_len as u16);
        packet.extend_from_slice(&header.to_le_bytes());
        packet.extend_from_slice(body);
        Ok(packet)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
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
        let (encoder, mut decoder) = setup_codec();
        let body = [0x42u8; 15]; // 15 bytes body for ZC_NOTIFY_MOVE (19 total - 4 header)
        let encoded = encoder.encode(0x0086, &body).unwrap(); // ZC_NOTIFY_MOVE (S2C, fixed 19 bytes)

        decoder.feed(&encoded);
        let frames = decoder.decode_all().unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].packet_id, 0x0086);
        assert_eq!(frames[0].body, body);
    }

    #[test]
    fn encode_decode_variable_packet() {
        let (encoder, mut decoder) = setup_codec();
        let body = vec![0x01, 0x02, 0x03, 0x04, 0x05]; // Variable length packet
                                                       // Use a known variable-length packet ID
        let encoded = encoder.encode(0x0077, &body).unwrap(); // ZC_NOTIFY_UPDATECHAR

        decoder.feed(&encoded);
        let frames = decoder.decode_all().unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].packet_id, 0x0077);
        assert_eq!(frames[0].body, body);
    }

    #[test]
    fn encode_fixed_packet_wrong_length_fails() {
        let (encoder, _decoder) = setup_codec();
        let body = b"too long body for fixed packet";
        let result = encoder.encode(0x0085, body); // CZ_REQUEST_MOVE expects 3 bytes total
        assert!(result.is_err());
    }

    #[test]
    fn decode_partial_packet_returns_none() {
        let (encoder, mut decoder) = setup_codec();
        let body = [0x42u8; 15];
        let encoded = encoder.encode(0x0086, &body).unwrap(); // ZC_NOTIFY_MOVE (S2C)

        // Feed only half the packet
        decoder.feed(&encoded[..encoded.len() / 2]);
        let frames = decoder.decode_all().unwrap();
        assert_eq!(frames.len(), 0);

        // Feed the rest
        decoder.feed(&encoded[encoded.len() / 2..]);
        let frames = decoder.decode_all().unwrap();
        assert_eq!(frames.len(), 1);
    }

    #[test]
    fn multiple_packets_in_buffer() {
        let (encoder, mut decoder) = setup_codec();
        let body1 = [0x42u8; 15];
        let body2 = [0x10u8; 15];
        let pkt1 = encoder.encode(0x0086, &body1).unwrap(); // ZC_NOTIFY_MOVE (S2C)
        let pkt2 = encoder.encode(0x0086, &body2).unwrap(); // ZC_NOTIFY_MOVE (S2C, fixed 19 bytes)

        decoder.feed(&pkt1);
        decoder.feed(&pkt2);

        let frames = decoder.decode_all().unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].packet_id, 0x0086);
        assert_eq!(frames[1].packet_id, 0x0086);
    }

    #[test]
    fn handshake_packets_not_obfuscated() {
        let registry = PacketLengthRegistry::new();
        let engine = SRPacketR2Engine::new();
        engine.init(0x12345678);

        let encoder = PacketEncoder::with_obfuscation(registry, engine);
        let body = 0xDEADBEEFu32.to_le_bytes(); // Seed for ZC_SRCRYPTOR2_INIT
        let encoded = encoder.encode_handshake(0x02BD, &body).unwrap();

        // Handshake should not be encrypted (plaintext seed)
        assert_eq!(&encoded[4..8], &body);
    }
}
