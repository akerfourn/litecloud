use std::time::{Duration, UNIX_EPOCH};

use rusqlite::{Connection, config::DbConfig, params};

use super::{
    create,
    manifest::{self, MANIFEST, MAX_MANIFEST_BYTES},
    restore, verify,
};
use crate::{
    AppState,
    test_support::{config, instance},
};

#[cfg(unix)]
#[tokio::test]
async fn test_backup_should_preserve_unix_filenames_through_verify_and_restore() {
    let (directory, state, user) = instance().await;
    let source = state.config.data_dir.clone();
    let storage = state.storage.user(&user.id).expect("user files");
    let names = [
        "key_*.png",
        "12:30.jpg",
        "a?b|c<d>\".txt",
        "a\\b",
        "CON",
        "name.",
        "name ",
    ];
    for name in names {
        storage
            .files
            .write(name, name.as_bytes())
            .expect("literal filename");
    }
    drop(storage);
    drop(state);
    let snapshot = directory.path().join("snapshot");
    create(&source, &snapshot).expect("backup");
    verify(&snapshot).expect("verified filenames and bytes");
    let restored = directory.path().join("restored");
    restore(&snapshot, &restored).expect("restored backup");
    let files = restored.join("users").join(&user.id).join("files");
    for name in names {
        assert_eq!(
            std::fs::read(files.join(name)).expect("unchanged name"),
            name.as_bytes()
        );
    }
}

#[tokio::test]
async fn test_backup_should_restore_mfa_key_and_admin_but_revoke_pending_authentication() {
    let (directory, state, user) = crate::test_support::instance().await;
    let source = state.config.data_dir.clone();
    let secrets = state.secrets.clone();
    let raw = [23; 32];
    let encrypted = state.mfa_key.encrypt(&user.id, &raw, &secrets).unwrap();
    let stored = encrypted.clone();
    let id = user.id.clone();
    state.db.call(move |db| {
        db.execute("UPDATE users SET is_admin = 1 WHERE id = ?1", [&id])?;
        db.execute("UPDATE preview_settings SET image_auto_bytes = 0, pdf_auto_bytes = 1234567 WHERE id = 1", [])?;
        db.execute("INSERT INTO totp_credentials(user_id, secret) VALUES (?1, ?2)", rusqlite::params![id, stored])?;
        db.execute("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES ('pending-session', ?1, 2000000000)", [&id])?;
        db.execute("INSERT INTO login_challenges(token_hash, user_id, expires_at) VALUES ('pending-mfa', ?1, 2000000000)", [&id])?;
        db.execute("INSERT INTO totp_setups(user_id, session_hash, secret, expires_at) VALUES (?1, 'pending-session', 'fixture', 2000000000)", [&id])?;
        db.execute("INSERT INTO account_links(id, token_hash, purpose, username, quota, issuer_id, created_at, expires_at)
            VALUES ('pending-invite', 'invite-hash', 'invite', 'invited', 1024, ?1, 1800000000, 2000000000)", [&id])?;
        Ok(())
    }).await.unwrap();
    drop(state);
    let snapshot = directory.path().join("mfa-snapshot");
    let destination = directory.path().join("mfa-restored");
    create(&source, &snapshot).unwrap();
    restore(&snapshot, &destination).unwrap();
    let restored =
        crate::AppState::open_with(crate::test_support::config(destination), secrets).unwrap();
    assert_eq!(
        *restored.mfa_key.decrypt(&user.id, &encrypted).unwrap(),
        raw
    );
    let values: (i64, i64) = restored.db.call(|db| Ok(db.query_row(
        "SELECT is_admin, (SELECT COUNT(*) FROM sessions) + (SELECT COUNT(*) FROM login_challenges) + (SELECT COUNT(*) FROM totp_setups) + (SELECT COUNT(*) FROM account_links) FROM users",
        [], |row| Ok((row.get(0)?, row.get(1)?)),
    )?)).await.unwrap();
    assert_eq!(values, (1, 0));
    let preview: (i64, i64) = restored
        .db
        .call(|db| {
            Ok(db.query_row(
                "SELECT image_auto_bytes, pdf_auto_bytes FROM preview_settings WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(preview, (0, 1234567));
    drop(restored);
    std::fs::remove_file(source.join(".mfa-key")).unwrap();
    let incomplete = directory.path().join("mfa-incomplete");
    let rejected = directory.path().join("mfa-rejected");
    create(&source, &incomplete).unwrap();
    assert!(
        restore(&incomplete, &rejected).is_err(),
        "MFA restore needs the matching encryption key"
    );
    assert!(
        !rejected.exists(),
        "an incomplete restore must not be published"
    );
}

#[tokio::test]
async fn test_backup_should_restore_bytes_dates_users_and_wal_then_revoke_restored_accesses() {
    let (directory, state, user) = instance().await;
    let source = state.config.data_dir.clone();
    let secrets = state.secrets.clone();
    let storage = state.storage.user(&user.id).expect("storage");
    storage.files.create_dir("docs").expect("directory");
    let bytes = vec![37u8; 131_109];
    storage
        .files
        .write("docs/one.bin", &bytes)
        .expect("multi-buffer fixture");
    let file = storage
        .files
        .open_with(
            "docs/one.bin",
            cap_std::fs::OpenOptions::new().read(true).write(true),
        )
        .expect("fixture file")
        .into_std();
    file.set_modified(UNIX_EPOCH + Duration::new(1_700_000_000, 123_400_000))
        .expect("fixture date");
    let modified = file.metadata().expect("metadata").modified().expect("date");
    drop(file);
    let uid = user.id.clone();
    state.db.call(move |db| {
        db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
        db.execute("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES ('fixture-session', ?1, 2000000000)", [&uid])?;
        db.execute("INSERT INTO app_tokens(token_hash, user_id, name, created_at) VALUES ('fixture-token', ?1, 'Fixture', 1800000000)", [&uid])?;
        db.execute("INSERT INTO login_flows(poll_hash, browser_hash, user_id, expires_at) VALUES ('fixture-poll', 'fixture-browser', ?1, 2000000000)", [&uid])?;
        Ok(())
    }).await.expect("controlled WAL and access fixtures");
    let backup = directory.path().join("snapshot");
    let error = create(&source, &backup).expect_err("running instance must block a backup");
    assert!(error.message.contains("Arrêtez"));
    assert!(!backup.exists());
    drop(storage);
    drop(state);
    assert!(
        source.join("litecloud.sqlite3-wal").exists(),
        "fixture must exercise a non-checkpointed database"
    );

    let report = create(&source, &backup).expect("offline backup");
    assert_eq!(
        verify(&backup).expect("verified backup").stats,
        report.stats
    );
    assert!(!backup.join("data/.instance.lock").exists());
    let destination = directory.path().join("restored");
    let restored = restore(&backup, &destination).expect("restore into a fresh directory");
    assert_eq!(restored.revoked_accesses, 3);
    let restored_path = destination
        .join("users")
        .join(&user.id)
        .join("files/docs/one.bin");
    assert_eq!(
        std::fs::read(&restored_path).expect("restored bytes"),
        bytes
    );
    assert_eq!(
        std::fs::metadata(&restored_path)
            .expect("restored metadata")
            .modified()
            .expect("restored date"),
        modified
    );
    let recovered =
        AppState::open_with(config(destination.clone()), secrets).expect("restored instance");
    assert_eq!(recovered.db.users().await.expect("users")[0].id, user.id);
    let count: i64 = recovered.db.call(|db| Ok(db.query_row(
        "SELECT (SELECT COUNT(*) FROM sessions) + (SELECT COUNT(*) FROM app_tokens) + (SELECT COUNT(*) FROM login_flows)", [], |row| row.get(0))?))
        .await.expect("revoked access check");
    assert_eq!(count, 0);
    assert_eq!(
        verify(&backup)
            .expect("restore must leave the snapshot unchanged")
            .stats,
        report.stats
    );
    assert!(
        restore(&backup, &destination).is_err(),
        "an existing destination must never be overwritten"
    );
    assert!(
        create(&source, &source.join("nested-snapshot")).is_err(),
        "backups must not recurse into the source"
    );
}

#[tokio::test]
async fn test_backup_should_revoke_public_links_and_refuse_a_missing_share_encryption_key() {
    let (directory, state, user) = instance().await;
    let source = state.config.data_dir.clone();
    let secrets = state.secrets.clone();
    let uid = user.id.clone();
    state.db.call(move |db| {
        db.execute("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES ('backup-share-session', ?1, 2000000000)", [uid])?;
        Ok(())
    }).await.unwrap();
    let identity = crate::auth::Identity {
        user: user.clone(),
        session: Some("backup-share-session".to_owned()),
        app_token: None,
    };
    state
        .storage
        .user(&user.id)
        .unwrap()
        .files
        .write("shared.txt", b"shared fixture")
        .unwrap();
    crate::shares::create(
        &state,
        &identity,
        crate::shares::Create {
            path: "shared.txt".to_owned(),
            password: None,
            starts_at: None,
            expires_at: None,
        },
        &axum::http::HeaderMap::new(),
    )
    .await
    .unwrap();
    state
        .db
        .call(|db| {
            db.execute("DELETE FROM sessions", [])?;
            Ok(())
        })
        .await
        .unwrap();
    drop(state);
    let snapshot = directory.path().join("share-snapshot");
    create(&source, &snapshot).unwrap();
    let destination = directory.path().join("share-restored");
    let report = restore(&snapshot, &destination).unwrap();
    assert_eq!(report.revoked_accesses, 1);
    let restored = AppState::open_with(config(destination), secrets.clone()).unwrap();
    let count: i64 = restored
        .db
        .call(|db| Ok(db.query_row("SELECT COUNT(*) FROM public_shares", [], |row| row.get(0))?))
        .await
        .unwrap();
    assert_eq!(count, 0);
    assert_eq!(
        restored
            .storage
            .user(&user.id)
            .unwrap()
            .files
            .read("shared.txt")
            .unwrap(),
        b"shared fixture"
    );
    drop(restored);
    std::fs::remove_file(source.join(".mfa-key")).unwrap();
    let rejected = AppState::open_with(config(source.clone()), secrets);
    assert!(
        rejected.is_err(),
        "share tokens need their original encryption key, even without TOTP"
    );
    assert!(!source.join(".mfa-key").exists());
}

#[tokio::test]
async fn test_backup_should_refuse_corruption_and_path_tampering_before_creating_a_destination() {
    let (directory, state, user) = instance().await;
    let source = state.config.data_dir.clone();
    state
        .storage
        .user(&user.id)
        .expect("storage")
        .files
        .write("notes.txt", b"original")
        .expect("fixture");
    drop(state);
    let snapshot = directory.path().join("snapshot");
    create(&source, &snapshot).expect("snapshot");
    let relative = format!("users/{}/files/notes.txt", user.id);
    let payload = snapshot.join("data").join(&relative);
    std::fs::write(&payload, b"tampered").expect("controlled corruption");
    let destination = directory.path().join("rejected");
    assert!(verify(&snapshot).is_err());
    assert!(restore(&snapshot, &destination).is_err());
    assert!(!destination.exists());
    std::fs::write(&payload, b"original").expect("reset controlled fixture bytes");
    let connection = Connection::open(snapshot.join(MANIFEST)).expect("fixture manifest");
    connection
        .execute(
            "UPDATE entries SET path = '../escape.txt' WHERE path = ?1",
            params![relative],
        )
        .expect("untrusted path fixture");
    drop(connection);
    let root = super::open_directory(&snapshot).expect("snapshot root");
    let (_, hash) =
        super::files::hash(&root, MANIFEST, MAX_MANIFEST_BYTES).expect("updated fixture digest");
    let metadata_path = snapshot.join("snapshot.json");
    let mut metadata: manifest::Snapshot =
        serde_json::from_reader(std::fs::File::open(&metadata_path).expect("metadata"))
            .expect("JSON");
    metadata.manifest_sha256 = hash;
    std::fs::write(
        &metadata_path,
        serde_json::to_vec(&metadata).expect("fixture JSON"),
    )
    .expect("tampered metadata");
    assert!(restore(&snapshot, &destination).is_err());
    assert!(!destination.exists());
    assert!(!directory.path().join("escape.txt").exists());
    assert_eq!(
        std::fs::read(source.join("users").join(user.id).join("files/notes.txt"))
            .expect("source unchanged"),
        b"original"
    );
}

#[tokio::test]
async fn test_restore_should_remove_its_partial_destination_when_database_references_are_broken() {
    let (directory, state, _) = instance().await;
    let source = state.config.data_dir.clone();
    state
        .db
        .call(|db| {
            db.execute_batch(
                "PRAGMA foreign_keys=OFF;
            INSERT INTO sessions(token_hash, user_id, expires_at)
            VALUES ('fixture-orphan', 'missing-user', 2000000000);",
            )?;
            Ok(())
        })
        .await
        .expect("controlled invalid database");
    drop(state);
    let snapshot = directory.path().join("snapshot");
    create(&source, &snapshot).expect("raw backup preserves even a damaged source");
    let destination = directory.path().join("rejected");

    let error =
        restore(&snapshot, &destination).expect_err("inconsistent database must be refused");

    assert!(error.message.contains("endommagée"));
    assert!(
        !destination.exists(),
        "fresh partial output must be cleaned up"
    );
    assert!(
        verify(&snapshot).is_ok(),
        "source snapshot must remain intact"
    );
}

#[tokio::test]
async fn test_restore_should_refuse_a_file_removed_after_initial_verification() {
    let (directory, state, user) = instance().await;
    let source = state.config.data_dir.clone();
    state
        .storage
        .user(&user.id)
        .expect("storage")
        .files
        .write("note.txt", b"original")
        .expect("fixture file");
    drop(state);
    let snapshot = directory.path().join("snapshot");
    create(&source, &snapshot).expect("snapshot");
    let verified = verify(&snapshot).expect("initial verification");
    let path = snapshot
        .join("data/users")
        .join(user.id)
        .join("files/note.txt");
    std::fs::remove_file(path).expect("controlled change between verification and copying");
    let destination = directory.path().join("rejected");

    let error = super::restore_verified(verified, &snapshot, &destination)
        .expect_err("a missing file must never be silently omitted");

    assert!(error.message.contains("changé"));
    assert!(
        !destination.exists(),
        "incomplete restored output must be removed"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn test_backup_should_reject_links_and_leave_no_partial_snapshot() {
    let (directory, state, user) = instance().await;
    let source = state.config.data_dir.clone();
    let outside = directory.path().join("outside.txt");
    std::fs::write(&outside, b"outside fixture").expect("fixture");
    std::os::unix::fs::symlink(
        &outside,
        source.join("users").join(user.id).join("files/link"),
    )
    .expect("link fixture");
    drop(state);
    let snapshot = directory.path().join("snapshot");
    assert!(create(&source, &snapshot).is_err());
    assert!(!snapshot.exists());
    assert_eq!(
        std::fs::read(outside).expect("outside remains"),
        b"outside fixture"
    );
}
