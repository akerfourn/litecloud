use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

use rustix::process::{getegid, geteuid};

use super::{MoveRequest, access, journal, transfer};
use crate::{
    AppState,
    error::AppError,
    migration::{credentials, inspect},
    security::Secrets,
    test_support::config,
};

struct Fixture {
    _directory: tempfile::TempDir,
    source: PathBuf,
    destination: PathBuf,
    journal: PathBuf,
    mapping: PathBuf,
    accounts: PathBuf,
    secrets: Secrets,
    uid: u32,
    gid: u32,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::Builder::new()
            .prefix("litecloud-move-")
            .tempdir_in("/dev/shm")
            .expect("isolated tmpfs fixture");
        let source = directory.path().join("nextcloud");
        for user in ["alice", "bob"] {
            let files = source.join(format!("old-{user}/files"));
            fs::create_dir_all(files.join("photos/empty")).expect("source tree");
            let file = files.join("photos/été.bin");
            fs::write(&file, vec![37u8; 131_109]).expect("synthetic user file");
            fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).expect("original mode");
            fs::OpenOptions::new()
                .write(true)
                .open(file)
                .expect("fixture file")
                .set_modified(UNIX_EPOCH + Duration::new(1_700_000_000, 123_400_000))
                .expect("fixture date");
        }
        fs::write(source.join(".ncdata"), b"# Nextcloud data directory").expect("source marker");
        let mapping = directory.path().join("mapping.json");
        crate::migration::tests::write_mapping(
            &mapping,
            serde_json::json!([
                {"source_user":"old-alice", "username":"alice", "quota":1_000_000},
                {"source_user":"old-bob", "username":"bob", "quota":1_000_000}
            ]),
        );
        let hash = format!(
            "1|{}",
            bcrypt::hash_with_salt("fixture-password", 10, [37; 16])
                .expect("fixed credential fixture")
                .format_for_version(bcrypt::Version::TwoY)
        );
        let accounts = directory.path().join("accounts.jsonl");
        fs::write(
            &accounts,
            format!(
                "{}\n{}\n",
                serde_json::json!({"uid":"old-alice", "password_hash":hash}),
                serde_json::json!({"uid":"old-bob", "password_hash":hash})
            ),
        )
        .expect("export fixture");
        fs::set_permissions(&accounts, fs::Permissions::from_mode(0o600)).expect("private export");
        let sequence = Arc::new(AtomicU64::new(1));
        let secrets = Secrets {
            now: Arc::new(|| 1_800_000_000),
            random: Arc::new(move || {
                Ok(format!("{:064x}", sequence.fetch_add(1, Ordering::SeqCst)))
            }),
        };
        let (uid, gid) = if geteuid().as_raw() == 0 {
            (1000, 1000)
        } else {
            (geteuid().as_raw(), getegid().as_raw())
        };
        Self {
            destination: directory.path().join("native"),
            journal: directory.path().join("journal"),
            _directory: directory,
            source,
            mapping,
            accounts,
            secrets,
            uid,
            gid,
        }
    }

    fn request(&self, dry_run: bool) -> MoveRequest {
        MoveRequest {
            source: self.source.clone(),
            destination: self.destination.clone(),
            journal: self.journal.clone(),
            mapping: self.mapping.clone(),
            accounts: self.accounts.clone(),
            uid: self.uid,
            gid: self.gid,
            dry_run,
            json: false,
        }
    }

    fn prepare(&self) {
        let request = self.request(false);
        let report = inspect(&self.source, &self.mapping).expect("inventory");
        let hashes = credentials::load(
            &self.accounts,
            report
                .users
                .iter()
                .map(|user| user.account.source_user.as_str()),
        )
        .expect("credentials");
        let source = crate::offline::open_directory(&self.source).expect("source capability");
        transfer::prepare(&request, &source, report, hashes, &self.secrets)
            .expect("durable preparation");
    }

    fn target_files(&self, source_user: &str) -> PathBuf {
        let job = journal::Journal::open(&self.journal).expect("private journal");
        let account = job
            .plan
            .accounts
            .iter()
            .find(|account| account.source_user == source_user)
            .expect("mapped account");
        self.destination.join(format!("users/{}/files", account.id))
    }

    fn assert_blocked(&self) {
        match AppState::open_with(config(self.destination.clone()), self.secrets.clone()) {
            Ok(_) => panic!("partial or returned storage must never be served"),
            Err(error) => assert!(error.message.contains("Migration inachevée")),
        }
    }
}

#[tokio::test]
async fn test_move_should_preserve_inodes_bytes_and_dates_without_copying_then_restore_original_permissions()
 {
    let fixture = Fixture::new();
    let original = fixture.source.join("old-alice/files/photos/été.bin");
    let before = fs::metadata(&original).expect("original inode");
    let report =
        transfer::start(fixture.request(true), &fixture.secrets).expect("read-only simulation");
    assert_eq!(report.operation, "move-dry-run");
    assert!(!fixture.destination.exists() && !fixture.journal.exists());

    let report = transfer::start(fixture.request(false), &fixture.secrets).expect("journaled move");
    assert_eq!(report.operation, "move-complete");
    assert!(!original.exists());
    let moved = fixture.target_files("old-alice").join("photos/été.bin");
    let after = fs::metadata(&moved).expect("moved inode");
    assert_eq!(
        (after.dev(), after.ino()),
        (before.dev(), before.ino()),
        "file contents must stay on the original inode"
    );
    assert_eq!(
        after.modified().expect("date"),
        before.modified().expect("original date")
    );
    assert_eq!(
        (after.uid(), after.gid(), after.mode() & 0o777),
        (fixture.uid, fixture.gid, 0o600)
    );
    assert_eq!(
        fs::read(&moved).expect("unchanged payload"),
        vec![37u8; 131_109]
    );
    let state = AppState::open_with(config(fixture.destination.clone()), fixture.secrets.clone())
        .expect("ready native storage");
    assert_eq!(state.db.users().await.expect("imported accounts").len(), 2);
    let error =
        transfer::recover(&fixture.journal, true).expect_err("running server must block return");
    assert!(error.message.contains("Arrêtez"));
    drop(state);

    fs::write(
        fixture.target_files("old-alice").join("new.txt"),
        b"created after migration",
    )
    .expect("later user data");
    let returned = transfer::recover(&fixture.journal, true).expect("controlled return");
    assert_eq!(returned.operation, "move-returned");
    assert_eq!(
        fs::read(fixture.source.join("old-alice/files/new.txt")).expect("later file returned"),
        b"created after migration"
    );
    let restored = fs::metadata(original).expect("returned file");
    assert_eq!(
        (
            restored.dev(),
            restored.ino(),
            restored.uid(),
            restored.gid(),
            restored.mode() & 0o777
        ),
        (
            before.dev(),
            before.ino(),
            before.uid(),
            before.gid(),
            before.mode() & 0o777
        )
    );
    fixture.assert_blocked();
}

#[test]
fn test_move_should_resume_after_a_rename_and_partial_permission_changes() {
    let fixture = Fixture::new();
    fixture.prepare();
    let error = transfer::recover_with(&fixture.journal, false, &mut || {
        Err(AppError::bad_request("synthetic interruption"))
    })
    .expect_err("interruption just after atomic rename");
    assert!(error.message.contains("synthetic interruption"));
    assert!(!fixture.source.join("old-alice/files").exists());
    assert!(fixture.source.join("old-bob/files").is_dir());
    assert!(
        fixture
            .target_files("old-alice")
            .join("photos/été.bin")
            .is_file()
    );
    fixture.assert_blocked();
    let files =
        crate::offline::open_directory(&fixture.target_files("old-alice")).expect("moved files");
    access::apply(
        &files,
        "photos/été.bin",
        &access::Attributes::private(fixture.uid, fixture.gid, false),
    )
    .expect("simulate partial ownership changes before interruption");

    let report = transfer::recover(&fixture.journal, false).expect("resume by inode identity");

    assert_eq!(report.operation, "move-complete");
    assert!(!fixture.destination.join(".migration-pending").exists());
    assert!(
        fixture
            .target_files("old-bob")
            .join("photos/été.bin")
            .is_file()
    );
}

#[test]
fn test_rollback_should_resume_after_interruption_without_losing_later_edits_or_serving_empty_folders()
 {
    let fixture = Fixture::new();
    transfer::start(fixture.request(false), &fixture.secrets).expect("initial move");
    fs::write(
        fixture.target_files("old-alice").join("photos/été.bin"),
        b"later edit",
    )
    .expect("later modification");
    let error = transfer::recover_with(&fixture.journal, true, &mut || {
        Err(AppError::bad_request("synthetic return interruption"))
    })
    .expect_err("interrupted return");
    assert!(error.message.contains("synthetic return interruption"));
    fixture.assert_blocked();
    assert!(
        transfer::recover(&fixture.journal, false)
            .expect_err("must not reverse direction silently")
            .message
            .contains("retour")
    );

    transfer::recover(&fixture.journal, true).expect("resume the return");

    assert_eq!(
        fs::read(fixture.source.join("old-alice/files/photos/été.bin"))
            .expect("later edit preserved"),
        b"later edit"
    );
    assert!(
        fixture
            .source
            .join("old-bob/files/photos/été.bin")
            .is_file()
    );
    fixture.assert_blocked();
}

#[test]
fn test_move_should_refuse_colliding_paths_and_keep_both_the_source_and_destination_intact() {
    let fixture = Fixture::new();
    fixture.prepare();
    let files = fixture.target_files("old-alice");
    fs::create_dir(&files).expect("unexpected destination");
    fs::write(files.join("keep.txt"), b"collision fixture").expect("collision data");

    let error =
        transfer::recover(&fixture.journal, false).expect_err("no overwrite of an occupied path");

    assert!(error.message.contains("occupés"));
    assert!(
        fixture
            .source
            .join("old-alice/files/photos/été.bin")
            .is_file()
    );
    assert_eq!(
        fs::read(files.join("keep.txt")).expect("destination is untouched"),
        b"collision fixture"
    );
    fixture.assert_blocked();
}

#[test]
fn test_move_should_block_changed_sources_and_allow_returning_the_actual_files_without_deleting_them()
 {
    let fixture = Fixture::new();
    fixture.prepare();
    fs::write(
        fixture.source.join("old-alice/files/unexpected.txt"),
        b"concurrent source change",
    )
    .expect("unexpected change");

    let error = transfer::recover(&fixture.journal, false).expect_err("snapshot no longer matches");

    assert!(error.message.contains("changé"));
    fixture.assert_blocked();
    transfer::recover(&fixture.journal, true)
        .expect("return current files instead of deleting partial storage");
    assert_eq!(
        fs::read(fixture.source.join("old-alice/files/unexpected.txt")).expect("change was kept"),
        b"concurrent source change"
    );
}

#[test]
fn test_move_should_reject_hardlinks_and_other_volumes_before_creating_a_destination() {
    let fixture = Fixture::new();
    fs::hard_link(
        fixture.source.join("old-alice/files/photos/été.bin"),
        fixture.source.join("old-alice/files/alias.bin"),
    )
    .expect("hardlink fixture");
    assert!(
        transfer::start(fixture.request(true), &fixture.secrets)
            .expect_err("aliased content must not be adopted")
            .message
            .contains("liens physiques")
    );
    fs::remove_file(fixture.source.join("old-alice/files/alias.bin"))
        .expect("remove only fixture link");
    let file = fixture.source.join("old-alice/files/photos/été.bin");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o4640))
        .expect("privileged mode fixture");
    assert!(
        transfer::start(fixture.request(true), &fixture.secrets)
            .expect_err("privileged files must not be adopted")
            .message
            .contains("permissions spéciales")
    );
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640))
        .expect("restore ordinary fixture mode");
    let mut request = fixture.request(true);
    request.destination = PathBuf::from("/proc/litecloud-move-check");
    assert!(
        transfer::start(request, &fixture.secrets)
            .expect_err("no cross-volume copy fallback")
            .message
            .contains("même système")
    );
    assert!(!fixture.destination.exists() && !fixture.journal.exists());
}

#[test]
fn test_recovery_should_refuse_an_unprotected_journal_before_using_its_paths() {
    let fixture = Fixture::new();
    fixture.prepare();
    fs::set_permissions(&fixture.journal, fs::Permissions::from_mode(0o777))
        .expect("untrusted journal fixture");

    let error = transfer::recover(&fixture.journal, false)
        .expect_err("journal must be protected from other accounts");

    assert!(error.message.contains("privé"));
    assert!(
        fixture
            .source
            .join("old-alice/files/photos/été.bin")
            .is_file()
    );
    fs::set_permissions(&fixture.journal, fs::Permissions::from_mode(0o700))
        .expect("restore fixture isolation");
    assert!(access::trusted_journal(Path::new(&fixture.journal)).is_ok());
}

#[test]
fn test_move_should_recover_when_interrupted_before_publishing_its_source_marker() {
    let fixture = Fixture::new();
    fixture.prepare();
    let journal = journal::Journal::open(&fixture.journal).expect("private journal");
    let temporary = fixture
        .source
        .join(format!(".litecloud-move-{}.tmp", journal.plan.nonce));
    drop(journal);
    fs::write(&temporary, b"{partial").expect("interrupted private marker write");
    fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600)).expect("private marker");

    let report =
        transfer::recover(&fixture.journal, false).expect("resume interrupted marker publication");

    assert_eq!(report.operation, "move-complete");
    assert!(!temporary.exists());
    assert!(fixture.source.join(super::SOURCE_GUARD).is_file());
}

#[test]
fn test_move_should_keep_unix_filenames_literal_through_move_and_return() {
    let fixture = Fixture::new();
    let root = fixture.source.join("old-alice/files");
    let names = [
        "key_*.png",
        "12:30.jpg",
        "a?b|c<d>\".txt",
        "a\\b",
        "CON",
        "name.",
        "name ",
    ];
    let mut originals = Vec::new();
    for name in names {
        let path = root.join(name);
        fs::write(&path, name.as_bytes()).expect("literal source file");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640))
            .expect("original permissions");
        let metadata = fs::metadata(path).expect("original inode");
        originals.push((metadata.dev(), metadata.ino()));
    }
    transfer::start(fixture.request(false), &fixture.secrets).expect("journaled move");
    let moved = fixture.target_files("old-alice");
    for (index, name) in names.iter().enumerate() {
        assert_eq!(
            fs::read(moved.join(name)).expect("literal destination name"),
            name.as_bytes()
        );
        let metadata = fs::metadata(moved.join(name)).expect("moved inode");
        assert_eq!((metadata.dev(), metadata.ino()), originals[index]);
    }
    transfer::recover(&fixture.journal, true).expect("controlled return");
    for (index, name) in names.iter().enumerate() {
        assert_eq!(
            fs::read(root.join(name)).expect("literal returned name"),
            name.as_bytes()
        );
        let metadata = fs::metadata(root.join(name)).expect("restored inode");
        assert_eq!((metadata.dev(), metadata.ino()), originals[index]);
        assert_eq!(metadata.mode() & 0o777, 0o640);
    }
}
