//! Natively, plane files through the system's file dialog (D127): "Save to
//! a file" asks the save dialog where to write, "Open a file" asks the open
//! dialog which file to read.
//!
//! [`DialogFiles`] is the program's [`Files`] natively. It asks a
//! [`FileDialog`]: the system's own ([`SystemDialog`], through the crate
//! `rfd`), or one that answers from a script ([`ScriptedDialog`]) in the
//! tests. A dialog answers after the frame that opened it, so the frame
//! loop never waits for the player. Where no dialog can be shown, it falls
//! back on the folder of plane files ([`SharedFolder`]), as the program
//! did before, and the player reads that no dialog opened.
//!
//! A replay never gets here: it answers from the input record (D64).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use super::files::{Answered, Dialog, Files, FolderUse, Given, Listed, Offered, Picked, file_name};
use super::folder::{SharedFolder, read_file, store_error, write_atomically};
use super::format::EXTENSION;
use super::library::{OpenError, Outgoing};
use super::store::StoreError;
use super::text::Place;

/// What a file dialog is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// Where to write a plane file: the name proposed, and the folder the
    /// dialog starts in.
    Save { file_name: String, folder: PathBuf },
    /// Which plane file to open; the dialog starts in `folder`.
    Open { folder: PathBuf },
}

/// No file dialog can be shown on this system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoDialog;

/// How the player closed a file dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closed {
    /// With this file chosen.
    Chose(PathBuf),
    /// Without a choice: "Cancel", Escape or the dialog's close button.
    Cancelled,
}

/// A file dialog: it opens when asked and answers later, once the player
/// closed it.
pub trait FileDialog: std::fmt::Debug {
    /// Opens the dialog for `asked`.
    fn ask(&mut self, asked: &Asked) -> Result<(), NoDialog>;
    /// How the dialog asked last was closed; `None` while it is open or
    /// when none was asked.
    fn answer(&mut self) -> Option<Closed>;
}

/// A dialog that answers from a script, for the tests: each question takes
/// the next answer, and it is there in the next frame.
#[derive(Debug, Clone, Default)]
pub struct ScriptedDialog {
    script: VecDeque<Result<Closed, NoDialog>>,
    /// The questions asked, oldest first; shared with the test that reads
    /// them once the dialog belongs to a [`DialogFiles`].
    pub asked: Rc<RefCell<Vec<Asked>>>,
    answer: Option<Closed>,
}

impl ScriptedDialog {
    /// A dialog whose questions take these answers in turn, or show no
    /// dialog ([`NoDialog`]). Once they are used up, no dialog can be shown.
    pub fn answering(script: impl IntoIterator<Item = Result<Closed, NoDialog>>) -> ScriptedDialog {
        ScriptedDialog { script: script.into_iter().collect(), ..ScriptedDialog::default() }
    }
}

impl FileDialog for ScriptedDialog {
    fn ask(&mut self, asked: &Asked) -> Result<(), NoDialog> {
        self.asked.borrow_mut().push(asked.clone());
        self.answer = Some(self.script.pop_front().unwrap_or(Err(NoDialog))?);
        Ok(())
    }

    fn answer(&mut self) -> Option<Closed> {
        self.answer.take()
    }
}

/// The system's file dialog, through `rfd`: Windows' and macOS's own, and
/// on Linux and the BSDs the desktop portal's (`xdg-desktop-portal`), with
/// `zenity` where no portal answers.
#[derive(Debug)]
pub struct SystemDialog {
    /// The dialog's parent, which it is shown over, and which is woken when
    /// the dialog answers.
    window: Arc<winit::window::Window>,
    answer: Option<Receiver<Closed>>,
}

impl SystemDialog {
    pub fn new(window: Arc<winit::window::Window>) -> SystemDialog {
        SystemDialog { window, answer: None }
    }
}

impl FileDialog for SystemDialog {
    /// Opens the dialog on this thread, as macOS needs, and waits for its
    /// answer on a thread of its own.
    fn ask(&mut self, asked: &Asked) -> Result<(), NoDialog> {
        if !can_show(&ThisSystem) {
            return Err(NoDialog);
        }
        let plane_files = format!("Paperplane plane (.{EXTENSION})");
        let dialog = rfd::AsyncFileDialog::new().set_parent(&*self.window);
        let chosen: Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>> = match asked {
            Asked::Save { file_name, folder } => Box::pin(
                dialog.set_directory(folder).set_file_name(file_name).add_filter(plane_files, &[EXTENSION]).save_file(),
            ),
            // `.ron` for bare fold programs, as the browser's picker (D50);
            // "All files" for a plane file saved under another ending.
            Asked::Open { folder } => Box::pin(
                dialog
                    .set_directory(folder)
                    .add_filter(plane_files, &[EXTENSION, "ron"])
                    .add_filter("All files", &["*"])
                    .pick_file(),
            ),
        };
        let (send, receive) = mpsc::channel();
        let window = Arc::clone(&self.window);
        std::thread::spawn(move || {
            let closed = pollster::block_on(chosen).map_or(Closed::Cancelled, |file| Closed::Chose(file.path().into()));
            // The program may have closed meanwhile; then nobody waits.
            let _ = send.send(closed);
            window.request_redraw();
        });
        self.answer = Some(receive);
        Ok(())
    }

    fn answer(&mut self) -> Option<Closed> {
        let answer = match self.answer.as_ref()?.try_recv() {
            Ok(closed) => closed,
            Err(TryRecvError::Empty) => return None,
            // The thread ended without an answer: rfd panicked inside.
            Err(TryRecvError::Disconnected) => Closed::Cancelled,
        };
        self.answer = None;
        Some(answer)
    }
}

/// What [`can_show`] reads of the system: the environment, whether a file
/// exists, and the texts of the `.portal` files in a folder. The tests give
/// their own.
pub trait Surroundings {
    fn var(&self, name: &str) -> Option<OsString>;
    fn exists(&self, path: &Path) -> bool;
    fn portal_texts(&self, folder: &Path) -> Vec<String>;
}

/// The system the program runs on.
struct ThisSystem;

impl Surroundings for ThisSystem {
    fn var(&self, name: &str) -> Option<OsString> {
        std::env::var_os(name)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn portal_texts(&self, folder: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
        entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "portal"))
            .filter_map(|path| std::fs::read_to_string(path).ok())
            .collect()
    }
}

/// Whether a file dialog can be shown here. Windows and macOS always have
/// one. On Linux and the BSDs, rfd asks the desktop portal and, where that
/// fails, runs `zenity`; when both fail it answers as if the player had
/// cancelled. So a dialog can be shown when `zenity` is on the `PATH`, or
/// when a session bus runs and an installed portal offers a file chooser:
/// a `.portal` file in `xdg-desktop-portal/portals` of a data folder that
/// names the interface `org.freedesktop.impl.portal.FileChooser`. The
/// cases this misses are D127's "Limits".
pub fn can_show(system: &impl Surroundings) -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        return true;
    }
    let on_path = |paths: OsString| std::env::split_paths(&paths).any(|dir| system.exists(&dir.join("zenity")));
    let zenity = system.var("PATH").is_some_and(on_path);
    let bus = system.var("DBUS_SESSION_BUS_ADDRESS").is_some_and(|address| !address.is_empty())
        || system.var("XDG_RUNTIME_DIR").is_some_and(|runtime| system.exists(&Path::new(&runtime).join("bus")));
    // XDG base directory specification: the default of `XDG_DATA_DIRS`.
    let data = system
        .var("XDG_DATA_DIRS")
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let chooser = std::env::split_paths(&data).any(|dir| {
        system
            .portal_texts(&dir.join("xdg-desktop-portal/portals"))
            .iter()
            .any(|text| text.contains("org.freedesktop.impl.portal.FileChooser"))
    });
    zenity || (bus && chooser)
}

/// What the dialog that is open was asked for.
#[derive(Debug)]
enum Waiting {
    /// "Save to a file" of this file, as it was when the player chose it.
    Save(Outgoing),
    Open,
}

impl Waiting {
    fn dialog(&self) -> Dialog {
        match self {
            Waiting::Save(_) => Dialog::Save,
            Waiting::Open => Dialog::Open,
        }
    }
}

/// Plane files through the system's file dialog natively, and through the
/// folder of plane files where no dialog can be shown. One dialog at a
/// time: "Save to a file" or "Open a file" while one is open asks nothing
/// more, and the open dialog stays.
#[derive(Debug)]
pub struct DialogFiles {
    dialog: Box<dyn FileDialog>,
    /// Where no dialog can be shown; and the folder a dialog starts in.
    folder: SharedFolder,
    waiting: Option<Waiting>,
}

impl DialogFiles {
    pub fn new(dialog: Box<dyn FileDialog>, folder: SharedFolder) -> DialogFiles {
        DialogFiles { dialog, folder, waiting: None }
    }

    /// The folder a dialog starts in: the folder of plane files once it
    /// exists, where the planes of earlier versions are, else the folder it
    /// would be made in, the documents folder. The dialog remembers no
    /// folder of its own (D127).
    fn start(&self) -> PathBuf {
        let folder = self.folder.folder();
        match folder.parent() {
            Some(documents) if !folder.is_dir() => documents.to_path_buf(),
            _ => folder.to_path_buf(),
        }
    }

    /// What became of the save dialog's `chosen` path for `file`: written
    /// there, or why not.
    fn write(file: &Outgoing, chosen: &Path) -> Answered {
        let path = with_ending(chosen);
        let folder = path.parent().map_or_else(String::new, |folder| folder.display().to_string());
        match write_atomically(&path, &file.text) {
            Ok(()) => Answered::Written { file: file_name(&path), folder },
            Err(error) => Answered::NotWritten { folder, why: store_error(&error) },
        }
    }
}

/// The path to write for the save dialog's `chosen` path. A name typed
/// without the ending `.paperplane` gets it, so that "Open a file" shows the
/// file among plane files: the portal and zenity add none, Windows and
/// macOS do. Where a file of the name with the ending exists, the dialog
/// asked about the name as typed and not about that file, so the name
/// stays as typed.
fn with_ending(chosen: &Path) -> PathBuf {
    if chosen.extension().is_some_and(|extension| extension == EXTENSION) {
        return chosen.to_path_buf();
    }
    let mut ended = chosen.as_os_str().to_owned();
    ended.push(format!(".{EXTENSION}"));
    let ended = PathBuf::from(ended);
    if ended.exists() { chosen.to_path_buf() } else { ended }
}

impl Files for DialogFiles {
    fn give(&mut self, file: &Outgoing) -> Result<Given, StoreError> {
        if self.waiting.is_some() {
            return Ok(Given::Asked);
        }
        let asked = Asked::Save { file_name: file.file_name.clone(), folder: self.start() };
        match self.dialog.ask(&asked) {
            Ok(()) => {
                self.waiting = Some(Waiting::Save(file.clone()));
                Ok(Given::Asked)
            }
            Err(NoDialog) => self
                .folder
                .give(file)
                .map(|path| Given::Written { file: file_name(&path), folder_use: FolderUse::NoDialog }),
        }
    }

    fn offer(&mut self) -> Result<Offered, StoreError> {
        if self.waiting.is_some() {
            return Ok(Offered::Picker);
        }
        let asked = Asked::Open { folder: self.start() };
        match self.dialog.ask(&asked) {
            Ok(()) => {
                self.waiting = Some(Waiting::Open);
                Ok(Offered::Picker)
            }
            Err(NoDialog) => {
                let files = self.folder.files()?.into_iter().map(Listed::new).collect();
                Ok(Offered::Listed { files, folder_use: FolderUse::NoDialog })
            }
        }
    }

    fn read(&self, file: &Listed) -> Result<String, OpenError> {
        read_file(file.path())
    }

    fn take_answered(&mut self) -> Vec<Answered> {
        let Some(answer) = self.dialog.answer() else { return Vec::new() };
        let Some(waiting) = self.waiting.take() else { return Vec::new() };
        let answered = match (waiting, answer) {
            (waiting, Closed::Cancelled) => Answered::Cancelled(waiting.dialog()),
            (Waiting::Save(file), Closed::Chose(path)) => DialogFiles::write(&file, &path),
            (Waiting::Open, Closed::Chose(path)) => {
                Answered::Picked(Picked { file_name: file_name(&path), text: read_file(&path) })
            }
        };
        vec![answered]
    }

    fn show_folder(&self) -> Result<(), StoreError> {
        self.folder.show()
    }

    fn place(&self) -> Place {
        Place::Folder(self.folder.folder().display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A system with this environment, these files and these `.portal`
    /// texts in `/usr/share/xdg-desktop-portal/portals`.
    struct Given<'a> {
        env: &'a [(&'a str, &'a str)],
        files: &'a [&'a str],
        portals: &'a [&'a str],
    }

    impl Surroundings for Given<'_> {
        fn var(&self, name: &str) -> Option<OsString> {
            self.env.iter().find(|(key, _)| *key == name).map(|(_, value)| OsString::from(value))
        }

        fn exists(&self, path: &Path) -> bool {
            self.files.iter().any(|file| Path::new(file) == path)
        }

        fn portal_texts(&self, folder: &Path) -> Vec<String> {
            if folder == Path::new("/usr/share/xdg-desktop-portal/portals") {
                self.portals.iter().map(|text| (*text).to_owned()).collect()
            } else {
                Vec::new()
            }
        }
    }

    const CHOOSER: &str = "[portal]\nDBusName=org.freedesktop.impl.portal.desktop.gtk\nInterfaces=org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.AppChooser;\n";
    const WITHOUT_CHOOSER: &str = "[portal]\nInterfaces=org.freedesktop.impl.portal.Secret;\n";

    /// Linux: a dialog shows with zenity on the `PATH`, or with a session
    /// bus (its address, or the socket in `XDG_RUNTIME_DIR`) and a portal
    /// with a file chooser; a portal without one, or no bus, shows none.
    #[test]
    #[cfg(all(unix, not(target_os = "macos")))]
    fn a_dialog_shows_with_zenity_or_with_a_portal_file_chooser_and_a_session_bus() {
        let bus = [("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"), ("PATH", "/usr/bin")];
        let shows = |env, files, portals| can_show(&Given { env, files, portals });
        assert!(shows(&bus, &[], &[CHOOSER]));
        assert!(!shows(&bus, &[], &[WITHOUT_CHOOSER]));
        assert!(!shows(&[("PATH", "/usr/bin")], &[], &[CHOOSER]), "no session bus");
        let socket = [("XDG_RUNTIME_DIR", "/run/user/1000")];
        assert!(shows(&socket, &["/run/user/1000/bus"], &[CHOOSER]), "the bus's socket");
        let elsewhere = [("DBUS_SESSION_BUS_ADDRESS", "unix:path=/bus"), ("XDG_DATA_DIRS", "/opt/share")];
        assert!(!shows(&elsewhere, &[], &[CHOOSER]), "only the data folders named are searched");
        let path = [("PATH", "/opt/bin:/usr/bin")];
        assert!(shows(&path, &["/usr/bin/zenity"], &[]), "zenity without a portal");
        assert!(!shows(&path, &["/usr/local/bin/zenity"], &[]), "zenity off the PATH");
    }
}
