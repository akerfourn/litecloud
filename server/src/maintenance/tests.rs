use std::collections::BTreeMap;

use axum::http::StatusCode;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::reindex;
use crate::{
    AppState,
    cli::{self, Command, UserCommand},
    test_support::{PASSWORD, config, instance},
};

#[derive(Debug, PartialEq, Eq)]
struct IndexedEntry {
    id: i64,
    size: i64,
    etag: String,
}

async fn index(state: &AppState, uid: &str) -> BTreeMap<String, IndexedEntry> {
    let uid = uid.to_owned();
    state
        .db
        .call(move |db| {
            let mut statement = db.prepare(
                "SELECT path, id, size, etag FROM entries WHERE user_id = ?1 ORDER BY path",
            )?;
            Ok(statement
                .query_map([uid], |row| {
                    Ok((
                        row.get(0)?,
                        IndexedEntry {
                            id: row.get(1)?,
                            size: row.get(2)?,
                            etag: row.get(3)?,
                        },
                    ))
                })?
                .collect::<rusqlite::Result<BTreeMap<_, _>>>()?)
        })
        .await
        .expect("fixture index")
}

#[tokio::test]
async fn test_reindex_should_commit_a_complete_scan_and_preserve_ids_when_files_change_offline() {
    let (_directory, state, user) = instance().await;
    let storage = state.storage.user(&user.id).expect("storage");
    storage.files.create_dir("docs").expect("fixture directory");
    storage
        .files
        .write("docs/keep.bin", b"old")
        .expect("retained file");
    storage
        .files
        .write("gone.txt", b"removed offline")
        .expect("removed file");
    let bob = state
        .create_user(
            "bob".to_owned(),
            Zeroizing::new(PASSWORD.to_owned()),
            1_000_000,
        )
        .await
        .expect("other user");
    reindex(&state, bob.username, false)
        .await
        .expect("other user index");
    let other_before = index(&state, &bob.id).await;
    reindex(&state, user.username.clone(), false)
        .await
        .expect("initial index");
    let before = index(&state, &user.id).await;
    let original_time = storage
        .files
        .metadata("docs/keep.bin")
        .expect("metadata")
        .modified()
        .expect("mtime");
    storage
        .files
        .write("docs/keep.bin", b"new")
        .expect("same-size offline edit");
    storage
        .files
        .open_with(
            "docs/keep.bin",
            cap_std::fs::OpenOptions::new().read(true).write(true),
        )
        .expect("fixture file")
        .into_std()
        .set_modified(original_time.into_std())
        .expect("same mtime");
    storage
        .files
        .remove_file("gone.txt")
        .expect("offline removal");
    storage
        .files
        .write("new.txt", b"added offline")
        .expect("offline addition");

    let preview = reindex(&state, user.username.clone(), true)
        .await
        .expect("dry run");
    assert!(preview.dry_run);
    assert_eq!((preview.entries, preview.removed), (3, 1));
    assert_eq!(
        index(&state, &user.id).await,
        before,
        "dry run must preserve the complete index"
    );

    let invalid = format!("deep/{}", vec!["d"; 32].join("/"));
    storage
        .files
        .create_dir_all(&invalid)
        .expect("invalid depth fixture");
    let error = reindex(&state, user.username.clone(), false)
        .await
        .expect_err("invalid tree rejected");
    assert_eq!(error.status, StatusCode::BAD_REQUEST);
    assert!(error.message.contains("Chemin"));
    assert_eq!(
        index(&state, &user.id).await,
        before,
        "a failed scan must roll back every index write"
    );
    storage
        .files
        .remove_dir_all("deep")
        .expect("remove controlled invalid fixture");

    let report = reindex(&state, user.username, false)
        .await
        .expect("atomic rebuild");
    assert_eq!((report.entries, report.removed), (3, 1));
    let after = index(&state, &user.id).await;
    assert_eq!(after["docs/keep.bin"].id, before["docs/keep.bin"].id);
    assert_ne!(
        after["docs/keep.bin"].etag, before["docs/keep.bin"].etag,
        "same-size edits with unchanged timestamps must still invalidate synchronization"
    );
    assert!(!after.contains_key("gone.txt"));
    assert!(after.contains_key("new.txt"));
    assert_eq!(
        index(&state, &bob.id).await,
        other_before,
        "another account must remain unchanged"
    );
    assert_eq!(
        storage.files.read("docs/keep.bin").expect("content"),
        b"new"
    );
}

#[tokio::test]
async fn test_recovery_should_rebuild_inactive_accounts_from_a_manifest_and_ordinary_files() {
    let (directory, state, user) = instance().await;
    let original = state.storage.user(&user.id).expect("source storage");
    original
        .files
        .write("notes.txt", b"ordinary recoverable bytes")
        .expect("fixture bytes");
    let manifest_path = directory.path().join("accounts.json");
    cli::run(
        state.clone(),
        Command::Users {
            command: UserCommand::Export {
                output: Some(manifest_path.clone()),
            },
        },
    )
    .await
    .expect("identity export");
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).expect("UTF-8 manifest"))
            .expect("manifest JSON");
    assert_eq!(manifest["version"], 1);
    assert_eq!(
        manifest["users"][0].as_object().expect("profile").len(),
        3,
        "only id, username and quota are exported"
    );

    let recovered = AppState::open_with(
        config(directory.path().join("recovered")),
        state.secrets.clone(),
    )
    .expect("empty replacement database");
    recovered
        .storage
        .provision(&user.id)
        .expect("restored user directories");
    let restored = recovered.storage.user(&user.id).expect("restored storage");
    original
        .files
        .copy("notes.txt", &restored.files, "notes.txt")
        .expect("restore ordinary files");
    let mut invalid = manifest.clone();
    invalid["users"]
        .as_array_mut()
        .expect("profiles")
        .push(json!({
            "id": "../outside", "username": "invalid", "quota": 1000
        }));
    let invalid_path = directory.path().join("invalid-accounts.json");
    std::fs::write(
        &invalid_path,
        serde_json::to_vec(&invalid).expect("invalid fixture JSON"),
    )
    .expect("invalid manifest fixture");
    let error = cli::run(
        recovered.clone(),
        Command::Users {
            command: UserCommand::Import {
                manifest: invalid_path,
            },
        },
    )
    .await
    .expect_err("invalid identity rejected");
    assert_eq!(error.status, StatusCode::BAD_REQUEST);
    assert!(
        recovered
            .db
            .users()
            .await
            .expect("no partial import")
            .is_empty()
    );

    cli::run(
        recovered.clone(),
        Command::Users {
            command: UserCommand::Import {
                manifest: manifest_path,
            },
        },
    )
    .await
    .expect("identity recovery");
    cli::run(
        recovered.clone(),
        Command::Reindex {
            username: user.username.clone(),
            dry_run: false,
            json: false,
        },
    )
    .await
    .expect("rebuild files for an inactive account");
    let users = recovered.db.users().await.expect("recovered profiles");
    assert_eq!(users.len(), 1);
    assert_eq!(
        (&users[0].id, &users[0].username, users[0].quota),
        (&user.id, &user.username, user.quota)
    );
    assert!(
        recovered
            .db
            .user_by_name(user.username)
            .await
            .expect("login lookup")
            .is_none(),
        "recovering identities and metadata must not activate access"
    );
    assert!(
        index(&recovered, &users[0].id)
            .await
            .contains_key("notes.txt")
    );
    assert_eq!(
        restored.files.read("notes.txt").expect("recovered file"),
        b"ordinary recoverable bytes"
    );
    assert_eq!(
        original.files.read("notes.txt").expect("source unchanged"),
        b"ordinary recoverable bytes"
    );
}
