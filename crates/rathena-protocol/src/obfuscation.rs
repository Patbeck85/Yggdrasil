//! SRPacketR2 / SRCryptor2 Obfuscation Engine for PACKETVER 20260219.
//!
//! For PACKETVER > 20180307, the legacy 3-key XOR obfuscation is disabled (keys = 0).
//! RODecomp 20260219 uses SRPacketR2 (also called SRCryptor2):
//! - Server sends ZC_SRCRYPTOR2_INIT (0x02BD) with a 32-bit seed
//! - Client responds with CZ_SRCRYPTOR2_START (0x02BE) and begins encryption
//! - All subsequent packets (header + body) are XOR-encrypted with a per-session keystream
//!
//! The keystream uses an LCG (Linear Congruential Generator):
//!   key_{n+1} = key_n * 0x8088405 + 1
//! Each packet byte is XORed with successive bytes of the key stream.
//!
//! # Clippy Allowances
//!
//! - `arithmetic_side_effects`: LCG operations are bounded by u32 wrapping.
//! - `cast_possible_truncation`: Packet lengths fit in u16 by protocol definition.
//! - `unwrap_used`: Array conversion after length validation is infallible.
//! - `indexing_slicing`: Buffer access after explicit length validation is safe.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use crate::PacketHeader;
use std::sync::atomic::{AtomicU32, Ordering};

/// SRPacketR2 encryption/decryption engine.
///
/// Maintains per-direction keystream state (send/recv).
/// Thread-safe for concurrent access via atomic operations.
#[derive(Debug)]
pub struct SRPacketR2Engine {
    /// Send keystream state (for outgoing packets).
    send_key: AtomicU32,
    /// Receive keystream state (for incoming packets).
    recv_key: AtomicU32,
    /// Whether obfuscation is active (after handshake complete).
    active: AtomicU32, // 0 = inactive, 1 = active
}

impl SRPacketR2Engine {
    /// Creates a new inactive obfuscation engine.
    pub const fn new() -> Self {
        Self {
            send_key: AtomicU32::new(0),
            recv_key: AtomicU32::new(0),
            active: AtomicU32::new(0),
        }
    }

    /// Initializes the engine with a seed (server-side: after generating seed for client).
    /// Client-side: call this after receiving ZC_SRCRYPTOR2_INIT.
    pub fn init(&self, seed: u32) {
        // LCG parameters for keystream generation
        // key_{n+1} = key_n * 0x8088405 + 1 (mod 2^32)
        // The initial key is derived from the seed.
        let initial_key = seed.wrapping_mul(0x8088405).wrapping_add(1);
        self.send_key.store(initial_key, Ordering::Relaxed);
        self.recv_key.store(initial_key, Ordering::Relaxed);
        self.active.store(1, Ordering::Relaxed);
    }

    /// Initializes with separate send/recv seeds (for server handling multiple clients).
    pub fn init_bidirectional(&self, send_seed: u32, recv_seed: u32) {
        let send_key = send_seed.wrapping_mul(0x8088405).wrapping_add(1);
        let recv_key = recv_seed.wrapping_mul(0x8088405).wrapping_add(1);
        self.send_key.store(send_key, Ordering::Relaxed);
        self.recv_key.store(recv_key, Ordering::Relaxed);
        self.active.store(1, Ordering::Relaxed);
    }

    /// Checks if obfuscation is active.
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed) != 0
    }

    /// Generates the next keystream byte for sending (outgoing).
    fn next_send_byte(&self) -> u8 {
        let mut key = self.send_key.load(Ordering::Relaxed);
        key = key.wrapping_mul(0x8088405).wrapping_add(1);
        self.send_key.store(key, Ordering::Relaxed);
        (key >> 24) as u8 // Use high byte for better diffusion
    }

    /// Generates the next keystream byte for receiving (incoming).
    fn next_recv_byte(&self) -> u8 {
        let mut key = self.recv_key.load(Ordering::Relaxed);
        key = key.wrapping_mul(0x8088405).wrapping_add(1);
        self.recv_key.store(key, Ordering::Relaxed);
        (key >> 24) as u8
    }

    /// Encrypts/decrypts a packet in-place (XOR with keystream).
    /// Includes the 4-byte header in the encryption.
    pub fn crypt_send(&self, packet: &mut [u8]) {
        if !self.is_active() {
            return;
        }
        for byte in packet.iter_mut() {
            *byte ^= self.next_send_byte();
        }
    }

    /// Decrypts a received packet in-place (XOR with keystream).
    /// Includes the 4-byte header in the decryption.
    pub fn crypt_recv(&self, packet: &mut [u8]) {
        if !self.is_active() {
            return;
        }
        for byte in packet.iter_mut() {
            *byte ^= self.next_recv_byte();
        }
    }

    /// Encrypts a full packet (header + body) for sending.
    /// Takes a packet ID and body, constructs header, encrypts all.
    pub fn encrypt_packet(&self, packet_id: u16, body: &[u8]) -> Vec<u8> {
        let total_len = PacketHeader::size() + body.len();
        let mut packet = Vec::with_capacity(total_len);
        let header = PacketHeader::new(packet_id, total_len as u16);
        packet.extend_from_slice(&header.to_le_bytes());
        packet.extend_from_slice(body);
        self.crypt_send(&mut packet);
        packet
    }

    /// Decrypts a full packet and returns (packet_id, body_length, body_offset).
    /// Returns error if packet is too short or obfuscation inactive.
    pub fn decrypt_packet(&self, packet: &mut [u8]) -> Result<(u16, usize), &'static str> {
        if !self.is_active() {
            return Err("obfuscation not active");
        }
        if packet.len() < PacketHeader::size() {
            return Err("packet too short for header");
        }
        self.crypt_recv(packet);
        let header = PacketHeader::from_le_bytes(packet[0..4].try_into().map_err(|_| "operation failed")?);
        let body_len = header.packet_length as usize;
        if packet.len() < body_len {
            return Err("packet body truncated");
        }
        Ok((header.packet_type, body_len))
    }

    /// Resets the engine (e.g., on disconnect).
    pub fn reset(&self) {
        self.send_key.store(0, Ordering::Relaxed);
        self.recv_key.store(0, Ordering::Relaxed);
        self.active.store(0, Ordering::Relaxed);
    }
}

impl Default for SRPacketR2Engine {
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
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation
)]
mod tests {
    use super::*;

    #[test]
    fn engine_creation() {
        let engine = SRPacketR2Engine::new();
        assert!(!engine.is_active());
    }

    #[test]
    fn init_activates_engine() {
        let engine = SRPacketR2Engine::new();
        engine.init(0x12345678);
        assert!(engine.is_active());
    }

    #[test]
    fn reset_deactivates_engine() {
        let engine = SRPacketR2Engine::new();
        engine.init(0x12345678);
        assert!(engine.is_active());
        engine.reset();
        assert!(!engine.is_active());
    }

    #[test]
    fn crypt_roundtrip() {
        let engine = SRPacketR2Engine::new();
        engine.init(0xDEADBEEF);

        let mut packet = b"Hello, World!".to_vec();
        let original = packet.clone();

        engine.crypt_send(&mut packet);
        assert_ne!(packet, original);

        engine.crypt_recv(&mut packet);
        assert_eq!(packet, original);
    }

    #[test]
    fn crypt_send_recv_independent() {
        let engine = SRPacketR2Engine::new();
        engine.init_bidirectional(0x11111111, 0x22222222);

        let mut send_pkt = b"SEND".to_vec();
        let mut recv_pkt = b"RECV".to_vec();

        engine.crypt_send(&mut send_pkt);
        engine.crypt_recv(&mut recv_pkt);

        // Keys should be different, so decrypting with wrong direction fails
        engine.crypt_recv(&mut send_pkt);
        assert_ne!(send_pkt, b"SEND");

        engine.crypt_send(&mut recv_pkt);
        assert_ne!(recv_pkt, b"RECV");
    }

    #[test]
    fn encrypt_decrypt_packet() {
        let engine = SRPacketR2Engine::new();
        engine.init(0xCAFEBABE);

        let body = b"Test body data";
        let mut encrypted = engine.encrypt_packet(0x0085, body);
        assert!(encrypted.len() >= PacketHeader::size() + body.len());

        // Decrypt
        let (pkt_id, body_len) = engine.decrypt_packet(&mut encrypted).expect("operation failed");
        assert_eq!(pkt_id, 0x0085);
        assert_eq!(body_len, PacketHeader::size() + body.len());
        assert_eq!(&encrypted[PacketHeader::size()..body_len], body);
    }

    #[test]
    fn keystream_deterministic() {
        let engine1 = SRPacketR2Engine::new();
        let engine2 = SRPacketR2Engine::new();
        engine1.init(0x12345678);
        engine2.init(0x12345678);

        let mut pkt1 = [0u8; 100];
        let mut pkt2 = [0u8; 100];
        engine1.crypt_send(&mut pkt1);
        engine2.crypt_send(&mut pkt2);
        assert_eq!(pkt1, pkt2);
    }

    #[test]
    fn different_seeds_produce_different_streams() {
        let engine1 = SRPacketR2Engine::new();
        let engine2 = SRPacketR2Engine::new();
        engine1.init(0x11111111);
        engine2.init(0x22222222);

        let mut pkt1 = [0u8; 100];
        let mut pkt2 = [0u8; 100];
        engine1.crypt_send(&mut pkt1);
        engine2.crypt_send(&mut pkt2);
        assert_ne!(pkt1, pkt2);
    }
}
