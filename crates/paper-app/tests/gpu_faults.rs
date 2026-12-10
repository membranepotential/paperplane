//! What the window does when the GPU goes away, on this machine's GPU and
//! without a window: the device is destroyed, as a driver reset does, and
//! the loss wakes the window at once; the window's rules
//! (`graphics::faults`) say to connect anew; a new device, built by the
//! window's own `Drawing::new`, draws the same picture as before, text and
//! pictures of the gallery included. The window's own part, the surface,
//! needs a window and is checked in the browser
//! (`web-tests/tests/gpu-faults.spec.ts`).
//!
//! Runs on the default backend and, with `WGPU_BACKEND=gl`, on OpenGL. A
//! machine without a GPU skips it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use paper_app::core::{Core, FrameInput};
use paper_app::graphics::Graphics;
use paper_app::graphics::faults::{self, Link, Reaction, Streak};
use paper_app::journal::Recorder;
use paper_app::state::App;
use paper_app::window::Drawing;
use paper_render::{FrameOutcome, Gpu, ImageError, RenderError, Renderer, RgbaImage};

const SIZE: [u32; 2] = [960, 640];

/// What the window holds on a connected GPU, here without a surface.
struct Running {
    gpu: Gpu,
    drawing: Drawing,
}

/// Connects as the window does, or `None` without a GPU.
fn connect(core: &mut Core, replacing: bool) -> Option<Running> {
    let gpu = pollster::block_on(Gpu::headless()).ok()?;
    let graphics = Graphics::from_info(&gpu.adapter_info());
    // Without a journal: the recorder passes every call on.
    let drawing = Drawing::new(&mut Recorder::default(), core, &gpu, Renderer::IMAGE_FORMAT, graphics, replacing);
    Some(Running { gpu, drawing })
}

/// Draws frames as the window does, a picture of the gallery after each,
/// until no picture waits. Returns the last frame, or the renderer's error.
fn draw(core: &mut Core, running: &mut Running, time: &mut f64) -> Result<RgbaImage, RenderError> {
    for _ in 0..40 {
        *time += 1.0 / 60.0;
        let raw = egui::RawInput { time: Some(*time), ..Default::default() };
        let frame = core.frame(FrameInput { raw, size: SIZE, scale: 1.0, dt: 1.0 / 60.0, touch: false });
        let Running { gpu, drawing: Drawing { renderer, pictures } } = running;
        renderer.set_setting(frame.scene.setting);
        let image = match renderer.render_frame_to_image(
            gpu,
            &frame.scene.scene(),
            frame.scene.view_rect,
            SIZE,
            Some(frame.ui),
        ) {
            Ok(image) => image,
            Err(ImageError::Gpu(error)) => return Err(error),
            Err(other) => panic!("the frame reads back: {other}"),
        };
        pictures.free(renderer, &frame.pictures.free);
        let Some(job) = frame.pictures.job else { return Ok(image) };
        let rendered = pictures.render(gpu, renderer, &job);
        core.picture_ready(job, rendered);
    }
    panic!("the gallery's pictures are done within 40 frames")
}

/// The share of bytes that differ between two pictures of the same size.
fn differing(a: &RgbaImage, b: &RgbaImage) -> f64 {
    let pairs = a.pixels().iter().zip(b.pixels());
    pairs.clone().filter(|(a, b)| a.abs_diff(**b) > 8).count() as f64 / pairs.count() as f64
}

#[test]
fn after_a_lost_device_the_program_draws_the_same_picture_on_a_new_one() {
    let mut core = Core::new(App::start());
    let streak = Streak::default();
    let Some(first) = connect(&mut core, false) else {
        eprintln!("no GPU here: skipped");
        return;
    };
    let mut link = Link::default();
    assert!(link.connected(first).is_ok());
    let mut time = 0.0;
    let running = link.running().expect("connected");
    let before = draw(&mut core, running, &mut time).expect("the GPU draws");
    link.after_frame(&Ok(FrameOutcome::Drawn));

    // The loss wakes the window without a frame (`Gpu::on_lost`).
    let running = link.running().expect("connected");
    let woken = Arc::new(AtomicBool::new(false));
    let wake = Arc::clone(&woken);
    running.gpu.on_lost(move || wake.store(true, Ordering::SeqCst));
    running.gpu.destroy();
    assert!(woken.load(Ordering::SeqCst), "the loss wakes the window");
    let lost = draw(&mut core, running, &mut time).map(|_| FrameOutcome::Drawn);
    assert!(matches!(lost, Err(RenderError::DeviceLost { .. })), "{lost:?}");
    let (streak, reaction) = faults::react(streak, core.lightened(), &lost);
    assert_eq!(reaction, Reaction::Reconnect);

    // What the window does: everything on the GPU goes, the core stays and
    // learns of the new GPU once it is there.
    assert!(link.lose());
    assert!(matches!(link, Link::Connecting(reconnects) if reconnects.after_a_loss()));
    let again = connect(&mut core, true).expect("the GPU connects again");
    assert!(link.connected(again).is_ok());
    let after = draw(&mut core, link.running().expect("connected anew"), &mut time).expect("the new GPU draws");
    let drawn = Ok(FrameOutcome::Drawn);
    assert_eq!(faults::react(streak.connected(), core.lightened(), &drawn).1, Reaction::Rest);
    link.after_frame(&drawn);
    assert!(matches!(link, Link::Connected(_, reconnects) if !reconnects.after_a_loss()), "the count starts afresh");
    let differ = differing(&before, &after);
    assert!(differ < 0.001, "{:.2} % of the picture differs: text or pictures are missing", differ * 100.0);
}
