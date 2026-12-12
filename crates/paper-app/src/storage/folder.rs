//! The native store: a folder in the platform's data folder (D51), and the
//! folder of plane files to share, in the player's documents folder.
//!
//! The platform folders follow the rules of each system; no crate in the
//! dependency tree gives them, and the rules are short:
//!
//! | System | Data | Documents |
//! |---|---|---|
//! | Linux and other Unix | `$XDG_DATA_HOME/paperplane`, else `~/.local/share/paperplane` | `XDG_DOCUMENTS_DIR` of `user-dirs.dirs`, else `~/Documents` |
//! | Windows | `%APPDATA%\Paperplane` | `%USERPROFILE%\Documents` |
//! | macOS | `~/Library/Application Support/Paperplane` | `~/Documents` |

use std::borrow::Cow;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use super::files::{Answered, Files, Given, Listed, Offered};
use super::format::{EXTENSION, MAX_BYTES, ReadError};
use super::library::{OpenError, Outgoing};
use super::store::{Key, PlaneId, SET_ASIDE_FILE, Store, StoreError};
use super::text::Place;

/// The folder in the documents folder that holds plane files to share.
const SHARED_FOLDER: &str = "Paperplane";

/// The program's data folder on this system, from the environment `env`
/// gives. `None` if the environment names none.
pub fn data_folder(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name: &str| env(name).map(PathBuf::from).filter(|path| path.is_absolute());
    if cfg!(windows) {
        absolute("APPDATA").map(|folder| folder.join("Paperplane"))
    } else if cfg!(target_os = "macos") {
        absolute("HOME").map(|home| home.join("Library/Application Support/Paperplane"))
    } else {
        // XDG base directory specification: a relative value is invalid
        // and ignored.
        let data = absolute("XDG_DATA_HOME").or_else(|| absolute("HOME").map(|home| home.join(".local/share")));
        data.map(|data| data.join("paperplane"))
    }
}

/// The player's documents folder, from the environment `env` gives and,
/// on Linux, the text of `user-dirs.dirs` that `user_dirs` reads.
pub fn documents_folder(
    env: impl Fn(&str) -> Option<OsString>,
    user_dirs: impl FnOnce(&Path) -> Option<String>,
) -> Option<PathBuf> {
    let absolute = |name: &str| env(name).map(PathBuf::from).filter(|path| path.is_absolute());
    if cfg!(windows) {
        absolute("USERPROFILE").map(|home| home.join("Documents"))
    } else if cfg!(target_os = "macos") {
        absolute("HOME").map(|home| home.join("Documents"))
    } else {
        let home = absolute("HOME")?;
        let config = absolute("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let named = user_dirs(&config.join("user-dirs.dirs")).and_then(|text| documents_in_user_dirs(&text, &home));
        Some(named.unwrap_or_else(|| home.join("Documents")))
    }
}

/// `XDG_DOCUMENTS_DIR` in the text of `user-dirs.dirs`: a line such as
/// `XDG_DOCUMENTS_DIR="$HOME/Dokumente"`. The value is either an absolute
/// path or one that starts with `$HOME/`.
fn documents_in_user_dirs(text: &str, home: &Path) -> Option<PathBuf> {
    let line = text.lines().map(str::trim).find(|line| line.starts_with("XDG_DOCUMENTS_DIR="))?;
    let value = line.strip_prefix("XDG_DOCUMENTS_DIR=")?.trim().strip_prefix('"')?.strip_suffix('"')?;
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    // "$HOME/" alone means the documents folder is switched off.
    (path.is_absolute() && path != home).then_some(path)
}

/// What an I/O error means for the player.
pub fn store_error(error: &io::Error) -> StoreError {
    match error.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => StoreError::Full,
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => StoreError::Forbidden,
        _ => StoreError::Failed(error.to_string()),
    }
}

/// Writes `text` to `path` whole or not at all; see [`write_bytes_atomically`].
pub(crate) fn write_atomically(path: &Path, text: &str) -> io::Result<()> {
    write_bytes_atomically(path, text.as_bytes())
}

/// Writes `bytes` to `path` whole or not at all: to a temporary file in the
/// same folder first, flushed to the disk, then renamed over `path`. A
/// crash before the rename leaves `path` as it was, and a temporary file
/// that a later write of `path` removes once it is [`STALE`].
///
/// Each write has a temporary file of its own, so that two writes of one
/// file at the same time, from two windows, both succeed; the rename that
/// comes last wins, and the file is always one of the two texts, whole.
fn write_bytes_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = write_temporary(path, bytes)?;
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    // The rename lives in the folder; on Unix the folder is flushed too. A
    // system that cannot open a folder as a file has no need.
    #[cfg(unix)]
    if let Ok(folder) = fs::File::open(folder_of(path)) {
        let _ = folder.sync_all();
    }
    remove_stale_temporaries(path);
    Ok(())
}

/// How old a temporary file must be before a write removes it as one a
/// crash left: far longer than any write takes, so that a write of another
/// window that is still going on keeps its file.
const STALE: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// The writes this program started, to name their temporary files.
static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn folder_of(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new("."))
}

/// The beginning of the names of the temporary files of `path`.
fn temporary_prefix(path: &Path) -> String {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    format!(".{name}.")
}

/// The first half of a write: the bytes in a temporary file of this write
/// alone, flushed to the disk. Returns that file. On a failure it is gone.
fn write_temporary(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let folder = folder_of(path);
    fs::create_dir_all(folder)?;
    let count = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temporary = folder.join(format!("{}{}-{count}.tmp", temporary_prefix(path), std::process::id()));
    let written = fs::File::create_new(&temporary).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()
    });
    match written {
        Ok(()) => Ok(temporary),
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            Err(error)
        }
    }
}

/// Removes the temporary files of `path` that are [`STALE`]. A file whose
/// age cannot be read, or that cannot be removed, stays; a later write
/// tries again.
fn remove_stale_temporaries(path: &Path) {
    let Ok(entries) = fs::read_dir(folder_of(path)) else { return };
    let prefix = temporary_prefix(path);
    for entry in entries.flatten() {
        let name = entry.file_name();
        let temporary = name.to_str().is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".tmp"));
        let age = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|time| time.elapsed().ok());
        if temporary && age.is_some_and(|age| age > STALE) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// The store in a folder: `work.ron`, `set-aside.ron` and
/// `planes/<id>.paperplane`.
#[derive(Debug, Clone)]
pub struct FolderStore {
    root: PathBuf,
}

impl FolderStore {
    pub fn at(root: PathBuf) -> FolderStore {
        FolderStore { root }
    }

    /// The store in this system's data folder.
    pub fn platform() -> Result<FolderStore, StoreError> {
        data_folder(|name| std::env::var_os(name)).map(FolderStore::at).ok_or(StoreError::Unavailable)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn planes_folder(&self) -> PathBuf {
        self.root.join("planes")
    }

    fn path(&self, key: Key) -> PathBuf {
        match key {
            Key::Work => self.root.join("work.ron"),
            Key::SetAside => self.root.join(SET_ASIDE_FILE),
            Key::Plane(id) => self.planes_folder().join(format!("{id}.{EXTENSION}")),
        }
    }

    /// What a write of `text` under `key` puts on the disk: the text, or the
    /// record of the plane in work byte for byte when it is that record that
    /// is set aside (D52). A record that is no UTF-8 reads as its lossy
    /// reading, whose bytes are not the record's; so the copy is made from
    /// the file, which is the record as it was.
    fn bytes_to_write<'a>(&self, key: Key, text: &'a str) -> Cow<'a, [u8]> {
        if key == Key::SetAside
            && let Ok(record) = fs::read(self.path(Key::Work))
            && String::from_utf8_lossy(&record) == text
        {
            return Cow::Owned(record);
        }
        Cow::Borrowed(text.as_bytes())
    }
}

impl Store for FolderStore {
    fn read(&self, key: Key) -> Result<Option<String>, StoreError> {
        match fs::read(self.path(key)) {
            // A text that is no UTF-8 is no plane; the reader says so.
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(store_error(&error)),
        }
    }

    fn write(&mut self, key: Key, text: &str) -> Result<(), StoreError> {
        write_bytes_atomically(&self.path(key), &self.bytes_to_write(key, text)).map_err(|error| store_error(&error))
    }

    fn remove(&mut self, key: Key) -> Result<(), StoreError> {
        match fs::remove_file(self.path(key)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(store_error(&error)),
            _ => Ok(()),
        }
    }

    fn planes(&self) -> Result<Vec<PlaneId>, StoreError> {
        let entries = match fs::read_dir(self.planes_folder()) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(store_error(&error)),
        };
        let mut ids = Vec::new();
        for entry in entries {
            let name = entry.map_err(|error| store_error(&error))?.file_name();
            // Temporary files start with a dot and end otherwise.
            let id =
                name.to_str().and_then(|name| name.strip_suffix(&format!(".{EXTENSION}"))).and_then(PlaneId::from_hex);
            ids.extend(id);
        }
        Ok(ids)
    }
}

/// The folder of plane files natively: where no file dialog can be shown,
/// "Save to a file" writes there and "Open a file" lists it (D127).
#[derive(Debug, Clone)]
pub struct SharedFolder {
    folder: PathBuf,
}

impl SharedFolder {
    pub fn at(folder: PathBuf) -> SharedFolder {
        SharedFolder { folder }
    }

    /// `Paperplane` in this system's documents folder.
    pub fn platform() -> Option<SharedFolder> {
        let documents = documents_folder(|name| std::env::var_os(name), |path| fs::read_to_string(path).ok())?;
        Some(SharedFolder::at(documents.join(SHARED_FOLDER)))
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Writes `file` into the folder under its name, or with " 2", " 3" and
    /// so on before the extension if a file has that name. Returns the
    /// path written.
    pub fn give(&self, file: &Outgoing) -> Result<PathBuf, StoreError> {
        let (stem, extension) = file.file_name.rsplit_once('.').unwrap_or((&file.file_name, EXTENSION));
        let path = (1..)
            .map(|n| match n {
                1 => self.folder.join(&file.file_name),
                n => self.folder.join(format!("{stem} {n}.{extension}")),
            })
            .find(|path| !path.exists())
            .expect("an endless range has a free name");
        write_atomically(&path, &file.text).map_err(|error| store_error(&error))?;
        Ok(path)
    }

    /// The plane files in the folder (`.paperplane`, and `.ron` for bare
    /// fold programs), by name. A folder that does not exist has none.
    pub fn files(&self) -> Result<Vec<PathBuf>, StoreError> {
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(store_error(&error)),
        };
        let mut files = Vec::new();
        for entry in entries {
            let path = entry.map_err(|error| store_error(&error))?.path();
            let visible = path.file_name().and_then(|name| name.to_str()).is_some_and(|name| !name.starts_with('.'));
            let plane = path.extension().is_some_and(|extension| extension == EXTENSION || extension == "ron");
            if visible && plane && path.is_file() {
                files.push(path);
            }
        }
        // By name without the extension, so "Glider" comes before "Glider 2".
        files.sort_by_cached_key(|path| {
            let stem = path.file_stem().map(|stem| stem.to_string_lossy().to_lowercase()).unwrap_or_default();
            (stem, path.clone())
        });
        Ok(files)
    }

    /// Shows the folder in the system's file manager, made first if needed.
    pub fn show(&self) -> Result<(), StoreError> {
        fs::create_dir_all(&self.folder).map_err(|error| store_error(&error))?;
        let opener = if cfg!(windows) {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let mut child =
            std::process::Command::new(opener).arg(&self.folder).spawn().map_err(|error| store_error(&error))?;
        // The opener ends at once; waiting keeps it from lingering.
        std::thread::spawn(move || child.wait());
        Ok(())
    }
}

impl Files for SharedFolder {
    fn give(&mut self, file: &Outgoing) -> Result<Given, StoreError> {
        let path = SharedFolder::give(self, file)?;
        let file = path.file_name().map_or_else(|| file.file_name.clone(), |name| name.to_string_lossy().into_owned());
        Ok(Given::Written { file })
    }

    fn offer(&mut self) -> Result<Offered, StoreError> {
        Ok(Offered::Listed(self.files()?.into_iter().map(Listed::new).collect()))
    }

    fn read(&self, file: &Listed) -> Result<String, OpenError> {
        read_file(file.path())
    }

    /// The folder has no dialog. Files dropped onto the window come in
    /// through the window, which hands them to the core itself.
    fn take_answered(&mut self) -> Vec<Answered> {
        Vec::new()
    }

    fn show_folder(&self) -> Result<(), StoreError> {
        self.show()
    }

    fn place(&self) -> Place {
        Place::Folder(self.folder.display().to_string())
    }
}

/// The text of the plane file at `path`, for "Open a file" and a file
/// dropped onto the window, which the window reads itself.
///
/// Only a regular file is read: a folder, a named pipe or a device is no
/// plane, and a pipe without a writer would keep the window waiting. A
/// file is read through a limit of one byte more than a plane may have, so
/// that a file that grows while it is read, or whose size the system does
/// not know, is refused as too large and never read to its end.
pub fn read_file(path: &Path) -> Result<String, OpenError> {
    let failed = |error: io::Error| OpenError::Store(store_error(&error));
    if !fs::metadata(path).map_err(failed)?.is_file() {
        return Err(OpenError::Read(ReadError::NotAPlane));
    }
    let limit = u64::try_from(MAX_BYTES).map_or(u64::MAX, |most| most + 1);
    let mut bytes = Vec::new();
    fs::File::open(path).and_then(|file| file.take(limit).read_to_end(&mut bytes)).map_err(failed)?;
    if bytes.len() > MAX_BYTES {
        return Err(OpenError::Read(ReadError::TooLarge));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new empty folder for one test, under the system's temporary folder.
    fn fresh_folder(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("paperplane-folder-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the temporary folder is writable");
        folder
    }

    /// The program dies after the temporary file is written and before it
    /// is renamed: the old text stays, the shelf ignores the temporary file,
    /// the next write succeeds, and once the file is stale a write removes it.
    #[test]
    fn a_crash_between_writing_and_renaming_loses_nothing() {
        let root = fresh_folder("crash");
        let mut store = FolderStore::at(root.clone());
        let id = PlaneId::from_hex("00000000000000aa").unwrap();
        store.write(Key::Work, "the old work").unwrap();
        store.write(Key::Plane(id), "the old plane").unwrap();
        // The crash: the first half of each write, and no rename.
        let work = write_temporary(&store.path(Key::Work), b"the new work").unwrap();
        let plane = write_temporary(&store.path(Key::Plane(id)), b"the new plane").unwrap();

        let mut store = FolderStore::at(root.clone());
        assert_eq!(store.read(Key::Work).unwrap().as_deref(), Some("the old work"));
        assert_eq!(store.read(Key::Plane(id)).unwrap().as_deref(), Some("the old plane"));
        assert_eq!(store.planes().unwrap(), [id], "the temporary file is no plane");
        store.write(Key::Work, "the newer work").unwrap();
        assert_eq!(store.read(Key::Work).unwrap().as_deref(), Some("the newer work"));
        assert!(work.exists() && plane.exists(), "a temporary file of another write may still be in use");

        let long_ago = std::time::SystemTime::now() - STALE * 2;
        fs::File::options().write(true).open(&work).unwrap().set_modified(long_ago).unwrap();
        store.write(Key::Work, "the newest work").unwrap();
        assert!(!work.exists(), "a stale temporary file is removed");
        assert!(plane.exists(), "only the temporary files of the file written");
        let _ = fs::remove_dir_all(root);
    }

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| pairs.iter().find(|(key, _)| *key == name).map(|(_, value)| OsString::from(value))
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn the_data_folder_follows_the_xdg_rules() {
        let folder = |pairs: &[(&str, &str)]| data_folder(env(pairs));
        assert_eq!(folder(&[("HOME", "/home/a")]), Some(PathBuf::from("/home/a/.local/share/paperplane")));
        assert_eq!(folder(&[("HOME", "/home/a"), ("XDG_DATA_HOME", "/data")]), Some(PathBuf::from("/data/paperplane")));
        // A relative value is invalid and ignored.
        assert_eq!(
            folder(&[("HOME", "/home/a"), ("XDG_DATA_HOME", "data")]),
            Some(PathBuf::from("/home/a/.local/share/paperplane"))
        );
        assert_eq!(folder(&[]), None);
        assert_eq!(folder(&[("HOME", "relative")]), None);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn the_documents_folder_is_the_one_user_dirs_names() {
        let home = [("HOME", "/home/a")];
        let user_dirs = |text: &'static str| move |_: &Path| Some(text.to_owned());
        let named = "# written by xdg-user-dirs-update\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\n";
        assert_eq!(documents_folder(env(&home), user_dirs(named)), Some(PathBuf::from("/home/a/Dokumente")));
        let absolute = "XDG_DOCUMENTS_DIR=\"/srv/docs\"";
        assert_eq!(documents_folder(env(&home), user_dirs(absolute)), Some(PathBuf::from("/srv/docs")));
        for fallback in ["", "XDG_DOCUMENTS_DIR=\"$HOME/\"", "XDG_DOCUMENTS_DIR=relative"] {
            assert_eq!(documents_folder(env(&home), user_dirs(fallback)), Some(PathBuf::from("/home/a/Documents")));
        }
        assert_eq!(documents_folder(env(&home), |_| None), Some(PathBuf::from("/home/a/Documents")));
        assert_eq!(documents_folder(env(&[]), |_| None), None);
    }

    #[test]
    fn io_errors_become_store_errors() {
        let error = |kind| store_error(&io::Error::from(kind));
        assert_eq!(error(io::ErrorKind::StorageFull), StoreError::Full);
        assert_eq!(error(io::ErrorKind::QuotaExceeded), StoreError::Full);
        assert_eq!(error(io::ErrorKind::PermissionDenied), StoreError::Forbidden);
        assert_eq!(error(io::ErrorKind::ReadOnlyFilesystem), StoreError::Forbidden);
        assert!(matches!(error(io::ErrorKind::Interrupted), StoreError::Failed(_)));
    }
}
