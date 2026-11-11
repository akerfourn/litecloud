use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

use axum::http::StatusCode;
use rusqlite::params;
use tokio::sync::{Mutex as AsyncMutex, Semaphore};
use zeroize::Zeroizing;

use crate::{
    config::Config,
    database::{Database, User},
    error::{AppError, Result},
    security::{Secrets, hash_password, validate_username},
    storage::Storage,
};

pub(crate) const MAX_UPLOADS: usize = 2;

#[derive(Clone)]
pub struct AppState {
    pub mfa_key: Arc<crate::mfa::crypto::Key>,
    pub config: Arc<Config>,
    pub db: Database,
    pub storage: Storage,
    pub secrets: Secrets,
    pub passwords: Arc<Semaphore>,
    pub requests: Arc<Semaphore>,
    pub downloads: Arc<Semaphore>,
    pub share_downloads: Arc<Semaphore>,
    pub uploads: Arc<Semaphore>,
    pub metadata: Arc<Semaphore>,
    pub filesystem: Arc<Semaphore>,
    pub pending_mutations: Arc<Semaphore>,
    pub usage_cache: Arc<Mutex<HashMap<String, (i64, u64)>>>,
    pub usage_scan: Arc<AsyncMutex<()>>,
    pub mutations: Arc<AsyncMutex<()>>,
    pub dummy_hash: Arc<String>,
    rate: Arc<Mutex<(i64, u32)>>,
    share_rate: Arc<Mutex<(i64, u32)>>,
    _lock: Arc<fs::File>,
}

impl AppState {
    pub fn open(config: Config) -> Result<Self> {
        Self::open_with(config, Secrets::default())
    }

    pub fn open_with(config: Config, secrets: Secrets) -> Result<Self> {
        config.validate()?;
        let created = !config.data_dir.try_exists()?;
        fs::create_dir_all(&config.data_dir)?;
        if fs::symlink_metadata(&config.data_dir)?
            .file_type()
            .is_symlink()
        {
            return Err(AppError::bad_request(
                "Le répertoire de données ne doit pas être un lien symbolique.",
            ));
        }
        secure_directory(&config.data_dir, created)?;
        match fs::symlink_metadata(config.data_dir.join(".migration-pending")) {
            Ok(_) => {
                return Err(AppError::bad_request(
                    "Migration inachevée : ce stockage ne doit pas être démarré. Recommencez l'import vers un dossier neuf.",
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        if let Some(web) = &config.web_dir {
            let data = config.data_dir.canonicalize()?;
            let web = web.canonicalize()?;
            if web.starts_with(&data) || data.starts_with(&web) {
                return Err(AppError::bad_request(
                    "Les répertoires de données et du frontend doivent être séparés.",
                ));
            }
        }
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(config.data_dir.join(".instance.lock"))?;
        lock.try_lock().map_err(|_| {
            AppError::bad_request(
                "Une instance utilise déjà ce stockage. Arrêtez-la avant cette commande.",
            )
        })?;
        let storage = Storage::open(&config.data_dir)?;
        let db = Database::open(&config.data_dir.join("litecloud.sqlite3"))?;
        let mfa_key =
            crate::mfa::crypto::Key::load(&config.data_dir, &secrets, db.has_encrypted_mfa()?)?;
        let dummy_hash = hash_password("dummy-password-never-accepted", &(secrets.random)()?)?;
        Ok(Self {
            mfa_key: Arc::new(mfa_key),
            config: Arc::new(config),
            db,
            storage,
            secrets,
            passwords: Arc::new(Semaphore::new(1)),
            requests: Arc::new(Semaphore::new(16)),
            downloads: Arc::new(Semaphore::new(8)),
            share_downloads: Arc::new(Semaphore::new(4)),
            uploads: Arc::new(Semaphore::new(MAX_UPLOADS)),
            metadata: Arc::new(Semaphore::new(2)),
            filesystem: Arc::new(Semaphore::new(8)),
            pending_mutations: Arc::new(Semaphore::new(8)),
            usage_cache: Arc::new(Mutex::new(HashMap::new())),
            usage_scan: Arc::new(AsyncMutex::new(())),
            mutations: Arc::new(AsyncMutex::new(())),
            dummy_hash: Arc::new(dummy_hash),
            rate: Arc::new(Mutex::new((0, 0))),
            share_rate: Arc::new(Mutex::new((0, 0))),
            _lock: Arc::new(lock),
        })
    }

    pub fn now(&self) -> i64 {
        (self.secrets.now)()
    }
    pub fn random(&self) -> Result<String> {
        (self.secrets.random)()
    }

    pub fn start_folder_sizes(&self) -> tokio::task::JoinHandle<()> {
        crate::folder_sizes::start(self.clone())
    }

    pub fn limit_login(&self) -> Result<()> {
        self.limit_rate(&self.rate)
    }

    pub fn limit_share_open(&self) -> Result<()> {
        self.limit_rate(&self.share_rate)
    }

    fn limit_rate(&self, bucket: &Mutex<(i64, u32)>) -> Result<()> {
        let now = self.now();
        let mut rate = bucket.lock().map_err(|_| AppError::internal())?;
        if now - rate.0 >= 60 {
            *rate = (now, 0);
        }
        if rate.1 >= 30 {
            return Err(AppError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "Trop de tentatives. Réessayez dans une minute.",
            ));
        }
        rate.1 += 1;
        Ok(())
    }

    pub async fn create_user(
        &self,
        username: String,
        password: Zeroizing<String>,
        quota: u64,
    ) -> Result<User> {
        validate_username(&username)?;
        if quota == 0 || quota > i64::MAX as u64 {
            return Err(AppError::bad_request("Quota invalide."));
        }
        let id = self.random()?;
        let salt = self.random()?;
        let password_hash =
            tokio::task::spawn_blocking(move || hash_password(&password, &salt)).await??;
        let storage = self.storage.clone();
        let user = User {
            id,
            username,
            quota,
        };
        let created = user.clone();
        let now = self.now();
        self.db
            .call(move |db| {
                let transaction = db.transaction()?;
                let exists: bool = transaction.query_row(
                    "SELECT EXISTS(SELECT 1 FROM users WHERE username = ?1)",
                    [&created.username],
                    |row| row.get(0),
                )?;
                if exists {
                    return Err(AppError::new(
                        StatusCode::CONFLICT,
                        "Ce compte existe déjà.",
                    ));
                }
                storage.provision(&created.id)?;
                transaction.execute(
                    "INSERT INTO users(id, username, password_hash, quota, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        created.id,
                        created.username,
                        password_hash,
                        quota as i64,
                        now
                    ],
                )?;
                transaction.commit()?;
                Ok(())
            })
            .await?;
        Ok(user)
    }
}

fn secure_directory(path: &Path, created: bool) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if created {
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
        }
        if fs::metadata(path)?.permissions().mode() & 0o077 != 0 {
            return Err(AppError::bad_request(
                "Le répertoire de données doit être privé (chmod 700).",
            ));
        }
    }
    #[cfg(not(unix))]
    let _ = (path, created);
    Ok(())
}
