//! The examples of the README run: every `cargo run … -p paper-cli -- …`
//! block followed by a `text` block is run with the built binary, and what
//! it prints must be that text.

use std::path::{Path, PathBuf};
use std::process::Command;

const CALL: &str = "cargo run --release -p paper-cli -- ";

/// An example: the options after `--`, and the text the README shows.
#[derive(Debug)]
struct Example {
    options: Vec<String>,
    output: String,
}

/// The `sh` blocks that call the tool, each with the `text` block after it.
fn examples(readme: &str) -> Vec<Example> {
    let mut blocks = Vec::new();
    let mut lines = readme.lines();
    while let Some(line) = lines.next() {
        if let Some(kind) = line.strip_prefix("```").filter(|kind| !kind.is_empty()) {
            let body: Vec<&str> = lines.by_ref().take_while(|line| *line != "```").collect();
            blocks.push((kind, body.join("\n")));
        }
    }
    blocks
        .windows(2)
        .filter_map(|pair| {
            let [(first, call), (second, output)] = pair else { return None };
            let options = call.strip_prefix(CALL).filter(|_| *first == "sh" && *second == "text")?;
            let options = options.split_whitespace().map(str::to_owned).collect();
            Some(Example { options, output: output.clone() })
        })
        .collect()
}

#[test]
fn the_examples_of_the_readme_print_what_it_shows() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = crate_dir.join("../..");
    let examples = examples(include_str!("../README.md"));
    assert!(examples.len() >= 6, "found only {} examples", examples.len());
    // The examples write `flight.csv` and `flight.json` into the folder they
    // run in, so they run in a folder of their own.
    let folder: PathBuf = std::env::temp_dir().join(format!("paper-cli-readme-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for example in examples {
        // Paths in the README start at the root of the workspace.
        let options = example.options.iter().map(|option| {
            if option.starts_with("crates/") { workspace.join(option).display().to_string() } else { option.clone() }
        });
        let done = Command::new(env!("CARGO_BIN_EXE_paper-cli")).args(options).current_dir(&folder).output().unwrap();
        let printed = String::from_utf8(done.stdout).unwrap() + &String::from_utf8(done.stderr.clone()).unwrap();
        assert_eq!(printed.trim_end(), example.output, "paper-cli {}", example.options.join(" "));
        // A refused throw ends with the exit code 1, everything else with 0.
        assert_eq!(done.status.code(), Some(if done.stderr.is_empty() { 0 } else { 1 }));
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
