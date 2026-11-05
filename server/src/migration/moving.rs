use std::path::{Path, PathBuf};

use super::Report;
#[cfg(not(target_os = "linux"))]
use crate::error::AppError;
use crate::{error::Result, security::Secrets};

pub(super) const SOURCE_GUARD: &str = ".litecloud-move.json";

#[derive(clap::Args)]
pub struct MoveRequest {
    pub source: PathBuf,
    pub mapping: PathBuf,
    pub accounts: PathBuf,
    pub destination: PathBuf,
    pub journal: PathBuf,
    #[arg(long)]
    pub uid: u32,
    #[arg(long)]
    pub gid: u32,
    #[arg(long)]
    pub dry_run: bool,
    #[arg(long)]
    pub json: bool,
}

#[cfg(target_os = "linux")]
mod access;
#[cfg(target_os = "linux")]
mod journal;
#[cfg(all(test, target_os = "linux"))]
mod tests;
#[cfg(target_os = "linux")]
mod transfer;

#[cfg(target_os = "linux")]
pub fn start(request: MoveRequest, secrets: &Secrets) -> Result<Report> {
    transfer::start(request, secrets)
}

#[cfg(target_os = "linux")]
pub fn recover(path: &Path, rollback: bool) -> Result<Report> {
    transfer::recover(path, rollback)
}

#[cfg(not(target_os = "linux"))]
pub fn start(_request: MoveRequest, _secrets: &Secrets) -> Result<Report> {
    Err(AppError::bad_request(
        "Le déplacement journalisé nécessite Linux.",
    ))
}

#[cfg(not(target_os = "linux"))]
pub fn recover(_path: &Path, _rollback: bool) -> Result<Report> {
    Err(AppError::bad_request(
        "Le déplacement journalisé nécessite Linux.",
    ))
}
