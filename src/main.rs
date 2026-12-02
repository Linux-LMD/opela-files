//! opela-files : gestionnaire de fichiers d'Opela.
//!
//! Usage : `opela-files [home|documents|downloads|trash|<chemin>]`.

mod model;
mod places;
mod trash;

slint::include_modules!();

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use model::{Entry, Error};

/// Cible de la boîte de saisie ouverte.
enum Prompt {
    NewFolder,
    Rename(PathBuf),
}

/// État du gestionnaire, partagé entre les rappels de l'interface.
struct State {
    path: PathBuf,
    show_hidden: bool,
    entries: Vec<Entry>,
    selection: HashSet<PathBuf>,
    prompt: Option<Prompt>,
    rows: Rc<VecModel<FileEntry>>,
}

fn row_of(entry: &Entry, selected: bool) -> FileEntry {
    FileEntry {
        name: entry.name.as_str().into(),
        path: entry.path.to_string_lossy().as_ref().into(),
        is_dir: entry.is_dir,
        size: if entry.is_dir {
            SharedString::new()
        } else {
            model::format_size(entry.size).into()
        },
        modified: entry.modified.map(model::format_date).unwrap_or_default().into(),
        selected,
    }
}

impl State {
    fn in_trash(&self) -> bool {
        trash::is_in_trash(&self.path, &places::trash_files_dir())
    }

    fn can_go_up(&self) -> bool {
        self.path.parent().is_some()
    }

    /// Relit le dossier ; retourne `true` si l'affichage a changé.
    fn refresh(&mut self) -> Result<bool, Error> {
        let entries = model::list_dir(&self.path, self.show_hidden)?;
        let existing: HashSet<&PathBuf> = entries.iter().map(|e| &e.path).collect();
        self.selection.retain(|p| existing.contains(p));
        if entries == self.entries {
            return Ok(false);
        }
        self.entries = entries;
        self.sync_rows();
        Ok(true)
    }

    fn sync_rows(&self) {
        let rows: Vec<FileEntry> = self
            .entries
            .iter()
            .map(|e| row_of(e, self.selection.contains(&e.path)))
            .collect();
        self.rows.set_vec(rows);
    }

    fn select_only(&mut self, index: usize) {
        self.selection.clear();
        if let Some(entry) = self.entries.get(index) {
            self.selection.insert(entry.path.clone());
        }
        self.sync_rows();
    }
}

type Shared = Rc<RefCell<State>>;

/// Reporte l'état dans les propriétés de la fenêtre.
fn publish(window: &MainWindow, state: &State) {
    window.set_path(state.path.to_string_lossy().as_ref().into());
    window.set_can_go_up(state.can_go_up());
    window.set_in_trash(state.in_trash());
    window.set_show_hidden(state.show_hidden);
    window.set_selection_count(state.selection.len() as i32);
}

fn set_error(window: &MainWindow, error: Option<&Error>) {
    window.set_error(error.map(ToString::to_string).unwrap_or_default().into());
}

/// Entre dans `directory` ; affiche une erreur et reste en place si c'est impossible.
fn enter(window: &MainWindow, state: &Shared, directory: &Path) -> bool {
    let target = model::clean_path(directory);
    let mut s = state.borrow_mut();
    if !target.is_dir() {
        set_error(
            window,
            Some(&Error(format!("Dossier inaccessible : {}", target.display()))),
        );
        return false;
    }
    let previous = std::mem::replace(&mut s.path, target);
    s.selection.clear();
    s.entries.clear();
    match s.refresh() {
        Ok(_) => {
            // Un dossier vide ne change pas `entries` : on force la mise à jour de la liste.
            s.sync_rows();
            window.set_current_index(-1);
            set_error(window, None);
            publish(window, &s);
            true
        }
        Err(error) => {
            s.path = previous;
            let _ = s.refresh();
            set_error(window, Some(&error));
            publish(window, &s);
            false
        }
    }
}

fn open_place(window: &MainWindow, state: &Shared, place: &str) -> bool {
    enter(window, state, &places::resolve(place))
}

fn open_path(window: &MainWindow, state: &Shared, path: &Path) {
    if path.is_dir() {
        enter(window, state, path);
        window.set_place_index(-1);
    } else if !launch(path) {
        set_error(
            window,
            Some(&Error("Aucune application ne peut ouvrir ce fichier.".into())),
        );
    }
}

/// Ouvre un fichier avec l'application par défaut (`xdg-open`), sans attendre.
fn launch(path: &Path) -> bool {
    match Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(mut child) => {
            // Récupère le processus fils pour ne pas laisser de zombie.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            true
        }
        Err(error) => {
            tracing::warn!("xdg-open : {error}");
            false
        }
    }
}

fn go_up(window: &MainWindow, state: &Shared) {
    let parent = state.borrow().path.parent().map(Path::to_path_buf);
    if let Some(parent) = parent {
        enter(window, state, &parent);
        window.set_place_index(-1);
    }
}

fn trash_selection(window: &MainWindow, state: &Shared) {
    let mut s = state.borrow_mut();
    if s.selection.is_empty() || s.in_trash() {
        return;
    }
    let root = places::data_home().join("Trash");
    let deleted_at = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let mut failures = Vec::new();
    for path in s.selection.clone() {
        if let Err(error) = trash::move_to(&path, &root, &deleted_at) {
            tracing::warn!("{error}");
            failures.push(model::file_name(&path));
        }
    }
    s.selection.clear();
    let refreshed = s.refresh();
    if refreshed.is_ok() {
        s.sync_rows();
    }
    publish(window, &s);
    window.set_current_index(-1);
    let error = match (failures.is_empty(), refreshed) {
        (false, _) => Some(Error(format!("Non mis à la corbeille : {}", failures.join(", ")))),
        (true, Err(error)) => Some(error),
        (true, Ok(_)) => None,
    };
    set_error(window, error.as_ref());
}

fn ask_rename(window: &MainWindow, state: &Shared) {
    let mut s = state.borrow_mut();
    if s.selection.len() != 1 {
        return;
    }
    let Some(path) = s.selection.iter().next().cloned() else {
        return;
    };
    window.invoke_open_prompt("Renommer".into(), model::file_name(&path).into());
    s.prompt = Some(Prompt::Rename(path));
}

fn accept_prompt(window: &MainWindow, state: &Shared, name: &str) {
    let mut s = state.borrow_mut();
    let result = match s.prompt.take() {
        Some(Prompt::NewFolder) => model::create_folder(&s.path, name).map(|_| ()),
        Some(Prompt::Rename(path)) => model::rename(&path, name).map(|_| ()),
        None => Ok(()),
    };
    window.invoke_close_prompt();
    match result {
        Ok(()) => {
            s.selection.clear();
            if let Err(error) = s.refresh() {
                set_error(window, Some(&error));
            } else {
                s.sync_rows();
                set_error(window, None);
            }
        }
        Err(error) => set_error(window, Some(&error)),
    }
    publish(window, &s);
}

fn main() -> Result<(), slint::PlatformError> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let argument = std::env::args().nth(1);
    let rows = Rc::new(VecModel::default());
    let state: Shared = Rc::new(RefCell::new(State {
        path: PathBuf::new(),
        show_hidden: false,
        entries: Vec::new(),
        selection: HashSet::new(),
        prompt: None,
        rows: rows.clone(),
    }));

    let window = MainWindow::new()?;
    window.set_places(ModelRc::new(VecModel::from_iter(
        places::PLACES.iter().map(|(_, label)| SharedString::from(*label)),
    )));
    window.set_entries(ModelRc::from(rows.clone()));

    // Argument facultatif : un emplacement ou un chemin ; repli sur le dossier personnel.
    let requested = argument.as_deref().unwrap_or("home");
    if !open_place(&window, &state, requested) {
        open_place(&window, &state, "home");
    }
    let place = places::PLACES.iter().position(|(key, _)| *key == requested);
    window.set_place_index(place.map_or(if argument.is_none() { 0 } else { -1 }, |i| i as i32));

    window.on_quit_requested(|| {
        let _ = slint::quit_event_loop();
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_place_activated(move |index| {
        if let (Some(w), Some((key, _))) = (weak.upgrade(), places::PLACES.get(index as usize)) {
            open_place(&w, &st, key);
        }
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_row_clicked(move |index, ctrl| {
        let Some(w) = weak.upgrade() else { return };
        let mut s = st.borrow_mut();
        let Some(path) = s.entries.get(index as usize).map(|e| e.path.clone()) else {
            return;
        };
        if ctrl {
            if !s.selection.remove(&path) {
                s.selection.insert(path);
            }
            s.sync_rows();
        } else {
            s.select_only(index as usize);
        }
        w.set_current_index(index);
        publish(&w, &s);
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_row_opened(move |index| {
        let Some(w) = weak.upgrade() else { return };
        let path = st.borrow().entries.get(index as usize).map(|e| e.path.clone());
        if let Some(path) = path {
            open_path(&w, &st, &path);
        }
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_move_current(move |delta| {
        let Some(w) = weak.upgrade() else { return };
        let mut s = st.borrow_mut();
        let count = s.entries.len() as i32;
        if count == 0 {
            return;
        }
        let index = (w.get_current_index() + delta).clamp(0, count - 1);
        w.set_current_index(index);
        s.select_only(index as usize);
        publish(&w, &s);
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_open_current(move || {
        let Some(w) = weak.upgrade() else { return };
        let index = w.get_current_index();
        let path = usize::try_from(index)
            .ok()
            .and_then(|i| st.borrow().entries.get(i).map(|e| e.path.clone()));
        if let Some(path) = path {
            open_path(&w, &st, &path);
        }
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_go_up(move || {
        if let Some(w) = weak.upgrade() {
            go_up(&w, &st);
        }
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_new_folder(move || {
        let Some(w) = weak.upgrade() else { return };
        let mut s = st.borrow_mut();
        if s.in_trash() {
            return;
        }
        s.prompt = Some(Prompt::NewFolder);
        w.invoke_open_prompt("Nouveau dossier".into(), "Nouveau dossier".into());
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_rename_selected(move || {
        if let Some(w) = weak.upgrade() {
            ask_rename(&w, &st);
        }
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_trash_selected(move || {
        if let Some(w) = weak.upgrade() {
            trash_selection(&w, &st);
        }
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_toggle_hidden(move || {
        let Some(w) = weak.upgrade() else { return };
        let mut s = st.borrow_mut();
        s.show_hidden = !s.show_hidden;
        match s.refresh() {
            Ok(_) => s.sync_rows(),
            Err(error) => set_error(&w, Some(&error)),
        }
        w.set_current_index(-1);
        publish(&w, &s);
    });

    let (weak, st) = (window.as_weak(), state.clone());
    window.on_prompt_accepted(move |name| {
        if let Some(w) = weak.upgrade() {
            accept_prompt(&w, &st, name.as_str());
        }
    });

    // Remplace la surveillance du dossier : relecture périodique, sans effet si rien n'a changé.
    let (weak, st) = (window.as_weak(), state.clone());
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(w) = weak.upgrade() else { return };
        let Ok(mut s) = st.try_borrow_mut() else { return };
        match s.refresh() {
            Ok(true) => {
                let count = s.rows.row_count() as i32;
                if w.get_current_index() >= count {
                    w.set_current_index(count - 1);
                }
                publish(&w, &s);
            }
            Ok(false) => {}
            // Le dossier a disparu : retour au dossier personnel.
            Err(_) => {
                drop(s);
                open_place(&w, &st, "home");
                w.set_place_index(0);
            }
        }
    });

    // Thème et accent suivent les réglages ; la minuterie doit vivre autant que la fenêtre.
    let weak = window.as_weak();
    let _theme = opela::follow_settings(move |_, palette| {
        if let Some(window) = weak.upgrade() {
            opela::apply_theme!(window, Theme, palette);
        }
    });
    window.run()
}
