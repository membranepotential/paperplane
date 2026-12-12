//! The real program keeps a session log (D65): the native binary, started
//! in a virtual X display (`xvfb-run`) with its state and data folders in a
//! temporary folder, writes a session folder with the `session` event, the
//! adapter and the window, and a closed window leaves every file whole.
//!
//! Needs `xvfb-run` (Arch: `xorg-server-xvfb`), `xdotool` and `python-xlib`;
//! without them the test says so and passes. No window opens on the desktop.

use std::path::{Path, PathBuf};
use std::process::Command;

use paper_app::journal::event::Event;
use paper_app::journal::feed::Feed;
use paper_app::journal::folder::{LATEST, latest};
use paper_app::journal::read;

/// Seconds the program runs before its window is asked to close: time to
/// connect to the GPU, which in a virtual display draws on the processor,
/// and to draw frames.
const RUN_SECONDS: u32 = 12;

/// A folder of its own under the system's temporary folder, removed at the end.
struct TempFolder(PathBuf);

impl Drop for TempFolder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn installed(tool: &str) -> bool {
    Command::new("which").arg(tool).output().is_ok_and(|output| output.status.success())
}

/// Asks the window whose id is the first argument to close, as a window
/// manager does: the message WM_DELETE_WINDOW, which winit hands on as a
/// close request. (`xdotool windowquit` asks a window manager, and the
/// virtual display has none.)
const CLOSE: &str = "import sys
from Xlib import X, display, protocol
d = display.Display()
w = d.create_resource_object('window', int(sys.argv[1]))
message = [d.intern_atom('WM_DELETE_WINDOW'), X.CurrentTime, 0, 0, 0]
w.send_event(protocol.event.ClientMessage(window=w, client_type=d.intern_atom('WM_PROTOCOLS'), data=(32, message)))
d.flush()";

fn python_xlib() -> bool {
    Command::new("python3").args(["-c", "import Xlib"]).output().is_ok_and(|output| output.status.success())
}

/// Runs the binary in a virtual display with `home` as its home and its
/// XDG folders, lets it run, and asks its window to close as a window
/// manager does. `journal` is the value of `--journal`. Returns the
/// program's exit status and its stderr.
fn run_in_a_virtual_display(home: &Path, journal: &str) -> (std::process::ExitStatus, String) {
    // `search --sync` waits for the window to appear.
    //
    // `--auto-display` lets Xvfb take a free display itself. With
    // `--auto-servernum`, two runs that start at the same moment (the check
    // runs this test on Vulkan and on OpenGL side by side) can pick the same
    // display, and one of them fails.
    let script = format!(
        r#""$0" --journal {journal} & app=$!
window=$(xdotool search --sync --name '^Paperplane$' | head -n 1)
sleep {RUN_SECONDS}
python3 -c "$1" "$window"
wait "$app""#
    );
    let output = Command::new("timeout")
        .args(["120", "xvfb-run", "--auto-display", "--server-args=-screen 0 1280x800x24", "sh", "-c"])
        .arg(script)
        .arg(env!("CARGO_BIN_EXE_paperplane"))
        .arg(CLOSE)
        .env("HOME", home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env_remove("PAPERPLANE_JOURNAL")
        .output()
        .expect("xvfb-run starts");
    (output.status, String::from_utf8_lossy(&output.stderr).into_owned())
}

#[test]
fn the_native_program_writes_a_whole_session_folder_and_closes_it() {
    if !(installed("xvfb-run") && installed("xdotool") && python_xlib()) {
        println!("skipped: xvfb-run, xdotool or python-xlib is not installed");
        return;
    }
    let home = TempFolder(std::env::temp_dir().join(format!("paperplane-window-{}", std::process::id())));
    std::fs::create_dir_all(&home.0).expect("a temporary home");
    let (status, stderr) = run_in_a_virtual_display(&home.0, "full");
    assert!(status.success(), "the program ends well when its window closes: {status}\n{stderr}");

    let sessions = home.0.join("state/paperplane/sessions");
    assert!(sessions.join(LATEST).is_file(), "`latest` names the session");
    let folder = latest(&sessions).expect("the session's folder");
    let session = read::folder(&folder).expect("the session reads");
    assert!(session.cut.is_empty(), "closing writes every file whole: {:?}", session.cut);

    let events: Vec<&Event> = session.events.iter().map(|entry| entry.event()).collect();
    assert!(matches!(events.first(), Some(Event::Session(_))), "{events:#?}");
    // Finding 3 of the review R10: a reader tells a closed session from a
    // killed one.
    assert!(matches!(events.last(), Some(Event::Ended)), "the log ends with `ended`: {events:#?}");
    let adapter = events.iter().find_map(|event| match event {
        Event::Graphics { adapter, .. } => Some(adapter.clone()),
        _ => None,
    });
    let window = events.iter().find_map(|event| match event {
        Event::Window { size, .. } => Some(*size),
        _ => None,
    });
    println!("adapter {adapter:?}, window {window:?}, {} events, {} feeds", events.len(), session.feeds.len());
    assert!(adapter.is_some(), "the adapter is journaled: {events:#?}");
    assert_eq!(window, Some([1280, 800]), "the window's surface is journaled");
    assert!(matches!(session.feeds.first(), Some(Feed::Opening(_))), "the input record begins with the opening");
    assert!(session.feeds.iter().any(|feed| matches!(feed, Feed::CloseWindow)), "the close is in the input record");
    assert!(session.feeds.iter().any(|feed| matches!(feed, Feed::KeepNow)), "the close keeps the plane in work");

    // `--journal off` writes nothing into the state folder.
    std::fs::remove_dir_all(home.0.join("state")).expect("the first run's state goes");
    let (status, stderr) = run_in_a_virtual_display(&home.0, "off");
    assert!(status.success(), "the program ends well without a log: {status}\n{stderr}");
    assert!(!home.0.join("state/paperplane").exists(), "no session folder without a log");
    assert!(home.0.join("data/paperplane").exists(), "the run itself kept the plane in work");
}
