//! Saving through the whole program, headless: the menu, Ctrl+S, the
//! shelf's choices, plane files, the notice strip, and the plane in work
//! kept and restored (docs/interface/saving.md). Each core gets memory
//! storage, as the window gets the platform's.

use egui::{Event, Key, Modifiers};
use paper_fold::Preset;

use super::*;
use crate::gallery::Choice;
use crate::headless::Headless;
use crate::plane::Origin;
use crate::state::KeepWork;
use crate::storage::store::{Ids, SharedStore};
use crate::storage::text::Place;
use crate::storage::{
    Files, Key as StoreKey, Library, MemoryFiles, MemoryStore, Picked, PlaneFile, PlaneId, PlaneName, Store, StoreError,
};

const DESKTOP: [f32; 2] = [1280.0, 800.0];
const PHONE: [f32; 2] = [390.0, 844.0];

/// The program with `app` on memory storage, in a window of `size`.
fn with_storage(
    app: App,
    store: impl Store + 'static,
    files: impl Files + 'static,
    restore: bool,
    size: [f32; 2],
) -> Headless {
    let keep = if restore { KeepWork::Restore } else { KeepWork::Never };
    let mut core = Core::new(app);
    let storage = Storage {
        library: Library::new(Box::new(store), 7),
        files: Box::new(files),
        place: Place::Folder("/data/paperplane".to_owned()),
    };
    core.attach_storage(storage, keep);
    Headless::with_core(core, size[0], size[1])
}

/// A blank sheet with a preset's folds: a plane of the player's own.
fn own_plane() -> App {
    let mut app = App::new(Origin::BlankSheet);
    app.plane.set_program(Preset::TheBasic.program());
    app
}

fn desktop(app: App) -> Headless {
    with_storage(app, MemoryStore::default(), MemoryFiles::default(), false, DESKTOP)
}

/// Takes the last fold step away, as the fold screen's undo does.
fn change(app: &mut Headless) {
    let plane = &mut app.core_mut().app_mut().plane;
    let mut program = plane.program().clone();
    program.steps.pop();
    plane.set_program(program);
    app.advance(0.1);
}

fn menu(app: &mut Headless, entry: &str) {
    app.click("app-menu").expect("the menu button shows");
    app.click(entry).unwrap_or_else(|error| panic!("{entry}: {error:?}"));
}

/// "Save" or "Save as a copy" in the menu where it must ask for a name
/// (D87): the first "Save" of a plane, every "Save as a copy". Enter takes
/// the name it suggests.
fn save_named(app: &mut Headless, entry: &str) {
    menu(app, entry);
    app.advance(0.1);
    let dialog = if entry == "menu-save-copy" { "copy-plane" } else { "save-plane" };
    assert!(app.is_visible(&format!("{dialog}-field")), "{entry} asks for a name");
    app.key(Key::Enter);
    app.advance(0.1);
}

/// "Save" of a plane saved before: it asks nothing.
fn save_again(app: &mut Headless) {
    menu(app, "menu-save");
    app.advance(0.1);
    assert!(!app.is_visible("save-plane-field"), "a plane saved before is saved without a question");
}

fn notice(app: &Headless) -> &str {
    app.core().saving_notice().unwrap_or("")
}

fn saved_ids(app: &Headless) -> Vec<PlaneId> {
    app.core().app().library().planes().iter().map(|saved| saved.id).collect()
}

fn command(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }
}

/// Opens the gallery and the page of the saved plane `id`.
fn open_page(app: &mut Headless, id: PlaneId) {
    if app.step().is_some() {
        menu(app, "menu-gallery");
    }
    app.click(&format!("saved-{id}")).expect("the saved plane has a card");
}

#[test]
fn save_then_change_then_save_again_keeps_one_plane() {
    let mut app = desktop(own_plane());
    assert_eq!(app.core().app().plane_name(), "Blank A4 sheet, changed");
    save_named(&mut app, "menu-save");
    assert_eq!(notice(&app), "Saved “My plane” in My planes.");
    assert!(app.is_visible("saving-notice"));
    assert_eq!(app.core().app().plane_name(), "My plane");
    // Nothing to save: the entry shows, and is off.
    app.click("app-menu").unwrap();
    assert!(!app.control("menu-save").expect("Save shows").enabled);
    app.key(Key::Escape);

    change(&mut app);
    assert_eq!(app.core().app().plane_name(), "My plane, changed");
    app.send([command(Key::S)]);
    app.advance(0.1);
    assert_eq!(app.core().app().plane_name(), "My plane", "Ctrl+S saved");
    assert_eq!(saved_ids(&app).len(), 1, "the same plane, replaced");

    // A confirmation goes by itself.
    app.advance(saving::CONFIRMATION_SECONDS + 0.5);
    assert!(!app.is_visible("saving-notice"));
}

#[test]
fn a_preset_is_never_overwritten_and_save_as_a_copy_gives_a_second_plane() {
    let mut app = desktop(App::new(Origin::Preset(Preset::ClassicDart)));
    app.click("app-menu").unwrap();
    assert!(!app.is_visible("menu-save"), "a preset offers no Save");
    app.key(Key::Escape);
    app.send([command(Key::S)]);
    app.advance(0.1);
    assert!(app.is_visible("copy-plane-field"), "Ctrl+S saves a copy of a preset");
    app.key(Key::Escape);
    app.advance(0.1);
    save_named(&mut app, "menu-save-copy");
    assert_eq!(notice(&app), "Added “Classic dart (copy)” to My planes.");
    let first = app.core().app().saved_as().expect("the copy is the plane in work");

    change(&mut app);
    save_named(&mut app, "menu-save-copy");
    assert_eq!(notice(&app), "Added “Classic dart (copy 2)” to My planes.");
    assert_eq!(saved_ids(&app).len(), 2);
    assert_ne!(app.core().app().saved_as(), Some(first));
    assert_eq!(app.core().app().library().program(first), Some(&Preset::ClassicDart.program()), "stored as it was");
}

#[test]
fn a_saved_plane_is_renamed_in_its_dialog_with_the_keyboard() {
    let mut app = desktop(own_plane());
    save_named(&mut app, "menu-save");
    let id = app.core().app().saved_as().unwrap();
    open_page(&mut app, id);
    assert!(app.is_visible("gallery-rename"));

    // Escape leaves the name as it was.
    app.click("gallery-rename").unwrap();
    app.advance(0.1);
    assert!(app.is_visible("rename-plane-field"));
    app.key(Key::Escape);
    assert!(!app.is_visible("rename-plane-field"));
    assert_eq!(app.core().app().library().get(id).unwrap().plane.name.as_str(), "My plane");

    // An empty name is refused in the dialog, which says so.
    app.click("gallery-rename").unwrap();
    app.advance(0.1);
    app.send([
        command(Key::A),
        Event::Key {
            key: Key::Backspace,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
    ]);
    app.key(Key::Enter);
    assert!(app.is_visible("rename-plane-field"), "the dialog stays");
    assert!(app.shows_text(crate::storage::text::NAME_NEEDED));

    app.send([Event::Text("Long glider".to_owned())]);
    app.key(Key::Enter);
    app.advance(0.1);
    assert!(!app.is_visible("rename-plane-field"));
    assert_eq!(app.core().app().library().get(id).unwrap().plane.name.as_str(), "Long glider");
    assert_eq!(app.core().app().plane_name(), "Long glider", "the plane in work follows");
}

#[test]
fn a_saved_plane_duplicates_deletes_and_opens_after_the_question() {
    let mut app = desktop(own_plane());
    save_named(&mut app, "menu-save");
    let id = app.core().app().saved_as().unwrap();
    change(&mut app);
    open_page(&mut app, id);

    app.click("gallery-duplicate").unwrap();
    assert_eq!(notice(&app), "Added “My plane (copy)” to My planes.");
    assert_eq!(saved_ids(&app).len(), 2);

    // The plane in work has unsaved changes: opening asks first.
    app.click("gallery-fold").unwrap();
    assert_eq!(app.step(), None, "still in the gallery");
    app.advance(0.1);
    assert!(app.is_visible("replace-plane-confirm"));
    app.click("replace-plane-confirm").unwrap();
    assert_eq!(app.step(), Some(Step::Fold));
    assert_eq!(app.core().app().saved_as(), Some(id));
    assert!(!app.core().app().unsaved(), "the stored plane opened");

    open_page(&mut app, id);
    app.click("gallery-delete").unwrap();
    app.advance(0.1);
    app.click("delete-plane-confirm").unwrap();
    assert!(!saved_ids(&app).contains(&id));
    assert_eq!(app.core().app().plane_name(), "My plane, changed", "the plane in work stays, unsaved");
}

/// Memory files go through a folder of plane files, as the native program
/// did before D127 and as its session logs replay.
#[test]
fn plane_files_go_out_and_come_in() {
    let dart = App::new(Origin::Preset(Preset::ClassicDart)).file_of_plane();
    let files = MemoryFiles::listing(&[(dart.file_name.as_str(), dart.text.as_str())]);
    let mut app = with_storage(App::start(), MemoryStore::default(), files, false, DESKTOP);
    app.click("gallery-open-file").unwrap();
    app.advance(0.1);
    assert!(app.shows_text("Plane files in the memory:"));
    app.click("open-file-0").unwrap();
    assert_eq!(notice(&app), "Added “Classic dart” to My planes.");
    assert_eq!(app.step(), Some(Step::Fold), "the file opened");
    assert!(!app.is_visible("open-file-0"));

    menu(&mut app, "menu-save-file");
    assert_eq!(notice(&app), "Wrote “Classic dart.paperplane” to the folder the memory.");
    assert!(app.is_visible("saving-notice-action"), "Show the folder");
    app.click("saving-notice-dismiss").unwrap();
    assert!(!app.is_visible("saving-notice"));

    // Natively, an empty folder says where to put files.
    let mut empty = desktop(App::start());
    empty.click("gallery-open-file").unwrap();
    assert!(notice(&empty).starts_with("No plane files in the memory."), "{}", notice(&empty));
}

#[test]
fn a_picked_file_that_is_no_plane_is_refused_in_one_sentence() {
    let picks = vec![Picked { file_name: "notes.txt".to_owned(), text: Ok("hello".to_owned()) }];
    let mut app = with_storage(App::start(), MemoryStore::default(), MemoryFiles::picking(picks), false, DESKTOP);
    app.click("gallery-open-file").unwrap();
    app.advance(0.1);
    assert_eq!(notice(&app), "“notes.txt” is not a Paperplane plane. Choose a file that ends in .paperplane.");
    assert!(saved_ids(&app).is_empty());
    assert_eq!(app.step(), None);
    // A problem stays until the player dismisses it.
    app.advance(saving::CONFIRMATION_SECONDS + 1.0);
    assert!(app.is_visible("saving-notice-dismiss"));
}

#[test]
fn a_full_store_says_so_and_loses_nothing() {
    let mut app = with_storage(own_plane(), MemoryStore::with_room(10), MemoryFiles::default(), false, PHONE);
    let before = app.core().app().plane.program().clone();
    save_named(&mut app, "menu-save");
    assert_eq!(notice(&app), "Paperplane could not save: the disk is full. Free some space, then try again.");
    assert!(app.core().app().unsaved(), "the plane stays as it was, with its changes");
    assert_eq!(app.core().app().plane.program(), &before);
    assert!(app.is_visible("saving-notice-dismiss"), "the notice fits a phone");
}

#[test]
fn a_store_that_refuses_at_the_start_says_so() {
    let app = with_storage(App::start(), MemoryStore::forbidden(), MemoryFiles::default(), true, DESKTOP);
    assert_eq!(
        notice(&app),
        "Paperplane may not read My planes in its folder /data/paperplane. Check the folder's permissions."
    );
}

/// The text the store holds under `key`.
fn stored(app: &Headless, key: StoreKey) -> Option<String> {
    app.core().app().library().store().read(key).unwrap()
}

#[test]
fn the_plane_in_work_is_kept_and_comes_back_at_the_next_start() {
    let mut app = with_storage(own_plane(), MemoryStore::default(), MemoryFiles::default(), true, DESKTOP);
    app.core_mut().app_mut().go_to(Step::Shape).unwrap();
    app.advance(2.5);
    let work = stored(&app, StoreKey::Work).expect("the plane in work was written");

    let mut store = MemoryStore::default();
    store.write(StoreKey::Work, &work).unwrap();
    let again = with_storage(App::start(), store, MemoryFiles::default(), true, DESKTOP);
    assert_eq!(again.step(), Some(Step::Shape));
    assert_eq!(again.core().app().plane.program(), &Preset::TheBasic.program());

    // A start that named a plane restores nothing and writes nothing.
    let mut store = MemoryStore::default();
    store.write(StoreKey::Work, &work).unwrap();
    let mut look =
        with_storage(App::new(Origin::Preset(Preset::ClassicDart)), store, MemoryFiles::default(), false, DESKTOP);
    change(&mut look);
    look.advance(2.5);
    look.core_mut().keep_now();
    assert_eq!(stored(&look, StoreKey::Work), Some(work), "the kept plane is untouched");
}

#[test]
fn a_kept_plane_that_does_not_read_is_set_aside_and_the_player_reads_why() {
    let mut store = MemoryStore::default();
    store.write(StoreKey::Work, "(format: 99)").unwrap();
    let app = with_storage(App::start(), store, MemoryFiles::default(), true, DESKTOP);
    assert!(notice(&app).starts_with("The plane you were working on could not be opened"), "{}", notice(&app));
    assert_eq!(stored(&app, StoreKey::SetAside).as_deref(), Some("(format: 99)"));
    assert_eq!(app.step(), None, "the gallery opens");
}

/// A long name is cut with an ellipsis in the menu button, which stays in
/// its place: between the steps and the window's edge.
#[test]
fn a_long_name_never_overlaps_the_steps() {
    let name = "A plane with a name as long as the program allows, sixty cha";
    assert_eq!(name.chars().count(), 60);
    for width in [crate::ui::room::FOR_A_FINGER.narrowest().x, 720.0, 1280.0] {
        let mut app = desktop(own_plane());
        save_named(&mut app, "menu-save");
        let id = app.core().app().saved_as().unwrap();
        app.core_mut().app_mut().rename(id, crate::storage::PlaneName::new(name).unwrap()).unwrap();
        app.resize(width, 800.0);
        let layout = *app.core().layout().unwrap();
        let button = app.control("app-menu").unwrap().rect;
        let steps = app.control("step-fold").unwrap().rect.union(app.control("step-throw").unwrap().rect);
        assert!(!button.intersects(steps.shrink(0.5)), "{width}: {button:?} meets the steps {steps:?}");
        assert!(layout.top_bar.contains_rect(button), "{width}: {button:?} leaves the top bar");
    }
}

// The review of part 1 (findings by number) and two programs on one store.

/// Every text of `store`, in a new memory store: what the next start finds.
fn copied(store: &dyn Store) -> MemoryStore {
    let mut copy = MemoryStore::default();
    let mut keys = vec![StoreKey::Work, StoreKey::SetAside];
    keys.extend(store.planes().unwrap().into_iter().map(StoreKey::Plane));
    for key in keys {
        if let Some(text) = store.read(key).unwrap() {
            copy.write(key, &text).unwrap();
        }
    }
    copy
}

/// The program started again on what `app` stored.
fn restarted(app: &Headless) -> Headless {
    with_storage(App::start(), copied(app.core().app().library().store()), MemoryFiles::default(), true, DESKTOP)
}

fn name(text: &str) -> PlaneName {
    PlaneName::new(text).unwrap()
}

fn shelf_names(app: &Headless) -> Vec<String> {
    app.core().app().library().planes().iter().map(|saved| saved.plane.name.to_string()).collect()
}

/// Finding 1: a record that does not read and cannot be set aside, as in a
/// store too full for the copy, is never overwritten (D52).
#[test]
fn a_record_that_cannot_be_set_aside_is_never_overwritten() {
    let record = format!("(format: 7, {})", "x".repeat(3000));
    let mut store = MemoryStore::with_room(4000);
    store.write(StoreKey::Work, &record).unwrap();
    let mut app = with_storage(App::start(), store, MemoryFiles::default(), true, DESKTOP);
    let told = notice(&app).to_owned();
    app.click("plane-classic_dart").unwrap();
    app.click("gallery-fold").unwrap();
    change(&mut app);
    app.advance(2.5);
    app.core_mut().keep_now();
    assert!(stored(&app, StoreKey::Work) == Some(record), "the record is as it was");
    assert!(
        told.starts_with("Paperplane could not read the plane you were working on"),
        "the player reads that it stays as it was and that nothing is kept: {told}"
    );
}

/// Finding 2: a dropped or picked file goes onto the shelf, and opens only
/// after the question when the plane in work has unsaved changes.
#[test]
fn a_dropped_file_asks_before_it_replaces_unsaved_work() {
    let mut app = desktop(own_plane());
    let before = app.core().app().plane.program().clone();
    assert!(app.core().app().unsaved());
    let file = PlaneFile { name: name("Dropped dart"), program: Preset::ClassicDart.program() };
    app.core_mut().open_file(Picked { file_name: "Dropped dart.paperplane".to_owned(), text: Ok(file.to_text()) });
    app.advance(0.1);
    assert!(app.is_visible("replace-plane-confirm"), "the question");
    app.click("replace-plane-cancel").expect("the question offers to cancel");
    assert_eq!(app.core().app().plane.program(), &before, "the plane in work stays");
    assert_eq!(shelf_names(&app), ["Dropped dart"], "and the file is on the shelf");
}

/// Finding 3: a window whose shelf is older than the store renames and
/// duplicates the plane as it is stored, not as it last read it; and a
/// Save keeps the name another window gave.
#[test]
fn another_window_renames_and_duplicates_the_plane_as_it_is_stored() {
    let shared = SharedStore::default();
    let mut a = with_storage(own_plane(), shared.clone(), MemoryFiles::default(), false, DESKTOP);
    save_named(&mut a, "menu-save");
    let id = a.core().app().saved_as().unwrap();
    let mut b = with_storage(App::start(), shared.clone(), MemoryFiles::default(), false, DESKTOP);
    change(&mut a);
    save_again(&mut a);
    let saved = a.core().app().plane.program().clone();

    b.core_mut().app_mut().rename(id, name("Glider")).unwrap();
    let (copy, _) = b.core_mut().app_mut().duplicate(id).unwrap();
    a.core_mut().app_mut().reload_shelf().unwrap();
    let library = a.core().app().library();
    assert_eq!(library.program(id), Some(&saved), "the program a saved stays");
    assert_eq!(library.get(id).map(|saved| saved.plane.name.as_str()), Some("Glider"));
    assert_eq!(library.program(copy), Some(&saved), "the copy has the stored program");

    change(&mut a);
    save_again(&mut a);
    assert_eq!(notice(&a), "Saved “Glider” in My planes.", "a Save keeps the name b gave");
}

/// Finding 4: a saved plane in work that was deleted comes back after a
/// restart under its last name, and Save puts it back under that name.
#[test]
fn a_deleted_plane_in_work_keeps_its_last_name_after_a_restart() {
    let mut app = with_storage(own_plane(), MemoryStore::default(), MemoryFiles::default(), true, DESKTOP);
    save_named(&mut app, "menu-save");
    let id = app.core().app().saved_as().unwrap();
    app.core_mut().app_mut().rename(id, name("Long glider")).unwrap();
    app.core_mut().app_mut().delete(id).unwrap();
    app.core_mut().keep_now();

    let mut again = restarted(&app);
    assert_eq!(again.core().app().plane_name(), "Long glider, changed");
    save_again(&mut again);
    assert_eq!(notice(&again), "Saved “Long glider” in My planes.");
    assert_eq!(again.core().app().saved_as(), Some(id));
}

/// Finding 6: a new plane never gets the id of the plane in work, also
/// when that plane was deleted and the ids repeat after a restart.
#[test]
fn a_new_plane_never_gets_the_id_of_the_plane_in_work() {
    let mut app = with_storage(own_plane(), MemoryStore::default(), MemoryFiles::default(), true, DESKTOP);
    save_named(&mut app, "menu-save");
    let id = app.core().app().saved_as().unwrap();
    assert_eq!(id, Ids::new(7).draw(), "the library of these tests draws this id first");
    app.core_mut().app_mut().delete(id).unwrap();
    app.core_mut().keep_now();

    // The next start draws the same ids, as tabs of one browser may.
    let mut again = restarted(&app);
    let file = PlaneFile { name: name("Opened"), program: Preset::ClassicDart.program() };
    let (opened, _) = again.core_mut().app_mut().add_file(&file.to_text(), "Opened.paperplane").unwrap();
    assert_ne!(opened, id, "the file's plane has an id of its own");
    save_again(&mut again);
    let mut names = shelf_names(&again);
    names.sort();
    assert_eq!(names, ["My plane", "Opened"], "the Save put the plane in work back, beside the file's plane");
}

/// Finding 9: Save never writes over a plane this program cannot read,
/// such as one a newer Paperplane saved meanwhile. The player reads what
/// to do instead.
#[test]
fn save_never_overwrites_a_plane_this_program_cannot_read() {
    let mut shared = SharedStore::default();
    let mut app = with_storage(own_plane(), shared.clone(), MemoryFiles::default(), false, DESKTOP);
    save_named(&mut app, "menu-save");
    let id = app.core().app().saved_as().unwrap();
    let newer = stored(&app, StoreKey::Plane(id)).unwrap().replace("format: 1", "format: 9");
    shared.write(StoreKey::Plane(id), &newer).unwrap();
    change(&mut app);
    save_again(&mut app);
    assert_eq!(stored(&app, StoreKey::Plane(id)), Some(newer), "the newer plane stays");
    assert!(notice(&app).contains("Save as a copy"), "{}", notice(&app));
    save_named(&mut app, "menu-save-copy");
    assert!(notice(&app).starts_with("Added"), "{}", notice(&app));
}

// The second review of saving (findings by number).

/// Finding 1: a failure that is no save names what failed and says what to
/// do; it never says that Paperplane could not save.
#[test]
fn a_failure_that_is_no_save_names_what_failed() {
    let mut app = desktop(App::start());
    let locked = Err(crate::storage::OpenError::Store(StoreError::Forbidden));
    app.core_mut().open_file(Picked { file_name: "locked.paperplane".to_owned(), text: locked });
    let read = notice(&app).to_owned();
    assert_eq!(
        read,
        "Paperplane may not read “locked.paperplane”. Check the file's permissions, or choose another file."
    );

    let refusing = MemoryFiles::refusing(StoreError::Failed("EIO".to_owned()));
    let mut app = with_storage(App::start(), MemoryStore::default(), refusing, false, DESKTOP);
    app.click("gallery-open-file").unwrap();
    let listed = notice(&app).to_owned();
    assert_eq!(
        listed,
        "Paperplane could not list the plane files in the memory. Try again, or drop a plane file onto the window."
    );
    app.core_mut().show_folder();
    let shown = notice(&app).to_owned();
    assert_eq!(
        shown,
        "Paperplane could not open the folder the memory in a file manager. Open the folder yourself; your file is there."
    );

    let mut start = with_storage(App::start(), Unlisted(MemoryStore::default()), MemoryFiles::default(), true, DESKTOP);
    let shelf = notice(&start).to_owned();
    assert_eq!(shelf, "Paperplane could not read My planes. Restart Paperplane to try again.");
    // The gallery reads the shelf again each time it opens.
    start.click("saving-notice-dismiss").unwrap();
    start.click("plane-classic_dart").unwrap();
    start.click("gallery-fold").unwrap();
    menu(&mut start, "menu-gallery");
    assert_eq!(notice(&start), shelf);
    for text in [read, listed, shown, shelf] {
        assert!(!text.contains("could not save"), "{text}");
    }
}

/// A store that cannot list its planes, while each text reads and writes.
#[derive(Debug)]
struct Unlisted(MemoryStore);

impl Store for Unlisted {
    fn read(&self, key: StoreKey) -> Result<Option<String>, StoreError> {
        self.0.read(key)
    }

    fn write(&mut self, key: StoreKey, text: &str) -> Result<(), StoreError> {
        self.0.write(key, text)
    }

    fn remove(&mut self, key: StoreKey) -> Result<(), StoreError> {
        self.0.remove(key)
    }

    fn planes(&self) -> Result<Vec<PlaneId>, StoreError> {
        Err(StoreError::Failed("EIO".to_owned()))
    }
}

/// A second window on `shared`, which reads the shelf as it starts.
fn second_window(shared: &SharedStore) -> Headless {
    with_storage(App::start(), shared.clone(), MemoryFiles::default(), false, DESKTOP)
}

/// Finding 3: Rename, Duplicate and "Save to a file" of a plane that
/// another window deleted, or that a newer Paperplane saved meanwhile,
/// change nothing, and the player reads why.
#[test]
fn a_plane_another_window_deleted_or_rewrote_is_left_alone_and_the_player_reads_why() {
    let mut shared = SharedStore::default();
    let mut a = with_storage(own_plane(), shared.clone(), MemoryFiles::default(), false, DESKTOP);
    save_named(&mut a, "menu-save");
    let id = a.core().app().saved_as().unwrap();
    let choices: [fn(&mut Core, PlaneId); 3] = [
        |core, id| core.named(asking::Naming::Rename(id), name("Glider")),
        |core, id| core.gallery_choice(Choice::Duplicate(id)),
        |core, id| core.gallery_choice(Choice::SaveToFile(id)),
    ];
    let put_back = |a: &mut Headless| a.core_mut().app_mut().save_again().expect("on the shelf").expect("put back");

    for choice in choices {
        let mut b = second_window(&shared);
        shared.remove(StoreKey::Plane(id)).unwrap();
        choice(b.core_mut(), id);
        assert_eq!(notice(&b), "“My plane” is no longer in My planes; another window deleted it.");
        assert_eq!(b.core().app().library().store().planes().unwrap(), [], "nothing was written");
        put_back(&mut a);
    }

    let newer = stored(&a, StoreKey::Plane(id)).unwrap().replace("format: 1", "format: 9");
    let told = [
        "A newer Paperplane has saved “My plane” meanwhile, so this one cannot rename it. Rename it in the newer Paperplane.",
        "A newer Paperplane has saved “My plane” meanwhile, so this one cannot copy it. Duplicate it in the newer Paperplane.",
        "A newer Paperplane has saved “My plane” meanwhile, so this one cannot write it to a file. \
         Save it to a file in the newer Paperplane.",
    ];
    for (choice, told) in choices.into_iter().zip(told) {
        let mut b = second_window(&shared);
        shared.write(StoreKey::Plane(id), &newer).unwrap();
        choice(b.core_mut(), id);
        assert_eq!(notice(&b), told);
        assert_eq!(stored(&b, StoreKey::Plane(id)), Some(newer.clone()), "the newer plane stays");
        assert_eq!(b.core().app().library().store().planes().unwrap(), [id], "and no copy was made");
        shared.remove(StoreKey::Plane(id)).unwrap();
        put_back(&mut a);
    }
}

/// Finding 4: a damaged record of the plane in work says that it is
/// damaged and where it was set aside, and promises nothing.
#[test]
fn a_damaged_record_says_where_it_was_set_aside_and_promises_nothing() {
    let mut app = with_storage(own_plane(), MemoryStore::default(), MemoryFiles::default(), true, DESKTOP);
    app.advance(0.1);
    let record = stored(&app, StoreKey::Work).expect("the plane in work was written");
    for damaged in [&record[..record.len() / 2], ""] {
        let mut store = MemoryStore::default();
        store.write(StoreKey::Work, damaged).unwrap();
        let again = with_storage(App::start(), store, MemoryFiles::default(), true, DESKTOP);
        assert_eq!(
            notice(&again),
            "The plane you were working on could not be opened: its record is damaged. Paperplane set the record \
             aside as set-aside.ron in the folder /data/paperplane; choose a plane to go on."
        );
        assert_eq!(stored(&again, StoreKey::SetAside).as_deref(), Some(damaged));
    }
}

/// Finding 7: a saved plane in work comes back unchanged when the shelf
/// cannot be listed at the start, and "Save to a file" of a saved plane
/// writes the plane as stored, not as the shelf last read it.
#[test]
fn what_matters_is_read_from_the_store_not_from_the_shelf_shown() {
    let mut app = with_storage(own_plane(), MemoryStore::default(), MemoryFiles::default(), true, DESKTOP);
    save_named(&mut app, "menu-save");
    app.core_mut().keep_now();
    let again = with_storage(
        App::start(),
        Unlisted(copied(app.core().app().library().store())),
        MemoryFiles::default(),
        true,
        DESKTOP,
    );
    assert_eq!(again.core().app().plane_name(), "My plane", "not changed");

    let shared = SharedStore::default();
    let mut a = with_storage(own_plane(), shared.clone(), MemoryFiles::default(), false, DESKTOP);
    save_named(&mut a, "menu-save");
    let id = a.core().app().saved_as().unwrap();
    let mut b = second_window(&shared);
    change(&mut a);
    save_again(&mut a);
    let file = b.core_mut().app_mut().file_of_saved(id).expect("the plane is stored");
    assert_eq!(PlaneFile::read(&file.text, "").unwrap().program, *a.core().app().plane.program());
}

/// Empties the focused name field, as Ctrl+A and Backspace do.
fn clear_field(app: &mut Headless) {
    let backspace = Event::Key {
        key: Key::Backspace,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    app.send([command(Key::A), backspace]);
    app.advance(0.1);
}

fn types(app: &mut Headless, text: &str) {
    app.send([Event::Text(text.to_owned())]);
    app.advance(0.1);
}

/// D87, request 92: the first "Save" asks for a name, filled in and
/// selected, so typing replaces it; Escape saves nothing, Enter saves, and
/// a later "Save" asks nothing.
#[test]
fn the_first_save_asks_for_a_name_and_later_saves_do_not() {
    let mut app = desktop(own_plane());
    menu(&mut app, "menu-save");
    app.advance(0.1);
    assert!(app.is_visible("save-plane-field"), "the first save asks for a name");
    assert!(app.shows_text("My plane"), "a name is filled in");
    app.key(Key::Escape);
    app.advance(0.1);
    assert!(!app.is_visible("save-plane-field"));
    assert_eq!((saved_ids(&app), app.step()), (vec![], Some(Step::Fold)), "nothing saved, the step stays");

    menu(&mut app, "menu-save");
    app.advance(0.1);
    types(&mut app, "Long glider");
    app.key(Key::Enter);
    app.advance(0.1);
    assert!(!app.is_visible("save-plane-field"));
    assert_eq!(notice(&app), "Saved “Long glider” in My planes.");
    assert_eq!(app.core().app().plane_name(), "Long glider");

    change(&mut app);
    menu(&mut app, "menu-save");
    app.advance(0.1);
    assert!(!app.is_visible("save-plane-field"), "a later save asks nothing");
    assert_eq!((app.core().app().plane_name(), saved_ids(&app).len()), ("Long glider".to_owned(), 1));
}

/// D87: an empty or taken name keeps the dialog open and says why, in a
/// line kept for it, so that neither the field nor the buttons move; the
/// button is off and Enter does nothing until the name can be taken.
#[test]
fn a_taken_or_empty_name_is_refused_in_place() {
    use crate::storage::text::{NAME_NEEDED, NAME_TAKEN};

    let mut app = desktop(App::new(Origin::Preset(Preset::ClassicDart)));
    save_named(&mut app, "menu-save-copy");
    menu(&mut app, "menu-save-copy");
    app.advance(0.1);
    let controls = |app: &Headless| {
        let control = |name: &str| app.control(name).unwrap_or_else(|| panic!("{name} shows"));
        (control("copy-plane-field"), control("copy-plane-confirm"))
    };
    let (field, confirm) = controls(&app);
    assert!(confirm.enabled, "the name filled in, “Classic dart (copy 2)”, is free");

    for (typed, problem) in [("Classic dart (copy)", NAME_TAKEN), ("", NAME_NEEDED)] {
        clear_field(&mut app);
        types(&mut app, typed);
        assert!(app.shows_text(problem), "{typed:?} is refused with {problem:?}");
        let (field_now, confirm_now) = controls(&app);
        assert!(!confirm_now.enabled);
        assert_eq!((field_now.rect, confirm_now.rect), (field.rect, confirm.rect), "the message moves nothing");
        app.key(Key::Enter);
        app.advance(0.1);
        assert!(app.is_visible("copy-plane-field"), "Enter does not take {typed:?}");
    }

    clear_field(&mut app);
    types(&mut app, "Dart for the hall");
    app.key(Key::Enter);
    app.advance(0.1);
    assert_eq!(notice(&app), "Added “Dart for the hall” to My planes.");
    assert_eq!(saved_ids(&app).len(), 2, "no plane got a number it was not given");
}

/// The rename dialog waits behind the message of a window too small
/// (D111), with what was typed and the keyboard in its field.
#[test]
fn the_rename_dialog_waits_behind_the_message_with_its_field_focused() {
    let renaming = || {
        let mut app = desktop(own_plane());
        save_named(&mut app, "menu-save");
        menu(&mut app, "menu-rename");
        app.advance(0.1);
        types(&mut app, "Long");
        app
    };
    let mut app = renaming();
    app.core_mut().record_texts();
    assert!(app.is_visible("rename-plane-field"));
    crate::core::too_small_tests::comes_back_as_it_was(&mut app, DESKTOP, [700.0, 360.0]);
    types(&mut app, " glider");
    app.key(Key::Enter);
    app.advance(0.1);
    assert_eq!(app.core().app().plane_name(), "Long glider");
}

/// Request 93: "Rename" in the menu of a step renames the saved plane in
/// work with the dialog of its page; a plane not on the shelf has none.
#[test]
fn the_plane_in_work_is_renamed_from_the_menu() {
    let mut app = desktop(own_plane());
    app.click("app-menu").unwrap();
    assert!(!app.is_visible("menu-rename"), "not yet on the shelf");
    app.key(Key::Escape);
    save_named(&mut app, "menu-save");
    let id = app.core().app().saved_as().unwrap();

    menu(&mut app, "menu-rename");
    app.advance(0.1);
    assert!(app.is_visible("rename-plane-field"));
    assert!(app.control("rename-plane-confirm").unwrap().enabled, "a plane may keep its own name");
    types(&mut app, "Long glider");
    app.key(Key::Enter);
    app.advance(0.1);
    assert!(!app.is_visible("rename-plane-field"));
    assert_eq!(app.core().app().library().get(id).unwrap().plane.name.as_str(), "Long glider");
    assert_eq!((app.core().app().plane_name(), app.step()), ("Long glider".to_owned(), Some(Step::Fold)));
}

/// D86: "Save mine first" in the question before another plane opens
/// saves the plane in work, through the name dialog on its first save,
/// and then opens the plane chosen.
#[test]
fn save_mine_first_saves_the_plane_in_work_then_opens_the_other() {
    let mut app = desktop(own_plane());
    menu(&mut app, "menu-gallery");
    app.click("plane-classic_dart").unwrap();
    app.click("gallery-open").unwrap();
    app.advance(0.1);
    assert!(app.shows_text(&crate::ui::text::replace_plane(
        "Blank A4 sheet",
        "Classic dart",
        app.core().app().unsaved_changes()
    )));
    app.click("replace-plane-save").unwrap();
    app.advance(0.1);
    assert!(app.is_visible("save-plane-field"), "a first save asks for the name");
    types(&mut app, "Mine");
    app.key(Key::Enter);
    app.advance(0.1);
    assert_eq!(app.core().app().library().planes()[0].plane.name.as_str(), "Mine");
    assert_eq!(app.step(), Some(Step::Fold));
    assert_eq!(app.core().app().plane.program(), &Preset::ClassicDart.program(), "then the dart opened");
}

/// Request 91 and D87: "Quit Paperplane", natively only. Without unsaved
/// changes it quits at once; with them it says first what is kept, and
/// "Cancel" stays.
#[test]
fn quit_says_first_what_happens_to_unsaved_changes() {
    let mut browser = desktop(own_plane());
    browser.click("app-menu").unwrap();
    assert!(!browser.is_visible("menu-quit"), "a page cannot quit");

    for keeps in [true, false] {
        let mut app = with_storage(own_plane(), MemoryStore::default(), MemoryFiles::default(), keeps, DESKTOP);
        app.core_mut().offer_quit();
        menu(&mut app, "menu-quit");
        app.advance(0.1);
        let name = app.core().app().name();
        assert!(app.shows_text(&crate::ui::text::quit_question(&name, keeps)), "kept: {keeps}");
        app.click("quit-cancel").unwrap();
        assert!(!app.core().quits() && app.step() == Some(Step::Fold), "Cancel stays");
        menu(&mut app, "menu-quit");
        app.advance(0.1);
        app.key(Key::Enter);
        assert!(app.core().quits());
    }

    // Nothing unsaved: at once, also from the start screen.
    let mut app = desktop(App::start());
    app.core_mut().offer_quit();
    app.advance(0.1);
    app.click("gallery-quit").expect("the start screen offers Quit");
    assert!(!app.is_visible("quit-confirm"));
    assert!(app.core().quits());
}

/// The question before the dart replaces the plane in work, from the
/// gallery, and "Save mine first" in it.
fn save_mine_first(app: &mut Headless) {
    menu(app, "menu-gallery");
    app.click("plane-classic_dart").unwrap();
    app.click("gallery-open").unwrap();
    app.advance(0.1);
    app.click("replace-plane-save").expect("the question offers Save mine first");
    app.advance(0.1);
}

/// Finding 7 of the review R17: "Save mine first" opens the other plane
/// only once the plane in work is saved: not when the store refuses the
/// write, not after Cancel, not on a taken name. A plane saved before is
/// saved again without a question, and then the other opens.
#[test]
fn save_mine_first_opens_the_other_plane_only_once_mine_is_saved() {
    use crate::storage::text::NAME_TAKEN;

    let dart = Preset::ClassicDart.program();
    let mine = own_plane().plane.program().clone();

    let mut app = with_storage(own_plane(), MemoryStore::with_room(10), MemoryFiles::default(), false, DESKTOP);
    save_mine_first(&mut app);
    app.key(Key::Enter);
    app.advance(0.1);
    assert!(notice(&app).starts_with("Paperplane could not save"), "{}", notice(&app));
    assert_eq!(app.core().app().plane.program(), &mine, "the store refused: the plane in work stays");
    assert!(app.core().app().unsaved());

    let mut app = desktop(own_plane());
    save_mine_first(&mut app);
    app.click("save-plane-cancel").unwrap();
    app.advance(0.1);
    assert_eq!(app.core().app().plane.program(), &mine, "Cancel: the plane in work stays");
    assert!(shelf_names(&app).is_empty(), "and nothing is saved");

    let mut app = desktop(own_plane());
    let taken = PlaneFile { name: name("Taken"), program: dart.clone() };
    app.core_mut().app_mut().add_file(&taken.to_text(), "Taken.paperplane").unwrap();
    save_mine_first(&mut app);
    clear_field(&mut app);
    types(&mut app, "Taken");
    app.key(Key::Enter);
    app.advance(0.1);
    assert!(app.is_visible("save-plane-field") && app.shows_text(NAME_TAKEN), "a taken name is refused");
    assert_eq!(app.core().app().plane.program(), &mine, "and the plane in work stays");
    types(&mut app, " too");
    app.key(Key::Enter);
    app.advance(0.1);
    assert!(shelf_names(&app).contains(&"Taken too".to_owned()), "{:?}", shelf_names(&app));
    assert_eq!(app.core().app().plane.program(), &dart, "then the dart opened");

    let mut app = desktop(own_plane());
    save_named(&mut app, "menu-save");
    let id = app.core().app().saved_as().unwrap();
    change(&mut app);
    let changed = app.core().app().plane.program().clone();
    save_mine_first(&mut app);
    assert!(!app.is_visible("save-plane-field"), "a plane saved before asks for no name");
    assert_eq!(app.core().app().library().program(id), Some(&changed), "it is saved as it was changed");
    assert_eq!(app.core().app().plane.program(), &dart, "then the dart opened");
}

/// Finding 3 of the review R17: the shell asks one question at a time. A
/// file dropped while one is open does not open, and the player reads
/// why; the question stays, about the plane it asked about. Both orders:
/// a file dropped onto an open name dialog, and a file dropped onto the
/// question another dropped file opened.
#[test]
fn a_file_dropped_while_a_question_is_open_does_not_open() {
    let file = |title: &str| Picked {
        file_name: format!("{title}.paperplane"),
        text: Ok(PlaneFile { name: name(title), program: Preset::ClassicDart.program() }.to_text()),
    };
    let refused = |title: &str| crate::storage::text::not_while_open(&format!("{title}.paperplane"));

    let mut app = desktop(own_plane());
    let mine = app.core().app().plane.program().clone();
    menu(&mut app, "menu-save");
    app.advance(0.1);
    app.core_mut().open_file(file("Dropped dart"));
    app.advance(0.1);
    assert_eq!(notice(&app), refused("Dropped dart"));
    assert!(app.is_visible("save-plane-field"), "the name dialog stays");
    assert!(shelf_names(&app).is_empty(), "the file is not on the shelf");
    app.key(Key::Enter);
    app.advance(0.1);
    let id = app.core().app().saved_as().expect("the plane in work is saved");
    assert_eq!(shelf_names(&app), ["My plane"]);
    assert_eq!(app.core().app().library().program(id), Some(&mine), "under the name the dialog asked for");

    let mut app = desktop(own_plane());
    app.core_mut().open_file(file("First"));
    app.advance(0.1);
    assert!(app.is_visible("replace-plane-confirm"), "the first file asks before it replaces the plane");
    app.core_mut().open_file(file("Second"));
    app.advance(0.1);
    assert_eq!(notice(&app), refused("Second"));
    app.click("replace-plane-confirm").unwrap();
    app.advance(0.1);
    assert_eq!(app.core().app().plane_name(), "First", "the plane the question was about opened");
    assert_eq!(shelf_names(&app), ["First"], "the second file is not on the shelf");

    // Finding 6 of the review R19: the menu counts as well. A question
    // over it would leave its entries pressable for two frames.
    let mut app = desktop(own_plane());
    app.click("app-menu").unwrap();
    app.advance(0.1);
    app.core_mut().open_file(file("Third"));
    app.advance(0.1);
    assert_eq!(notice(&app), refused("Third"));
    assert!(!app.is_visible("replace-plane-confirm") && shelf_names(&app).is_empty(), "nothing opens over the menu");
}

/// Changes the plane in work less than `keeping::INTERVAL` after it was
/// written, so that the change is not written yet. Returns what is.
fn unwritten_change(app: &mut Headless) -> Option<String> {
    app.advance(0.1);
    let before = stored(app, StoreKey::Work);
    assert!(before.is_some(), "the plane in work was written at the start");
    change(app);
    assert_eq!(stored(app, StoreKey::Work), before, "the change waits to be written");
    before
}

/// Item 2 of the review R19: the window's close button quits as "Quit"
/// does once its question is answered. It keeps the plane in work first
/// and closes without a question; where the store refuses, it asks
/// `quit-unkept`, and a second close is that question's "Cancel".
#[test]
fn closing_the_window_keeps_first_and_asks_only_if_it_cannot() {
    let mut app = with_storage(own_plane(), MemoryStore::default(), MemoryFiles::default(), true, DESKTOP);
    let before = unwritten_change(&mut app);
    app.core_mut().close_window();
    assert!(app.core().quits(), "kept: the window closes without a question");
    assert_ne!(stored(&app, StoreKey::Work), before, "the change was kept before the close");

    let mut app = with_storage(own_plane(), MemoryStore::with_room(10), MemoryFiles::default(), true, DESKTOP);
    app.advance(0.1);
    app.core_mut().close_window();
    app.advance(0.1);
    assert!(!app.core().quits(), "the plane in work could not be kept");
    assert!(app.is_visible("quit-unkept-confirm"), "the close asks why it cannot keep it");
    app.core_mut().close_window();
    app.advance(0.1);
    assert!(!app.core().quits() && !app.is_visible("quit-unkept-confirm"), "a second close is Cancel");
    app.core_mut().close_window();
    app.advance(0.1);
    app.click("quit-unkept-confirm").unwrap();
    assert!(app.core().quits(), "Quit anyway quits");
}

/// The window closes while the message of D111 shows: as anywhere, it
/// keeps the plane in work and closes; where the store refuses, the
/// question `quit-unkept` shows over the message and is answered there.
#[test]
fn closing_the_window_behind_the_message_keeps_or_asks_over_it() {
    let small = [700.0, 360.0];
    let mut app = with_storage(own_plane(), MemoryStore::default(), MemoryFiles::default(), true, DESKTOP);
    let before = unwritten_change(&mut app);
    app.resize(small[0], small[1]);
    app.core_mut().close_window();
    assert!(app.core().quits(), "kept: the window closes without a question");
    assert_ne!(stored(&app, StoreKey::Work), before, "the change was kept before the close");

    let mut app = with_storage(own_plane(), MemoryStore::with_room(10), MemoryFiles::default(), true, DESKTOP);
    app.advance(0.1);
    app.resize(small[0], small[1]);
    app.core_mut().close_window();
    app.advance(0.1);
    assert!(app.core().too_small().is_some() && !app.core().quits());
    assert!(app.is_visible("quit-unkept-confirm"), "the question shows over the message");
    app.click("quit-unkept-cancel").unwrap();
    assert!(!app.core().quits());
    assert_eq!(app.core().controls().iter().count(), 0, "the message is alone again");
    app.core_mut().close_window();
    app.advance(0.1);
    app.click("quit-unkept-confirm").unwrap();
    assert!(app.core().quits(), "Quit anyway quits");
}

/// Finding 5 of the review R17: "Quit" keeps the plane in work first and
/// quits only once it is kept. Where the store refuses, the player reads
/// why, and only a second answer, "Quit anyway", quits; an Enter held
/// down through the first question does not give it.
#[test]
fn quit_keeps_the_plane_in_work_first_and_asks_again_if_it_cannot() {
    let quit = |app: &mut Headless| {
        menu(app, "menu-quit");
        app.advance(0.1);
        assert!(app.is_visible("quit-confirm"), "the plane in work has unsaved changes");
        app.key(Key::Enter);
        app.advance(0.1);
    };
    let mut app = with_storage(own_plane(), MemoryStore::default(), MemoryFiles::default(), true, DESKTOP);
    app.core_mut().offer_quit();
    let before = unwritten_change(&mut app);
    quit(&mut app);
    assert!(app.core().quits());
    assert_ne!(stored(&app, StoreKey::Work), before, "the change was kept before the quit");

    let mut app = with_storage(own_plane(), MemoryStore::with_room(10), MemoryFiles::default(), true, DESKTOP);
    app.core_mut().offer_quit();
    menu(&mut app, "menu-quit");
    app.advance(0.1);
    // Enter goes down and stays down: egui repeats it in later frames.
    let enter = |pressed| Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    app.send([enter(true)]);
    app.advance(0.1);
    assert!(app.is_visible("quit-unkept-confirm"), "the second question");
    app.send([enter(true)]);
    app.send([enter(false)]);
    app.advance(0.1);
    assert!(!app.core().quits(), "the changes could not be kept: no quit, also not by the held Enter");
    let name = app.core().app().name();
    let place = Place::Folder("/data/paperplane".to_owned());
    assert!(app.shows_text(&crate::storage::text::quit_unkept(&name, &StoreError::Full, &place)));
    app.click("quit-unkept-cancel").unwrap();
    app.advance(0.1);
    assert!(!app.core().quits() && !app.is_visible("quit-unkept-confirm"), "Cancel stays");

    quit(&mut app);
    app.click("quit-unkept-confirm").unwrap();
    assert!(app.core().quits(), "Quit anyway quits");
}

/// D127: natively "Save to a file" and "Open a file" go through the
/// system's file dialog. A scripted dialog answers here, in the frame after
/// the one that asked, as the system's does once the player closes it.
#[cfg(not(target_arch = "wasm32"))]
mod dialog {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::journal::event::{Answer, Entry, Event as Logged, ShelfAction};
    use crate::journal::feed::Opening;
    use crate::journal::replay::{Check, Played, Replay};
    use crate::journal::time::Wall;
    use crate::journal::{About, Journal, MemoryLog, MemorySink, Mode, Recorder};
    use crate::storage::dialog::{Asked, Closed, DialogFiles, NoDialog, ScriptedDialog};
    use crate::storage::folder::SharedFolder;

    /// A new empty folder for one test, under the system's temporary folder.
    fn fresh_folder(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("paperplane-dialog-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the temporary folder is writable");
        folder
    }

    /// A recorded session of the classic dart on the Fold step, whose plane
    /// files go through `dialog`, with the folder of plane files `shared`
    /// in `folder`, which does not exist yet.
    fn session(dialog: ScriptedDialog, folder: &Path) -> (Headless, MemoryLog) {
        let (sink, log) = MemorySink::new();
        let journal = Journal::new(sink, About::now(Mode::Full, "test".into(), Wall::UTC));
        let opening = Opening::classic_dart();
        let mut core = opening.core().expect("the program opens");
        let mut recorder = Recorder::new(journal);
        recorder.open(&opening, &core);
        let files = DialogFiles::new(Box::new(dialog), SharedFolder::at(folder.join("Paperplane")));
        let (store, files) = (Box::new(MemoryStore::default()), Box::new(files));
        recorder.attach_storage(&mut core, store, files, Place::Folder("/data".into()), 42, KeepWork::Never);
        (Headless::recorded(core, recorder, DESKTOP[0], DESKTOP[1]), log)
    }

    fn answered(entries: &[Entry], dialog: &str) -> Vec<Answer> {
        let answers = entries.iter().filter_map(|entry| match entry.event() {
            Logged::Answered { dialog: name, answer } if name == dialog => Some(*answer),
            _ => None,
        });
        answers.collect()
    }

    fn files_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> =
            fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into()).collect();
        names.sort();
        names
    }

    /// The save dialog proposes the plane's name with the file ending,
    /// starts in the documents folder while the folder of plane files does
    /// not exist, and the file is written where the player chose, with the
    /// plane's text; then "Cancel" writes nothing, and the log has both.
    #[test]
    fn the_save_dialog_writes_the_file_where_the_player_chose_and_cancel_writes_nothing() {
        let folder = fresh_folder("save");
        let chosen = folder.join("Sunday dart.paperplane");
        let dialog = ScriptedDialog::answering([Ok(Closed::Chose(chosen.clone())), Ok(Closed::Cancelled)]);
        let asked = std::rc::Rc::clone(&dialog.asked);
        let (mut app, log) = session(dialog, &folder);
        let text = app.core().app().file_of_plane().text;

        menu(&mut app, "menu-save-file");
        app.advance(0.1);
        assert_eq!(fs::read_to_string(&chosen).expect("the file is written"), text);
        let folder_name = folder.display().to_string();
        assert_eq!(notice(&app), format!("Wrote “Sunday dart.paperplane” to the folder {folder_name}."));
        let proposed = Asked::Save { file_name: "Classic dart.paperplane".into(), folder: folder.clone() };
        assert_eq!(asked.borrow().as_slice(), [proposed]);

        app.click("saving-notice-dismiss").unwrap();
        menu(&mut app, "menu-save-file");
        app.advance(0.1);
        assert_eq!(files_in(&folder), ["Sunday dart.paperplane"], "Cancel writes nothing");
        assert_eq!(notice(&app), "", "Cancel says nothing");

        let entries = log.entries();
        assert_eq!(answered(&entries, "save-file-dialog"), [Answer::Confirm, Answer::Cancel]);
        let _ = fs::remove_dir_all(&folder);
    }

    /// A file the system does not let the program write where the player
    /// chose is not written, and the player reads the storage layer's
    /// sentence about it, with the folder they chose.
    #[test]
    #[cfg(unix)]
    fn a_folder_the_program_may_not_write_to_says_so_with_that_folder() {
        use std::os::unix::fs::PermissionsExt;
        let folder = fresh_folder("forbidden");
        let locked = folder.join("locked");
        fs::create_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        let dialog = ScriptedDialog::answering([Ok(Closed::Chose(locked.join("Dart.paperplane")))]);
        let (mut app, _log) = session(dialog, &folder);
        menu(&mut app, "menu-save-file");
        app.advance(0.1);
        let locked_name = locked.display().to_string();
        let sentence = format!(
            "Paperplane could not save: it may not write to its folder {locked_name}. Check the folder's permissions."
        );
        assert_eq!(notice(&app), sentence);
        assert!(files_in(&locked).is_empty());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        let _ = fs::remove_dir_all(&folder);
    }

    /// The open dialog's file opens as a dropped one does; "Cancel" opens
    /// nothing and is logged.
    #[test]
    fn the_open_dialog_reads_the_file_the_player_chose() {
        let folder = fresh_folder("open");
        let glider = folder.join("Glider.paperplane");
        let dart = App::new(Origin::Preset(Preset::ClassicDart)).file_of_plane();
        fs::write(&glider, &dart.text).unwrap();
        let (mut app, log) =
            session(ScriptedDialog::answering([Ok(Closed::Cancelled), Ok(Closed::Chose(glider))]), &folder);
        menu(&mut app, "menu-gallery");

        app.click("gallery-open-file").unwrap();
        app.advance(0.1);
        assert!(saved_ids(&app).is_empty(), "Cancel opens nothing");
        app.click("gallery-open-file").unwrap();
        app.advance(0.1);
        assert_eq!(notice(&app), "Added “Classic dart” to My planes.");
        assert_eq!(app.step(), Some(Step::Fold), "the file opened");
        assert_eq!(saved_ids(&app).len(), 1);

        let entries = log.entries();
        assert_eq!(answered(&entries, "open-file-dialog"), [Answer::Cancel]);
        let opened = |entry: &Entry| matches!(entry.event(), Logged::Shelf { action: ShelfAction::OpenFile { name } } if name == "Glider.paperplane");
        assert!(entries.iter().any(opened), "the file picked is logged as opened");
        let _ = fs::remove_dir_all(&folder);
    }

    /// Where no dialog can be shown, the file goes into the folder of plane
    /// files as before, and "Open a file" lists that folder; the player
    /// reads that no dialog opened, and the sentence after the save stays.
    #[test]
    fn without_a_dialog_the_file_goes_into_the_folder_of_plane_files() {
        let folder = fresh_folder("none");
        let (mut app, _log) = session(ScriptedDialog::answering([Err(NoDialog), Err(NoDialog)]), &folder);
        menu(&mut app, "menu-save-file");
        let shared = folder.join("Paperplane");
        assert_eq!(files_in(&shared), ["Classic dart.paperplane"]);
        let wrote = format!(
            "Paperplane could not open a file dialog here, so it wrote “Classic dart.paperplane” to the folder {}.",
            shared.display()
        );
        assert_eq!(notice(&app), wrote);
        assert!(app.is_visible("saving-notice-action"), "Show the folder");
        app.advance(saving::CONFIRMATION_SECONDS + 1.0);
        assert!(app.is_visible("saving-notice"), "the player reads it until they dismiss it");
        app.click("saving-notice-dismiss").unwrap();

        menu(&mut app, "menu-gallery");
        app.click("gallery-open-file").unwrap();
        app.advance(0.1);
        let listed = format!("Paperplane could not open a file dialog here. Plane files in {}:", shared.display());
        assert!(app.shows_text(&listed));
        assert!(app.is_visible("open-file-0"));
        let _ = fs::remove_dir_all(&folder);
    }

    /// A name typed in the save dialog without the ending `.paperplane` gets
    /// it, as on Windows and macOS; where a file of that name with the
    /// ending exists, which the dialog did not ask about, the name stays as
    /// typed and that file stays as it was.
    #[test]
    fn a_name_typed_without_the_ending_gets_it_unless_that_file_exists() {
        let folder = fresh_folder("ending");
        fs::write(folder.join("Kept.paperplane"), "kept").unwrap();
        let script = [Ok(Closed::Chose(folder.join("Sunday"))), Ok(Closed::Chose(folder.join("Kept")))];
        let (mut app, _log) = session(ScriptedDialog::answering(script), &folder);
        let text = app.core().app().file_of_plane().text;
        menu(&mut app, "menu-save-file");
        app.advance(0.1);
        assert_eq!(fs::read_to_string(folder.join("Sunday.paperplane")).unwrap(), text);
        assert!(notice(&app).starts_with("Wrote “Sunday.paperplane”"), "{}", notice(&app));
        menu(&mut app, "menu-save-file");
        app.advance(0.1);
        assert_eq!(fs::read_to_string(folder.join("Kept")).unwrap(), text, "the name as typed");
        assert_eq!(fs::read_to_string(folder.join("Kept.paperplane")).unwrap(), "kept", "not asked about");
        assert_eq!(files_in(&folder), ["Kept", "Kept.paperplane", "Sunday.paperplane"]);
        let _ = fs::remove_dir_all(&folder);
    }

    /// A replay of a session that saved through the dialog and cancelled
    /// it plays the dialog's answers from the record: it asks no dialog,
    /// touches no file, and does what the session did.
    #[test]
    fn a_replay_of_a_save_through_the_dialog_opens_no_dialog() {
        let folder = fresh_folder("replay");
        let chosen = folder.join("Sunday dart.paperplane");
        let dialog = ScriptedDialog::answering([Ok(Closed::Chose(chosen.clone())), Ok(Closed::Cancelled)]);
        let asked = std::rc::Rc::clone(&dialog.asked);
        let (mut app, log) = session(dialog, &folder);
        menu(&mut app, "menu-save-file");
        app.advance(0.1);
        menu(&mut app, "menu-save-file");
        app.advance(0.1);
        app.journal().flush();
        assert_eq!(asked.borrow().len(), 2);
        fs::remove_file(&chosen).unwrap();

        let (mut check, journal) = Check::new(&log.entries(), &[]);
        let mut replay = Replay::recorded(log.feeds(), journal, check.format()).expect("the record has its opening");
        while let Some(mut played) = replay.step(&mut |_, recorded| recorded) {
            check.after(&replay, &played);
            if let Played::Frame { output, .. } = &mut played {
                output.ui.textures_delta.clear();
            }
        }
        assert_eq!(check.divergence(), None, "the replay does what the session did");
        assert!(replay.misses().is_empty(), "every answer is on record: {:?}", replay.misses());
        assert_eq!(asked.borrow().len(), 2, "the replay asked no dialog");
        assert!(files_in(&folder).is_empty(), "the replay wrote no file");
        let _ = fs::remove_dir_all(&folder);
    }
}
