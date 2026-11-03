use crate::error::{AppError, Result};

pub fn validate_path(path: &str, allow_root: bool) -> Result<()> {
    if path.is_empty() && allow_root {
        return Ok(());
    }
    if path.is_empty() || path.len() > 1024 || path.split('/').count() > 32 {
        return Err(AppError::bad_request("Chemin vide ou trop long."));
    }
    for component in path.split('/') {
        if component.is_empty()
            || component == "."
            || component == ".."
            || component.len() > 255
            || component.ends_with(['.', ' '])
            || component
                .chars()
                .any(|character| character.is_control() || "\\:*?\"<>|".contains(character))
        {
            return Err(AppError::bad_request("Nom de fichier ou chemin invalide."));
        }
        let stem = component
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && matches!(stem.as_bytes()[3], b'1'..=b'9'))
        {
            return Err(AppError::bad_request("Nom réservé par le système."));
        }
    }
    Ok(())
}

pub fn parent(path: &str) -> &str {
    path.rsplit_once('/')
        .map(|(parent, _)| parent)
        .unwrap_or("")
}
pub fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or("")
}

pub fn ancestors(path: &str) -> Vec<String> {
    let mut result = vec![String::new()];
    let mut current = parent(path);
    while !current.is_empty() {
        result.push(current.to_owned());
        current = parent(current);
    }
    result
}
