use super::*;

const SHARES: &str = "/api/v1/shares";
const OPEN: &str = "/api/v1/public-shares/open";
const WRITE: &[(&str, &str)] = &[
    ("origin", ORIGIN),
    ("x-litecloud-request", "1"),
    ("content-type", "application/json"),
];

async fn upload(f: &Fixture, cookie: &str, path: &str, body: &str) {
    assert_eq!(
        f.send(
            "PUT",
            &format!("/api/v1/content?path={path}"),
            cookie,
            WRITE,
            body.to_owned()
        )
        .await
        .status(),
        StatusCode::CREATED
    );
}

async fn issued(f: &Fixture, cookie: &str, input: Value) -> Value {
    let response = f.post(SHARES, cookie, input).await;
    let status = response.status();
    let body = json_body(response).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body
}

fn token(share: &Value) -> String {
    let url = url::Url::parse(share["url"].as_str().unwrap()).unwrap();
    assert!(url.query().is_none());
    assert_eq!(url.path(), "/s");
    url.fragment()
        .unwrap()
        .strip_prefix("token=")
        .unwrap()
        .to_owned()
}

async fn open(f: &Fixture, share: &Value, password: Option<&str>) -> Response {
    let mut input = json!({"token": token(share)});
    if let Some(password) = password {
        input["password"] = json!(password);
    }
    f.post(OPEN, "", input).await
}

async fn unlock(f: &Fixture, share: &Value, password: Option<&str>) -> (String, Value) {
    let response = open(f, share, password).await;
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    (cookie, json_body(response).await)
}

fn content(info: &Value) -> String {
    format!(
        "/api/v1/public-shares/{}/content?etag={}",
        info["id"],
        info["entry"]["etag"].as_str().unwrap()
    )
}

#[tokio::test]
async fn test_public_share_should_hide_protected_metadata_and_grant_only_streamed_file_access() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    upload(&f, &alice, "private.txt", "private fixture bytes").await;
    let share = issued(
        &f,
        &alice,
        json!({"path":"private.txt", "password": PASSWORD}),
    )
    .await;
    let locked = open(&f, &share, None).await;
    assert!(!locked.headers().contains_key("set-cookie"));
    assert_eq!(json_body(locked).await, json!({"password_required":true}));
    assert_eq!(
        open(&f, &share, Some("incorrect")).await.status(),
        StatusCode::FORBIDDEN
    );
    let response = open(&f, &share, Some(PASSWORD)).await;
    let header = response.headers()["set-cookie"].to_str().unwrap();
    assert!(header.contains("HttpOnly") && header.contains("SameSite=Strict"));
    assert!(header.contains(&format!("Path=/api/v1/public-shares/{}/", share["id"])));
    let cookie = header.split(';').next().unwrap().to_owned();
    let info = json_body(response).await;
    assert_eq!(info["entry"]["path"], "private.txt");
    let url = content(&info);
    assert_eq!(
        f.send("GET", &url, "", &[], "").await.status(),
        StatusCode::FORBIDDEN
    );
    let range = f
        .send("GET", &url, &cookie, &[("range", "bytes=0-6")], "")
        .await;
    assert_eq!(range.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(range.headers()["cache-control"], "no-store");
    assert_eq!(bytes(range).await, b"private");
    assert_eq!(
        f.send("GET", "/api/v1/content?path=private.txt", &cookie, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.send("GET", &url, &format!("{cookie}; {cookie}"), &[], "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let other = issued(&f, &alice, json!({"path":"private.txt"})).await;
    let wrong = url.replace(
        &format!("/{}/content", share["id"]),
        &format!("/{}/content", other["id"]),
    );
    assert_eq!(
        f.send("GET", &wrong, &cookie, &[], "").await.status(),
        StatusCode::FORBIDDEN
    );
    let secret = token(&share);
    let stored: (String, String, String) = f.state.db.call(|db| Ok(db.query_row(
        "SELECT token_hash, token_secret, password_hash FROM public_shares WHERE password_hash IS NOT NULL", [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?)).await.unwrap();
    assert!(!stored.0.contains(&secret) && !stored.1.contains(&secret));
    assert!(stored.2.starts_with("$argon2id$") && !stored.2.contains(PASSWORD));
    let listed = json_body(f.send("GET", SHARES, &alice, &[], "").await).await;
    assert_eq!(
        listed[1]["url"], share["url"],
        "the owner can copy an existing link again"
    );
}

#[tokio::test]
async fn test_public_share_should_apply_independent_start_and_end_bounds_using_server_time() {
    let f = Fixture::new(100_000).await;
    let cookie = f.login("alice").await;
    upload(&f, &cookie, "notes.txt", "fixture").await;
    let now = f.now.load(Ordering::SeqCst);
    let unlimited = issued(&f, &cookie, json!({"path":"notes.txt"})).await;
    let scheduled = issued(&f, &cookie, json!({"path":"notes.txt", "starts_at":now+60})).await;
    let ending = issued(
        &f,
        &cookie,
        json!({"path":"notes.txt", "expires_at":now+120}),
    )
    .await;
    assert_eq!(open(&f, &scheduled, None).await.status(), StatusCode::GONE);
    let (grant, info) = unlock(&f, &ending, None).await;
    f.now.store(now + 60, Ordering::SeqCst);
    assert_eq!(open(&f, &scheduled, None).await.status(), StatusCode::OK);
    f.now.store(now + 120, Ordering::SeqCst);
    assert_eq!(open(&f, &ending, None).await.status(), StatusCode::GONE);
    assert_eq!(
        f.send(
            "GET",
            &content(&info),
            &grant,
            &[("range", "bytes=0-1")],
            ""
        )
        .await
        .status(),
        StatusCode::GONE
    );
    assert_eq!(open(&f, &unlimited, None).await.status(), StatusCode::OK);
    assert_eq!(
        f.post(
            SHARES,
            &cookie,
            json!({"path":"notes.txt", "starts_at":now+10,"expires_at":now})
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn test_public_downloads_should_leave_capacity_for_private_access_and_release_cancelled_streams()
 {
    let f = Fixture::new(100_000).await;
    let cookie = f.login("alice").await;
    upload(&f, &cookie, "notes.txt", "bounded fixture").await;
    let share = issued(&f, &cookie, json!({"path":"notes.txt"})).await;
    let (grant, info) = unlock(&f, &share, None).await;
    let path = content(&info);
    let mut held = Vec::new();
    for _ in 0..4 {
        let response = f.send("GET", &path, &grant, &[], "").await;
        assert_eq!(response.status(), StatusCode::OK);
        held.push(response);
    }
    assert_eq!(
        f.send("GET", &path, &grant, &[], "").await.status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let private = f
        .send("GET", "/api/v1/content?path=notes.txt", &cookie, &[], "")
        .await;
    assert_eq!(private.status(), StatusCode::OK);
    assert_eq!(bytes(private).await, b"bounded fixture");
    drop(held);
    assert_eq!(
        f.send("GET", &path, &grant, &[], "").await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn test_share_update_should_keep_the_link_and_revoke_grants_when_password_or_dates_change() {
    let f = Fixture::new(100_000).await;
    let cookie = f.login("alice").await;
    upload(&f, &cookie, "notes.txt", "fixture").await;
    let share = issued(&f, &cookie, json!({"path":"notes.txt"})).await;
    let (grant, info) = unlock(&f, &share, None).await;
    let path = format!("{SHARES}/{}", share["id"]);
    let updated = f
        .send(
            "PUT",
            &path,
            &cookie,
            WRITE,
            json!({"password": PASSWORD, "starts_at":null,"expires_at":null}).to_string(),
        )
        .await;
    assert_eq!(updated.status(), StatusCode::OK);
    assert_eq!(json_body(updated).await["url"], share["url"]);
    assert_eq!(
        f.send("GET", &content(&info), &grant, &[], "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        json_body(open(&f, &share, None).await).await["password_required"],
        true
    );
    let kept = f
        .send(
            "PUT",
            &path,
            &cookie,
            WRITE,
            json!({"starts_at":null,"expires_at":null}).to_string(),
        )
        .await;
    assert_eq!(json_body(kept).await["password_protected"], true);
    let (grant, info) = unlock(&f, &share, Some(PASSWORD)).await;
    assert_eq!(
        f.send("DELETE", &path, &cookie, WRITE, "").await.status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        f.send("GET", &content(&info), &grant, &[], "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(open(&f, &share, None).await.status(), StatusCode::GONE);
}

#[tokio::test]
async fn test_share_identity_should_follow_moves_but_never_expose_a_recreated_file_or_copy() {
    let f = Fixture::new(100_000).await;
    let cookie = f.login("alice").await;
    upload(&f, &cookie, "notes.txt", "shared fixture").await;
    let share = issued(&f, &cookie, json!({"path":"notes.txt"})).await;
    let files = json_body(f.send("GET", "/api/v1/files", &cookie, &[], "").await).await;
    assert_eq!(files[0]["shared"], true);
    assert_eq!(
        f.post(
            "/api/v1/copy",
            &cookie,
            json!({"from":"notes.txt","to":"copy.txt"})
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        f.post(
            "/api/v1/move",
            &cookie,
            json!({"from":"notes.txt","to":"renamed.txt"})
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    let (_, info) = unlock(&f, &share, None).await;
    assert_eq!(info["entry"]["name"], "renamed.txt");
    assert_eq!(
        f.post(
            "/api/v1/move",
            &cookie,
            json!({"from":"renamed.txt","to":"copy.txt"})
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        open(&f, &share, None).await.status(),
        StatusCode::OK,
        "a rejected collision must not suspend the source share"
    );
    let files = json_body(f.send("GET", "/api/v1/files", &cookie, &[], "").await).await;
    assert_eq!(
        files
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["name"] == "copy.txt")
            .unwrap()["shared"],
        false
    );
    assert_eq!(
        f.post("/api/v1/trash", &cookie, json!({"path":"renamed.txt"}))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    upload(&f, &cookie, "renamed.txt", "unrelated private fixture").await;
    assert_eq!(open(&f, &share, None).await.status(), StatusCode::GONE);
    assert_eq!(
        json_body(f.send("GET", SHARES, &cookie, &[], "").await).await,
        json!([])
    );
}

#[tokio::test]
async fn test_shares_should_enforce_ownership_browser_origin_and_separate_app_credentials() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    let bob = f.login("bob").await;
    upload(&f, &alice, "notes.txt", "alice fixture").await;
    let share = issued(&f, &alice, json!({"path":"notes.txt"})).await;
    let id_path = format!("{SHARES}/{}", share["id"]);
    assert_eq!(
        f.send("DELETE", &id_path, &bob, WRITE, "").await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        f.send("PUT", &id_path, &bob, WRITE, "{}").await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        json_body(f.send("GET", SHARES, &bob, &[], "").await).await,
        json!([])
    );
    let app = f.token(&alice).await;
    assert_eq!(
        f.send("GET", SHARES, &app, &[], "").await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.send(
            "POST",
            SHARES,
            &alice,
            &[("content-type", "application/json")],
            "{\"path\":\"notes.txt\"}"
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        f.post(SHARES, &alice, json!({"path":"../notes.txt"}))
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        f.post(
            SHARES,
            &alice,
            json!({"path":"notes.txt", "entry_id": share["entry_id"]})
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        f.send(
            "POST",
            OPEN,
            "",
            &[("content-type", "application/json")],
            json!({"token": token(&share)}).to_string()
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn test_interrupted_move_should_never_resume_an_old_link_for_a_recreated_private_file() {
    let f = Fixture::new(100_000).await;
    let cookie = f.login("alice").await;
    upload(&f, &cookie, "notes.txt", "original shared bytes").await;
    let share = issued(&f, &cookie, json!({"path":"notes.txt"})).await;
    let (grant, info) = unlock(&f, &share, None).await;
    f.state
        .db
        .call(|db| {
            db.execute_batch(
                "CREATE TRIGGER fail_share_move BEFORE UPDATE OF path ON entries
            WHEN OLD.path = 'notes.txt' BEGIN SELECT RAISE(FAIL, 'synthetic index failure'); END;",
            )?;
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        f.post(
            "/api/v1/move",
            &cookie,
            json!({"from":"notes.txt","to":"renamed.txt"})
        )
        .await
        .status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    let user = f
        .state
        .db
        .user_by_name("alice".to_owned())
        .await
        .unwrap()
        .unwrap()
        .0;
    assert_eq!(
        f.state
            .storage
            .user(&user.id)
            .unwrap()
            .files
            .read("renamed.txt")
            .unwrap(),
        b"original shared bytes"
    );
    f.state
        .db
        .call(|db| {
            db.execute_batch("DROP TRIGGER fail_share_move")?;
            Ok(())
        })
        .await
        .unwrap();
    upload(&f, &cookie, "notes.txt", "unrelated private bytes").await;
    assert_eq!(open(&f, &share, None).await.status(), StatusCode::GONE);
    assert_eq!(
        f.send("GET", &content(&info), &grant, &[], "")
            .await
            .status(),
        StatusCode::GONE
    );
    assert_eq!(
        f.post(
            "/api/v1/move",
            &cookie,
            json!({"from":"notes.txt","to":"private-again.txt"})
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        open(&f, &share, None).await.status(),
        StatusCode::GONE,
        "later successful moves must not revive an earlier suspension"
    );
    let list = json_body(f.send("GET", SHARES, &cookie, &[], "").await).await;
    assert_eq!(list[0]["status"], "suspended");
    let path = format!("{SHARES}/{}", share["id"]);
    let edited = f.send("PUT", &path, &cookie, WRITE, "{}").await;
    assert_eq!(json_body(edited).await["status"], "suspended");
}

#[tokio::test]
async fn test_trash_should_revoke_links_before_a_failed_index_cleanup_can_leave_a_reusable_identity()
 {
    let f = Fixture::new(100_000).await;
    let cookie = f.login("alice").await;
    upload(&f, &cookie, "notes.txt", "shared fixture").await;
    let share = issued(&f, &cookie, json!({"path":"notes.txt"})).await;
    f.state
        .db
        .call(|db| {
            db.execute_batch(
                "CREATE TRIGGER fail_share_delete BEFORE DELETE ON entries
            WHEN OLD.path = 'notes.txt' BEGIN SELECT RAISE(FAIL, 'synthetic index failure'); END;",
            )?;
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        f.post("/api/v1/trash", &cookie, json!({"path":"notes.txt"}))
            .await
            .status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    f.state
        .db
        .call(|db| {
            db.execute_batch("DROP TRIGGER fail_share_delete")?;
            Ok(())
        })
        .await
        .unwrap();
    upload(&f, &cookie, "notes.txt", "unrelated private fixture").await;
    assert_eq!(open(&f, &share, None).await.status(), StatusCode::GONE);
    assert_eq!(
        json_body(f.send("GET", SHARES, &cookie, &[], "").await).await,
        json!([])
    );
}

#[tokio::test]
async fn test_protected_share_should_bound_password_work_and_persist_failed_attempts() {
    let f = Fixture::new(100_000).await;
    let cookie = f.login("alice").await;
    upload(&f, &cookie, "notes.txt", "fixture").await;
    let share = issued(&f, &cookie, json!({"path":"notes.txt","password":PASSWORD})).await;
    let permit = f.state.passwords.clone().acquire_owned().await.unwrap();
    assert_eq!(
        open(&f, &share, Some(PASSWORD)).await.status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    drop(permit);
    for _ in 0..5 {
        assert_eq!(
            open(&f, &share, Some("wrong")).await.status(),
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(
        open(&f, &share, Some(PASSWORD)).await.status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    f.now.fetch_add(60, Ordering::SeqCst);
    assert_eq!(
        open(&f, &share, Some(PASSWORD)).await.status(),
        StatusCode::OK
    );
    let path = format!("{SHARES}/{}", share["id"]);
    let cleared = f
        .send("PUT", &path, &cookie, WRITE, "{\"password\":\"\"}")
        .await;
    assert_eq!(json_body(cleared).await["password_protected"], false);
    assert_eq!(open(&f, &share, None).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_password_replacement_should_revoke_delegated_share_access_without_touching_the_file()
{
    let f = Fixture::new(100_000).await;
    let cookie = f.login("alice").await;
    upload(&f, &cookie, "notes.txt", "private fixture").await;
    let share = issued(&f, &cookie, json!({"path":"notes.txt"})).await;
    let (grant, info) = unlock(&f, &share, None).await;
    assert_eq!(
        f.post(
            "/api/v1/auth/password",
            &cookie,
            json!({"current_password":PASSWORD, "new_password":"new-fixture-password"})
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(open(&f, &share, None).await.status(), StatusCode::GONE);
    assert_eq!(
        f.send("GET", &content(&info), &grant, &[], "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let user = f
        .state
        .db
        .user_by_name("alice".to_owned())
        .await
        .unwrap()
        .unwrap()
        .0;
    assert_eq!(
        f.state
            .storage
            .user(&user.id)
            .unwrap()
            .files
            .read("notes.txt")
            .unwrap(),
        b"private fixture"
    );
}

#[tokio::test]
async fn test_ocs_shares_should_roundtrip_public_links_with_app_tokens_and_reject_write_permissions()
 {
    let f = Fixture::new(100_000).await;
    let cookie = f.login("alice").await;
    upload(&f, &cookie, "notes.txt", "fixture").await;
    let app = f.token(&cookie).await;
    let endpoint = "/ocs/v2.php/apps/files_sharing/api/v1/shares?format=json";
    let headers = [
        ("ocs-apirequest", "true"),
        ("content-type", "application/x-www-form-urlencoded"),
    ];
    let response = f
        .send(
            "POST",
            endpoint,
            &app,
            &headers,
            "path=%2Fnotes.txt&shareType=3&permissions=1&expireDate=2030-04-01",
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    let data = json_body(response).await["ocs"]["data"].clone();
    assert_eq!(data["permissions"], 1);
    assert_eq!(data["share_type"], 3);
    assert!(data["url"].as_str().unwrap().contains("/s#token="));
    assert_eq!(data["expiration"], "2030-04-01 00:00:00");
    let properties = f.send("PROPFIND", "/remote.php/dav/files/alice/notes.txt", &app, &[("depth", "0")],
        "<d:propfind xmlns:d=\"DAV:\" xmlns:oc=\"http://owncloud.org/ns\"><d:prop><oc:share-types/><oc:permissions/></d:prop></d:propfind>").await;
    assert_eq!(properties.status(), StatusCode::MULTI_STATUS);
    let xml = String::from_utf8(bytes(properties).await).unwrap();
    let document = roxmltree::Document::parse(&xml).unwrap();
    assert!(document.descendants().any(|node| {
        node.has_tag_name(("http://owncloud.org/ns", "share-type")) && node.text() == Some("3")
    }));
    assert!(document.descendants().any(|node| {
        node.has_tag_name(("http://owncloud.org/ns", "permissions"))
            && node.text().unwrap().contains('S')
    }));
    let url = format!(
        "/ocs/v2.php/apps/files_sharing/api/v1/shares/{}?format=json",
        data["id"].as_str().unwrap()
    );
    let changed = f
        .send(
            "PUT",
            &url,
            &app,
            &headers,
            "password=fixture-password&expireDate=",
        )
        .await;
    let changed = json_body(changed).await;
    assert_eq!(changed["ocs"]["data"]["password"], "redacted");
    assert!(changed["ocs"]["data"]["expiration"].is_null());
    assert_eq!(
        f.send(
            "POST",
            endpoint,
            &app,
            &headers,
            "path=notes.txt&shareType=3&permissions=31"
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        f.send(
            "POST",
            endpoint,
            &app,
            &headers,
            "path=notes.txt&shareType=3&expireDate=2030-02-30"
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        f.send("DELETE", &url, &app, &headers, "").await.status(),
        StatusCode::OK
    );
    let list = json_body(f.send("GET", endpoint, &app, &headers, "").await).await;
    assert_eq!(list["ocs"]["data"], json!([]));
}
