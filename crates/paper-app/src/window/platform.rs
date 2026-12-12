//! What differs between the native program and the browser for the
//! window: the storage, the seed of new ids, the pixel ratio, the kind of
//! pointer, and how the session log is handed over.

use std::sync::Arc;

use winit::window::Window;

use crate::core::Core;
use crate::storage::text::Place;
use crate::storage::{Files, Store};

/// The player asked in the panel "Session log" for the log of `core`, which
/// `journal` writes: natively its folder opens in the file manager, in the
/// browser it downloads.
pub(super) fn hand_over_log(core: &Core, journal: &crate::journal::Journal) {
    let handed = match core.session_log() {
        crate::journal::SessionLog::Off => Ok(()),
        #[cfg(not(target_arch = "wasm32"))]
        crate::journal::SessionLog::Folder { folder } => {
            journal.flush();
            crate::storage::folder::SharedFolder::at(folder.into()).show()
        }
        #[cfg(target_arch = "wasm32")]
        crate::journal::SessionLog::Browser => crate::journal::browser::download(journal),
        // A log of the other platform never reaches this one.
        #[allow(unreachable_patterns)]
        _ => Ok(()),
    };
    if let Err(error) = handed {
        crate::report(&format!("cannot hand over the session log: {error}"));
    }
}

/// The platform's store and plane files: the data folder and the system's
/// file dialog over `window` natively (D127), with the folder of plane
/// files where no dialog can be shown; `localStorage`, the download and the
/// file picker in the browser. A system without a data folder gets a store
/// that says so whenever it is used.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn platform_storage(window: &Arc<Window>) -> (Box<dyn Store>, Box<dyn Files>, Place) {
    use crate::storage::MemoryStore;
    use crate::storage::dialog::{DialogFiles, SystemDialog};
    use crate::storage::folder::{FolderStore, SharedFolder};
    let (store, place): (Box<dyn Store>, Place) = match FolderStore::platform() {
        Ok(store) => {
            let place = Place::Folder(store.root().display().to_string());
            (Box::new(store), place)
        }
        Err(_) => (Box::new(MemoryStore::unavailable()), Place::default()),
    };
    // Without a documents folder, the folder of plane files is where the
    // program was started.
    let shared = SharedFolder::platform().unwrap_or_else(|| SharedFolder::at("Paperplane".into()));
    let files = DialogFiles::new(Box::new(SystemDialog::new(Arc::clone(window))), shared);
    (store, Box::new(files), place)
}

/// In the browser a picked file is read after the frame that opened the
/// picker; reading it wakes the window.
#[cfg(target_arch = "wasm32")]
pub(super) fn platform_storage(window: &Arc<Window>) -> (Box<dyn Store>, Box<dyn Files>, Place) {
    use crate::storage::browser::{BrowserFiles, BrowserStore};
    let wake = Arc::clone(window);
    let files = BrowserFiles::new(move || wake.request_redraw());
    (Box::new(BrowserStore::platform()), Box::new(files), Place::Browser)
}

/// A seed for the ids of new saved planes (D51), from the system's random
/// numbers, so that two programs on one store, such as two tabs of one
/// browser, draw ids of their own. Natively std's hash keys come from the
/// system's random source.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::hash::RandomState::new().build_hasher().finish()
}

/// A seed for the ids of new saved planes (D51), from the browser's random
/// numbers (`crypto.getRandomValues`). Std's own random source on this
/// target gives the same numbers in every page. A browser without `crypto`
/// gets the time and `Math.random` instead.
#[cfg(target_arch = "wasm32")]
pub(super) fn seed() -> u64 {
    let mut bytes = [0_u8; 8];
    let crypto = web_sys::window().and_then(|window| window.crypto().ok());
    if crypto.is_some_and(|crypto| crypto.get_random_values_with_u8_array(&mut bytes).is_ok()) {
        return u64::from_le_bytes(bytes);
    }
    let time = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    (time as u64) ^ ((js_sys::Math::random() * 2f64.powi(53)) as u64).rotate_left(32)
}

/// Physical pixels per point of the surface. Natively the window's scale
/// factor; in the browser the canvas's own ratio of pixels to CSS pixels,
/// which differs from `devicePixelRatio` where the browser keeps the canvas
/// at fewer pixels, as Chromium's phone emulation does.
pub(super) fn pixels_per_point(window: &Window) -> f32 {
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::canvas_pixels_per_point().unwrap_or(window.scale_factor() as f32)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        window.scale_factor() as f32
    }
}

/// True if the main pointer is a finger. Natively the core switches to touch
/// sizes when the first touch arrives.
pub(super) fn coarse_pointer() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::coarse_pointer()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}
