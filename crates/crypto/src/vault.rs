use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::Argon2;
use domain::models::credential::EncryptedData;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Secure container for master key material that is wiped on drop.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct MasterKey(pub [u8; 32]);

/// Derive a 256-bit key from a master password using Argon2id.
pub fn derive_key(password: &str, salt: &[u8]) -> MasterKey {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .expect("Argon2 key derivation failed");
    MasterKey(key)
}

/// Encrypt plaintext bytes with AES-256-GCM.
pub fn encrypt_bytes(plaintext: &[u8], key: &[u8; 32]) -> Result<EncryptedData, String> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    let nonce_bytes = rand::random::<[u8; 12]>();
    let nonce = Nonce::from(nonce_bytes);
    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|e| e.to_string())?;

    Ok(EncryptedData {
        ciphertext,
        nonce: nonce_bytes.to_vec(),
    })
}

/// Decrypt bytes from an EncryptedData.
pub fn decrypt_bytes(data: &EncryptedData, key: &[u8; 32]) -> Result<Vec<u8>, String> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    let nonce = Nonce::try_from(data.nonce.as_slice())
        .map_err(|_| "invalid nonce length".to_string())?;
    cipher
        .decrypt(&nonce, data.ciphertext.as_ref())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip_and_wrong_key_rejected() {
        let key = derive_key("correct-password", b"test-salt-16byte");
        let wrong = derive_key("wrong-password!!", b"test-salt-16byte");

        let e1 = encrypt_bytes(b"secret value", &key.0).expect("encrypt 1");
        let e2 = encrypt_bytes(b"secret value", &key.0).expect("encrypt 2");
        assert_ne!(e1.nonce, e2.nonce);
        assert_eq!(decrypt_bytes(&e1, &key.0).expect("decrypt"), b"secret value");
        assert!(decrypt_bytes(&e1, &wrong.0).is_err());

        let mut tampered = e1.clone();
        tampered.ciphertext[0] ^= 0xff;
        assert!(decrypt_bytes(&tampered, &key.0).is_err());
    }
}
