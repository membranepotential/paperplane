//! Pictures of planes for the gallery: the gallery asks for one, the shell
//! renders it with the real renderer and keeps it as an egui texture.
//!
//! The steps, with the type that carries each:
//!
//! 1. The gallery calls [`Pictures::get`] for a plane, with the size it
//!    wants and the scene to render. It gets [`PictureState::Pending`].
//! 2. The core hands the request to its shell as a [`PictureJob`] in
//!    `FrameOutput::picture_jobs`, once.
//! 3. The shell renders the job and answers with `Core::picture_ready`, or
//!    with `Core::picture_failed` if it cannot render pictures.
//! 4. From the next frame on, `get` returns [`PictureState::Ready`].
//!
//! Rendering needs the GPU, which only the shells have. The browser shell
//! cannot read a rendered picture back yet and answers every job with
//! `picture_failed`; the gallery then shows the plane without a picture.

use std::cell::RefCell;

use egui::{TextureHandle, TextureId, Vec2};
use paper_render::{Camera, RgbaImage};

use crate::plane::Origin;
use crate::screen::Placed;

/// The largest side of a picture in pixels. A gallery shows many small ones.
const MAX_SIDE: f32 = 1024.0;

/// What the picture of a plane shows: the paper in the hall, seen by
/// `camera`. Without paper it shows the empty hall.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureScene {
    pub paper: Option<Placed>,
    pub camera: Camera,
}

/// A picture for the shell to render.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureJob {
    pub origin: Origin,
    pub scene: PictureScene,
    /// Width and height in physical pixels.
    pub pixels: [u32; 2],
}

impl PictureJob {
    /// Renders the picture. Native only: the renderer cannot read a picture
    /// back in the browser.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render(
        &self,
        gpu: &paper_render::Gpu,
        renderer: &mut paper_render::Renderer,
    ) -> Result<RgbaImage, paper_render::ImageError> {
        let scene = paper_render::Scene {
            camera: self.scene.camera,
            plane: self.scene.paper.as_ref().map(Placed::for_renderer),
            overlay: &[],
        };
        // Pictures show the plane in the hall, whatever the window shows.
        renderer.set_setting(paper_render::Setting::Hall);
        renderer.render_to_image(gpu, &scene, self.pixels)
    }
}

/// A finished picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    pub texture: TextureId,
    /// Its size in points.
    pub size: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PictureState {
    Ready(Picture),
    /// Asked for; the shell has not rendered it yet.
    Pending,
    /// This shell cannot render pictures.
    Unavailable,
}

struct Entry {
    origin: Origin,
    shown: Option<(TextureHandle, [u32; 2])>,
    /// The size of the job the shell has not answered yet.
    asked: Option<[u32; 2]>,
    failed: bool,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry")
            .field("origin", &self.origin)
            .field("shown", &self.shown.as_ref().map(|(texture, size)| (texture.id(), size)))
            .field("asked", &self.asked)
            .field("failed", &self.failed)
            .finish()
    }
}

/// The pictures the shell has rendered, and those asked for in this frame.
#[derive(Debug, Default)]
pub struct Pictures {
    entries: Vec<Entry>,
    /// Filled through `&self` while the gallery draws.
    asked: RefCell<Vec<PictureJob>>,
    pixels_per_point: f32,
}

impl Pictures {
    /// The picture of `origin` at `size` points. If the shell has none of
    /// that size, this asks for one: `scene` is called to say what to
    /// render, once per picture. A picture of another size is returned
    /// until the new one is ready, so a resized window does not flicker.
    pub fn get(&self, origin: Origin, size: Vec2, scene: impl FnOnce() -> PictureScene) -> PictureState {
        let pixels = (size * self.pixels_per_point).min(Vec2::splat(MAX_SIDE)).max(Vec2::splat(1.0));
        let pixels = [pixels.x.round() as u32, pixels.y.round() as u32];
        let entry = self.entries.iter().find(|entry| entry.origin == origin);
        let shown = entry.and_then(|entry| entry.shown.as_ref());
        let current = shown.is_some_and(|(_, have)| *have == pixels);
        let failed = entry.is_some_and(|entry| entry.failed);
        let waiting = entry.is_some_and(|entry| entry.asked == Some(pixels))
            || self.asked.borrow().iter().any(|job| job.origin == origin);
        if !current && !failed && !waiting {
            self.asked.borrow_mut().push(PictureJob { origin, scene: scene(), pixels });
        }
        match shown {
            Some((texture, _)) => PictureState::Ready(Picture { texture: texture.id(), size }),
            None if failed => PictureState::Unavailable,
            None => PictureState::Pending,
        }
    }

    /// Starts a frame drawn at `pixels_per_point`.
    pub(crate) fn begin(&mut self, pixels_per_point: f32) {
        self.pixels_per_point = pixels_per_point;
    }

    /// The jobs asked for since the last call, each marked as waiting.
    pub(crate) fn take_jobs(&mut self) -> Vec<PictureJob> {
        let jobs = std::mem::take(self.asked.get_mut());
        for job in &jobs {
            self.entry(job.origin).asked = Some(job.pixels);
        }
        jobs
    }

    pub(crate) fn ready(&mut self, ctx: &egui::Context, origin: Origin, image: &RgbaImage) {
        let size = [image.width() as usize, image.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.pixels());
        let name = format!("picture of {}", origin.id());
        let texture = ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR);
        let entry = self.entry(origin);
        let rendered = [image.width(), image.height()];
        if entry.asked == Some(rendered) {
            entry.asked = None;
        }
        entry.shown = Some((texture, rendered));
    }

    pub(crate) fn failed(&mut self, origin: Origin) {
        let entry = self.entry(origin);
        entry.asked = None;
        entry.failed = true;
    }

    fn entry(&mut self, origin: Origin) -> &mut Entry {
        let index = self.entries.iter().position(|entry| entry.origin == origin).unwrap_or_else(|| {
            self.entries.push(Entry { origin, shown: None, asked: None, failed: false });
            self.entries.len() - 1
        });
        &mut self.entries[index]
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use paper_geom::{Angle, DVec3};
    use paper_render::Pose;

    use super::*;
    use crate::plane::Plane;

    fn scene() -> PictureScene {
        let plane = Plane::new(Origin::BlankSheet);
        let geometry = Arc::clone(plane.flat().expect("a sheet lies flat"));
        let camera = Camera { eye: DVec3::new(-1.0, 1.0, 0.0), target: DVec3::ZERO, fov_y: Angle::from_degrees(40.0) };
        PictureScene { paper: Some(Placed { geometry, pose: Pose::at(DVec3::ZERO) }), camera }
    }

    fn image(width: u32, height: u32) -> RgbaImage {
        RgbaImage::new(width, height, vec![255; (width * height * 4) as usize]).expect("four bytes per pixel")
    }

    #[test]
    fn a_picture_is_asked_for_once_and_shown_when_the_shell_has_rendered_it() {
        let ctx = egui::Context::default();
        let mut pictures = Pictures::default();
        pictures.begin(2.0);
        let size = Vec2::new(100.0, 60.0);
        let sheet = Origin::BlankSheet;
        assert_eq!(pictures.get(sheet, size, scene), PictureState::Pending);
        assert_eq!(pictures.get(sheet, size, || panic!("asked twice in one frame")), PictureState::Pending);
        let jobs = pictures.take_jobs();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].pixels, [200, 120], "the picture is rendered at the screen's pixel density");

        assert_eq!(pictures.get(sheet, size, || panic!("asked again while waiting")), PictureState::Pending);
        assert!(pictures.take_jobs().is_empty());

        pictures.ready(&ctx, sheet, &image(200, 120));
        let PictureState::Ready(picture) = pictures.get(sheet, size, || panic!("asked though ready")) else {
            panic!("the picture is ready")
        };
        assert_eq!(picture.size, size);
    }

    #[test]
    fn another_size_keeps_the_old_picture_until_the_new_one_is_ready() {
        let ctx = egui::Context::default();
        let mut pictures = Pictures::default();
        pictures.begin(1.0);
        let sheet = Origin::BlankSheet;
        pictures.get(sheet, Vec2::new(100.0, 60.0), scene);
        pictures.take_jobs();
        pictures.ready(&ctx, sheet, &image(100, 60));

        let larger = Vec2::new(200.0, 120.0);
        assert!(matches!(pictures.get(sheet, larger, scene), PictureState::Ready(_)));
        assert_eq!(pictures.take_jobs().iter().map(|job| job.pixels).collect::<Vec<_>>(), vec![[200, 120]]);
        pictures.ready(&ctx, sheet, &image(200, 120));
        assert!(matches!(pictures.get(sheet, larger, || panic!("asked though ready")), PictureState::Ready(_)));
    }

    #[test]
    fn a_shell_that_cannot_render_is_asked_only_once() {
        let mut pictures = Pictures::default();
        pictures.begin(1.0);
        let sheet = Origin::BlankSheet;
        pictures.get(sheet, Vec2::splat(64.0), scene);
        pictures.take_jobs();
        pictures.failed(sheet);
        assert_eq!(pictures.get(sheet, Vec2::splat(64.0), || panic!("asked again")), PictureState::Unavailable);
    }
}
