//! The paperplane program: window, input and panels on top of `paper-render`.
//!
//! Natively, `src/main.rs` starts it. In the browser, wasm-pack builds this
//! library and [`start`] runs when the page loads (see `README.md`).

mod app;
mod gesture;
mod style;
mod viewer;

use winit::event_loop::EventLoop;

use crate::app::{App, Connected};

/// Opens the window and runs until it closes. In the browser it returns at
/// once and the page keeps the program running.
pub fn run() -> Result<(), winit::error::EventLoopError> {
    let event_loop = EventLoop::<Connected>::with_user_event().build()?;
    let app = App::new(event_loop.create_proxy());
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut app = app;
        event_loop.run_app(&mut app)
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(app);
        Ok(())
    }
}

/// Renders the start view without a window and saves it as a PNG.
#[cfg(not(target_arch = "wasm32"))]
pub fn screenshot(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use paper_render::{Gpu, Renderer};
    const SIZE: [u32; 2] = [1280, 720];

    let viewer = viewer::Viewer::default();
    let geometry = viewer.fixture.geometry();
    let overlay = viewer.overlay();
    let gpu = pollster::block_on(Gpu::headless())?;
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let image = renderer.render_to_image(&gpu, &viewer.scene(&geometry, &overlay), SIZE)?;
    image.save_png(path)?;
    Ok(())
}

/// Tells the user about a problem: on the terminal, or in the browser console.
fn report(message: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("paperplane: {message}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::error_1(&message.into());
}

/// Entry point in the browser.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| report(&info.to_string())));
    if let Err(error) = run() {
        report(&format!("cannot start: {error}"));
    }
}
