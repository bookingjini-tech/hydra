//! Key generation and validation

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rand::Rng;

/// Key type prefix
#[derive(Debug, Clone, Copy)]
pub enum KeyType {
    Admin,
    Ingest,
}

impl KeyType {
    fn prefix(&self) -> &'static str {
        match self {
            KeyType::Admin => "hydra_admin_",
            KeyType::Ingest => "hydra_ingest_",
        }
    }
}

/// Generate a new random key with the appropriate prefix
pub fn generate_key(key_type: KeyType) -> String {
    let mut rng = rand::thread_rng();
    let random_bytes: [u8; 24] = rng.gen();
    let random_part = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        random_bytes,
    );
    format!("{}{}", key_type.prefix(), random_part)
}

/// Hash a key using Argon2
pub fn hash_key(key: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    
    argon2
        .hash_password(key.as_bytes(), &salt)
        .expect("Failed to hash key")
        .to_string()
}

/// Verify a key against a hash
pub fn verify_key(key: &str, hash: &str) -> bool {
    let parsed_hash = match PasswordHash::new(hash) {
        Ok(h) => h,
        Err(_) => return false,
    };
    
    Argon2::default()
        .verify_password(key.as_bytes(), &parsed_hash)
        .is_ok()
}

/// Extract key type from a key string
#[allow(dead_code)]
pub fn key_type(key: &str) -> Option<KeyType> {
    if key.starts_with("hydra_admin_") {
        Some(KeyType::Admin)
    } else if key.starts_with("hydra_ingest_") {
        Some(KeyType::Ingest)
    } else {
        None
    }
}

/// Get the display prefix for a key (first 20 chars)
#[allow(dead_code)]
pub fn key_prefix(key: &str) -> String {
    if key.len() > 20 {
        format!("{}...", &key[..20])
    } else {
        key.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_admin_key() {
        let key = generate_key(KeyType::Admin);
        assert!(key.starts_with("hydra_admin_"));
        assert!(key.len() > 20);
    }

    #[test]
    fn test_generate_ingest_key() {
        let key = generate_key(KeyType::Ingest);
        assert!(key.starts_with("hydra_ingest_"));
        assert!(key.len() > 20);
    }

    #[test]
    fn test_hash_and_verify() {
        let key = generate_key(KeyType::Admin);
        let hash = hash_key(&key);
        
        assert!(verify_key(&key, &hash));
        assert!(!verify_key("wrong_key", &hash));
    }

    #[test]
    fn test_key_type_detection() {
        assert!(matches!(key_type("hydra_admin_abc123"), Some(KeyType::Admin)));
        assert!(matches!(key_type("hydra_ingest_xyz789"), Some(KeyType::Ingest)));
        assert!(key_type("invalid_key").is_none());
    }
}
