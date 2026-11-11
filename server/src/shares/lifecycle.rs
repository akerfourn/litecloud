use rusqlite::params;

use crate::{database::User, error::Result, files::Mutation, state::AppState};

pub async fn prepare_mutation(
    state: &AppState,
    user: &User,
    mutation: &Mutation,
) -> Result<Vec<i64>> {
    let (source, removed) = match mutation {
        Mutation::Move { from, to, .. } => {
            if from == to || to.starts_with(&format!("{from}/")) {
                return Ok(Vec::new());
            }
            (Some(from.clone()), to.clone())
        }
        Mutation::Copy { from, to, .. } => {
            if from == to || to.starts_with(&format!("{from}/")) {
                return Ok(Vec::new());
            }
            (None, to.clone())
        }
        Mutation::Trash(path) => (None, path.clone()),
        _ => return Ok(Vec::new()),
    };
    let uid = user.id.clone();
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            transaction.execute(
                "DELETE FROM public_shares AS s WHERE s.user_id = ?1 AND EXISTS
             (SELECT 1 FROM entries e WHERE e.id = s.entry_id AND e.user_id = s.user_id
              AND (e.path = ?2 OR substr(e.path, 1, length(?2) + 1) = ?2 || '/'))",
                params![uid, removed],
            )?;
            let mut ids = Vec::new();
            if let Some(source) = source {
                let mut statement = transaction.prepare(
                    "SELECT s.id FROM public_shares s JOIN entries e ON e.id = s.entry_id
                 AND e.user_id = s.user_id WHERE s.user_id = ?1 AND s.suspended = 0
                 AND (e.path = ?2 OR substr(e.path, 1, length(?2) + 1) = ?2 || '/')",
                )?;
                ids = statement
                    .query_map(params![uid, source], |row| row.get(0))?
                    .collect::<rusqlite::Result<Vec<i64>>>()?;
                for id in &ids {
                    transaction
                        .execute("UPDATE public_shares SET suspended = 1 WHERE id = ?1", [id])?;
                }
            }
            // Persist before filesystem changes: an interruption must never publish another file through an old link.
            transaction.commit()?;
            Ok(ids)
        })
        .await
}

pub async fn finish_mutation(state: &AppState, user: &User, ids: Vec<i64>) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let uid = user.id.clone();
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            for id in ids {
                transaction.execute(
                    "UPDATE public_shares SET suspended = 0 WHERE id = ?1 AND user_id = ?2",
                    params![id, uid],
                )?;
            }
            transaction.commit()?;
            Ok(())
        })
        .await
}
