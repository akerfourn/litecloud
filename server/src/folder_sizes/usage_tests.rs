use axum::{
    body::Body,
    http::{HeaderMap, Request, StatusCode},
};
use rusqlite::params;

use super::{
    SizeStatus,
    tests::{assert_size, drain, session},
    worker::Scanner,
};
use crate::{AppState, files, files::Mutation, test_support};

#[cfg(unix)]
#[tokio::test]
async fn test_user_usage_should_refuse_links_in_every_internal_storage_area() {
    let (directory, state, user) = test_support::instance().await;
    drain(&state).await;
    let storage = state.storage.user(&user.id).unwrap();
    let outside = directory.path().join("outside.txt");
    std::fs::write(&outside, b"outside user storage").unwrap();
    for area in [
        crate::storage::StorageArea::Trash,
        crate::storage::StorageArea::Temporary,
        crate::storage::StorageArea::Chunks,
    ] {
        storage
            .directory(area)
            .symlink_contents(&outside, "link.txt")
            .unwrap();
        crate::storage_usage::invalidate(&state, &user.id, area, "")
            .await
            .unwrap();
        let error = Scanner::default()
            .step(&state)
            .await
            .expect_err("internal links must stay forbidden");
        assert_eq!(error.status, StatusCode::FORBIDDEN);
        let retained = crate::storage_usage::get(&state, &user).await.unwrap();
        assert_eq!(retained.used, Some(0));
        assert_eq!(retained.size_status, SizeStatus::Stale);
    }
}

#[tokio::test]
async fn test_usage_migration_should_preserve_previously_measured_file_roots() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("legacy.sqlite3");
    let db = rusqlite::Connection::open(&path).unwrap();
    for migration in [
        include_str!("../../migrations/001_initial.sql"),
        include_str!("../../migrations/002_client_name.sql"),
        include_str!("../../migrations/003_mfa_admin.sql"),
        include_str!("../../migrations/004_folder_sizes.sql"),
        include_str!("../../migrations/005_preview_settings.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute("INSERT INTO users(id, username, password_hash, quota, created_at) VALUES ('fixture', 'alice', 'hash', 1024, 1)", []).unwrap();
    db.execute(
        "INSERT INTO folder_sizes(id, user_id, path, direct_size, size, ready, dirty, revision)
        VALUES (42, 'fixture', '', 5, 25, 1, 0, 7)",
        [],
    )
    .unwrap();
    drop(db);

    let db = crate::database::open_connection(&path).unwrap();
    let retained: (i64, i64, bool, i64) = db.query_row(
        "SELECT id, size, ready, revision FROM folder_sizes WHERE user_id = 'fixture' AND area = 'files' AND path = ''",
        [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    ).unwrap();
    assert_eq!(retained, (42, 25, true, 7));
    let snapshot = crate::storage_usage::read(&db, "fixture").unwrap();
    assert_eq!(
        (snapshot.files, snapshot.trash, snapshot.used),
        (Some(25), None, None)
    );
    assert_eq!(snapshot.size_status, SizeStatus::Pending);
}

#[tokio::test]
async fn test_usage_should_track_fragment_replacement_and_removal() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    drain(&state).await;
    async fn request(
        state: &AppState,
        user: &crate::database::User,
        method: &str,
        part: &str,
        body: &'static str,
    ) {
        let request = Request::builder()
            .method(method)
            .uri(format!(
                "/remote.php/dav/uploads/{}/fixture-upload/{part}",
                user.username
            ))
            .header(
                "destination",
                format!(
                    "{}/remote.php/dav/files/{}/target.txt",
                    state.config.public_url, user.username
                ),
            )
            .body(Body::from(body))
            .unwrap();
        crate::chunks::handle(state, user, request).await.unwrap();
    }
    request(&state, &user, "MKCOL", "", "").await;
    request(&state, &user, "PUT", "1", "hello").await;
    drain(&state).await;
    let first = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(first.transfers, Some(storage.usage().unwrap()));
    let initial_bytes = first.transfers.unwrap();
    request(&state, &user, "PUT", "1", "worldwide").await;
    drain(&state).await;
    assert_eq!(
        crate::storage_usage::get(&state, &user)
            .await
            .unwrap()
            .transfers,
        Some(initial_bytes + 4)
    );
    request(&state, &user, "DELETE", "1", "").await;
    drain(&state).await;
    assert_eq!(
        crate::storage_usage::get(&state, &user)
            .await
            .unwrap()
            .transfers,
        Some(initial_bytes - 5)
    );
    request(&state, &user, "DELETE", "", "").await;
    drain(&state).await;
    assert_eq!(
        crate::storage_usage::get(&state, &user).await.unwrap().used,
        Some(0)
    );
}

#[tokio::test]
async fn test_quota_enforcement_should_ignore_obsolete_display_measurements() {
    let (_directory, state, user) = test_support::instance().await;
    drain(&state).await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.write("existing", [b'x'; 40]).unwrap();
    assert_eq!(
        crate::storage_usage::get(&state, &user).await.unwrap().used,
        Some(0)
    );
    let mut limited = user.clone();
    limited.quota = 64;
    let error = files::upload(
        &state,
        &limited,
        "new",
        HeaderMap::new(),
        Body::from(vec![b'x'; 30]),
    )
    .await
    .unwrap_err();
    assert_eq!(error.status, StatusCode::INSUFFICIENT_STORAGE);
    let cleanup = state
        .uploads
        .clone()
        .acquire_many_owned(crate::state::MAX_UPLOADS as u32)
        .await
        .unwrap();
    drop(cleanup);
    assert_eq!(storage.files.read("existing").unwrap(), vec![b'x'; 40]);
    assert!(!storage.files.try_exists("new").unwrap());
}

#[tokio::test]
async fn test_user_usage_should_keep_separate_persistent_totals_without_rescanning_on_read() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir("shared").unwrap();
    storage.files.write("shared/document", b"12345678").unwrap();
    storage.trash.create_dir("shared").unwrap();
    storage.trash.write("shared/document", b"removed").unwrap();
    storage.temporary.write("ab".repeat(32), b"tmp").unwrap();
    storage.chunks.create_dir("upload").unwrap();
    storage.chunks.write("upload/1", b"12345").unwrap();
    drain(&state).await;
    let snapshot = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(
        (
            snapshot.files,
            snapshot.trash,
            snapshot.transfers,
            snapshot.used
        ),
        (Some(8), Some(7), Some(8), Some(23))
    );
    assert_eq!(snapshot.size_status, SizeStatus::Ready);
    assert_size(&state, &user, "", 8, SizeStatus::Ready).await;

    let mut later = state.clone();
    later.secrets.now = std::sync::Arc::new(|| 1_900_000_000);
    let budget = state
        .filesystem
        .clone()
        .acquire_many_owned(8)
        .await
        .unwrap();
    assert_eq!(
        crate::storage_usage::get(&later, &user).await.unwrap().used,
        Some(23)
    );
    assert_eq!(files::usage(&later, &user).await.unwrap(), 23);
    drop(budget);
    drop(later);
    let config = (*state.config).clone();
    let secrets = state.secrets.clone();
    drop(storage);
    drop(state);

    let restarted = AppState::open_with(config, secrets).unwrap();
    let budget = restarted
        .filesystem
        .clone()
        .acquire_many_owned(8)
        .await
        .unwrap();
    let cached = crate::storage_usage::get(&restarted, &user).await.unwrap();
    assert_eq!(
        (cached.files, cached.trash, cached.used),
        (Some(8), Some(7), Some(23))
    );
    assert_eq!(
        cached.size_status,
        SizeStatus::Stale,
        "startup cleanup only invalidates temporary usage"
    );
    drop(budget);
    drain(&restarted).await;
    assert_eq!(
        crate::storage_usage::get(&restarted, &user)
            .await
            .unwrap()
            .used,
        Some(20)
    );
}

#[tokio::test]
async fn test_user_usage_should_move_bytes_between_files_and_trash_and_release_them_after_purge() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir("Documents").unwrap();
    storage
        .files
        .write("Documents/a.txt", b"123456789")
        .unwrap();
    drain(&state).await;
    let headers = session(&state, &user).await;
    files::mutate(
        &state,
        &user,
        Mutation::Trash("Documents".to_owned()),
        headers.clone(),
    )
    .await
    .unwrap();
    let previous = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(previous.used, Some(9));
    assert_eq!(previous.size_status, SizeStatus::Stale);
    let uid = user.id.clone();
    let cached_id = storage.trash_list().unwrap()[0].id.clone();
    let reused: (i64, bool) = state
        .db
        .call(move |db| {
            Ok(db.query_row(
        "SELECT size, ready FROM folder_sizes WHERE user_id = ?1 AND area = 'trash' AND path = ?2",
        params![uid, cached_id], |row| Ok((row.get(0)?, row.get(1)?)),
    )?)
        })
        .await
        .unwrap();
    assert_eq!(
        reused,
        (9, true),
        "archiving reuses the measured directory tree"
    );
    let mut scanner = Scanner::default();
    assert!(scanner.step(&state).await.unwrap());
    let partial = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(
        (partial.files, partial.trash, partial.used),
        (Some(9), Some(0), Some(9)),
        "one refreshed root must not replace the last coherent measurement"
    );
    drain(&state).await;
    let trashed = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(trashed.files, Some(0));
    assert!(
        trashed.trash.unwrap() >= 9,
        "trash includes its manifest metadata"
    );
    assert_eq!(trashed.used, Some(storage.usage().unwrap()));
    let id = storage.trash_list().unwrap()[0].id.clone();
    files::mutate(&state, &user, Mutation::Restore(id), headers.clone())
        .await
        .unwrap();
    drain(&state).await;
    let restored = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(
        (restored.files, restored.trash, restored.used),
        (Some(9), Some(0), Some(9))
    );

    files::mutate(
        &state,
        &user,
        Mutation::Trash("Documents".to_owned()),
        headers.clone(),
    )
    .await
    .unwrap();
    drain(&state).await;
    let id = storage.trash_list().unwrap()[0].id.clone();
    files::mutate(&state, &user, Mutation::Purge(id), headers)
        .await
        .unwrap();
    drain(&state).await;
    let purged = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(
        (purged.files, purged.trash, purged.used),
        (Some(0), Some(0), Some(0))
    );
}

#[tokio::test]
async fn test_user_usage_should_keep_temporary_totals_stale_until_cancelled_upload_cleanup_finishes()
 {
    let (_directory, state, user) = test_support::instance().await;
    drain(&state).await;
    let temporary = files::receive(&state, &user, &HeaderMap::new(), Body::from("partial"))
        .await
        .unwrap();
    let mut scanner = Scanner::default();
    assert!(
        !scanner.step(&state).await.unwrap(),
        "active uploads cannot publish a stable temporary total"
    );
    let during = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(during.used, Some(0));
    assert_eq!(during.size_status, SizeStatus::Stale);
    drop(temporary);
    drain(&state).await;
    let finished = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(finished.used, Some(0));
    assert_eq!(finished.size_status, SizeStatus::Ready);
}

#[tokio::test]
async fn test_user_usage_should_count_large_trash_roots_and_deep_archived_paths() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    for index in 0..2001 {
        storage.trash.write(format!("item-{index}"), b"x").unwrap();
    }
    let nested = format!("archived/{}/document", vec!["x"; 31].join("/"));
    storage
        .trash
        .create_dir_all(crate::paths::parent(&nested))
        .unwrap();
    storage.trash.write(&nested, b"deep").unwrap();
    drain(&state).await;
    let snapshot = crate::storage_usage::get(&state, &user).await.unwrap();
    assert_eq!(
        (snapshot.files, snapshot.trash, snapshot.used),
        (Some(0), Some(2005), Some(2005))
    );
    assert_eq!(snapshot.size_status, SizeStatus::Ready);
}
