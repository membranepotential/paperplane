//! The shell's side of saving (docs/interface/saving.md): the plane's menu
//! entries and Ctrl+S, the gallery's choices about saved planes and plane
//! files, the plane in work kept and restored (D52), and the notice strip's
//! sentence about all of it.
//!
//! The core holds no platform code: the shell hands it a [`Storage`] with
//! the platform's store and [`Files`] at the start. Until then, and always
//! in the headless runner, it has the memory store, memory files, and keeps
//! nothing. The random player attaches memory storage of its own.

use egui::Ui;

use super::Core;
use crate::gallery::Choice;
use crate::journal::Noted;
use crate::journal::event::ShelfAction;
use crate::journal::note;
use crate::state::{KeepWork, Offer, Replacement, StartProblem, Step};
use crate::storage::text::{self as words, Place};
use crate::storage::{Files, Given, Library, Listed, MemoryFiles, Offered, OpenError, Picked, SaveError, StoreError};
use crate::ui::registry::TestId;
use crate::ui::widgets;

/// How long a sentence that says something went well stays, in seconds.
/// One that says what failed stays until the player dismisses it.
pub(super) const CONFIRMATION_SECONDS: f64 = 5.0;

/// The platform's storage, which the window hands the core at the start.
#[derive(Debug)]
pub struct Storage {
    /// The shelf on the platform's store, not read yet.
    pub library: Library,
    pub files: Box<dyn Files>,
    /// Where the store keeps its texts, as the player may read it.
    pub place: Place,
}

/// What the core keeps of the storage besides the library, which the app
/// holds with whether the plane in work is kept.
#[derive(Debug)]
pub(super) struct Keeping {
    files: Box<dyn Files>,
    place: Place,
}

impl Default for Keeping {
    fn default() -> Self {
        Keeping { files: Box::new(MemoryFiles::default()), place: Place::default() }
    }
}

/// The sentence of the notice strip about saving and plane files.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Told {
    pub text: String,
    /// "Show the folder", after a file was written natively.
    pub show_folder: bool,
    /// A confirmation goes by itself after this many seconds; a problem has
    /// `None` and stays until the player dismisses it.
    pub fades_in: Option<f64>,
}

/// What the plane's menu chose about saving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Saving {
    Save,
    Copy,
    ToFile,
}

impl Core {
    /// Takes the platform's storage: reads the shelf, and with
    /// [`KeepWork::Restore`] opens the plane in work as it was kept and
    /// keeps it from now on (D52). With [`KeepWork::Never`], as after
    /// `--plane`, `--program` or `--step`, the plane in work stays and is
    /// never written.
    pub fn attach_storage(&mut self, storage: Storage, keep: KeepWork) {
        let Storage { library, files, place } = storage;
        let problems = self.app.open_store(library, keep);
        // The first problem is the one the player reads; a store that
        // refuses to list refuses the rest for the same reason.
        if let Some(problem) = problems.first() {
            let text = match problem {
                StartProblem::Shelf(error) => words::store_failed(error, &place),
                StartProblem::Work(_) => words::work_unread().to_owned(),
                StartProblem::SetAside(why) => words::restore_failed(why),
            };
            self.tell_problem(text);
        }
        self.keeping = Keeping { files, place };
        self.ctx.request_repaint();
    }

    /// Writes the plane in work at once if it changed and is kept: before
    /// the window closes and when the page hides (D52).
    pub fn keep_now(&mut self) {
        if let Some(error) = self.app.keep_now() {
            self.store_failed(&error);
        }
    }

    /// Opens a plane file the player dropped onto the window or picked:
    /// its plane goes onto the shelf and opens, after the question if the
    /// plane in work has unsaved changes. A file that does not open leaves
    /// everything as it was, and the player reads why.
    pub fn open_file(&mut self, picked: Picked) {
        let Picked { file_name, text } = picked;
        note::note(&self.ctx, Noted::Shelf(ShelfAction::OpenFile { name: file_name.clone() }));
        let added = text.and_then(|text| self.app.add_file(&text, &file_name));
        match added {
            Ok((id, name)) => {
                self.tell_done(words::added(&name), false);
                self.replace_or_ask(Replacement::Saved { id, to: Step::Fold });
            }
            Err(OpenError::Read(why)) => self.tell_problem(words::refusal(&file_name, &why)),
            Err(OpenError::Store(error)) => self.store_failed(&error),
        }
        self.ctx.request_repaint();
    }

    /// Before a frame: the files the platform's picker read since the last
    /// one, and the time a confirmation has left.
    pub(super) fn before_frame(&mut self, passed: f64) {
        for picked in self.keeping.files.take_picked() {
            self.open_file(picked);
        }
        if let Some(told) = &mut self.shell.told
            && let Some(left) = &mut told.fades_in
        {
            *left -= passed;
            if *left <= 0.0 {
                self.shell.told = None;
            }
        }
    }

    /// After a frame: writes the plane in work if it is due (D52). Returns
    /// in how many seconds the next frame is due for it, if at all.
    pub(super) fn after_frame(&mut self, passed: f64) -> Option<f64> {
        let fading = self.shell.told.as_ref().and_then(|told| told.fades_in);
        let kept = self.app.keep(passed);
        if let Some(error) = kept.failure {
            self.store_failed(&error);
            return Some(0.0);
        }
        match (kept.wake_after, fading) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Ctrl+S, outside the gallery: "Save" where the menu offers it.
    pub(super) fn save_key(&mut self, ui: &Ui) {
        let pressed = ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
        if pressed && self.app.save_offer().save != Offer::Off {
            self.save(Saving::Save);
        }
    }

    /// The plane's menu entries about saving, as `App::save_offer` says.
    /// Returns the entry chosen.
    pub(super) fn saving_items(&self, ui: &mut Ui) -> Option<Saving> {
        let offer = self.app.save_offer();
        let entries = [
            (offer.save, "menu-save", words::SAVE, Saving::Save),
            (offer.copy, "menu-save-copy", words::SAVE_AS_COPY, Saving::Copy),
            (Offer::On, "menu-save-file", words::SAVE_TO_FILE, Saving::ToFile),
        ];
        let mut chosen = None;
        for (shown, name, label, saving) in entries {
            if shown == Offer::Hidden {
                continue;
            }
            if widgets::menu_item(ui, TestId::new(name), label, false, shown == Offer::On).clicked() {
                chosen = Some(saving);
            }
        }
        chosen
    }

    /// Does what the plane's menu or Ctrl+S chose.
    pub(super) fn save(&mut self, saving: Saving) {
        let action = match saving {
            Saving::Save => ShelfAction::Save,
            Saving::Copy => ShelfAction::SaveAsCopy,
            Saving::ToFile => ShelfAction::SaveToFile,
        };
        note::note(&self.ctx, Noted::Shelf(action));
        match saving {
            Saving::Save => match self.app.save() {
                Ok(name) => self.tell_done(words::saved(&name), false),
                Err(SaveError::Store(error)) => self.store_failed(&error),
                Err(SaveError::Unreadable(why)) => self.tell_problem(words::save_refused(&why).to_owned()),
            },
            Saving::Copy => match self.app.save_as_copy() {
                Ok(name) => self.tell_done(words::added(&name), false),
                Err(error) => self.store_failed(&error),
            },
            Saving::ToFile => {
                let file = self.app.file_of_plane();
                self.give(&file);
            }
        }
        self.ctx.request_repaint();
    }

    /// Does what the player chose in the gallery.
    pub(super) fn gallery_choice(&mut self, choice: Choice) {
        let action = match &choice {
            Choice::Open(_) | Choice::OpenSaved { .. } => None,
            Choice::Rename { id, name } => Some(ShelfAction::Rename { id: id.to_string(), name: name.to_string() }),
            Choice::Duplicate(id) => Some(ShelfAction::Duplicate { id: id.to_string() }),
            Choice::Delete(id) => Some(ShelfAction::Delete { id: id.to_string() }),
            Choice::SaveToFile(_) => Some(ShelfAction::SaveToFile),
            Choice::OpenFile => Some(ShelfAction::ChooseFile),
        };
        if let Some(action) = action {
            note::note(&self.ctx, Noted::Shelf(action));
        }
        match choice {
            Choice::Open(open) => self.replace_or_ask(Replacement::Gallery(open)),
            Choice::OpenSaved { id, to } => self.replace_or_ask(Replacement::Saved { id, to }),
            Choice::Rename { id, name } => {
                if let Err(error) = self.app.rename(id, name) {
                    self.store_failed(&error);
                }
            }
            Choice::Duplicate(id) => match self.app.duplicate(id) {
                Ok(Some((_, name))) => self.tell_done(words::added(&name), false),
                Ok(None) => {}
                Err(error) => self.store_failed(&error),
            },
            Choice::Delete(id) => {
                if let Err(error) = self.app.delete(id) {
                    self.store_failed(&error);
                }
            }
            Choice::SaveToFile(id) => {
                if let Some(file) = self.app.library().file_of(id) {
                    self.give(&file);
                }
            }
            Choice::OpenFile => match self.keeping.files.offer() {
                Ok(Offered::Picker) => {}
                Ok(Offered::Listed(files)) if files.is_empty() => {
                    let text = words::no_files(&folder_name(&self.keeping.files.place()));
                    self.tell_problem(text);
                }
                Ok(Offered::Listed(files)) => self.shell.choosing_file = Some(files),
                Err(error) => self.tell_problem(words::store_failed(&error, &self.keeping.files.place())),
            },
        }
        self.ctx.request_repaint();
    }

    /// Replaces the plane in work, or asks first if it has unsaved changes.
    pub(super) fn replace_or_ask(&mut self, replacement: Replacement) {
        if self.app.unsaved() {
            self.app.ask_to_replace(replacement);
        } else {
            self.replace(replacement);
        }
    }

    /// Replaces the plane in work and opens the step it was chosen for.
    pub(super) fn replace(&mut self, replacement: Replacement) {
        match replacement {
            Replacement::Gallery(open) => self.open_from_gallery(open),
            Replacement::Saved { id, to } => {
                if self.app.open_saved(id) && to == Step::Throw {
                    // Throw opens only for a plane that flies; otherwise Fold stays.
                    self.open_step(Step::Throw);
                }
            }
        }
    }

    /// Natively, the list of plane files "Open a file" offers, while it is
    /// open. Choosing one opens it; "Cancel" closes the list.
    pub(super) fn choose_file(&mut self, ui: &mut Ui) {
        let Some(files) = &self.shell.choosing_file else { return };
        let folder = folder_name(&self.keeping.files.place());
        let mut chosen: Option<Listed> = None;
        let closed = widgets::info_dialog(ui, "open-file", words::OPEN_FILE, words::CANCEL, |ui| {
            widgets::note(ui, &words::files_in(&folder));
            for (index, file) in files.iter().enumerate() {
                let id = TestId::indexed("open-file", index);
                if widgets::menu_item(ui, id, &file.file_name, false, true).clicked() {
                    chosen = Some(file.clone());
                }
            }
        });
        if closed || chosen.is_some() {
            self.shell.choosing_file = None;
            ui.ctx().request_repaint();
        }
        if let Some(file) = chosen {
            let text = self.keeping.files.read(&file);
            self.open_file(Picked { file_name: file.file_name, text });
        }
    }

    /// "Show the folder" in the notice.
    pub(super) fn show_folder(&mut self) {
        if let Err(error) = self.keeping.files.show_folder() {
            self.tell_problem(words::store_failed(&error, &self.keeping.files.place()));
        }
    }

    /// Hands `file` to the player, and says where it went natively.
    fn give(&mut self, file: &crate::storage::Outgoing) {
        let place = self.keeping.files.place();
        match self.keeping.files.give(file) {
            Ok(Given::Downloaded) => {}
            Ok(Given::Written { file }) => self.tell_done(words::wrote_file(&file, &folder_name(&place)), true),
            Err(error) => self.tell_problem(words::store_failed(&error, &place)),
        }
    }

    /// Tells the player that the store refused.
    pub(super) fn store_failed(&mut self, error: &StoreError) {
        // The system's own words go to the log, not to the player.
        if let StoreError::Failed(message) = error {
            crate::report(&format!("the store refused: {message}"));
        }
        let text = words::store_failed(error, &self.keeping.place);
        self.tell_problem(text);
    }

    /// Says that something went well, for a few seconds.
    fn tell_done(&mut self, text: String, show_folder: bool) {
        self.shell.told = Some(Told { text, show_folder, fades_in: Some(CONFIRMATION_SECONDS) });
        self.ctx.request_repaint();
    }

    /// Says what failed and what to do, until the player dismisses it.
    fn tell_problem(&mut self, text: String) {
        self.shell.told = Some(Told { text, show_folder: false, fades_in: None });
        self.ctx.request_repaint();
    }
}

/// The folder of `place` as a sentence names it. The browser shows no
/// folder, and nothing asks it to.
fn folder_name(place: &Place) -> String {
    match place {
        Place::Folder(folder) => folder.clone(),
        Place::Browser => String::new(),
    }
}
