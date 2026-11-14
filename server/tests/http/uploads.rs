use super::*;

#[tokio::test]
async fn test_browser_chunks_should_announce_limits_and_refuse_publication_over_an_existing_file() {
    let fixture = Fixture::new(64).await;
    assert_eq!(
        fixture
            .send("GET", "/api/v1/upload-limits", "", &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let cookie = fixture.login("alice").await;
    let limits = json_body(
        fixture
            .send("GET", "/api/v1/upload-limits", &cookie, &[], "")
            .await,
    )
    .await;
    assert_eq!(limits, json!({"max_file_bytes": 64, "max_chunks": 10000}));
    let group = "/remote.php/dav/uploads/alice/web-fixture";
    let destination = "/remote.php/dav/files/alice/notes.txt";
    let headers = [
        ("origin", ORIGIN),
        ("x-litecloud-request", "1"),
        ("destination", destination),
        ("oc-total-length", "6"),
    ];
    assert_eq!(
        fixture
            .send("MKCOL", group, &cookie, &[("destination", destination)], "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        fixture
            .send("MKCOL", group, &cookie, &headers, "")
            .await
            .status(),
        StatusCode::CREATED
    );
    for (part, data) in [("00001", "abc"), ("00002", "def")] {
        assert_eq!(
            fixture
                .send("PUT", &format!("{group}/{part}"), &cookie, &headers, data)
                .await
                .status(),
            StatusCode::CREATED
        );
    }
    assert_eq!(
        fixture
            .send(
                "PUT",
                "/api/v1/content?path=notes.txt",
                &cookie,
                &[("origin", ORIGIN), ("x-litecloud-request", "1")],
                "existing"
            )
            .await
            .status(),
        StatusCode::CREATED
    );
    let mut publication = headers.to_vec();
    publication.push(("if-none-match", "*"));
    publication.push(("overwrite", "F"));
    assert_eq!(
        fixture
            .send("MOVE", &format!("{group}/.file"), &cookie, &publication, "")
            .await
            .status(),
        StatusCode::PRECONDITION_FAILED
    );
    assert_eq!(
        bytes(
            fixture
                .send("GET", "/api/v1/content?path=notes.txt", &cookie, &[], "")
                .await
        )
        .await,
        b"existing"
    );
    assert_eq!(
        fixture
            .post("/api/v1/trash", &cookie, json!({"path": "notes.txt"}))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        fixture
            .send("MOVE", &format!("{group}/.file"), &cookie, &publication, "")
            .await
            .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        bytes(
            fixture
                .send("GET", "/api/v1/content?path=notes.txt", &cookie, &[], "")
                .await
        )
        .await,
        b"abcdef"
    );
    assert_eq!(
        fixture
            .send("DELETE", group, &cookie, &headers, "")
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn test_chunk_limit_should_apply_to_the_whole_file_without_an_announced_total() {
    let fixture = Fixture::new(4).await;
    let cookie = fixture.login("alice").await;
    let group = "/remote.php/dav/uploads/alice/web-limits";
    let headers = [
        ("origin", ORIGIN),
        ("x-litecloud-request", "1"),
        ("destination", "/remote.php/dav/files/alice/large.bin"),
    ];
    assert_eq!(
        fixture
            .send("MKCOL", group, &cookie, &headers, "")
            .await
            .status(),
        StatusCode::CREATED
    );
    for (part, content) in [("00001", "abc"), ("00002", "def")] {
        assert_eq!(
            fixture
                .send(
                    "PUT",
                    &format!("{group}/{part}"),
                    &cookie,
                    &headers,
                    content
                )
                .await
                .status(),
            StatusCode::CREATED
        );
    }
    assert_eq!(
        fixture
            .send("MOVE", &format!("{group}/.file"), &cookie, &headers, "")
            .await
            .status(),
        StatusCode::INSUFFICIENT_STORAGE
    );
    assert_eq!(
        fixture
            .send("GET", "/api/v1/content?path=large.bin", &cookie, &[], "")
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        fixture
            .send("DELETE", group, &cookie, &headers, "")
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
}
