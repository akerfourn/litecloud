use std::{sync::Arc, time::Duration};

use axum::http::StatusCode;
use tokio::sync::OwnedMutexGuard;

use super::cache::{self, Job};
use crate::{
    error::{AppError, Result},
    files,
    state::AppState,
    storage::{MAX_ENTRIES, MAX_OBJECTS, StorageArea, disk_path},
};

const BATCH_SIZE: usize = 16;
const PAUSE: Duration = Duration::from_millis(100);

type Guard = Arc<OwnedMutexGuard<()>>;

struct Scan {
    job: Job,
    names: Vec<String>,
    offset: usize,
    direct_size: i64,
    children: Vec<String>,
}

#[derive(Default)]
pub(super) struct Scanner {
    active: Option<Scan>,
}

pub(super) async fn run(state: AppState) {
    let mut scanner = Scanner::default();
    loop {
        let now = state.now();
        if let Err(error) = state.db.call(move |db| cache::seed(db, now)).await {
            tracing::warn!(event = "folder_size_seed_failed", status = %error.status,
                "Folder size initialization deferred");
            tokio::time::sleep(Duration::from_secs(30)).await;
            continue;
        }
        break;
    }
    loop {
        let started = tokio::time::Instant::now();
        let worked = match scanner.step(&state).await {
            Ok(worked) => worked,
            Err(error) => {
                tracing::warn!(event = "folder_size_scan_failed", status = %error.status,
                    "Folder size calculation deferred; retrying later");
                false
            }
        };
        // Bound disk duty as well as concurrency, and let interactive work take the lock first.
        let minimum = if worked {
            PAUSE
        } else {
            Duration::from_secs(2)
        };
        let pause = (started.elapsed() * 9).clamp(minimum, Duration::from_secs(5));
        tokio::time::sleep(pause).await;
    }
}

impl Scanner {
    pub(super) async fn step(&mut self, state: &AppState) -> Result<bool> {
        let Ok(guard) = state.mutations.clone().try_lock_owned() else {
            return Ok(false);
        };
        if state.filesystem.available_permits() == 0 {
            return Ok(false);
        }
        let guard = Arc::new(guard);
        let include_temporary = state.uploads.available_permits() == crate::state::MAX_UPLOADS;
        if self
            .active
            .as_ref()
            .is_some_and(|scan| scan.job.area == StorageArea::Temporary && !include_temporary)
        {
            self.active = None;
        }
        if let Some(scan) = &self.active {
            let job = scan.job.clone();
            let valid = state.db.call(move |db| cache::current(db, &job)).await?;
            if !valid {
                self.active = None;
            }
        }
        if self.active.is_none() {
            let now = state.now();
            let job = state
                .db
                .call(move |db| cache::next(db, now, include_temporary))
                .await?;
            let Some(job) = job else {
                return Ok(false);
            };
            match names(state, &job, guard.clone()).await {
                Ok(names) => {
                    self.active = Some(Scan {
                        job,
                        names,
                        offset: 0,
                        direct_size: 0,
                        children: Vec::new(),
                    })
                }
                Err(error) => {
                    failed(state, job, &error, guard).await?;
                    return Err(error);
                }
            }
        }
        let job = self.active.as_ref().expect("selected scan").job.clone();
        let result = self.advance(state, guard.clone()).await;
        if let Err(error) = &result {
            self.active = None;
            failed(state, job, error, guard).await?;
        }
        result
    }

    async fn advance(&mut self, state: &AppState, guard: Guard) -> Result<bool> {
        let scan = self.active.as_mut().expect("selected scan");
        let end = (scan.offset + BATCH_SIZE).min(scan.names.len());
        let paths = scan.names[scan.offset..end].to_vec();
        let storage = state.storage.clone();
        let uid = scan.job.uid.clone();
        let area = scan.job.area;
        let read_guard = guard.clone();
        let entries = files::blocking(&state.filesystem, move || {
            // Keep exclusion until blocking I/O ends, even during service shutdown.
            let _guard = read_guard;
            let storage = storage.user(&uid)?;
            let started = std::time::Instant::now();
            let mut entries = Vec::new();
            for path in paths {
                entries.push(storage.area_entry(area, &path)?);
                if started.elapsed() >= Duration::from_millis(10) {
                    break;
                }
            }
            Ok(entries)
        })
        .await?;
        scan.offset += entries.len();
        for entry in entries {
            if entry.is_directory {
                scan.children.push(entry.path);
            } else {
                let bytes = i64::try_from(entry.size).map_err(|_| AppError::internal())?;
                scan.direct_size = scan
                    .direct_size
                    .checked_add(bytes)
                    .ok_or_else(AppError::internal)?;
            }
        }
        if scan.offset < scan.names.len() {
            return Ok(true);
        }
        let scan = self.active.take().expect("completed scan");
        let generation = state.random()?;
        let now = state.now();
        state
            .db
            .call(move |db| {
                let _guard = guard;
                cache::publish(
                    db,
                    &scan.job,
                    scan.direct_size,
                    &scan.children,
                    &generation,
                    now,
                )
            })
            .await?;
        Ok(true)
    }
}

async fn names(state: &AppState, job: &Job, guard: Guard) -> Result<Vec<String>> {
    let storage = state.storage.clone();
    let uid = job.uid.clone();
    let path = job.path.clone();
    let area = job.area;
    files::blocking(&state.filesystem, move || {
        let _guard = guard;
        let storage = storage.user(&uid)?;
        if !storage.area_entry(area, &path)?.is_directory {
            return Err(AppError::new(
                StatusCode::NOT_FOUND,
                "Dossier supprimé ou remplacé.",
            ));
        }
        let mut names = Vec::new();
        let maximum = if area == StorageArea::Files {
            MAX_ENTRIES
        } else {
            MAX_OBJECTS
        };
        for item in storage.directory(area).read_dir(disk_path(&path))? {
            if names.len() >= maximum {
                return Err(AppError::bad_request("Trop de fichiers dans ce dossier."));
            }
            let name = item?
                .file_name()
                .into_string()
                .map_err(|_| AppError::bad_request("Nom de fichier non UTF-8."))?;
            let child = if path.is_empty() {
                name
            } else {
                format!("{path}/{name}")
            };
            area.validate_path(&child, false)?;
            names.push(child);
        }
        names.sort_unstable();
        Ok(names)
    })
    .await
}

async fn failed(state: &AppState, job: Job, error: &AppError, guard: Guard) -> Result<()> {
    if error.status == StatusCode::SERVICE_UNAVAILABLE {
        return Ok(());
    }
    let missing = error.status == StatusCode::NOT_FOUND;
    let now = state.now();
    state
        .db
        .call(move |db| {
            let _guard = guard;
            if missing {
                return cache::missing(db, &job, now);
            }
            cache::defer(db, &job, now)
        })
        .await
}
