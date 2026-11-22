use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

#[test]
fn test_totp_should_match_rfc6238_sha1_vectors_with_six_digits() {
    let secret = b"12345678901234567890";
    let totp = authenticator(secret, "fixture").unwrap();
    for (time, expected) in [
        (59, "287082"),
        (1_111_111_109, "081804"),
        (1_234_567_890, "005924"),
        (2_000_000_000, "279037"),
    ] {
        assert_eq!(totp.generate(time).to_string(), expected);
        assert_eq!(
            step(secret, expected, time as i64).unwrap(),
            Some((time / 30) as i64)
        );
    }
    assert_eq!(step(secret, "287082", 150).unwrap(), None);
    assert_eq!(step(secret, "12345", 59).unwrap(), None);
}

#[tokio::test]
async fn test_mfa_encryption_should_authenticate_the_account_and_detect_tampering() {
    let (_directory, state, user) = crate::test_support::instance().await;
    let secret = [42; 32];
    let first = state
        .mfa_key
        .encrypt(&user.id, &secret, &state.secrets)
        .unwrap();
    let second = state
        .mfa_key
        .encrypt(&user.id, &secret, &state.secrets)
        .unwrap();
    assert_ne!(first, second, "each envelope must use a fresh nonce");
    assert_eq!(*state.mfa_key.decrypt(&user.id, &first).unwrap(), secret);
    assert!(state.mfa_key.decrypt("another-user", &first).is_err());
    let shared = state
        .mfa_key
        .encrypt_share(&user.id, &secret, &state.secrets)
        .unwrap();
    assert_eq!(
        *state.mfa_key.decrypt_share(&user.id, &shared).unwrap(),
        secret
    );
    assert!(state.mfa_key.decrypt_share(&user.id, &first).is_err());
    assert!(state.mfa_key.decrypt(&user.id, &shared).is_err());
    let mut corrupted = STANDARD.decode(first).unwrap();
    corrupted[30] ^= 1;
    assert!(
        state
            .mfa_key
            .decrypt(&user.id, &STANDARD.encode(corrupted))
            .is_err()
    );
}

#[tokio::test]
async fn test_mfa_key_should_refuse_silent_replacement_when_encrypted_data_exists() {
    let (_directory, state, _) = crate::test_support::instance().await;
    let path = state.config.data_dir.clone();
    let secrets = state.secrets.clone();
    drop(state);
    std::fs::remove_file(path.join(".mfa-key")).unwrap();
    let error = crypto::Key::load(&path, &secrets, true)
        .err()
        .expect("missing key must fail closed");
    assert!(error.message.contains("Clé MFA manquante"));
    assert!(!path.join(".mfa-key").exists());
}

#[test]
fn test_database_should_upgrade_v2_without_granting_admin_or_mfa_to_old_sessions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("legacy.sqlite3");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(include_str!("../../migrations/001_initial.sql"))
        .unwrap();
    db.execute_batch(include_str!("../../migrations/002_client_name.sql"))
        .unwrap();
    db.execute("INSERT INTO users(id, username, password_hash, quota, created_at) VALUES ('fixture', 'alice', 'hash', 1024, 1)", []).unwrap();
    db.execute("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES ('session', 'fixture', 2000000000)", []).unwrap();
    drop(db);
    let db = crate::database::open_connection(&path).unwrap();
    let flags: (i64, i64, i64) = db.query_row("SELECT u.is_admin, s.mfa_verified, u.quota FROM users u JOIN sessions s ON s.user_id = u.id", [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))).unwrap();
    assert_eq!(flags, (0, 0, 1024));
    assert_eq!(
        db.pragma_query_value::<i64, _>(None, "user_version", |row| row.get(0))
            .unwrap(),
        crate::database::SCHEMA_VERSION
    );
}
