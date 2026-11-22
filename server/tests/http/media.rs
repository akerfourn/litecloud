use super::*;

#[tokio::test]
async fn test_media_should_stream_authenticated_ranges_and_keep_download_headers_separate() {
    let fixture = Fixture::new(100000).await;
    let cookie = fixture.login("alice").await;
    let upload = fixture
        .send(
            "PUT",
            "/api/v1/content?path=recording.WAV",
            &cookie,
            &[("origin", ORIGIN), ("x-litecloud-request", "1")],
            "original-audio",
        )
        .await;
    assert_eq!(upload.status(), StatusCode::CREATED);
    let entry = json_body(upload).await;
    let url = format!(
        "/api/v1/media?path=recording.WAV&etag={}",
        entry["etag"].as_str().unwrap()
    );

    let response = fixture
        .send("GET", &url, &cookie, &[("range", "bytes=0-2")], "")
        .await;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(response.headers()["content-type"], "audio/wav");
    assert_eq!(response.headers()["content-disposition"], "inline");
    assert_eq!(response.headers()["accept-ranges"], "bytes");
    assert_eq!(response.headers()["content-range"], "bytes 0-2/14");
    assert_eq!(response.headers()["content-length"], "3");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert!(
        response.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("media-src 'self'")
    );
    assert_eq!(bytes(response).await, b"ori");

    let head = fixture.send("HEAD", &url, &cookie, &[], "").await;
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(head.headers()["content-length"], "14");
    assert!(bytes(head).await.is_empty());
    let suffix = fixture
        .send("GET", &url, &cookie, &[("range", "bytes=-5")], "")
        .await;
    assert_eq!(suffix.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(bytes(suffix).await, b"audio");
    let download = fixture
        .send(
            "GET",
            "/api/v1/content?path=recording.WAV",
            &cookie,
            &[],
            "",
        )
        .await;
    assert_eq!(
        download.headers()["content-type"],
        "application/octet-stream"
    );
    assert!(
        download.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("attachment;")
    );
}

#[tokio::test]
async fn test_media_should_reject_anonymous_access_other_users_and_non_media_files() {
    let fixture = Fixture::new(100000).await;
    let alice = fixture.login("alice").await;
    let bob = fixture.login("bob").await;
    let upload = fixture
        .send(
            "PUT",
            "/api/v1/content?path=private.mp4",
            &alice,
            &[("origin", ORIGIN), ("x-litecloud-request", "1")],
            "private-video",
        )
        .await;
    let entry = json_body(upload).await;
    let url = format!(
        "/api/v1/media?path=private.mp4&etag={}",
        entry["etag"].as_str().unwrap()
    );
    assert_eq!(
        fixture.send("GET", &url, "", &[], "").await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        fixture.send("GET", &url, &bob, &[], "").await.status(),
        StatusCode::NOT_FOUND
    );
    let refused = fixture
        .send(
            "GET",
            "/api/v1/media?path=page.html&etag=abc123",
            &alice,
            &[],
            "",
        )
        .await;
    assert_eq!(refused.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert!(
        String::from_utf8(bytes(refused).await)
            .unwrap()
            .contains("not a supported media type")
    );
    assert_eq!(
        fixture
            .send(
                "GET",
                "/api/v1/media?path=private.mp4&etag=%2A",
                &alice,
                &[],
                ""
            )
            .await
            .status(),
        StatusCode::BAD_REQUEST,
    );
}

#[tokio::test]
async fn test_media_should_reject_changed_files_even_when_the_client_supplies_a_wildcard_header() {
    let fixture = Fixture::new(100000).await;
    let cookie = fixture.login("alice").await;
    let upload = fixture
        .send(
            "PUT",
            "/api/v1/content?path=video.mp4",
            &cookie,
            &[("origin", ORIGIN), ("x-litecloud-request", "1")],
            "original",
        )
        .await;
    let entry = json_body(upload).await;
    let url = format!(
        "/api/v1/media?path=video.mp4&etag={}",
        entry["etag"].as_str().unwrap()
    );
    let replacement = fixture
        .send(
            "PUT",
            "/api/v1/content?path=video.mp4",
            &cookie,
            &[("origin", ORIGIN), ("x-litecloud-request", "1")],
            "different version",
        )
        .await;
    assert_eq!(replacement.status(), StatusCode::OK);

    let stale = fixture
        .send(
            "GET",
            &url,
            &cookie,
            &[("range", "bytes=0-2"), ("if-match", "*")],
            "",
        )
        .await;
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);
    assert!(
        String::from_utf8(bytes(stale).await)
            .unwrap()
            .contains("The file changed")
    );
}
