//! What the player reads about saving, opening and keeping planes:
//! docs/interface/saving.md, "Words". One sentence each, which says what
//! happened and what to do. A path is shown only natively, where the player
//! can open it.

use super::format::{EXTENSION, PlaneName, ReadError};
use super::store::StoreError;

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

/// The button of the notice after "Save to a file" natively.
pub const SHOW_FOLDER: &str = "Show the folder";

/// The name dialog of a saved plane's page.
pub const RENAME: &str = "Rename";
pub const RENAME_TITLE: &str = "Rename the plane";
pub const NAME_NEEDED: &str = "Give the plane a name.";

/// Natively, over the list of plane files "Open a file" offers.
pub fn files_in(folder: &str) -> String {
    format!("Plane files in {folder}:")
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

/// Why a plane could not be saved or kept.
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
        (StoreError::Unavailable, _) => {
            "Paperplane cannot keep planes here: there is no place to store them.".to_owned()
        }
        (StoreError::Failed(_), _) => {
            "Paperplane could not save. Try again; if it keeps failing, restart Paperplane.".to_owned()
        }
    }
}

/// Why the plane in work did not open at the start.
pub fn restore_failed(why: &ReadError) -> String {
    let reason = match why {
        ReadError::TooLarge | ReadError::NotAPlane => "its record is damaged".to_owned(),
        ReadError::Newer { .. } => "a newer Paperplane saved it".to_owned(),
        ReadError::UnknownKind { kind } => format!("it uses a fold this Paperplane does not know (“{kind}”)"),
        ReadError::Damaged(error) => format!("its record is damaged: {error}"),
    };
    format!(
        "The plane you were working on could not be opened: {reason}. It is kept aside, so a newer Paperplane can still open it."
    )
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

/// After "Save to a file" natively.
pub fn wrote_file(file: &str, folder: &str) -> String {
    format!("Wrote “{file}” to the folder {folder}.")
}

/// Natively, "Open a file" with no plane file in the folder.
pub fn no_files(folder: &str) -> String {
    format!("No plane files in {folder}. Put a .{EXTENSION} file there, or drop one onto the window.")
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
        for error in &errors {
            for place in [Place::Browser, Place::Folder("~/.local/share/paperplane".to_owned())] {
                let text = store_failed(error, &place);
                assert!(text.ends_with('.') && !text.contains("EIO"), "{text}");
                if place == Place::Browser {
                    assert!(!text.contains('/'), "no path in the browser: {text}");
                }
            }
        }
    }
}
