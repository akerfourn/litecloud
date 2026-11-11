use std::{
    io::{Read, Write},
    path::Path,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use zeroize::Zeroizing;

use crate::{
    error::{AppError, Result},
    offline,
    security::Secrets,
};

pub struct Key(Zeroizing<Vec<u8>>);

pub fn random_bytes(secrets: &Secrets) -> Result<Zeroizing<Vec<u8>>> {
    let value = Zeroizing::new((secrets.random)()?);
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(AppError::internal());
    }
    let mut bytes = Zeroizing::new(Vec::with_capacity(32));
    for offset in (0..64).step_by(2) {
        bytes.push(
            u8::from_str_radix(&value[offset..offset + 2], 16).map_err(|_| AppError::internal())?,
        );
    }
    Ok(bytes)
}

impl Key {
    pub fn load(path: &Path, secrets: &Secrets, encrypted_data: bool) -> Result<Self> {
        let root = offline::open_directory(path)?;
        match root.symlink_metadata(".mfa-key") {
            Ok(metadata) => {
                if !metadata.is_file() || metadata.is_symlink() || metadata.len() != 32 {
                    return Err(AppError::bad_request(
                        "Clé MFA invalide : restaurez la clé de cette instance.",
                    ));
                }
                #[cfg(unix)]
                {
                    use cap_std::fs::{MetadataExt, PermissionsExt};
                    if metadata.permissions().mode() & 0o077 != 0 || metadata.nlink() != 1 {
                        return Err(AppError::bad_request(
                            "La clé MFA doit être privée (mode 600), sans lien physique.",
                        ));
                    }
                }
                let mut key = Zeroizing::new(Vec::with_capacity(32));
                root.open(".mfa-key")?.take(33).read_to_end(&mut key)?;
                if key.len() != 32 {
                    return Err(AppError::internal());
                }
                Ok(Self(key))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && !encrypted_data => {
                let key = random_bytes(secrets)?;
                let temporary = format!(".mfa-key-new-{}.tmp", (secrets.random)()?);
                let mut file = offline::new_file(&root, &temporary)?;
                file.write_all(&key)?;
                file.sync_all()?;
                drop(file);
                root.rename(&temporary, &root, ".mfa-key")?;
                offline::sync(&root)?;
                Ok(Self(key))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(AppError::bad_request(
                    "Clé MFA manquante : restaurez .mfa-key depuis la sauvegarde de cette instance.",
                ))
            }
            Err(error) => Err(error.into()),
        }
    }

    pub fn encrypt(&self, user: &str, secret: &[u8], secrets: &Secrets) -> Result<String> {
        self.encrypt_context(&format!("litecloud:totp:v1:{user}"), secret, secrets)
    }

    pub fn encrypt_share(&self, owner: &str, secret: &[u8], secrets: &Secrets) -> Result<String> {
        self.encrypt_context(
            &format!("litecloud:public-share:v1:{owner}"),
            secret,
            secrets,
        )
    }

    fn encrypt_context(&self, context: &str, secret: &[u8], secrets: &Secrets) -> Result<String> {
        let random = random_bytes(secrets)?;
        let nonce = XNonce::try_from(&random[8..]).map_err(|_| AppError::internal())?;
        let cipher =
            XChaCha20Poly1305::new_from_slice(&self.0).map_err(|_| AppError::internal())?;
        let encrypted = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: secret,
                    aad: context.as_bytes(),
                },
            )
            .map_err(|_| AppError::internal())?;
        let mut envelope = random[8..].to_vec();
        envelope.extend(encrypted);
        Ok(STANDARD.encode(envelope))
    }

    pub fn decrypt(&self, user: &str, value: &str) -> Result<Zeroizing<Vec<u8>>> {
        self.decrypt_context(&format!("litecloud:totp:v1:{user}"), value)
    }

    pub fn decrypt_share(&self, owner: &str, value: &str) -> Result<Zeroizing<Vec<u8>>> {
        self.decrypt_context(&format!("litecloud:public-share:v1:{owner}"), value)
    }

    fn decrypt_context(&self, context: &str, value: &str) -> Result<Zeroizing<Vec<u8>>> {
        let bytes = STANDARD.decode(value).map_err(|_| AppError::internal())?;
        if bytes.len() != 24 + 32 + 16 {
            return Err(AppError::internal());
        }
        let nonce = XNonce::try_from(&bytes[..24]).map_err(|_| AppError::internal())?;
        let cipher =
            XChaCha20Poly1305::new_from_slice(&self.0).map_err(|_| AppError::internal())?;
        cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: &bytes[24..],
                    aad: context.as_bytes(),
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| AppError::internal())
    }
}
