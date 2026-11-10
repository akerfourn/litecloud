use super::*;

const LINKS: &str = "/api/v1/admin/account-links";
const INSPECT: &str = "/api/v1/account-links/inspect";
const ACCEPT: &str = "/api/v1/account-links/accept";

fn fresh_code(f: &Fixture, secret: &str) -> String {
    f.now.fetch_add(30, Ordering::SeqCst);
    otp(secret, f.now.load(Ordering::SeqCst))
}

async fn issue(f: &Fixture, cookie: &str, input: Value, code: &str) -> Response {
    f.send(
        "POST",
        LINKS,
        cookie,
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

async fn admin(f: &Fixture) -> (String, String) {
    let mut cookie = f.login("alice").await;
    promote(f).await;
    let (secret, _) = enroll(f, &mut cookie).await;
    (cookie, secret)
}

async fn create_link(f: &Fixture, cookie: &str, secret: &str, input: Value) -> Value {
    let response = issue(f, cookie, input, &fresh_code(f, secret)).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    json_body(response).await
}

fn token(link: &Value) -> String {
    let url = url::Url::parse(link["url"].as_str().unwrap()).unwrap();
    assert_eq!(url.path(), "/access");
    assert!(
        url.query().is_none(),
        "secret must never be a query parameter"
    );
    url.fragment()
        .unwrap()
        .strip_prefix("token=")
        .unwrap()
        .to_owned()
}

async fn inspect(f: &Fixture, token: &str) -> Response {
    f.post(INSPECT, "", json!({"token": token})).await
}

async fn accept(f: &Fixture, token: &str, password: &str) -> Response {
    f.post(ACCEPT, "", json!({"token": token, "password": password}))
        .await
}

#[tokio::test]
async fn test_invitation_should_create_only_a_regular_account_after_explicit_acceptance() {
    let f = Fixture::new(100_000).await;
    let (cookie, secret) = admin(&f).await;
    let issued = create_link(
        &f,
        &cookie,
        &secret,
        json!({"purpose":"invite", "username":"charlie", "quota":4096}),
    )
    .await;
    let token = token(&issued);
    assert_eq!(
        issued["expires_at"],
        f.now.load(Ordering::SeqCst) + 7 * 86400
    );
    assert!(
        f.state
            .db
            .user_by_name("charlie".to_owned())
            .await
            .unwrap()
            .is_none()
    );
    let stored: String = f
        .state
        .db
        .call(|db| Ok(db.query_row("SELECT token_hash FROM account_links", [], |row| row.get(0))?))
        .await
        .unwrap();
    assert_eq!(stored.len(), 64);
    assert_ne!(stored, token);
    let list = json_body(f.send("GET", LINKS, &cookie, &[], "").await).await;
    assert!(!list.to_string().contains(&token));
    assert!(list[0].get("url").is_none() && list[0].get("token_hash").is_none());
    for _ in 0..2 {
        let response = inspect(&f, &token).await;
        assert_eq!(response.status(), StatusCode::OK);
        let details = json_body(response).await;
        assert_eq!(details["username"], "charlie");
        assert_eq!(details["second_factor_required"], false);
    }
    assert_eq!(
        accept(&f, &token, "short").await.status(),
        StatusCode::BAD_REQUEST
    );
    let accepted = accept(&f, &token, PASSWORD).await;
    assert_eq!(accepted.status(), StatusCode::NO_CONTENT);
    assert!(
        !accepted.headers().contains_key("set-cookie"),
        "acceptance must not bypass normal login"
    );
    let charlie = f.login("charlie").await;
    let me = json_body(f.send("GET", "/api/v1/auth/me", &charlie, &[], "").await).await;
    assert_eq!(me["quota"], 4096);
    assert_eq!(me["is_admin"], false);
    assert_eq!(me["two_factor_enabled"], false);
    assert_eq!(inspect(&f, &token).await.status(), StatusCode::GONE);
    assert_eq!(
        accept(&f, &token, PASSWORD).await.status(),
        StatusCode::GONE
    );
}

#[tokio::test]
async fn test_account_links_should_replace_revoke_and_expire_without_creating_accounts() {
    let f = Fixture::new(100_000).await;
    let (cookie, secret) = admin(&f).await;
    let input = json!({"purpose":"invite", "username":"charlie", "quota":4096});
    let old = token(&create_link(&f, &cookie, &secret, input.clone()).await);
    let new = token(&create_link(&f, &cookie, &secret, input.clone()).await);
    assert_eq!(inspect(&f, &old).await.status(), StatusCode::GONE);
    let details = json_body(inspect(&f, &new).await).await;
    let path = format!("{}/{}", LINKS, details["id"].as_str().unwrap());
    let headers = [("origin", ORIGIN), ("x-litecloud-request", "1")];
    assert_eq!(
        f.send("DELETE", &path, &cookie, &headers, "")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let code = fresh_code(&f, &secret);
    assert_eq!(
        f.send(
            "DELETE",
            &path,
            &cookie,
            &[
                ("origin", ORIGIN),
                ("x-litecloud-request", "1"),
                ("x-litecloud-admin-code", &code),
            ],
            ""
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(inspect(&f, &new).await.status(), StatusCode::GONE);
    let expired = token(&create_link(&f, &cookie, &secret, input).await);
    f.now.fetch_add(7 * 86400, Ordering::SeqCst);
    assert_eq!(inspect(&f, &expired).await.status(), StatusCode::GONE);
    assert!(
        f.state
            .db
            .user_by_name("charlie".to_owned())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn test_password_reset_should_revoke_existing_access_only_after_a_successful_replacement() {
    let f = Fixture::new(100_000).await;
    let (cookie, secret) = admin(&f).await;
    let bob = f.login("bob").await;
    let app = json_body(
        f.post("/api/v1/auth/tokens", &bob, json!({"name":"reset-fixture"}))
            .await,
    )
    .await;
    let app_token = format!(
        "Basic {}",
        STANDARD.encode(format!("bob:{}", app["token"].as_str().unwrap()))
    );
    assert_eq!(
        f.send(
            "GET",
            "/ocs/v2.php/cloud/user?format=json",
            &app_token,
            &[],
            ""
        )
        .await
        .status(),
        StatusCode::OK
    );
    let link = create_link(
        &f,
        &cookie,
        &secret,
        json!({"purpose":"password_reset", "username":"bob"}),
    )
    .await;
    assert_eq!(link["expires_at"], f.now.load(Ordering::SeqCst) + 3600);
    assert_eq!(
        f.send("GET", "/api/v1/auth/me", &bob, &[], "")
            .await
            .status(),
        StatusCode::OK
    );
    let token = token(&link);
    assert_eq!(
        accept(&f, &token, "new-password-1234").await.status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        f.send("GET", "/api/v1/auth/me", &bob, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.send(
            "GET",
            "/ocs/v2.php/cloud/user?format=json",
            &app_token,
            &[],
            ""
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        f.post(
            "/api/v1/auth/login",
            "",
            json!({"username":"bob", "password":PASSWORD})
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let new_login = f
        .post(
            "/api/v1/auth/login",
            "",
            json!({"username":"bob", "password":"new-password-1234"}),
        )
        .await;
    assert_eq!(new_login.status(), StatusCode::OK);
    assert_eq!(inspect(&f, &token).await.status(), StatusCode::GONE);
    assert_eq!(
        f.send("GET", "/api/v1/admin/users", &cookie, &[], "")
            .await
            .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn test_admin_password_reset_should_require_and_preserve_the_existing_second_factor() {
    let f = Fixture::new(100_000).await;
    let (cookie, secret) = admin(&f).await;
    let link = create_link(
        &f,
        &cookie,
        &secret,
        json!({"purpose":"password_reset", "username":"alice"}),
    )
    .await;
    let token = token(&link);
    assert_eq!(
        json_body(inspect(&f, &token).await).await["second_factor_required"],
        true
    );
    assert_eq!(
        accept(&f, &token, "new-password-1234").await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        f.send("GET", "/api/v1/auth/me", &cookie, &[], "")
            .await
            .status(),
        StatusCode::OK
    );
    let code = fresh_code(&f, &secret);
    let accepted = f
        .post(
            ACCEPT,
            "",
            json!({"token":token, "password":"new-password-1234", "code":code}),
        )
        .await;
    assert_eq!(accepted.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        f.send("GET", "/api/v1/auth/me", &cookie, &[], "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let response = f
        .post(
            "/api/v1/auth/login",
            "",
            json!({"username":"alice", "password":"new-password-1234"}),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(!response.headers().contains_key("set-cookie"));
    assert_eq!(json_body(response).await["two_factor_required"], true);
    let flags: (i64, i64) = f.state.db.call(|db| Ok(db.query_row("SELECT is_admin, (SELECT COUNT(*) FROM totp_credentials) FROM users WHERE username='alice'", [], |row| Ok((row.get(0)?,row.get(1)?)))?)).await.unwrap();
    assert_eq!(flags, (1, 1));
}

#[tokio::test]
async fn test_account_links_should_require_admin_mfa_and_same_origin_and_reject_privilege_changes()
{
    let f = Fixture::new(100_000).await;
    let (cookie, secret) = admin(&f).await;
    let bob = f.login("bob").await;
    let input = json!({"purpose":"invite", "username":"charlie", "quota":4096});
    assert_eq!(
        issue(&f, &cookie, input.clone(), "000000").await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        issue(&f, &bob, input.clone(), "000000").await.status(),
        StatusCode::FORBIDDEN
    );
    let app = f.token(&cookie).await;
    assert_eq!(
        issue(&f, &app, input.clone(), "000000").await.status(),
        StatusCode::UNAUTHORIZED
    );
    let mut privileged = input.clone();
    privileged["is_admin"] = json!(true);
    assert_eq!(
        issue(&f, &cookie, privileged, "000000").await.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let link = create_link(&f, &cookie, &secret, input).await;
    let token = token(&link);
    assert_eq!(
        f.send(
            "POST",
            ACCEPT,
            "",
            &[("content-type", "application/json")],
            json!({"token":token, "password":PASSWORD}).to_string()
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        f.send("GET", &format!("{}?token={}", ACCEPT, token), "", &[], "")
            .await
            .status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
    let mut password_input = json!({"token":token, "password":PASSWORD});
    password_input["is_admin"] = json!(true);
    assert_eq!(
        f.post(ACCEPT, "", password_input).await.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    f.state
        .db
        .call(|db| {
            db.execute("UPDATE users SET is_admin=0 WHERE username='alice'", [])?;
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(inspect(&f, &token).await.status(), StatusCode::GONE);
}

#[tokio::test]
async fn test_account_links_should_not_reenable_disabled_accounts_or_survive_password_changes() {
    let f = Fixture::new(100_000).await;
    let (cookie, secret) = admin(&f).await;
    let link = create_link(
        &f,
        &cookie,
        &secret,
        json!({"purpose":"password_reset", "username":"bob"}),
    )
    .await;
    let reset_token = token(&link);
    f.state
        .db
        .call(|db| {
            db.execute("UPDATE users SET enabled=0 WHERE username='bob'", [])?;
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        accept(&f, &reset_token, PASSWORD).await.status(),
        StatusCode::GONE
    );
    assert_eq!(
        issue(
            &f,
            &cookie,
            json!({"purpose":"password_reset", "username":"bob"}),
            &fresh_code(&f, &secret)
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
    );
    let invitation = create_link(
        &f,
        &cookie,
        &secret,
        json!({"purpose":"invite", "username":"charlie", "quota":4096}),
    )
    .await;
    let invitation_token = token(&invitation);
    let changed = f
        .post(
            "/api/v1/auth/password",
            &cookie,
            json!({"current_password":PASSWORD, "new_password":"changed-password-1234"}),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        inspect(&f, &invitation_token).await.status(),
        StatusCode::GONE
    );
}

#[tokio::test]
async fn test_invitation_should_share_the_password_memory_budget_and_be_consumed_only_once() {
    let f = Fixture::new(100_000).await;
    let (cookie, secret) = admin(&f).await;
    let link = create_link(
        &f,
        &cookie,
        &secret,
        json!({"purpose":"invite", "username":"charlie", "quota":4096}),
    )
    .await;
    let token = token(&link);
    let permit = f.state.passwords.clone().try_acquire_owned().unwrap();
    assert_eq!(
        accept(&f, &token, PASSWORD).await.status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    drop(permit);
    let (first, second) = tokio::join!(
        accept(&f, &token, PASSWORD),
        accept(&f, &token, "other-password-1234")
    );
    assert_eq!(
        [first.status(), second.status()]
            .iter()
            .filter(|status| status.is_success())
            .count(),
        1
    );
    assert_eq!(
        accept(&f, &token, PASSWORD).await.status(),
        StatusCode::GONE
    );
    let count: i64 = f
        .state
        .db
        .call(|db| {
            Ok(db.query_row(
                "SELECT COUNT(*) FROM users WHERE username='charlie'",
                [],
                |row| row.get(0),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(count, 1);
}
