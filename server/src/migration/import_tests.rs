use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use tempfile::TempDir;
use tower::ServiceExt;

use super::{import, tests::write_mapping};
use crate::{AppState, Secrets, app, test_support::config};

struct Fixture {
    _directory: TempDir,
    source: PathBuf,
    map: PathBuf,
    accounts: PathBuf,
    destination: PathBuf,
    hash: String,
    secrets: Secrets,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().expect("isolated fixture");
        let source = directory.path().join("nextcloud");
        fs::create_dir_all(source.join("old-alice/files/docs/empty")).expect("source tree");
        fs::create_dir_all(source.join("appdata_demo")).expect("ignored app data");
        fs::write(source.join(".ncdata"), b"# Nextcloud data directory").expect("marker");
        fs::write(
            source.join("old-alice/files/docs/file.bin"),
            vec![37u8; 131_109],
        )
        .expect("multi-buffer fixture");
        let map = directory.path().join("mapping.json");
        write_mapping(
            &map,
            serde_json::json!([
                {"source_user":"old-alice", "username":"alice", "quota":1_000_000}
            ]),
        );
        let hash = format!(
            "1|{}",
            bcrypt::hash_with_salt("fixture-password", 10, [37; 16])
                .expect("deterministic legacy fixture")
                .format_for_version(bcrypt::Version::TwoY)
        );
        let accounts = directory.path().join("users.jsonl");
        fs::write(
            &accounts,
            serde_json::json!({"uid":"old-alice", "display_name":"Alice", "password_hash":hash})
                .to_string(),
        )
        .expect("credential fixture");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&accounts, fs::Permissions::from_mode(0o600))
                .expect("private export");
        }
        let sequence = Arc::new(AtomicU64::new(1));
        let secrets = Secrets {
            now: Arc::new(|| 1_800_000_000),
            random: Arc::new(move || {
                Ok(format!("{:064x}", sequence.fetch_add(1, Ordering::SeqCst)))
            }),
        };
        Self {
            destination: directory.path().join("imported"),
            _directory: directory,
            source,
            map,
            accounts,
            hash,
            secrets,
        }
    }

    fn run(&self, dry_run: bool) -> crate::error::Result<super::Report> {
        import::run(
            &self.source,
            &self.map,
            &self.accounts,
            &self.destination,
            dry_run,
            &self.secrets,
        )
    }
}

#[tokio::test]
async fn test_import_should_preserve_files_and_credentials_then_upgrade_only_a_successful_login() {
    let fixture = Fixture::new();
    let original = fixture.source.join("old-alice/files/docs/file.bin");
    let date = UNIX_EPOCH + Duration::new(1_700_000_000, 123_400_000);
    fs::OpenOptions::new()
        .write(true)
        .open(&original)
        .expect("fixture file")
        .set_modified(date)
        .expect("fixture date");
    let date = fs::metadata(&original)
        .expect("metadata")
        .modified()
        .expect("date");
    let simulation = fixture.run(true).expect("preflight");
    assert_eq!(simulation.operation, "import-dry-run");
    assert!(
        !fixture.destination.exists(),
        "simulation must not create a destination"
    );
    let report = fixture.run(false).expect("offline import");
    assert_eq!(report.totals, simulation.totals);
    assert_eq!(report.totals.files, 1);
    assert_eq!(report.totals.directories, 2);
    assert!(!fixture.destination.join(".migration-pending").exists());
    let state = AppState::open_with(config(fixture.destination.clone()), fixture.secrets.clone())
        .expect("imported instance");
    let accounts = state.db.users().await.expect("imported identities");
    assert_eq!(accounts.len(), 1);
    let alice = &accounts[0];
    let enabled: bool = state
        .db
        .call(|db| Ok(db.query_row("SELECT enabled FROM users", [], |row| row.get(0))?))
        .await
        .expect("imported account status");
    assert!(
        !enabled,
        "account status and MFA are not inferred from password hashes"
    );
    let file = fixture
        .destination
        .join("users")
        .join(&alice.id)
        .join("files/docs/file.bin");
    assert_eq!(
        fs::read(&file).expect("copied bytes"),
        fs::read(&original).expect("untouched source")
    );
    assert_eq!(
        fs::metadata(file)
            .expect("copied metadata")
            .modified()
            .expect("copied date"),
        date
    );
    let root = fixture.destination.join("users").join(&alice.id);
    assert!(root.join("files/docs/empty").is_dir());
    assert!(!fixture.destination.join("appdata_demo").exists());
    let indexed: i64 = state
        .db
        .call(|db| {
            Ok(db.query_row(
                "SELECT size FROM entries WHERE path = 'docs/file.bin'",
                [],
                |row| row.get(0),
            )?)
        })
        .await
        .expect("file index");
    assert_eq!(indexed, 131_109);
    let router = app(state.clone());
    for (password, expected) in [
        ("fixture-password", StatusCode::UNAUTHORIZED),
        ("incorrect", StatusCode::UNAUTHORIZED),
    ] {
        let response = router
            .clone()
            .oneshot(login(password))
            .await
            .expect("login response");
        assert_eq!(response.status(), expected);
    }
    let stored: String = state
        .db
        .call(|db| Ok(db.query_row("SELECT password_hash FROM users", [], |row| row.get(0))?))
        .await
        .expect("stored hash");
    assert_eq!(
        stored, fixture.hash,
        "failed or disabled logins must leave the hash intact"
    );
    crate::cli::run(
        state.clone(),
        crate::cli::Command::Users {
            command: crate::cli::UserCommand::Enable {
                username: "alice".to_owned(),
            },
        },
    )
    .await
    .expect("explicit activation");
    let response = router
        .oneshot(login("fixture-password"))
        .await
        .expect("valid login");
    assert_eq!(response.status(), StatusCode::OK);
    let (stored, sessions): (String, i64) = state
        .db
        .call(|db| {
            Ok(db.query_row(
                "SELECT password_hash, (SELECT COUNT(*) FROM sessions) FROM users",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?)
        })
        .await
        .expect("atomic authentication result");
    assert!(stored.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
    assert_eq!(sessions, 1);
    assert_eq!(
        fs::read_dir(&fixture.source).expect("source root").count(),
        3
    );
}

fn login(password: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/v1/auth/login")
        .header("origin", "http://127.0.0.1:5173")
        .header("x-litecloud-request", "1")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({"username":"alice", "password":password}).to_string(),
        ))
        .expect("login request")
}

#[test]
fn test_import_should_refuse_invalid_credentials_and_quotas_before_creating_a_destination() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.accounts,
        "{\"uid\":\"old-alice\",\"password_hash\":\"unsupported\"}",
    )
    .expect("unsupported fixture");
    let error = fixture.run(false).expect_err("unsupported credential");
    assert!(error.message.contains("Empreinte"));
    assert!(!fixture.destination.exists());
    fs::write(
        &fixture.accounts,
        "{\"uid\":\"other\",\"password_hash\":\"unused\"}",
    )
    .expect("missing account fixture");
    assert!(
        fixture
            .run(true)
            .expect_err("missing selected identity")
            .message
            .contains("absent")
    );
    write_mapping(
        &fixture.map,
        serde_json::json!([
            {"source_user":"old-alice", "username":"alice", "quota":1}
        ]),
    );
    assert!(
        fixture
            .run(true)
            .expect_err("insufficient quota")
            .message
            .contains("quotas")
    );
    assert!(!fixture.destination.exists());
}

#[test]
fn test_import_should_leave_existing_directories_intact_and_refuse_interrupted_storage() {
    let fixture = Fixture::new();
    fs::create_dir(&fixture.destination).expect("existing destination");
    fs::write(fixture.destination.join("keep.txt"), b"existing content").expect("existing fixture");
    let error = fixture.run(false).expect_err("no overwrite");
    assert!(error.message.contains("nouveau répertoire"));
    assert_eq!(
        fs::read(fixture.destination.join("keep.txt")).expect("unchanged"),
        b"existing content"
    );
    fs::write(
        fixture.destination.join(".migration-pending"),
        b"interrupted",
    )
    .expect("crash marker");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fixture.destination, fs::Permissions::from_mode(0o700))
            .expect("private storage");
    }
    match AppState::open_with(config(fixture.destination.clone()), fixture.secrets) {
        Ok(_) => panic!("interrupted import must not be served"),
        Err(error) => assert!(error.message.contains("Migration inachevée")),
    }
    assert!(!fixture.destination.join("litecloud.sqlite3").exists());
}

#[test]
fn test_import_should_remove_its_partial_copy_when_a_later_account_fails() {
    let mut fixture = Fixture::new();
    fs::create_dir_all(fixture.source.join("old-bob/files")).expect("second account");
    write_mapping(
        &fixture.map,
        serde_json::json!([
            {"source_user":"old-alice", "username":"alice", "quota":1_000_000},
            {"source_user":"old-bob", "username":"bob", "quota":1_000_000}
        ]),
    );
    fs::write(
        &fixture.accounts,
        format!(
            "{}\n{}\n",
            serde_json::json!({"uid":"old-alice", "password_hash":fixture.hash}),
            serde_json::json!({"uid":"old-bob", "password_hash":fixture.hash}),
        ),
    )
    .expect("two account fixtures");
    let sequence = Arc::new(AtomicU64::new(1));
    fixture.secrets.random = Arc::new(move || {
        let number = sequence.fetch_add(1, Ordering::SeqCst);
        if number == 3 {
            return Err(crate::error::AppError::bad_request(
                "synthetic identifier failure",
            ));
        }
        Ok(format!("{number:064x}"))
    });

    let error = fixture
        .run(false)
        .expect_err("failure after the first account has been copied");

    assert!(error.message.contains("synthetic identifier failure"));
    assert!(
        !fixture.destination.exists(),
        "only the newly owned partial destination must be removed"
    );
    assert_eq!(
        fs::read(fixture.source.join("old-alice/files/docs/file.bin"))
            .expect("source is untouched"),
        vec![37u8; 131_109]
    );
}
