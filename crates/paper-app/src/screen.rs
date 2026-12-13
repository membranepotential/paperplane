//! The contract between the shell and its screens: what the shell hands a
//! screen each frame, and what the screen hands back.
//!
//! The shell owns the window, the top bar, the layout and the camera's
//! controls. A screen owns its panels and what the 3D view shows: it
//! returns the paper, where it lies, lines and marks on it, and the camera
//! it wants. The README's section "Screens" describes the contract in full;
//! this module is its types.
//!
//! Three screens exist: `fold_stage` (the Fold and Shape steps),
//! `throw_stage` (the Throw step) and `gallery` (the start screen). The
//! first two get a [`ScreenFrame`] and return a [`ScreenOutput`]; the
//! gallery covers the 3D view, so it gets a [`GalleryFrame`] and returns
//! [`gallery::Shown`](crate::gallery::Shown).

use std::sync::Arc;

use egui::{Pos2, Rect, Response};
use glam::DVec4;
use paper_fold::PlaneGeometry;
use paper_geom::DVec3;
use paper_render::{Camera, Exaggeration, PlacedPlane, Pose, ViewRect};

use crate::gallery::Item;
use crate::pictures::Pictures;
use crate::state::Step;
use crate::ui::pen::Pen;
use crate::ui::widgets::Tab;
use crate::view::Orbit;

/// The longest time step a screen is told, in seconds. See [`ScreenFrame::dt`].
pub const MAX_DT: f64 = 0.1;

/// Where a screen lays the flat paper of the Fold step: this spot on the
/// floor, at height 0.
///
/// The Fold step takes place at the workbench (`Setting::Workbench` of
/// `paper-render`). The shell shows the floor around this spot on the
/// bench's cutting mat: it moves the paper, the ghost, the lines, the marks
/// and the camera a screen returns by the same distance, and hands the
/// screen a projection in the screen's own frame. A screen therefore lays
/// paper on the floor and finds it with `Ray::hit_plane` at height 0 in
/// every step, and need not know where the bench stands.
pub const WORK_SPOT: DVec3 = DVec3::new(1.2, 0.0, 0.0);

/// One frame for a screen whose panels have tabs of type `T` on a phone.
#[derive(Debug)]
pub struct ScreenFrame<'a, T: Tab> {
    pub areas: Areas<T>,
    pub view: &'a ViewInput,
    /// Seconds since the last frame, at most [`MAX_DT`]. The window draws
    /// only when something changes, so the real time since the last frame
    /// can be minutes: after an idle period, or when a browser tab comes
    /// back. An animation that adds `dt` therefore never jumps; it stands
    /// still while nothing is drawn. A screen that needs the real time must
    /// not take it from here.
    pub dt: f64,
}

/// The places of the layout a screen fills.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Areas<T: Tab> {
    /// No bar stands at the bottom (D116): a screen puts its tools and
    /// what it has to say over the view or into its panels.
    pub panels: PanelAreas<T>,
    /// The screen's place in the top bar, wide enough for as many buttons
    /// as the screen's `TOP_BAR_BUTTONS` says. The shell has drawn the bar.
    /// Fill it with `widgets::row` and `widgets::icon_button`.
    pub top_bar: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelAreas<T: Tab> {
    /// Wide layout: a panel on each side. The screen draws both with
    /// `widgets::panel`.
    Sides { left: Rect, right: Rect },
    /// Narrow layout: the content of tab `tab` of the sheet, inside the
    /// sheet the shell has drawn. `None` while the sheet is closed. The
    /// screen draws it with `widgets::panel_body`.
    Sheet { tab: T, body: Option<Rect> },
}

/// The 3D view in this frame.
#[derive(Debug)]
pub struct ViewInput {
    /// Pointer input on the free part of the view: drags, clicks, hover.
    /// The shell turns its orbit camera with it unless the screen returns
    /// [`Pointer::Screen`].
    pub response: Response,
    /// The free part of the view, in points: no panel or bar covers it.
    pub rect: Rect,
    pub projection: Projection,
    /// Physical pixels per point.
    pub pixels_per_point: f32,
}

impl ViewInput {
    /// [`Projection::to_screen`].
    pub fn to_screen(&self, point: DVec3) -> Option<Pos2> {
        self.projection.to_screen(point)
    }

    /// [`Projection::ray`].
    pub fn ray(&self, pos: Pos2) -> Ray {
        self.projection.ray(pos)
    }
}

/// How the world appears in the window: the camera of the picture now on
/// screen. It is the camera of the frame before this one, because the
/// screen chooses this frame's camera only when it returns. For finding
/// what the pointer touches that is the right one: the player aims at the
/// picture they see.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projection {
    pub camera: Camera,
    /// Where the camera's picture is fitted, in the whole window.
    pub view_rect: ViewRect,
    /// The whole window, in points: the surface the renderer draws on.
    pub screen: Rect,
}

impl Projection {
    fn aspect(&self) -> f64 {
        f64::from(self.screen.width() / self.screen.height())
    }

    /// Where a world point appears in the window, in points. `None` behind
    /// the camera.
    pub fn to_screen(&self, point: DVec3) -> Option<Pos2> {
        let ndc = self.camera.to_ndc_in(point, self.view_rect, self.aspect())?;
        let x = (ndc.x + 1.0) / 2.0 * f64::from(self.screen.width());
        let y = (1.0 - ndc.y) / 2.0 * f64::from(self.screen.height());
        Some(self.screen.min + egui::vec2(x as f32, y as f32))
    }

    /// The line of sight through the window position `pos` (points): every
    /// world point on it appears at `pos`.
    pub fn ray(&self, pos: Pos2) -> Ray {
        let at = pos - self.screen.min;
        let x = f64::from(at.x / self.screen.width()) * 2.0 - 1.0;
        let y = 1.0 - f64::from(at.y / self.screen.height()) * 2.0;
        let inverse = self.camera.view_projection_in(self.view_rect, self.aspect()).inverse();
        // Depth runs from 1 at the near plane to 0 at infinity.
        let unproject = |depth: f64| {
            let point = inverse * DVec4::new(x, y, depth, 1.0);
            point.truncate() / point.w
        };
        let (near, far) = (unproject(1.0), unproject(0.5));
        Ray { origin: near, direction: (far - near).normalize() }
    }
}

/// A half line in the world frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    pub origin: DVec3,
    /// A unit vector.
    pub direction: DVec3,
}

impl Ray {
    /// Where the ray meets the plane through `point` with normal `normal`,
    /// such as the sheet on the floor. `None` if it runs beside the plane
    /// or away from it.
    pub fn hit_plane(&self, point: DVec3, normal: DVec3) -> Option<DVec3> {
        let toward = self.direction.dot(normal);
        let distance = (point - self.origin).dot(normal) / toward;
        (toward.abs() > f64::EPSILON && distance >= 0.0).then(|| self.origin + self.direction * distance)
    }
}

/// What a screen hands back to the shell.
#[derive(Debug, Clone)]
pub struct ScreenOutput {
    /// What the 3D view shows in the hall.
    pub scene: SceneContent,
    pub camera: CameraRequest,
    /// Who used this frame's pointer input on the view.
    pub pointer: Pointer,
    /// True while something on the screen moves by itself: a fold being
    /// animated, a plane in flight, a replay playing. The shell then draws
    /// the next frame at once. False lets the window sleep until the next
    /// input, so return true only while it is needed.
    pub animating: bool,
    /// A change of screen the player asked for through this screen.
    pub request: Option<Request>,
}

impl ScreenOutput {
    /// A still picture that leaves the pointer to the camera.
    pub fn new(scene: SceneContent, camera: CameraRequest) -> Self {
        ScreenOutput { scene, camera, pointer: Pointer::Camera, animating: false, request: None }
    }
}

/// The scene content of one frame. The hall is always there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneContent {
    /// The paper: the plane, or the sheet at some stage of folding it. A
    /// screen may show a geometry it owns, such as a frame of a fold
    /// animation that it computed for this frame.
    pub paper: Option<Placed>,
    /// A flap shown where a fold would put it.
    pub ghost: Option<Ghost>,
    /// Lines in the world: fold previews, the outline of a facet that is in
    /// the way, the trail of a flight, force arrows.
    pub lines: Vec<SceneLine>,
    /// Dots on world points: landmarks and the snap target.
    pub marks: Vec<Mark>,
}

impl SceneContent {
    /// Adds the path through `points` as lines of `pen`.
    pub fn polyline(&mut self, points: &[DVec3], pen: Pen) {
        self.lines.extend(points.windows(2).map(|pair| SceneLine { from: pair[0], to: pair[1], pen }));
    }

    /// Adds the closed outline through `points`.
    pub fn outline(&mut self, points: &[DVec3], pen: Pen) {
        self.polyline(points, pen);
        if let (Some(&first), Some(&last)) = (points.first(), points.last()) {
            self.lines.push(SceneLine { from: last, to: first, pen });
        }
    }

    /// Adds an arrow from `from` to `to`, such as a force. Its head lies
    /// flat to an eye at `eye`; use `frame.view.projection.camera.eye`.
    pub fn arrow(&mut self, from: DVec3, to: DVec3, pen: Pen, eye: DVec3) {
        let shaft = to - from;
        let side = shaft.cross(eye - to).normalize_or_zero();
        self.lines.push(SceneLine { from, to, pen });
        for sign in [-1.0, 1.0] {
            let barb = to - shaft * ARROW_HEAD + side * sign * shaft.length() * ARROW_HEAD / 2.0;
            self.lines.push(SceneLine { from: to, to: barb, pen });
        }
    }
}

/// The head of an arrow as a fraction of its length.
const ARROW_HEAD: f64 = 0.2;

/// A paper geometry at a place in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Shared, so that a screen hands over the plane's geometry without
    /// copying it, and one it just computed with `Arc::new`.
    pub geometry: Arc<PlaneGeometry>,
    pub pose: Pose,
}

/// How many times thicker than real every paper is drawn, so its edges show.
const EXAGGERATION: f64 = 4.0;

impl Placed {
    /// The paper as the renderer takes it. Every picture of the program
    /// draws paper with the same thickness.
    pub fn for_renderer(&self) -> PlacedPlane<'_> {
        PlacedPlane {
            geometry: &self.geometry,
            pose: self.pose,
            exaggeration: Exaggeration::new(EXAGGERATION).unwrap_or(Exaggeration::NONE),
        }
    }
}

/// A flap shown as a ghost where a fold would put it (D18 "Preview before
/// commit").
#[derive(Debug, Clone, PartialEq)]
pub struct Ghost {
    /// The outline of each piece of the flap in the world frame. Each must
    /// be convex, as the facets of a packet are.
    pub polygons: Vec<Vec<DVec3>>,
    pub tone: GhostTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GhostTone {
    /// The fold can be made.
    Allowed,
    /// The fold is refused: drawn in `mountain` red.
    Refused,
}

/// A straight line in the world frame, metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneLine {
    pub from: DVec3,
    pub to: DVec3,
    pub pen: Pen,
}

/// A dot on a world point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub at: DVec3,
    pub kind: MarkKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKind {
    /// A point the pointer can snap to: a sheet corner, a crease end.
    Landmark,
    /// The landmark the pointer has snapped to: a `marker` dot.
    SnapTarget,
}

/// The camera a screen wants for this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraRequest {
    /// The shell's orbit camera: it frames the orbit's subject, and the
    /// player turns, zooms and moves it. The player's changes last while
    /// the same step stays open, also when the subject moves, so an orbit
    /// around a flying plane follows it at the angle the player chose.
    Orbit(Orbit),
    /// [`CameraRequest::Orbit`], started anew: the shell first forgets the
    /// player's turn, zoom and move, so this frame shows the orbit exactly
    /// as the screen asks for it. A screen returns it in the one frame in
    /// which it cuts to another subject, such as from the flying plane back
    /// to the hand that aims, and `Orbit` from the next frame on. The
    /// pointer does not turn the camera in a frame that returns it.
    OrbitAnew(Orbit),
    /// A camera the screen places itself, such as a side view of a flight.
    /// The player cannot turn it.
    Set(Camera),
}

/// Where the main button went down in this frame, if it did.
///
/// A frame can hold a press and the moves after it: a slow frame, or a
/// quick flick. The press counts where it happened, not where the pointer
/// is at the frame's end, which is what egui's `interact_pos` gives. With
/// the end position a press on a small target, such as the head of the
/// throw arrow or a dot of the Shape step, missed it, and the drag turned
/// the camera instead.
pub fn pressed_at(input: &egui::InputState) -> Option<Pos2> {
    let from_events = input.events.iter().find_map(|event| match event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } => Some(*pos),
        _ => None,
    });
    from_events.or_else(|| input.pointer.interact_pos().filter(|_| input.pointer.primary_pressed()))
}

/// Who uses the pointer on the 3D view in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pointer {
    /// The shell: a drag turns the orbit camera, two fingers and the wheel
    /// zoom and move it.
    #[default]
    Camera,
    /// The screen, for example to drag a corner of the sheet. The shell
    /// leaves the camera alone in this frame.
    Screen,
}

/// A change of screen that a screen asks the shell for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Open a step. Throw opens only for a plane that folds and shapes.
    GoTo(Step),
    /// Open the plane gallery.
    OpenGallery,
}

/// One frame for the plane gallery.
#[derive(Debug)]
pub struct GalleryFrame<'a> {
    /// Everything below the top bar, inside the safe area. The shell has
    /// covered it with paper.
    pub area: Rect,
    /// Pictures of planes, rendered by the shell on request.
    pub pictures: &'a Pictures,
    /// As [`ScreenFrame::dt`].
    pub dt: f64,
    /// The program can end itself, so the start screen offers "Quit
    /// Paperplane": natively, not in the browser (D87).
    pub quit: bool,
}

/// A plane the player chose to take into work: a plane of the gallery or
/// a saved one, and where it opens (D86). The shell replaces the plane in
/// work by it, after asking if the plane in work has unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenPlane {
    pub item: Item,
    pub at: Destination,
}

/// Where a plane opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    /// The Fold step at step 0: the bare sheet, to walk through the plane's
    /// steps one by one. The shell says so to the Fold screen with
    /// `FoldState::start_at_the_sheet`.
    FoldFromStart,
    /// A step with the finished plane: Fold with every step folded, Shape,
    /// or Throw. Throw opens only for a plane that folds and shapes; for
    /// another the Fold step opens.
    Step(Step),
}

#[cfg(test)]
mod tests {
    use paper_geom::Angle;

    use super::*;

    fn projection() -> Projection {
        Projection {
            camera: Camera {
                eye: DVec3::new(-1.0, 1.4, 0.6),
                target: DVec3::new(1.2, 0.0, 0.0),
                fov_y: Angle::from_degrees(40.0),
            },
            view_rect: ViewRect::new(glam::DVec2::new(0.2, 0.1), glam::DVec2::new(0.8, 0.9)).expect("inside"),
            screen: Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 600.0)),
        }
    }

    #[test]
    fn the_camera_target_appears_in_the_middle_of_the_view_rect() {
        let projection = projection();
        let middle = projection.to_screen(projection.camera.target).expect("in front");
        assert!((middle - Pos2::new(500.0, 300.0)).length() < 1e-3, "{middle:?}");
    }

    /// A screen finds the point of the sheet under the pointer with a ray.
    #[test]
    fn a_ray_through_a_screen_position_hits_the_point_shown_there() {
        let projection = projection();
        let on_floor = DVec3::new(1.4, 0.0, -0.2);
        let shown = projection.to_screen(on_floor).expect("in front");
        let hit = projection.ray(shown).hit_plane(DVec3::ZERO, DVec3::Y).expect("the ray points at the floor");
        assert!((hit - on_floor).length() < 1e-6, "{hit}");
        let sky = projection.ray(Pos2::new(500.0, 0.0));
        assert_eq!(sky.hit_plane(DVec3::new(0.0, 50.0, 0.0), DVec3::Y).is_some(), sky.direction.y > 0.0);
    }

    #[test]
    fn outlines_close_and_arrows_have_a_head() {
        let mut scene = SceneContent::default();
        let square = [DVec3::ZERO, DVec3::X, DVec3::X + DVec3::Z, DVec3::Z];
        scene.outline(&square, Pen::PROBLEM);
        assert_eq!(scene.lines.len(), 4);
        assert_eq!(scene.lines[3].to, DVec3::ZERO);
        scene.arrow(DVec3::ZERO, DVec3::Y, Pen::INK, DVec3::new(0.0, 0.5, 3.0));
        assert_eq!(scene.lines.len(), 7);
        let barb = scene.lines[5].to;
        assert!(barb.y < 1.0 && barb.x.abs() > 0.0 && barb.z.abs() < 1e-9, "the head lies flat to the eye: {barb}");
    }
}
