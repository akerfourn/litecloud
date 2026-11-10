use super::*;
use totp_rs::{Builder, Secret};

#[path = "mfa/account_links.rs"]
mod account_links;
#[path = "mfa/admin_confirmation.rs"]
mod admin_confirmation;

async fn admin_change(
    f: &Fixture,
    credential: &str,
    path: &str,
    input: Value,
    code: &str,
) -> Response {
    f.send(
        "PATCH",
        path,
        credential,
        &[
            ("origin", ORIGIN),
            ("x-litecloud-request", "1"),
            ("content-type", "application/json"),
            ("x-litecloud-admin-code", code),
        ],
        input.to_string(),
    )
    .await
}

async fn preview_settings(f: &Fixture, cookie: &str, input: Value) -> Response {
    f.send(
        "PATCH",
        "/api/v1/admin/preview-settings",
        cookie,
        &[
            ("origin", ORIGIN),
            ("x-litecloud-request", "1"),
            ("content-type", "application/json"),
        ],
        input.to_string(),
    )
    .await
}

#[tokio::test]
async fn test_preview_settings_should_require_admin_mfa_and_keep_limits_available_to_signed_in_users()
 {
    let f = Fixture::new(100000).await;
    let mut alice = f.login("alice").await;
    let bob = f.login("bob").await;
    let input =
        json!({"image_auto_bytes": 0, "pdf_auto_bytes": 5242880, "text_auto_bytes": 524288});
    assert_eq!(
        f.send("GET", "/api/v1/preview-settings", "", &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let defaults = json_body(
        f.send("GET", "/api/v1/preview-settings", &bob, &[], "")
            .await,
    )
    .await;
    assert_eq!(
        defaults,
        json!({"image_auto_bytes": 20971520, "pdf_auto_bytes": 10485760, "text_auto_bytes": 1048576})
    );
    assert_eq!(
        preview_settings(&f, &bob, input.clone()).await.status(),
        StatusCode::FORBIDDEN
    );
    promote(&f).await;
    assert_eq!(
        preview_settings(&f, &alice, input.clone()).await.status(),
        StatusCode::FORBIDDEN
    );
    let (secret, _) = enroll(&f, &mut alice).await;
    let token = f.token(&alice).await;
    assert_eq!(
        preview_settings(&f, &token, input.clone()).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.send(
            "PATCH",
            "/api/v1/admin/preview-settings",
            &alice,
            &[("content-type", "application/json")],
            input.to_string()
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    f.now.fetch_add(30, Ordering::SeqCst);
    let code = otp(&secret, f.now.load(Ordering::SeqCst));
    let saved = admin_change(
        &f,
        &alice,
        "/api/v1/admin/preview-settings",
        input.clone(),
        &code,
    )
    .await;
    assert_eq!(saved.status(), StatusCode::OK);
    assert_eq!(json_body(saved).await, input);
    assert_eq!(
        json_body(
            f.send("GET", "/api/v1/preview-settings", &bob, &[], "")
                .await
        )
        .await,
        input
    );
    let invalid = json!({"image_auto_bytes": 104857601, "pdf_auto_bytes": 0, "text_auto_bytes": 0});
    assert_eq!(
        preview_settings(&f, &alice, invalid).await.status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        preview_settings(
            &f,
            &alice,
            json!({"image_auto_bytes": -1, "pdf_auto_bytes": 0, "text_auto_bytes": 0})
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        json_body(
            f.send("GET", "/api/v1/preview-settings", &bob, &[], "")
                .await
        )
        .await,
        input
    );
}

fn otp(secret: &str, now: i64) -> String {
    Builder::new()
        .with_secret(Secret::try_from_base32(secret).expect("base32 seed"))
        .build()
        .expect("TOTP")
        .generate(now as u64)
        .to_string()
}

async fn begin(f: &Fixture, cookie: &str) -> Value {
    let response = f
        .post(
            "/api/v1/auth/totp/setup",
            cookie,
            json!({"password": PASSWORD}),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    json_body(response).await
}

async fn enroll(f: &Fixture, cookie: &mut String) -> (String, Vec<String>) {
    let setup = begin(f, cookie).await;
    let secret = setup["secret"].as_str().expect("seed").to_owned();
    let code = otp(&secret, f.now.load(Ordering::SeqCst));
    let response = f
        .post("/api/v1/auth/totp/confirm", cookie, json!({"code": code}))
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    *cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let codes = json_body(response).await["recovery_codes"]
        .as_array()
        .expect("recovery codes")
        .iter()
        .map(|code| code.as_str().expect("code").to_owned())
        .collect();
    (secret, codes)
}

async fn challenge(f: &Fixture) -> String {
    let response = f
        .post(
            "/api/v1/auth/login",
            "",
            json!({"username": "alice", "password": PASSWORD}),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        !response.headers().contains_key("set-cookie"),
        "password alone must not create a session"
    );
    let body = json_body(response).await;
    assert_eq!(body["two_factor_required"], true);
    body["challenge"].as_str().expect("challenge").to_owned()
}

async fn complete(f: &Fixture, challenge: &str, code: &str) -> Response {
    f.post(
        "/api/v1/auth/login/totp",
        "",
        json!({"challenge": challenge, "code": code}),
    )
    .await
}

async fn promote(f: &Fixture) {
    f.state
        .db
        .call(|db| {
            db.execute("UPDATE users SET is_admin = 1 WHERE username = 'alice'", [])?;
            Ok(())
        })
        .await
        .expect("controlled role fixture");
}

async fn patch_quota(f: &Fixture, credential: &str, value: Value) -> Response {
    f.send(
        "PATCH",
        "/api/v1/admin/users/bob/quota",
        credential,
        &[
            ("origin", ORIGIN),
            ("x-litecloud-request", "1"),
            ("content-type", "application/json"),
        ],
        value.to_string(),
    )
    .await
}

#[tokio::test]
async fn test_enrollment_should_require_password_confirmation_and_the_originating_session() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    let other = f.login("alice").await;
    let old_token = f.token(&alice).await;
    assert_eq!(
        f.post(
            "/api/v1/auth/totp/setup",
            &alice,
            json!({"password": "wrong"})
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let setup = begin(&f, &alice).await;
    let secret = setup["secret"].as_str().unwrap();
    let uri = url::Url::parse(setup["otpauth_url"].as_str().unwrap()).unwrap();
    assert_eq!(uri.scheme(), "otpauth");
    assert!(
        uri.query_pairs()
            .any(|(key, value)| key == "secret" && value == secret)
    );
    let status = json_body(f.send("GET", "/api/v1/auth/totp", &alice, &[], "").await).await;
    assert_eq!(status["enabled"], false);
    let now = f.now.load(Ordering::SeqCst);
    let code = otp(secret, now);
    assert_eq!(
        f.post("/api/v1/auth/totp/confirm", &other, json!({"code": code}))
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        f.post(
            "/api/v1/auth/totp/confirm",
            &alice,
            json!({"code": "invalid"})
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
    );
    let response = f
        .post("/api/v1/auth/totp/confirm", &alice, json!({"code": code}))
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    let new_cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    assert_ne!(
        new_cookie, alice,
        "enrollment must rotate the pre-MFA cookie"
    );
    let body = json_body(response).await;
    assert_eq!(body["recovery_codes"].as_array().unwrap().len(), 10);
    let me = json_body(f.send("GET", "/api/v1/auth/me", &new_cookie, &[], "").await).await;
    assert_eq!(me["two_factor_enabled"], true);
    assert_eq!(me["can_admin"], false);
    assert_eq!(
        f.send("GET", "/api/v1/auth/me", &alice, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.send("GET", "/api/v1/auth/me", &other, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.send(
            "PROPFIND",
            "/remote.php/webdav/",
            &old_token,
            &[("depth", "0")],
            ""
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let encrypted: String = f
        .state
        .db
        .call(|db| Ok(db.query_row("SELECT secret FROM totp_credentials", [], |row| row.get(0))?))
        .await
        .unwrap();
    assert_ne!(encrypted, secret);
    assert!(!encrypted.contains(secret));
    assert_eq!(
        std::fs::metadata(f.state.config.data_dir.join(".mfa-key"))
            .unwrap()
            .len(),
        32
    );
}

#[tokio::test]
async fn test_admin_should_require_the_role_active_totp_and_a_verified_browser_session() {
    let f = Fixture::new(100_000).await;
    let mut alice = f.login("alice").await;
    let mut bob = f.login("bob").await;
    promote(&f).await;
    assert_eq!(
        f.send("GET", "/api/v1/admin/users", &alice, &[], "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        patch_quota(&f, &alice, json!({"quota": 512}))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let (secret, _) = enroll(&f, &mut alice).await;
    let me = json_body(f.send("GET", "/api/v1/auth/me", &alice, &[], "").await).await;
    assert_eq!(me["can_admin"], true);
    let response = f.send("GET", "/api/v1/admin/users", &alice, &[], "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let users = json_body(response).await;
    assert_eq!(users.as_array().unwrap().len(), 2);
    assert!(
        users
            .as_array()
            .unwrap()
            .iter()
            .all(|user| user.get("password_hash").is_none() && user.get("secret").is_none())
    );
    assert_eq!(
        patch_quota(&f, &alice, json!({"quota": 0})).await.status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        patch_quota(&f, &alice, json!({"quota": 512, "is_admin": true}))
            .await
            .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    f.now.fetch_add(30, Ordering::SeqCst);
    let code = otp(&secret, f.now.load(Ordering::SeqCst));
    assert_eq!(
        admin_change(
            &f,
            &alice,
            "/api/v1/admin/users/bob/quota",
            json!({"quota": 512}),
            &code
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    let bob_me = json_body(f.send("GET", "/api/v1/auth/me", &bob, &[], "").await).await;
    assert_eq!(bob_me["quota"], 512);
    assert_eq!(bob_me["is_admin"], false);
    let token = f.token(&alice).await;
    assert_eq!(
        f.send("GET", "/api/v1/admin/users", &token, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        patch_quota(&f, &token, json!({"quota": 1024}))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    enroll(&f, &mut bob).await;
    assert_eq!(
        f.send("GET", "/api/v1/admin/users", &bob, &[], "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    f.state
        .db
        .call(|db| {
            db.execute("UPDATE users SET is_admin = 0 WHERE username = 'alice'", [])?;
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        patch_quota(&f, &alice, json!({"quota": 1024}))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn test_admin_usage_should_require_mfa_and_include_disabled_accounts_and_all_quota_storage() {
    let f = Fixture::new(100_000).await;
    let mut alice = f.login("alice").await;
    let bob = f.login("bob").await;
    let budget = f
        .state
        .filesystem
        .clone()
        .acquire_many_owned(8)
        .await
        .unwrap();
    let pending = f.send("GET", "/api/v1/quota", &bob, &[], "").await;
    assert_eq!(pending.status(), StatusCode::OK);
    let pending = json_body(pending).await;
    assert!(
        pending["used"].is_null(),
        "an unknown total must not be presented as zero"
    );
    assert_eq!(pending["size_status"], "pending");
    drop(budget);
    let path = "/api/v1/admin/users/bob/usage";
    assert_eq!(
        f.send("GET", path, "", &[], "").await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.send("GET", path, &bob, &[], "").await.status(),
        StatusCode::FORBIDDEN
    );
    promote(&f).await;
    assert_eq!(
        f.send("GET", path, &alice, &[], "").await.status(),
        StatusCode::FORBIDDEN
    );
    enroll(&f, &mut alice).await;

    let (user, _) = f
        .state
        .db
        .user_by_name("bob".to_owned())
        .await
        .unwrap()
        .unwrap();
    let storage = f.state.storage.user(&user.id).unwrap();
    storage.files.write("document", b"files").unwrap();
    storage.trash.write("removed", b"old").unwrap();
    storage.temporary.write("upload", b"up").unwrap();
    storage.chunks.write("chunk", b"partial").unwrap();
    let uid = user.id.clone();
    f.state
        .db
        .call(move |db| {
            for (area, size) in [("files", 5), ("trash", 3), ("temporary", 2), ("chunks", 7)] {
                db.execute(
                    "INSERT INTO folder_sizes(user_id, area, path, direct_size, size, ready, dirty)
                 VALUES (?1, ?2, '', ?3, ?3, 1, 0)",
                    rusqlite::params![uid, area, size],
                )?;
            }
            Ok(())
        })
        .await
        .unwrap();
    f.state
        .db
        .call(|db| {
            db.execute("UPDATE users SET enabled = 0 WHERE username = 'bob'", [])?;
            Ok(())
        })
        .await
        .unwrap();
    let response = f.send("GET", path, &alice, &[], "").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_body(response).await["used"], 17);

    let budget = f
        .state
        .filesystem
        .clone()
        .acquire_many_owned(8)
        .await
        .unwrap();
    assert_eq!(
        json_body(f.send("GET", path, &alice, &[], "").await).await["used"],
        17,
        "a cached result must not require another filesystem scan",
    );
    let accounts = json_body(f.send("GET", "/api/v1/admin/users", &alice, &[], "").await).await;
    let cached_bob = accounts
        .as_array()
        .unwrap()
        .iter()
        .find(|account| account["username"] == "bob")
        .unwrap();
    assert_eq!(cached_bob["usage"]["files"], 5);
    assert_eq!(cached_bob["usage"]["trash"], 3);
    assert_eq!(cached_bob["usage"]["transfers"], 9);
    assert_eq!(cached_bob["usage"]["used"], 17);
    drop(budget);
    storage.files.write("extra", b"new data").unwrap();
    f.now.fetch_add(31, Ordering::SeqCst);
    assert_eq!(
        json_body(f.send("GET", path, &alice, &[], "").await).await["used"],
        17,
        "display reads must retain persistent measurements instead of scanning after a TTL"
    );

    let token = f.token(&alice).await;
    assert_eq!(
        f.send("GET", path, &token, &[], "").await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.send("GET", "/api/v1/admin/users/absent/usage", &alice, &[], "")
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn test_totp_login_should_consume_codes_and_challenges_once_and_support_recovery() {
    let f = Fixture::new(100_000).await;
    let mut alice = f.login("alice").await;
    let (secret, codes) = enroll(&f, &mut alice).await;
    f.post("/api/v1/auth/logout", &alice, json!({})).await;
    let pending = challenge(&f).await;
    let fake_cookie = format!("litecloud_session={pending}");
    assert_eq!(
        f.send("GET", "/api/v1/auth/me", &fake_cookie, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let old = otp(&secret, f.now.load(Ordering::SeqCst));
    assert_eq!(
        complete(&f, &pending, &old).await.status(),
        StatusCode::UNAUTHORIZED
    );
    f.now.fetch_add(30, Ordering::SeqCst);
    let code = otp(&secret, f.now.load(Ordering::SeqCst));
    let response = complete(&f, &pending, &code).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers().contains_key("set-cookie"));
    assert_eq!(
        complete(&f, &pending, &code).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let pending = challenge(&f).await;
    assert_eq!(
        complete(&f, &pending, &code).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        complete(&f, &pending, &codes[0]).await.status(),
        StatusCode::OK
    );
    let pending = challenge(&f).await;
    assert_eq!(
        complete(&f, &pending, &codes[0]).await.status(),
        StatusCode::UNAUTHORIZED
    );
    f.now.fetch_add(301, Ordering::SeqCst);
    assert_eq!(
        complete(&f, &pending, &codes[1]).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn test_totp_should_persist_failed_attempts_across_new_password_challenges() {
    let f = Fixture::new(100_000).await;
    let mut alice = f.login("alice").await;
    let (secret, _) = enroll(&f, &mut alice).await;
    for _ in 0..5 {
        let pending = challenge(&f).await;
        assert_eq!(
            complete(&f, &pending, "invalid").await.status(),
            StatusCode::UNAUTHORIZED
        );
    }
    let pending = challenge(&f).await;
    f.now.fetch_add(30, Ordering::SeqCst);
    let code = otp(&secret, f.now.load(Ordering::SeqCst));
    let blocked = complete(&f, &pending, &code).await;
    assert_eq!(blocked.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(blocked.headers()["retry-after"], "300");
    f.now.fetch_add(301, Ordering::SeqCst);
    let pending = challenge(&f).await;
    let code = otp(&secret, f.now.load(Ordering::SeqCst));
    assert_eq!(complete(&f, &pending, &code).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_totp_setup_should_expire_and_bound_confirmation_attempts_without_enabling_it() {
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    let setup = begin(&f, &alice).await;
    for _ in 0..5 {
        assert_eq!(
            f.post(
                "/api/v1/auth/totp/confirm",
                &alice,
                json!({"code": "invalid"})
            )
            .await
            .status(),
            StatusCode::BAD_REQUEST
        );
    }
    let code = otp(
        setup["secret"].as_str().unwrap(),
        f.now.load(Ordering::SeqCst),
    );
    assert_eq!(
        f.post("/api/v1/auth/totp/confirm", &alice, json!({"code": code}))
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    let setup = begin(&f, &alice).await;
    f.now.fetch_add(601, Ordering::SeqCst);
    let code = otp(
        setup["secret"].as_str().unwrap(),
        f.now.load(Ordering::SeqCst),
    );
    assert_eq!(
        f.post("/api/v1/auth/totp/confirm", &alice, json!({"code": code}))
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    let status = json_body(f.send("GET", "/api/v1/auth/totp", &alice, &[], "").await).await;
    assert_eq!(status["enabled"], false);
}

#[tokio::test]
async fn test_login_flow_should_require_full_mfa_before_issuing_an_application_token() {
    let f = Fixture::new(100_000).await;
    let mut alice = f.login("alice").await;
    let old = alice.clone();
    enroll(&f, &mut alice).await;
    let flow = json_body(f.send("POST", "/login/v2", "", &[], "").await).await;
    let browser = flow["login"]
        .as_str()
        .unwrap()
        .split("#flow=")
        .nth(1)
        .unwrap();
    assert_eq!(
        f.post("/api/v1/auth/approve", &old, json!({"flow": browser}))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let pending = challenge(&f).await;
    let cookie = format!("litecloud_session={pending}");
    assert_eq!(
        f.post("/api/v1/auth/approve", &cookie, json!({"flow": browser}))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.post("/api/v1/auth/approve", &alice, json!({"flow": browser}))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    let response = f
        .send(
            "POST",
            "/login/v2/poll",
            "",
            &[("content-type", "application/x-www-form-urlencoded")],
            format!("token={}", flow["poll"]["token"].as_str().unwrap()),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    let credentials = json_body(response).await;
    let token = format!(
        "Basic {}",
        STANDARD.encode(format!(
            "alice:{}",
            credentials["appPassword"].as_str().unwrap()
        ))
    );
    assert_eq!(
        f.send("HEAD", "/remote.php/dav/files/alice/", &token, &[], "")
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        f.send("GET", "/api/v1/admin/users", &token, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn test_mfa_setup_cancellation_and_admin_writes_should_require_same_origin_browser_requests()
{
    let f = Fixture::new(100_000).await;
    let alice = f.login("alice").await;
    let setup = begin(&f, &alice).await;
    assert_eq!(
        f.send("DELETE", "/api/v1/auth/totp/setup", &alice, &[], "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        f.send(
            "DELETE",
            "/api/v1/auth/totp/setup",
            &alice,
            &[("origin", ORIGIN), ("x-litecloud-request", "1")],
            ""
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    let code = otp(
        setup["secret"].as_str().unwrap(),
        f.now.load(Ordering::SeqCst),
    );
    assert_eq!(
        f.post("/api/v1/auth/totp/confirm", &alice, json!({"code": code}))
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    let mut alice = alice;
    promote(&f).await;
    enroll(&f, &mut alice).await;
    assert_eq!(
        f.send(
            "PATCH",
            "/api/v1/admin/users/bob/quota",
            &alice,
            &[("content-type", "application/json")],
            "{\"quota\":512}"
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        f.send(
            "POST",
            "/api/v1/auth/totp/disable",
            &alice,
            &[
                ("origin", "https://untrusted.example"),
                ("x-litecloud-request", "1"),
                ("content-type", "application/json")
            ],
            "{}"
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        f.send("GET", "/.mfa-key", &alice, &[], "").await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn test_disabling_totp_should_require_both_factors_and_revoke_admin_access() {
    let f = Fixture::new(100_000).await;
    let mut alice = f.login("alice").await;
    promote(&f).await;
    let (_, codes) = enroll(&f, &mut alice).await;
    assert_eq!(
        f.post(
            "/api/v1/auth/totp/disable",
            &alice,
            json!({"password": "wrong", "code": codes[0]})
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let response = f
        .post(
            "/api/v1/auth/totp/disable",
            &alice,
            json!({"password": PASSWORD, "code": codes[0]}),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        f.send("GET", "/api/v1/admin/users", &alice, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let alice = f.login("alice").await;
    let me = json_body(f.send("GET", "/api/v1/auth/me", &alice, &[], "").await).await;
    assert_eq!(me["is_admin"], true);
    assert_eq!(me["can_admin"], false);
}
