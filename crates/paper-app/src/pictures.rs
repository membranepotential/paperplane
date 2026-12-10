//! Pictures of planes for the gallery: a screen asks for one, the shell
//! renders it with the real renderer into a texture on the GPU, and egui
//! shows that texture. Nothing is read back, so it works the same natively
//! and in the browser (WebGPU and WebGL2).
//!
//! The steps, with the type that carries each:
//!
//! 1. While a frame is drawn, the screen calls [`Pictures::get`] for every
//!    picture it shows: a [`Slot`] (where the picture appears), its size in
//!    points and the [`PictureScene`] to render. It gets the picture the
//!    shell rendered last for that slot, or [`PictureState::Pending`].
//! 2. At the end of the frame the core hands the shell a [`PictureWork`]:
//!    at most one [`PictureJob`], so that pictures never hold up a frame
//!    for long, and the textures that no slot shows any more.
//! 3. The shell frees those, renders the job with [`PictureTextures`] and
//!    answers with `Core::picture_ready`. From the next frame on, `get`
//!    returns the new picture.
//!
//! A slot is rendered again when its scene or its size in pixels changes,
//! for example when the player turns the large picture of the gallery or
//! the pixel ratio changes. Until the new picture is ready the old one is
//! shown, so nothing flickers.

use std::cell::RefCell;
use std::sync::Arc;

use egui::{TextureId, Vec2};
use paper_render::{Camera, Setting};

use crate::plane::Origin;
use crate::screen::Placed;

/// The largest side of a picture in pixels. A larger request is scaled
/// down as a whole, so the picture keeps its shape; the renderer also
/// keeps every side within what the GPU supports.
const MAX_SIDE: f32 = 2048.0;

/// Where a picture appears. Each slot has at most one texture, which a new
/// scene of the same size is rendered into again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The picture on the card of a plane.
    Card(Origin),
    /// The large picture of the plane a player looks at closely.
    Large,
    /// The small pictures beside it, counted by the screen.
    Small(usize),
}

/// What a picture shows: the paper in a setting, seen by `camera`. Without
/// paper it shows the empty setting.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureScene {
    pub paper: Option<Placed>,
    pub camera: Camera,
    pub setting: Setting,
}

impl PictureScene {
    /// True if both scenes show the same picture. The paper counts as the
    /// same only if it is the same shared geometry: comparing every panel
    /// each frame would cost more than rendering a picture too often.
    fn same(&self, other: &PictureScene) -> bool {
        let paper = match (&self.paper, &other.paper) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a.geometry, &b.geometry) && a.pose == b.pose,
            (None, None) => true,
            _ => false,
        };
        paper && self.camera == other.camera && self.setting == other.setting
    }

    /// The scene as the renderer takes it.
    pub fn for_renderer(&self) -> paper_render::Scene<'_> {
        paper_render::Scene { camera: self.camera, plane: self.paper.as_ref().map(Placed::for_renderer), overlay: &[] }
    }
}

/// A picture for the shell to render.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureJob {
    pub slot: Slot,
    pub scene: PictureScene,
    /// Width and height in physical pixels.
    pub pixels: [u32; 2],
    /// The slot's texture, if it has one of this size: render into it.
    /// Otherwise the shell makes a new texture.
    pub into: Option<TextureId>,
}

/// What the shell does for the pictures after a frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PictureWork {
    /// The one picture to render now, if any is missing or out of date.
    pub job: Option<PictureJob>,
    /// Textures no slot shows any more. The frame just drawn does not show
    /// them either, so the shell frees them after drawing it.
    pub free: Vec<TextureId>,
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
}

/// A picture the shell has rendered.
#[derive(Debug)]
struct Shown {
    slot: Slot,
    texture: TextureId,
    pixels: [u32; 2],
    scene: PictureScene,
}

/// A picture asked for in this frame.
#[derive(Debug)]
struct Wanted {
    slot: Slot,
    pixels: [u32; 2],
    scene: PictureScene,
}

/// The pictures the shell has rendered, and those asked for in this frame.
#[derive(Debug, Default)]
pub struct Pictures {
    shown: Vec<Shown>,
    /// Filled through `&self` while the screen draws, in the order asked:
    /// the first missing picture is rendered first.
    wanted: RefCell<Vec<Wanted>>,
    /// Textures replaced by a new size, to free after the next frame.
    replaced: Vec<TextureId>,
    /// How many pictures asked for in the last frame were missing or out
    /// of date.
    waiting: usize,
    pixels_per_point: f32,
}

impl Pictures {
    /// The picture in `slot` at `size` points, showing `scene`. If the
    /// shell has rendered none of this scene and size, this asks for one,
    /// and returns the slot's older picture until the new one is ready.
    pub fn get(&self, slot: Slot, size: Vec2, scene: PictureScene) -> PictureState {
        let pixels = pixels(size, self.pixels_per_point);
        let mut wanted = self.wanted.borrow_mut();
        // A slot drawn twice in one frame keeps its first request.
        if !wanted.iter().any(|wanted| wanted.slot == slot) {
            wanted.push(Wanted { slot, pixels, scene });
        }
        match self.shown.iter().find(|shown| shown.slot == slot) {
            Some(shown) => PictureState::Ready(Picture { texture: shown.texture, size }),
            None => PictureState::Pending,
        }
    }

    /// How many pictures the last frame asked for that are missing or out of date.
    pub fn waiting(&self) -> usize {
        self.waiting
    }

    /// Starts a frame drawn at `pixels_per_point`.
    pub(crate) fn begin(&mut self, pixels_per_point: f32) {
        self.pixels_per_point = pixels_per_point;
        self.wanted.get_mut().clear();
    }

    /// Ends a frame: what the shell must do for the pictures.
    pub(crate) fn take_work(&mut self) -> PictureWork {
        let wanted = std::mem::take(self.wanted.get_mut());
        let mut free = std::mem::take(&mut self.replaced);
        let (kept, unused): (Vec<Shown>, Vec<Shown>) =
            std::mem::take(&mut self.shown).into_iter().partition(|shown| wanted.iter().any(|w| w.slot == shown.slot));
        free.extend(unused.into_iter().map(|shown| shown.texture));
        self.shown = kept;

        let mut outdated = wanted.into_iter().filter_map(|wanted| {
            let shown = self.shown.iter().find(|shown| shown.slot == wanted.slot);
            let current = shown.is_some_and(|shown| shown.pixels == wanted.pixels && shown.scene.same(&wanted.scene));
            (!current).then(|| {
                let into = shown.filter(|shown| shown.pixels == wanted.pixels).map(|shown| shown.texture);
                PictureJob { slot: wanted.slot, scene: wanted.scene, pixels: wanted.pixels, into }
            })
        });
        let job = outdated.next();
        self.waiting = usize::from(job.is_some()) + outdated.count();
        PictureWork { job, free }
    }

    /// Takes the picture the shell rendered for `job` into `texture`.
    pub(crate) fn ready(&mut self, job: PictureJob, texture: TextureId) {
        let PictureJob { slot, scene, pixels, .. } = job;
        let shown = Shown { slot, texture, pixels, scene };
        match self.shown.iter_mut().find(|shown| shown.slot == slot) {
            Some(old) => {
                if old.texture != texture {
                    self.replaced.push(old.texture);
                }
                *old = shown;
            }
            None => self.shown.push(shown),
        }
    }
}

/// The size in physical pixels of a picture of `size` points.
fn pixels(size: Vec2, pixels_per_point: f32) -> [u32; 2] {
    let pixels = size * pixels_per_point;
    let largest = pixels.max_elem();
    let pixels = if largest > MAX_SIDE { pixels * (MAX_SIDE / largest) } else { pixels };
    let pixels = pixels.round().max(Vec2::splat(1.0));
    [pixels.x as u32, pixels.y as u32]
}

/// The textures of the pictures, kept by a shell that has a GPU: the window
/// and the headless runner. The core never sees them, only their ids.
#[derive(Default)]
pub struct PictureTextures {
    textures: Vec<paper_render::SceneTexture>,
}

impl std::fmt::Debug for PictureTextures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.textures.iter().map(|texture| texture.id())).finish()
    }
}

impl PictureTextures {
    /// Frees the textures no slot shows any more.
    pub fn free(&mut self, renderer: &mut paper_render::Renderer, ids: &[TextureId]) {
        let (gone, kept): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.textures).into_iter().partition(|texture| ids.contains(&texture.id()));
        self.textures = kept;
        gone.into_iter().for_each(|texture| renderer.free_scene_texture(texture));
    }

    /// Renders `job` and returns the texture that holds the picture. Call
    /// it after the frame is drawn: the next frame shows the picture.
    pub fn render(
        &mut self,
        gpu: &paper_render::Gpu,
        renderer: &mut paper_render::Renderer,
        job: &PictureJob,
    ) -> TextureId {
        let index = match job.into.and_then(|id| self.textures.iter().position(|texture| texture.id() == id)) {
            Some(index) => index,
            None => {
                self.textures.push(renderer.create_scene_texture(gpu, job.pixels));
                self.textures.len() - 1
            }
        };
        // The setting holds until changed; the shell sets the window's own
        // before it draws the next frame.
        renderer.set_setting(job.scene.setting);
        renderer
            .render_to_texture(gpu, &job.scene.for_renderer(), &self.textures[index])
            .expect("the GPU draws the picture");
        self.textures[index].id()
    }

    /// Carries out the work of one frame: frees, then renders the job.
    /// Returns the job with its texture, for `Core::picture_ready`.
    pub fn apply(
        &mut self,
        gpu: &paper_render::Gpu,
        renderer: &mut paper_render::Renderer,
        work: PictureWork,
    ) -> Option<(PictureJob, TextureId)> {
        self.free(renderer, &work.free);
        work.job.map(|job| {
            let texture = self.render(gpu, renderer, &job);
            (job, texture)
        })
    }
}

#[cfg(test)]
mod tests {
    use paper_geom::{Angle, DVec3};
    use paper_render::Pose;

    use super::*;
    use crate::plane::Plane;

    fn scene(plane: &Plane, eye: DVec3) -> PictureScene {
        let geometry = Arc::clone(plane.flat().expect("a sheet lies flat"));
        let camera = Camera { eye, target: DVec3::ZERO, fov_y: Angle::from_degrees(40.0) };
        PictureScene { paper: Some(Placed { geometry, pose: Pose::at(DVec3::ZERO) }), camera, setting: Setting::Hall }
    }

    /// A shell that answers every job with a texture of its own, as the
    /// window does after each frame. Returns what it was asked to free.
    struct Shell {
        next: u64,
    }

    impl Shell {
        fn answer(&mut self, pictures: &mut Pictures) -> (Option<PictureJob>, Vec<TextureId>) {
            let work = pictures.take_work();
            if let Some(job) = &work.job {
                let texture = job.into.unwrap_or_else(|| {
                    self.next += 1;
                    TextureId::User(self.next)
                });
                pictures.ready(job.clone(), texture);
            }
            (work.job, work.free)
        }
    }

    const SIZE: Vec2 = Vec2::new(100.0, 60.0);

    #[test]
    fn one_picture_is_rendered_per_frame_in_the_order_asked() {
        let plane = Plane::new(Origin::BlankSheet);
        let mut pictures = Pictures::default();
        let mut shell = Shell { next: 0 };
        let slots = [Slot::Large, Slot::Small(0), Slot::Small(1)];
        let mut rendered = Vec::new();
        for _ in 0..5 {
            pictures.begin(2.0);
            for slot in slots {
                pictures.get(slot, SIZE, scene(&plane, DVec3::new(-1.0, 1.0, 0.0)));
            }
            if let (Some(job), _) = shell.answer(&mut pictures) {
                assert_eq!(job.pixels, [200, 120], "rendered at the screen's pixel ratio");
                rendered.push(job.slot);
            }
        }
        assert_eq!(rendered, slots, "one per frame, the first asked first, and none twice");
        assert_eq!(pictures.waiting(), 0);
        pictures.begin(2.0);
        assert!(matches!(
            pictures.get(Slot::Large, SIZE, scene(&plane, DVec3::new(-1.0, 1.0, 0.0))),
            PictureState::Ready(_)
        ));
    }

    #[test]
    fn a_picture_no_longer_shown_is_freed() {
        let plane = Plane::new(Origin::BlankSheet);
        let mut pictures = Pictures::default();
        let mut shell = Shell { next: 0 };
        for _ in 0..2 {
            pictures.begin(1.0);
            pictures.get(Slot::Large, SIZE, scene(&plane, DVec3::X));
            pictures.get(Slot::Small(0), SIZE, scene(&plane, DVec3::X));
            shell.answer(&mut pictures);
        }
        pictures.begin(1.0);
        let PictureState::Ready(large) = pictures.get(Slot::Large, SIZE, scene(&plane, DVec3::X)) else {
            panic!("rendered in the first two frames")
        };
        let (_, free) = shell.answer(&mut pictures);
        assert_eq!(free.len(), 1, "the small picture was not asked for");
        assert_ne!(free[0], large.texture);
        pictures.begin(1.0);
        let (_, free) = shell.answer(&mut pictures);
        assert_eq!(free, vec![large.texture], "nothing shown, nothing kept");
    }

    #[test]
    fn a_new_scene_renders_into_the_same_texture_and_a_new_size_replaces_it() {
        let plane = Plane::new(Origin::BlankSheet);
        let mut pictures = Pictures::default();
        let mut shell = Shell { next: 0 };
        pictures.begin(1.0);
        pictures.get(Slot::Large, SIZE, scene(&plane, DVec3::X));
        let (Some(first), _) = shell.answer(&mut pictures) else { panic!("rendered") };
        assert_eq!(first.into, None, "a new texture");

        // Turned: the same size, so the same texture; the old picture shows until then.
        pictures.begin(1.0);
        let shown = pictures.get(Slot::Large, SIZE, scene(&plane, DVec3::Z));
        let (Some(turned), _) = shell.answer(&mut pictures) else { panic!("rendered again") };
        let PictureState::Ready(old) = shown else { panic!("the old picture shows meanwhile") };
        assert_eq!(turned.into, Some(old.texture));

        // The same scene again is not rendered again.
        pictures.begin(1.0);
        pictures.get(Slot::Large, SIZE, scene(&plane, DVec3::Z));
        assert_eq!(shell.answer(&mut pictures), (None, vec![]));

        // Another plane: rendered again.
        let other = Plane::new(Origin::BlankSheet);
        pictures.begin(1.0);
        pictures.get(Slot::Large, SIZE, scene(&other, DVec3::Z));
        assert!(shell.answer(&mut pictures).0.is_some(), "another geometry is another picture");

        // A new pixel ratio: a new texture, and the old one is freed once the new one shows.
        pictures.begin(2.0);
        pictures.get(Slot::Large, SIZE, scene(&other, DVec3::Z));
        let (Some(sharper), free) = shell.answer(&mut pictures) else { panic!("rendered at the new ratio") };
        assert_eq!((sharper.pixels, sharper.into, free.len()), ([200, 120], None, 0));
        pictures.begin(2.0);
        pictures.get(Slot::Large, SIZE, scene(&other, DVec3::Z));
        assert_eq!(shell.answer(&mut pictures), (None, vec![old.texture]));
    }

    #[test]
    fn a_huge_picture_keeps_its_shape() {
        assert_eq!(pixels(Vec2::new(4000.0, 1000.0), 2.0), [2048, 512]);
        assert_eq!(pixels(Vec2::new(0.1, 10.0), 1.0), [1, 10]);
    }
}
