use argon2::{Argon2, Params, PasswordHash, PasswordVerifier};

use super::{hash_password, validate_password};
use crate::error::{AppError, Result};

pub struct PasswordCheck {
    pub valid: bool,
    pub replacement: Option<String>,
}

enum StoredHash<'a> {
    Argon2 {
        parsed: Box<PasswordHash<'a>>,
        imported: bool,
    },
    Bcrypt(&'a str),
}

fn invalid_hash() -> AppError {
    AppError::bad_request("Empreinte de mot de passe invalide ou paramètres non pris en charge.")
}

fn argon2(encoded: &str, imported: bool) -> Result<StoredHash<'_>> {
    let parsed = PasswordHash::new(encoded).map_err(|_| invalid_hash())?;
    let params = Params::try_from(&parsed).map_err(|_| invalid_hash())?;
    let salt = parsed.salt.ok_or_else(invalid_hash)?;
    let mut decoded_salt = [0u8; 64];
    if salt
        .decode_b64(&mut decoded_salt)
        .map_err(|_| invalid_hash())?
        .len()
        < 8
    {
        return Err(invalid_hash());
    }
    if parsed.algorithm.as_str() != "argon2id"
        || parsed.version != Some(19)
        || parsed.hash.as_ref().map(|hash| hash.len()) != Some(32)
        || parsed
            .params
            .iter()
            .any(|(name, _)| !matches!(name.as_str(), "m" | "t" | "p"))
        || !(19 * 1024..=64 * 1024).contains(&params.m_cost())
        || !(2..=4).contains(&params.t_cost())
        || params.p_cost() != 1
    {
        return Err(invalid_hash());
    }
    Ok(StoredHash::Argon2 {
        parsed: Box::new(parsed),
        imported,
    })
}

fn parse(encoded: &str) -> Result<StoredHash<'_>> {
    if encoded.len() > 512 {
        return Err(invalid_hash());
    }
    if let Some(hash) = encoded.strip_prefix("1|") {
        let parts: bcrypt::HashParts = hash.parse().map_err(|_| invalid_hash())?;
        if !hash.starts_with("$2y$") || !(10..=14).contains(&parts.get_cost()) {
            return Err(invalid_hash());
        }
        return Ok(StoredHash::Bcrypt(hash));
    }
    if let Some(hash) = encoded.strip_prefix("3|") {
        return argon2(hash, true);
    }
    argon2(encoded, false)
}

pub fn validate_imported_hash(encoded: &str) -> Result<()> {
    match parse(encoded)? {
        StoredHash::Argon2 { imported: true, .. } | StoredHash::Bcrypt(_) => Ok(()),
        _ => Err(invalid_hash()),
    }
}

pub fn validate_stored_hash(encoded: &str) -> Result<()> {
    parse(encoded).map(|_| ())
}

pub(super) fn check(password: &str, encoded: &str, salt: Option<&str>) -> Result<PasswordCheck> {
    let (valid, imported, can_upgrade) = match parse(encoded)? {
        StoredHash::Argon2 { parsed, imported } => (
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok(),
            imported,
            true,
        ),
        StoredHash::Bcrypt(hash) => {
            // PHP bcrypt truncates at 72 bytes; do not silently bind a different suffix on migration.
            let valid = !password.contains('\0')
                && bcrypt::verify(password.as_bytes(), hash).map_err(|_| invalid_hash())?;
            (valid, true, password.len() < 72)
        }
    };
    let mut replacement = None;
    if valid
        && imported
        && can_upgrade
        && validate_password(password).is_ok()
        && let Some(salt) = salt
    {
        replacement = Some(hash_password(password, salt)?);
    }
    Ok(PasswordCheck { valid, replacement })
}

#[cfg(test)]
mod tests {
    use super::{check, validate_imported_hash};

    fn bcrypt(password: &str) -> String {
        let parts = bcrypt::hash_with_salt(password, 10, [37; 16]).expect("fixed fixture salt");
        format!("1|{}", parts.format_for_version(bcrypt::Version::TwoY))
    }

    #[test]
    fn test_bcrypt_should_upgrade_a_valid_password_and_refuse_an_incorrect_one() {
        let hash = bcrypt("fixture-password");
        let salt = "0123456789abcdef0123456789abcdef";
        validate_imported_hash(&hash).expect("supported export");
        let result = check("fixture-password", &hash, Some(salt)).expect("verification");
        assert!(result.valid);
        let replacement = result.replacement.expect("native replacement");
        assert!(replacement.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        assert!(
            check("fixture-password", &replacement, None)
                .expect("native verification")
                .valid
        );
        let rejected = check("incorrect", &hash, Some(salt)).expect("incorrect password");
        assert!(!rejected.valid);
        assert!(rejected.replacement.is_none());
    }

    #[test]
    fn test_bcrypt_should_keep_legacy_semantics_at_the_72_byte_boundary() {
        let password = "x".repeat(72);
        let hash = bcrypt(&password);
        let result = check(
            &format!("{password}suffix"),
            &hash,
            Some("0123456789abcdef0123456789abcdef"),
        )
        .expect("compatible legacy verification");
        assert!(result.valid);
        assert!(
            result.replacement.is_none(),
            "truncated credentials require an explicit password change"
        );
    }

    #[test]
    fn test_argon2id_should_accept_nextcloud_parameters_and_upgrade_after_verification() {
        use argon2::{
            Algorithm, Argon2, Params, PasswordHasher, Version, password_hash::SaltString,
        };

        let salt = SaltString::encode_b64(b"fixed-fixture-salt").expect("fixture salt");
        let algorithm = Argon2::new(
            Algorithm::Argon2id,
            Version::V0x13,
            Params::new(65_536, 4, 1, Some(32)).expect("Nextcloud parameters"),
        );
        let hash = format!(
            "3|{}",
            algorithm
                .hash_password(b"fixture-password", &salt)
                .expect("Nextcloud fixture")
        );
        validate_imported_hash(&hash).expect("supported export");
        let replacement = check(
            "fixture-password",
            &hash,
            Some("0123456789abcdef0123456789abcdef"),
        )
        .expect("verification")
        .replacement
        .expect("native replacement");
        assert!(replacement.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        assert!(!check("incorrect", &hash, None).expect("verification").valid);
    }

    #[test]
    fn test_import_should_refuse_unsupported_or_excessively_expensive_hashes() {
        let hash = bcrypt("fixture-password");
        let expensive = hash.replacen("$10$", "$31$", 1);
        let error =
            validate_imported_hash(&expensive).expect_err("unbounded CPU cost must be refused");
        assert!(error.message.contains("paramètres"));
        assert!(validate_imported_hash("2|unsupported-argon2i").is_err());
        assert!(validate_imported_hash("sha1-legacy").is_err());
        let native =
            super::super::hash_password("fixture-password", "0123456789abcdef0123456789abcdef")
                .expect("fixture hash");
        let oversized = format!("3|{}", native.replacen("m=19456", "m=1048576", 1));
        assert!(
            validate_imported_hash(&oversized).is_err(),
            "memory cost must be checked before hashing"
        );
    }
}
