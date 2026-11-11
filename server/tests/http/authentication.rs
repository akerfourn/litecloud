use super::*;

#[tokio::test]
async fn test_authentication_should_reject_duplicate_session_cookies_across_header_lines() {
    let fixture = Fixture::new(100000).await;
    let alice = fixture.login("alice").await;
    let bob = fixture.login("bob").await;

    for extra in [&alice, &bob] {
        let response = fixture
            .send("GET", "/api/v1/auth/me", &alice, &[("cookie", extra)], "")
            .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(json_body(response).await["username"].is_null());
    }
    let repeated = format!("{alice}; {bob}");
    let response = fixture
        .send("GET", "/api/v1/auth/me", &repeated, &[], "")
        .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_authentication_should_accept_a_session_among_separate_unrelated_cookies() {
    let fixture = Fixture::new(100000).await;
    let alice = fixture.login("alice").await;

    let response = fixture
        .send(
            "GET",
            "/api/v1/auth/me",
            "unrelated=fixture",
            &[("cookie", &alice)],
            "",
        )
        .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_body(response).await["username"], "alice");
}

#[tokio::test]
async fn test_authentication_should_reject_multiple_authorization_headers() {
    let fixture = Fixture::new(100000).await;
    let cookie = fixture.login("alice").await;
    let token = fixture.token(&cookie).await;

    let response = fixture
        .send(
            "PROPFIND",
            "/remote.php/dav/files/alice/",
            &token,
            &[("authorization", &token), ("depth", "0")],
            "",
        )
        .await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
