//! References of saving (docs/interface/saving.md) on a desktop and a
//! small phone (320 by 568 points): the shelf "My planes", a saved plane's
//! page, the plane's menu, the name dialogs of saving and renaming (D87),
//! the questions before another plane opens and before quitting, the notice
//! strip, and a long plane name in the top bar. Each reference in `tests/snapshots/` is
//! compared as `tests/snapshots.rs` describes.

use paper_app::core::{Core, Storage};
use paper_app::golden;
use paper_app::headless::Headless;
use paper_app::plane::Origin;
use paper_app::state::{App, KeepWork};
use paper_app::storage::text::Place;
use paper_app::storage::{
    Answered, Files, Given, Library, Listed, MemoryFiles, MemoryStore, OpenError, Outgoing, PlaneFile, PlaneName,
    StoreError,
};
use paper_fold::Preset;

const FOLDER: &str = "tests/snapshots";

/// The program with `app` and three saved planes on memory storage.
fn with_shelf(app: App, width: f32, height: f32) -> Headless {
    with_shelf_and(app, Box::new(MemoryFiles::default()), width, height)
}

/// The same, with plane files through `files`.
fn with_shelf_and(app: App, files: Box<dyn Files>, width: f32, height: f32) -> Headless {
    let mut library = Library::new(Box::new(MemoryStore::default()), 11);
    for (name, preset) in
        [("Long glider", Preset::Suzanne), ("Hangar dart", Preset::ClassicDart), ("Sunday", Preset::TheBasic)]
    {
        library.add(PlaneFile { name: PlaneName::new(name).unwrap(), program: preset.program() }).unwrap();
    }
    let mut core = Core::new(app);
    core.attach_storage(
        Storage { library, files, place: Place::Folder("/home/ada/Documents/Paperplane".into()) },
        KeepWork::Never,
    );
    let app = Headless::with_core(core, width, height);
    if width < 400.0 { app.scale(2.0).touch(true) } else { app }
}

fn desktop(app: App) -> Headless {
    with_shelf(app, 1280.0, 800.0)
}

fn phone(app: App) -> Headless {
    with_shelf(app, 390.0, 844.0)
}

fn dart() -> App {
    App::new(Origin::Preset(Preset::ClassicDart))
}

/// Presses the control `name`, scrolled into the window first.
fn press(app: &mut Headless, name: &str) {
    for _ in 0..20 {
        if app.control(name).is_some() {
            break;
        }
        // Low in the page, away from the large picture, where the wheel zooms.
        let content = app.core().layout().expect("a frame ran").content;
        app.scroll(egui::pos2(content.center().x, content.bottom() - 30.0), -150.0);
    }
    if app.control(name).is_none() {
        panic!("{name} does not show");
    }
    if app.pixels_per_point() > 1.0 { app.tap(name) } else { app.click(name) }.expect(name);
    app.advance(0.2);
}

fn first_saved(app: &Headless) -> String {
    let id = app.core().app().library().planes()[0].id;
    format!("saved-{id}")
}

#[test]
fn the_shelf_on_a_desktop_and_a_phone() {
    golden::check(FOLDER, "shelf-desktop", &mut desktop(App::start()));
    let mut app = phone(App::start());
    let card = first_saved(&app);
    golden::check(FOLDER, "shelf-phone", &mut app);
    press(&mut app, &card);
    golden::check(FOLDER, "saved-plane-phone", &mut app);
}

#[test]
fn a_saved_planes_page_and_its_rename_dialog() {
    let mut app = desktop(App::start());
    let card = first_saved(&app);
    press(&mut app, &card);
    golden::check(FOLDER, "saved-plane-desktop", &mut app);
    press(&mut app, "gallery-rename");
    golden::check(FOLDER, "rename-desktop", &mut app);

    let mut app = phone(App::start());
    let card = first_saved(&app);
    press(&mut app, &card);
    press(&mut app, "gallery-rename");
    golden::check(FOLDER, "rename-phone", &mut app);
}

#[test]
fn the_plane_menu_and_the_notice_after_saving_to_a_file() {
    let mut app = desktop(dart());
    press(&mut app, "app-menu");
    golden::check(FOLDER, "menu-saving-desktop", &mut app);
    press(&mut app, "menu-save-file");
    golden::check(FOLDER, "saving-notice-desktop", &mut app);

    let mut app = phone(dart());
    app.core_mut().set_sheet_open(true);
    app.advance(0.5);
    press(&mut app, "app-menu");
    golden::check(FOLDER, "menu-saving-phone-sheet", &mut app);
    press(&mut app, "menu-save-copy");
    golden::check(FOLDER, "copy-phone", &mut app);
    press(&mut app, "copy-plane-confirm");
    golden::check(FOLDER, "saving-notice-phone", &mut app);
}

/// Plane files through a save dialog (D127) in which the player chose
/// "Sunday dart.paperplane" in the folder `/home/ada/Planes`.
#[derive(Debug, Default)]
struct SavedThroughDialog {
    asked: bool,
}

impl Files for SavedThroughDialog {
    fn give(&mut self, _file: &Outgoing) -> Result<Given, StoreError> {
        self.asked = true;
        Ok(Given::Asked)
    }

    fn offer(&mut self) -> Result<paper_app::storage::Offered, StoreError> {
        Err(StoreError::Unavailable)
    }

    fn read(&self, _file: &Listed) -> Result<String, OpenError> {
        Err(OpenError::Store(StoreError::Unavailable))
    }

    fn take_answered(&mut self) -> Vec<Answered> {
        let written = Answered::Written { file: "Sunday dart.paperplane".into(), folder: "/home/ada/Planes".into() };
        if std::mem::take(&mut self.asked) { vec![written] } else { Vec::new() }
    }

    fn show_folder(&self) -> Result<(), StoreError> {
        Err(StoreError::Unavailable)
    }

    fn place(&self) -> Place {
        Place::Folder("/home/ada/Documents/Paperplane".into())
    }
}

/// D127: the notice after a save through the system's dialog names the
/// file and the folder the player chose, with no "Show the folder".
#[test]
fn the_notice_after_saving_to_a_file_through_the_dialog() {
    let mut app = with_shelf_and(dart(), Box::new(SavedThroughDialog::default()), 1280.0, 800.0);
    press(&mut app, "app-menu");
    press(&mut app, "menu-save-file");
    golden::check(FOLDER, "saving-notice-dialog-desktop", &mut app);

    let mut app = with_shelf_and(dart(), Box::new(SavedThroughDialog::default()), 390.0, 844.0);
    app.core_mut().set_sheet_open(true);
    app.advance(0.5);
    press(&mut app, "app-menu");
    press(&mut app, "menu-save-file");
    golden::check(FOLDER, "saving-notice-dialog-phone", &mut app);
}

/// D87: the first save asks for a name, filled in and selected; a name a
/// saved plane has is refused in the line kept under the field.
#[test]
fn the_name_dialog_of_the_first_save_and_a_taken_name() {
    let mut own = App::new(Origin::BlankSheet);
    own.plane.set_program(Preset::TheBasic.program());
    let mut app = desktop(own);
    press(&mut app, "app-menu");
    press(&mut app, "menu-save");
    golden::check(FOLDER, "save-desktop", &mut app);
    app.send([egui::Event::Text("Sunday".to_owned())]);
    app.advance(0.2);
    golden::check(FOLDER, "name-taken-desktop", &mut app);
}

/// D86 and D87: the question before another plane replaces unsaved
/// changes, and the one before quitting with them.
#[test]
fn the_questions_before_unsaved_changes_are_lost() {
    let mut own = App::new(Origin::BlankSheet);
    own.plane.set_program(Preset::TheBasic.program());
    let mut app = desktop(own);
    app.core_mut().offer_quit();
    press(&mut app, "app-menu");
    press(&mut app, "menu-quit");
    golden::check(FOLDER, "quit-desktop", &mut app);
    press(&mut app, "quit-cancel");
    press(&mut app, "app-menu");
    press(&mut app, "menu-gallery");
    press(&mut app, "plane-classic_dart");
    press(&mut app, "gallery-open");
    golden::check(FOLDER, "replace-desktop", &mut app);
}

/// A name of 60 characters, the most a plane's name has, cut with an
/// ellipsis between the steps and the window's edge.
#[test]
fn a_long_plane_name_in_the_top_bar() {
    let name = "A plane with a name as long as the program allows, sixty cha";
    for (width, reference) in [(720.0, "long-name-720"), (1280.0, "long-name-desktop")] {
        let mut app = with_shelf(dart(), width, 800.0);
        let id = app.core().app().library().planes()[0].id;
        assert!(app.core_mut().app_mut().open_saved(id));
        app.core_mut().app_mut().rename(id, PlaneName::new(name).unwrap()).unwrap();
        app.advance(0.2);
        golden::check(FOLDER, reference, &mut app);
    }
}
