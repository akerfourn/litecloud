use super::*;

const QUOTA: &str = "/api/v1/admin/users/bob/quota";
const PREVIEWS: &str = "/api/v1/admin/preview-settings";
const INSTANCE_LANGUAGE: &str = "/api/v1/admin/language";

fn settings() -> Value {
    json!({"image_auto_bytes": 0, "pdf_auto_bytes": 1024, "text_auto_bytes": 0})
}

fn next_code(f: &Fixture, secret: &str) -> String {
    f.now.fetch_add(30, Ordering::SeqCst);
    otp(secret, f.now.load(Ordering::SeqCst))
}

async fn bob_quota(f: &Fixture) -> i64 {
    f.state
        .db
        .call(|db| {
            Ok(db.query_row(
                "SELECT quota FROM users WHERE username = 'bob'",
                [],
                |row| row.get(0),
            )?)
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn test_instance_language_should_require_admin_confirmation_and_be_publicly_readable() {
    let f = Fixture::new(100_000).await;
    let public = "/api/v1/server";
    let original = json_body(f.send("GET", public, "", &[], "").await).await;
    assert_eq!(original["default_language"], "en");
    let mut cookie = f.login("alice").await;
    let preference = json!({"default_language": "fr"});
    let bob = f.login("bob").await;
    promote(&f).await;
    let (secret, _) = enroll(&f, &mut cookie).await;
    let code = next_code(&f, &secret);

    let non_admin = admin_change(&f, &bob, INSTANCE_LANGUAGE, preference.clone(), &code).await;
    assert_eq!(non_admin.status(), StatusCode::FORBIDDEN);
    let rejected = admin_change(&f, &cookie, INSTANCE_LANGUAGE, preference.clone(), "").await;
    assert_eq!(rejected.status(), StatusCode::FORBIDDEN);
    let accepted = admin_change(&f, &cookie, INSTANCE_LANGUAGE, preference.clone(), &code).await;
    assert_eq!(accepted.status(), StatusCode::OK);
    assert_eq!(json_body(accepted).await, preference);

    let saved = json_body(f.send("GET", public, "", &[], "").await).await;
    assert_eq!(saved["default_language"], "fr");
}

#[tokio::test]
async fn test_admin_writes_should_require_a_fresh_code_for_each_modification_without_relogin() {
    let f = Fixture::new(100_000).await;
    let mut cookie = f.login("alice").await;
    promote(&f).await;
    let (secret, _) = enroll(&f, &mut cookie).await;
    let original = bob_quota(&f).await;
    let defaults = json_body(
        f.send("GET", "/api/v1/preview-settings", &cookie, &[], "")
            .await,
    )
    .await;
    assert_eq!(
        patch_quota(&f, &cookie, json!({"quota": 512}))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        preview_settings(&f, &cookie, settings()).await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(bob_quota(&f).await, original);

    let used = otp(&secret, f.now.load(Ordering::SeqCst));
    let denied = admin_change(&f, &cookie, QUOTA, json!({"quota": 512}), &used).await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    assert!(
        json_body(denied).await["error"]
            .as_str()
            .unwrap()
            .contains("previously used")
    );
    let code = next_code(&f, &secret);
    let accepted = admin_change(&f, &cookie, QUOTA, json!({"quota": 512}), &code).await;
    assert_eq!(accepted.status(), StatusCode::NO_CONTENT);
    assert!(!accepted.headers().contains_key("set-cookie"));
    assert_eq!(bob_quota(&f).await, 512);
    assert_eq!(
        admin_change(&f, &cookie, PREVIEWS, settings(), &code)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        json_body(
            f.send("GET", "/api/v1/preview-settings", &cookie, &[], "")
                .await
        )
        .await,
        defaults
    );

    let code = next_code(&f, &secret);
    assert_eq!(
        admin_change(&f, &cookie, PREVIEWS, settings(), &code)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        admin_change(&f, &cookie, QUOTA, json!({"quota": 1024}), &code)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(bob_quota(&f).await, 512);
    assert_eq!(
        f.send("GET", "/api/v1/admin/users", &cookie, &[], "")
            .await
            .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn test_admin_confirmation_should_reject_an_expired_unused_code_without_changing_data() {
    let f = Fixture::new(100_000).await;
    let mut cookie = f.login("alice").await;
    promote(&f).await;
    let (secret, _) = enroll(&f, &mut cookie).await;
    let original = bob_quota(&f).await;
    let expired = next_code(&f, &secret);
    f.now.fetch_add(90, Ordering::SeqCst);
    let rejected = admin_change(&f, &cookie, QUOTA, json!({"quota": 512}), &expired).await;
    assert_eq!(rejected.status(), StatusCode::FORBIDDEN);
    assert_eq!(bob_quota(&f).await, original);
    let current = otp(&secret, f.now.load(Ordering::SeqCst));
    assert_eq!(
        admin_change(&f, &cookie, QUOTA, json!({"quota": 512}), &current)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn test_admin_confirmation_should_persist_failures_across_endpoints_and_block_valid_codes() {
    let f = Fixture::new(100_000).await;
    let mut cookie = f.login("alice").await;
    promote(&f).await;
    let (secret, _) = enroll(&f, &mut cookie).await;
    let valid = next_code(&f, &secret);
    let wrong = if valid == "000000" {
        "000001"
    } else {
        "000000"
    };
    for attempt in 0..5 {
        let (path, input) = if attempt % 2 == 0 {
            (QUOTA, json!({"quota": 512}))
        } else {
            (PREVIEWS, settings())
        };
        assert_eq!(
            admin_change(&f, &cookie, path, input, wrong).await.status(),
            StatusCode::FORBIDDEN
        );
    }
    let failures: i64 = f
        .state
        .db
        .call(|db| {
            Ok(
                db.query_row("SELECT failures FROM totp_credentials", [], |row| {
                    row.get(0)
                })?,
            )
        })
        .await
        .unwrap();
    assert_eq!(failures, 5);
    let blocked = admin_change(&f, &cookie, QUOTA, json!({"quota": 512}), &valid).await;
    assert_eq!(blocked.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(blocked.headers()["retry-after"], "300");
    assert_ne!(bob_quota(&f).await, 512);
    f.now.fetch_add(301, Ordering::SeqCst);
    let fresh = otp(&secret, f.now.load(Ordering::SeqCst));
    assert_eq!(
        admin_change(&f, &cookie, QUOTA, json!({"quota": 512}), &fresh)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn test_admin_confirmation_should_rollback_with_failed_writes_and_commit_only_one_concurrent_change()
 {
    let f = Fixture::new(100_000).await;
    let mut cookie = f.login("alice").await;
    promote(&f).await;
    let (secret, recovery) = enroll(&f, &mut cookie).await;
    let code = next_code(&f, &secret);
    assert_eq!(
        admin_change(
            &f,
            &cookie,
            "/api/v1/admin/users/absent/quota",
            json!({"quota": 512}),
            &code
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        admin_change(&f, &cookie, QUOTA, json!({"quota": 512}), &code)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );

    let challenge = challenge(&f).await;
    let other = complete(&f, &challenge, &recovery[0]).await;
    assert_eq!(other.status(), StatusCode::OK);
    let other_cookie = other.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    let code = next_code(&f, &secret);
    let (quota, previews) = tokio::join!(
        admin_change(&f, &cookie, QUOTA, json!({"quota": 768}), &code),
        admin_change(&f, other_cookie, PREVIEWS, settings(), &code),
    );
    let statuses = [quota.status(), previews.status()];
    assert_eq!(
        statuses.iter().filter(|status| status.is_success()).count(),
        1
    );
    assert_eq!(
        statuses
            .iter()
            .filter(|status| **status == StatusCode::FORBIDDEN)
            .count(),
        1
    );
}

#[tokio::test]
async fn test_admin_confirmation_should_preserve_role_session_origin_and_header_requirements() {
    let f = Fixture::new(100_000).await;
    let mut alice = f.login("alice").await;
    let mut bob = f.login("bob").await;
    promote(&f).await;
    let (secret, recovery) = enroll(&f, &mut alice).await;
    let (bob_secret, _) = enroll(&f, &mut bob).await;
    let token = f.token(&alice).await;
    let code = next_code(&f, &secret);
    let bob_code = otp(&bob_secret, f.now.load(Ordering::SeqCst));
    assert_eq!(
        admin_change(&f, &bob, QUOTA, json!({"quota": 512}), &bob_code)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        admin_change(&f, &token, QUOTA, json!({"quota": 512}), &code)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    for extra in [
        vec![],
        vec![
            ("origin", "https://other.invalid"),
            ("x-litecloud-request", "1"),
        ],
    ] {
        let mut headers = vec![
            ("content-type", "application/json"),
            ("x-litecloud-admin-code", code.as_str()),
        ];
        headers.extend(extra);
        assert_eq!(
            f.send(
                "PATCH",
                QUOTA,
                &alice,
                &headers,
                json!({"quota": 512}).to_string()
            )
            .await
            .status(),
            StatusCode::FORBIDDEN
        );
    }
    let headers = [
        ("origin", ORIGIN),
        ("x-litecloud-request", "1"),
        ("content-type", "application/json"),
        ("x-litecloud-admin-code", code.as_str()),
        ("x-litecloud-admin-code", code.as_str()),
    ];
    assert_eq!(
        f.send(
            "PATCH",
            QUOTA,
            &alice,
            &headers,
            json!({"quota": 512}).to_string()
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        admin_change(&f, &alice, QUOTA, json!({"quota": 512}), &recovery[1])
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        admin_change(&f, &alice, QUOTA, json!({"quota": 512}), &code)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
}
