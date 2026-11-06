use crate::error::{AppError, Result};

pub fn validate_path(path: &str, allow_root: bool) -> Result<()> {
    match path_issue(path, allow_root) {
        None => Ok(()),
        Some(PathIssue::PathLimit) => Err(AppError::bad_request("Chemin vide ou trop long.")),
        Some(PathIssue::ReservedName) => Err(AppError::bad_request("Nom réservé par le système.")),
        Some(_) => Err(AppError::bad_request("Nom de fichier ou chemin invalide.")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathIssue {
    PathLimit,
    EmptyComponent,
    Traversal,
    ComponentLimit,
    TrailingDotOrSpace,
    ControlCharacter,
    WindowsCharacter,
    ReservedName,
}

impl PathIssue {
    pub(crate) fn explanation(self) -> &'static str {
        match self {
            Self::PathLimit => "chemin vide, supérieur à 1024 octets ou à 32 composants",
            Self::EmptyComponent => "composant de chemin vide",
            Self::Traversal => "composant . ou .. interdit",
            Self::ComponentLimit => "nom supérieur à 255 octets",
            Self::TrailingDotOrSpace => {
                "nom terminé par un point ou un espace (portabilité Windows)"
            }
            Self::ControlCharacter => "nom contenant un caractère de contrôle",
            Self::WindowsCharacter => {
                "nom contenant \\, :, *, ?, \", <, > ou | (portabilité Windows)"
            }
            Self::ReservedName => "nom réservé sous Windows (CON, AUX, NUL, COM1, etc.)",
        }
    }
}

pub(crate) fn path_issue(path: &str, allow_root: bool) -> Option<PathIssue> {
    if path.is_empty() && allow_root {
        return None;
    }
    if path.is_empty() || path.len() > 1024 || path.split('/').count() > 32 {
        return Some(PathIssue::PathLimit);
    }
    for component in path.split('/') {
        if component.is_empty() {
            return Some(PathIssue::EmptyComponent);
        }
        if component == "." || component == ".." {
            return Some(PathIssue::Traversal);
        }
        if component.len() > 255 {
            return Some(PathIssue::ComponentLimit);
        }
        if component.chars().any(char::is_control) {
            return Some(PathIssue::ControlCharacter);
        }
        if cfg!(windows) {
            if component.ends_with(['.', ' ']) {
                return Some(PathIssue::TrailingDotOrSpace);
            }
            if component
                .chars()
                .any(|character| "\\:*?\"<>|".contains(character))
            {
                return Some(PathIssue::WindowsCharacter);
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
                return Some(PathIssue::ReservedName);
            }
        }
    }
    None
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

#[cfg(test)]
mod tests {
    use super::{PathIssue, path_issue, validate_path};

    #[test]
    fn test_path_should_explain_rejections_without_changing_api_errors() {
        let cases = [
            ("a//b", PathIssue::EmptyComponent),
            ("a/../b", PathIssue::Traversal),
            ("a\nb", PathIssue::ControlCharacter),
            ("a\u{85}b", PathIssue::ControlCharacter),
        ];
        for (path, expected) in cases {
            assert_eq!(path_issue(path, false), Some(expected));
            let error = validate_path(path, false).expect_err("unsafe or incompatible path");
            let expected_message = if expected == PathIssue::ReservedName {
                "Nom réservé par le système."
            } else {
                "Nom de fichier ou chemin invalide."
            };
            assert_eq!(error.message, expected_message);
        }
    }

    #[test]
    fn test_path_should_apply_filename_constraints_to_the_server_platform() {
        for path in [
            "keys/key_*.png",
            "photo:12:30.jpg",
            "a?b|c<d>\".txt",
            "a\\b",
            "con.txt",
            "LPT9",
            "photo.",
            "photo ",
        ] {
            if cfg!(windows) {
                assert!(
                    validate_path(path, false).is_err(),
                    "Windows must reject {path:?}"
                );
            } else {
                assert!(
                    validate_path(path, false).is_ok(),
                    "Unix must preserve {path:?}"
                );
            }
        }
    }

    #[test]
    fn test_path_should_keep_existing_byte_depth_and_root_boundaries() {
        assert_eq!(path_issue("", true), None);
        assert_eq!(path_issue("", false), Some(PathIssue::PathLimit));
        assert_eq!(
            path_issue(&"a".repeat(256), false),
            Some(PathIssue::ComponentLimit)
        );
        assert_eq!(
            path_issue(&["a"; 33].join("/"), false),
            Some(PathIssue::PathLimit)
        );
        assert_eq!(path_issue(&["a"; 32].join("/"), false), None);
        assert_eq!(
            path_issue(&"é".repeat(128), false),
            Some(PathIssue::ComponentLimit)
        );
        for path in [
            "Photos/Été & souvenirs.jpg",
            "Documents/notes.txt",
            "LPT10",
            "a..b",
        ] {
            assert!(
                validate_path(path, false).is_ok(),
                "existing valid paths must remain valid"
            );
        }
    }
}
