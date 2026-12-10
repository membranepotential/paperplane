//! One suite of checks for every [`Store`]: the memory store in unit tests,
//! the folder store in `tests/storage.rs`, and `localStorage` in the
//! browser, where `web-tests/tests/saving.spec.ts` runs it through
//! `storage::browser::store_suite`. So the three behave alike by the same
//! test, not by three tests that could drift apart.
//!
//! The suite is part of the program, not only of its tests, because the
//! browser runs it in the program's own WebAssembly.

use paper_fold::Preset;

use super::format::{PlaneFile, PlaneName, ReadError};
use super::library::{FetchError, Library, OpenError, Restored, SaveError};
use super::store::{Key, Store};
use super::work::{Started, Work};
use crate::fold_stage::Progress;
use crate::plane::Origin;
use crate::state::Step;

/// Runs every check on stores that `fresh` makes. Each call makes a new,
/// empty store and gives two handles on it, as two windows of the program
/// have. Returns the first check that fails, in words.
pub fn run(fresh: &mut dyn FnMut() -> [Box<dyn Store>; 2]) -> Result<(), String> {
    let mut one = || {
        let [store, _] = fresh();
        store
    };
    keys(one())?;
    shelf(one())?;
    work(one(), one())?;
    files(one(), one())?;
    two_programs(fresh())?;
    Ok(())
}

fn saved(error: SaveError) -> String {
    format!("the save failed: {error}")
}

fn fetched(error: FetchError) -> String {
    format!("the stored plane was not there to work from: {error}")
}

fn check(holds: bool, what: &str) -> Result<(), String> {
    if holds { Ok(()) } else { Err(what.to_owned()) }
}

fn name(text: &str) -> PlaneName {
    PlaneName::new(text).expect("a name the suite chose")
}

fn plane(text: &str, preset: Preset) -> PlaneFile {
    PlaneFile { name: name(text), program: preset.program() }
}

/// The store itself: texts under keys, a missing key, removing.
fn keys(mut store: Box<dyn Store>) -> Result<(), String> {
    let fail = |error| format!("the store failed: {error}");
    check(store.planes().map_err(fail)?.is_empty(), "a new store holds no planes")?;
    check(store.read(Key::Work).map_err(fail)?.is_none(), "a new store holds no plane in work")?;
    store.write(Key::Work, "first").map_err(fail)?;
    store.write(Key::Work, "second, longer than the first").map_err(fail)?;
    check(
        store.read(Key::Work).map_err(fail)?.as_deref() == Some("second, longer than the first"),
        "a write replaces",
    )?;
    store.write(Key::SetAside, "aside").map_err(fail)?;
    check(store.planes().map_err(fail)?.is_empty(), "the plane in work and the record set aside are no planes")?;
    store.remove(Key::Work).map_err(fail)?;
    store.remove(Key::Work).map_err(fail)?;
    check(store.read(Key::Work).map_err(fail)?.is_none(), "a removed key is gone, and removing it twice is no error")?;
    check(store.read(Key::SetAside).map_err(fail)?.as_deref() == Some("aside"), "other keys stay")?;
    let text = "“Ünïcode” ✈ and\nlines";
    store.write(Key::SetAside, text).map_err(fail)?;
    check(store.read(Key::SetAside).map_err(fail)?.as_deref() == Some(text), "any text reads back as it was")
}

/// The shelf: save, list, replace, rename, duplicate, delete, each read back.
fn shelf(store: Box<dyn Store>) -> Result<(), String> {
    let fail = |error| format!("the store failed: {error}");
    let mut library = Library::new(store, 17);
    let glider = library.add(plane("long glider", Preset::TheBasic)).map_err(fail)?;
    let dart = library.add(plane("Dart", Preset::ClassicDart)).map_err(fail)?;
    check(glider != dart, "two planes have two ids")?;
    let names =
        |library: &Library| library.planes().iter().map(|saved| saved.plane.name.to_string()).collect::<Vec<_>>();
    check(names(&library) == ["Dart", "long glider"], "the shelf is ordered by name, whatever the case")?;
    let listed = library.planes().to_vec();
    library.reload().map_err(fail)?;
    check(library.planes() == listed, "the shelf reads back from the store as it was written")?;

    // "Save" on a saved plane replaces it under the same id.
    let mut changed = Preset::TheBasic.program();
    changed.steps.pop();
    let kept = library.save(glider, &name("another name"), &changed).map_err(saved)?;
    check(kept.as_str() == "long glider", "a save keeps the stored name")?;
    library.reload().map_err(fail)?;
    check(library.planes().len() == 2, "saving a saved plane again leaves one plane")?;
    check(library.program(glider) == Some(&changed), "the stored program is the new one")?;

    library.rename(glider, name("Glider")).map_err(fetched)?;
    library.reload().map_err(fail)?;
    let renamed = library.get(glider).ok_or("a renamed plane keeps its id")?;
    check(renamed.plane.name.as_str() == "Glider" && renamed.plane.program == changed, "a rename keeps the program")?;

    let copy = library.duplicate(dart).map_err(fetched)?;
    library.reload().map_err(fail)?;
    check(names(&library) == ["Dart", "Dart (copy)", "Glider"], "a duplicate is named as a copy")?;
    check(library.program(copy) == library.program(dart), "a duplicate has the same program")?;

    library.delete(dart).map_err(fail)?;
    library.reload().map_err(fail)?;
    check(names(&library) == ["Dart (copy)", "Glider"], "a deleted plane is gone")?;
    check(library.get(dart).is_none(), "and so is its id")?;
    library.delete(dart).map_err(fail)?;
    check(library.planes().len() == 2, "deleting a plane twice is no error")
}

/// The plane in work: kept, read back, and a record that does not read set
/// aside before anything overwrites it.
fn work(store: Box<dyn Store>, mut store_with_newer: Box<dyn Store>) -> Result<(), String> {
    let fail = |error| format!("the store failed: {error}");
    let mut library = Library::new(store, 5);
    check(library.read_work() == Ok(Restored::Nothing), "a new store has no plane in work")?;
    let kept = Work {
        started: Started::Gallery(Origin::Preset(Preset::Suzanne)),
        program: Preset::Suzanne.program(),
        screen: Some(Step::Shape),
        shown: Progress::After(3),
    };
    library.keep(&kept).map_err(fail)?;
    check(
        library.read_work() == Ok(Restored::Work(Box::new(kept.clone()))),
        "the plane in work reads back as it was kept",
    )?;

    // A record of a newer program, in a store of its own: the library
    // writes no record but its own.
    let newer = kept.to_text().replace("format: 1", "format: 9");
    store_with_newer.write(Key::Work, &newer).map_err(fail)?;
    let mut library = Library::new(store_with_newer, 6);
    check(
        library.read_work() == Ok(Restored::SetAside(ReadError::Newer { format: 9 })),
        "a record of a newer program is refused",
    )?;
    check(library.store().read(Key::SetAside).map_err(fail)?.as_deref() == Some(newer.as_str()), "and set aside")?;
    check(library.read_work() == Ok(Restored::Nothing), "and nothing else reads it as the plane in work")
}

/// A plane written to a file opens in another store as the same plane.
fn files(first: Box<dyn Store>, second: Box<dyn Store>) -> Result<(), String> {
    let fail = |error| format!("the store failed: {error}");
    let mut here = Library::new(first, 1);
    let mut there = Library::new(second, 2);
    let id = here.add(plane("Champ: the best?", Preset::TheChamp)).map_err(fail)?;
    let file = here.file_of(id).map_err(fetched)?;
    check(file.file_name == "Champ- the best-.paperplane", "the file name has no character a system forbids")?;
    let opened = there.open_file(&file.text, &file.file_name).map_err(|error| error.to_string())?;
    there.reload().map_err(fail)?;
    check(there.get(opened).map(|saved| &saved.plane) == here.get(id).map(|saved| &saved.plane), "the same plane")?;
    let again = there.open_file(&file.text, &file.file_name).map_err(|error| error.to_string())?;
    check(again != opened && there.planes().len() == 2, "a file opened twice gives two planes")?;
    check(
        there.open_file("no plane", "notes.txt") == Err(OpenError::Read(ReadError::NotAPlane)),
        "a text that is no plane is refused",
    )?;
    check(there.planes().len() == 2, "and changes nothing")
}

/// Two programs on one store, as two windows or two tabs (D52, "Two
/// programs on one store"). Each sees what the other stored once it reads
/// the shelf; a rename, a save and a copy work from the plane as stored,
/// so none of them undoes what the other program stored before; a new
/// plane never takes an id that is stored or that the program holds; the
/// record of the plane in work is the one written last. Both draw the same
/// ids, as tabs of a browser without good randomness would.
fn two_programs([first, second]: [Box<dyn Store>; 2]) -> Result<(), String> {
    let fail = |error| format!("the store failed: {error}");
    let mut a = Library::new(first, 21);
    let mut b = Library::new(second, 21);
    let glider = a.add(plane("Glider", Preset::TheBasic)).map_err(fail)?;
    b.reload().map_err(fail)?;
    check(b.get(glider).is_some(), "a plane one program saved is on the other's shelf after it reads it")?;

    let mut changed = Preset::TheBasic.program();
    changed.steps.pop();
    a.save(glider, &name("Glider"), &changed).map_err(saved)?;
    let file = b.file_of(glider).map_err(fetched)?;
    check(
        PlaneFile::read(&file.text, "").map(|plane| plane.program) == Ok(changed.clone()),
        "a plane written to a file is the plane as stored, also after the other program saved it",
    )?;
    b.rename(glider, name("Long glider")).map_err(fetched)?;
    a.reload().map_err(fail)?;
    let stored = a.get(glider).ok_or("the plane is stored")?;
    check(stored.plane.program == changed, "a rename keeps the program the other program saved")?;
    check(stored.plane.name.as_str() == "Long glider", "and gives the name")?;
    let kept = a.save(glider, &name("Glider"), &Preset::TheBasic.program()).map_err(saved)?;
    check(kept.as_str() == "Long glider", "a save keeps the name the other program gave")?;

    let copy = b.duplicate(glider).map_err(fetched)?;
    check(copy != glider, "a copy never takes an id that is stored, also with the same ids drawn")?;
    check(b.program(copy) == Some(&Preset::TheBasic.program()), "a copy has the program as stored")?;

    a.delete(glider).map_err(fail)?;
    check(
        b.rename(glider, name("Glider")) == Err(FetchError::Gone),
        "a plane the other program deleted is not renamed",
    )?;
    check(b.duplicate(glider) == Err(FetchError::Gone), "nor copied")?;
    check(b.file_of(glider) == Err(FetchError::Gone), "nor written to a file")?;
    let back = b.save(glider, &name("Long glider"), &changed).map_err(saved)?;
    check(back.as_str() == "Long glider", "a save of a plane the other program deleted puts it back")?;
    let fresh = a.add(plane("Dart", Preset::ClassicDart)).map_err(fail)?;
    check(fresh != glider && fresh != copy, "a new plane never takes the id of a plane the program has seen")?;
    a.reload().map_err(fail)?;
    check(a.planes().len() == 3, "the shelf has the three planes")?;

    let work = |preset: Preset| Work {
        started: Started::Gallery(Origin::Preset(preset)),
        program: preset.program(),
        screen: Some(Step::Fold),
        shown: Progress::Finished,
    };
    a.keep(&work(Preset::Suzanne)).map_err(fail)?;
    b.keep(&work(Preset::TheChamp)).map_err(fail)?;
    check(a.read_work() == Ok(Restored::Work(Box::new(work(Preset::TheChamp)))), "the record is the one written last")
}

#[cfg(test)]
mod tests {
    use super::super::store::{MemoryStore, SharedStore};
    use super::*;

    #[test]
    fn the_memory_store_passes_the_suite() {
        run(&mut || {
            let store = SharedStore::of(MemoryStore::default());
            [Box::new(store.clone()), Box::new(store)]
        })
        .unwrap();
    }
}
