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

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::files::{Files, Given, Listed, Offered, Picked};
use super::format::{EXTENSION, MAX_BYTES, ReadError};
use super::library::{OpenError, Outgoing};
use super::store::{Key, PlaneId, Store, StoreError};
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

/// Writes `text` to `path` whole or not at all: to a temporary file in the
/// same folder first, flushed to the disk, then renamed over `path`. A
/// crash before the rename leaves `path` as it was, and a temporary file
/// that the next write replaces.
pub(crate) fn write_atomically(path: &Path, text: &str) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let temporary = folder.join(format!(".{name}.tmp"));
    let mut file = fs::File::create(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)?;
    // The rename lives in the folder; on Unix the folder is flushed too. A
    // system that cannot open a folder as a file has no need.
    #[cfg(unix)]
    if let Ok(folder) = fs::File::open(folder) {
        let _ = folder.sync_all();
    }
    Ok(())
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
            Key::SetAside => self.root.join("set-aside.ron"),
            Key::Plane(id) => self.planes_folder().join(format!("{id}.{EXTENSION}")),
        }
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
        write_atomically(&self.path(key), text).map_err(|error| store_error(&error))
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

/// The folder of plane files to share natively: "Save to a file" writes
/// there, "Open a file" lists it.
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

    /// Natively files come in by being dropped onto the window, which the
    /// window hands to the core itself.
    fn take_picked(&mut self) -> Vec<Picked> {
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
/// dropped onto the window. A file too large to be a plane is not read.
pub fn read_file(path: &Path) -> Result<String, OpenError> {
    let size = fs::metadata(path).map_err(|error| store_error(&error))?.len();
    if usize::try_from(size).map_or(true, |size| size > MAX_BYTES) {
        return Err(OpenError::Read(ReadError::TooLarge));
    }
    let bytes = fs::read(path).map_err(|error| store_error(&error))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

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
