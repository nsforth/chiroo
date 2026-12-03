#![allow(deprecated)]

use base64::Engine;
use chacha20poly1305::aead::generic_array::GenericArray;
use chacha20poly1305::aead::rand_core::{CryptoRng, RngCore};
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, KeySizeUser, OsRng};
use chacha20poly1305::ChaCha20Poly1305;
use chacha20poly1305::Nonce;
use secrecy::{ExposeSecret, SecretBox};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use typenum::Unsigned;

use crate::infra::errors::InfraError;

pub const KEY_LEN: usize = <ChaCha20Poly1305 as KeySizeUser>::KeySize::USIZE;
const NONCE_LEN: usize = <ChaCha20Poly1305 as AeadCore>::NonceSize::USIZE;
const TOKEN_BYTES: usize = 16;

fn fill_crypto_bytes<R: RngCore + CryptoRng>(
    rng: &mut R,
    buf: &mut [u8],
) -> Result<(), InfraError> {
    rng.try_fill_bytes(buf)
        .map_err(|e| InfraError::InternalServerError(e.to_string()))
}

pub fn random_token() -> Result<SecretBox<str>, InfraError> {
    let mut buf = [0u8; TOKEN_BYTES];
    fill_crypto_bytes(&mut OsRng, &mut buf)?;
    let token = base64::engine::general_purpose::STANDARD.encode(buf);
    Ok(SecretBox::from(token))
}

#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub fn encrypt(plaintext: &[u8], key: &SecretBox<[u8; KEY_LEN]>) -> Result<Vec<u8>, InfraError> {
    let cipher = ChaCha20Poly1305::new(GenericArray::from_slice(key.expose_secret()));
    let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|e| InfraError::InternalServerError(e.to_string()))?;
    let mut result = vec![0; NONCE_LEN + ciphertext.len()];
    result[..NONCE_LEN].copy_from_slice(&nonce);
    result[NONCE_LEN..].copy_from_slice(&ciphertext);
    Ok(result)
}

pub fn decrypt(payload: &[u8], key: &SecretBox<[u8; KEY_LEN]>) -> Result<Vec<u8>, InfraError> {
    if payload.len() < NONCE_LEN {
        return Err(InfraError::InternalServerError(format!(
            "payload too short: {} bytes",
            payload.len()
        )));
    }
    let cipher = ChaCha20Poly1305::new(GenericArray::from_slice(key.expose_secret()));
    let mut nonce_arr = [0u8; NONCE_LEN];
    nonce_arr.copy_from_slice(&payload[..NONCE_LEN]);
    let nonce = Nonce::from(nonce_arr);
    cipher
        .decrypt(&nonce, &payload[NONCE_LEN..])
        .map_err(|e| InfraError::InternalServerError(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip() {
        let key = ChaCha20Poly1305::generate_key(&mut OsRng);
        let key_arr: [u8; KEY_LEN] = key.into();
        let secret_key = SecretBox::new(Box::new(key_arr));

        let plaintext = b"hello world this is a test message";
        let encrypted = encrypt(plaintext, &secret_key).unwrap();
        let decrypted = decrypt(&encrypted, &secret_key).unwrap();

        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn random_token_is_base64_of_16_bytes_and_unique() {
        let t1 = random_token().unwrap();
        let t2 = random_token().unwrap();
        let engine = base64::engine::general_purpose::STANDARD;
        let bytes = engine.decode(t1.expose_secret()).unwrap();
        assert_eq!(bytes.len(), TOKEN_BYTES);
        assert_ne!(t1.expose_secret(), t2.expose_secret());
    }

    #[test]
    fn sha256_hex_known_vector() {
        assert_eq!(
            sha256_hex(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }
}
