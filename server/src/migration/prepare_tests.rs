use std::{fs, path::PathBuf};

use super::{
    credentials, mapping,
    prepare::{self, PrepareRequest},
};

const HASH: &str = "1|$2y$10$N9qo8uLOickgx2ZMRZoMyeIjZAgcfl7p92ldGxad68LJZdL17lhWy";

struct Fixture {
    _temporary: tempfile::TempDir,
    source: PathBuf,
    accounts: PathBuf,
    destination: PathBuf,
}

impl Fixture {
    fn new(users: &[(&str, Option<&str>)]) -> Self {
        let temporary = tempfile::tempdir().expect("isolated fixture");
        let source = temporary.path().join("nextcloud");
        fs::create_dir_all(&source).expect("source root");
        fs::write(source.join(".ncdata"), b"fixture").expect("source marker");
        let accounts = temporary.path().join("export.jsonl");
        let lines: Vec<_> = users
            .iter()
            .map(|(uid, quota)| {
                let mut account = serde_json::json!({"uid": uid, "password_hash": HASH});
                if let Some(quota) = quota {
                    account["quota"] = (*quota).into();
                }
                account.to_string()
            })
            .collect();
        fs::write(&accounts, lines.join("\n")).expect("synthetic account export");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&accounts, fs::Permissions::from_mode(0o600))
                .expect("private export");
        }
        Self {
            source,
            accounts,
            destination: temporary.path().join("prepared"),
            _temporary: temporary,
        }
    }

    fn files(&self, uid: &str) {
        fs::create_dir_all(self.source.join(uid).join("files")).expect("local files root");
    }

    fn request(&self, fallback: Option<u64>) -> PrepareRequest {
        PrepareRequest {
            source: self.source.clone(),
            accounts: self.accounts.clone(),
            destination: self.destination.clone(),
            fallback_quota_gib: fallback,
            json: true,
        }
    }
}

#[test]
fn test_prepare_should_map_database_accounts_with_local_roots_and_report_unmatched_data() {
    let fixture = Fixture::new(&[
        ("alice", Some("1.5 GB")),
        ("empty", Some("10 GB")),
        ("unused", None),
    ]);
    fixture.files("alice");
    fixture.files("empty");
    fixture.files("orphan");
    fixture.files("appdata_fixture");
    fs::write(fixture.source.join("alice/files/note.txt"), b"hello").expect("source document");
    let before = fs::metadata(&fixture.source)
        .expect("metadata")
        .modified()
        .expect("mtime");

    let report = prepare::run(fixture.request(None)).expect("automatic mapping");

    let mapping = mapping(&fixture.destination.join("mapping.json")).expect("usable mapping");
    assert_eq!(
        mapping.users.len(),
        2,
        "empty initialized accounts must not be discarded"
    );
    assert_eq!(mapping.users[0].username, "alice");
    assert_eq!(mapping.users[0].quota, 1_610_612_736);
    assert_eq!(report.totals.files, 1);
    assert_eq!(report.totals.bytes, 5);
    let preparation = report.preparation.as_ref().expect("preparation details");
    assert_eq!(preparation.skipped.len(), 1);
    assert_eq!(preparation.skipped[0].source_user, "unused");
    assert_eq!(preparation.unmapped_sources, ["orphan"]);
    let hashes = credentials::load(&fixture.destination.join("users.jsonl"), ["alice", "empty"])
        .expect("export accepted by the existing importer");
    assert_eq!(hashes["alice"].as_str(), HASH);
    let public_report =
        fs::read_to_string(fixture.destination.join("report.json")).expect("report");
    assert!(!public_report.contains("password_hash") && !public_report.contains(HASH));
    assert_eq!(
        fs::read(fixture.source.join("alice/files/note.txt")).expect("unchanged source"),
        b"hello"
    );
    assert_eq!(
        fs::metadata(&fixture.source)
            .expect("metadata")
            .modified()
            .expect("mtime"),
        before
    );
    assert!(!fixture.source.join(".instance.lock").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&fixture.destination)
                .expect("output root")
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        for name in ["mapping.json", "users.jsonl", "report.json"] {
            assert_eq!(
                fs::metadata(fixture.destination.join(name))
                    .expect("output file")
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
    }
}

#[test]
fn test_prepare_should_require_a_chosen_fallback_without_replacing_finite_quotas() {
    let fixture = Fixture::new(&[("alice", Some("none")), ("bob", Some("1024"))]);
    fixture.files("alice");
    fixture.files("bob");
    let error = prepare::run(fixture.request(None)).expect_err("unlimited needs a policy");
    assert!(error.message.contains("--fallback-quota-gib"));
    assert!(!fixture.destination.exists());

    let report = prepare::run(fixture.request(Some(50))).expect("explicit fallback");
    let mapping = mapping(&fixture.destination.join("mapping.json")).expect("mapping");
    assert_eq!(mapping.users[0].quota, 50 << 30);
    assert_eq!(mapping.users[1].quota, 1024);
    assert_eq!(
        report.preparation.expect("details").fallback_quota_users,
        ["alice"]
    );
}

#[test]
fn test_prepare_should_refuse_ambiguous_names_and_existing_destinations_without_overwriting() {
    let incompatible = Fixture::new(&[("Alice", Some("1 GB"))]);
    incompatible.files("Alice");
    let error = prepare::run(incompatible.request(None)).expect_err("no silent renaming");
    assert!(error.message.contains("mapping manuel"));
    assert!(!incompatible.destination.exists());
    let duplicate = Fixture::new(&[("alice", Some("1 GB")), ("alice", Some("1 GB"))]);
    duplicate.files("alice");
    let error = prepare::run(duplicate.request(None)).expect_err("no duplicate identity");
    assert!(error.message.contains("ambigu"));
    assert!(!duplicate.destination.exists());
    let existing = Fixture::new(&[("alice", Some("1 GB"))]);
    existing.files("alice");
    fs::create_dir(&existing.destination).expect("occupied destination");
    fs::write(existing.destination.join("keep.txt"), b"keep").expect("existing data");
    assert!(prepare::run(existing.request(None)).is_err());
    assert_eq!(
        fs::read(existing.destination.join("keep.txt")).expect("preserved"),
        b"keep"
    );
}

#[test]
fn test_prepare_should_discard_only_its_fresh_output_when_the_inventory_is_invalid() {
    let fixture = Fixture::new(&[("alice", Some("1 GB"))]);
    fixture.files("alice");
    let file = fs::File::create(fixture.source.join("alice/files/old.txt")).expect("source file");
    file.set_modified(std::time::UNIX_EPOCH - std::time::Duration::from_secs(1))
        .expect("invalid source date");
    let error = prepare::run(fixture.request(None)).expect_err("invalid inventory");
    assert!(error.message.contains("1970"));
    assert!(!fixture.destination.exists());
    assert!(fixture.source.join("alice/files/old.txt").exists());
}

#[cfg(unix)]
#[test]
fn test_prepare_should_refuse_linked_user_roots_and_public_credential_exports() {
    use std::os::unix::{fs::PermissionsExt, fs::symlink};
    let fixture = Fixture::new(&[("alice", Some("1 GB"))]);
    let outside = fixture._temporary.path().join("outside");
    fs::create_dir_all(outside.join("files")).expect("outside root");
    symlink(&outside, fixture.source.join("alice")).expect("linked user home");
    let error = prepare::run(fixture.request(None)).expect_err("links are not local data roots");
    assert!(error.message.contains("répertoire ordinaire"));
    assert!(!fixture.destination.exists());
    fs::set_permissions(&fixture.accounts, fs::Permissions::from_mode(0o644))
        .expect("insecure export");
    let error = prepare::run(fixture.request(None)).expect_err("private export required");
    assert!(error.message.contains("privé"));
}
