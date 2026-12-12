//! `--export-fold` run with the built binary: the file is what
//! `Packet::to_fold_json` writes, byte for byte, and the refusals end with
//! the exit codes of the tool.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// `paper-cli` with these arguments, in a folder of the test's own.
fn paper_cli(folder: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_paper-cli")).args(arguments).current_dir(folder).output().unwrap()
}

/// A new empty folder named after the test, as tests run side by side.
fn folder(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("paper-cli-export-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn program(name: &str) -> String {
    format!("{}/../paper-fold/presets/{name}.ron", env!("CARGO_MANIFEST_DIR"))
}

/// The FOLD file of a preset has the fields that `fold_file.rs` documents,
/// one entry per edge in each list of edges, and the tool says where it
/// wrote the file.
#[test]
fn the_fold_file_of_a_preset_has_the_fields_of_the_writer() {
    let folder = folder("fields");
    let done = paper_cli(&folder, &["--preset", "classic_dart", "--export-fold", "dart.fold"]);
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    assert_eq!(String::from_utf8(done.stdout).unwrap(), "crease pattern: written to dart.fold\n");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(folder.join("dart.fold")).unwrap()).unwrap();
    assert_eq!(file["file_spec"], 1.2);
    assert_eq!(file["file_creator"], "paperplane");
    assert_eq!(file["frame_classes"], serde_json::json!(["creasePattern"]));
    let edges = file["edges_vertices"].as_array().unwrap().len();
    assert!(edges > 4 && file["vertices_coords"].as_array().unwrap().len() > 4);
    assert_eq!(file["edges_assignment"].as_array().unwrap().len(), edges);
    assert_eq!(file["edges_foldAngle"].as_array().unwrap().len(), edges);
    assert!(!file["faces_vertices"].as_array().unwrap().is_empty());
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The preset and its program file give the same bytes, to a file and to
/// standard output.
#[test]
fn a_preset_and_its_program_file_give_the_same_bytes() {
    let folder = folder("same");
    let from_preset = paper_cli(&folder, &["--preset", "the_basic", "--export-fold", "-"]);
    let file = program("the_basic");
    let from_program = paper_cli(&folder, &["--program", &file, "--export-fold", "-"]);
    let to_file = paper_cli(&folder, &["--program", &file, "--export-fold", "basic.fold"]);
    assert!(from_preset.status.success() && from_program.status.success() && to_file.status.success());
    assert!(from_preset.stdout.starts_with(b"{\n"), "{}", String::from_utf8_lossy(&from_preset.stdout));
    assert_eq!(from_preset.stdout, from_program.stdout);
    assert_eq!(from_preset.stdout, std::fs::read(folder.join("basic.fold")).unwrap());
    std::fs::remove_dir_all(&folder).unwrap();
}

/// An option of a throw, or a plane without a crease pattern, ends with the
/// exit code 2 and the message of `clap`.
#[test]
fn an_export_with_the_options_of_a_throw_is_refused() {
    let folder = folder("refused");
    for options in [&["--speed", "8"][..], &["--stiff"], &["--csv", "a.csv"], &["--plane", "dart"]] {
        let arguments = [&["--preset", "classic_dart", "--export-fold", "x.fold"][..], options].concat();
        let done = paper_cli(&folder, &arguments);
        let stderr = String::from_utf8(done.stderr).unwrap();
        assert_eq!(done.status.code(), Some(2), "{arguments:?}");
        assert!(stderr.contains("cannot be used with"), "{arguments:?}: {stderr}");
    }
    let done = paper_cli(&folder, &["--export-fold", "x.fold"]);
    assert_eq!(done.status.code(), Some(2));
    assert!(String::from_utf8(done.stderr).unwrap().contains("required arguments were not provided"));
    assert!(!folder.join("x.fold").exists());
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A path that cannot be written, and a program that does not fold, end
/// with a message and the exit code 1, and print nothing else.
#[test]
fn an_export_that_fails_says_why_and_exits_with_1() {
    let folder = folder("fails");
    let done = paper_cli(&folder, &["--preset", "classic_dart", "--export-fold", "/no/such/folder/dart.fold"]);
    assert_eq!(done.status.code(), Some(1));
    let stderr = String::from_utf8(done.stderr).unwrap();
    assert!(stderr.starts_with("error: cannot write /no/such/folder/dart.fold: "), "{stderr}");
    assert!(done.stdout.is_empty());

    let refused = format!("{}/../paper-fold/tests/corpus/refuse_line_misses_paper.ron", env!("CARGO_MANIFEST_DIR"));
    let done = paper_cli(&folder, &["--program", &refused, "--export-fold", "refused.fold"]);
    assert_eq!(done.status.code(), Some(1));
    let stderr = String::from_utf8(done.stderr).unwrap();
    assert!(stderr.trim_end().ends_with("step 0: the fold line does not cross the paper"), "{stderr}");
    assert!(done.stdout.is_empty() && !folder.join("refused.fold").exists());
    std::fs::remove_dir_all(&folder).unwrap();
}
