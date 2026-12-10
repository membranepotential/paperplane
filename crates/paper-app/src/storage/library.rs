//! The shelf "My planes" on top of a [`Store`] (D51), and the record of the
//! plane in work (D52).
//!
//! The store is the source of truth. The library keeps a list of what it
//! holds, read with [`Library::reload`] and kept in step with every write
//! the library makes; another tab or window may change the store, so the
//! shell reloads when the gallery opens.

use paper_fold::FoldProgram;

use super::format::{self, MAX_NAME_CHARS, PlaneFile, PlaneName, ReadError};
use super::store::{Ids, Key, MemoryStore, PlaneId, Store, StoreError};
use super::work::Work;

/// A plane on the shelf.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub id: PlaneId,
    pub plane: PlaneFile,
}

/// A stored plane that does not read, such as one saved by a newer
/// program. It stays in the store untouched and off the shelf.
#[derive(Debug, Clone, PartialEq)]
pub struct Unreadable {
    pub id: PlaneId,
    pub why: ReadError,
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

/// Why the plane in work could not be read at the start.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RestoreError {
    /// The record does not read. It was set aside (D52).
    #[error("{0}")]
    Read(ReadError),
    #[error("{0}")]
    Store(#[from] StoreError),
}

/// The saved planes and the store they live in.
#[derive(Debug)]
pub struct Library {
    store: Box<dyn Store>,
    ids: Ids,
    /// Sorted by name, then by id.
    shelf: Vec<Saved>,
    unreadable: Vec<Unreadable>,
}

impl Library {
    /// A library on `store`, empty until [`Library::reload`]. `seed` seeds
    /// the ids of new planes.
    pub fn new(store: Box<dyn Store>, seed: u64) -> Library {
        Library { store, ids: Ids::new(seed), shelf: Vec::new(), unreadable: Vec::new() }
    }

    /// An empty library in memory: what the program has until the shell
    /// gives it the platform's store, and all the headless runner has.
    pub fn in_memory() -> Library {
        Library::new(Box::new(MemoryStore::default()), 0)
    }

    /// Reads the shelf from the store anew. On a failure the shelf stays as
    /// it was.
    pub fn reload(&mut self) -> Result<(), StoreError> {
        let mut shelf = Vec::new();
        let mut unreadable = Vec::new();
        for id in self.store.planes()? {
            let Some(text) = self.store.read(Key::Plane(id))? else { continue };
            match PlaneFile::read(&text, "") {
                Ok(plane) => shelf.push(Saved { id, plane }),
                Err(why) => unreadable.push(Unreadable { id, why }),
            }
        }
        shelf.sort_by(order);
        unreadable.sort_by_key(|entry| entry.id);
        self.shelf = shelf;
        self.unreadable = unreadable;
        Ok(())
    }

    /// The saved planes, by name from A to Z, then by id.
    pub fn planes(&self) -> &[Saved] {
        &self.shelf
    }

    pub fn get(&self, id: PlaneId) -> Option<&Saved> {
        self.shelf.iter().find(|saved| saved.id == id)
    }

    /// Stored planes that do not read.
    pub fn unreadable(&self) -> &[Unreadable] {
        &self.unreadable
    }

    /// Puts a new plane onto the shelf and returns its id.
    pub fn add(&mut self, plane: PlaneFile) -> Result<PlaneId, StoreError> {
        let id = self.fresh_id()?;
        self.put(id, plane)?;
        Ok(id)
    }

    /// Stores `plane` under `id`: replaces the plane of that id, or puts it
    /// back if it was deleted meanwhile.
    pub fn put(&mut self, id: PlaneId, plane: PlaneFile) -> Result<(), StoreError> {
        self.store.write(Key::Plane(id), &plane.to_text())?;
        self.shelf.retain(|saved| saved.id != id);
        self.unreadable.retain(|entry| entry.id != id);
        let at = self.shelf.partition_point(|other| order(other, &Saved { id, plane: plane.clone() }).is_lt());
        self.shelf.insert(at, Saved { id, plane });
        Ok(())
    }

    /// Gives the plane `id` a new name. A plane that is not on the shelf
    /// stays as it is.
    pub fn rename(&mut self, id: PlaneId, name: PlaneName) -> Result<(), StoreError> {
        let Some(saved) = self.get(id) else { return Ok(()) };
        let plane = PlaneFile { name, program: saved.plane.program.clone() };
        self.put(id, plane)
    }

    /// A copy of the plane `id` under a new id, named "… (copy)". `None` if
    /// the plane is not on the shelf.
    pub fn duplicate(&mut self, id: PlaneId) -> Result<Option<PlaneId>, StoreError> {
        let Some(saved) = self.get(id) else { return Ok(None) };
        let plane = PlaneFile { name: self.copy_name(&saved.plane.name), program: saved.plane.program.clone() };
        self.add(plane).map(Some)
    }

    pub fn delete(&mut self, id: PlaneId) -> Result<(), StoreError> {
        self.store.remove(Key::Plane(id))?;
        self.shelf.retain(|saved| saved.id != id);
        self.unreadable.retain(|entry| entry.id != id);
        Ok(())
    }

    /// Reads the text of a file called `file_name` and puts its plane onto
    /// the shelf as a new plane. Opening the same file twice gives two.
    pub fn open_file(&mut self, text: &str, file_name: &str) -> Result<PlaneId, OpenError> {
        let plane = PlaneFile::read(text, file_name)?;
        Ok(self.add(plane)?)
    }

    /// The plane `id` as a file to hand to the player.
    pub fn file_of(&self, id: PlaneId) -> Option<Outgoing> {
        let saved = self.get(id)?;
        Some(Outgoing { file_name: format::file_name(&saved.plane.name), text: saved.plane.to_text() })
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

    fn free_name(&self, base: &str, suffix: impl Fn(usize) -> String) -> PlaneName {
        let taken = |name: &PlaneName| self.shelf.iter().any(|saved| saved.plane.name == *name);
        let named = |n: usize| {
            let suffix = suffix(n);
            let room = MAX_NAME_CHARS.saturating_sub(suffix.chars().count());
            let base: String = base.chars().take(room).collect();
            PlaneName::new(&format!("{}{suffix}", base.trim_end())).unwrap_or_else(|_| PlaneName::untitled())
        };
        // The shelf has fewer planes than names to try, so one is free.
        (1..=self.shelf.len() + 1).map(named).find(|name| !taken(name)).unwrap_or_else(|| named(1))
    }

    /// The record of the plane in work, if the store has one. A record that
    /// does not read is set aside first, so that nothing overwrites it, and
    /// its error comes back.
    pub fn read_work(&mut self) -> Result<Option<Work>, RestoreError> {
        let Some(text) = self.store.read(Key::Work)? else { return Ok(None) };
        match Work::read(&text) {
            Ok(work) => Ok(Some(work)),
            Err(why) => {
                self.store.write(Key::SetAside, &text)?;
                self.store.remove(Key::Work)?;
                Err(RestoreError::Read(why))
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

    /// A new id that no stored plane has.
    fn fresh_id(&mut self) -> Result<PlaneId, StoreError> {
        loop {
            let id = self.ids.draw();
            let listed = self.get(id).is_some() || self.unreadable.iter().any(|entry| entry.id == id);
            if !listed && self.store.read(Key::Plane(id))?.is_none() {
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
