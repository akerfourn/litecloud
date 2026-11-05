use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

use cap_std::fs::Dir;
use rusqlite::{Connection, params};

use super::{
    MoveRequest,
    access::{self, Attributes, Identity},
    journal::{self, AccountMove, Journal, Plan},
};
use crate::{
    database,
    error::{AppError, Result},
    migration::{self, Inventory, Report, Totals, credentials},
    offline::{self, LockedData, NewDirectory},
    security::Secrets,
    storage::{MAX_OBJECTS, valid_id},
};

const PENDING: &str = ".migration-pending";

pub(super) fn start(request: MoveRequest, secrets: &Secrets) -> Result<Report> {
    access::owner(request.uid, request.gid)?;
    let mut report = migration::inspect(&request.source, &request.mapping)?;
    if report.quotas_exceeded != 0 {
        return Err(AppError::bad_request(
            "Les quotas ne permettent pas la reprise de tous les fichiers.",
        ));
    }
    if report.totals.files + report.totals.directories + report.users.len() as u64 * 6 + 16
        > offline::MAX_NODES as u64
    {
        return Err(AppError::bad_request("Trop d'objets pour ce déplacement."));
    }
    let hashes = credentials::load(
        &request.accounts,
        report
            .users
            .iter()
            .map(|user| user.account.source_user.as_str()),
    )?;
    offline::validate_destination(&request.destination, &request.source)?;
    offline::validate_destination(&request.journal, &request.source)?;
    let source = offline::open_directory(&request.source)?;
    access::filesystem(&source)?;
    let source_identity = Identity::of(&source.dir_metadata()?);
    let parent = offline::open_directory(&parent(&request.destination)?)?;
    if Identity::of(&parent.dir_metadata()?).device != source_identity.device {
        return Err(AppError::bad_request(
            "Source et destination doivent être sur le même système de fichiers. Aucune copie de secours n'est effectuée.",
        ));
    }
    preflight(&source, &report, source_identity.device)?;
    report.operation = "move-dry-run".to_owned();
    if request.dry_run {
        return Ok(report);
    }
    prepare(&request, &source, report, hashes, secrets)?;
    recover(&request.journal, false)
}

fn parent(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path)?
        .parent()
        .ok_or_else(|| AppError::bad_request("Destination invalide."))?
        .canonicalize()
        .map_err(Into::into)
}

fn preflight(source: &Dir, report: &Report, device: u64) -> Result<()> {
    for inventory in &report.users {
        let home = migration::child_directory(source, &inventory.account.source_user)?;
        let files = migration::child_directory(&home, "files")?;
        access::validate(&files.dir_metadata()?, device)?;
        let mut remaining = MAX_OBJECTS;
        migration::scan(
            &files,
            "",
            &mut remaining,
            &mut Totals::default(),
            None,
            &mut |path, metadata| {
                access::validate(metadata, device)?;
                access::capabilities(&files, path, metadata)
            },
        )?;
    }
    Ok(())
}

pub(super) fn prepare(
    request: &MoveRequest,
    source: &Dir,
    report: Report,
    mut hashes: std::collections::HashMap<String, zeroize::Zeroizing<String>>,
    secrets: &Secrets,
) -> Result<()> {
    let mut target = NewDirectory::create(&request.destination, &request.source)?;
    let mut journal_root = NewDirectory::create(&request.journal, &request.source)?;
    if journal_root.path.starts_with(&target.path) || target.path.starts_with(&journal_root.path) {
        return Err(AppError::bad_request(
            "Le journal doit être extérieur au stockage LiteCloud.",
        ));
    }
    let data_lock = offline::lock(target.directory())?;
    let nonce = (secrets.random)()?;
    if !valid_id(&nonce) {
        return Err(AppError::internal());
    }
    pending(target.directory(), &nonce)?;
    offline::private_directory(target.directory(), "users")?;
    let mut native = database::open_connection(&target.path.join("litecloud.sqlite3"))?;
    let mut records = journal::initialize(journal_root.directory(), &journal_root.path)?;
    let transaction = native.transaction()?;
    let snapshots = records.transaction()?;
    let mut accounts = Vec::new();
    for inventory in &report.users {
        let hash = hashes
            .remove(&inventory.account.source_user)
            .ok_or_else(AppError::internal)?;
        accounts.push(snapshot(
            source,
            target.directory(),
            &transaction,
            &snapshots,
            inventory,
            &hash,
            secrets,
        )?);
    }
    let plan = Plan {
        version: 1,
        nonce,
        source: request.source.canonicalize()?,
        destination: target.path.clone(),
        source_identity: Identity::of(&source.dir_metadata()?),
        destination_identity: Identity::of(&target.directory().dir_metadata()?),
        journal_identity: Identity::of(&journal_root.directory().dir_metadata()?),
        uid: request.uid,
        gid: request.gid,
        accounts,
        report,
    };
    journal::save(&snapshots, &plan)?;
    snapshots.commit()?;
    transaction.commit()?;
    records.close().map_err(|(_, error)| error)?;
    native.close().map_err(|(_, error)| error)?;
    offline::sync(&target.directory().open_dir("users")?)?;
    // From this point recovery must keep both directories, including after a rename failure.
    journal_root.commit()?;
    target.commit()?;
    drop(data_lock);
    Ok(())
}

fn snapshot(
    source: &Dir,
    target: &Dir,
    database: &Connection,
    records: &Connection,
    inventory: &Inventory,
    hash: &str,
    secrets: &Secrets,
) -> Result<AccountMove> {
    let account = &inventory.account;
    let id = (secrets.random)()?;
    let generation = (secrets.random)()?;
    if !valid_id(&id) || !valid_id(&generation) {
        return Err(AppError::internal());
    }
    let home = migration::child_directory(source, &account.source_user)?;
    let files = migration::child_directory(&home, "files")?;
    let metadata = files.dir_metadata()?;
    let identity = Identity::of(&metadata);
    for directory in ["temporary", "trash", "chunks"] {
        offline::private_directory(target, &format!("users/{id}/{directory}"))?;
    }
    database.execute(
        "INSERT INTO users(id, username, password_hash, quota, enabled, created_at) VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![id, account.username, hash, account.quota as i64, (secrets.now)()]
    )?;
    journal::record(records, &id, "", &metadata)?;
    Journal::index(database, &id, "", &metadata, &generation)?;
    let mut totals = Totals::default();
    let mut remaining = MAX_OBJECTS;
    migration::scan(
        &files,
        "",
        &mut remaining,
        &mut totals,
        None,
        &mut |path, metadata| {
            access::validate(metadata, identity.device)?;
            access::capabilities(&files, path, metadata)?;
            journal::record(records, &id, path, metadata)?;
            Journal::index(database, &id, path, metadata, &generation)
        },
    )?;
    if totals != inventory.totals {
        return Err(AppError::bad_request(
            "La source a changé pendant la préparation du déplacement.",
        ));
    }
    offline::sync(&target.open_dir(format!("users/{id}"))?)?;
    Ok(AccountMove {
        id,
        source_user: account.source_user.clone(),
        identity,
    })
}

pub(super) fn recover(path: &Path, rollback: bool) -> Result<Report> {
    recover_with(path, rollback, &mut || Ok(()))
}

pub(super) fn recover_with(
    path: &Path,
    rollback: bool,
    after_rename: &mut impl FnMut() -> Result<()>,
) -> Result<Report> {
    let mut journal = Journal::open(path)?;
    let target = LockedData::open(&journal.plan.destination)?;
    let source = offline::open_directory(&journal.plan.source)?;
    if Identity::of(&source.dir_metadata()?) != journal.plan.source_identity
        || Identity::of(&target.directory.dir_metadata()?) != journal.plan.destination_identity
    {
        return Err(AppError::bad_request(
            "La source ou la destination a changé d'identité. Ne reprenez pas sur une autre copie.",
        ));
    }
    journal.source_guard(&source)?;
    if rollback {
        return return_files(&mut journal, &source, &target.directory, after_rename);
    }
    if matches!(journal.state.as_str(), "returning" | "returned") {
        return Err(AppError::bad_request(
            "Le retour Nextcloud a été engagé. Poursuivez avec migration rollback.",
        ));
    }
    if journal.state != "complete" {
        check_locations(&source, &target.directory, &journal.plan.accounts)?;
        pending(&target.directory, &journal.plan.nonce)?;
        journal.state("moving")?;
        for account in &journal.plan.accounts {
            move_account(&source, &target.directory, account, false, after_rename)?;
            let files = target
                .directory
                .open_dir(format!("users/{}/files", account.id))?;
            validate_tree(&journal, account, &files)?;
        }
        take_ownership(&target.directory, journal.plan.uid, journal.plan.gid)?;
        journal.state("complete")?;
    }
    clear_pending(&target.directory, &journal.plan.nonce)?;
    let mut report = journal.plan.report.clone();
    report.operation = "move-complete".to_owned();
    Ok(report)
}

fn move_account(
    source: &Dir,
    target: &Dir,
    account: &AccountMove,
    rollback: bool,
    after_rename: &mut impl FnMut() -> Result<()>,
) -> Result<()> {
    let (home, user, at_source) = location(source, target, account)?;
    if rollback && !at_source {
        access::rename(&user, "files", &home, "files")?;
        after_rename()?;
    } else if !rollback && at_source {
        access::rename(&home, "files", &user, "files")?;
        after_rename()?;
    }
    Ok(())
}

fn check_locations(source: &Dir, target: &Dir, accounts: &[AccountMove]) -> Result<()> {
    for account in accounts {
        location(source, target, account)?;
    }
    Ok(())
}

fn location(source: &Dir, target: &Dir, account: &AccountMove) -> Result<(Dir, Dir, bool)> {
    let home = migration::child_directory(source, &account.source_user)?;
    let user = target.open_dir(format!("users/{}", account.id))?;
    let source_identity = access::identity(&home, "files")?;
    let target_identity = access::identity(&user, "files")?;
    let at_source =
        source_identity.as_ref() == Some(&account.identity) && target_identity.is_none();
    let at_target =
        target_identity.as_ref() == Some(&account.identity) && source_identity.is_none();
    if !at_source && !at_target {
        return Err(AppError::bad_request(
            "Les chemins du compte sont occupés, manquants ou remplacés. Aucun écrasement n'est autorisé.",
        ));
    }
    Ok((home, user, at_source))
}

fn validate_tree(journal: &Journal, account: &AccountMove, files: &Dir) -> Result<()> {
    journal.validate_entry(&account.id, "", &files.dir_metadata()?)?;
    let mut totals = Totals::default();
    let mut remaining = MAX_OBJECTS;
    migration::scan(
        files,
        "",
        &mut remaining,
        &mut totals,
        None,
        &mut |path, metadata| {
            access::validate(metadata, account.identity.device)?;
            journal.validate_entry(&account.id, path, metadata)
        },
    )?;
    if totals.files + totals.directories + 1 != journal.count(&account.id)? {
        return Err(AppError::bad_request(
            "Un fichier a disparu depuis la préparation. Le stockage reste bloqué.",
        ));
    }
    Ok(())
}

fn take_ownership(root: &Dir, uid: u32, gid: u32) -> Result<()> {
    let mut remaining = offline::MAX_NODES;
    offline::walk(root, "", &mut remaining, None, &mut |path, metadata| {
        access::apply(
            root,
            path,
            &Attributes::private(uid, gid, metadata.is_dir()),
        )
    })?;
    access::apply(
        root,
        ".instance.lock",
        &Attributes::private(uid, gid, false),
    )?;
    access::apply(root, "", &Attributes::private(uid, gid, true))?;
    Ok(())
}

fn return_files(
    journal: &mut Journal,
    source: &Dir,
    target: &Dir,
    after_rename: &mut impl FnMut() -> Result<()>,
) -> Result<Report> {
    let mut report = journal.plan.report.clone();
    report.operation = "move-returned".to_owned();
    if journal.state == "returned" {
        return Ok(report);
    }
    check_locations(source, target, &journal.plan.accounts)?;
    pending(target, &journal.plan.nonce)?;
    journal.state("returning")?;
    report.totals = Totals::default();
    for account in &journal.plan.accounts {
        move_account(source, target, account, true, after_rename)?;
        let home = migration::child_directory(source, &account.source_user)?;
        let files = migration::child_directory(&home, "files")?;
        let totals = restore_permissions(journal, account, &files)?;
        let inventory = report
            .users
            .iter_mut()
            .find(|user| user.account.source_user == account.source_user)
            .ok_or_else(AppError::internal)?;
        inventory.totals = totals.clone();
        inventory.quota_exceeded = totals.bytes > inventory.account.quota;
        report.totals.files += totals.files;
        report.totals.directories += totals.directories;
        report.totals.bytes = report
            .totals
            .bytes
            .checked_add(totals.bytes)
            .ok_or_else(AppError::internal)?;
    }
    report.quotas_exceeded = report
        .users
        .iter()
        .filter(|user| user.quota_exceeded)
        .count();
    journal.returned(&report)?;
    // Keep .migration-pending: this LiteCloud storage no longer contains its live files.
    Ok(report)
}

fn restore_permissions(journal: &Journal, account: &AccountMove, files: &Dir) -> Result<Totals> {
    let root = files.dir_metadata()?;
    let original = journal
        .original(&account.id, &root)?
        .ok_or_else(AppError::internal)?;
    let mut totals = Totals::default();
    let mut remaining = MAX_OBJECTS;
    migration::scan(
        files,
        "",
        &mut remaining,
        &mut totals,
        None,
        &mut |path, metadata| {
            access::validate(metadata, account.identity.device)?;
            let attributes = journal.original(&account.id, metadata)?.unwrap_or_else(|| {
                Attributes::private(original.uid, original.gid, metadata.is_dir())
            });
            access::apply(files, path, &attributes)
        },
    )?;
    access::apply(files, "", &original)?;
    Ok(totals)
}

fn pending(root: &Dir, nonce: &str) -> Result<()> {
    let content = format!("{nonce}\n");
    match root.symlink_metadata(PENDING) {
        Ok(metadata) => {
            if !metadata.is_file()
                || metadata.is_symlink()
                || metadata.len() != content.len() as u64
            {
                return Err(AppError::bad_request("Marqueur de migration inattendu."));
            }
            let mut actual = String::new();
            root.open(PENDING)?.take(128).read_to_string(&mut actual)?;
            if actual != content {
                return Err(AppError::bad_request(
                    "Ce stockage est réservé par une autre migration.",
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut file = offline::new_file(root, PENDING)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
            offline::sync(root)?;
        }
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn clear_pending(root: &Dir, nonce: &str) -> Result<()> {
    match root.symlink_metadata(PENDING) {
        Ok(_) => {
            pending(root, nonce)?;
            root.remove_file(PENDING)?;
            offline::sync(root)?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}
