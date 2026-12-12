//! The platform's side of "Save to a file" and "Open a file" (D51, D127):
//! the system's file dialog natively (`dialog::DialogFiles`), with the
//! folder of plane files (`folder::SharedFolder`) where no dialog can be
//! shown; the download and the file picker in the browser
//! (`browser::BrowserFiles`); and files in memory for the headless runner
//! and the tests ([`MemoryFiles`]).
//!
//! The core asks through [`Files`] and tells the player what came of it; it
//! knows no path, no download and no dialog itself. A dialog answers after
//! the frame that opened it: the core takes its answer with
//! [`Files::take_answered`] before each frame.

use std::path::PathBuf;

use super::library::{OpenError, Outgoing};
use super::store::StoreError;
use super::text::Place;

/// What became of a file handed to the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Given {
    /// The browser downloads it; the browser shows that itself.
    Downloaded,
    /// Written as `file` into the folder of plane files.
    Written { file: String, folder_use: FolderUse },
    /// Natively: the system's save dialog opened. What the player chose
    /// arrives later through [`Files::take_answered`].
    Asked,
}

/// What "Open a file" offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offered {
    /// The platform's own picker or the system's open dialog opened. What
    /// the player picked arrives later through [`Files::take_answered`].
    Picker,
    /// The plane files in the folder of plane files, by name, for the
    /// player to choose from. Empty if it has none.
    Listed { files: Vec<Listed>, folder_use: FolderUse },
}

/// Why plane files go through the folder of plane files, which decides
/// what the player reads about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderUse {
    /// The folder is the way plane files go: in [`MemoryFiles`], and in the
    /// native program before D127, whose session logs a replay plays.
    Usual,
    /// Natively, where no file dialog can be shown (D127): the player reads
    /// that no dialog opened.
    NoDialog,
}

/// A plane file in the folder of plane files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its name as the player reads it, such as "Long glider.paperplane".
    pub file_name: String,
    path: PathBuf,
}

impl Listed {
    pub fn new(path: PathBuf) -> Listed {
        Listed { file_name: file_name(&path), path }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

/// The name of the file at `path`, as the player reads it: without its
/// folder, and empty for a path that names none.
pub fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// A file the player picked or dropped: its name and its text, or why it
/// is not read.
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    pub file_name: String,
    pub text: Result<String, OpenError>,
}

/// Which file dialog of the system: the one of "Save to a file" or the one
/// of "Open a file".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Save,
    Open,
}

/// What came of a file dialog or the browser's picker, after the frame
/// that opened it.
#[derive(Debug, Clone, PartialEq)]
pub enum Answered {
    /// A file picked to open: its name and its text, or why it is not read.
    Picked(Picked),
    /// "Save to a file" wrote the file the player named in the save
    /// dialog: its name, in `folder`.
    Written { file: String, folder: String },
    /// The file the player named in the save dialog, in `folder`, could not
    /// be written.
    NotWritten { folder: String, why: StoreError },
    /// The player closed the dialog without a choice. Nothing changed.
    Cancelled(Dialog),
}

/// Plane files in and out of the program. Every operation returns its
/// failure as a value.
pub trait Files: std::fmt::Debug {
    /// Hands `file` to the player.
    fn give(&mut self, file: &Outgoing) -> Result<Given, StoreError>;
    /// "Open a file".
    fn offer(&mut self) -> Result<Offered, StoreError>;
    /// The text of a file [`Files::offer`] listed.
    fn read(&self, file: &Listed) -> Result<String, OpenError>;
    /// What the dialogs and the picker answered since the last call,
    /// oldest first.
    fn take_answered(&mut self) -> Vec<Answered>;
    /// Shows the folder of plane files in the system's file manager.
    fn show_folder(&self) -> Result<(), StoreError>;
    /// The folder of plane files, as the player may read it.
    fn place(&self) -> Place;
}

/// Plane files in memory, through a folder of plane files as the native
/// program had before D127. Without files listed, "Open a file" lists none.
#[derive(Debug, Clone, Default)]
pub struct MemoryFiles {
    /// The files "Open a file" lists: name and text.
    listed: Vec<(String, String)>,
    /// Behaves as the browser does: "Open a file" opens a picker, and the
    /// player picks these files.
    picks: Option<Vec<Picked>>,
    /// Picked and not taken yet.
    picked: Vec<Answered>,
    /// Refuses to list, read and show with this error, to try a folder
    /// that cannot be read and a system without a file manager.
    refusal: Option<StoreError>,
}

/// The folder [`MemoryFiles`] says it writes to.
pub const MEMORY_FOLDER: &str = "the memory";

impl MemoryFiles {
    /// A folder that holds these files: name and text.
    pub fn listing(files: &[(&str, &str)]) -> MemoryFiles {
        let listed = files.iter().map(|&(name, text)| (name.to_owned(), text.to_owned())).collect();
        MemoryFiles { listed, ..MemoryFiles::default() }
    }

    /// A picker as the browser's, in which the player picks `picks`.
    pub fn picking(picks: Vec<Picked>) -> MemoryFiles {
        MemoryFiles { picks: Some(picks), ..MemoryFiles::default() }
    }

    /// A folder that lists, reads and shows nothing: each refuses with
    /// `error`. Handing a file out still works.
    pub fn refusing(error: StoreError) -> MemoryFiles {
        MemoryFiles { refusal: Some(error), ..MemoryFiles::default() }
    }

    fn allowed(&self) -> Result<(), StoreError> {
        self.refusal.clone().map_or(Ok(()), Err)
    }
}

impl Files for MemoryFiles {
    fn give(&mut self, file: &Outgoing) -> Result<Given, StoreError> {
        Ok(match self.picks {
            Some(_) => Given::Downloaded,
            None => Given::Written { file: file.file_name.clone(), folder_use: FolderUse::Usual },
        })
    }

    fn offer(&mut self) -> Result<Offered, StoreError> {
        self.allowed()?;
        match &self.picks {
            Some(picks) => {
                self.picked.extend(picks.iter().cloned().map(Answered::Picked));
                Ok(Offered::Picker)
            }
            None => {
                let files = self.listed.iter().map(|(name, _)| Listed::new(PathBuf::from(name))).collect();
                Ok(Offered::Listed { files, folder_use: FolderUse::Usual })
            }
        }
    }

    fn read(&self, file: &Listed) -> Result<String, OpenError> {
        self.allowed()?;
        let text = self.listed.iter().find(|(name, _)| *name == file.file_name).map(|(_, text)| text.clone());
        text.ok_or(OpenError::Store(StoreError::Failed(format!("{} is gone", file.file_name))))
    }

    fn take_answered(&mut self) -> Vec<Answered> {
        std::mem::take(&mut self.picked)
    }

    fn show_folder(&self) -> Result<(), StoreError> {
        self.allowed()
    }

    fn place(&self) -> Place {
        match self.picks {
            Some(_) => Place::Browser,
            None => Place::Folder(MEMORY_FOLDER.to_owned()),
        }
    }
}
