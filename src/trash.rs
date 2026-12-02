//! Corbeille XDG (`$XDG_DATA_HOME/Trash/{files,info}`) : mise à la corbeille d'un élément avec
//! son fichier `.trashinfo`. Seule la corbeille personnelle est gérée : un élément situé sur un
//! autre système de fichiers est refusé plutôt que copié.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::model::{file_name, Error, Result};

/// Encode un chemin comme l'exige la spécification (pourcentage, `/` conservé).
pub fn encode_path(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut out = String::new();
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Contenu d'un fichier `.trashinfo`.
pub fn info_contents(original: &Path, deleted_at: &str) -> String {
    format!(
        "[Trash Info]\nPath={}\nDeletionDate={deleted_at}\n",
        encode_path(original)
    )
}

/// `dir` est la corbeille `files` ou l'un de ses descendants.
pub fn is_in_trash(dir: &Path, trash_files: &Path) -> bool {
    dir.starts_with(trash_files)
}

/// Met `path` dans la corbeille `trash_root` (qui contient `files` et `info`). Retourne
/// l'emplacement final.
pub fn move_to(path: &Path, trash_root: &Path, deleted_at: &str) -> Result<PathBuf> {
    let name = file_name(path);
    let fail = |why: &dyn std::fmt::Display| Error(format!("« {name} » : {why}"));
    let absolute = path.canonicalize().ok().filter(|_| {
        // Un lien symbolique est mis à la corbeille lui-même, pas sa cible.
        !path.is_symlink()
    });
    let original = match absolute {
        Some(p) => p,
        None => std::path::absolute(path).map_err(|e| fail(&e))?,
    };
    let files = trash_root.join("files");
    let infos = trash_root.join("info");
    if original.starts_with(trash_root) {
        return Err(fail(&"déjà dans la corbeille"));
    }
    fs::create_dir_all(&files).map_err(|e| fail(&e))?;
    fs::create_dir_all(&infos).map_err(|e| fail(&e))?;

    // Réserve un nom libre en créant atomiquement le fichier d'information.
    let (info_path, target) = (0u32..)
        .find_map(|n| {
            let candidate = if n == 0 {
                name.clone()
            } else {
                format!("{name}.{n}")
            };
            let info = infos.join(format!("{candidate}.trashinfo"));
            let target = files.join(&candidate);
            if target.symlink_metadata().is_ok() {
                return None;
            }
            let mut file = OpenOptions::new().write(true).create_new(true).open(&info).ok()?;
            match file.write_all(info_contents(&original, deleted_at).as_bytes()) {
                Ok(()) => Some((info, target)),
                Err(_) => {
                    let _ = fs::remove_file(&info);
                    None
                }
            }
        })
        .ok_or_else(|| fail(&"aucun nom libre"))?;

    if let Err(error) = fs::rename(path, &target) {
        let _ = fs::remove_file(&info_path);
        return Err(fail(&error));
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_special_characters() {
        assert_eq!(encode_path(Path::new("/a b/é.txt")), "/a%20b/%C3%A9.txt");
        assert_eq!(encode_path(Path::new("/x/y-z_1.~")), "/x/y-z_1.~");
    }

    #[test]
    fn info_format() {
        let text = info_contents(Path::new("/h/a b"), "2026-12-02T10:00:00");
        assert_eq!(
            text,
            "[Trash Info]\nPath=/h/a%20b\nDeletionDate=2026-12-02T10:00:00\n"
        );
    }

    #[test]
    fn detects_trash() {
        assert!(is_in_trash(Path::new("/t/files/x"), Path::new("/t/files")));
        assert!(!is_in_trash(Path::new("/t/filesx"), Path::new("/t/files")));
    }

    #[test]
    fn moves_file_and_writes_info() {
        let tmp = tempfile::tempdir().unwrap();
        let trash = tmp.path().join("Trash");
        let file = tmp.path().join("doc.txt");
        fs::write(&file, b"x").unwrap();
        let target = move_to(&file, &trash, "2026-12-02T10:00:00").unwrap();
        assert!(!file.exists());
        assert_eq!(target, trash.join("files/doc.txt"));
        let info = fs::read_to_string(trash.join("info/doc.txt.trashinfo")).unwrap();
        assert!(info.starts_with("[Trash Info]\nPath="));
        assert!(info.contains("DeletionDate=2026-12-02T10:00:00"));
    }

    #[test]
    fn picks_unique_names() {
        let tmp = tempfile::tempdir().unwrap();
        let trash = tmp.path().join("Trash");
        let mut targets = Vec::new();
        for _ in 0..3 {
            let file = tmp.path().join("doc");
            fs::write(&file, b"x").unwrap();
            targets.push(move_to(&file, &trash, "d").unwrap());
        }
        assert_eq!(targets[1], trash.join("files/doc.1"));
        assert_eq!(targets[2], trash.join("files/doc.2"));
        assert!(trash.join("info/doc.2.trashinfo").exists());
    }

    #[test]
    fn trashes_symlink_itself() {
        let tmp = tempfile::tempdir().unwrap();
        let trash = tmp.path().join("Trash");
        let dir = tmp.path().join("d");
        fs::create_dir(&dir).unwrap();
        let link = tmp.path().join("lien");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        move_to(&link, &trash, "d").unwrap();
        assert!(dir.is_dir());
        assert!(trash.join("files/lien").is_symlink());
    }

    #[test]
    fn missing_source_leaves_no_info() {
        let tmp = tempfile::tempdir().unwrap();
        let trash = tmp.path().join("Trash");
        assert!(move_to(&tmp.path().join("absent"), &trash, "d").is_err());
        assert_eq!(fs::read_dir(trash.join("info")).unwrap().count(), 0);
    }

    #[test]
    fn refuses_items_already_in_trash() {
        let tmp = tempfile::tempdir().unwrap();
        let trash = tmp.path().join("Trash");
        fs::create_dir_all(trash.join("files")).unwrap();
        let inside = trash.join("files/x");
        fs::write(&inside, b"x").unwrap();
        assert!(move_to(&inside, &trash, "d").is_err());
        assert!(inside.exists());
    }
}
