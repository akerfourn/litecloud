use crate::{
    auth,
    database::User,
    error::{AppError, Result},
    files, maintenance,
    security::{
        MIN_PASSWORD_CHARACTERS, hash_password, validate_password, validate_stored_hash,
        validate_username,
    },
    state::AppState,
};
use clap::{Parser, Subcommand};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, Read, Write},
    path::PathBuf,
};
use zeroize::Zeroizing;

pub use crate::backup::BackupCommand;
pub use crate::migration::MigrationCommand;

#[derive(Parser)]
#[command(
    name = "litecloud-server",
    version,
    about = "Stockage personnel et serveur WebDAV"
)]
pub struct Arguments {
    #[command(subcommand)]
    pub command: Option<Command>,
}
#[derive(Subcommand)]
pub enum Command {
    Serve,
    Backup {
        #[command(subcommand)]
        command: BackupCommand,
    },
    Migration {
        #[command(subcommand)]
        command: MigrationCommand,
    },
    Users {
        #[command(subcommand)]
        command: UserCommand,
    },
    Reindex {
        username: String,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
}
#[derive(Subcommand)]
pub enum UserCommand {
    Add {
        username: String,
        #[arg(long, default_value_t = 10)]
        quota_gib: u64,
        #[arg(long)]
        password_stdin: bool,
    },
    Password {
        username: String,
        #[arg(long)]
        password_stdin: bool,
    },
    Disable {
        username: String,
    },
    Enable {
        username: String,
    },
    Admin {
        username: String,
        #[arg(long)]
        remove: bool,
    },
    ResetTotp {
        username: String,
    },
    List,
    Export {
        #[arg(long)]
        output: Option<PathBuf>,
    },
    RevokeAll,
    Import {
        manifest: PathBuf,
    },
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u32,
    users: Vec<UserRecord>,
}
#[derive(Serialize, Deserialize)]
struct UserRecord {
    id: String,
    username: String,
    quota: u64,
}

pub async fn run(state: AppState, command: Command) -> Result<()> {
    match command {
        Command::Serve | Command::Backup { .. } | Command::Migration { .. } => {
            unreachable!("handled by main")
        }
        Command::Users { command } => users(&state, command).await,
        Command::Reindex {
            username,
            dry_run,
            json,
        } => {
            let report = maintenance::reindex(&state, username, dry_run).await?;
            if json {
                serde_json::to_writer(io::stdout().lock(), &report)
                    .map_err(|_| AppError::internal())?;
                println!();
            } else if report.dry_run {
                println!(
                    "Simulation : {} entrées à réindexer, {} entrées obsolètes à retirer.",
                    report.entries, report.removed
                );
            } else {
                println!(
                    "{} entrées réindexées ; {} entrées obsolètes retirées.",
                    report.entries, report.removed
                );
            }
            Ok(())
        }
    }
}

pub async fn run_backup(command: BackupCommand) -> Result<()> {
    let (report, json) =
        tokio::task::spawn_blocking(move || crate::backup::execute(command)).await??;
    if json {
        serde_json::to_writer(io::stdout().lock(), &report).map_err(|_| AppError::internal())?;
        println!();
    } else {
        println!(
            "Opération terminée : {} fichiers, {} dossiers, {} octets ; {} accès révoqués.",
            report.stats.files,
            report.stats.directories,
            report.stats.bytes,
            report.revoked_accesses
        );
    }
    Ok(())
}

pub async fn run_migration(command: MigrationCommand) -> Result<()> {
    let (report, json) =
        tokio::task::spawn_blocking(move || crate::migration::execute(command)).await??;
    if json || report.operation == "prepare" {
        serde_json::to_writer_pretty(io::stdout().lock(), &report)
            .map_err(|_| AppError::internal())?;
        println!();
    } else if report.operation == "import" {
        println!(
            "Import terminé : {} fichiers, {} dossiers, {} octets. Comptes inactifs ; utilisez users enable après vérification de leurs accès.",
            report.totals.files, report.totals.directories, report.totals.bytes
        );
    } else if report.operation == "move-complete" {
        println!(
            "Déplacement terminé sans copie des contenus : {} fichiers, {} dossiers, {} octets. Comptes inactifs ; vérifiez leurs accès avant users enable.",
            report.totals.files, report.totals.directories, report.totals.bytes
        );
    } else if report.operation == "move-returned" {
        println!(
            "Fichiers rendus à Nextcloud ; LiteCloud reste bloqué. Réindexez Nextcloud avant de réactiver ses clients."
        );
    } else if report.operation == "move-dry-run" {
        println!(
            "Simulation du déplacement : {} fichiers, {} dossiers, {} octets. Aucun fichier déplacé ni permission changée.",
            report.totals.files, report.totals.directories, report.totals.bytes
        );
    } else {
        println!(
            "Inventaire uniquement : {} fichiers, {} dossiers, {} octets ; {} quotas dépassés. Aucun compte ni fichier importé.",
            report.totals.files,
            report.totals.directories,
            report.totals.bytes,
            report.quotas_exceeded
        );
    }
    Ok(())
}

async fn users(state: &AppState, command: UserCommand) -> Result<()> {
    match command {
        UserCommand::Add {
            username,
            quota_gib,
            password_stdin,
        } => {
            let quota = quota_gib
                .checked_mul(1 << 30)
                .ok_or_else(|| AppError::bad_request("Quota trop grand."))?;
            let user = state
                .create_user(username, read_password(password_stdin)?, quota)
                .await?;
            println!("Compte {} créé.", user.username);
        }
        UserCommand::Password {
            username,
            password_stdin,
        } => {
            let id = state
                .db
                .call(move |db| {
                    Ok(db.query_row(
                        "SELECT id FROM users WHERE username = ?1",
                        [username],
                        |row| row.get::<_, String>(0),
                    )?)
                })
                .await?;
            let password = read_password(password_stdin)?;
            let salt = state.random()?;
            let hash =
                files::blocking(&state.filesystem, move || hash_password(&password, &salt)).await?;
            auth::replace_password(state, id.clone(), None, hash).await?;
            state
                .db
                .call(move |db| {
                    db.execute("UPDATE users SET enabled = 1 WHERE id = ?1", [id])?;
                    Ok(())
                })
                .await?;
            println!("Mot de passe remplacé ; sessions et appareils révoqués. Compte activé.");
        }
        UserCommand::Enable { username } => {
            state
                .db
                .call(move |db| {
                    let hash: String = db
                        .query_row(
                            "SELECT password_hash FROM users WHERE username = ?1",
                            [&username],
                            |row| row.get(0),
                        )
                        .optional()?
                        .ok_or_else(|| AppError::bad_request("Utilisateur introuvable."))?;
                    validate_stored_hash(&hash)?;
                    db.execute(
                        "UPDATE users SET enabled = 1 WHERE username = ?1",
                        [username],
                    )?;
                    Ok(())
                })
                .await?;
            println!("Compte activé ; mot de passe conservé.");
        }
        UserCommand::Disable { username } => {
            state
                .db
                .call(move |db| {
                    let transaction = db.transaction()?;
                    let id: String = transaction.query_row(
                        "SELECT id FROM users WHERE username = ?1",
                        [username],
                        |row| row.get(0),
                    )?;
                    transaction.execute("UPDATE users SET enabled = 0 WHERE id = ?1", [&id])?;
                    auth::revoke_user_access(&transaction, &id)?;
                    transaction.commit()?;
                    Ok(())
                })
                .await?;
            println!("Compte désactivé ; fichiers conservés.");
        }
        UserCommand::Admin { username, remove } => {
            state
                .db
                .call(move |db| crate::admin::set_role(db, &username, !remove))
                .await?;
            println!(
                "Rôle administrateur modifié ; sessions web révoquées. L'accès admin exige le 2FA."
            );
        }
        UserCommand::ResetTotp { username } => {
            state
                .db
                .call(move |db| crate::mfa::reset(db, &username))
                .await?;
            println!(
                "2FA réinitialisé ; sessions et appareils révoqués. Le statut admin reste soumis à une nouvelle configuration 2FA."
            );
        }
        UserCommand::List => {
            let users = state
                .db
                .call(|db| {
                    Ok(db
                        .prepare("SELECT username, enabled, is_admin, EXISTS(SELECT 1 FROM totp_credentials WHERE user_id = users.id) FROM users ORDER BY username")?
                        .query_map([], |row| {
                            Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?, row.get::<_, bool>(2)?, row.get::<_, bool>(3)?))
                        })?
                        .collect::<rusqlite::Result<Vec<_>>>()?)
                })
                .await?;
            for (username, enabled, admin, mfa) in users {
                let status = if enabled { "actif" } else { "inactif" };
                let role = if admin { "admin" } else { "utilisateur" };
                let factor = if mfa {
                    "2FA activé"
                } else {
                    "2FA non configuré"
                };
                println!("{username}\t{status}\t{role}\t{factor}");
            }
        }
        UserCommand::Export { output } => {
            let users = state
                .db
                .users()
                .await?
                .into_iter()
                .map(
                    |User {
                         id,
                         username,
                         quota,
                     }| UserRecord {
                        id,
                        username,
                        quota,
                    },
                )
                .collect();
            let manifest = Manifest { version: 1, users };
            if let Some(path) = output {
                let mut options = std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let file = options.open(path)?;
                serde_json::to_writer_pretty(&file, &manifest).map_err(|_| AppError::internal())?;
                file.sync_all()?;
                println!("Identités exportées sans mot de passe ni jeton.");
            } else {
                serde_json::to_writer_pretty(io::stdout().lock(), &manifest)
                    .map_err(|_| AppError::internal())?;
                println!();
            }
        }
        UserCommand::RevokeAll => {
            state
                .db
                .call(|db| {
                    let transaction = db.transaction()?;
                    transaction.execute_batch(
                        "DELETE FROM sessions; DELETE FROM app_tokens; DELETE FROM login_flows; DELETE FROM login_challenges; DELETE FROM totp_setups; DELETE FROM account_links; DELETE FROM public_shares;",
                    )?;
                    transaction.commit()?;
                    Ok(())
                })
                .await?;
            println!("Toutes les sessions et tous les appareils ont été révoqués.");
        }
        UserCommand::Import { manifest } => import_users(state, manifest).await?,
    }
    Ok(())
}

fn read_password(stdin: bool) -> Result<Zeroizing<String>> {
    if stdin {
        let mut password = Zeroizing::new(String::new());
        io::stdin().lock().take(1026).read_line(&mut password)?;
        while password.ends_with(['\r', '\n']) {
            password.pop();
        }
        return Ok(password);
    }
    let password = prompt_password(&format!(
        "Mot de passe ({MIN_PASSWORD_CHARACTERS} caractères minimum) : "
    ))?;
    validate_password(&password)?;
    let confirmation = prompt_password("Confirmer : ")?;
    if *password != *confirmation {
        return Err(AppError::bad_request("Les mots de passe diffèrent."));
    }
    Ok(password)
}

fn prompt_password(prompt: &str) -> io::Result<Zeroizing<String>> {
    // Rust's console writer preserves Unicode independently of the Windows code page.
    {
        let mut output = io::stderr().lock();
        output.write_all(prompt.as_bytes())?;
        output.flush()?;
    }
    Ok(Zeroizing::new(rpassword::read_password()?))
}

async fn import_users(state: &AppState, path: PathBuf) -> Result<()> {
    let manifest: Manifest = serde_json::from_reader(std::fs::File::open(path)?.take(1_048_576))
        .map_err(|_| AppError::bad_request("Manifeste invalide."))?;
    if manifest.version != 1 || manifest.users.len() > 1000 {
        return Err(AppError::bad_request(
            "Version ou taille de manifeste non prise en charge.",
        ));
    }
    let storage = state.storage.clone();
    let now = state.now();
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            for user in manifest.users {
                validate_username(&user.username)?;
                if !crate::storage::valid_id(&user.id)
                    || user.quota == 0
                    || user.quota > i64::MAX as u64
                {
                    return Err(AppError::bad_request("Identité ou quota invalide."));
                }
                storage.user(&user.id)?;
                transaction.execute(
                    "INSERT INTO users(id, username, quota, password_hash, enabled, created_at)
                 VALUES (?1, ?2, ?3, '', 0, ?4)",
                    params![user.id, user.username, user.quota as i64, now],
                )?;
            }
            transaction.commit()?;
            Ok(())
        })
        .await?;
    println!(
        "Comptes importés inactifs. Utilisez users password pour attribuer de nouveaux accès."
    );
    Ok(())
}
