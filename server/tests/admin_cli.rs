use litecloud_server::{AppState, Secrets, config::Config};
use rusqlite::Connection;
use std::{
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use zeroize::Zeroizing;

fn command(path: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_litecloud-server"))
        .args(args)
        .env("LITECLOUD_DATA_DIR", path)
        .env_remove("LITECLOUD_WEB_DIR")
        .env("LITECLOUD_PUBLIC_URL", "http://127.0.0.1:5173")
        .output()
        .unwrap()
}

#[tokio::test]
async fn test_admin_cli_should_change_roles_offline_and_reset_totp_without_losing_the_role() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("data");
    let sequence = Arc::new(AtomicU64::new(1));
    let secrets = Secrets {
        now: Arc::new(|| 1_800_000_000),
        random: Arc::new(move || Ok(format!("{:064x}", sequence.fetch_add(1, Ordering::SeqCst)))),
    };
    let state = AppState::open_with(
        Config {
            data_dir: path.clone(),
            web_dir: None,
            listen_addr: "127.0.0.1:8080".parse().unwrap(),
            public_url: "http://127.0.0.1:5173".to_owned(),
            max_upload_bytes: 1000,
        },
        secrets,
    )
    .unwrap();
    let user = state
        .create_user(
            "alice".to_owned(),
            Zeroizing::new("fixture-password".to_owned()),
            1024,
        )
        .await
        .unwrap();
    let blocked = command(&path, &["users", "admin", "alice"]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("An instance already uses"));
    let blocked_french = command(&path, &["users", "admin", "alice", "--lang", "fr"]);
    assert!(!blocked_french.status.success());
    assert!(String::from_utf8_lossy(&blocked_french.stderr).contains("Une instance utilise déjà"));
    drop(state);
    let output = command(&path, &["users", "admin", "alice"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let db = Connection::open(path.join("litecloud.sqlite3")).unwrap();
    assert_eq!(
        db.query_row::<i64, _, _>("SELECT is_admin FROM users", [], |row| row.get(0))
            .unwrap(),
        1
    );
    db.execute(
        "INSERT INTO totp_credentials(user_id, secret) VALUES (?1, 'fixture-ciphertext')",
        [&user.id],
    )
    .unwrap();
    db.execute("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES ('fixture-session', ?1, 2000000000)", [&user.id]).unwrap();
    drop(db);
    assert!(
        command(&path, &["users", "reset-totp", "alice"])
            .status
            .success()
    );
    let db = Connection::open(path.join("litecloud.sqlite3")).unwrap();
    let flags: (i64, i64, i64) = db.query_row("SELECT is_admin, (SELECT COUNT(*) FROM totp_credentials), (SELECT COUNT(*) FROM sessions) FROM users", [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))).unwrap();
    assert_eq!(flags, (1, 0, 0));
    drop(db);
    assert!(
        command(&path, &["users", "admin", "alice", "--remove"])
            .status
            .success()
    );
    let db = Connection::open(path.join("litecloud.sqlite3")).unwrap();
    assert_eq!(
        db.query_row::<i64, _, _>("SELECT is_admin FROM users", [], |row| row.get(0))
            .unwrap(),
        0
    );
}
