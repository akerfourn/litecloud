use crate::{
    error::Result,
    security::{Secrets, digest},
};
use rusqlite::{Connection, params};
use zeroize::Zeroizing;

pub(super) fn hash(user: &str, value: &str) -> Option<String> {
    if value.len() > 64 {
        return None;
    }
    let normalized = Zeroizing::new(value.replace('-', "").to_ascii_lowercase());
    if normalized.len() != 24 || !normalized.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let material = Zeroizing::new(format!("litecloud:recovery:{user}:{}", normalized.as_str()));
    Some(digest(&material))
}

pub(super) fn create(
    db: &Connection,
    user: &str,
    secrets: &Secrets,
) -> Result<Vec<Zeroizing<String>>> {
    let mut codes = Vec::with_capacity(10);
    for _ in 0..10 {
        let random = super::crypto::random_bytes(secrets)?;
        let raw = Zeroizing::new(crate::security::hex(&random[20..]));
        let formatted = raw
            .as_bytes()
            .chunks(4)
            .map(|part| std::str::from_utf8(part).expect("hex"))
            .collect::<Vec<_>>()
            .join("-");
        let code = Zeroizing::new(formatted);
        let hash = hash(user, &code).expect("generated recovery code");
        db.execute(
            "INSERT INTO recovery_codes(user_id, code_hash) VALUES (?1, ?2)",
            params![user, hash],
        )?;
        codes.push(code);
    }
    Ok(codes)
}
