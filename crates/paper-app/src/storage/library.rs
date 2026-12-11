//! The shelf "My planes" on top of a [`Store`] (D51), and the record of the
//! plane in work (D52).
//!
//! The store is the source of truth, and other programs may write it too:
//! a second window, another tab (D52, "Two programs on one store"). The
//! library keeps a list of what the store held when it last read it, for
//! the gallery to show; [`Library::reload`] reads it anew, as the shell does
//! when the gallery opens. Whatever changes or hands out a stored plane
//! reads it from the store first, never from that list: "Save" keeps the
//! name the store has, "Rename" the program, "Duplicate" copies the stored
//! program, "Save to a file" writes it, and a plane that this program
//! cannot read is never written over.

use std::collections::BTreeSet;

use paper_fold::FoldProgram;

use super::format::{self, MAX_NAME_CHARS, PlaneFile, PlaneName, ReadError};
use super::store::{Ids, Key, MemoryStore, PlaneId, Store, StoreError};
use super::work::{Started, Work};

/// A plane on the shelf.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub id: PlaneId,
    pub plane: PlaneFile,
}

/// A plane file to hand to the player: its file name and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub file_name: String,
    pub text: String,
}

/// Why a file could not be put onto the shelf.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum OpenError {
    #[error("{0}")]
    Read(#[from] ReadError),
    #[error("{0}")]
    Store(#[from] StoreError),
}

/// Why "Save" left a saved plane as it was stored.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SaveError {
    /// The store holds a plane under the id that this program cannot read,
    /// such as one a newer program saved meanwhile. It is not written over.
    #[error("the stored plane does not read: {0}")]
    Unreadable(ReadError),
    #[error("{0}")]
    Store(#[from] StoreError),
}

/// Why Rename, Duplicate or "Save to a file" of a saved plane did nothing.
/// Each works from the plane as the store holds it now, which another
/// window or tab may have changed since the shelf was read (D52).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FetchError {
    /// The store no longer has the plane: another window deleted it.
    #[error("the plane is no longer stored")]
    Gone,
    /// The store holds a plane under the id that this program cannot read,
    /// such as one a newer program saved meanwhile. It stays as it is.
    #[error("the stored plane does not read: {0}")]
    Unreadable(ReadError),
    #[error("{0}")]
    Store(#[from] StoreError),
}

/// Why a typed name cannot be a saved plane's name (D87).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    /// Nothing that shows ([`PlaneName::new`]).
    Empty,
    /// Another saved plane has this name.
    Taken,
}

impl NameProblem {
    pub const ALL: [NameProblem; 2] = [NameProblem::Empty, NameProblem::Taken];
}

/// What the store held of the plane in work at the start (D52).
#[derive(Debug, Clone, PartialEq)]
pub enum Restored {
    /// No record: a first start, or one after a start that kept nothing.
    Nothing,
    Work(Box<Work>),
    /// A record that does not read, such as one of a newer program. It was
    /// set aside, so that nothing overwrites it, and the place of the
    /// record is free.
    SetAside(ReadError),
}

/// What the store holds under a saved plane's id now.
enum Stored {
    Plane(Box<PlaneFile>),
    Gone,
    Unreadable(ReadError),
}

/// The saved planes and the store they live in.
#[derive(Debug)]
pub struct Library {
    store: Box<dyn Store>,
    ids: Ids,
    /// What the store held when the library last read it, sorted by name,
    /// then by id.
    shelf: Vec<Saved>,
    /// Every id the library saw in the store, wrote, or read in the record
    /// of the plane in work. A new plane never gets one of them, so that it
    /// never takes the place of a plane the program still holds, such as
    /// the plane in work after it was deleted.
    known: BTreeSet<PlaneId>,
}

impl Library {
    /// A library on `store`, empty until [`Library::reload`]. `seed` seeds
    /// the ids of new planes.
    pub fn new(store: Box<dyn Store>, seed: u64) -> Library {
        Library { store, ids: Ids::new(seed), shelf: Vec::new(), known: BTreeSet::new() }
    }

    /// An empty library in memory: what the program has until the shell
    /// gives it the platform's store, and all the headless runner has.
    pub fn in_memory() -> Library {
        Library::new(Box::new(MemoryStore::default()), 0)
    }

    /// Reads the shelf from the store anew. A plane that does not read, or
    /// whose text the store cannot read, stays off the shelf and in the
    /// store untouched; the rest is on the shelf. If the store cannot list
    /// its planes, the shelf stays as it was.
    pub fn reload(&mut self) -> Result<(), StoreError> {
        let mut shelf = Vec::new();
        for id in self.store.planes()? {
            self.known.insert(id);
            let plane = self.store.read(Key::Plane(id)).ok().flatten().and_then(|text| PlaneFile::read(&text, "").ok());
            shelf.extend(plane.map(|plane| Saved { id, plane }));
        }
        shelf.sort_by(order);
        self.shelf = shelf;
        Ok(())
    }

    /// The saved planes, by name from A to Z, then by id.
    pub fn planes(&self) -> &[Saved] {
        &self.shelf
    }

    pub fn get(&self, id: PlaneId) -> Option<&Saved> {
        self.shelf.iter().find(|saved| saved.id == id)
    }

    /// Puts a new plane onto the shelf and returns its id.
    pub fn add(&mut self, plane: PlaneFile) -> Result<PlaneId, StoreError> {
        let id = self.fresh_id()?;
        self.write_plane(id, plane)?;
        Ok(id)
    }

    /// "Save" of the saved plane `id`: stores `program` under its id, named
    /// as the store names the plane now, or `last_name` if the store no
    /// longer has it. Returns the name it is saved under.
    pub fn save(&mut self, id: PlaneId, last_name: &PlaneName, program: &FoldProgram) -> Result<PlaneName, SaveError> {
        let name = match self.fetch(id)? {
            Stored::Plane(stored) => stored.name,
            Stored::Gone => last_name.clone(),
            Stored::Unreadable(why) => return Err(SaveError::Unreadable(why)),
        };
        self.write_plane(id, PlaneFile { name: name.clone(), program: program.clone() })?;
        Ok(name)
    }

    /// Gives the plane `id` a new name, with the program the store holds.
    /// A plane the store no longer has, or that does not read, stays as it
    /// is, and the error says which.
    pub fn rename(&mut self, id: PlaneId, name: PlaneName) -> Result<(), FetchError> {
        let stored = self.stored(id)?;
        Ok(self.write_plane(id, PlaneFile { name, program: stored.program })?)
    }

    /// A copy of the plane `id` as the store holds it, under a new id, named
    /// "… (copy)". Returns the copy's id.
    pub fn duplicate(&mut self, id: PlaneId) -> Result<PlaneId, FetchError> {
        let stored = self.stored(id)?;
        let plane = PlaneFile { name: self.copy_name(&stored.name), program: stored.program };
        Ok(self.add(plane)?)
    }

    pub fn delete(&mut self, id: PlaneId) -> Result<(), StoreError> {
        self.store.remove(Key::Plane(id))?;
        self.shelf.retain(|saved| saved.id != id);
        Ok(())
    }

    /// Reads the text of a file called `file_name` and puts its plane onto
    /// the shelf as a new plane. Opening the same file twice gives two.
    pub fn open_file(&mut self, text: &str, file_name: &str) -> Result<PlaneId, OpenError> {
        let plane = PlaneFile::read(text, file_name)?;
        Ok(self.add(plane)?)
    }

    /// The plane `id` as the store holds it, as a file to hand to the player.
    pub fn file_of(&mut self, id: PlaneId) -> Result<Outgoing, FetchError> {
        let stored = self.stored(id)?;
        Ok(Outgoing { file_name: format::file_name(&stored.name), text: stored.to_text() })
    }

    /// Reads the plane `id` from the store anew, for a shelf that could not
    /// be read whole: the shelf then has it as stored, or not at all.
    pub fn refresh(&mut self, id: PlaneId) -> Result<(), StoreError> {
        self.fetch(id).map(|_| ())
    }

    /// The name for a copy of a plane named `name` that no plane on the
    /// shelf has: "Long glider (copy)", then "Long glider (copy 2)". A copy
    /// of a copy counts on: "Long glider (copy)" gives "Long glider (copy 2)".
    pub fn copy_name(&self, name: &PlaneName) -> PlaneName {
        self.free_name(copy_of(name.as_str()), |n| if n == 1 { " (copy)".to_owned() } else { format!(" (copy {n})") })
    }

    /// The name for a plane of the player's own that no plane on the shelf
    /// has: `base`, then "`base` 2".
    pub fn new_name(&self, base: &PlaneName) -> PlaneName {
        self.free_name(base.as_str(), |n| if n == 1 { String::new() } else { format!(" {n}") })
    }

    /// The name the player typed for a plane, if it can be one on the shelf
    /// (D87): one that shows something ([`PlaneName::new`]) and that no
    /// other saved plane has. `renaming` is the plane being renamed, which
    /// may keep its own name.
    pub fn check_name(&self, typed: &str, renaming: Option<PlaneId>) -> Result<PlaneName, NameProblem> {
        let name = PlaneName::new(typed).map_err(|_| NameProblem::Empty)?;
        if self.taken(&name, renaming) { Err(NameProblem::Taken) } else { Ok(name) }
    }

    /// Whether a saved plane other than `except` is called `name`.
    fn taken(&self, name: &PlaneName, except: Option<PlaneId>) -> bool {
        self.shelf.iter().any(|saved| saved.plane.name == *name && Some(saved.id) != except)
    }

    fn free_name(&self, base: &str, suffix: impl Fn(usize) -> String) -> PlaneName {
        let taken = |name: &PlaneName| self.taken(name, None);
        let named = |n: usize| {
            let suffix = suffix(n);
            let room = MAX_NAME_CHARS.saturating_sub(suffix.chars().count());
            let base: String = base.chars().take(room).collect();
            PlaneName::new(&format!("{}{suffix}", base.trim_end())).unwrap_or_else(|_| PlaneName::untitled())
        };
        // The shelf has fewer planes than names to try, so one is free.
        (1..=self.shelf.len() + 1).map(named).find(|name| !taken(name)).unwrap_or_else(|| named(1))
    }

    /// The record of the plane in work, as the store holds it. A record
    /// that does not read is set aside first, so that nothing overwrites
    /// it. On an error the record stays where it is, and the caller must
    /// not write the plane in work over it (D52).
    pub fn read_work(&mut self) -> Result<Restored, StoreError> {
        let Some(text) = self.store.read(Key::Work)? else { return Ok(Restored::Nothing) };
        match Work::read(&text) {
            Ok(work) => {
                if let Started::Saved { id, .. } = &work.started {
                    self.known.insert(*id);
                }
                Ok(Restored::Work(Box::new(work)))
            }
            Err(why) => {
                self.store.write(Key::SetAside, &text)?;
                self.store.remove(Key::Work)?;
                Ok(Restored::SetAside(why))
            }
        }
    }

    /// Writes the record of the plane in work.
    pub fn keep(&mut self, work: &Work) -> Result<(), StoreError> {
        self.store.write(Key::Work, &work.to_text())
    }

    /// The store, to read what the library does not hand out, such as the
    /// record set aside.
    pub fn store(&self) -> &dyn Store {
        self.store.as_ref()
    }

    /// The program stored under `id`, if the shelf has it.
    pub fn program(&self, id: PlaneId) -> Option<&FoldProgram> {
        self.get(id).map(|saved| &saved.plane.program)
    }

    /// The plane `id` as the store holds it now, or why there is none to
    /// work from.
    fn stored(&mut self, id: PlaneId) -> Result<PlaneFile, FetchError> {
        match self.fetch(id)? {
            Stored::Plane(plane) => Ok(*plane),
            Stored::Gone => Err(FetchError::Gone),
            Stored::Unreadable(why) => Err(FetchError::Unreadable(why)),
        }
    }

    /// What the store holds under `id` now. The shelf takes it in: the
    /// plane as stored, or no entry for a plane that is gone or does not
    /// read.
    fn fetch(&mut self, id: PlaneId) -> Result<Stored, StoreError> {
        let stored = match self.store.read(Key::Plane(id))? {
            None => Stored::Gone,
            Some(text) => match PlaneFile::read(&text, "") {
                Ok(plane) => Stored::Plane(Box::new(plane)),
                Err(why) => Stored::Unreadable(why),
            },
        };
        self.shelf.retain(|saved| saved.id != id);
        if let Stored::Plane(plane) = &stored {
            self.place(Saved { id, plane: plane.as_ref().clone() });
        }
        Ok(stored)
    }

    /// Stores `plane` under `id`, over whatever is there: only for a new id
    /// and after [`Library::fetch`] found the plane readable or gone.
    fn write_plane(&mut self, id: PlaneId, plane: PlaneFile) -> Result<(), StoreError> {
        self.store.write(Key::Plane(id), &plane.to_text())?;
        self.known.insert(id);
        self.shelf.retain(|saved| saved.id != id);
        self.place(Saved { id, plane });
        Ok(())
    }

    /// Puts `saved` into the shelf in its order.
    fn place(&mut self, saved: Saved) {
        let at = self.shelf.partition_point(|other| order(other, &saved).is_lt());
        self.shelf.insert(at, saved);
    }

    /// A new id that no stored plane has and the library has not seen.
    fn fresh_id(&mut self) -> Result<PlaneId, StoreError> {
        loop {
            let id = self.ids.draw();
            if !self.known.contains(&id) && self.store.read(Key::Plane(id))?.is_none() {
                return Ok(id);
            }
        }
    }
}

/// The name a copy named `name` was made from: `name` without " (copy)" or
/// " (copy 2)" at its end.
fn copy_of(name: &str) -> &str {
    let copied = name.strip_suffix(')').and_then(|inner| {
        let at = inner.rfind(" (copy")?;
        let number = &inner[at + " (copy".len()..];
        let counted = number.is_empty()
            || number.strip_prefix(' ').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        (counted && at > 0).then(|| &name[..at])
    });
    copied.unwrap_or(name)
}

/// The order of the shelf: by name as a person reads it, then by id.
fn order(a: &Saved, b: &Saved) -> std::cmp::Ordering {
    let name = |saved: &Saved| saved.plane.name.as_str().to_lowercase();
    name(a).cmp(&name(b)).then(a.id.cmp(&b.id))
}

#[cfg(test)]
mod tests {
    use paper_fold::Preset;

    use super::*;

    fn shelf(names: &[&str]) -> (Library, Vec<PlaneId>) {
        let mut library = Library::in_memory();
        let ids = names
            .iter()
            .map(|name| {
                let plane = PlaneFile { name: PlaneName::new(name).unwrap(), program: Preset::TheBasic.program() };
                library.add(plane).unwrap()
            })
            .collect();
        (library, ids)
    }

    /// D87: the one check of a typed name, for saving and renaming alike.
    #[test]
    fn a_typed_name_is_cleaned_refused_when_empty_or_taken_and_kept_by_its_own_plane() {
        let (library, ids) = shelf(&["Arrow", "Long glider"]);
        assert_eq!(library.check_name("  Zephyr\t2 ", None).unwrap().as_str(), "Zephyr 2", "cleaned as a name");
        assert_eq!(library.check_name(" \u{200b} ", None), Err(NameProblem::Empty));
        assert_eq!(library.check_name("Long  glider", None), Err(NameProblem::Taken), "compared as cleaned");
        assert_eq!(library.check_name("Arrow", Some(ids[1])), Err(NameProblem::Taken), "another plane's name");
        assert_eq!(library.check_name("Arrow", Some(ids[0])).unwrap().as_str(), "Arrow", "its own name");
        assert_eq!(library.check_name("arrow", None).unwrap().as_str(), "arrow", "case makes another name");
    }
}
