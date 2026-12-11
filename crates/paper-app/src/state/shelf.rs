//! The shelf "My planes" and the plane in work's place on it (D51): which
//! saved plane it is, whether it has unsaved changes, what "Save" does,
//! and the planes the shelf holds.

use paper_fold::{FoldProgram, Preset};

use super::{App, FoldView, Stage};
use crate::plane::{Changes, Origin, Plane, Start};
use crate::storage::format::{PlaneFile, PlaneName};
use crate::storage::{FetchError, Library, OpenError, Outgoing, PlaneId, SaveError, StoreError};
use crate::ui::text;

/// The saved plane the plane in work is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SavedAs {
    pub(super) id: PlaneId,
    /// Its name as this program last saw it on the shelf: the name the top
    /// bar shows and "Save" puts back once the shelf no longer has it.
    pub(super) name: PlaneName,
}

/// Where the plane in work belongs, which decides what "Save" may do with
/// it (D51, "What Save does").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Belongs {
    /// A saved plane.
    Shelf(PlaneId),
    /// A preset of the gallery, which is never overwritten.
    Preset(Preset),
    /// The player's own: a blank sheet, or a fold program file.
    Own,
}

/// How a button of the plane's menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Hidden,
    /// Shown, and off: there is nothing to do.
    Off,
    On,
}

/// What the menu offers for the plane in work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveOffer {
    /// "Save".
    pub save: Offer,
    /// "Save as a copy".
    pub copy: Offer,
}

impl App {
    /// The shelf "My planes".
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// Reads the shelf from the store anew, as another tab or window may
    /// have changed it. The shell calls it when the gallery opens.
    pub fn reload_shelf(&mut self) -> Result<(), StoreError> {
        self.library.reload()?;
        if let Some(saved) = &self.saved_as {
            self.become_saved(saved.id);
        }
        Ok(())
    }

    /// The saved plane the plane in work is, if any.
    pub fn saved_as(&self) -> Option<PlaneId> {
        self.saved_as.as_ref().map(|saved| saved.id)
    }

    /// Where the plane in work belongs.
    pub fn belongs(&self) -> Belongs {
        match (self.saved_as(), self.plane.source().start) {
            (Some(id), _) => Belongs::Shelf(id),
            (None, Start::Gallery(Origin::Preset(preset))) => Belongs::Preset(*preset),
            (None, _) => Belongs::Own,
        }
    }

    /// Whether the plane in work has changes that are stored nowhere: a
    /// saved plane whose program differs from the stored one, or that is
    /// no longer on the shelf; any other plane that differs from what it
    /// started as (D51, "Unsaved changes").
    pub fn unsaved(&self) -> bool {
        match self.saved_as() {
            Some(id) => self.library.program(id) != Some(self.plane.program()),
            None => self.plane.source().changed,
        }
    }

    /// Which parts of the plane in work replacing it loses: those that
    /// differ from the stored program of a saved plane (all of them once
    /// the shelf no longer has it), or from what any other plane started
    /// as.
    pub fn unsaved_changes(&self) -> Changes {
        let Some(id) = self.saved_as() else { return self.plane.changes() };
        let now = self.plane.program();
        match self.library.program(id) {
            Some(stored) => Changes {
                paper: now.paper != stored.paper,
                folds: now.steps != stored.steps || now.mirror != stored.mirror,
                shape: now.shape != stored.shape,
            },
            None => Changes { paper: true, folds: true, shape: true },
        }
    }

    /// The name of the plane in work as the top bar shows it: "Long
    /// glider", or "Long glider, changed" while it has unsaved changes.
    pub fn plane_name(&self) -> String {
        match &self.saved_as {
            Some(_) if self.unsaved() => format!("{}, changed", self.name()),
            Some(_) => self.name(),
            None => text::source_name(self.plane.source()),
        }
    }

    /// The name of the plane in work without ", changed", as the questions
    /// about it name it: "Long glider".
    pub fn name(&self) -> String {
        match &self.saved_as {
            Some(saved) => self.saved_name(saved).to_string(),
            None => text::start_name(self.plane.source().start).to_owned(),
        }
    }

    /// The name of the saved plane the plane in work is: its name on the
    /// shelf, or the last name seen there if the shelf no longer has it.
    pub(super) fn saved_name(&self, saved: &SavedAs) -> PlaneName {
        self.library.get(saved.id).map_or_else(|| saved.name.clone(), |shelf| shelf.plane.name.clone())
    }

    /// Makes the plane in work the saved plane `id`, named as the shelf
    /// names it, or as before if the shelf does not have it.
    fn become_saved(&mut self, id: PlaneId) {
        let last = self.saved_as.as_ref().filter(|saved| saved.id == id).map(|saved| saved.name.clone());
        let shelf = self.library.get(id).map(|saved| saved.plane.name.clone());
        let name = shelf.or(last).unwrap_or_else(PlaneName::untitled);
        self.saved_as = Some(SavedAs { id, name });
    }

    /// What the plane's menu offers (D51, "What Save does").
    pub fn save_offer(&self) -> SaveOffer {
        match self.belongs() {
            Belongs::Shelf(_) => {
                SaveOffer { save: if self.unsaved() { Offer::On } else { Offer::Off }, copy: Offer::On }
            }
            Belongs::Preset(_) => SaveOffer { save: Offer::Hidden, copy: Offer::On },
            Belongs::Own => SaveOffer { save: Offer::On, copy: Offer::Hidden },
        }
    }

    /// "Save" of a saved plane: it replaces itself, under the name the
    /// store has for it (another window may have renamed it). Returns the
    /// name it is saved under. On a failure nothing changes; a stored plane
    /// this program cannot read is never written over.
    ///
    /// `None` for a plane that is not on the shelf yet: its first "Save"
    /// asks the player for a name, and [`App::add_to_shelf`] then saves it
    /// (D87).
    pub fn save_again(&mut self) -> Option<Result<PlaneName, SaveError>> {
        let saved = self.saved_as.as_ref()?;
        let (id, last) = (saved.id, self.saved_name(saved));
        let saved = self.library.save(id, &last, self.plane.program());
        if saved.is_ok() {
            self.become_saved(id);
        }
        Some(saved)
    }

    /// The first "Save" of a plane into My planes, and "Save as a copy":
    /// the plane in work goes onto the shelf as a new plane called `name`
    /// and becomes that plane. A saved plane it was stays as stored.
    pub fn add_to_shelf(&mut self, name: PlaneName) -> Result<(), StoreError> {
        let id = self.library.add(PlaneFile { name: name.clone(), program: self.plane.program().clone() })?;
        self.saved_as = Some(SavedAs { id, name });
        Ok(())
    }

    /// The name the name dialog suggests when the plane in work goes onto
    /// the shelf as a new plane, free on the shelf: "My plane" or the
    /// file's name for a plane of the player's own (then "My plane 2"),
    /// "Classic dart (copy)" for a preset or a copy of a saved plane.
    pub fn new_plane_name(&self) -> PlaneName {
        match self.belongs() {
            Belongs::Preset(_) | Belongs::Shelf(_) => self.library.copy_name(&self.name_for_file()),
            Belongs::Own => self.library.new_name(&self.name_for_file()),
        }
    }

    /// The name of the plane in work in a file: the saved plane's name,
    /// the preset's, or for a plane of the player's own the name of its
    /// file or "My plane".
    fn name_for_file(&self) -> PlaneName {
        let named = |name: &str| PlaneName::new(name).unwrap_or_else(|_| PlaneName::untitled());
        match (&self.saved_as, self.plane.source().start) {
            (Some(saved), _) => self.saved_name(saved),
            (None, Start::Gallery(Origin::Preset(preset))) => named(text::preset_name(*preset)),
            (None, Start::File { name } | Start::Unreadable { name, .. }) => PlaneName::of_file(name),
            (None, Start::Gallery(Origin::BlankSheet)) => named(crate::storage::text::MY_PLANE),
        }
    }

    /// The plane in work as a file to hand to the player: "Save to a file"
    /// in the plane's menu, which writes it as it is, saved or not.
    pub fn file_of_plane(&self) -> Outgoing {
        let file = PlaneFile { name: self.name_for_file(), program: self.plane.program().clone() };
        Outgoing { file_name: crate::storage::format::file_name(&file.name), text: file.to_text() }
    }

    /// Replaces the plane in work by the saved plane `id` and opens it in
    /// the Fold step with every step folded. Returns `false`, and changes
    /// nothing, if the shelf does not have it.
    pub fn open_saved(&mut self, id: PlaneId) -> bool {
        let Some(saved) = self.library.get(id) else { return false };
        self.plane = saved_plane(&saved.plane.name, &saved.plane.program);
        self.become_saved(id);
        self.fold.plane_replaced();
        self.stage = Stage::Fold(FoldView::Flat);
        true
    }

    /// Renames the saved plane `id`, as the store holds it now. A plane
    /// another window deleted, or one this program cannot read, stays as
    /// it is, and the error says which.
    pub fn rename(&mut self, id: PlaneId, name: PlaneName) -> Result<(), FetchError> {
        let renamed = self.library.rename(id, name);
        if self.saved_as() == Some(id) {
            self.become_saved(id);
        }
        renamed
    }

    /// Puts a copy of the saved plane `id`, as the store holds it now, onto
    /// the shelf. Returns the copy's id and name.
    pub fn duplicate(&mut self, id: PlaneId) -> Result<(PlaneId, PlaneName), FetchError> {
        let copy = self.library.duplicate(id)?;
        let name = self.library.get(copy).map_or_else(PlaneName::untitled, |saved| saved.plane.name.clone());
        Ok((copy, name))
    }

    /// The saved plane `id` as the store holds it now, as a file to hand to
    /// the player: "Save to a file" on its page.
    pub fn file_of_saved(&mut self, id: PlaneId) -> Result<Outgoing, FetchError> {
        self.library.file_of(id)
    }

    /// Deletes the saved plane `id`. If it is the plane in work, that stays
    /// open with unsaved changes, and "Save" puts it back.
    pub fn delete(&mut self, id: PlaneId) -> Result<(), StoreError> {
        self.library.delete(id)
    }

    /// Puts the plane of a plane file onto the shelf. Returns its id and
    /// name; the shell then opens it as it opens any saved plane.
    pub fn add_file(&mut self, text: &str, file_name: &str) -> Result<(PlaneId, PlaneName), OpenError> {
        let id = self.library.open_file(text, file_name)?;
        let name = self.library.get(id).map_or_else(PlaneName::untitled, |saved| saved.plane.name.clone());
        Ok((id, name))
    }
}
/// A plane opened from the shelf or from a file: it starts as a fold
/// program file of its name, so that it has no gallery entry and its
/// unchanged form is the program given.
pub(super) fn saved_plane(name: &PlaneName, program: &FoldProgram) -> Plane {
    // A program writes and reads back exactly (D6); it was checked when
    // its file was read.
    let text = ron::to_string(program).expect("a fold program is plain data");
    Plane::from_file(name.to_string(), &text)
}
