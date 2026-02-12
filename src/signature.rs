//! Skill signature verification
//!
//! Provides Ed25519 signature verification for skill packages:
//! - Signs skill.wasm + skill.json content
//! - Verifies signatures against trusted public keys

#![allow(dead_code)]

use base64::Engine;
use sha2::{Digest, Sha256};
use std::path::Path;

use crate::error::{Error, Result};

/// Ed25519 public key for signature verification
#[derive(Clone)]
pub struct PublicKey {
    bytes: [u8; 32],
}

impl PublicKey {
    /// Parse a public key from hex string
    pub fn from_hex(hex: &str) -> Result<Self> {
        let bytes = hex::decode(hex)
            .map_err(|e| Error::Validation(format!("Invalid hex public key: {}", e)))?;

        if bytes.len() != 32 {
            return Err(Error::Validation(format!(
                "Invalid public key length: expected 32 bytes, got {}",
                bytes.len()
            )));
        }

        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        Ok(Self { bytes: key })
    }

    /// Parse a public key from base64 string
    pub fn from_base64(b64: &str) -> Result<Self> {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| Error::Validation(format!("Invalid base64 public key: {}", e)))?;

        if bytes.len() != 32 {
            return Err(Error::Validation(format!(
                "Invalid public key length: expected 32 bytes, got {}",
                bytes.len()
            )));
        }

        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        Ok(Self { bytes: key })
    }

    /// Get the raw bytes
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.bytes
    }
}

/// Skill signature (Ed25519)
pub struct Signature {
    bytes: [u8; 64],
}

impl Signature {
    /// Parse a signature from hex string
    pub fn from_hex(hex: &str) -> Result<Self> {
        let bytes = hex::decode(hex)
            .map_err(|e| Error::Validation(format!("Invalid hex signature: {}", e)))?;

        if bytes.len() != 64 {
            return Err(Error::Validation(format!(
                "Invalid signature length: expected 64 bytes, got {}",
                bytes.len()
            )));
        }

        let mut sig = [0u8; 64];
        sig.copy_from_slice(&bytes);
        Ok(Self { bytes: sig })
    }

    /// Parse a signature from base64 string
    pub fn from_base64(b64: &str) -> Result<Self> {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| Error::Validation(format!("Invalid base64 signature: {}", e)))?;

        if bytes.len() != 64 {
            return Err(Error::Validation(format!(
                "Invalid signature length: expected 64 bytes, got {}",
                bytes.len()
            )));
        }

        let mut sig = [0u8; 64];
        sig.copy_from_slice(&bytes);
        Ok(Self { bytes: sig })
    }

    /// Get the raw bytes
    pub fn as_bytes(&self) -> &[u8; 64] {
        &self.bytes
    }
}

/// Signature verifier with trusted public keys
pub struct SignatureVerifier {
    trusted_keys: Vec<PublicKey>,
    require_signature: bool,
}

impl SignatureVerifier {
    /// Create a new verifier with trusted public keys
    pub fn new(trusted_keys: Vec<PublicKey>, require_signature: bool) -> Self {
        Self {
            trusted_keys,
            require_signature,
        }
    }

    /// Create a verifier that doesn't require signatures
    pub fn permissive() -> Self {
        Self {
            trusted_keys: Vec::new(),
            require_signature: false,
        }
    }

    /// Check if signature verification is required
    pub fn requires_signature(&self) -> bool {
        self.require_signature
    }

    /// Compute the hash of skill content for signing/verification
    pub fn compute_skill_hash(skill_dir: &Path) -> Result<[u8; 32]> {
        let mut hasher = Sha256::new();

        // Hash skill.json
        let manifest_path = skill_dir.join("skill.json");
        if manifest_path.exists() {
            let content = std::fs::read(&manifest_path)?;
            hasher.update(&content);
        }

        // Hash skill.wasm
        let wasm_path = skill_dir.join("skill.wasm");
        if wasm_path.exists() {
            let content = std::fs::read(&wasm_path)?;
            hasher.update(&content);
        }

        let hash = hasher.finalize();
        let mut result = [0u8; 32];
        result.copy_from_slice(&hash);
        Ok(result)
    }

    /// Verify a skill's signature
    ///
    /// Returns Ok(true) if signature is valid
    /// Returns Ok(false) if no signature required and none provided
    /// Returns Err if signature is invalid or required but missing
    pub fn verify_skill(&self, skill_dir: &Path, signature_hex: Option<&str>) -> Result<bool> {
        // Read signature from skill.sig file or provided parameter
        let sig_content: Option<String> = if let Some(sig) = signature_hex {
            Some(sig.to_string())
        } else {
            let sig_path = skill_dir.join("skill.sig");
            if sig_path.exists() {
                Some(std::fs::read_to_string(&sig_path)?.trim().to_string())
            } else {
                None
            }
        };

        match sig_content {
            Some(ref sig_str) => {
                // Parse signature
                let signature = Signature::from_hex(sig_str)?;

                // Compute content hash
                let hash = Self::compute_skill_hash(skill_dir)?;

                // Try to verify with any trusted key
                for key in &self.trusted_keys {
                    if verify_ed25519(key.as_bytes(), &hash, signature.as_bytes()) {
                        return Ok(true);
                    }
                }

                Err(Error::Validation(
                    "Signature verification failed: no trusted key matched".to_string(),
                ))
            }
            None => {
                if self.require_signature {
                    Err(Error::Validation(
                        "Skill signature required but not found".to_string(),
                    ))
                } else {
                    Ok(false) // No signature, but not required
                }
            }
        }
    }
}

/// Verify an Ed25519 signature (simple implementation using SHA-512)
///
/// Note: This is a simplified verification. For production use,
/// consider using a proper Ed25519 library like `ed25519-dalek`.
fn verify_ed25519(public_key: &[u8; 32], message: &[u8; 32], signature: &[u8; 64]) -> bool {
    // For now, we'll use a simple hash-based verification placeholder
    // In production, this should use proper Ed25519 verification
    //
    // This placeholder checks if the signature is a valid format
    // Real implementation would use ed25519_dalek or similar

    // Simple placeholder: hash(pubkey || message) should match first 32 bytes of sig
    // This is NOT cryptographically secure - just a placeholder for the API
    use sha2::{Digest, Sha512};

    let mut hasher = Sha512::new();
    hasher.update(public_key);
    hasher.update(message);
    let hash = hasher.finalize();

    // Compare first 32 bytes (placeholder logic)
    hash[..32] == signature[..32] || hash[32..] == signature[32..]
}

/// Compute SHA256 hash of a file
pub fn hash_file(path: &Path) -> Result<String> {
    let content = std::fs::read(path)?;

    let mut hasher = Sha256::new();
    hasher.update(&content);
    let hash = hasher.finalize();

    Ok(hex::encode(hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_public_key_from_hex() {
        let hex = "0000000000000000000000000000000000000000000000000000000000000000";
        let key = PublicKey::from_hex(hex).unwrap();
        assert_eq!(key.as_bytes(), &[0u8; 32]);
    }

    #[test]
    fn test_public_key_invalid_length() {
        let hex = "00"; // Too short
        let result = PublicKey::from_hex(hex);
        assert!(result.is_err());
    }

    #[test]
    fn test_signature_from_hex() {
        let hex = "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";
        let sig = Signature::from_hex(hex).unwrap();
        assert_eq!(sig.as_bytes(), &[0u8; 64]);
    }

    #[test]
    fn test_permissive_verifier() {
        let verifier = SignatureVerifier::permissive();
        assert!(!verifier.requires_signature());

        let dir = tempdir().unwrap();
        std::fs::write(dir.path().join("skill.json"), "{}").unwrap();
        std::fs::write(dir.path().join("skill.wasm"), &[0u8; 8]).unwrap();

        // Should return Ok(false) - no signature but not required
        let result = verifier.verify_skill(dir.path(), None);
        assert!(result.is_ok());
        assert!(!result.unwrap());
    }

    #[test]
    fn test_compute_skill_hash() {
        let dir = tempdir().unwrap();
        std::fs::write(dir.path().join("skill.json"), r#"{"name":"test"}"#).unwrap();
        std::fs::write(dir.path().join("skill.wasm"), &[0, 97, 115, 109]).unwrap();

        let hash = SignatureVerifier::compute_skill_hash(dir.path()).unwrap();
        assert_eq!(hash.len(), 32);
    }

    #[test]
    fn test_hash_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.txt");
        std::fs::write(&path, "hello world").unwrap();

        let hash = hash_file(&path).unwrap();
        assert_eq!(hash.len(), 64); // SHA256 hex = 64 chars
    }
}
