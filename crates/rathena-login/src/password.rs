//! Argon2id Passwort-Hashing für rAthena Login-Server.
//! Unterstützt Legacy-Migration: MD5- und Klartext-Passwörter werden beim
//! ersten erfolgreichen Login transparent auf $argon2id$ migriert.

use argon2::password_hash::PasswordHash;
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};

/// Prüft ob ein gespeichertes Passwort bereits ein Argon2id-Hash ist.
pub fn is_argon2id_hash(pass: &str) -> bool {
    pass.starts_with("$argon2id$")
}

/// Hasht ein Klartext-Passwort mit Argon2id.
pub fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let argon2 = Argon2::default();
    let salt = SaltString::generate(&mut OsRng);
    let hash = argon2.hash_password(password.as_bytes(), &salt)?.to_string();
    Ok(hash)
}

/// Verifiziert ein Klartext-Passwort gegen einen gespeicherten Hash (Argon2id oder Legacy).
/// Gibt `Some(true)` zurück wenn das Passwort korrekt ist (möglicherweise muss rehasht werden).
/// Gibt `Some(false)` zurück wenn das Passwort falsch ist.
/// Gibt `None` zurück wenn das gespeicherte Passwort nicht verifizierbar ist.
pub fn verify_password(stored: &str, candidate: &str) -> Option<bool> {
    if is_argon2id_hash(stored) {
        // Argon2id-Hash
        match PasswordHash::new(stored) {
            Ok(parsed_hash) => match Argon2::default().verify_password(candidate.as_bytes(), &parsed_hash) {
                Ok(()) => Some(true),  // korrekt, kein Re-Hashing nötig für Argon2id
                Err(_) => Some(false), // falsches Passwort
            },
            Err(_) => None, // ungültiger Hash, nicht verifizierbar
        }
    } else if stored.len() == 32 && stored.chars().all(|c| c.is_ascii_hexdigit()) {
        // MD5-Hash (32 hex Zeichen)
        let candidate_md5 = md5::compute(candidate.as_bytes());
        let candidate_md5_hex = format!("{:x}", candidate_md5);
        if stored.eq_ignore_ascii_case(&candidate_md5_hex) {
            Some(true) // korrekt, muss migriert werden
        } else {
            Some(false) // falsches MD5-Passwort
        }
    } else if !stored.is_empty() {
        // Klartext (Legacy)
        if stored == candidate {
            Some(true) // korrekt, muss migriert werden
        } else {
            Some(false) // falsches Klartext-Passwort
        }
    } else {
        None // leeres Passwort, nicht verifizierbar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_argon2id_hash() {
        assert!(is_argon2id_hash("$argon2id$v=19$m=65536,t=3,p=4$abc$def"));
        assert!(!is_argon2id_hash("5f4dcc3b5aa765d61d8327deb882cf99"));
        assert!(!is_argon2id_hash("plaintext"));
    }

    #[test]
    fn test_hash_and_verify_argon2id() {
        let hash = hash_password("testpassword").unwrap();
        assert!(is_argon2id_hash(&hash));
        assert_eq!(verify_password(&hash, "testpassword"), Some(true));
        assert_eq!(verify_password(&hash, "wrongpassword"), Some(false));
    }

    #[test]
    fn test_verify_md5_legacy() {
        let md5_hash = format!("{:x}", md5::compute("testpassword"));
        assert_eq!(verify_password(&md5_hash, "testpassword"), Some(true));
        assert_eq!(verify_password(&md5_hash, "wrongpassword"), Some(false));
    }

    #[test]
    fn test_verify_plaintext_legacy() {
        assert_eq!(verify_password("testpassword", "testpassword"), Some(true));
        assert_eq!(verify_password("testpassword", "wrongpassword"), Some(false));
    }

    #[test]
    fn test_verify_empty() {
        assert_eq!(verify_password("", "anything"), None);
    }
}
