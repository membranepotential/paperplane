//! The browser's side of saving (D51): the store in `localStorage`, the
//! download of a plane file, and the file picker. Browser only.
//!
//! `localStorage` because it answers at once, as the frame loop and
//! [`Store`] expect, and a write in the handler of a hiding page completes;
//! a plane is a few kilobytes and the browser grants about 5 MiB per site.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use super::files::{Answered, Files, Given, Listed, Offered, Picked};
use super::format::{EXTENSION, MAX_BYTES, ReadError};
use super::library::{OpenError, Outgoing};
use super::store::{Key, PlaneId, Store, StoreError};
use super::text::Place;

/// The beginning of every key the program writes.
const PREFIX: &str = "paperplane/";
/// The beginning of the keys of the suite's stores, which it removes again.
const TEST_PREFIX: &str = "paperplane-test-";
/// The id of the hidden file input that "Open a file" clicks.
const PICKER_ID: &str = "plane-file";

/// The store in `localStorage`, every key under one prefix.
#[derive(Debug, Clone)]
pub struct BrowserStore {
    prefix: String,
}

impl BrowserStore {
    /// The program's store: `paperplane/work`, `paperplane/set-aside`,
    /// `paperplane/plane/<id>`.
    pub fn platform() -> BrowserStore {
        BrowserStore { prefix: PREFIX.to_owned() }
    }

    fn name(&self, key: Key) -> String {
        match key {
            Key::Work => format!("{}work", self.prefix),
            Key::SetAside => format!("{}set-aside", self.prefix),
            Key::Plane(id) => format!("{}plane/{id}", self.prefix),
        }
    }
}

/// The page's `localStorage`. A browser that blocks storage for the site
/// throws a `SecurityError` when the page asks for it.
fn local_storage() -> Result<web_sys::Storage, StoreError> {
    let window = web_sys::window().ok_or(StoreError::Unavailable)?;
    window.local_storage().map_err(|error| store_error(&error))?.ok_or(StoreError::Unavailable)
}

/// What an exception of `localStorage` means for the player.
fn store_error(error: &JsValue) -> StoreError {
    let Some(exception) = error.dyn_ref::<web_sys::DomException>() else {
        return StoreError::Failed(format!("{error:?}"));
    };
    match exception.name().as_str() {
        // Firefox named it NS_ERROR_DOM_QUOTA_REACHED before it followed the standard.
        "QuotaExceededError" | "NS_ERROR_DOM_QUOTA_REACHED" => StoreError::Full,
        "SecurityError" => StoreError::Forbidden,
        name => StoreError::Failed(format!("{name}: {}", exception.message())),
    }
}

impl Store for BrowserStore {
    fn read(&self, key: Key) -> Result<Option<String>, StoreError> {
        local_storage()?.get_item(&self.name(key)).map_err(|error| store_error(&error))
    }

    fn write(&mut self, key: Key, text: &str) -> Result<(), StoreError> {
        // `setItem` stores the whole text or throws and keeps the old one.
        local_storage()?.set_item(&self.name(key), text).map_err(|error| store_error(&error))
    }

    fn remove(&mut self, key: Key) -> Result<(), StoreError> {
        local_storage()?.remove_item(&self.name(key)).map_err(|error| store_error(&error))
    }

    fn planes(&self) -> Result<Vec<PlaneId>, StoreError> {
        let storage = local_storage()?;
        let planes = format!("{}plane/", self.prefix);
        let length = storage.length().map_err(|error| store_error(&error))?;
        let names = (0..length).filter_map(|index| storage.key(index).ok().flatten());
        Ok(names.filter_map(|name| name.strip_prefix(&planes).and_then(PlaneId::from_hex)).collect())
    }
}

/// Hands `file` to the player as a download.
pub(crate) fn download(file: &Outgoing) -> Result<(), StoreError> {
    let failed = |error: JsValue| StoreError::Failed(format!("{error:?}"));
    let window = web_sys::window().ok_or(StoreError::Unavailable)?;
    let document = window.document().ok_or(StoreError::Unavailable)?;
    let parts = js_sys::Array::of1(&JsValue::from_str(&file.text));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("text/plain;charset=utf-8");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &options).map_err(failed)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(failed)?;
    let link: web_sys::HtmlAnchorElement = document.create_element("a").map_err(failed)?.unchecked_into();
    link.set_href(&url);
    link.set_download(&file.file_name);
    link.click();
    // The browser reads the address when the download starts, after this
    // task; a minute later nobody needs it.
    let revoke = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 60_000);
    Ok(())
}

/// The browser's side of plane files: the download and the file picker.
pub struct BrowserFiles {
    /// Wakes the program when a picked file has been read.
    wake: Rc<dyn Fn()>,
}

impl BrowserFiles {
    pub fn new(wake: impl Fn() + 'static) -> BrowserFiles {
        BrowserFiles { wake: Rc::new(wake) }
    }
}

impl std::fmt::Debug for BrowserFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrowserFiles").finish_non_exhaustive()
    }
}

impl Files for BrowserFiles {
    fn give(&mut self, file: &Outgoing) -> Result<Given, StoreError> {
        download(file).map(|()| Given::Downloaded)
    }

    fn offer(&mut self) -> Result<Offered, StoreError> {
        let wake = Rc::clone(&self.wake);
        pick_file(move || wake()).map(|()| Offered::Picker)
    }

    /// The browser lists no files; it has its picker.
    fn read(&self, _file: &Listed) -> Result<String, OpenError> {
        Err(OpenError::Store(StoreError::Unavailable))
    }

    fn take_answered(&mut self) -> Vec<Answered> {
        take_picked().into_iter().map(Answered::Picked).collect()
    }

    /// The browser shows no folder.
    fn show_folder(&self) -> Result<(), StoreError> {
        Err(StoreError::Unavailable)
    }

    fn place(&self) -> Place {
        Place::Browser
    }
}

thread_local! {
    /// Files picked and read, which the program has not taken yet.
    static PICKED: RefCell<Vec<Picked>> = const { RefCell::new(Vec::new()) };
}

/// Opens the browser's file picker for plane files. The browser opens it
/// only shortly after a press of the player. Each file picked is read and
/// waits for [`take_picked`]; `wake` is called then, so that the program
/// draws a frame and takes it.
fn pick_file(wake: impl Fn() + 'static) -> Result<(), StoreError> {
    let failed = |error: JsValue| StoreError::Failed(format!("{error:?}"));
    let document = web_sys::window().and_then(|window| window.document()).ok_or(StoreError::Unavailable)?;
    let input: web_sys::HtmlInputElement = match document.get_element_by_id(PICKER_ID) {
        Some(input) => input.unchecked_into(),
        None => {
            let input: web_sys::HtmlInputElement = document.create_element("input").map_err(failed)?.unchecked_into();
            input.set_id(PICKER_ID);
            input.set_type("file");
            input.set_accept(&format!(".{EXTENSION},.ron"));
            input.set_hidden(true);
            document.body().ok_or(StoreError::Unavailable)?.append_child(&input).map_err(failed)?;
            input
        }
    };
    // One listener at a time: the last press decides who is woken.
    let source = input.clone();
    let wake: Rc<dyn Fn()> = Rc::new(wake);
    let changed = Closure::<dyn Fn()>::new(move || {
        let Some(file) = source.files().and_then(|files| files.get(0)) else { return };
        // The same file can be picked again after this one.
        source.set_value("");
        read_picked(file, Rc::clone(&wake));
    });
    input.set_onchange(Some(changed.as_ref().unchecked_ref()));
    changed.forget();
    input.click();
    Ok(())
}

/// Reads a picked file, too large ones not at all, and wakes the program
/// when it waits.
fn read_picked(file: web_sys::File, wake: Rc<dyn Fn()>) {
    let file_name = file.name();
    if file.size() > MAX_BYTES as f64 {
        PICKED.with_borrow_mut(|picked| {
            picked.push(Picked { file_name, text: Err(OpenError::Read(ReadError::TooLarge)) })
        });
        wake();
        return;
    }
    let reading = wasm_bindgen_futures::JsFuture::from(file.text());
    wasm_bindgen_futures::spawn_local(async move {
        let text = match reading.await {
            Ok(text) => Ok(text.as_string().unwrap_or_default()),
            Err(error) => Err(OpenError::Store(StoreError::Failed(format!("{error:?}")))),
        };
        PICKED.with_borrow_mut(|picked| picked.push(Picked { file_name, text }));
        wake();
    });
}

/// The files picked since the last call, oldest first.
fn take_picked() -> Vec<Picked> {
    PICKED.with_borrow_mut(std::mem::take)
}

/// Runs the suite of `storage::suite` on `localStorage`, in stores under
/// keys of their own that it removes afterwards. For the browser tests:
/// returns `"ok"`, or the check that failed.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = paperplaneStoreSuite)]
pub fn store_suite() -> String {
    let mut count = 0;
    let outcome = super::suite::run(&mut || {
        count += 1;
        // Two handles on the same keys, as two tabs of the page have.
        let store = BrowserStore { prefix: format!("{TEST_PREFIX}{count}/") };
        [Box::new(store.clone()), Box::new(store)]
    });
    remove_test_keys();
    match outcome {
        Ok(()) => "ok".to_owned(),
        Err(failure) => failure,
    }
}

/// Tries to write `bytes` bytes to `localStorage` under a test key, and
/// removes them again. For the browser tests of a full store: returns
/// `"ok"`, `"Full"`, `"Forbidden"`, `"Unavailable"` or `"Failed"`.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = paperplaneStoreTryWrite)]
pub fn store_try_write(bytes: usize) -> String {
    let mut store = BrowserStore { prefix: format!("{TEST_PREFIX}try/") };
    let outcome = store.write(Key::Work, &"x".repeat(bytes));
    remove_test_keys();
    match outcome {
        Ok(()) => "ok",
        Err(StoreError::Full) => "Full",
        Err(StoreError::Forbidden) => "Forbidden",
        Err(StoreError::Unavailable) => "Unavailable",
        Err(StoreError::Failed(_)) => "Failed",
    }
    .to_owned()
}

fn remove_test_keys() {
    let Ok(storage) = local_storage() else { return };
    let length = storage.length().unwrap_or(0);
    let names: Vec<String> = (0..length)
        .filter_map(|index| storage.key(index).ok().flatten())
        .filter(|name| name.starts_with(TEST_PREFIX))
        .collect();
    for name in names {
        let _ = storage.remove_item(&name);
    }
}
