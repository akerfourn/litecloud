use std::sync::OnceLock;

use axum::{
    extract::Request,
    http::{HeaderValue, header::ACCEPT_LANGUAGE},
    middleware::Next,
    response::Response,
};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

mod messages;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Fr,
}

static CLI_LANGUAGE: OnceLock<Language> = OnceLock::new();

tokio::task_local! {
    static REQUEST_LANGUAGE: Language;
}

impl Language {
    pub(crate) fn from_code(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Self::En),
            "fr" => Some(Self::Fr),
            _ => None,
        }
    }

    pub(crate) fn code(self) -> &'static str {
        self.pick("en", "fr")
    }

    pub fn configure_cli(self) {
        let _ = CLI_LANGUAGE.set(self);
    }

    pub(crate) fn current() -> Self {
        REQUEST_LANGUAGE
            .try_get()
            .unwrap_or_else(|_| CLI_LANGUAGE.get().copied().unwrap_or_default())
    }

    pub(crate) fn pick<T>(self, english: T, french: T) -> T {
        match self {
            Self::En => english,
            Self::Fr => french,
        }
    }

    pub(crate) fn header(self) -> HeaderValue {
        HeaderValue::from_static(self.code())
    }
}

pub fn localized(message: &str) -> &str {
    match Language::current() {
        Language::En => messages::english(message),
        Language::Fr => messages::french(message),
    }
}

pub(crate) fn help_translation(message: &str, language: Language) -> Option<&'static str> {
    let (english, french) = match message {
        "Personal file storage and WebDAV server" => (
            "Personal file storage and WebDAV server",
            "Stockage personnel et serveur WebDAV",
        ),
        "Copier le stockage à l'arrêt vers un nouveau répertoire privé." => (
            "Copy stopped storage to a new private directory.",
            "Copier le stockage à l'arrêt vers un nouveau répertoire privé.",
        ),
        "Vérifier en lecture seule tous les contenus d'une sauvegarde." => (
            "Verify all backup contents without writing to the backup.",
            "Vérifier en lecture seule tous les contenus d'une sauvegarde.",
        ),
        "Restaurer vers un stockage neuf en révoquant les anciens accès." => (
            "Restore to fresh storage and revoke existing access.",
            "Restaurer vers un stockage neuf en révoquant les anciens accès.",
        ),
        "Générer un mapping privé depuis les comptes exportés et les dossiers locaux." => (
            "Prepare a private mapping from exported accounts and local folders.",
            "Générer un mapping privé depuis les comptes exportés et les dossiers locaux.",
        ),
        "Inventorier les fichiers locaux Nextcloud sans modifier les instances." => (
            "Inventory local Nextcloud files without modifying either instance.",
            "Inventorier les fichiers locaux Nextcloud sans modifier les instances.",
        ),
        "Copier les comptes et fichiers locaux vers un stockage LiteCloud neuf." => (
            "Copy accounts and local files into fresh LiteCloud storage.",
            "Copier les comptes et fichiers locaux vers un stockage LiteCloud neuf.",
        ),
        "Déplacer les fichiers sur le même volume, avec journal de reprise (Linux)." => (
            "Move files on the same filesystem with a recovery journal (Linux).",
            "Déplacer les fichiers sur le même volume, avec journal de reprise (Linux).",
        ),
        "Reprendre un déplacement à partir de son journal privé (Linux)." => (
            "Resume a move from its private journal (Linux).",
            "Reprendre un déplacement à partir de son journal privé (Linux).",
        ),
        "Rendre les fichiers à Nextcloud arrêté, sans écraser de chemin (Linux)." => (
            "Return files to a stopped Nextcloud instance without overwriting paths (Linux).",
            "Rendre les fichiers à Nextcloud arrêté, sans écraser de chemin (Linux).",
        ),
        _ => return None,
    };
    Some(language.pick(english, french))
}

pub(crate) async fn request_language(request: Request, next: Next) -> Response {
    let mut preferred = Language::En;
    let mut highest_quality = 0.0;
    for value in request.headers().get_all(ACCEPT_LANGUAGE) {
        let Ok(value) = value.to_str() else {
            continue;
        };
        for item in value.split(',') {
            let mut parts = item.split(';');
            let tag = parts.next().unwrap_or_default().trim();
            let primary = tag.split('-').next().unwrap_or_default();
            let language = if primary.eq_ignore_ascii_case("fr") {
                Language::Fr
            } else if primary.eq_ignore_ascii_case("en") || tag == "*" {
                Language::En
            } else {
                continue;
            };
            let quality = parts
                .find_map(|part| part.trim().strip_prefix("q="))
                .map_or(Some(1.0), |quality| quality.parse::<f32>().ok());
            if let Some(quality) = quality
                && (0.0..=1.0).contains(&quality)
                && quality > highest_quality
            {
                preferred = language;
                highest_quality = quality;
            }
        }
    }
    REQUEST_LANGUAGE.scope(preferred, next.run(request)).await
}
