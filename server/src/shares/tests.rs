use axum::http::{HeaderMap, StatusCode};

use super::{Create, create};
use crate::{auth::Identity, test_support::instance};

#[tokio::test]
async fn test_pending_share_creation_should_recheck_revoked_browser_and_app_credentials_at_commit()
{
    let (_directory, state, user) = instance().await;
    state
        .storage
        .user(&user.id)
        .unwrap()
        .files
        .write("notes.txt", b"private fixture")
        .unwrap();
    let actors = [
        Identity {
            user: user.clone(),
            session: Some("pending-session".to_owned()),
            app_token: None,
        },
        Identity {
            user: user.clone(),
            session: None,
            app_token: Some("pending-app".to_owned()),
        },
    ];
    for actor in actors {
        let uid = user.id.clone();
        let checked = actor.clone();
        state.db.call(move |db| {
            db.execute("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES ('pending-session', ?1, 2000000000)", [&uid])?;
            db.execute("INSERT INTO app_tokens(token_hash, user_id, name, created_at) VALUES ('pending-app', ?1, 'Fixture', 1800000000)", [&uid])?;
            crate::auth::require_current_identity(db, &checked, 1800000000)
        }).await.unwrap();
        let guard = state.mutations.clone().lock_owned().await;
        let worker = state.clone();
        let pending = tokio::spawn(async move {
            create(
                &worker,
                &actor,
                Create {
                    path: "notes.txt".to_owned(),
                    password: None,
                    starts_at: None,
                    expires_at: None,
                },
                &HeaderMap::new(),
            )
            .await
        });
        state
            .db
            .call(|db| {
                db.execute_batch("DELETE FROM sessions; DELETE FROM app_tokens;")?;
                Ok(())
            })
            .await
            .unwrap();
        drop(guard);
        let error = pending
            .await
            .unwrap()
            .err()
            .expect("revoked credential must not mint a new delegated access");
        assert_eq!(error.status, StatusCode::UNAUTHORIZED);
        let count: i64 = state
            .db
            .call(
                |db| Ok(db.query_row("SELECT COUNT(*) FROM public_shares", [], |row| row.get(0))?),
            )
            .await
            .unwrap();
        assert_eq!(count, 0);
    }
}
