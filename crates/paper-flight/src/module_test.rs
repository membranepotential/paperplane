//! The modules of this crate import each other without a new cycle, so each
//! can be read knowing only the modules it imports. The same kind of test
//! guards `paper-render` and `paper-app`.
//!
//! Inside a folder, the modules add to the types of their `mod.rs` and use
//! its items (`impl FlightModel` in `handling/steady.rs`, `Strip` in
//! `air/lattice/strips.rs`), so they name it; only the siblings must not form a
//! cycle, as in `core/`, `window/` and `state/` of `paper-app`.
//!
//! Between the top-level modules, two cycles stay, [`KNOWN_CYCLES`]: they
//! run through types of the public interface, and removing them would
//! change it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A graph of modules: each module with the modules it names.
type Graph = BTreeMap<String, BTreeSet<String>>;

/// The cycles between the top-level modules that stay, each from its first
/// module in alphabetical order:
/// - `structure` judges a flight (`Structure::check_flight(&Simulation)`,
///   the air loads of a `FlightCondition`, `StiffnessError::Flight`), and
///   `flight` reports what the structure says about it.
/// - `flex` builds on the `Structure`, which flies a `Simulation`, which
///   bends with a `FlexModel`.
const KNOWN_CYCLES: [&[&str]; 2] = [&["flex", "structure", "flight"], &["flight", "structure"]];

/// The folders of `src` that hold modules.
const FOLDERS: [&str; 7] = ["air", "air/lattice", "flex", "flex/targets", "flight", "handling", "structure"];

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// The code of a file without its comments and its module of tests.
fn code_of(path: &Path) -> String {
    let text = std::fs::read_to_string(path).expect("a readable source file");
    let code: Vec<&str> = text
        .lines()
        .take_while(|line| !line.starts_with("mod tests"))
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    code.join("\n")
}

/// The modules that the file `mod_rs` declares for tests only, or for tests
/// and the experiments of `paper-lab` (D131).
fn test_only(mod_rs: &Path) -> BTreeSet<String> {
    let code = code_of(mod_rs);
    let lines: Vec<&str> = code.lines().map(str::trim).collect();
    lines
        .windows(2)
        .filter(|pair| matches!(pair[0], "#[cfg(test)]" | "#[cfg(any(test, feature = \"lab\"))]"))
        .filter_map(|pair| pair[1].strip_suffix(';')?.split_whitespace().last().map(str::to_owned))
        .collect()
}

/// The first name of each path that follows `prefix` in `code`: of one
/// path, or of each path in a group `{a, b::{c, d}}`. A glob names nothing.
fn named_after(code: &str, prefix: &str) -> Vec<String> {
    code.match_indices(prefix).flat_map(|(at, _)| items(&code[at + prefix.len()..])).collect()
}

/// The first name of each path at the start of `rest`.
fn items(rest: &str) -> Vec<String> {
    let name =
        |text: &str| -> String { text.trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect() };
    let Some(group) = rest.strip_prefix('{') else {
        return vec![name(rest)].into_iter().filter(|n| !n.is_empty()).collect();
    };
    let (mut depth, mut start, mut found) = (0, 0, Vec::new());
    for (at, c) in group.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => {
                found.push(name(&group[start..at]));
                break;
            }
            '}' => depth -= 1,
            ',' if depth == 0 => {
                found.push(name(&group[start..at]));
                start = at + 1;
            }
            _ => {}
        }
    }
    found.into_iter().filter(|n| !n.is_empty()).collect()
}

/// The `.rs` files of `dir`, by module name, without the modules for tests.
fn modules_in(dir: &Path) -> BTreeMap<String, PathBuf> {
    let excluded = test_only(&dir.join("mod.rs"));
    std::fs::read_dir(dir)
        .expect("the folder")
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "rs"))
        .map(|path| (path.file_stem().expect("a file name").to_string_lossy().into_owned(), path))
        .filter(|(name, _)| name != "mod" && !excluded.contains(name))
        .collect()
}

/// For each module of the folder `src/<folder>` other than `mod.rs`, the
/// other modules of that folder it names by `super::<sibling>` or
/// `crate::<folder>::<sibling>`.
fn sibling_imports(folder: &str) -> Graph {
    let modules = modules_in(&src().join(folder));
    let parent_path = format!("crate::{}::", folder.replace('/', "::"));
    modules
        .iter()
        .map(|(name, path)| {
            let code = code_of(path);
            let named = ["super::", parent_path.as_str()]
                .into_iter()
                .flat_map(|prefix| named_after(&code, prefix))
                .filter(|item| modules.contains_key(item) && item != name)
                .collect();
            (name.clone(), named)
        })
        .collect()
}

/// For each top-level module, the other top-level modules it names by
/// `crate::<module>` or through an item that `lib.rs` re-exports from it.
/// Modules for tests are left out.
fn top_level_imports() -> Graph {
    let lib = code_of(&src().join("lib.rs"));
    let excluded = test_only(&src().join("lib.rs"));
    let modules: BTreeSet<String> = named_after(&lib, "mod ").into_iter().filter(|m| !excluded.contains(m)).collect();
    // `pub use flight::{Simulation, …};` makes `crate::Simulation` a name of `flight`.
    let owners: BTreeMap<String, String> = lib
        .match_indices("pub use ")
        .filter_map(|(at, _)| {
            let rest = &lib[at + "pub use ".len()..];
            let (module, items) = rest.split_once("::")?;
            let items = items.strip_prefix('{').map_or(items, |group| group.split_once('}').map_or(group, |g| g.0));
            let items = items.split(';').next().unwrap_or(items);
            Some(items.split(',').map(|item| (item.trim().to_owned(), module.to_owned())).collect::<Vec<_>>())
        })
        .flatten()
        .collect();
    modules
        .iter()
        .map(|module| {
            let named = files_of(module)
                .iter()
                .flat_map(|path| named_after(&code_of(path), "crate::"))
                .filter_map(|item| if modules.contains(&item) { Some(item) } else { owners.get(&item).cloned() })
                .filter(|item| item != module)
                .collect();
            (module.clone(), named)
        })
        .collect()
}

/// The files of the top-level module `module`, without those of its
/// modules for tests.
fn files_of(module: &str) -> Vec<PathBuf> {
    let file = src().join(format!("{module}.rs"));
    if file.exists() {
        return vec![file];
    }
    fn walk(dir: &Path) -> Vec<PathBuf> {
        let mut files = vec![dir.join("mod.rs")];
        for (name, path) in modules_in(dir) {
            let folder = dir.join(&name);
            files.extend(if folder.join("mod.rs").exists() { walk(&folder) } else { vec![path] });
        }
        files
    }
    walk(&src().join(module))
}

/// Every cycle of `graph` that visits no module twice, each from its first
/// module in alphabetical order.
fn cycles(graph: &Graph) -> BTreeSet<Vec<String>> {
    fn extend(graph: &Graph, path: &mut Vec<String>, found: &mut BTreeSet<Vec<String>>) {
        let (start, last) = (path[0].clone(), path.last().expect("a path").clone());
        for next in graph.get(&last).into_iter().flatten() {
            if *next == start {
                found.insert(path.clone());
            } else if *next > start && !path.contains(next) {
                path.push(next.clone());
                extend(graph, path, found);
                path.pop();
            }
        }
    }
    let mut found = BTreeSet::new();
    for module in graph.keys() {
        extend(graph, &mut vec![module.clone()], &mut found);
    }
    found
}

#[test]
fn the_modules_of_each_folder_import_each_other_without_a_cycle() {
    for folder in FOLDERS {
        let graph = sibling_imports(folder);
        assert!(graph.len() >= 2, "{folder}: only {} modules found", graph.len());
        if let Some(found) = cycles(&graph).first() {
            panic!("{folder}: the modules {} import each other in a cycle", found.join(" → "));
        }
    }
}

#[test]
fn the_top_level_modules_form_only_the_known_cycles() {
    let graph = top_level_imports();
    assert!(graph.len() >= 10, "only {} top-level modules found", graph.len());
    let known: BTreeSet<Vec<String>> =
        KNOWN_CYCLES.iter().map(|cycle| cycle.iter().map(|m| m.to_string()).collect()).collect();
    let found = cycles(&graph);
    let new: Vec<String> = found.difference(&known).map(|cycle| cycle.join(" → ")).collect();
    let gone: Vec<String> = known.difference(&found).map(|cycle| cycle.join(" → ")).collect();
    assert!(new.is_empty(), "new import cycles between top-level modules: {}", new.join("; "));
    assert!(gone.is_empty(), "known cycles that no longer exist, take them out of KNOWN_CYCLES: {}", gone.join("; "));
}

/// The reading of the `use` lines finds the names a path starts with, and
/// the search finds every cycle.
#[test]
fn imports_and_cycles_are_found() {
    let graph = |edges: &[(&str, &[&str])]| -> Graph {
        edges.iter().map(|(from, to)| (from.to_string(), to.iter().map(|t| t.to_string()).collect())).collect()
    };
    assert_eq!(items("{a, b::{c, d}, *}; use x"), ["a", "b"]);
    assert_eq!(items("strip::strip_load;"), ["strip"]);
    assert!(cycles(&graph(&[("a", &["b"]), ("b", &[])])).is_empty());
    let two = cycles(&graph(&[("a", &["b", "c"]), ("b", &["a", "c"]), ("c", &["a"])]));
    let as_strings = |cycle: &[&str]| cycle.iter().map(|m| m.to_string()).collect::<Vec<_>>();
    assert_eq!(two, [as_strings(&["a", "b"]), as_strings(&["a", "b", "c"]), as_strings(&["a", "c"])].into());
}
