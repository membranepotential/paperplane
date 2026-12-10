//! Records the git commit the program is built from, for the session
//! journal's `session` event (docs/architecture/logging.md, D63): a later
//! reader on another build learns from it whether a replay can match.
//!
//! The commit is git's short hash with "-dirty" when the checkout has
//! changes, "unknown" outside a checkout or without git, or what the
//! variable `PAPERPLANE_COMMIT` says when it is set. Natively and for
//! `trunk build` alike: the build script runs on the machine that builds.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=PAPERPLANE_COMMIT");
    let commit = std::env::var("PAPERPLANE_COMMIT").ok().filter(|commit| !commit.trim().is_empty());
    let commit = commit.unwrap_or_else(|| from_git().unwrap_or_else(|| "unknown".to_owned()));
    println!("cargo:rustc-env=PAPERPLANE_COMMIT={commit}");
}

/// The commit of the checkout this crate lies in, with "-dirty" for
/// changes. Tells cargo to look again when the commit or the sources move.
fn from_git() -> Option<String> {
    let git = |args: &[&str]| {
        let output = Command::new("git").args(args).current_dir(env!("CARGO_MANIFEST_DIR")).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    let hash = git(&["rev-parse", "--short=12", "HEAD"])?;
    // A new commit moves HEAD or the branch it names; a change of the
    // sources makes the tree dirty. Directories are watched as a whole.
    let branch = git(&["symbolic-ref", "-q", "HEAD"]);
    let watched = ["HEAD", "index"].into_iter().map(str::to_owned).chain(branch);
    for path in watched.filter_map(|name| git(&["rev-parse", "--git-path", &name])) {
        println!("cargo:rerun-if-changed={}", absolute(&path).display());
    }
    if let Some(top) = git(&["rev-parse", "--show-toplevel"]) {
        let top = Path::new(&top);
        for watched in ["crates", "Cargo.toml", "Cargo.lock"] {
            println!("cargo:rerun-if-changed={}", top.join(watched).display());
        }
    }
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|status| !status.is_empty());
    Some(if dirty { format!("{hash}-dirty") } else { hash })
}

/// `path` as git printed it, relative to this crate's folder or absolute.
fn absolute(path: &str) -> std::path::PathBuf {
    let path = Path::new(path);
    if path.is_absolute() { path.to_owned() } else { Path::new(env!("CARGO_MANIFEST_DIR")).join(path) }
}
