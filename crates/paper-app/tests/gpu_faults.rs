//! What the window does when the GPU goes away, on this machine's GPU and
//! without a window: the device is destroyed, as a driver reset does; the
//! window's rule (`graphics::faults`) says to connect anew; a new device
//! and renderer draw the same picture as before, text and pictures of the
//! gallery included. The window's own part, the surface, needs a window and
//! is checked in the browser (`web-tests/tests/gpu-faults.spec.ts`).
//!
//! Runs on the default backend and, with `WGPU_BACKEND=gl`, on OpenGL. A
//! machine without a GPU skips it.

use paper_app::core::{Core, FrameInput};
use paper_app::graphics::faults::{self, Reaction, Streak};
use paper_app::pictures::PictureTextures;
use paper_app::state::App;
use paper_render::{FrameOutcome, Gpu, ImageError, RenderError, Renderer, RgbaImage};

const SIZE: [u32; 2] = [960, 640];

/// What the window holds on the GPU, here without a surface.
struct Drawing {
    gpu: Gpu,
    renderer: Renderer,
    pictures: PictureTextures,
}

impl Drawing {
    fn connect() -> Option<Drawing> {
        let gpu = pollster::block_on(Gpu::headless()).ok()?;
        let renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
        Some(Drawing { gpu, renderer, pictures: PictureTextures::default() })
    }
}

/// Draws frames as the window does, a picture of the gallery after each,
/// until no picture waits. Returns the last frame, or the renderer's error.
fn draw(core: &mut Core, drawing: &mut Drawing, time: &mut f64) -> Result<RgbaImage, RenderError> {
    for _ in 0..40 {
        *time += 1.0 / 60.0;
        let raw = egui::RawInput { time: Some(*time), ..Default::default() };
        let frame = core.frame(FrameInput { raw, size: SIZE, scale: 1.0, dt: 1.0 / 60.0, touch: false });
        let Drawing { gpu, renderer, pictures } = drawing;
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
    let Some(mut drawing) = Drawing::connect() else {
        eprintln!("no GPU here: skipped");
        return;
    };
    let mut core = Core::new(App::start());
    let mut time = 0.0;
    let before = draw(&mut core, &mut drawing, &mut time).expect("the GPU draws");

    drawing.gpu.destroy();
    let lost = draw(&mut core, &mut drawing, &mut time).map(|_| FrameOutcome::Drawn);
    assert!(matches!(lost, Err(RenderError::DeviceLost { .. })), "{lost:?}");
    let (streak, reaction) = faults::react(Streak::default(), &lost);
    assert_eq!(reaction, Reaction::Reconnect);

    // What the window does: everything on the GPU goes, the core stays and
    // learns of the new GPU once it is there.
    drop(drawing);
    let mut drawing = Drawing::connect().expect("the GPU connects again");
    core.gpu_replaced();
    let after = draw(&mut core, &mut drawing, &mut time).expect("the new GPU draws");
    let (_, reaction) = faults::react(streak, &Ok(FrameOutcome::Drawn));
    assert_eq!(reaction, Reaction::Rest);
    let differ = differing(&before, &after);
    assert!(differ < 0.001, "{:.2} % of the picture differs: text or pictures are missing", differ * 100.0);
}
