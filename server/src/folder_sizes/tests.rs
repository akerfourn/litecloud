use axum::{
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode},
};
use rusqlite::params;
use tower::ServiceExt;

use super::{SizeStatus, cache, worker::Scanner};
use crate::{AppState, database::User, files, files::Mutation, test_support};

async fn seed(state: &AppState) {
    let now = state.now();
    state
        .db
        .call(move |db| cache::seed(db, now))
        .await
        .expect("seed sizes");
}

pub(super) async fn drain(state: &AppState) {
    // Temporary cleanup keeps the upload slot until its cache invalidation is durable.
    let uploads = state
        .uploads
        .clone()
        .acquire_many_owned(crate::state::MAX_UPLOADS as u32)
        .await
        .unwrap();
    drop(uploads);
    seed(state).await;
    let mut scanner = Scanner::default();
    for _ in 0..1000 {
        if !scanner.step(state).await.expect("bounded metadata scan") {
            return;
        }
    }
    panic!("fixture should finish without repeatedly scanning ancestors");
}

pub(super) async fn assert_size(
    state: &AppState,
    user: &User,
    path: &str,
    bytes: u64,
    status: SizeStatus,
) {
    let entry = files::inspect(state, user, path)
        .await
        .expect("folder metadata");
    assert_eq!(
        (entry.disk.size, entry.size_status),
        (bytes, status),
        "{path}"
    );
}

pub(super) async fn session(state: &AppState, user: &User) -> HeaderMap {
    let token = "ab".repeat(32);
    let hash = crate::security::digest(&token);
    let uid = user.id.clone();
    let expires = state.now() + 86400;
    state
        .db
        .call(move |db| {
            db.execute(
                "INSERT INTO sessions(token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
                params![hash, uid, expires],
            )?;
            Ok(())
        })
        .await
        .expect("fixture session");
    let mut headers = HeaderMap::new();
    headers.insert(
        "cookie",
        format!("{}={token}", crate::auth::cookie_name(state))
            .parse()
            .unwrap(),
    );
    headers
}

#[tokio::test]
async fn test_sizes_should_count_nested_files_and_empty_folders_without_counting_trash() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir_all("Documents/Nested").unwrap();
    storage.files.create_dir("Empty").unwrap();
    storage.files.write("Documents/a.txt", b"123").unwrap();
    storage
        .files
        .write("Documents/Nested/b.txt", b"12345")
        .unwrap();
    storage.files.write("root.txt", b"1234567").unwrap();
    storage
        .trash
        .write("ignored", b"not a visible file")
        .unwrap();
    let before = files::list(&state, &user, "").await.unwrap();
    assert_eq!(
        before
            .iter()
            .find(|entry| entry.disk.name == "Documents")
            .unwrap()
            .size_status,
        SizeStatus::Pending
    );

    drain(&state).await;

    assert_size(&state, &user, "Documents", 8, SizeStatus::Ready).await;
    assert_size(&state, &user, "Documents/Nested", 5, SizeStatus::Ready).await;
    assert_size(&state, &user, "Empty", 0, SizeStatus::Ready).await;
    assert_size(&state, &user, "", 15, SizeStatus::Ready).await;
}

#[tokio::test]
async fn test_upload_should_mark_totals_stale_then_refresh_all_parents_after_replacement() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir_all("Documents/Nested").unwrap();
    storage
        .files
        .write("Documents/Nested/a.txt", b"old")
        .unwrap();
    drain(&state).await;
    let headers = session(&state, &user).await;

    files::upload(
        &state,
        &user,
        "Documents/Nested/a.txt",
        headers,
        Body::from("replacement"),
    )
    .await
    .expect("replace file");
    assert_size(&state, &user, "Documents", 3, SizeStatus::Stale).await;
    drain(&state).await;

    assert_size(&state, &user, "Documents/Nested", 11, SizeStatus::Ready).await;
    assert_size(&state, &user, "Documents", 11, SizeStatus::Ready).await;
    assert_size(&state, &user, "", 11, SizeStatus::Ready).await;
}

#[tokio::test]
async fn test_move_should_reuse_cached_subtrees_and_refresh_both_parent_totals() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir_all("Source/Nested").unwrap();
    storage.files.create_dir("Destination").unwrap();
    storage
        .files
        .write("Source/Nested/a.txt", b"12345")
        .unwrap();
    drain(&state).await;
    let uid = user.id.clone();
    let id: i64 = state
        .db
        .call(move |db| {
            Ok(db.query_row(
                "SELECT id FROM folder_sizes WHERE user_id = ?1 AND path = 'Source/Nested'",
                [uid],
                |row| row.get(0),
            )?)
        })
        .await
        .unwrap();
    let headers = session(&state, &user).await;

    files::mutate(
        &state,
        &user,
        Mutation::Move {
            from: "Source".to_owned(),
            to: "Destination/Moved".to_owned(),
            overwrite: false,
        },
        headers,
    )
    .await
    .expect("move folder");
    drain(&state).await;

    assert_size(&state, &user, "Destination", 5, SizeStatus::Ready).await;
    assert_size(
        &state,
        &user,
        "Destination/Moved/Nested",
        5,
        SizeStatus::Ready,
    )
    .await;
    let uid = user.id.clone();
    let reused: (i64, bool) = state.db.call(move |db| Ok(db.query_row(
        "SELECT id, dirty FROM folder_sizes WHERE user_id = ?1 AND path = 'Destination/Moved/Nested'",
        [uid], |row| Ok((row.get(0)?, row.get(1)?)),
    )?)).await.unwrap();
    assert_eq!(
        reused,
        (id, false),
        "unchanged descendants retain their cache"
    );
    assert_size(&state, &user, "", 5, SizeStatus::Ready).await;
}

#[tokio::test]
async fn test_copy_should_replace_destination_totals_even_when_subfolder_names_match() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    for path in ["Source/Nested", "Target/Nested"] {
        storage.files.create_dir_all(path).unwrap();
    }
    storage
        .files
        .write("Source/Nested/a.txt", b"12345")
        .unwrap();
    storage.files.write("Target/Nested/b.txt", b"123").unwrap();
    drain(&state).await;
    let headers = session(&state, &user).await;

    files::mutate(
        &state,
        &user,
        Mutation::Copy {
            from: "Source".to_owned(),
            to: "Target".to_owned(),
            overwrite: true,
        },
        headers,
    )
    .await
    .expect("overwrite copy");
    drain(&state).await;

    assert_size(&state, &user, "Target/Nested", 5, SizeStatus::Ready).await;
    assert_size(&state, &user, "Target", 5, SizeStatus::Ready).await;
    assert_size(&state, &user, "", 10, SizeStatus::Ready).await;
}

#[tokio::test]
async fn test_trash_and_restore_should_remove_and_restore_visible_folder_totals() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir_all("Documents/Nested").unwrap();
    storage
        .files
        .write("Documents/Nested/a.txt", b"12345")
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
    drain(&state).await;
    assert_size(&state, &user, "", 0, SizeStatus::Ready).await;
    let archive = storage.trash_list().unwrap().pop().unwrap();
    files::mutate(&state, &user, Mutation::Restore(archive.id), headers)
        .await
        .unwrap();
    drain(&state).await;

    assert_size(&state, &user, "Documents", 5, SizeStatus::Ready).await;
    assert_size(&state, &user, "", 5, SizeStatus::Ready).await;
}

#[tokio::test]
async fn test_scan_should_discard_partial_totals_when_a_file_changes_between_batches() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    for index in 0..20 {
        storage.files.write(format!("{index}.txt"), b"x").unwrap();
    }
    seed(&state).await;
    let mut scanner = Scanner::default();
    assert!(scanner.step(&state).await.unwrap());
    let headers = session(&state, &user).await;

    files::upload(&state, &user, "0.txt", headers, Body::from("12345"))
        .await
        .unwrap();
    while scanner.step(&state).await.unwrap() {}

    assert_size(&state, &user, "", 24, SizeStatus::Ready).await;
}

#[tokio::test]
async fn test_scan_should_resume_pending_directories_and_retain_finished_totals_after_restart() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir("Finished").unwrap();
    storage.files.create_dir("Pending").unwrap();
    storage.files.write("Finished/a.txt", b"123").unwrap();
    for index in 0..20 {
        storage
            .files
            .write(format!("Pending/{index}.txt"), b"x")
            .unwrap();
    }
    seed(&state).await;
    let mut scanner = Scanner::default();
    for _ in 0..100 {
        assert!(scanner.step(&state).await.unwrap());
        if files::inspect(&state, &user, "Finished")
            .await
            .unwrap()
            .size_status
            == SizeStatus::Ready
        {
            break;
        }
    }
    assert!(scanner.step(&state).await.unwrap());
    assert_size(&state, &user, "Finished", 3, SizeStatus::Ready).await;
    let config = state.config.as_ref().clone();
    let secrets = state.secrets.clone();
    drop(scanner);
    drop(state);

    let reopened = AppState::open_with(config, secrets).expect("restart releases instance lock");
    assert_size(&reopened, &user, "Finished", 3, SizeStatus::Ready).await;
    drain(&reopened).await;

    assert_size(&reopened, &user, "", 23, SizeStatus::Ready).await;
}

#[tokio::test]
async fn test_scan_should_reject_old_results_when_a_cache_path_is_deleted_and_recreated() {
    let (_directory, state, user) = test_support::instance().await;
    seed(&state).await;
    let job = state
        .db
        .call(|db| cache::next(db, 1_800_000_000, true))
        .await
        .unwrap()
        .unwrap();
    let uid = user.id.clone();

    state
        .db
        .call(move |db| {
            cache::reset_user(db, &uid, 1_800_000_000)?;
            cache::publish(db, &job, 999, &[], "obsolete", 1_800_000_000)
        })
        .await
        .unwrap();

    assert_size(&state, &user, "", 0, SizeStatus::Pending).await;
    drain(&state).await;
    assert_size(&state, &user, "", 0, SizeStatus::Ready).await;
}

#[tokio::test]
async fn test_scan_should_yield_to_foreground_mutations_without_waiting_for_the_lock() {
    let (_directory, state, user) = test_support::instance().await;
    seed(&state).await;
    let guard = state.mutations.lock().await;

    assert!(!Scanner::default().step(&state).await.unwrap());

    drop(guard);
    assert_size(&state, &user, "", 0, SizeStatus::Pending).await;
}

#[tokio::test]
async fn test_web_and_dav_should_expose_cached_sizes_and_keep_collection_content_length_zero() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir("Documents").unwrap();
    storage.files.write("Documents/a.txt", b"12345").unwrap();
    let headers = session(&state, &user).await;
    let router = crate::app(state.clone());
    let cookie = headers["cookie"].clone();
    let unknown = router
        .clone()
        .oneshot(
            Request::builder()
                .method("PROPFIND")
                .uri("/remote.php/dav/files/alice/Documents")
                .header("cookie", cookie.clone())
                .header("depth", "0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let unknown =
        String::from_utf8(to_bytes(unknown.into_body(), 65536).await.unwrap().to_vec()).unwrap();
    assert!(
        unknown.contains(">-1</p:size>"),
        "unknown sizes use Nextcloud's sentinel"
    );
    drain(&state).await;
    let _all_disk_slots = state.filesystem.acquire_many(8).await.unwrap();

    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/folder-sizes?path=")
                .header("cookie", cookie.clone())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(
        (body[0]["size"].as_u64(), body[0]["size_status"].as_str()),
        (Some(5), Some("ready"))
    );
    drop(_all_disk_slots);
    let response = router
        .oneshot(
            Request::builder()
                .method("PROPFIND")
                .uri("/remote.php/dav/files/alice/Documents")
                .header("cookie", cookie)
                .header("depth", "0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let xml = String::from_utf8(
        to_bytes(response.into_body(), 65536)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(xml.contains(">5</p:size>") && xml.contains(">0</p:getcontentlength>"));
}

#[tokio::test]
async fn test_size_endpoint_should_require_a_session_isolate_accounts_and_reject_unsafe_paths() {
    let (_directory, state, user) = test_support::instance().await;
    let other = state
        .create_user(
            "bob".to_owned(),
            zeroize::Zeroizing::new(test_support::PASSWORD.to_owned()),
            1000000,
        )
        .await
        .unwrap();
    state
        .storage
        .user(&user.id)
        .unwrap()
        .files
        .create_dir("Own")
        .unwrap();
    state
        .storage
        .user(&other.id)
        .unwrap()
        .files
        .create_dir("Private")
        .unwrap();
    drain(&state).await;
    let headers = session(&state, &user).await;
    let router = crate::app(state.clone());
    let cookie = headers["cookie"].clone();

    let anonymous = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/folder-sizes")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
    let invalid = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/folder-sizes?path=..%2Fbob")
                .header("cookie", cookie.clone())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/folder-sizes?path=")
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let rows: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["path"], "Own");
}

#[tokio::test]
async fn test_sizes_should_reconcile_a_crash_after_bytes_change_but_before_post_write_invalidation()
{
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir("Documents").unwrap();
    storage.files.write("Documents/a.txt", b"old").unwrap();
    drain(&state).await;
    files::touch(&state, &user, "Documents/a.txt", true)
        .await
        .unwrap();
    storage
        .files
        .write("Documents/a.txt", b"new content")
        .unwrap();
    let config = state.config.as_ref().clone();
    let secrets = state.secrets.clone();
    drop(state);

    let reopened = AppState::open_with(config, secrets).unwrap();
    assert_size(&reopened, &user, "Documents", 3, SizeStatus::Stale).await;
    drain(&reopened).await;

    assert_size(&reopened, &user, "Documents", 11, SizeStatus::Ready).await;
    assert_size(&reopened, &user, "", 11, SizeStatus::Ready).await;
}

#[tokio::test]
async fn test_reindex_should_invalidate_totals_only_when_external_changes_are_applied() {
    let (_directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    storage.files.create_dir("Documents").unwrap();
    storage.files.write("Documents/a.txt", b"old").unwrap();
    drain(&state).await;
    storage
        .files
        .write("Documents/a.txt", b"new content")
        .unwrap();

    crate::maintenance::reindex(&state, user.username.clone(), true)
        .await
        .unwrap();
    assert_size(&state, &user, "Documents", 3, SizeStatus::Ready).await;
    crate::maintenance::reindex(&state, user.username.clone(), false)
        .await
        .unwrap();
    assert_size(&state, &user, "Documents", 0, SizeStatus::Pending).await;
    drain(&state).await;

    assert_size(&state, &user, "Documents", 11, SizeStatus::Ready).await;
}

#[cfg(unix)]
#[tokio::test]
async fn test_scan_should_refuse_symlinks_and_defer_instead_of_publishing_an_incomplete_total() {
    let (directory, state, user) = test_support::instance().await;
    let storage = state.storage.user(&user.id).unwrap();
    let outside = directory.path().join("outside.txt");
    std::fs::write(&outside, b"not part of user storage").unwrap();
    storage
        .files
        .symlink_contents(&outside, "link.txt")
        .unwrap();
    seed(&state).await;

    let error = Scanner::default()
        .step(&state)
        .await
        .expect_err("symlinks stay forbidden");

    assert_eq!(error.status, StatusCode::FORBIDDEN);
    assert!(error.message.contains("liens symboliques"));
    assert_size(&state, &user, "", 0, SizeStatus::Pending).await;
    // The three other storage areas can finish while this root's retry is deferred.
    drain(&state).await;
    assert!(
        !Scanner::default().step(&state).await.unwrap(),
        "retry is deferred rather than looping on the error"
    );
}
