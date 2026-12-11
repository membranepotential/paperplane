#![doc = include_str!("../README.md")]

pub mod cli;
pub mod core;
pub mod fold_stage;
pub mod frames;
pub mod gallery;
#[cfg(not(target_arch = "wasm32"))]
pub mod golden;
pub mod graphics;
#[cfg(not(target_arch = "wasm32"))]
pub mod headless;
pub mod journal;
#[cfg(test)]
mod module_test;
pub mod pictures;
pub mod plane;
#[cfg(test)]
mod probe;
#[cfg(test)]
mod random_play;
pub mod screen;
pub mod state;
pub mod storage;
pub mod throw_stage;
pub mod ui;
pub mod view;
#[cfg(target_arch = "wasm32")]
mod web;
pub mod window;

use paper_render::BackendChoice;
use winit::event_loop::EventLoop;

use crate::cli::{Options, Started};
use crate::journal::{Journal, Recorder, SessionLog};
use crate::ui::text;
use crate::window::{GpuEvent, Shell, WindowOptions};

/// Opens the window and runs until it closes. In the browser it returns at
/// once and the page keeps the program running.
pub fn run(options: &Options, backend: BackendChoice) -> Result<(), Box<dyn std::error::Error>> {
    let mut opening = options.opening()?;
    let (journal, log, tell) = open_journal(options.journal);
    report_panics(journal.clone());
    journal::logger::install(journal.clone());
    (opening.log, opening.tell_log) = (log, tell);
    // A native window can end the program; a page in the browser cannot.
    opening.quit = cfg!(not(target_arch = "wasm32"));
    let started = Started::new(opening);
    if let Some(problem) = &started.problem {
        report(problem);
    }
    let Started { opening, core, .. } = started;
    let event_loop = EventLoop::<GpuEvent>::with_user_event().build()?;
    let window = WindowOptions {
        size: options.size.map(f64::from),
        backend,
        touch: options.touch,
        frame_causes: options.frame_causes,
        keep_work: options.keep_work(),
    };
    let shell = Shell::new(event_loop.create_proxy(), Recorder::new(journal.clone()), &opening, core, window);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut shell = shell;
        let ran = event_loop.run_app(&mut shell);
        journal.flush();
        ran?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(shell);
    }
    Ok(())
}

/// The journal of this session natively (D65): in the mode `--journal`,
/// the variable or the default name, in a new folder of the state folder.
/// Returns where it is kept, and whether it is the first session log on
/// this machine, which the notice strip then tells of. A journal that
/// cannot start is told of on the terminal; the program runs without.
#[cfg(not(target_arch = "wasm32"))]
fn open_journal(option: Option<journal::Mode>) -> (Journal, SessionLog, bool) {
    use journal::{Mode, NotKept, folder};
    // Told on the terminal and in the menu entry "Session log": a program
    // started from a launcher has no terminal anyone reads.
    let cannot_start = |problem: String| {
        report(&format!("no session log is kept: {problem}"));
        (Journal::off(), SessionLog::NotKept { why: NotKept::CannotStart { problem } }, false)
    };
    let variable = std::env::var(journal::MODE_VARIABLE).ok();
    let mode = match Mode::native(option, variable.as_deref()) {
        Ok(Mode::Off) => return (Journal::off(), SessionLog::NotKept { why: NotKept::SwitchedOff }, false),
        Ok(mode) => mode,
        // Who set the variable meant to change the default: no log then.
        Err(error) => return cannot_start(format!("{}={}", journal::MODE_VARIABLE, error)),
    };
    let Some(sessions) = folder::sessions_folder(|name| std::env::var_os(name)) else {
        return cannot_start("The system names no folder for it: HOME is not set.".to_owned());
    };
    let first = !sessions.join(folder::LATEST).exists();
    match folder::open(mode, &sessions) {
        Ok((journal, folder)) => (journal, SessionLog::Folder { folder: folder.display().to_string() }, first),
        Err(error) => cannot_start(format!("Paperplane cannot write to {}: {error}.", sessions.display())),
    }
}

/// The journal of this page: the event log always, the input record with
/// `?journal=full` (D65). The option of the command line does not exist
/// here. The notice strip says nothing of it: the log stays in the tab and
/// goes with it; the menu entry "Session log" and the About panel say so.
#[cfg(target_arch = "wasm32")]
fn open_journal(_option: Option<journal::Mode>) -> (Journal, SessionLog, bool) {
    let mode = journal::Mode::browser(web::url_parameter("journal").as_deref());
    (journal::browser::open(mode), SessionLog::Browser, false)
}

/// `paperplane --journal-summary`: the session as a numbered timeline. A
/// line cut by a crash or damaged is left out, and the summary says so
/// first. The summary is given away like the session, so its first line
/// names the folder without the home folder (D78).
#[cfg(not(target_arch = "wasm32"))]
pub fn journal_summary(session: &cli::SessionArg) -> Result<String, Box<dyn std::error::Error>> {
    let (path, session) = read_session(session)?;
    let hide = journal::folder::Hide::home(|name| std::env::var_os(name));
    let mut text = format!("Session {}\n", hide.text(&path.display().to_string()));
    for note in session.notes() {
        text.push_str(&format!("NOTE: {note}\n"));
    }
    text.push_str(&journal::summary::summary(&session.events));
    Ok(text)
}

/// `paperplane --journal-pictures`: replays the session and saves a
/// picture of each moment into `out`, while it checks the replay against
/// the recorded events. Prints the files written. Tells on stderr, loudly,
/// what the reader must know: another build, moments without a picture,
/// and where the replay left the recorded session; that last one is a
/// failure unless `go_on`.
#[cfg(not(target_arch = "wasm32"))]
pub fn journal_pictures(
    session: &cli::SessionArg,
    out: &std::path::Path,
    at: &[journal::read::Moment],
    go_on: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    use journal::event::{COMMIT, Event};
    let (path, session) = read_session(session)?;
    if session.feeds.is_empty() {
        return Err(format!("{} has no input record: it was kept with --journal events", path.display()).into());
    }
    for note in session.notes() {
        eprintln!("paperplane: NOTE: {note}");
    }
    if let Some(Event::Session(about)) = session.last_load().first().map(|entry| entry.event()) {
        let recorded = about.commit.as_deref().unwrap_or("unknown");
        let unsure = |commit: &str| commit == "unknown" || commit.ends_with("-dirty");
        if recorded != COMMIT || unsure(COMMIT) {
            let same =
                if recorded == COMMIT { ", but a build with uncommitted changes may differ from it" } else { "" };
            eprintln!(
                "paperplane: WARNING: the session was recorded by commit {recorded}; this is commit {COMMIT}{same}. \
                 The replay may leave the session; it is checked as it goes."
            );
        }
    }
    let pictures = journal::replay::pictures(&session, at, out, go_on)?;
    for (_, file) in &pictures.written {
        println!("{}", file.display());
    }
    for note in &pictures.notes {
        eprintln!("paperplane: NOTE: {note}");
    }
    for skipped in &pictures.skipped {
        eprintln!("paperplane: no picture for {skipped}");
    }
    let Some(divergence) = &pictures.divergence else { return Ok(()) };
    eprintln!(
        "paperplane: THE REPLAY LEFT THE RECORDED SESSION AT FRAME {}: {}\n\
         paperplane: pictures of frame {} and later are named *{}.png and do not show what the player saw.",
        divergence.frame,
        divergence.what,
        divergence.frame,
        journal::replay::UNRELIABLE
    );
    if go_on {
        Ok(())
    } else {
        Err("the replay stopped where it left the session; --even-if-diverged replays on".into())
    }
}

/// The session `arg` names: its path and what it holds.
#[cfg(not(target_arch = "wasm32"))]
fn read_session(
    arg: &cli::SessionArg,
) -> Result<(std::path::PathBuf, journal::read::Session), Box<dyn std::error::Error>> {
    let path = match arg {
        cli::SessionArg::Path(path) => path.clone(),
        cli::SessionArg::Latest => {
            let sessions = journal::folder::sessions_folder(|name| std::env::var_os(name))
                .ok_or("the system names no folder for session logs (HOME is not set)")?;
            journal::folder::latest(&sessions).ok_or_else(|| format!("no session log in {}", sessions.display()))?
        }
    };
    let session = if path.is_dir() {
        journal::read::folder(&path)?
    } else {
        let text =
            std::fs::read_to_string(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        journal::read::bundle(&text)?
    };
    Ok((path, session))
}

/// Renders one frame as the options describe, without a window, and saves
/// it as a PNG. Returns what is wrong with the plane, which the picture
/// shows too.
#[cfg(not(target_arch = "wasm32"))]
pub fn screenshot(options: &Options, path: &std::path::Path) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let [width, height] = options.size;
    let started = options.start()?;
    let mut app = headless::Headless::with_core(started.core, width, height).scale(options.scale).touch(options.touch);
    // Let the sheet finish opening.
    app.advance(0.5);
    app.snapshot()?.save_png(path)?;
    Ok(started.problem)
}

/// Tells the user about a problem: on the terminal, or in the browser console.
fn report(message: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("paperplane: {message}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::error_1(&message.into());
}

/// Reports a problem that stops the program. In the browser the page shows it.
fn report_fatal(message: &str) {
    report(message);
    #[cfg(target_arch = "wasm32")]
    web::set_status(Some(message));
}

/// From now on a panic tells the player in one sentence that the program
/// stopped and what to do (`text::crashed`), where they look: on the page
/// in the browser, on the terminal natively. The panic's own text goes
/// before it to stderr, by Rust's own hook, which also prints a backtrace
/// when asked; in the browser, where stderr goes nowhere, to the console.
/// The journal gets it too, and is written out.
fn report_panics(journal: Journal) {
    let rust_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = match (info.payload().downcast_ref::<&str>(), info.payload().downcast_ref::<String>()) {
            (Some(text), _) => (*text).to_owned(),
            (None, Some(text)) => text.clone(),
            (None, None) => "a panic without a message".to_owned(),
        };
        journal.panicked(message, info.location().map(ToString::to_string));
        rust_hook(info);
        #[cfg(target_arch = "wasm32")]
        report(&info.to_string());
        report_fatal(text::crashed());
    }));
}

/// Entry point in the browser; `main` calls it.
#[cfg(target_arch = "wasm32")]
pub fn start() {
    if let Err(error) = run(&Options::default(), web::backend_choice()) {
        report(&format!("cannot start: {error}"));
        report_fatal(text::cannot_start());
    }
}
