//! Emplacements nommés (« home », « documents »…) et dossiers de l'utilisateur.

use std::path::{Path, PathBuf};

/// Dossier personnel, ou la racine si `HOME` n'est pas défini.
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Racine des données utilisateur (`$XDG_DATA_HOME`, sinon `~/.local/share`).
pub fn data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home_dir().join(".local/share"))
}

/// Dossier `files` de la corbeille XDG.
pub fn trash_files_dir() -> PathBuf {
    data_home().join("Trash/files")
}

/// Cherche `XDG_<key>_DIR` dans le contenu d'un fichier `user-dirs.dirs`.
pub fn parse_user_dir(contents: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let name = format!("XDG_{key}_DIR");
    contents.lines().find_map(|line| {
        let value = line.trim().strip_prefix(&name)?.trim_start().strip_prefix('=')?;
        let value = value.trim().trim_matches('"');
        let path = match value.strip_prefix("$HOME") {
            Some(rest) => home.join(rest.trim_start_matches('/')),
            None => PathBuf::from(value),
        };
        path.is_absolute().then_some(path)
    })
}

fn user_dir(key: &str, fallback: &str) -> PathBuf {
    let home = home_dir();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    std::fs::read_to_string(config.join("user-dirs.dirs"))
        .ok()
        .and_then(|contents| parse_user_dir(&contents, key, &home))
        .filter(|path| path.is_dir())
        .unwrap_or_else(|| home.join(fallback))
}

/// Emplacements proposés dans la barre latérale, dans l'ordre d'affichage.
pub const PLACES: [(&str, &str); 4] = [
    ("home", "Dossier personnel"),
    ("documents", "Documents"),
    ("downloads", "Téléchargements"),
    ("trash", "Corbeille"),
];

/// Résout « home », « documents », « downloads », « trash » ; tout autre texte est un chemin.
/// La corbeille est créée au besoin.
pub fn resolve(place: &str) -> PathBuf {
    match place {
        "home" => home_dir(),
        "documents" => user_dir("DOCUMENTS", "Documents"),
        "downloads" => user_dir("DOWNLOAD", "Downloads"),
        "trash" => {
            let trash = trash_files_dir();
            if let Err(error) = std::fs::create_dir_all(&trash) {
                tracing::warn!("création de la corbeille impossible : {error}");
            }
            trash
        }
        other => PathBuf::from(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_user_dirs() {
        let home = Path::new("/home/u");
        let text = "# commentaire\nXDG_DOCUMENTS_DIR=\"$HOME/Docs\"\nXDG_DOWNLOAD_DIR=\"/data/dl\"\n";
        assert_eq!(
            parse_user_dir(text, "DOCUMENTS", home),
            Some(PathBuf::from("/home/u/Docs"))
        );
        assert_eq!(
            parse_user_dir(text, "DOWNLOAD", home),
            Some(PathBuf::from("/data/dl"))
        );
        assert_eq!(parse_user_dir(text, "MUSIC", home), None);
    }

    #[test]
    fn ignores_relative_values() {
        assert_eq!(
            parse_user_dir("XDG_DOCUMENTS_DIR=\"docs\"", "DOCUMENTS", Path::new("/h")),
            None
        );
    }
}
