use crate::{
    error::Result,
    language::{Language, localized},
    paths::{path_issue, validate_path},
};

/// Source names are shown only on the offline CLI's stderr, never in HTTP errors.
pub(super) fn source_path(path: &str, label: &str) -> Result<()> {
    validate_path(path, false).inspect_err(|_| {
        if let Some(issue) = path_issue(path, false) {
            let label = localized(label);
            let reason = localized(issue.explanation());
            match Language::current() {
                Language::En => eprintln!("{label} rejected: {path:?}\nReason: {reason}."),
                Language::Fr => eprintln!("{label} refusé : {path:?}\nRaison : {reason}."),
            }
        }
    })
}
