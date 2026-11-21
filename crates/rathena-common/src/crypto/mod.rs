//! Legacy & Modern Crypto for rAthena.
//! MD5-based auth hash (RO client compatible), Argon2id password hashing,
//! Blowfish/DES for GRF encryption.
//! Reference: vendor/rathena-ref/src/common/crypt.{hpp,cpp}
//! Zero unsafe_code, strict clippy, deterministic by default.

use std::sync::atomic::{AtomicBool, Ordering};

static CRYPTO_INIT: AtomicBool = AtomicBool::new(false);

/// Fehler bei Krypto-Operationen.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum CryptoError {
    /// Das Krypto-Modul wurde bereits initialisiert.
    #[error("Crypto ist bereits initialisiert")]
    AlreadyInitialized,
    /// Ungültige Passwortlänge.
    #[error("Ungültige Passwortlänge: {0}")]
    InvalidPasswordLength(usize),
    /// Argon2id-Hashing fehlgeschlagen.
    #[error("Argon2id-Hashing fehlgeschlagen: {0}")]
    Argon2Hash(String),
    /// Argon2id-Verifizierung fehlgeschlagen.
    #[error("Argon2id-Verifizierung fehlgeschlagen: {0}")]
    Argon2Verify(String),
    /// MD5-Hash hat ungültige Länge.
    #[error("MD5-Hash hat ungültige Länge: {0}")]
    InvalidMd5Length(usize),
    /// Blowfish-Verschlüsselung fehlgeschlagen.
    #[error("Blowfish-Verschlüsselung fehlgeschlagen: {0}")]
    BlowfishError(String),
    /// Blowfish-Entschlüsselung fehlgeschlagen.
    #[error("Blowfish-Entschlüsselung fehlgeschlagen: {0}")]
    BlowfishDecrypt(String),
}

/// Initialisierungszustand des Krypto-Moduls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CryptoConfig {
    /// Argon2id Memory Cost in KiB.
    pub memory_cost: u32,
    /// Argon2id Time Cost (Iterationen).
    pub time_cost: u32,
    /// Argon2id Parallelismus.
    pub parallelism: u32,
}

impl Default for CryptoConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl CryptoConfig {
    /// Erstellt eine neue Konfiguration mit Standardwerten.
    pub const fn new() -> Self {
        Self {
            memory_cost: 65536, // 64 MiB
            time_cost: 3,
            parallelism: 4,
        }
    }
}

/// Initialisiert das Krypto-Modul (einmalig).
pub fn init() -> Result<(), CryptoError> {
    if CRYPTO_INIT.swap(true, Ordering::SeqCst) {
        return Err(CryptoError::AlreadyInitialized);
    }
    Ok(())
}

/// Gibt zurück ob das Krypto-Modul initialisiert wurde.
pub fn is_initialized() -> bool {
    CRYPTO_INIT.load(Ordering::SeqCst)
}

/// MD5-basierter Auth-Hash für RO-Client-Authentifizierung.
/// Entspricht rAthena `make_hash` / `MD5_crypt`.
pub mod auth_hash {
    use md5::compute;

    /// Länge eines MD5-Hashs in Bytes (16).
    pub const MD5_LEN: usize = 16;

    /// Länge eines MD5-Hashs als Hex-String (32 Zeichen).
    pub const MD5_HEX_LEN: usize = 32;

    /// Berechnet den MD5-Hash von `data` und gibt ihn als 16-Byte-Array zurück.
    pub fn md5_digest(data: &[u8]) -> [u8; MD5_LEN] {
        let digest = compute(data);
        let mut out = [0u8; MD5_LEN];
        out.copy_from_slice(digest.as_slice());
        out
    }

    /// Berechnet den MD5-Hash von `data` und gibt ihn als Hex-String zurück.
    pub fn md5_hex(data: &[u8]) -> String {
        let digest = md5_digest(data);
        let mut hex = String::with_capacity(MD5_HEX_LEN);
        for byte in &digest {
            hex.push_str(&format!("{:02x}", byte));
        }
        hex
    }

    /// RO-Client-kompatibler Auth-Hash für Login-Pakete.
    /// Berechnet MD5(username + password + salt) und gibt Hex zurück.
    pub fn compute_auth_hash(username: &str, password: &str, salt: &[u8]) -> String {
        let total_len = username.len().wrapping_add(password.len()).wrapping_add(salt.len());
        let mut combined = Vec::with_capacity(total_len);
        combined.extend_from_slice(username.as_bytes());
        combined.extend_from_slice(password.as_bytes());
        combined.extend_from_slice(salt);
        let digest = compute(&combined);
        let mut hex = String::with_capacity(MD5_HEX_LEN);
        for byte in digest.as_slice() {
            hex.push_str(&format!("{:02x}", byte));
        }
        hex
    }

    /// Vergleicht zwei MD5-Hashes in konstanter Zeit (timing-safe).
    pub fn verify_md5_hex(expected: &str, actual: &str) -> bool {
        if expected.len() != MD5_HEX_LEN || actual.len() != MD5_HEX_LEN {
            return false;
        }
        let expected_bytes = expected.as_bytes();
        let actual_bytes = actual.as_bytes();
        let mut diff = 0u8;
        for (e, a) in expected_bytes.iter().zip(actual_bytes.iter()) {
            diff |= e ^ a;
        }
        diff == 0
    }
}

/// Argon2id Passwort-Hashing für moderne Passwort-Speicherung.
/// Entspricht rAthena `md5_crypt` Ersatz für sichere Passwort-Hashes.
pub mod password {
    use super::CryptoError;
    use argon2::password_hash::{Error as Argon2PasswordError, SaltString};
    use argon2::{Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier, Version};
    use rand::rngs::OsRng;

    /// Erzeugt einen Argon2id-Hash für ein Passwort.
    /// Gibt den PHC-Format-String zurück (enthält Salt und Parameter).
    pub fn hash_password(password: &str, config: &super::CryptoConfig) -> Result<String, CryptoError> {
        if password.is_empty() || password.len() > 255 {
            return Err(CryptoError::InvalidPasswordLength(password.len()));
        }

        let argon2 = Argon2::new(
            Algorithm::Argon2id,
            Version::V0x13,
            Params::new(config.memory_cost, config.time_cost, config.parallelism, None)
                .map_err(|e| CryptoError::Argon2Hash(e.to_string()))?,
        );

        let salt = SaltString::generate(&mut OsRng);
        let hash = argon2
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| CryptoError::Argon2Hash(e.to_string()))?;

        Ok(hash.to_string())
    }

    /// Verifiziert ein Passwort gegen einen Argon2id-Hash (PHC-Format).
    pub fn verify_password(password: &str, hash: &str) -> Result<bool, CryptoError> {
        if password.is_empty() || password.len() > 255 {
            return Err(CryptoError::InvalidPasswordLength(password.len()));
        }

        let parsed_hash = PasswordHash::new(hash).map_err(|e| CryptoError::Argon2Verify(e.to_string()))?;

        let argon2 = Argon2::default();
        match argon2.verify_password(password.as_bytes(), &parsed_hash) {
            Ok(()) => Ok(true),
            Err(Argon2PasswordError::Password) => Ok(false),
            Err(e) => Err(CryptoError::Argon2Verify(e.to_string())),
        }
    }
}

/// Blowfish/DES Verschlüsselung für GRF-Dateien.
/// Entspricht rAthena `Crypt::Blowfish` / `DES_crypt`.
pub mod grf_crypto {
    use super::CryptoError;
    use blowfish::{
        cipher::{Array, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit},
        Blowfish,
    };
    use byteorder::BigEndian;

    /// Blowfish-Blockgröße in Bytes (8).
    pub const BLOCK_SIZE: usize = 8;

    /// Blowfish-Schlüssellänge in Bytes (max 56).
    pub const MAX_KEY_LEN: usize = 56;

    /// Verschlüsselt Daten mit Blowfish-CBC und PKCS7-Padding.
    pub fn encrypt(key: &[u8], iv: &[u8; BLOCK_SIZE], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if key.is_empty() || key.len() > MAX_KEY_LEN {
            return Err(CryptoError::BlowfishError(format!(
                "Ungültige Schlüssellänge: {}",
                key.len()
            )));
        }
        if iv.len() != BLOCK_SIZE {
            return Err(CryptoError::BlowfishError(format!("Ungültige IV-Länge: {}", iv.len())));
        }

        let cipher =
            Blowfish::<BigEndian>::new_from_slice(key).map_err(|e| CryptoError::BlowfishError(e.to_string()))?;
        let mut buffer = plaintext.to_vec();
        // PKCS7-Padding anwenden
        let pad_len = BLOCK_SIZE.wrapping_sub(buffer.len() % BLOCK_SIZE);
        let pad_byte = u8::try_from(pad_len).map_err(|_| CryptoError::BlowfishError("Padding zu groß".into()))?;
        for _ in 0..pad_len {
            buffer.push(pad_byte);
        }

        let mut out = Vec::with_capacity(buffer.len());
        let mut iv_copy = *iv;

        for chunk in buffer.as_chunks_mut::<BLOCK_SIZE>().0 {
            // XOR mit IV (CBC Mode)
            for (c, iv_b) in chunk.iter_mut().zip(iv_copy.iter()) {
                *c ^= iv_b;
            }
            #[allow(deprecated)]
            let block = Array::from_mut_slice(chunk);
            cipher.encrypt_block(block);
            iv_copy.copy_from_slice(chunk);
            out.extend_from_slice(chunk);
        }

        Ok(out)
    }

    /// Entschlüsselt Blowfish-CBC mit PKCS7-Padding.
    pub fn decrypt(key: &[u8], iv: &[u8; BLOCK_SIZE], ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if key.is_empty() || key.len() > MAX_KEY_LEN {
            return Err(CryptoError::BlowfishDecrypt(format!(
                "Ungültige Schlüssellänge: {}",
                key.len()
            )));
        }
        if iv.len() != BLOCK_SIZE {
            return Err(CryptoError::BlowfishDecrypt(format!(
                "Ungültige IV-Länge: {}",
                iv.len()
            )));
        }
        if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(BLOCK_SIZE) {
            return Err(CryptoError::BlowfishDecrypt(format!(
                "Ungültige Chiffretext-Länge: {}",
                ciphertext.len()
            )));
        }

        let cipher =
            Blowfish::<BigEndian>::new_from_slice(key).map_err(|e| CryptoError::BlowfishDecrypt(e.to_string()))?;
        let mut buffer = ciphertext.to_vec();
        let mut iv_copy = *iv;

        for (chunk_idx, chunk) in buffer.as_chunks_mut::<BLOCK_SIZE>().0.iter_mut().enumerate() {
            #[allow(deprecated)]
            let block = Array::from_mut_slice(chunk);
            cipher.decrypt_block(block);
            // XOR mit vorherigem IV (CBC Mode)
            for (c, iv_b) in chunk.iter_mut().zip(iv_copy.iter()) {
                *c ^= iv_b;
            }
            let start = chunk_idx.wrapping_mul(BLOCK_SIZE);
            let end = start.wrapping_add(BLOCK_SIZE);
            if let Some(prev_block) = ciphertext.get(start..end) {
                iv_copy.copy_from_slice(prev_block);
            } else {
                return Err(CryptoError::BlowfishDecrypt("Chiffretext zu kurz für CBC".into()));
            }
        }

        // PKCS7-Padding entfernen
        if let Some(&pad_len) = buffer.last() {
            let pad_len_usize = pad_len as usize;
            if pad_len_usize > 0 && pad_len_usize <= BLOCK_SIZE {
                let start = buffer.len().wrapping_sub(pad_len_usize);
                buffer.truncate(start);
            }
        }

        Ok(buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn crypto_init_default() {
        // Reset global state for test isolation
        CRYPTO_INIT.store(false, Ordering::SeqCst);
        // CRYPTO_INIT sollte hier noch false sein (kein init aufgerufen)
        assert!(!is_initialized());
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn crypto_init_once() {
        assert!(init().is_ok());
        assert!(is_initialized());
        assert!(matches!(init(), Err(CryptoError::AlreadyInitialized)));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn crypto_config_default() {
        let config = CryptoConfig::default();
        assert_eq!(config.memory_cost, 65536);
        assert_eq!(config.time_cost, 3);
        assert_eq!(config.parallelism, 4);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn md5_digest_known_value() {
        // MD5("") = d41d8cd98f00b204e9800998ecf8427e
        let digest = auth_hash::md5_digest(b"");
        assert_eq!(hex::encode(digest), "d41d8cd98f00b204e9800998ecf8427e");
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn md5_hex_known_value() {
        // MD5("hello") = 5d41402abc4b2a76b9719d911017c592
        let hex = auth_hash::md5_hex(b"hello");
        assert_eq!(hex, "5d41402abc4b2a76b9719d911017c592");
        assert_eq!(hex.len(), auth_hash::MD5_HEX_LEN);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn auth_hash_deterministic() {
        let h1 = auth_hash::compute_auth_hash("testuser", "testpass", b"salt123");
        let h2 = auth_hash::compute_auth_hash("testuser", "testpass", b"salt123");
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), auth_hash::MD5_HEX_LEN);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn auth_hash_different_salt_different_hash() {
        let h1 = auth_hash::compute_auth_hash("user", "pass", b"saltA");
        let h2 = auth_hash::compute_auth_hash("user", "pass", b"saltB");
        assert_ne!(h1, h2);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn verify_md5_hex_correct() {
        let hash = auth_hash::md5_hex(b"testdata");
        assert!(auth_hash::verify_md5_hex(&hash, &hash));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn verify_md5_hex_wrong_length() {
        assert!(!auth_hash::verify_md5_hex("short", "also_short"));
        assert!(!auth_hash::verify_md5_hex(&auth_hash::md5_hex(b"a"), "wrong"));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn password_hash_and_verify() {
        let config = CryptoConfig::default();
        let hash = password::hash_password("SecretPassword123", &config).unwrap_or_else(|_| panic!("hash_password"));
        assert!(password::verify_password("SecretPassword123", &hash).unwrap_or_else(|_| panic!("verify_password")));
        assert!(!password::verify_password("WrongPassword", &hash).unwrap_or_else(|_| panic!("verify_password")));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn password_empty_rejected() {
        let config = CryptoConfig::default();
        assert!(matches!(
            password::hash_password("", &config),
            Err(CryptoError::InvalidPasswordLength(0))
        ));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn blowfish_encrypt_decrypt_roundtrip() {
        let key = b"mysecretblowfishkey12345";
        let iv: [u8; grf_crypto::BLOCK_SIZE] = [1, 2, 3, 4, 5, 6, 7, 8];
        let plaintext = b"Hello, Ragnarok Online! This is a test payload for GRF encryption.";

        let ciphertext = grf_crypto::encrypt(key, &iv, plaintext).unwrap_or_else(|_| panic!("encrypt"));
        assert_ne!(ciphertext, plaintext);
        assert!(ciphertext.len() >= plaintext.len());
        assert_eq!(ciphertext.len() % grf_crypto::BLOCK_SIZE, 0);

        let decrypted = grf_crypto::decrypt(key, &iv, &ciphertext).unwrap_or_else(|_| panic!("decrypt"));
        assert_eq!(decrypted, plaintext);
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn blowfish_invalid_key_rejected() {
        let iv: [u8; grf_crypto::BLOCK_SIZE] = [0; 8];
        assert!(matches!(
            grf_crypto::encrypt(b"", &iv, b"test"),
            Err(CryptoError::BlowfishError(_))
        ));
        assert!(matches!(
            grf_crypto::encrypt(&[0u8; 100], &iv, b"test"),
            Err(CryptoError::BlowfishError(_))
        ));
    }

    #[allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]
    #[test]
    fn blowfish_invalid_ciphertext_rejected() {
        let key = b"mysecretkey12345";
        let iv: [u8; grf_crypto::BLOCK_SIZE] = [0; 8];
        assert!(matches!(
            grf_crypto::decrypt(key, &iv, b"short"),
            Err(CryptoError::BlowfishDecrypt(_))
        ));
    }
}
