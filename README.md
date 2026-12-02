# Opela — Fichiers

Gestionnaire de fichiers d'Opela, écrit en Rust avec Slint (crate `opela-files`).

```
opela-files [home|documents|downloads|trash|<chemin>]
```

- `src/model.rs` : contenu trié d'un dossier, validation des noms, création, renommage, formats.
- `src/trash.rs` : corbeille XDG (`~/.local/share/Trash/{files,info}`) ; rien n'est supprimé définitivement.
- `src/places.rs` : emplacements nommés et dossiers utilisateur (`user-dirs.dirs`).
- `ui/` : interface Slint (barre latérale, liste, boîte de saisie de nom).

Clavier : flèches, Entrée (ouvrir), Retour arrière (dossier parent), F2 (renommer), Suppr (corbeille), Ctrl+Q.

Sous-module `apps/files` d'[Opela](https://github.com/Linux-LMD/opela), à construire depuis le dépôt principal :
```
git clone --recurse-submodules https://github.com/Linux-LMD/opela.git
cargo build -p opela-files
```
