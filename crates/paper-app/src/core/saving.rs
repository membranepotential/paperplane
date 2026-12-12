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
use super::asking::{Asking, Naming};
use crate::gallery::{Choice, Item};
use crate::journal::Noted;
use crate::journal::event::{SavedPlane, ShelfAction};
use crate::journal::note;
use crate::screen::{Destination, OpenPlane};
use crate::state::{Belongs, KeepWork, Offer, StartProblem, Step};
use crate::storage::text::{self as words, Change, Failure, Place, Tried};
use crate::storage::{
    Answered, Dialog, FetchError, Files, FolderUse, Given, Library, Listed, MemoryFiles, Offered, OpenError, Picked,
    PlaneId, PlaneName, SaveError, StoreError,
};
use crate::ui::registry::TestId;
use crate::ui::widgets;
use crate::ui::widgets::Answer;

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
    pub(super) place: Place,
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
    /// "Rename" of the saved plane the plane in work is (D87).
    Rename(PlaneId),
}

impl Core {
    /// Takes the platform's storage: reads the shelf, and with
    /// [`KeepWork::Restore`] opens the plane in work as it was kept and
    /// keeps it from now on (D52). With [`KeepWork::Never`], as after
    /// `--plane`, `--program` or `--step`, the plane in work stays and is
    /// never written.
    pub fn attach_storage(&mut self, storage: Storage, keep: KeepWork) {
        let Storage { library, files, place } = storage;
        self.keeping = Keeping { files, place };
        let problems = self.app.open_store(library, keep);
        // The first problem is the one the player reads; a store that
        // refuses to list refuses the rest for the same reason.
        match problems.into_iter().next() {
            Some(StartProblem::Shelf(error)) => self.failed(Tried::ReadShelf, &error),
            Some(StartProblem::Work(_)) => self.tell_problem(words::work_unread().to_owned()),
            Some(StartProblem::SetAside(why)) => self.tell_problem(words::restore_failed(&why, &self.keeping.place)),
            None => {}
        }
        self.ctx.request_repaint();
    }

    /// Writes the plane in work at once if it changed and is kept: before
    /// the window closes and when the page hides (D52).
    pub fn keep_now(&mut self) {
        if let Some(error) = self.app.keep_now() {
            self.failed(Tried::KeepWork, &error);
        }
    }

    /// Opens a plane file the player dropped onto the window or picked:
    /// its plane goes onto the shelf and opens, after the question if the
    /// plane in work has unsaved changes. A file that does not open leaves
    /// everything as it was, and the player reads why: a file that could
    /// not be read names the file, a shelf that could not take it says so.
    ///
    /// While a question, the menu or a panel is open, the file waits for
    /// nothing: the player reads that it did not open, and why. The plane it holds would
    /// otherwise take the place of the plane the question is about, or the
    /// answer would act on the wrong plane (finding 3 of the review R17).
    pub fn open_file(&mut self, picked: Picked) {
        let Picked { file_name, text } = picked;
        note::note(&self.ctx, Noted::Shelf(ShelfAction::OpenFile { name: file_name.clone() }));
        if self.panel_or_question_open() {
            self.tell_problem(words::not_while_open(&file_name));
            self.ctx.request_repaint();
            return;
        }
        self.read_file(file_name, text);
    }

    /// Adds the plane file `file_name`, read as `text`, to the shelf and
    /// opens its plane.
    fn read_file(&mut self, file_name: String, text: Result<String, OpenError>) {
        match text {
            Ok(text) => match self.app.add_file(&text, &file_name) {
                Ok((id, name)) => {
                    self.tell_done(words::added(&name), false);
                    self.replace_or_ask(OpenPlane { item: Item::Shelf(id), at: Destination::Step(Step::Fold) });
                }
                Err(OpenError::Read(why)) => self.tell_problem(words::refusal(&file_name, &why)),
                Err(OpenError::Store(error)) => self.store_failed(&error),
            },
            Err(OpenError::Read(why)) => self.tell_problem(words::refusal(&file_name, &why)),
            Err(OpenError::Store(error)) => self.failed(Tried::ReadFile(file_name), &error),
        }
        self.ctx.request_repaint();
    }

    /// Before a frame: what the file dialogs and the browser's picker
    /// answered since the last one, and the time a confirmation has left.
    pub(super) fn before_frame(&mut self, passed: f64) {
        for answered in self.keeping.files.take_answered() {
            self.dialog_answered(answered);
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

    /// Does what a file dialog or the browser's picker answered (D127). The
    /// log hears how the system's dialog closed: a file picked as
    /// `open_file`, the save dialog's choice and every "Cancel" as the
    /// answer of `save-file-dialog` or `open-file-dialog`.
    fn dialog_answered(&mut self, answered: Answered) {
        let closed = |core: &Core, dialog: Dialog, answer: Answer| {
            let name = match dialog {
                Dialog::Save => "save-file-dialog",
                Dialog::Open => "open-file-dialog",
            };
            note::answered(&core.ctx, name, answer);
        };
        match answered {
            Answered::Picked(picked) => self.open_file(picked),
            Answered::Written { file, folder } => {
                closed(self, Dialog::Save, Answer::Confirm);
                self.tell_done(words::wrote_file(&file, &folder), false);
            }
            Answered::NotWritten { folder, why } => {
                closed(self, Dialog::Save, Answer::Confirm);
                self.failed_in(Tried::WriteFile, &why, &Place::Folder(folder));
            }
            Answered::Cancelled(dialog) => {
                closed(self, dialog, Answer::Cancel);
                self.ctx.request_repaint();
            }
        }
    }

    /// After a frame: writes the plane in work if it is due (D52). Returns
    /// in how many seconds the next frame is due for it, if at all.
    pub(super) fn after_frame(&mut self, passed: f64) -> Option<f64> {
        let kept = self.app.keep(passed);
        if let Some(error) = kept.failure {
            self.failed(Tried::KeepWork, &error);
            return Some(0.0);
        }
        kept.wake_after
    }

    /// Ctrl+S, outside the gallery: "Save" where the menu offers it, and
    /// "Save as a copy" for a preset, which offers no "Save" (D87).
    pub(super) fn save_key(&mut self, ui: &Ui) {
        let pressed = ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
        let offer = self.app.save_offer();
        let saving = match (offer.save, offer.copy) {
            (Offer::On, _) => Some(Saving::Save),
            (Offer::Hidden, Offer::On) => Some(Saving::Copy),
            (Offer::Off, _) | (Offer::Hidden, Offer::Off | Offer::Hidden) => None,
        };
        if let (true, Some(saving)) = (pressed, saving) {
            self.save(saving);
        }
    }

    /// The plane's menu entries about saving, as `App::save_offer` says,
    /// and "Rename" for a saved plane. Returns the entry chosen.
    pub(super) fn saving_items(&self, ui: &mut Ui) -> Option<Saving> {
        let offer = self.app.save_offer();
        let rename = match self.app.belongs() {
            Belongs::Shelf(id) => Some((Offer::On, "menu-rename", words::RENAME, Saving::Rename(id))),
            Belongs::Preset(_) | Belongs::Own => None,
        };
        let entries = [
            (offer.save, "menu-save", words::SAVE, Saving::Save),
            (offer.copy, "menu-save-copy", words::SAVE_AS_COPY, Saving::Copy),
            (Offer::On, "menu-save-file", words::SAVE_TO_FILE, Saving::ToFile),
        ]
        .into_iter()
        .chain(rename);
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

    /// Does what the plane's menu or Ctrl+S chose. The journal hears of it
    /// with the name the plane was saved as, or, where that failed, the
    /// name the top bar showed.
    pub(super) fn save(&mut self, saving: Saving) {
        match saving {
            Saving::Save => {
                if !self.save_again() {
                    self.ask_for_name(Naming::Save { then: None });
                }
            }
            Saving::Copy => self.ask_for_name(Naming::Copy),
            Saving::Rename(id) => self.ask_for_name(Naming::Rename(id)),
            Saving::ToFile => {
                let plane_name = Some(self.app.plane_name());
                note::note(&self.ctx, Noted::Shelf(ShelfAction::SaveToFile { plane_name }));
                let file = self.app.file_of_plane();
                self.give(&file);
            }
        }
        self.ctx.request_repaint();
    }

    /// "Save" of a plane on the shelf, which asks for no name. Returns
    /// `false`, and does nothing, for a plane that is not on the shelf yet.
    fn save_again(&mut self) -> bool {
        let shown = self.app.plane_name();
        let Some(saved) = self.app.save_again() else { return false };
        let plane_name = Some(saved.as_ref().map_or(shown, ToString::to_string));
        note::note(&self.ctx, Noted::Shelf(ShelfAction::Save { plane_name }));
        match saved {
            Ok(name) => self.tell_done(words::saved(&name), false),
            Err(SaveError::Store(error)) => self.store_failed(&error),
            Err(SaveError::Unreadable(why)) => self.tell_problem(words::save_refused(&why).to_owned()),
        }
        true
    }

    /// "Save mine first" in the question before `open` replaces the plane
    /// in work: saves it, asking for its name if it is not on the shelf
    /// yet, and opens `open` once it is saved. A save that fails opens
    /// nothing, and the player reads why.
    pub(super) fn save_then_open(&mut self, open: OpenPlane) {
        if !self.save_again() {
            self.ask_for_name(Naming::Save { then: Some(open) });
        } else if !self.app.unsaved() {
            self.replace(open);
        }
    }

    /// Does what the name dialog was for, with the name the player gave.
    pub(super) fn named(&mut self, naming: Naming, name: PlaneName) {
        match naming {
            Naming::Save { then } => {
                let added = self.app.add_to_shelf(name.clone());
                let plane_name = Some(name.to_string());
                note::note(&self.ctx, Noted::Shelf(ShelfAction::Save { plane_name }));
                match added {
                    Ok(()) => {
                        self.tell_done(words::saved(&name), false);
                        if let Some(open) = then {
                            self.replace(open);
                        }
                    }
                    Err(error) => self.store_failed(&error),
                }
            }
            Naming::Copy => {
                let added = self.app.add_to_shelf(name.clone());
                let plane_name = Some(name.to_string());
                note::note(&self.ctx, Noted::Shelf(ShelfAction::SaveAsCopy { plane_name }));
                match added {
                    Ok(()) => self.tell_done(words::added(&name), false),
                    Err(error) => self.store_failed(&error),
                }
            }
            Naming::Rename(id) => {
                let shown = self.shelf_name(id);
                let action = ShelfAction::Rename {
                    id: id.to_string(),
                    name: name.to_string(),
                    old_name: Some(shown.to_string()),
                };
                note::note(&self.ctx, Noted::Shelf(action));
                if let Err(error) = self.app.rename(id, name) {
                    self.not_done(&shown, error, Change::Rename);
                }
            }
        }
        self.ctx.request_repaint();
    }

    /// Does what the player chose in the gallery. The journal hears of a
    /// change of the shelf with the names the player read.
    pub(super) fn gallery_choice(&mut self, choice: Choice) {
        let shelf = |core: &Core, action: ShelfAction| note::note(&core.ctx, Noted::Shelf(action));
        match choice {
            Choice::Open(open) => self.replace_or_ask(open),
            Choice::Rename(id) => self.ask_for_name(Naming::Rename(id)),
            Choice::Quit => self.quit_or_ask(),
            Choice::Duplicate(id) => {
                let shown = self.shelf_name(id);
                let duplicated = self.app.duplicate(id);
                let copy = duplicated
                    .as_ref()
                    .ok()
                    .map(|(copy, name)| SavedPlane { id: copy.to_string(), plane_name: name.to_string() });
                let action = ShelfAction::Duplicate { id: id.to_string(), plane_name: Some(shown.to_string()), copy };
                shelf(self, action);
                match duplicated {
                    Ok((_, name)) => self.tell_done(words::added(&name), false),
                    Err(error) => self.not_done(&shown, error, Change::Duplicate),
                }
            }
            Choice::Delete(id) => {
                let plane_name = Some(self.shelf_name(id).to_string());
                shelf(self, ShelfAction::Delete { id: id.to_string(), plane_name });
                if let Err(error) = self.app.delete(id) {
                    self.store_failed(&error);
                }
            }
            Choice::SaveToFile(id) => {
                let shown = self.shelf_name(id);
                shelf(self, ShelfAction::SaveToFile { plane_name: Some(shown.to_string()) });
                match self.app.file_of_saved(id) {
                    Ok(file) => self.give(&file),
                    Err(error) => self.not_done(&shown, error, Change::SaveToFile),
                }
            }
            Choice::OpenFile => {
                shelf(self, ShelfAction::ChooseFile);
                match self.keeping.files.offer() {
                    Ok(Offered::Picker) => {}
                    Ok(Offered::Listed { files, folder_use }) if files.is_empty() => {
                        let text = words::no_files(&folder_name(&self.keeping.files.place()), folder_use);
                        self.tell_problem(text);
                    }
                    Ok(Offered::Listed { files, folder_use }) => {
                        self.shell.asking = Some(Asking::File { files, folder_use });
                    }
                    Err(error) => self.failed(Tried::ListFiles, &error),
                }
            }
        }
        self.ctx.request_repaint();
    }

    /// The name the shelf shows for the saved plane `id`: the plane the
    /// player chose, as they know it.
    pub(super) fn shelf_name(&self, id: PlaneId) -> PlaneName {
        self.app.library().get(id).map_or_else(PlaneName::untitled, |saved| saved.plane.name.clone())
    }

    /// Tells the player why `change` of the saved plane `name` did nothing.
    fn not_done(&mut self, name: &PlaneName, error: FetchError, change: Change) {
        match error {
            FetchError::Gone => self.tell_problem(words::gone(name)),
            FetchError::Unreadable(why) => self.tell_problem(words::unreadable(name, &why, change)),
            // Rename and Duplicate write the shelf; a file only reads it.
            FetchError::Store(why) => {
                let tried = if change == Change::SaveToFile { Tried::ReadShelf } else { Tried::WritePlane };
                self.failed(tried, &why);
            }
        }
    }

    /// Natively, the list of plane files "Open a file" offers, while it is
    /// open. Choosing one opens it; "Cancel" closes the list.
    pub(super) fn choose_file(&mut self, ui: &mut Ui) {
        let Some(Asking::File { files, folder_use }) = &self.shell.asking else { return };
        let folder = folder_name(&self.keeping.files.place());
        let mut chosen: Option<Listed> = None;
        let closed = widgets::info_dialog(ui, "open-file", words::OPEN_FILE, words::CANCEL, |ui| {
            widgets::note(ui, &words::files_in(&folder, *folder_use));
            for (index, file) in files.iter().enumerate() {
                let id = TestId::indexed("open-file", index);
                if widgets::menu_item(ui, id, &file.file_name, false, true).clicked() {
                    chosen = Some(file.clone());
                }
            }
        });
        if closed || chosen.is_some() {
            self.shell.asking = None;
            ui.ctx().request_repaint();
        }
        if let Some(file) = chosen {
            let text = self.keeping.files.read(&file);
            note::note(&self.ctx, Noted::Shelf(ShelfAction::OpenFile { name: file.file_name.clone() }));
            self.read_file(file.file_name, text);
        }
    }

    /// "Show the folder" in the notice.
    pub(super) fn show_folder(&mut self) {
        if let Err(error) = self.keeping.files.show_folder() {
            self.failed(Tried::ShowFolder, &error);
        }
    }

    /// Hands `file` to the player. Natively the save dialog opens, and its
    /// answer comes later; where no dialog can be shown, the file goes into
    /// the folder of plane files, and the player reads that and where, until
    /// they dismiss it (D127).
    fn give(&mut self, file: &crate::storage::Outgoing) {
        match self.keeping.files.give(file) {
            Ok(Given::Downloaded | Given::Asked) => {}
            Ok(Given::Written { file, folder_use: FolderUse::Usual }) => {
                let folder = folder_name(&self.keeping.files.place());
                self.tell_done(words::wrote_file(&file, &folder), true);
            }
            Ok(Given::Written { file, folder_use: FolderUse::NoDialog }) => {
                let folder = folder_name(&self.keeping.files.place());
                let text = words::wrote_file_without_dialog(&file, &folder);
                self.shell.told = Some(Told { text, show_folder: true, fades_in: None });
                self.ctx.request_repaint();
            }
            Err(error) => self.failed(Tried::WriteFile, &error),
        }
    }

    /// Tells the player that the store refused to write a saved plane.
    pub(super) fn store_failed(&mut self, error: &StoreError) {
        self.failed(Tried::WritePlane, error);
    }

    /// Tells the player what failed when the store or the system refused
    /// what was `tried`, and what to do.
    pub(super) fn failed(&mut self, tried: Tried, why: &StoreError) {
        // The folder the failure concerns: that of plane files for files,
        // the store's for the shelf and the plane in work.
        let place = match tried {
            Tried::ListFiles | Tried::ShowFolder | Tried::WriteFile => self.keeping.files.place(),
            Tried::ReadFile(_) | Tried::ReadShelf | Tried::WritePlane | Tried::KeepWork => self.keeping.place.clone(),
        };
        self.failed_in(tried, why, &place);
    }

    /// Tells the player what failed when the system refused what was
    /// `tried` in the folder `place`, and what to do.
    fn failed_in(&mut self, tried: Tried, why: &StoreError, place: &Place) {
        // The system's own words go to the log, not to the player.
        if let StoreError::Failed(message) = why {
            crate::report(&format!("the store refused: {message}"));
        }
        self.tell_problem(words::failed(&Failure { tried, why: why.clone() }, place));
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
