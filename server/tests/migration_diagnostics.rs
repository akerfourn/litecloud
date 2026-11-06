use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const HASH: &str = "1|$2y$10$N9qo8uLOickgx2ZMRZoMyeIjZAgcfl7p92ldGxad68LJZdL17lhWy";

fn prepare(root: &Path, uid: &str) -> Output {
    let accounts = root.join("accounts.jsonl");
    fs::write(
        &accounts,
        serde_json::json!({
            "uid": uid, "password_hash": HASH, "quota": "10 GB"
        })
        .to_string(),
    )
    .expect("synthetic private export");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&accounts, fs::Permissions::from_mode(0o600)).expect("private export");
    }
    Command::new(env!("CARGO_BIN_EXE_litecloud-server"))
        .args(["migration", "prepare"])
        .arg(root.join("source"))
        .arg(accounts)
        .arg(root.join("prepared"))
        .output()
        .expect("run the actual CLI")
}

fn source(root: &Path) {
    fs::create_dir_all(root.join("source")).expect("source root");
    fs::write(root.join("source/.ncdata"), b"fixture").expect("Nextcloud marker");
}

#[test]
fn test_prepare_cli_should_identify_an_invalid_source_uid_without_printing_credentials() {
    let temporary = tempfile::tempdir().expect("isolated fixture");
    source(temporary.path());

    let output = prepare(temporary.path(), "alice\n");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 stderr");
    assert!(stderr.contains("Identifiant Nextcloud refusé : \"alice\\n\""));
    assert!(stderr.contains("caractère de contrôle"));
    assert!(!stderr.contains(HASH) && !stderr.contains("password_hash"));
    assert!(
        output.stdout.is_empty(),
        "failed preparation must not print a success report"
    );
    assert!(!temporary.path().join("prepared").exists());
}

#[cfg(unix)]
#[test]
fn test_prepare_cli_should_preserve_unix_names_through_preparation_and_copy_import() {
    let temporary = tempfile::tempdir().expect("isolated fixture");
    source(temporary.path());
    let files = temporary.path().join("source/alice/files/Photos");
    fs::create_dir_all(&files).expect("source tree");
    let names = [
        "key_*.png",
        "2026-11-06 12:30.jpg",
        "a?b|c<d>\".txt",
        "a\\b",
        "CON",
        "name.",
        "name ",
    ];
    for name in names {
        fs::write(files.join(name), name.as_bytes()).expect("ordinary Unix filename");
    }

    let output = prepare(temporary.path(), "alice");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 stderr");
    assert!(!stderr.contains(HASH) && !stderr.contains("password_hash"));
    let root = temporary.path();
    let imported = root.join("imported");
    let result = Command::new(env!("CARGO_BIN_EXE_litecloud-server"))
        .args(["migration", "import"])
        .arg(root.join("source"))
        .arg(root.join("prepared/mapping.json"))
        .arg(root.join("prepared/users.jsonl"))
        .arg(&imported)
        .output()
        .expect("copy import");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let db =
        rusqlite::Connection::open(imported.join("litecloud.sqlite3")).expect("imported SQLite");
    let id: String = db
        .query_row("SELECT id FROM users WHERE username = 'alice'", [], |row| {
            row.get(0)
        })
        .expect("imported identity");
    for name in names {
        assert_eq!(
            fs::read(files.join(name)).expect("source remains"),
            name.as_bytes()
        );
        assert_eq!(
            fs::read(imported.join(format!("users/{id}/files/Photos")).join(name))
                .expect("exact imported name"),
            name.as_bytes()
        );
    }
    assert!(
        !temporary
            .path()
            .join("source/.litecloud-move.json")
            .exists()
    );
}

#[cfg(unix)]
#[test]
fn test_prepare_cli_should_escape_control_characters_in_path_diagnostics() {
    let temporary = tempfile::tempdir().expect("isolated fixture");
    source(temporary.path());
    let files = temporary.path().join("source/alice/files");
    fs::create_dir_all(&files).expect("source tree");
    fs::write(files.join("photo\n\u{1b}test.txt"), b"fixture").expect("control character filename");

    let output = prepare(temporary.path(), "alice");

    let stderr = String::from_utf8(output.stderr).expect("UTF-8 stderr");
    assert!(!output.status.success());
    assert!(stderr.contains("photo\\n\\u{1b}test.txt"));
    assert!(!stderr.contains('\u{1b}'));
    assert!(stderr.contains("caractère de contrôle"));
}
