use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use litecloud_server::{AppState, Secrets, app, config::Config};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
};
use tempfile::TempDir;
use tower::ServiceExt;
use zeroize::Zeroizing;

const ORIGIN: &str = "http://127.0.0.1:5173";
const PASSWORD: &str = "fixture-password-1234";

#[tokio::test]
async fn test_account_language_should_persist_across_sessions_and_allow_inheritance() {
    let fixture = Fixture::new(100000).await;
    let cookie = fixture.login("alice").await;
    let write = [
        ("origin", ORIGIN),
        ("x-litecloud-request", "1"),
        ("content-type", "application/json"),
    ];
    let endpoint = "/api/v1/auth/language";

    let invalid = fixture
        .send(
            "PATCH",
            endpoint,
            &cookie,
            &write,
            r#"{"preferred_language":"de"}"#,
        )
        .await;
    assert_eq!(invalid.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let missing = fixture.send("PATCH", endpoint, &cookie, &write, "{}").await;
    assert_eq!(missing.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let forbidden = fixture
        .send(
            "PATCH",
            endpoint,
            &cookie,
            &[],
            r#"{"preferred_language":"fr"}"#,
        )
        .await;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
    let saved = fixture
        .send(
            "PATCH",
            endpoint,
            &cookie,
            &write,
            r#"{"preferred_language":"fr"}"#,
        )
        .await;
    assert_eq!(saved.status(), StatusCode::NO_CONTENT);

    let other_session = fixture.login("alice").await;
    let restored = json_body(
        fixture
            .send("GET", "/api/v1/auth/me", &other_session, &[], "")
            .await,
    )
    .await;
    assert_eq!(restored["preferred_language"], "fr");
    let bob = fixture.login("bob").await;
    let other_account =
        json_body(fixture.send("GET", "/api/v1/auth/me", &bob, &[], "").await).await;
    assert_eq!(other_account.get("preferred_language"), Some(&Value::Null));

    let reset = fixture
        .send(
            "PATCH",
            endpoint,
            &other_session,
            &write,
            r#"{"preferred_language":null}"#,
        )
        .await;
    assert_eq!(reset.status(), StatusCode::NO_CONTENT);
    let inherited = json_body(
        fixture
            .send("GET", "/api/v1/auth/me", &cookie, &[], "")
            .await,
    )
    .await;
    assert_eq!(inherited.get("preferred_language"), Some(&Value::Null));
}

#[tokio::test]
async fn test_http_errors_should_follow_each_requests_preferred_language() {
    let fixture = Fixture::new(100000).await;
    for (accept, expected_language, expected_error) in [
        ("", "en", "Authentication required or credentials invalid."),
        (
            "fr-CA,en;q=0.5",
            "fr",
            "Authentification requise ou accès invalide.",
        ),
        (
            "fr;q=0.3,en;q=0.8",
            "en",
            "Authentication required or credentials invalid.",
        ),
        (
            "fr;q=0,es",
            "en",
            "Authentication required or credentials invalid.",
        ),
    ] {
        let response = fixture
            .send(
                "GET",
                "/api/v1/auth/me",
                "",
                &[("accept-language", accept)],
                "",
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(response.headers()["content-language"], expected_language);
        assert_eq!(response.headers()["vary"], "Accept-Language");
        assert_eq!(json_body(response).await["error"], expected_error);
    }
}

#[tokio::test]
async fn test_range_download_should_reject_a_stale_if_match_before_returning_any_file_bytes() {
    let fixture = Fixture::new(100000).await;
    let cookie = fixture.login("alice").await;
    let created = fixture
        .send(
            "PUT",
            "/api/v1/content?path=notes.txt",
            &cookie,
            &[("origin", ORIGIN), ("x-litecloud-request", "1")],
            "original",
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let original = json_body(created).await;
    let etag = format!("\"{}\"", original["etag"].as_str().unwrap());
    let range = fixture
        .send(
            "GET",
            "/api/v1/content?path=notes.txt",
            &cookie,
            &[("if-match", &etag), ("range", "bytes=0-2")],
            "",
        )
        .await;
    assert_eq!(range.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(bytes(range).await, b"ori");
    assert_eq!(
        fixture
            .send(
                "PUT",
                "/api/v1/content?path=notes.txt",
                &cookie,
                &[("origin", ORIGIN), ("x-litecloud-request", "1")],
                "replacement"
            )
            .await
            .status(),
        StatusCode::OK
    );
    let stale = fixture
        .send(
            "GET",
            "/api/v1/content?path=notes.txt",
            &cookie,
            &[("if-match", &etag), ("range", "bytes=3-6")],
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
#[path = "http/authentication.rs"]
mod authentication;
#[path = "http/media.rs"]
mod media;
#[path = "http/mfa.rs"]
mod mfa;
#[path = "http/shares.rs"]
mod shares;
#[path = "http/uploads.rs"]
mod uploads;
struct Fixture {
    state: AppState,
    router: Router,
    now: Arc<AtomicI64>,
    _directory: TempDir,
}

impl Fixture {
    async fn new(maximum: u64) -> Self {
        let directory = tempfile::tempdir().expect("isolated fixture");
        let now = Arc::new(AtomicI64::new(1_800_000_000));
        let clock = now.clone();
        let sequence = Arc::new(AtomicU64::new(1));
        let secrets = Secrets {
            now: Arc::new(move || clock.load(Ordering::SeqCst)),
            random: Arc::new(move || {
                Ok(format!("{:064x}", sequence.fetch_add(1, Ordering::SeqCst)))
            }),
        };
        let config = Config {
            listen_addr: "127.0.0.1:8080".parse().expect("address"),
            web_dir: None,
            data_dir: directory.path().join("private"),
            public_url: ORIGIN.to_owned(),
            max_upload_bytes: maximum,
        };
        let state = AppState::open_with(config, secrets).expect("state");
        for username in ["alice", "bob"] {
            state
                .create_user(
                    username.to_owned(),
                    Zeroizing::new(PASSWORD.to_owned()),
                    10_000_000,
                )
                .await
                .expect("user");
        }
        Self {
            router: app(state.clone()),
            state,
            now,
            _directory: directory,
        }
    }
    async fn send(
        &self,
        method: &str,
        path: &str,
        credential: &str,
        headers: &[(&str, &str)],
        body: impl Into<Body>,
    ) -> Response {
        let mut request = Request::builder().method(method).uri(path);
        if credential.starts_with("Basic ") {
            request = request.header("authorization", credential);
        } else if !credential.is_empty() {
            request = request.header("cookie", credential);
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        self.router
            .clone()
            .oneshot(request.body(body.into()).expect("request"))
            .await
            .expect("response")
    }
    async fn post(&self, path: &str, cookie: &str, body: Value) -> Response {
        self.send(
            "POST",
            path,
            cookie,
            &[
                ("origin", ORIGIN),
                ("x-litecloud-request", "1"),
                ("content-type", "application/json"),
            ],
            body.to_string(),
        )
        .await
    }
    async fn login(&self, username: &str) -> String {
        let response = self
            .post(
                "/api/v1/auth/login",
                "",
                json!({"username":username, "password":PASSWORD}),
            )
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        let cookie = response.headers()["set-cookie"].to_str().expect("cookie");
        assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Lax"));
        cookie.split(';').next().expect("cookie pair").to_owned()
    }
    async fn token(&self, cookie: &str) -> String {
        let token = json_body(
            self.post(
                "/api/v1/auth/tokens",
                cookie,
                json!({"name":"Fixture client"}),
            )
            .await,
        )
        .await;
        format!(
            "Basic {}",
            STANDARD.encode(format!("alice:{}", token["token"].as_str().expect("token")))
        )
    }
}
async fn bytes(response: Response) -> Vec<u8> {
    to_bytes(response.into_body(), 8 * 1024 * 1024)
        .await
        .expect("bounded body")
        .to_vec()
}
async fn json_body(response: Response) -> Value {
    serde_json::from_slice(&bytes(response).await).expect("JSON")
}

#[cfg(unix)]
#[tokio::test]
async fn test_unix_names_should_roundtrip_through_web_and_dav_without_glob_or_xml_interpretation() {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    let fixture = Fixture::new(100_000).await;
    let cookie = fixture.login("alice").await;
    let token = fixture.token(&cookie).await;
    let names = [
        "key_*.png",
        "key_A.png",
        "12:30.txt",
        "a?b|c<d>\"&'.txt",
        "a\\b",
        "CON",
        "name.",
        "name ",
    ];
    for name in names {
        let encoded = utf8_percent_encode(name, NON_ALPHANUMERIC).to_string();
        let dav_path = format!("/remote.php/dav/files/alice/{encoded}");
        let created = fixture
            .send(
                "PUT",
                &dav_path,
                &token,
                &[("if-none-match", "*")],
                name.to_owned(),
            )
            .await;
        assert_eq!(
            created.status(),
            StatusCode::CREATED,
            "literal filename {name:?}"
        );
        let response = fixture
            .send(
                "GET",
                &format!("/api/v1/content?path={encoded}"),
                &cookie,
                &[],
                "",
            )
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(
            response.headers()["content-disposition"]
                .to_str()
                .expect("header")
                .contains(&encoded)
        );
        assert_eq!(
            bytes(response).await,
            name.as_bytes(),
            "wildcards must remain literal"
        );
        assert_eq!(
            bytes(fixture.send("GET", &dav_path, &token, &[], "").await).await,
            name.as_bytes()
        );
    }
    let listing = json_body(
        fixture
            .send("GET", "/api/v1/files?path=", &cookie, &[], "")
            .await,
    )
    .await;
    assert_eq!(listing.as_array().expect("file list").len(), names.len());
    let response = fixture
        .send(
            "PROPFIND",
            "/remote.php/dav/files/alice/",
            &token,
            &[("depth", "1")],
            "",
        )
        .await;
    assert_eq!(response.status(), StatusCode::MULTI_STATUS);
    let xml = String::from_utf8(bytes(response).await).expect("UTF-8 XML");
    let document = roxmltree::Document::parse(&xml).expect("escaped XML names");
    for name in names {
        assert!(document.descendants().any(|node| node.has_tag_name(("DAV:", "displayname")) && node.text() == Some(name)));
    }
    let moved_name = "moved_?:*\\.txt";
    let moved_path = format!(
        "/remote.php/dav/files/alice/{}",
        utf8_percent_encode(moved_name, NON_ALPHANUMERIC)
    );
    assert_eq!(
        fixture
            .send(
                "MOVE",
                "/remote.php/dav/files/alice/key_%2A.png",
                &token,
                &[
                    ("destination", &format!("{ORIGIN}{moved_path}")),
                    ("overwrite", "F")
                ],
                ""
            )
            .await
            .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        bytes(fixture.send("GET", &moved_path, &token, &[], "").await).await,
        b"key_*.png"
    );
    assert_eq!(
        bytes(
            fixture
                .send(
                    "GET",
                    "/remote.php/dav/files/alice/key_A.png",
                    &token,
                    &[],
                    ""
                )
                .await
        )
        .await,
        b"key_A.png"
    );

    // URL parsers normalize raw backslashes before filesystem checks; reject
    // that ambiguity while accepting percent-encoded literal Unix names.
    assert_eq!(
        fixture
            .send(
                "MOVE",
                &moved_path,
                &token,
                &[(
                    "destination",
                    &format!("{ORIGIN}/remote.php/dav/files/alice/a\\b")
                )],
                ""
            )
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        fixture
            .send(
                "MOVE",
                &moved_path,
                &token,
                &[(
                    "destination",
                    &format!("{ORIGIN}/remote.php/dav/files/bob/key_%2A.png")
                )],
                ""
            )
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        fixture
            .send(
                "MOVE",
                &moved_path,
                &token,
                &[(
                    "destination",
                    "https://attacker.invalid/remote.php/dav/files/alice/key_%2A.png"
                )],
                ""
            )
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        bytes(fixture.send("GET", &moved_path, &token, &[], "").await).await,
        b"key_*.png"
    );
}

#[tokio::test]
async fn test_password_should_accept_eight_characters_and_reject_shorter_changes_without_revoking_access()
 {
    let fixture = Fixture::new(100_000).await;
    fixture
        .state
        .create_user(
            "carol".to_owned(),
            Zeroizing::new("testpass".to_owned()),
            10_000,
        )
        .await
        .expect("eight-character password accepted for account creation");
    let response = fixture
        .post(
            "/api/v1/auth/login",
            "",
            json!({"username": "carol", "password": "testpass"}),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response.headers()["set-cookie"]
        .to_str()
        .expect("session cookie")
        .split(';')
        .next()
        .expect("cookie pair")
        .to_owned();

    let rejected = fixture
        .post(
            "/api/v1/auth/password",
            &cookie,
            json!({"current_password": "testpass", "new_password": "short-7"}),
        )
        .await;
    assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    assert!(
        json_body(rejected).await["error"]
            .as_str()
            .expect("validation message")
            .contains("8 characters")
    );
    assert_eq!(
        fixture
            .send("GET", "/api/v1/auth/me", &cookie, &[], "")
            .await
            .status(),
        StatusCode::OK
    );

    let changed = fixture
        .post(
            "/api/v1/auth/password",
            &cookie,
            json!({"current_password": "testpass", "new_password": "new-pass"}),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        fixture
            .send("GET", "/api/v1/auth/me", &cookie, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        fixture
            .post(
                "/api/v1/auth/login",
                "",
                json!({"username": "carol", "password": "new-pass"})
            )
            .await
            .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn test_native_files_should_roundtrip_and_restore_when_authenticated() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    let bob = f.login("bob").await;
    assert_eq!(
        f.post("/api/v1/directories", &alice, json!({"path":"docs"}))
            .await
            .status(),
        StatusCode::CREATED
    );
    let content = vec![42u8; 20_000];
    let response = f
        .send(
            "PUT",
            "/api/v1/content?path=docs%2Fnotes.bin",
            &alice,
            &[
                ("origin", ORIGIN),
                ("x-litecloud-request", "1"),
                ("if-none-match", "*"),
            ],
            content.clone(),
        )
        .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let entry = json_body(response).await;
    assert_eq!(entry["size"], 20_000);
    let response = f
        .send(
            "GET",
            "/api/v1/content?path=docs%2Fnotes.bin",
            &alice,
            &[],
            "",
        )
        .await;
    assert_eq!(
        response.headers()["content-type"],
        "application/octet-stream"
    );
    assert!(
        response.headers()["content-disposition"]
            .to_str()
            .expect("disposition")
            .starts_with("attachment")
    );
    assert_eq!(bytes(response).await, content);
    assert_eq!(
        f.send(
            "GET",
            "/api/v1/content?path=docs%2Fnotes.bin",
            &bob,
            &[],
            ""
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        f.post(
            "/api/v1/move",
            &alice,
            json!({"from":"docs/notes.bin", "to":"docs/renamed.bin"})
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    let listed = json_body(
        f.send("GET", "/api/v1/files?path=docs", &alice, &[], "")
            .await,
    )
    .await;
    assert_eq!(listed[0]["id"], entry["id"], "rename preserves stable ID");
    assert_eq!(
        f.post(
            "/api/v1/copy",
            &alice,
            json!({"from":"docs/renamed.bin", "to":"copy.bin"})
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        f.post("/api/v1/trash", &alice, json!({"path":"docs"}))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    let trash = json_body(f.send("GET", "/api/v1/trash", &alice, &[], "").await).await;
    assert_eq!(trash[0]["path"], "docs");
    assert_eq!(
        f.post(
            "/api/v1/trash/restore",
            &alice,
            json!({"id":trash[0]["id"]})
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        f.send(
            "GET",
            "/api/v1/content?path=docs%2Frenamed.bin",
            &alice,
            &[],
            ""
        )
        .await
        .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn test_dav_head_should_check_collections_without_listing_or_crossing_user_roots() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    let token = f.token(&alice).await;
    assert_eq!(
        f.send("MKCOL", "/remote.php/dav/files/alice/docs", &token, &[], "")
            .await
            .status(),
        StatusCode::CREATED
    );
    let file = "/remote.php/dav/files/alice/docs/private.txt";
    assert_eq!(
        f.send("PUT", file, &token, &[], "secret").await.status(),
        StatusCode::CREATED
    );
    for path in [
        "/remote.php/dav/",
        "/remote.php/dav/files/",
        "/remote.php/webdav/",
        "/remote.php/dav/files/alice/",
        "/remote.php/dav/files/alice/docs/",
    ] {
        let response = f.send("HEAD", path, &token, &[], "").await;
        assert_eq!(response.status(), StatusCode::OK, "collection {path}");
        assert_eq!(response.headers()["content-type"], "httpd/unix-directory");
        assert!(response.headers().contains_key("last-modified"));
        let etag = response.headers()["etag"].to_str().unwrap().to_owned();
        assert!(
            bytes(response).await.is_empty(),
            "HEAD must not enumerate or download contents"
        );
        let unchanged = f
            .send("HEAD", path, &token, &[("if-none-match", &etag)], "")
            .await;
        assert_eq!(unchanged.status(), StatusCode::NOT_MODIFIED);
        assert!(bytes(unchanged).await.is_empty());
    }
    assert_eq!(
        f.send("HEAD", "/remote.php/webdav/", "", &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    for path in [
        "/remote.php/dav/files/bob/",
        "/remote.php/dav/files/alice/missing/",
    ] {
        assert_eq!(
            f.send("HEAD", path, &token, &[], "").await.status(),
            StatusCode::NOT_FOUND
        );
    }
    let response = f.send("HEAD", file, &token, &[], "").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-length"], "6");
    assert!(bytes(response).await.is_empty());
    assert_eq!(
        f.send("GET", file, &token, &[], "").await.status(),
        StatusCode::OK
    );
    assert_eq!(
        f.send("GET", "/remote.php/webdav/", &token, &[], "")
            .await
            .status(),
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn test_login_flow_should_accept_ios_query_polling_without_a_content_type() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    for endpoint in ["/index.php/login/v2", "/login/v2"] {
        let flow = json_body(f.send("POST", endpoint, "", &[], "").await).await;
        let poll = format!(
            "{endpoint}/poll?token={}",
            flow["poll"]["token"].as_str().unwrap()
        );
        let browser = flow["login"]
            .as_str()
            .unwrap()
            .split("#flow=")
            .nth(1)
            .unwrap();
        assert_eq!(
            f.send("POST", &poll, "", &[], "").await.status(),
            StatusCode::NOT_FOUND,
            "the iOS SDK posts an empty body with its token in the query"
        );
        assert_eq!(
            f.post("/api/v1/auth/approve", &alice, json!({"flow": browser}))
                .await
                .status(),
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            f.send("GET", &poll, "", &[], "").await.status(),
            StatusCode::METHOD_NOT_ALLOWED
        );
        let response = f.send("POST", &poll, "", &[], "").await;
        assert_eq!(response.status(), StatusCode::OK);
        let credentials = json_body(response).await;
        assert_eq!(credentials["server"], ORIGIN);
        assert_eq!(credentials["loginName"], "alice");
        let basic = format!(
            "Basic {}",
            STANDARD.encode(format!(
                "alice:{}",
                credentials["appPassword"].as_str().unwrap()
            ))
        );
        assert_eq!(
            f.send("GET", "/ocs/v2.php/cloud/user?format=json", &basic, &[], "")
                .await
                .status(),
            StatusCode::OK,
            "the issued token must authenticate the client"
        );
        assert_eq!(
            f.send("POST", &poll, "", &[], "").await.status(),
            StatusCode::NOT_FOUND
        );
    }
}

#[tokio::test]
async fn test_login_flow_should_reject_ambiguous_poll_tokens_without_consuming_the_grant() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    let flow = json_body(f.send("POST", "/login/v2", "", &[], "").await).await;
    let token = flow["poll"]["token"].as_str().unwrap();
    let browser = flow["login"]
        .as_str()
        .unwrap()
        .split("#flow=")
        .nth(1)
        .unwrap();
    assert_eq!(
        f.post("/api/v1/auth/approve", &alice, json!({"flow": browser}))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    let path = format!("/login/v2/poll?token={token}");
    let form_headers = [(
        "content-type",
        "application/x-www-form-urlencoded; charset=UTF-8",
    )];
    let response = f
        .send("POST", &path, "", &form_headers, "token=other-token")
        .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        json_body(response).await["error"],
        "Missing or ambiguous login parameter."
    );
    let duplicate = format!("{path}&token={token}");
    assert_eq!(
        f.send("POST", &duplicate, "", &[], "").await.status(),
        StatusCode::BAD_REQUEST
    );
    let duplicate_form = format!("token={token}&token={token}");
    assert_eq!(
        f.send("POST", "/login/v2/poll", "", &form_headers, duplicate_form)
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        f.send(
            "POST",
            &path,
            "",
            &[("content-type", "application/json")],
            "{}"
        )
        .await
        .status(),
        StatusCode::UNSUPPORTED_MEDIA_TYPE
    );
    assert_eq!(
        f.send("POST", "/login/v2/poll", "", &[], "").await.status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        f.send("POST", &path, "", &form_headers, format!("token={token}"))
            .await
            .status(),
        StatusCode::OK,
        "invalid requests must neither consume the grant nor issue a token"
    );
    assert_eq!(
        f.send("POST", &path, "", &[], "").await.status(),
        StatusCode::NOT_FOUND
    );
    let count = f
        .state
        .db
        .call(|db| {
            Ok(db.query_row("SELECT COUNT(*) FROM app_tokens", [], |row| {
                row.get::<_, i64>(0)
            })?)
        })
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn test_nextcloud_should_connect_once_and_perform_common_dav_operations() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    assert_eq!(
        json_body(f.send("GET", "/status.php", "", &[], "").await).await["productname"],
        "LiteCloud"
    );
    let flow = json_body(f.send("POST", "/index.php/login/v2", "", &[], "").await).await;
    let poll = format!(
        "token={}",
        flow["poll"]["token"].as_str().expect("poll token")
    );
    assert_eq!(
        f.send(
            "POST",
            "/index.php/login/v2/poll",
            "",
            &[("content-type", "application/x-www-form-urlencoded")],
            poll.clone()
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    let browser = flow["login"]
        .as_str()
        .expect("URL")
        .split("#flow=")
        .nth(1)
        .expect("browser token");
    assert_eq!(
        f.post("/api/v1/auth/approve", &alice, json!({"flow":browser}))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    let credentials = json_body(
        f.send(
            "POST",
            "/index.php/login/v2/poll",
            "",
            &[("content-type", "application/x-www-form-urlencoded")],
            poll.clone(),
        )
        .await,
    )
    .await;
    assert_eq!(credentials["loginName"], "alice");
    assert_eq!(
        f.send(
            "POST",
            "/index.php/login/v2/poll",
            "",
            &[("content-type", "application/x-www-form-urlencoded")],
            poll
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    let basic = format!(
        "Basic {}",
        STANDARD.encode(format!(
            "alice:{}",
            credentials["appPassword"].as_str().expect("token")
        ))
    );
    let root = "/remote.php/dav/files/alice/";
    let user = f
        .send("GET", "/ocs/v2.php/cloud/user?format=json", &basic, &[], "")
        .await;
    assert_eq!(user.status(), StatusCode::OK);
    assert_eq!(json_body(user).await["ocs"]["data"]["id"], "alice");
    assert_eq!(
        f.send("HEAD", root, &basic, &[], "").await.status(),
        StatusCode::OK,
        "Android 35.0.2 checks the DAV root after obtaining the app token and user ID"
    );
    assert_eq!(
        f.send("MKCOL", &format!("{root}docs"), &basic, &[], "")
            .await
            .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        f.send(
            "PUT",
            &format!("{root}docs/hello.txt"),
            &basic,
            &[("if-none-match", "*")],
            "hello world"
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    let response = f.send("PROPFIND", root, &basic, &[("depth", "1")], "<d:propfind xmlns:d=\"DAV:\"><d:prop><d:getetag/><d:resourcetype/><x:unknown xmlns:x=\"urn:test\"/></d:prop></d:propfind>").await;
    assert_eq!(response.status(), StatusCode::MULTI_STATUS);
    let xml = String::from_utf8(bytes(response).await).expect("XML");
    roxmltree::Document::parse(&xml).expect("valid multistatus");
    assert!(xml.contains("404 Not Found") && xml.contains("docs/"));
    let range = f
        .send(
            "GET",
            &format!("{root}docs/hello.txt"),
            &basic,
            &[("range", "bytes=6-10")],
            "",
        )
        .await;
    assert_eq!(range.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(bytes(range).await, b"world");
    let destination = format!("{ORIGIN}{root}moved.txt");
    assert_eq!(
        f.send(
            "MOVE",
            &format!("{root}docs/hello.txt"),
            &basic,
            &[("destination", &destination), ("overwrite", "F")],
            ""
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        f.send(
            "PROPFIND",
            "/remote.php/dav/files/bob/",
            &basic,
            &[("depth", "0")],
            ""
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        f.send("GET", "/ocs/v2.php/cloud/user?format=json", &basic, &[], "")
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        f.send(
            "DELETE",
            "/ocs/v2.php/core/apppassword",
            &basic,
            &[("ocs-apirequest", "true")],
            ""
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        f.send("GET", &format!("{root}moved.txt"), &basic, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn test_chunk_upload_should_assemble_without_exposing_intermediate_files() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    let basic = f.token(&alice).await;
    let group = "/remote.php/dav/uploads/alice/fixture-upload";
    let destination = format!("{ORIGIN}/remote.php/dav/files/alice/assembled.bin");
    assert_eq!(
        f.send("MKCOL", group, &basic, &[("destination", &destination)], "")
            .await
            .status(),
        StatusCode::CREATED
    );
    for (name, content) in [("00002", "second"), ("00001", "first")] {
        assert_eq!(
            f.send(
                "PUT",
                &format!("{group}/{name}"),
                &basic,
                &[("destination", &destination)],
                content
            )
            .await
            .status(),
            StatusCode::CREATED
        );
        if name == "00002" {
            assert_eq!(
                f.send(
                    "MOVE",
                    &format!("{group}/.file"),
                    &basic,
                    &[("destination", &destination)],
                    ""
                )
                .await
                .status(),
                StatusCode::BAD_REQUEST,
                "an upload missing its first chunk must never be published"
            );
        }
    }
    assert_eq!(
        f.send("GET", &format!("{group}/00001"), &basic, &[], "")
            .await
            .status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(
        f.send(
            "MOVE",
            &format!("{group}/.file"),
            &basic,
            &[("destination", &destination), ("oc-total-length", "11")],
            ""
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        bytes(
            f.send(
                "GET",
                "/remote.php/dav/files/alice/assembled.bin",
                &basic,
                &[],
                ""
            )
            .await
        )
        .await,
        b"firstsecond"
    );
}

#[tokio::test]
async fn test_security_should_reject_csrf_traversal_oversize_and_expired_sessions() {
    let f = Fixture::new(32).await;
    let alice = f.login("alice").await;
    assert_eq!(
        f.send(
            "POST",
            "/api/v1/directories",
            &alice,
            &[
                ("content-type", "application/json"),
                ("origin", "https://attacker.invalid")
            ],
            "{\"path\":\"unsafe\"}"
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    for path in ["../outside", "/absolute", "a/../../secret"] {
        assert_eq!(
            f.post("/api/v1/directories", &alice, json!({"path":path}))
                .await
                .status(),
            StatusCode::BAD_REQUEST,
            "reject {path}"
        );
    }
    assert_eq!(
        f.send(
            "PUT",
            "/api/v1/content?path=large.bin",
            &alice,
            &[("origin", ORIGIN), ("x-litecloud-request", "1")],
            vec![0u8; 33]
        )
        .await
        .status(),
        StatusCode::INSUFFICIENT_STORAGE
    );
    assert_eq!(
        f.send("GET", "/api/v1/content?path=large.bin", &alice, &[], "")
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let response = f.send("GET", "/api/v1/auth/me", &alice, &[], "").await;
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    #[cfg(windows)]
    {
        for path in [
            "a\\b",
            "CON",
            "file:secret",
            "key_*.png",
            "a?b",
            "name.",
            "name ",
        ] {
            assert_eq!(
                f.post("/api/v1/directories", &alice, json!({"path":path}))
                    .await
                    .status(),
                StatusCode::BAD_REQUEST
            );
        }
        assert_eq!(
            f.send(
                "PUT",
                "/api/v1/content?path=Case.txt",
                &alice,
                &[("origin", ORIGIN), ("x-litecloud-request", "1")],
                "private"
            )
            .await
            .status(),
            StatusCode::CREATED
        );
        assert_eq!(
            f.post(
                "/api/v1/move",
                &alice,
                json!({"from":"Case.txt", "to":"case.txt", "overwrite":true})
            )
            .await
            .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            bytes(
                f.send("GET", "/api/v1/content?path=Case.txt", &alice, &[], "")
                    .await
            )
            .await,
            b"private"
        );
    }
    f.now.fetch_add(86401, Ordering::SeqCst);
    assert_eq!(
        f.send("GET", "/api/v1/auth/me", &alice, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let (user, _) = f
        .state
        .db
        .user_by_name("alice".to_owned())
        .await
        .expect("lookup")
        .expect("alice");
    assert!(
        !f.state
            .storage
            .user(&user.id)
            .expect("storage")
            .files
            .try_exists("large.bin")
            .expect("existence")
    );
}

#[tokio::test]
async fn test_server_should_serve_frontend_without_exposing_database() {
    let f = Fixture::new(1000).await;
    let mut state = f.state.clone();
    let mut config = (*state.config).clone();
    config.web_dir = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/web"));
    state.config = Arc::new(config);
    let router = app(state);
    for path in ["/", "/profile", "/admin", "/access"] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(path)
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK, "frontend route {path}");
        assert!(
            String::from_utf8(bytes(response).await)
                .expect("html")
                .contains("LiteCloud fixture"),
            "frontend route {path} should return the application shell"
        );
    }
    let response = router
        .oneshot(
            Request::builder()
                .uri("/litecloud.sqlite3")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        json_body(f.send("GET", "/healthz", "", &[], "").await).await,
        json!({"status":"ok"})
    );
}

#[cfg(unix)]
#[tokio::test]
async fn test_storage_should_refuse_symlinks_outside_user_files() {
    let f = Fixture::new(1000).await;
    let alice = f.login("alice").await;
    let (user, _) = f
        .state
        .db
        .user_by_name("alice".to_owned())
        .await
        .expect("lookup")
        .expect("alice");
    std::os::unix::fs::symlink(
        "/etc/passwd",
        f.state
            .config
            .data_dir
            .join("users")
            .join(user.id)
            .join("files/link"),
    )
    .expect("fixture symlink");
    assert_eq!(
        f.send("GET", "/api/v1/content?path=link", &alice, &[], "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn test_replacement_should_preserve_old_bytes_and_revoke_access_after_password_change() {
    let fixture = Fixture::new(1000).await;
    let alice = fixture.login("alice").await;
    let basic = fixture.token(&alice).await;
    let path = "/remote.php/dav/files/alice/version.txt";
    let first = fixture.send("PUT", path, &basic, &[], "original").await;
    assert_eq!(first.status(), StatusCode::CREATED);
    let old_etag = first.headers()["etag"].to_str().expect("etag").to_owned();
    assert_eq!(
        fixture
            .send("PUT", path, &basic, &[("if-match", "\"wrong\"")], "wrong")
            .await
            .status(),
        StatusCode::PRECONDITION_FAILED
    );
    let replaced = fixture
        .send(
            "PUT",
            path,
            &basic,
            &[("if-match", &old_etag), ("x-oc-mtime", "1700000000")],
            "updated!",
        )
        .await;
    assert_eq!(replaced.status(), StatusCode::NO_CONTENT);
    assert_ne!(
        replaced.headers()["etag"].to_str().expect("new etag"),
        old_etag
    );
    let trash = json_body(fixture.send("GET", "/api/v1/trash", &alice, &[], "").await).await;
    assert_eq!(trash[0]["path"], "version.txt");
    assert_eq!(
        fixture
            .post(
                "/api/v1/trash/restore",
                &alice,
                json!({"id":trash[0]["id"]})
            )
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let purge = format!(
        "/api/v1/trash/{}",
        trash[0]["id"].as_str().expect("trash id")
    );
    assert_eq!(
        fixture
            .send(
                "DELETE",
                &purge,
                &alice,
                &[("origin", ORIGIN), ("x-litecloud-request", "1")],
                ""
            )
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bytes(fixture.send("GET", path, &basic, &[], "").await).await,
        b"updated!"
    );
    assert_eq!(
        fixture
            .post(
                "/api/v1/auth/password",
                &alice,
                json!({"current_password":PASSWORD, "new_password":"replacement-password-1234"})
            )
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        fixture.send("GET", path, &basic, &[], "").await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        fixture
            .send("GET", "/api/v1/auth/me", &alice, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn test_quota_should_count_existing_files_and_unapproved_flows_should_expire() {
    let fixture = Fixture::new(1000).await;
    let alice = fixture.login("alice").await;
    fixture
        .state
        .db
        .call(|db| {
            db.execute("UPDATE users SET quota = 64 WHERE username = 'alice'", [])?;
            Ok(())
        })
        .await
        .expect("small fixture quota");
    for path in ["one.bin", "two.bin"] {
        let url = format!("/api/v1/content?path={path}");
        assert_eq!(
            fixture
                .send(
                    "PUT",
                    &url,
                    &alice,
                    &[("origin", ORIGIN), ("x-litecloud-request", "1")],
                    vec![0u8; 32]
                )
                .await
                .status(),
            StatusCode::CREATED
        );
    }
    assert_eq!(
        fixture
            .send(
                "PUT",
                "/api/v1/content?path=overflow.bin",
                &alice,
                &[("origin", ORIGIN), ("x-litecloud-request", "1")],
                "x"
            )
            .await
            .status(),
        StatusCode::INSUFFICIENT_STORAGE
    );
    let flow = json_body(
        fixture
            .send("POST", "/index.php/login/v2", "", &[], "")
            .await,
    )
    .await;
    let browser = flow["login"]
        .as_str()
        .expect("URL")
        .split("#flow=")
        .nth(1)
        .expect("browser token");
    fixture.now.fetch_add(1201, Ordering::SeqCst);
    assert_eq!(
        fixture
            .post("/api/v1/auth/approve", &alice, json!({"flow":browser}))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn test_server_should_bound_pending_work_and_clean_interrupted_uploads() {
    let fixture = Fixture::new(1000).await;
    let alice = fixture.login("alice").await;
    let disk_slots = fixture
        .state
        .filesystem
        .acquire_many(8)
        .await
        .expect("reserve disk budget");
    assert_eq!(
        fixture
            .send("GET", "/api/v1/files", &alice, &[], "")
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    drop(disk_slots);

    let mutation_slots = fixture
        .state
        .pending_mutations
        .acquire_many(8)
        .await
        .expect("reserve mutation budget");
    assert_eq!(
        fixture
            .post("/api/v1/directories", &alice, json!({"path":"busy"}))
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    drop(mutation_slots);

    let interrupted = Body::from_stream(futures_util::stream::iter([
        Ok(axum::body::Bytes::from_static(b"incomplete")),
        Err(std::io::Error::other("fixture disconnect")),
    ]));
    assert_eq!(
        fixture
            .send(
                "PUT",
                "/api/v1/content?path=interrupted.bin",
                &alice,
                &[("origin", ORIGIN), ("x-litecloud-request", "1")],
                interrupted
            )
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    let _uploads = fixture
        .state
        .uploads
        .acquire_many(2)
        .await
        .expect("cleanup finished");
    let (user, _) = fixture
        .state
        .db
        .user_by_name("alice".to_owned())
        .await
        .expect("lookup")
        .expect("user");
    assert_eq!(
        fixture
            .state
            .storage
            .user(&user.id)
            .expect("storage")
            .temporary
            .entries()
            .expect("temporary directory")
            .count(),
        0
    );
    assert_eq!(
        fixture
            .send(
                "GET",
                "/api/v1/content?path=interrupted.bin",
                &alice,
                &[],
                ""
            )
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
}

async fn root_etag(fixture: &Fixture, credential: &str) -> String {
    let response = fixture
        .send(
            "PROPFIND",
            "/remote.php/dav/files/alice/",
            credential,
            &[("depth", "0")],
            "",
        )
        .await;
    assert_eq!(response.status(), StatusCode::MULTI_STATUS);
    let xml = String::from_utf8(bytes(response).await).expect("UTF-8 XML");
    let document = roxmltree::Document::parse(&xml).expect("DAV document");
    document
        .descendants()
        .find(|node| node.has_tag_name(("DAV:", "getetag")))
        .and_then(|node| node.text())
        .expect("root ETag")
        .to_owned()
}

#[tokio::test]
async fn test_concurrent_updates_should_publish_one_version_when_both_clients_match_the_old_etag() {
    let fixture = Fixture::new(1000).await;
    let alice = fixture.login("alice").await;
    let basic = fixture.token(&alice).await;
    let path = "/remote.php/dav/files/alice/notes.txt";
    let created = fixture.send("PUT", path, &basic, &[], "original").await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let etag = created.headers()["etag"]
        .to_str()
        .expect("initial ETag")
        .to_owned();
    let id: i64 = created.headers()["oc-fileid"]
        .to_str()
        .expect("file id")
        .parse()
        .expect("numeric id");
    let conditions = [("if-match", etag.as_str())];

    let (first, second) = tokio::join!(
        fixture.send("PUT", path, &basic, &conditions, "first"),
        fixture.send("PUT", path, &basic, &conditions, "second"),
    );
    let mut statuses = [first.status().as_u16(), second.status().as_u16()];
    statuses.sort_unstable();
    assert_eq!(
        statuses,
        [204, 412],
        "a competing stale update must never overwrite the winner"
    );
    let expected = if first.status() == StatusCode::NO_CONTENT {
        b"first".as_slice()
    } else {
        b"second".as_slice()
    };
    assert_eq!(
        bytes(fixture.send("GET", path, &basic, &[], "").await).await,
        expected
    );
    let entries = json_body(fixture.send("GET", "/api/v1/files", &alice, &[], "").await).await;
    assert_eq!(
        entries[0]["id"], id,
        "replacing content preserves the file identity"
    );
    let archived = json_body(fixture.send("GET", "/api/v1/trash", &alice, &[], "").await).await;
    assert_eq!(archived.as_array().expect("trash").len(), 1);
    assert_eq!(archived[0]["path"], "notes.txt");

    assert_eq!(
        fixture
            .send(
                "DELETE",
                "/remote.php/dav/files/alice/missing.txt",
                &basic,
                &[],
                ""
            )
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let (user, _) = fixture
        .state
        .db
        .user_by_name("alice".to_owned())
        .await
        .expect("lookup")
        .expect("user");
    let storage = fixture.state.storage.user(&user.id).expect("storage");
    assert_eq!(
        storage.trash.entries().expect("archive directory").count(),
        2,
        "a failed delete must not leave an orphan manifest beside the one complete archive"
    );
    assert_eq!(
        storage
            .temporary
            .entries()
            .expect("staging directory")
            .count(),
        0
    );
}

#[tokio::test]
async fn test_restore_should_invalidate_the_parent_when_index_cleanup_fails_after_publication() {
    let fixture = Fixture::new(1000).await;
    let alice = fixture.login("alice").await;
    let basic = fixture.token(&alice).await;
    let path = "/remote.php/dav/files/alice/restore.txt";
    assert_eq!(
        fixture
            .send("PUT", path, &basic, &[], "original")
            .await
            .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        fixture.send("DELETE", path, &basic, &[], "").await.status(),
        StatusCode::NO_CONTENT
    );
    let archived = json_body(fixture.send("GET", "/api/v1/trash", &alice, &[], "").await).await;
    let before = root_etag(&fixture, &basic).await;
    fixture
        .state
        .db
        .call(|db| {
            db.execute_batch(
                "INSERT INTO entries(user_id, path, is_directory, size, modified, etag)
             SELECT id, 'restore.txt', 0, 8, 0, 'stale' FROM users WHERE username = 'alice';
             CREATE TRIGGER fixture_reject_cleanup BEFORE DELETE ON entries
             WHEN OLD.path = 'restore.txt'
             BEGIN SELECT RAISE(ABORT, 'controlled post-publication failure'); END;",
            )?;
            Ok(())
        })
        .await
        .expect("controlled index failure fixture");

    let response = fixture
        .post(
            "/api/v1/trash/restore",
            &alice,
            json!({"id":archived[0]["id"]}),
        )
        .await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_ne!(
        root_etag(&fixture, &basic).await,
        before,
        "published content must remain visible to synchronization after an index failure"
    );
    assert_eq!(
        bytes(fixture.send("GET", path, &basic, &[], "").await).await,
        b"original"
    );
}
