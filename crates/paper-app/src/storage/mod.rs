//! Saving and sharing planes: docs/interface/saving.md (D50 to D52).
//!
//! | Module | What it holds |
//! |---|---|
//! | [`format`] | The plane file: a versioned RON envelope around the fold program (D50). |
//! | [`store`] | [`Store`], the small interface every platform implements, its keys and errors, ids, and [`MemoryStore`] (D51). |
//! | [`library`] | [`Library`]: the shelf "My planes" on a store, files in and out, the record of the plane in work. |
//! | [`work`] | [`Work`]: the record of the plane in work (D52). |
//! | [`keeping`] | When the plane in work is written (D52). |
//! | [`files`] | [`Files`]: plane files in and out, the platform's side of "Save to a file" and "Open a file", and [`MemoryFiles`]. |
//! | `dialog` | Natively: plane files through the system's file dialog (D127), the folder of plane files where none can be shown. |
//! | [`text`] | What the player reads about all of this. |
//! | [`suite`] | One suite of checks that every store passes. |
//! | `folder` | Natively: the store in the data folder, and the folder of files to share. |
//! | `browser` | In the browser: the store in `localStorage`, the download and the file picker. |
//!
//! Platform services stay at the edge (architecture, "A later release on
//! Steam"): the rest of the program sees a [`Library`] with the [`Store`]
//! behind it and [`Files`], and the headless runner, the random player and
//! the tests get the memory store and memory files.

#[cfg(target_arch = "wasm32")]
pub mod browser;
#[cfg(not(target_arch = "wasm32"))]
pub mod dialog;
pub mod files;
#[cfg(not(target_arch = "wasm32"))]
pub mod folder;
pub mod format;
pub mod keeping;
pub mod library;
pub mod store;
pub mod suite;
pub mod text;
pub mod work;

pub use files::{Answered, Dialog, Files, FolderUse, Given, Listed, MemoryFiles, Offered, Picked};
pub use format::{PlaneFile, PlaneName, ReadError};
pub use library::{FetchError, Library, NameProblem, OpenError, Outgoing, Restored, SaveError, Saved};
pub use store::{Key, MemoryStore, PlaneId, Store, StoreError};
pub use work::{Started, Work};
