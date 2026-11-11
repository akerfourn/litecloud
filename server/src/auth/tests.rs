use axum::http::StatusCode;
use rusqlite::params;

use super::{Identity, authorize_flow, create_app_token, revoke_user_access};
use crate::{database::User, security::digest, state::AppState, test_support::instance};

const FLOW: &str = "fixture-browser-proof";

async fn browser(state: &AppState, user: User) -> Identity {
    let actor = Identity {
        user,
        session: Some("fixture-session".to_owned()),
        app_token: None,
    };
    let uid = actor.user.id.clone();
    state
        .db
        .call(move |db| {
            db.execute(
                "INSERT INTO sessions(token_hash, user_id, expires_at)
             VALUES ('fixture-session', ?1, 2000000000)",
                [&uid],
            )?;
            db.execute(
                "INSERT INTO login_flows(poll_hash, browser_hash, client_name, expires_at)
             VALUES ('fixture-poll', ?1, 'Fixture client', 2000000000)",
                [digest(FLOW)],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    actor
}

async fn assert_delegation_denied(state: &AppState, actor: &Identity) {
    let error = create_app_token(state, actor, "Fixture device".to_owned())
        .await
        .expect_err("an invalid browser session must not create a persistent credential");
    assert_eq!(error.status, StatusCode::UNAUTHORIZED);
    assert_eq!(error.message, "Authentification requise ou accès invalide.");
    let error = authorize_flow(state, actor, FLOW)
        .await
        .expect_err("an invalid browser session must not approve an anonymous login flow");
    assert_eq!(error.status, StatusCode::UNAUTHORIZED);
    let counts: (i64, i64) = state
        .db
        .call(|db| {
            Ok((
                db.query_row("SELECT COUNT(*) FROM app_tokens", [], |row| row.get(0))?,
                db.query_row(
                    "SELECT COUNT(*) FROM login_flows WHERE user_id IS NOT NULL",
                    [],
                    |row| row.get(0),
                )?,
            ))
        })
        .await
        .unwrap();
    assert_eq!(
        counts,
        (0, 0),
        "denied delegation must leave no usable credential"
    );
}

#[tokio::test]
async fn test_delegation_should_reject_a_session_revoked_after_initial_authentication() {
    let (_directory, state, user) = instance().await;
    let actor = browser(&state, user).await;
    let uid = actor.user.id.clone();

    state
        .db
        .call(move |db| revoke_user_access(db, &uid))
        .await
        .unwrap();

    assert_delegation_denied(&state, &actor).await;
}

#[tokio::test]
async fn test_delegation_should_reject_expired_disabled_and_unverified_browser_sessions() {
    let (_directory, state, user) = instance().await;
    let actor = browser(&state, user).await;
    for change in [
        "UPDATE sessions SET expires_at = 1800000000",
        "UPDATE users SET enabled = 0",
        "INSERT INTO totp_credentials(user_id, secret) SELECT id, 'fixture-secret' FROM users",
    ] {
        state
            .db
            .call(move |db| {
                db.execute_batch(
                    "UPDATE users SET enabled = 1;
                 UPDATE sessions SET expires_at = 2000000000;
                 DELETE FROM totp_credentials;",
                )?;
                db.execute_batch(change)?;
                Ok(())
            })
            .await
            .unwrap();

        assert_delegation_denied(&state, &actor).await;
    }
}

#[tokio::test]
async fn test_delegation_should_accept_current_browser_access_and_revoke_approved_devices() {
    let (_directory, state, user) = instance().await;
    let actor = browser(&state, user).await;
    let (_id, token) = create_app_token(&state, &actor, "Fixture device".to_owned())
        .await
        .unwrap();
    let credential = state
        .db
        .credential(
            digest(&token),
            Some(actor.user.username.clone()),
            state.now(),
        )
        .await
        .unwrap();
    assert_eq!(credential.id, actor.user.id);
    authorize_flow(&state, &actor, FLOW).await.unwrap();
    let uid = actor.user.id.clone();
    state
        .db
        .call(move |db| {
            let approved: String = db.query_row(
                "SELECT user_id FROM login_flows WHERE browser_hash = ?1",
                [digest(FLOW)],
                |row| row.get(0),
            )?;
            assert_eq!(approved, uid);
            revoke_user_access(db, &uid)
        })
        .await
        .unwrap();

    assert_delegation_denied(&state, &actor).await;
}

#[tokio::test]
async fn test_delegation_should_require_a_browser_even_when_an_app_token_is_valid() {
    let (_directory, state, user) = instance().await;
    let actor = browser(&state, user).await;
    let (_id, token) = create_app_token(&state, &actor, "Fixture device".to_owned())
        .await
        .unwrap();
    let application = Identity {
        user: actor.user,
        session: None,
        app_token: Some(digest(&token)),
    };

    let error = create_app_token(&state, &application, "Nested device".to_owned())
        .await
        .unwrap_err();
    assert_eq!(error.status, StatusCode::UNAUTHORIZED);
    let error = authorize_flow(&state, &application, FLOW)
        .await
        .unwrap_err();
    assert_eq!(error.status, StatusCode::UNAUTHORIZED);
    let hash = application.app_token.unwrap();
    let count: i64 = state
        .db
        .call(move |db| {
            Ok(db.query_row(
                "SELECT COUNT(*) FROM app_tokens WHERE token_hash != ?1",
                params![hash],
                |row| row.get(0),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(
        count, 0,
        "application access cannot delegate to another device"
    );
}
