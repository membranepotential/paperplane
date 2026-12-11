use paper_fold::Preset;

use super::*;
use crate::plane::tests::broken_program;
use crate::storage::format::PlaneName;
use crate::storage::{OpenError, PlaneId, Restored, SaveError, StoreError};

fn dart() -> App {
    App::new(Origin::Preset(Preset::ClassicDart))
}

#[test]
fn the_program_starts_in_the_gallery() {
    let app = App::start();
    assert!(matches!(app.stage(), Stage::Gallery { .. }));
    assert_eq!(app.step(), None);
}

#[test]
fn steps_follow_each_other_and_going_back_keeps_the_program() {
    let mut app = dart();
    assert_eq!(app.step(), Some(Step::Fold));
    app.go_to(Step::Shape).expect("shape is always open");
    assert_eq!(app.step(), Some(Step::Shape));
    app.go_to(Step::Throw).expect("the dart flies");
    assert_eq!(app.step(), Some(Step::Throw));
    let program = app.plane.program().clone();
    app.go_to(Step::Fold).expect("fold is always open");
    assert_eq!(app.plane.program(), &program);
}

#[test]
fn a_broken_plane_cannot_be_thrown() {
    let mut app = dart();
    app.plane.set_program(broken_program());
    assert!(app.go_to(Step::Throw).is_err());
    assert_eq!(app.step(), Some(Step::Fold), "the stage stays");
}

/// Choosing the open step must not build a new throw stage: that would
/// end a flight in progress.
#[test]
fn choosing_the_open_step_changes_nothing() {
    let mut app = dart();
    // A throw stage that a rebuild from the app's plane would not give.
    let sheet = Plane::new(Origin::BlankSheet).flight_ready().expect("a sheet can be thrown").clone();
    app.stage = Stage::Throw(ThrowStage::enter(sheet.clone(), &mut app.throw));
    app.go_to(Step::Throw).expect("already there");
    assert_eq!(app.thrown_plane(), Some(&sheet), "the open throw stage stays");
    app.go_to(Step::Shape).expect("shape is always open");
    app.go_to(Step::Throw).expect("the dart flies");
    assert_eq!(app.thrown_plane(), app.plane.flight_ready().ok(), "coming back enters it anew");
}

#[test]
fn a_plane_from_the_gallery_opens_in_the_fold_step_and_the_gallery_keeps_the_rest() {
    let mut app = dart();
    app.go_to(Step::Throw).expect("the dart flies");
    app.throw.speed = 9.0;
    app.open_gallery();
    assert_eq!(app.step(), None);
    assert_eq!(app.plane.source().unchanged_origin(), Some(Origin::Preset(Preset::ClassicDart)));
    app.open_plane(Origin::BlankSheet);
    assert_eq!(app.step(), Some(Step::Fold));
    assert_eq!(app.plane.source().unchanged_origin(), Some(Origin::BlankSheet));
    assert_eq!(app.throw.speed, 9.0, "throw settings outlive a change of plane");
}

#[test]
fn step_names_round_trip() {
    for step in Step::ALL {
        assert_eq!(Step::from_name(step.name()), Some(step));
    }
    assert_eq!(Step::from_name("fly"), None);
}

use crate::fold_stage::Progress;
use crate::storage::{Key, MemoryStore, Store};

/// The program with its last step taken away: a change of the player's.
fn shortened(app: &mut App) {
    let mut program = app.plane.program().clone();
    program.steps.pop();
    app.plane.set_program(program);
}

/// The same program with its first hinge opened 1° more.
fn reshaped(app: &mut App) {
    let mut program = app.plane.program().clone();
    let hinge = program.shape.hinges.first_mut().expect("the plane opens a fold");
    hinge.angle = paper_geom::Angle::from_degrees(hinge.angle.degrees() - 1.0);
    app.plane.set_program(program);
}

/// The program closed and started again on the same store: a new app
/// whose store holds every text of the old one's.
fn restart(app: &App) -> App {
    let old = app.library().store();
    let mut store = MemoryStore::default();
    let keys = old.planes().unwrap().into_iter().map(Key::Plane).chain([Key::Work, Key::SetAside]);
    for key in keys {
        if let Some(text) = old.read(key).unwrap() {
            store.write(key, &text).unwrap();
        }
    }
    let mut fresh = App::start();
    let problems = fresh.open_store(Library::new(Box::new(store), 99), KeepWork::Restore);
    assert_eq!(problems, []);
    fresh
}

/// The first "Save" of the plane in work: it asks for a name, and the
/// player takes the one the dialog suggests (D87).
fn save_first(app: &mut App) -> Result<PlaneName, StoreError> {
    assert!(app.save_again().is_none(), "the first save asks for a name");
    add_suggested(app)
}

/// "Save" of a plane on the shelf, which asks for no name.
fn save(app: &mut App) -> Result<PlaneName, SaveError> {
    app.save_again().expect("the plane is on the shelf")
}

/// The plane in work onto the shelf as a new plane, under the name the
/// dialog suggests: the first "Save", or "Save as a copy".
fn add_suggested(app: &mut App) -> Result<PlaneName, StoreError> {
    let name = app.new_plane_name();
    app.add_to_shelf(name.clone())?;
    Ok(name)
}

/// `app` on a store of its own, its plane in work kept from now on.
fn kept(mut app: App, store: MemoryStore) -> App {
    assert_eq!(app.open_store(Library::new(Box::new(store), 1), KeepWork::Restore), []);
    app
}

#[test]
fn a_blank_sheet_is_saved_once_and_then_replaces_itself() {
    let mut app = App::new(Origin::BlankSheet);
    assert_eq!(app.save_offer(), SaveOffer { save: Offer::On, copy: Offer::Hidden });
    app.plane.set_program(Origin::Preset(Preset::ClassicDart).program());
    assert!(app.unsaved());
    assert_eq!(save_first(&mut app).unwrap().as_str(), "My plane");
    assert!(!app.unsaved());
    assert_eq!(app.plane_name(), "My plane");
    assert_eq!(app.save_offer(), SaveOffer { save: Offer::Off, copy: Offer::On }, "nothing to save");

    shortened(&mut app);
    assert_eq!(app.plane_name(), "My plane, changed");
    save(&mut app).unwrap();
    assert_eq!(app.library().planes().len(), 1, "saved twice, one plane");
    assert_eq!(app.library().planes()[0].plane.program, *app.plane.program());

    // Undoing every change since the save is no change.
    let saved = app.plane.program().clone();
    reshaped(&mut app);
    assert!(app.unsaved());
    app.plane.set_program(saved);
    assert!(!app.unsaved());
}

#[test]
fn a_preset_is_never_overwritten() {
    let mut app = dart();
    assert_eq!(app.save_offer(), SaveOffer { save: Offer::Hidden, copy: Offer::On });
    reshaped(&mut app);
    let name = save_first(&mut app).unwrap();
    assert_eq!(name.as_str(), "Classic dart (copy)");
    assert_eq!(app.belongs(), Belongs::Shelf(app.saved_as().unwrap()));
    assert_ne!(app.library().planes()[0].plane.program, Preset::ClassicDart.program());
    // From now on "Save" replaces the copy, never the preset.
    reshaped(&mut app);
    save(&mut app).unwrap();
    assert_eq!(app.library().planes().len(), 1);
    assert_eq!(app.plane_name(), "Classic dart (copy)");
    // Another copy of the preset gets a name of its own.
    app.open_plane(Origin::Preset(Preset::ClassicDart));
    assert_eq!(app.new_plane_name().as_str(), "Classic dart (copy 2)");
}

#[test]
fn save_as_a_copy_gives_two_planes_and_leaves_the_first_as_stored() {
    let mut app = App::new(Origin::BlankSheet);
    app.plane.set_program(Origin::Preset(Preset::TheBasic).program());
    save_first(&mut app).unwrap();
    let first = app.saved_as().unwrap();
    let stored = app.plane.program().clone();
    shortened(&mut app);
    assert_eq!(add_suggested(&mut app).unwrap().as_str(), "My plane (copy)");
    assert_ne!(app.saved_as(), Some(first), "the copy is the plane in work");
    assert!(!app.unsaved());
    assert_eq!(app.library().planes().len(), 2);
    assert_eq!(app.library().program(first), Some(&stored));
}

#[test]
fn a_saved_plane_opens_renames_duplicates_and_deletes() {
    let mut app = App::new(Origin::BlankSheet);
    app.plane.set_program(Origin::Preset(Preset::Suzanne).program());
    save_first(&mut app).unwrap();
    let id = app.saved_as().unwrap();
    app.open_plane(Origin::BlankSheet);
    assert_eq!(app.saved_as(), None);

    assert!(app.open_saved(id));
    assert_eq!((app.step(), app.saved_as()), (Some(Step::Fold), Some(id)));
    assert_eq!(app.plane.program(), &Preset::Suzanne.program());
    assert_eq!(app.plane.source().unchanged_origin(), None, "a saved plane is no gallery entry");
    assert!(!app.unsaved());

    app.rename(id, PlaneName::new("Long glider").unwrap()).unwrap();
    assert_eq!(app.plane_name(), "Long glider", "the top bar follows the shelf");

    let (copy, name) = app.duplicate(id).unwrap();
    assert_eq!(name.as_str(), "Long glider (copy)");
    assert_eq!(app.library().program(copy), app.library().program(id));

    app.delete(id).unwrap();
    assert!(app.unsaved(), "the plane in work is no longer stored");
    assert_eq!(app.plane_name(), "Long glider, changed");
    save(&mut app).unwrap();
    assert_eq!(app.saved_as(), Some(id), "Save puts it back under its id");
    assert_eq!(app.library().planes().len(), 2);
    assert!(!app.open_saved(PlaneId::from_hex("0000000000000001").unwrap()), "no such plane");
    assert_eq!(app.saved_as(), Some(id), "and nothing changed");
}

#[test]
fn a_plane_written_to_a_file_opens_in_a_fresh_store_as_the_same_plane() {
    let mut app = dart();
    reshaped(&mut app);
    let file = app.file_of_plane();
    assert_eq!(file.file_name, "Classic dart.paperplane");
    let mut other = App::start();
    let (id, name) = other.add_file(&file.text, &file.file_name).unwrap();
    assert_eq!(name.as_str(), "Classic dart");
    assert!(other.open_saved(id));
    assert_eq!(other.plane.program(), app.plane.program());
    assert_eq!(other.step(), Some(Step::Fold));
    assert!(!other.unsaved(), "an opened file is on the shelf");
    assert_eq!(other.library().planes().len(), 1);

    let refused = other.add_file("(format: 3, name: \"x\")", "new.paperplane");
    assert_eq!(refused, Err(OpenError::Read(crate::storage::ReadError::Newer { format: 3 })));
    assert_eq!(other.library().planes().len(), 1, "a refused file changes nothing");
    assert_eq!(other.plane.program(), app.plane.program());
}

#[test]
fn the_plane_in_work_comes_back_after_a_restart_as_it_was() {
    let mut app = kept(App::new(Origin::Preset(Preset::NakamuraLock)), MemoryStore::default());
    shortened(&mut app);
    app.go_to(Step::Shape).unwrap();
    app.fold.progress = Progress::After(2);
    assert!(app.keep(0.0).failure.is_none());

    let mut again = restart(&app);
    assert_eq!(again.plane.program(), app.plane.program());
    assert_eq!(again.step(), Some(Step::Shape));
    assert_eq!(again.fold.progress, Progress::After(2));
    assert_eq!(again.plane_name(), app.plane_name(), "Nakamura lock, changed");
    assert!(again.unsaved());
    assert_eq!(again.keep(10.0), Kept::default(), "what was restored needs no write");

    // A saved plane comes back as that saved plane, here in the Throw
    // step: the whole lock flies.
    again.plane.set_program(Preset::NakamuraLock.program());
    save_first(&mut again).unwrap();
    let id = again.saved_as();
    again.go_to(Step::Throw).unwrap();
    again.keep_now();
    let third = restart(&again);
    assert_eq!((third.saved_as(), third.step(), third.unsaved()), (id, Some(Step::Throw), false));
}

#[test]
fn a_plane_that_no_longer_flies_comes_back_in_the_shape_step() {
    let mut app = dart();
    app.go_to(Step::Throw).unwrap();
    let mut work = app.work();
    work.program = crate::plane::tests::broken_program();
    let mut store = MemoryStore::default();
    store.write(Key::Work, &work.to_text()).unwrap();
    let mut again = App::start();
    assert_eq!(again.open_store(Library::new(Box::new(store), 1), KeepWork::Restore), []);
    assert_eq!(again.step(), Some(Step::Shape));
    assert!(again.plane.fold_failure().is_some(), "the plane says which step fails");
}

#[test]
fn a_change_is_kept_once_an_interval_and_a_failure_told_once() {
    let mut app = kept(dart(), MemoryStore::default());
    assert_eq!(app.keep(0.0), Kept::default(), "the first write");
    reshaped(&mut app);
    let waiting = app.keep(0.5);
    assert!(waiting.wake_after.is_some_and(|after| after > 0.0), "{waiting:?}");
    assert_eq!(app.keep(2.0), Kept::default(), "written");
    assert_eq!(app.library.read_work().unwrap(), Restored::Work(Box::new(app.work())));

    // A store with no room for a write.
    let mut app = kept(dart(), MemoryStore::with_room(100));
    reshaped(&mut app);
    let failed = app.keep(5.0);
    assert_eq!(failed.failure, Some(StoreError::Full));
    reshaped(&mut app);
    assert_eq!(app.keep(5.0).failure, None, "told once");
    assert_eq!(save_first(&mut app), Err(StoreError::Full));
    assert_eq!((app.saved_as(), app.library().planes().len()), (None, 0), "a failed save changes nothing");
}

/// Review 2, finding 6: a failed write of the plane in work is tried
/// again after the interval, also once the player was told of the
/// failure, so that it is written soon after the store recovers and not
/// only at the next input. The player is told once.
#[test]
fn a_failed_write_of_the_plane_in_work_is_tried_again_each_interval() {
    use crate::storage::keeping::INTERVAL;
    use crate::storage::store::SharedStore;

    let shared = SharedStore::of(MemoryStore::with_room(100));
    let mut app = dart();
    assert_eq!(app.open_store(Library::new(Box::new(shared.clone()), 1), KeepWork::Restore), []);
    reshaped(&mut app);
    assert_eq!(app.keep(0.0), Kept { wake_after: Some(INTERVAL), failure: Some(StoreError::Full) });
    assert_eq!(app.keep(INTERVAL), Kept { wake_after: Some(INTERVAL), failure: None }, "tried again, told once");
    shared.replace(MemoryStore::default());
    assert_eq!(app.keep(INTERVAL), Kept::default(), "written once the store has room");
    assert_eq!(app.library.read_work().unwrap(), Restored::Work(Box::new(app.work())));
}

#[test]
fn a_full_store_refuses_a_save_and_keeps_what_it_held() {
    let mut app = kept(App::new(Origin::BlankSheet), MemoryStore::with_room(30_000));
    app.plane.set_program(Origin::Preset(Preset::TheBasic).program());
    save_first(&mut app).unwrap();
    let mut copies = 0;
    let error = loop {
        match add_suggested(&mut app) {
            Ok(_) => copies += 1,
            Err(error) => break error,
        }
    };
    assert_eq!(error, StoreError::Full);
    assert!(copies > 0);
    assert_eq!(app.library().planes().len(), copies + 1, "every plane saved before is there");
}
