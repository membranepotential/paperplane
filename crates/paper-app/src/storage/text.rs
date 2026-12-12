//! What the player reads about saving, opening and keeping planes:
//! docs/interface/saving.md, "Words". One sentence each, which says what
//! happened and what to do. A path is shown only natively, where the player
//! can open it.

use super::files::FolderUse;
use super::format::{EXTENSION, PlaneName, ReadError};
use super::library::NameProblem;
use super::store::{SET_ASIDE_FILE, StoreError};

/// The name a blank sheet is first saved under; a second gets " 2".
pub const MY_PLANE: &str = "My plane";

/// The plane's menu in the top bar.
pub const SAVE: &str = "Save";
pub const SAVE_AS_COPY: &str = "Save as a copy";
/// Also on a saved plane's page.
pub const SAVE_TO_FILE: &str = "Save to a file";
/// "Open a file" in the gallery, and the title of the list of files natively.
pub const OPEN_FILE: &str = "Open a file";
pub const CANCEL: &str = "Cancel";

/// The button of the notice after "Save to a file" natively, where no file
/// dialog could be shown.
pub const SHOW_FOLDER: &str = "Show the folder";

/// The start of every sentence natively where no file dialog can be shown
/// (D127): the player chose a dialog and gets the folder of plane files.
const NO_DIALOG: &str = "Paperplane could not open a file dialog here";

/// The name dialog (D87): the first "Save" of a plane into My planes, "Save
/// as a copy", and "Rename" of a saved plane, on its page and in the menu.
pub const SAVE_TITLE: &str = "Save in My planes";
pub const COPY_TITLE: &str = "Save a copy in My planes";
pub const RENAME: &str = "Rename";
pub const RENAME_TITLE: &str = "Rename the plane";
pub const NAME_NEEDED: &str = "Give the plane a name.";
pub const NAME_TAKEN: &str = "A plane in My planes has this name. Choose another one.";

/// What the name dialog says about the name typed.
pub const fn name_problem(problem: NameProblem) -> &'static str {
    match problem {
        NameProblem::Empty => NAME_NEEDED,
        NameProblem::Taken => NAME_TAKEN,
    }
}

/// Over the list of plane files "Open a file" offers from the folder of
/// plane files.
pub fn files_in(folder: &str, folder_use: FolderUse) -> String {
    match folder_use {
        FolderUse::Usual => format!("Plane files in {folder}:"),
        FolderUse::NoDialog => format!("{NO_DIALOG}. Plane files in {folder}:"),
    }
}

/// Where texts are kept, as the player may read it: the folder natively,
/// nothing in the browser and in memory, where no path means anything.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Place {
    #[default]
    Browser,
    Folder(String),
}

/// Why the file `file` does not open.
pub fn refusal(file: &str, why: &ReadError) -> String {
    match why {
        ReadError::TooLarge => {
            format!("“{file}” is too large to be a plane. Choose a file that ends in .{EXTENSION}.")
        }
        ReadError::NotAPlane => format!("“{file}” is not a Paperplane plane. Choose a file that ends in .{EXTENSION}."),
        ReadError::Newer { .. } => format!("“{file}” was saved by a newer Paperplane. Update Paperplane to open it."),
        ReadError::UnknownKind { kind } => {
            format!("“{file}” uses a fold this Paperplane does not know (“{kind}”). Update Paperplane to open it.")
        }
        ReadError::Damaged(error) => format!("“{file}” is damaged: {error}. Ask for the file again."),
    }
}

/// What the program tried when the store or the system refused. Each kind
/// has sentences of its own ([`failed`]), so that a failure to read, to
/// list or to show never says that a save failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tried {
    /// Read the plane file of this name that the player dropped, picked or
    /// chose in "Open a file".
    ReadFile(String),
    /// List the plane files for "Open a file", or open the browser's picker.
    ListFiles,
    /// Show the folder of plane files: "Show the folder".
    ShowFolder,
    /// Read the shelf "My planes" from the store.
    ReadShelf,
    /// Write a saved plane: "Save", "Save as a copy", "Rename",
    /// "Duplicate", "Delete", or a plane file put onto the shelf.
    WritePlane,
    /// Write a plane file to hand on: "Save to a file".
    WriteFile,
    /// Write the plane in work, which the program does by itself (D52).
    KeepWork,
}

/// A refusal of the store or the system: what was tried, and why it failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub tried: Tried,
    pub why: StoreError,
}

/// When there is no store at all: nothing can be kept, whatever was tried.
const NO_PLACE: &str = "Paperplane cannot keep planes here: there is no place to store them.";

/// What the player reads about `failure`. `place` is the folder the failure
/// concerns: the store's for the shelf and the plane in work, the folder of
/// plane files for listing, showing and writing files.
pub fn failed(failure: &Failure, place: &Place) -> String {
    let why = &failure.why;
    match (&failure.tried, place) {
        (Tried::WritePlane | Tried::WriteFile, _) => store_failed(why, place),
        (Tried::KeepWork, _) => keep_failed(why, place),
        (Tried::ReadFile(file), _) => match why {
            StoreError::Forbidden => {
                format!("Paperplane may not read “{file}”. Check the file's permissions, or choose another file.")
            }
            _ => format!("Paperplane could not read “{file}”. Try again, or choose another file."),
        },
        (Tried::ListFiles, Place::Browser) => {
            "Paperplane could not open the browser's file picker. Reload the page, then try again.".to_owned()
        }
        (Tried::ListFiles, Place::Folder(folder)) => match why {
            StoreError::Forbidden => format!(
                "Paperplane may not read the folder {folder}. Check the folder's permissions, or drop a plane file \
                 onto the window."
            ),
            _ => format!(
                "Paperplane could not list the plane files in {folder}. Try again, or drop a plane file onto the window."
            ),
        },
        // "Show the folder" is offered only natively, after a file was
        // written into the folder.
        (Tried::ShowFolder, Place::Folder(folder)) => format!(
            "Paperplane could not open the folder {folder} in a file manager. Open the folder yourself; your file is there."
        ),
        (Tried::ShowFolder, Place::Browser) => {
            "This browser shows no folder. Your file is with your downloads.".to_owned()
        }
        (Tried::ReadShelf, _) => match (why, place) {
            (StoreError::Unavailable, _) => NO_PLACE.to_owned(),
            (StoreError::Forbidden, Place::Browser) => "Paperplane may not read My planes: this browser does not let \
                                                        the page store anything, as in a private window. Open \
                                                        Paperplane in a normal window to keep your planes."
                .to_owned(),
            (StoreError::Forbidden, Place::Folder(folder)) => {
                format!("Paperplane may not read My planes in its folder {folder}. Check the folder's permissions.")
            }
            (StoreError::Full | StoreError::Failed(_), _) => {
                "Paperplane could not read My planes. Restart Paperplane to try again.".to_owned()
            }
        },
    }
}

/// Why a plane could not be saved: a write the player asked for.
pub fn store_failed(error: &StoreError, place: &Place) -> String {
    match (error, place) {
        (StoreError::Full, Place::Browser) => {
            "Paperplane could not save: the browser's storage for this page is full. \
                                               Delete planes you no longer need from My planes."
                .to_owned()
        }
        (StoreError::Full, Place::Folder(_)) => {
            "Paperplane could not save: the disk is full. Free some space, then try again.".to_owned()
        }
        (StoreError::Forbidden, Place::Browser) => "Paperplane could not save: this browser does not let the page \
                                                    store anything, as in a private window. Open Paperplane in a \
                                                    normal window to keep your planes."
            .to_owned(),
        (StoreError::Forbidden, Place::Folder(folder)) => {
            format!(
                "Paperplane could not save: it may not write to its folder {folder}. Check the folder's permissions."
            )
        }
        (StoreError::Unavailable, _) => NO_PLACE.to_owned(),
        (StoreError::Failed(_), _) => {
            "Paperplane could not save. Try again; if it keeps failing, restart Paperplane.".to_owned()
        }
    }
}

/// Why the plane in work could not be kept. The program tries again by
/// itself every 2 seconds (D52), so the player is not asked to.
fn keep_failed(error: &StoreError, place: &Place) -> String {
    match (error, place) {
        (StoreError::Full, Place::Browser) => "Paperplane cannot keep the plane you are working on: the browser's \
                                               storage for this page is full. Delete planes you no longer need \
                                               from My planes; Paperplane keeps trying."
            .to_owned(),
        (StoreError::Full, Place::Folder(_)) => "Paperplane cannot keep the plane you are working on: the disk is \
                                                 full. Free some space; Paperplane keeps trying."
            .to_owned(),
        (StoreError::Forbidden, Place::Browser) => "Paperplane cannot keep the plane you are working on: this \
                                                    browser does not let the page store anything, as in a private \
                                                    window. Open Paperplane in a normal window to keep your planes."
            .to_owned(),
        (StoreError::Forbidden, Place::Folder(folder)) => format!(
            "Paperplane cannot keep the plane you are working on: it may not write to its folder {folder}. Check the \
             folder's permissions; Paperplane keeps trying."
        ),
        (StoreError::Unavailable, _) => NO_PLACE.to_owned(),
        (StoreError::Failed(_), _) => "Paperplane could not keep the plane you are working on and keeps trying. \
                                       Choose Save to a file to keep it meanwhile."
            .to_owned(),
    }
}

/// Asked when "Quit" could not keep the changes to the plane in work
/// `name` (D52): only a second answer quits without them.
pub fn quit_unkept(name: &str, error: &StoreError, place: &Place) -> String {
    let why = match (error, place) {
        (StoreError::Full, Place::Browser) => "the browser's storage for this page is full".to_owned(),
        (StoreError::Full, Place::Folder(_)) => "the disk is full".to_owned(),
        (StoreError::Forbidden, Place::Browser) => "this browser does not let the page store anything".to_owned(),
        (StoreError::Forbidden, Place::Folder(folder)) => format!("it may not write to its folder {folder}"),
        (StoreError::Unavailable, _) => "it has no place to store them".to_owned(),
        (StoreError::Failed(_), _) => "the system refused to write them".to_owned(),
    };
    format!(
        "Paperplane could not keep your changes to “{name}”: {why}. If you quit now, they are lost; to keep them, \
         choose Cancel, then Save to a file."
    )
}

/// What the player chose to do with a saved plane that the store no longer
/// holds as the shelf showed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Rename,
    Duplicate,
    SaveToFile,
}

/// The saved plane `name` that the player chose is no longer stored.
pub fn gone(name: &PlaneName) -> String {
    format!("“{name}” is no longer in My planes; another window deleted it.")
}

/// Why `change` of the saved plane `name` did nothing: the store holds a
/// plane under its id that this program cannot read, and leaves it alone.
pub fn unreadable(name: &PlaneName, why: &ReadError, change: Change) -> String {
    let (cannot, instead) = match change {
        Change::Rename => ("rename it", "Rename it"),
        Change::Duplicate => ("copy it", "Duplicate it"),
        Change::SaveToFile => ("write it to a file", "Save it to a file"),
    };
    match why {
        ReadError::Newer { .. } | ReadError::UnknownKind { .. } => format!(
            "A newer Paperplane has saved “{name}” meanwhile, so this one cannot {cannot}. {instead} in the newer Paperplane."
        ),
        ReadError::TooLarge | ReadError::NotAPlane | ReadError::Damaged(_) => {
            format!(
                "The stored plane “{name}” can no longer be read, so Paperplane cannot {cannot}; it leaves it as it is."
            )
        }
    }
}

/// Why the plane in work did not open at the start, and where its record
/// went. Only a record of a newer program is promised to a newer program;
/// a damaged one is only said to be set aside, and where. `place` is the
/// store's.
pub fn restore_failed(why: &ReadError, place: &Place) -> String {
    const NOT_OPENED: &str = "The plane you were working on could not be opened";
    const KEPT_FOR_NEWER: &str = "It is kept aside, so a newer Paperplane can still open it.";
    let damaged = match why {
        ReadError::Newer { .. } => return format!("{NOT_OPENED}: a newer Paperplane saved it. {KEPT_FOR_NEWER}"),
        ReadError::UnknownKind { kind } => {
            return format!("{NOT_OPENED}: it uses a fold this Paperplane does not know (“{kind}”). {KEPT_FOR_NEWER}");
        }
        ReadError::TooLarge | ReadError::NotAPlane => "its record is damaged".to_owned(),
        ReadError::Damaged(error) => format!("its record is damaged: {error}"),
    };
    let set_aside = match place {
        Place::Folder(folder) => format!("Paperplane set the record aside as {SET_ASIDE_FILE} in the folder {folder}"),
        Place::Browser => "Paperplane set the record aside in this page's storage".to_owned(),
    };
    format!("{NOT_OPENED}: {damaged}. {set_aside}; choose a plane to go on.")
}

/// When the record of the plane in work could not be read at the start:
/// it stays as it is, and this start keeps nothing by itself (D52).
pub const fn work_unread() -> &'static str {
    "Paperplane could not read the plane you were working on, so it leaves it as it was and does not keep \
     this one by itself. Save your plane to keep it."
}

/// Why "Save" did not write over the stored plane, and what to do instead.
pub const fn save_refused(why: &ReadError) -> &'static str {
    match why {
        ReadError::Newer { .. } | ReadError::UnknownKind { .. } => {
            "A newer Paperplane has saved this plane meanwhile, so this one does not save over it. \
             Choose Save as a copy to keep your changes."
        }
        ReadError::TooLarge | ReadError::NotAPlane | ReadError::Damaged(_) => {
            "The stored plane can no longer be read, so Paperplane does not save over it. \
             Choose Save as a copy to keep your changes."
        }
    }
}

/// After "Save".
pub fn saved(name: &PlaneName) -> String {
    format!("Saved “{name}” in My planes.")
}

/// After "Duplicate", "Save as a copy" and a file that opened.
pub fn added(name: &PlaneName) -> String {
    format!("Added “{name}” to My planes.")
}

/// After "Save to a file" natively: in the folder the player chose in the
/// save dialog, or in the folder of plane files where that is the usual
/// way ([`FolderUse::Usual`]).
pub fn wrote_file(file: &str, folder: &str) -> String {
    format!("Wrote “{file}” to the folder {folder}.")
}

/// After "Save to a file" natively where no file dialog can be shown: the
/// file went into the folder of plane files.
pub fn wrote_file_without_dialog(file: &str, folder: &str) -> String {
    format!("{NO_DIALOG}, so it wrote “{file}” to the folder {folder}.")
}

/// A plane file dropped or picked while a question, the menu or a panel is
/// open.
pub fn not_while_open(file: &str) -> String {
    format!("“{file}” did not open while a question, the menu or a panel is open. Close it, then open the file again.")
}

/// "Open a file" when the folder of plane files has none.
pub fn no_files(folder: &str, folder_use: FolderUse) -> String {
    match folder_use {
        FolderUse::Usual => {
            format!("No plane files in {folder}. Put a .{EXTENSION} file there, or drop one onto the window.")
        }
        FolderUse::NoDialog => format!(
            "{NO_DIALOG}, and {folder} holds no plane files. Put a .{EXTENSION} file there, or drop one onto the window."
        ),
    }
}

/// The question before the saved plane `name` is deleted.
pub fn delete_question(name: &str) -> String {
    format!("Delete “{name}”? It cannot be brought back.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sentence names what happened and ends with what to do, and
    /// shows no debug print.
    #[test]
    fn every_refusal_is_one_plain_sentence() {
        let refusals = [
            ReadError::TooLarge,
            ReadError::NotAPlane,
            ReadError::Newer { format: 7 },
            ReadError::UnknownKind { kind: "Squash".to_owned() },
        ];
        for why in &refusals {
            let text = refusal("glider.paperplane", why);
            assert!(text.starts_with("“glider.paperplane”") && text.ends_with('.'), "{text}");
            assert!(!text.contains("Error") && !text.contains('{') && !text.contains("::"), "{text}");
        }
        let errors =
            [StoreError::Full, StoreError::Forbidden, StoreError::Unavailable, StoreError::Failed("EIO".into())];
        let tried = [
            Tried::ReadFile("glider.paperplane".to_owned()),
            Tried::ListFiles,
            Tried::ShowFolder,
            Tried::ReadShelf,
            Tried::WritePlane,
            Tried::WriteFile,
            Tried::KeepWork,
        ];
        for tried in &tried {
            for error in &errors {
                for place in [Place::Browser, Place::Folder("~/.local/share/paperplane".to_owned())] {
                    let text = failed(&Failure { tried: tried.clone(), why: error.clone() }, &place);
                    assert!(text.ends_with('.') && !text.contains("EIO"), "{text}");
                    if place == Place::Browser {
                        assert!(!text.contains('/'), "no path in the browser: {text}");
                    }
                    let write = matches!(tried, Tried::WritePlane | Tried::WriteFile);
                    assert!(!text.contains("could not save") || write, "only a write says so: {text}");
                }
            }
        }
    }

    /// Review 2, finding 4: only a record of a newer program is promised to
    /// a newer program; a damaged one says where it was set aside.
    #[test]
    fn a_damaged_record_is_promised_to_nobody() {
        let folder = Place::Folder("/data/paperplane".to_owned());
        for why in [ReadError::Newer { format: 2 }, ReadError::UnknownKind { kind: "Squash".to_owned() }] {
            assert!(restore_failed(&why, &folder).ends_with("so a newer Paperplane can still open it."));
        }
        for place in [Place::Browser, folder] {
            let text = restore_failed(&ReadError::NotAPlane, &place);
            assert!(text.contains("its record is damaged") && !text.contains("newer"), "{text}");
        }
    }
}
