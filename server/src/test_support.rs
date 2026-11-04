use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use tempfile::TempDir;
use zeroize::Zeroizing;

use crate::{AppState, Secrets, config::Config, database::User};

pub const PASSWORD: &str = "fixture-password-1234";

pub fn config(data_dir: PathBuf) -> Config {
    Config {
        listen_addr: "127.0.0.1:8080".parse().expect("fixture address"),
        web_dir: None,
        data_dir,
        public_url: "http://127.0.0.1:5173".to_owned(),
        max_upload_bytes: 1_000_000,
    }
}

pub async fn instance() -> (TempDir, AppState, User) {
    let directory = tempfile::tempdir().expect("isolated fixture");
    let sequence = Arc::new(AtomicU64::new(1));
    let secrets = Secrets {
        now: Arc::new(|| 1_800_000_000),
        random: Arc::new(move || Ok(format!("{:064x}", sequence.fetch_add(1, Ordering::SeqCst)))),
    };
    let state = AppState::open_with(config(directory.path().join("private")), secrets)
        .expect("fixture state");
    let user = state
        .create_user(
            "alice".to_owned(),
            Zeroizing::new(PASSWORD.to_owned()),
            1_000_000,
        )
        .await
        .expect("fixture user");
    (directory, state, user)
}
