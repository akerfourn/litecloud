use std::path::Path;

use super::{inspect, mapping};

pub(super) fn write_mapping(path: &Path, users: serde_json::Value) {
    std::fs::write(
        path,
        serde_json::to_vec(&serde_json::json!({"version": 1, "users": users}))
            .expect("fixture JSON"),
    )
    .expect("mapping fixture");
}

#[test]
fn test_inspect_should_count_only_selected_accounts_without_writing_to_the_source() {
    let fixture = tempfile::tempdir().expect("fixture directory");
    let source = fixture.path().join("nextcloud");
    std::fs::create_dir_all(source.join("old-alice/files/docs/empty")).expect("files fixture");
    std::fs::create_dir_all(source.join("appdata_demo/files")).expect("ignored application data");
    std::fs::create_dir_all(source.join("old-alice/files_trashbin")).expect("ignored trash");
    std::fs::write(source.join(".ncdata"), b"# Nextcloud data directory").expect("marker");
    std::fs::write(source.join("old-alice/files/docs/note.txt"), b"hello")
        .expect("document fixture");
    std::fs::write(source.join("old-alice/files/photo.jpg"), b"1234567").expect("photo fixture");
    std::fs::write(source.join("appdata_demo/files/ignored.txt"), b"ignored")
        .expect("ignored fixture");
    let map = fixture.path().join("mapping.json");
    write_mapping(
        &map,
        serde_json::json!([{"source_user": "old-alice", "username": "alice", "quota": 10}]),
    );
    let before = std::fs::metadata(&source)
        .expect("metadata")
        .modified()
        .expect("date");

    let report = inspect(&source, &map).expect("read-only inventory");

    assert_eq!(report.users.len(), 1);
    assert_eq!(report.totals.files, 2);
    assert_eq!(report.totals.directories, 2);
    assert_eq!(report.totals.bytes, 12);
    assert_eq!(report.quotas_exceeded, 1);
    assert!(report.users[0].quota_exceeded);
    assert_eq!(report.users[0].account.username, "alice");
    assert_eq!(
        std::fs::read(source.join("old-alice/files/docs/note.txt")).expect("source remains"),
        b"hello"
    );
    assert_eq!(
        std::fs::metadata(&source)
            .expect("metadata")
            .modified()
            .expect("date"),
        before
    );
    assert_eq!(
        std::fs::read_dir(&source).expect("unchanged root").count(),
        3
    );
    std::fs::rename(source.join(".ncdata"), source.join(".ocdata")).expect("legacy marker fixture");
    assert!(
        inspect(&source, &map).is_ok(),
        "legacy marker is also supported"
    );
}

#[test]
fn test_inspect_should_reject_ambiguous_mappings_and_detected_encryption() {
    let fixture = tempfile::tempdir().expect("fixture directory");
    let source = fixture.path().join("nextcloud");
    std::fs::create_dir_all(source.join("old-alice/files")).expect("files fixture");
    std::fs::write(source.join(".ncdata"), b"# Nextcloud data directory").expect("marker");
    let map = fixture.path().join("mapping.json");
    let account = serde_json::json!({"source_user": "old-alice", "username": "alice", "quota": 10});
    write_mapping(&map, serde_json::json!([account.clone(), account.clone()]));
    let error = mapping(&map).expect_err("duplicate account must be rejected");
    assert!(error.message.contains("dupliqué"));
    write_mapping(
        &map,
        serde_json::json!([
            {"source_user": "../outside", "username": "alice", "quota": 10}
        ]),
    );
    assert!(
        mapping(&map).is_err(),
        "source paths must be confined to one component"
    );
    write_mapping(&map, serde_json::json!([account]));
    std::fs::create_dir(source.join("old-alice/files_encryption")).expect("key directory fixture");
    let error = inspect(&source, &map).expect_err("encrypted account requires an explicit export");
    assert!(error.message.contains("chiffrement"));
    assert!(!source.join(".instance.lock").exists());
}

#[cfg(unix)]
#[test]
fn test_inspect_should_refuse_links_even_when_they_point_to_readable_files() {
    let fixture = tempfile::tempdir().expect("fixture directory");
    let source = fixture.path().join("nextcloud");
    std::fs::create_dir_all(source.join("alice/files")).expect("files fixture");
    std::fs::write(source.join(".ncdata"), b"# Nextcloud data directory").expect("marker");
    let outside = fixture.path().join("outside.txt");
    std::fs::write(&outside, b"outside fixture").expect("outside fixture");
    std::os::unix::fs::symlink(&outside, source.join("alice/files/link")).expect("link fixture");
    let map = fixture.path().join("mapping.json");
    write_mapping(
        &map,
        serde_json::json!([{"source_user": "alice", "username": "alice", "quota": 10}]),
    );

    let error = inspect(&source, &map).expect_err("links must not be followed");

    assert!(error.message.contains("Liens"));
    assert_eq!(
        std::fs::read(outside).expect("outside remains"),
        b"outside fixture"
    );
}
