//! The modules that the long files of this crate were split into import
//! each other without a cycle, so each can be read knowing only the
//! modules it imports. The same kind of test guards `paper-render`.
//!
//! A folder's parent is the file beside it, such as `core.rs` for `core/`.
//! In `ui/widgets/` and `fold_stage/folding/` no module imports its parent
//! either. In `core/`, `window/` and `state/` the modules add methods to
//! the parent's type (`impl Core`, `impl Shell`, `impl App`) and so name
//! it; there only the siblings must not form a cycle.

use std::collections::BTreeMap;
use std::path::Path;

/// The name the graph gives the parent file.
const PARENT: &str = "parent";

/// For each module of the folder `src/<folder>`, and for its parent file
/// `src/<folder>.rs`, the modules of that folder it names: the parent
/// names every module of the folder; another module names a sibling by
/// `super::<sibling>` and the parent by `super::<item>` or
/// `crate::<folder>::<item>`. Comments, test modules and the files of tests
/// are left out.
fn imports(folder: &str) -> BTreeMap<String, Vec<String>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(folder);
    let files: BTreeMap<String, String> = std::fs::read_dir(&dir)
        .expect("the folder")
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "rs"))
        .map(|path| {
            let name = path.file_stem().expect("a file name").to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&path).expect("readable"))
        })
        .filter(|(name, _)| !name.ends_with("tests"))
        .collect();
    let modules: Vec<String> = files.keys().cloned().collect();
    let parent_path = format!("crate::{}::", folder.replace('/', "::"));
    let mut graph: BTreeMap<String, Vec<String>> = files
        .iter()
        .map(|(name, text)| {
            let code: Vec<&str> = text
                .lines()
                .take_while(|line| !line.starts_with("mod tests"))
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect();
            let code = code.join("\n");
            let mut named = Vec::new();
            for prefix in ["super::", parent_path.as_str()] {
                for (at, _) in code.match_indices(prefix) {
                    for item in items(&code[at + prefix.len()..]) {
                        let target = if modules.contains(&item) { item } else { PARENT.to_owned() };
                        if target != *name && !named.contains(&target) {
                            named.push(target);
                        }
                    }
                }
            }
            (name.clone(), named)
        })
        .collect();
    graph.insert(PARENT.to_owned(), modules);
    graph
}

/// The first name of each path at the start of `rest`: of one path, or of
/// each path in a group `{a, b::{c, d}}`. A glob names nothing.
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

/// A cycle of `graph`, as the modules along it, if it has one.
fn cycle(graph: &BTreeMap<String, Vec<String>>) -> Option<Vec<String>> {
    fn visit(
        graph: &BTreeMap<String, Vec<String>>,
        module: &str,
        path: &mut Vec<String>,
        done: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        if let Some(at) = path.iter().position(|m| m == module) {
            return Some(path[at..].iter().cloned().chain([module.to_owned()]).collect());
        }
        if done.iter().any(|m| m == module) {
            return None;
        }
        path.push(module.to_owned());
        for next in graph.get(module).into_iter().flatten() {
            if let Some(found) = visit(graph, next, path, done) {
                return Some(found);
            }
        }
        path.pop();
        done.push(module.to_owned());
        None
    }
    let mut done = Vec::new();
    graph.keys().find_map(|module| visit(graph, module, &mut Vec::new(), &mut done))
}

/// `graph` without the parent and every edge to it.
fn siblings(mut graph: BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
    graph.remove(PARENT);
    for named in graph.values_mut() {
        named.retain(|module| module != PARENT);
    }
    graph
}

#[test]
fn the_modules_of_the_split_files_import_each_other_without_a_cycle() {
    for (folder, parent_named) in
        [("ui/widgets", false), ("fold_stage/folding", false), ("core", true), ("window", true), ("state", true)]
    {
        let graph = imports(folder);
        assert!(graph.len() >= 3, "{folder}: only {} modules found", graph.len());
        let graph = if parent_named { siblings(graph) } else { graph };
        if let Some(found) = cycle(&graph) {
            panic!("{folder}: the modules {} import each other in a cycle", found.join(" → "));
        }
    }
}

/// The reading of the `use` lines finds a cycle where there is one: a
/// module that imports its parent, and two siblings that import each other.
#[test]
fn a_cycle_between_modules_is_found() {
    let graph = |edges: &[(&str, &[&str])]| -> BTreeMap<String, Vec<String>> {
        edges.iter().map(|(from, to)| (from.to_string(), to.iter().map(|t| t.to_string()).collect())).collect()
    };
    assert_eq!(items("{a, b::{c, d}, *}; use x"), ["a", "b"]);
    assert_eq!(items("surfaces::row;"), ["surfaces"]);
    assert!(cycle(&graph(&[(PARENT, &["a", "b"]), ("a", &["b"]), ("b", &[])])).is_none());
    assert!(cycle(&graph(&[(PARENT, &["a", "b"]), ("a", &["b"]), ("b", &["a"])])).is_some());
    assert!(cycle(&graph(&[(PARENT, &["a"]), ("a", &[PARENT])])).is_some());
    assert!(cycle(&siblings(graph(&[(PARENT, &["a"]), ("a", &[PARENT])]))).is_none());
}
