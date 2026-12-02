//! Logique pure du gestionnaire : contenu trié d'un dossier, validation des noms, création et
//! renommage, formatage des tailles et des dates. Aucune opération ne supprime définitivement.

use std::cmp::Ordering;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Erreur présentable à l'utilisateur (le message est déjà en français).
#[derive(Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// Une entrée d'un dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

/// Ordre d'affichage : dossiers d'abord, puis nom sans tenir compte de la casse.
pub fn compare(a: &Entry, b: &Entry) -> Ordering {
    b.is_dir
        .cmp(&a.is_dir)
        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        .then_with(|| a.name.cmp(&b.name))
}

/// Contenu de `dir`, trié. Les entrées illisibles sont ignorées ; les fichiers cachés (nom
/// commençant par un point) ne sont inclus que si `show_hidden`.
pub fn list_dir(dir: &Path, show_hidden: bool) -> Result<Vec<Entry>> {
    let reader =
        fs::read_dir(dir).map_err(|e| Error(format!("Dossier inaccessible : {} ({e})", dir.display())))?;
    let mut entries: Vec<Entry> = reader
        .filter_map(|item| {
            let item = item.ok()?;
            let name = item.file_name().to_string_lossy().into_owned();
            if !show_hidden && name.starts_with('.') {
                return None;
            }
            let path = item.path();
            // Suit les liens symboliques ; un lien cassé reste listé comme fichier.
            let meta = fs::metadata(&path).or_else(|_| item.metadata()).ok()?;
            Some(Entry {
                name,
                is_dir: meta.is_dir(),
                size: meta.len(),
                modified: meta.modified().ok(),
                path,
            })
        })
        .collect();
    entries.sort_by(compare);
    Ok(entries)
}

/// Vérifie qu'un nom de fichier est utilisable (non vide, ni « . » ni « .. », sans « / »).
pub fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\0') {
        return Err(Error("Nom invalide.".into()));
    }
    Ok(())
}

fn exists_or_link(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// Crée le dossier `name` dans `parent`.
pub fn create_folder(parent: &Path, name: &str) -> Result<PathBuf> {
    validate_name(name)?;
    let target = parent.join(name);
    if exists_or_link(&target) {
        return Err(Error(format!("« {name} » existe déjà.")));
    }
    fs::create_dir(&target).map_err(|e| Error(format!("Impossible de créer « {name} » ({e}).")))?;
    Ok(target)
}

/// Renomme `source` en `name` dans le même dossier, sans jamais écraser un élément existant
/// (lien cassé compris). Retourne le nouveau chemin.
pub fn rename(source: &Path, name: &str) -> Result<PathBuf> {
    validate_name(name)?;
    let target = source.with_file_name(name);
    if target == source {
        return Ok(target);
    }
    if exists_or_link(&target) {
        return Err(Error(format!("« {name} » existe déjà.")));
    }
    let old = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    fs::rename(source, &target).map_err(|e| Error(format!("Impossible de renommer « {old} » ({e}).")))?;
    Ok(target)
}

/// Chemin absolu nettoyé lexicalement (« . » et « .. » résolus), sans toucher au disque.
pub fn clean_path(path: &Path) -> PathBuf {
    use std::path::Component;
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// Taille lisible (unités SI, une décimale au-delà de l'octet), ex. « 1,5 Ko ».
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["Ko", "Mo", "Go", "To", "Po"];
    if bytes < 1000 {
        return format!("{bytes} o");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    let text = format!("{value:.1}").replace('.', ",");
    format!("{} {}", text.strip_suffix(",0").unwrap_or(&text), UNITS[unit])
}

/// Date de modification au format local court, ex. « 02/12/2026 14:30 ».
pub fn format_date(time: SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(time)
        .format("%d/%m/%Y %H:%M")
        .to_string()
}

/// Dernier composant d'un chemin, pour l'affichage.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(dir: &Path, name: &str) {
        fs::write(dir.join(name), b"x").unwrap();
    }

    #[test]
    fn lists_dirs_first_then_case_insensitive() {
        let tmp = tempfile::tempdir().unwrap();
        touch(tmp.path(), "banane");
        touch(tmp.path(), "Avocat");
        touch(tmp.path(), "cerise");
        fs::create_dir(tmp.path().join("zèbre")).unwrap();
        fs::create_dir(tmp.path().join("Alpha")).unwrap();
        let names: Vec<_> = list_dir(tmp.path(), false)
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["Alpha", "zèbre", "Avocat", "banane", "cerise"]);
    }

    #[test]
    fn hides_dotfiles_unless_asked() {
        let tmp = tempfile::tempdir().unwrap();
        touch(tmp.path(), ".caché");
        touch(tmp.path(), "visible");
        assert_eq!(list_dir(tmp.path(), false).unwrap().len(), 1);
        assert_eq!(list_dir(tmp.path(), true).unwrap().len(), 2);
    }

    #[test]
    fn list_missing_dir_fails() {
        assert!(list_dir(Path::new("/nonexistent/opela"), false).is_err());
    }

    #[test]
    fn broken_symlink_is_listed() {
        let tmp = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("/nonexistent/x", tmp.path().join("lien")).unwrap();
        let entries = list_dir(tmp.path(), false).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].is_dir);
    }

    #[test]
    fn validates_names() {
        for bad in ["", ".", "..", "a/b", "a\0b"] {
            assert!(validate_name(bad).is_err(), "{bad:?}");
        }
        assert!(validate_name("ok.txt").is_ok());
        assert!(validate_name("..doc").is_ok());
    }

    #[test]
    fn creates_folder_and_refuses_duplicates() {
        let tmp = tempfile::tempdir().unwrap();
        let made = create_folder(tmp.path(), "nouveau").unwrap();
        assert!(made.is_dir());
        assert!(create_folder(tmp.path(), "nouveau").is_err());
        assert!(create_folder(tmp.path(), "a/b").is_err());
    }

    #[test]
    fn renames_without_overwriting() {
        let tmp = tempfile::tempdir().unwrap();
        touch(tmp.path(), "a");
        touch(tmp.path(), "b");
        let target = rename(&tmp.path().join("a"), "c").unwrap();
        assert_eq!(target, tmp.path().join("c"));
        assert!(target.exists() && !tmp.path().join("a").exists());
        assert!(rename(&tmp.path().join("c"), "b").is_err());
        assert!(tmp.path().join("c").exists());
        // Renommer vers soi-même est sans effet.
        assert!(rename(&tmp.path().join("c"), "c").is_ok());
    }

    #[test]
    fn rename_refuses_dangling_symlink_target() {
        let tmp = tempfile::tempdir().unwrap();
        touch(tmp.path(), "a");
        std::os::unix::fs::symlink("/nonexistent/x", tmp.path().join("lien")).unwrap();
        assert!(rename(&tmp.path().join("a"), "lien").is_err());
    }

    #[test]
    fn cleans_paths() {
        assert_eq!(clean_path(Path::new("/a/./b/../c/")), PathBuf::from("/a/c"));
        assert_eq!(clean_path(Path::new("/../..")), PathBuf::from("/"));
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(format_size(0), "0 o");
        assert_eq!(format_size(999), "999 o");
        assert_eq!(format_size(1000), "1 Ko");
        assert_eq!(format_size(1500), "1,5 Ko");
        assert_eq!(format_size(2_500_000), "2,5 Mo");
        assert!(format_size(u64::MAX).ends_with("Po"));
    }

    #[test]
    fn formats_dates() {
        let text = format_date(SystemTime::UNIX_EPOCH);
        assert_eq!(text.len(), 16);
        assert_eq!(&text[2..3], "/");
    }
}
