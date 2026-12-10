//! The store (D51): where the program keeps the shelf and the plane in
//! work. The rest of the program sees only [`Store`]; each platform has an
//! implementation at the edge, and tests use [`MemoryStore`].

use std::collections::BTreeMap;

/// The id of a saved plane: given once, when the plane first goes onto the
/// shelf, and never changed. Written as 16 hexadecimal digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaneId(u64);

impl PlaneId {
    /// The id written as `text`, as [`PlaneId`]'s `Display` writes it.
    pub fn from_hex(text: &str) -> Option<PlaneId> {
        let digits = text.len() == 16 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        digits.then(|| u64::from_str_radix(text, 16).ok()).flatten().map(PlaneId)
    }
}

impl std::fmt::Display for PlaneId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// Makes new ids: SplitMix64 from a seed the shell gives (D4: no randomness
/// without a seed). The library checks that an id is not taken.
#[derive(Debug, Clone)]
pub struct Ids {
    state: u64,
}

impl Ids {
    pub fn new(seed: u64) -> Ids {
        Ids { state: seed }
    }

    /// The next id of the sequence.
    pub fn draw(&mut self) -> PlaneId {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        PlaneId(z ^ (z >> 31))
    }
}

/// What a store holds a text under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    /// The plane in work (D52).
    Work,
    /// A record of the plane in work that a start could not read, set aside
    /// so that nothing overwrites it (D52).
    SetAside,
    /// A saved plane: its plane file (D50).
    Plane(PlaneId),
}

/// The file of [`Key::SetAside`] in the folder of a native store, which the
/// player reads when a record was set aside.
pub const SET_ASIDE_FILE: &str = "set-aside.ron";

/// Why a store could not do what it was asked. The player reads a plain
/// sentence for each (`storage::text::store_failed`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// No room: the disk or the browser's storage for the page is full.
    #[error("the storage is full")]
    Full,
    /// Not allowed: a folder without write permission, a browser that
    /// blocks storage for the page.
    #[error("storing is not allowed here")]
    Forbidden,
    /// No storage at all: no data folder known, no `localStorage`.
    #[error("there is no storage")]
    Unavailable,
    /// Anything else, with the system's message for the log.
    #[error("{0}")]
    Failed(String),
}

/// A place that keeps texts under [`Key`]s. Every operation returns its
/// failure as a value.
pub trait Store: std::fmt::Debug {
    /// The text under `key`, or `None` if there is none.
    fn read(&self, key: Key) -> Result<Option<String>, StoreError>;
    /// Keeps `text` under `key`, whole or not at all: a failure or a crash
    /// leaves the text that was there before.
    fn write(&mut self, key: Key, text: &str) -> Result<(), StoreError>;
    /// Removes `key`. A key that is not there is no error.
    fn remove(&mut self, key: Key) -> Result<(), StoreError>;
    /// The ids of every saved plane, in no particular order.
    fn planes(&self) -> Result<Vec<PlaneId>, StoreError>;
}

/// A store in memory: for tests, the headless runner and the random player,
/// so that none of them writes into the player's folder.
#[derive(Debug, Clone, Default)]
pub struct MemoryStore {
    texts: BTreeMap<Key, String>,
    /// The most bytes it holds, to try a full store.
    room: Option<usize>,
    /// Refuses every operation with this error, to try a store that is
    /// not allowed, or a system without one.
    refusal: Option<StoreError>,
}

impl MemoryStore {
    /// A store that holds at most `bytes` bytes of text, and is full beyond.
    pub fn with_room(bytes: usize) -> MemoryStore {
        MemoryStore { room: Some(bytes), ..MemoryStore::default() }
    }

    /// A store that refuses everything, as a browser in a private window may.
    pub fn forbidden() -> MemoryStore {
        MemoryStore { refusal: Some(StoreError::Forbidden), ..MemoryStore::default() }
    }

    /// A store that is not there: what a system without a data folder has.
    pub fn unavailable() -> MemoryStore {
        MemoryStore { refusal: Some(StoreError::Unavailable), ..MemoryStore::default() }
    }

    fn allowed(&self) -> Result<(), StoreError> {
        self.refusal.clone().map_or(Ok(()), Err)
    }
}

impl Store for MemoryStore {
    fn read(&self, key: Key) -> Result<Option<String>, StoreError> {
        self.allowed()?;
        Ok(self.texts.get(&key).cloned())
    }

    fn write(&mut self, key: Key, text: &str) -> Result<(), StoreError> {
        self.allowed()?;
        let others: usize = self.texts.iter().filter(|(k, _)| **k != key).map(|(_, text)| text.len()).sum();
        if self.room.is_some_and(|room| others + text.len() > room) {
            return Err(StoreError::Full);
        }
        self.texts.insert(key, text.to_owned());
        Ok(())
    }

    fn remove(&mut self, key: Key) -> Result<(), StoreError> {
        self.allowed()?;
        self.texts.remove(&key);
        Ok(())
    }

    fn planes(&self) -> Result<Vec<PlaneId>, StoreError> {
        self.allowed()?;
        Ok(self.texts.keys().filter_map(|key| if let Key::Plane(id) = key { Some(*id) } else { None }).collect())
    }
}

/// One [`MemoryStore`] that several libraries use, as two tabs use one
/// `localStorage`: for the tests of two writers.
#[cfg(test)]
#[derive(Debug, Clone, Default)]
pub(crate) struct SharedStore(std::rc::Rc<std::cell::RefCell<MemoryStore>>);

#[cfg(test)]
impl SharedStore {
    pub(crate) fn of(store: MemoryStore) -> SharedStore {
        SharedStore(std::rc::Rc::new(std::cell::RefCell::new(store)))
    }

    /// Puts `store` in the place of the store every handle shares, as a
    /// full disk that is freed again.
    pub(crate) fn replace(&self, store: MemoryStore) {
        *self.0.borrow_mut() = store;
    }
}

#[cfg(test)]
impl Store for SharedStore {
    fn read(&self, key: Key) -> Result<Option<String>, StoreError> {
        self.0.borrow().read(key)
    }

    fn write(&mut self, key: Key, text: &str) -> Result<(), StoreError> {
        self.0.borrow_mut().write(key, text)
    }

    fn remove(&mut self, key: Key) -> Result<(), StoreError> {
        self.0.borrow_mut().remove(key)
    }

    fn planes(&self) -> Result<Vec<PlaneId>, StoreError> {
        self.0.borrow().planes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_reads_back_from_its_text_and_nothing_else_reads() {
        let mut ids = Ids::new(7);
        for _ in 0..100 {
            let id = ids.draw();
            assert_eq!(PlaneId::from_hex(&id.to_string()), Some(id));
        }
        for text in ["", "0", "0123456789ABCDEF", "0123456789abcdeg", "+123456789abcdef", "0123456789abcdef0"] {
            assert_eq!(PlaneId::from_hex(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_ids_and_another_seed_others() {
        let take = |seed| {
            let mut ids = Ids::new(seed);
            (0..4).map(|_| ids.draw()).collect::<Vec<_>>()
        };
        assert_eq!(take(1), take(1));
        assert_eq!(take(1).iter().collect::<std::collections::BTreeSet<_>>().len(), 4, "four different ids");
        assert_ne!(Ids::new(1).draw(), Ids::new(2).draw());
    }
}
