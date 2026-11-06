use crate::{
    error::Result,
    paths::{path_issue, validate_path},
};

/// Source names are shown only on the offline CLI's stderr, never in HTTP errors.
pub(super) fn source_path(path: &str, label: &str) -> Result<()> {
    validate_path(path, false).inspect_err(|_| {
        if let Some(issue) = path_issue(path, false) {
            eprintln!(
                "{label} refusé : {path:?}\nRaison : {}.",
                issue.explanation()
            );
        }
    })
}
