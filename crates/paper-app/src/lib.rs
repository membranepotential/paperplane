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

use crate::cli::Options;
use crate::ui::text;
use crate::window::{GpuEvent, Shell, WindowOptions};

/// Opens the window and runs until it closes. In the browser it returns at
/// once and the page keeps the program running.
pub fn run(options: &Options, backend: BackendChoice) -> Result<(), Box<dyn std::error::Error>> {
    report_panics();
    let started = options.start()?;
    if let Some(problem) = &started.problem {
        report(problem);
    }
    let core = started.core;
    let event_loop = EventLoop::<GpuEvent>::with_user_event().build()?;
    let window = WindowOptions {
        size: options.size.map(f64::from),
        backend,
        touch: options.touch,
        frame_causes: options.frame_causes,
        keep_work: options.keep_work(),
    };
    let shell = Shell::new(event_loop.create_proxy(), core, window);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut shell = shell;
        event_loop.run_app(&mut shell)?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(shell);
    }
    Ok(())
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
fn report_panics() {
    let rust_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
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
