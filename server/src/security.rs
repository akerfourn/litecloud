use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::error::{AppError, Result};

#[derive(Clone)]
pub struct Secrets {
    pub now: Arc<dyn Fn() -> i64 + Send + Sync>,
    pub random: Arc<dyn Fn() -> Result<String> + Send + Sync>,
}

impl Default for Secrets {
    fn default() -> Self {
        Self {
            now: Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .expect("clock before epoch")
                    .as_secs() as i64
            }),
            random: Arc::new(|| {
                let mut bytes = [0u8; 32];
                getrandom::fill(&mut bytes).map_err(|_| AppError::internal())?;
                Ok(hex(&bytes))
            }),
        }
    }
}

pub fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        write!(&mut result, "{byte:02x}").expect("string write");
    }
    result
}

pub fn digest(secret: &str) -> String {
    hex(&Sha256::digest(secret.as_bytes()))
}

pub fn validate_username(username: &str) -> Result<()> {
    if username.is_empty()
        || username.len() > 64
        || username == "."
        || username == ".."
        || !username.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_.-".contains(&byte)
        })
    {
        return Err(AppError::bad_request(
            "Identifiant : 1 à 64 caractères minuscules, chiffres, _, . ou -.",
        ));
    }
    Ok(())
}

pub fn hash_password(password: &str, salt: &str) -> Result<String> {
    if password.chars().count() < 15 || password.len() > 1024 {
        return Err(AppError::bad_request(
            "Le mot de passe doit contenir au moins 15 caractères (1024 octets maximum).",
        ));
    }
    let salt = SaltString::encode_b64(salt.as_bytes().get(..32).ok_or_else(AppError::internal)?)
        .map_err(|_| AppError::internal())?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| AppError::internal())
}

pub async fn verify_password(
    password: Zeroizing<String>,
    hash: String,
    permit: tokio::sync::OwnedSemaphorePermit,
) -> Result<(bool, tokio::sync::OwnedSemaphorePermit)> {
    // Preserve the memory budget even when the requesting client disconnects.
    tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&hash).map_err(|_| AppError::internal())?;
        let valid = Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok();
        Ok((valid, permit))
    })
    .await?
}
