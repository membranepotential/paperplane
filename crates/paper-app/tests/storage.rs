//! The store in a folder, on this machine's file system: the suite every
//! store passes, a crash between writing and renaming, a folder it may not
//! write to, the folder of files to share, and the program closed and
//! started again on the same folder. Every test works in a
//! folder of its own under Cargo's temporary folder for tests, never in the
//! player's data or home folder.

#![cfg(not(target_arch = "wasm32"))]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use paper_app::core::{Core, Storage};
use paper_app::headless::Headless;
use paper_app::state::{App, KeepWork, Step};
use paper_app::storage::dialog::{DialogFiles, ScriptedDialog};
use paper_app::storage::folder::{FolderStore, SharedFolder, read_file};
use paper_app::storage::format::{self, PlaneFile, PlaneName};
use paper_app::storage::text::Place;
use paper_app::storage::{Key, Library, OpenError, ReadError, Store, StoreError, suite};
use paper_fold::Preset;

/// A new empty folder for one store.
fn fresh_folder(test: &str) -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let folder =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("storage-{test}-{}-{count}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("the temporary folder for tests is writable");
    folder
}

#[test]
fn the_folder_store_passes_the_suite() {
    // Two stores on one folder, as two windows of the program have.
    let mut fresh = || {
        let folder = fresh_folder("suite");
        [Box::new(FolderStore::at(folder.clone())) as Box<dyn Store>, Box::new(FolderStore::at(folder))]
    };
    suite::run(&mut fresh).unwrap();
}

#[test]
fn the_store_writes_where_the_design_record_says() {
    let root = fresh_folder("layout");
    let mut library = Library::new(Box::new(FolderStore::at(root.clone())), 3);
    let file = PlaneFile { name: PlaneName::new("Dart").unwrap(), program: Preset::ClassicDart.program() };
    let id = library.add(file.clone()).unwrap();
    let path = root.join("planes").join(format!("{id}.paperplane"));
    assert_eq!(fs::read_to_string(&path).unwrap(), file.to_text());
    let names: Vec<String> = fs::read_dir(root.join("planes"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, [format!("{id}.paperplane")], "no temporary file is left");
}

/// A folder the program may not write to is refused as such, and nothing
/// stored before is lost.
#[cfg(unix)]
#[test]
fn a_folder_it_may_not_write_to_is_forbidden() {
    use std::os::unix::fs::PermissionsExt;

    let root = fresh_folder("forbidden");
    let mut store = FolderStore::at(root.clone());
    store.write(Key::Work, "kept").unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o555)).unwrap();
    // A root user writes anyway; there is nothing to check then.
    let probe = fs::write(root.join("probe"), "");
    if probe.is_err() {
        assert_eq!(store.write(Key::Work, "new"), Err(StoreError::Forbidden));
        assert_eq!(store.read(Key::Work).unwrap().as_deref(), Some("kept"));
    }
    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_file_given_to_share_opens_in_a_fresh_store_as_the_same_plane() {
    let shared = SharedFolder::at(fresh_folder("shared").join("Paperplane"));
    let mut library = Library::new(Box::new(FolderStore::at(fresh_folder("from"))), 5);
    let file = PlaneFile { name: PlaneName::new("Long glider").unwrap(), program: Preset::Suzanne.program() };
    let id = library.add(file.clone()).unwrap();
    let outgoing = library.file_of(id).unwrap();
    let first = shared.give(&outgoing).unwrap();
    let second = shared.give(&outgoing).unwrap();
    assert_eq!(first.file_name().unwrap(), "Long glider.paperplane");
    assert_eq!(second.file_name().unwrap(), "Long glider 2.paperplane", "an existing file is never overwritten");
    fs::write(shared.folder().join("notes.txt"), "not a plane").unwrap();
    assert_eq!(shared.files().unwrap(), [first.clone(), second]);

    let mut other = Library::new(Box::new(FolderStore::at(fresh_folder("to"))), 6);
    let text = read_file(&first).unwrap();
    let opened = other.open_file(&text, "Long glider.paperplane").unwrap();
    assert_eq!(other.get(opened).unwrap().plane, file);
}

#[test]
fn a_file_too_large_or_not_a_plane_is_refused_and_changes_nothing() {
    let folder = fresh_folder("refused");
    let large = folder.join("large.paperplane");
    fs::write(&large, vec![b' '; 2 << 20]).unwrap();
    assert_eq!(read_file(&large), Err(OpenError::Read(ReadError::TooLarge)));
    let mut library = Library::new(Box::new(FolderStore::at(folder.join("store"))), 7);
    let refused = library.open_file("hello", "notes.paperplane");
    assert_eq!(refused, Err(OpenError::Read(ReadError::NotAPlane)));
    assert!(library.planes().is_empty());
}

/// The program on the data folder `root`, as the window starts it without
/// options: the plane in work restored and kept.
fn program_on(root: &std::path::Path) -> Headless {
    let mut core = Core::new(App::start());
    let storage = Storage {
        library: Library::new(Box::new(FolderStore::at(root.to_path_buf())), 3),
        files: Box::new(DialogFiles::new(Box::new(ScriptedDialog::default()), SharedFolder::at(root.join("shared")))),
        place: Place::Folder(root.display().to_string()),
    };
    core.attach_storage(storage, KeepWork::Restore);
    Headless::with_core(core, 1280.0, 800.0)
}

#[test]
fn the_plane_in_work_and_the_shelf_come_back_after_the_program_closes() {
    let root = fresh_folder("restart");
    let mut first = program_on(&root);
    assert_eq!(first.step(), None, "a first start opens the gallery");
    first.click("plane-classic_dart").unwrap();
    first.click("gallery-fold").unwrap();
    first.click("app-menu").unwrap();
    first.click("menu-save-copy").unwrap();
    first.advance(0.1);
    first.click("copy-plane-confirm").expect("the copy asks for its name");
    let plane = &mut first.core_mut().app_mut().plane;
    let mut program = plane.program().clone();
    program.steps.pop();
    plane.set_program(program.clone());
    first.click("step-shape").unwrap();
    // What the window does when it is asked to close.
    first.core_mut().keep_now();
    drop(first);

    let again = program_on(&root);
    assert_eq!(again.step(), Some(Step::Shape), "the step that was open");
    assert_eq!(again.core().app().plane.program(), &program, "with the change made after saving");
    assert_eq!(again.core().app().plane_name(), "Classic dart (copy), changed");
    let shelf: Vec<&str> =
        again.core().app().library().planes().iter().map(|saved| saved.plane.name.as_str()).collect();
    assert_eq!(shelf, ["Classic dart (copy)"]);
    assert_eq!(again.core().saving_notice(), None, "nothing went wrong");
}

/// Finding 5: two programs write the plane in work at the same time, as
/// two windows do. Neither write fails, and the record is one of the two
/// texts, whole.
#[test]
fn two_writers_of_one_key_neither_fail_nor_mix() {
    let root = fresh_folder("writers");
    let texts = [format!("A{}", "a".repeat(200_000)), format!("B{}", "b".repeat(200_000))];
    for _ in 0..50 {
        let writers: Vec<_> = texts
            .iter()
            .cloned()
            .map(|text| {
                let root = root.clone();
                std::thread::spawn(move || FolderStore::at(root).write(Key::Work, &text))
            })
            .collect();
        for writer in writers {
            assert_eq!(writer.join().unwrap(), Ok(()), "no write fails");
        }
        let now = FolderStore::at(root.clone()).read(Key::Work).unwrap().unwrap();
        assert!(texts.contains(&now), "the record is one text, whole");
    }
    let left: Vec<_> = fs::read_dir(&root).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(left, ["work.ron"], "no temporary file is left");
}

/// Finding 7: a name of 60 characters of four bytes each still gives a
/// file the system takes.
#[test]
fn a_long_name_of_wide_characters_is_written_to_a_file() {
    let shared = SharedFolder::at(fresh_folder("wide").join("Paperplane"));
    let name = PlaneName::new(&"\u{1F600}".repeat(60)).unwrap();
    let file = PlaneFile { name: name.clone(), program: Preset::ClassicDart.program() };
    let outgoing = paper_app::storage::Outgoing { file_name: format::file_name(&name), text: file.to_text() };
    let path = shared.give(&outgoing).expect("the file is written");
    assert_eq!(read_file(&path).map(|text| PlaneFile::read(&text, "")), Ok(Ok(file.clone())));
    shared.give(&outgoing).expect("a second file of that name too");
}

/// Review 2, finding 5: only a regular file is read. A folder, a named pipe
/// with no writer and an endless device are refused at once as no plane,
/// and the window, which reads a dropped file itself, never waits.
#[cfg(unix)]
#[test]
fn only_a_regular_file_is_read() {
    let folder = fresh_folder("odd-files");
    let pipe = folder.join("pipe.paperplane");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.is_ok_and(|status| status.success()), "mkfifo makes a named pipe");
    let refusals: Vec<PathBuf> = vec![folder.clone(), pipe.clone(), PathBuf::from("/dev/zero")];
    let (sent, answers) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for path in refusals {
            sent.send((path.clone(), read_file(&path))).expect("the test waits for the answers");
        }
    });
    for _ in 0..3 {
        let (path, answer) = answers
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("reading an odd file answers at once and does not hang");
        assert_eq!(answer, Err(OpenError::Read(ReadError::NotAPlane)), "{}", path.display());
    }
}

/// Review 2, finding 4: a record of the plane in work that is no UTF-8 is
/// set aside as the bytes it was, not as their lossy reading.
#[test]
fn a_record_that_is_no_text_is_set_aside_byte_for_byte() {
    let root = fresh_folder("set-aside-bytes");
    let record = b"// The plane Paperplane had open.\n(format: 1, \xff\xfe broken".to_vec();
    fs::write(root.join("work.ron"), &record).unwrap();
    let mut library = Library::new(Box::new(FolderStore::at(root.clone())), 4);
    assert!(matches!(library.read_work(), Ok(paper_app::storage::Restored::SetAside(_))));
    assert_eq!(fs::read(root.join("set-aside.ron")).unwrap(), record, "the bytes as they were");
    assert!(!root.join("work.ron").exists(), "and the place of the record is free");
}

/// Finding 8: one plane of the store that cannot be read leaves the rest
/// of the shelf.
#[test]
fn one_plane_that_cannot_be_read_leaves_the_rest_of_the_shelf() {
    let root = fresh_folder("one-bad");
    let mut library = Library::new(Box::new(FolderStore::at(root.clone())), 9);
    let dart = library.add(PlaneFile { name: PlaneName::new("Dart").unwrap(), program: Preset::ClassicDart.program() });
    let dart = dart.unwrap();
    // A folder where a plane file belongs: reading it fails.
    fs::create_dir_all(root.join("planes").join("00000000000000ab.paperplane")).unwrap();
    let mut again = Library::new(Box::new(FolderStore::at(root)), 10);
    assert_eq!(again.reload(), Ok(()));
    assert_eq!(again.planes().iter().map(|saved| saved.id).collect::<Vec<_>>(), [dart]);
}
