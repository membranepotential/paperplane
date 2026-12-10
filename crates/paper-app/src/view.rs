//! The shell's orbit camera: it frames what a screen asks it to frame, and
//! the player turns, zooms and moves it.
//!
//! The camera is derived every frame from two things: the screen's
//! [`Orbit`] (what to look at, and from where), and the player's changes
//! since the step opened ([`ViewOffset`]). A new window size or a new
//! subject therefore frames the object again by itself, and the player's
//! turn and zoom carry over.

use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DVec3};
use paper_render::{Camera, OrbitCamera, Pose};

/// Vertical field of view of the orbit camera.
pub const FIELD_OF_VIEW: Angle = Angle::from_degrees(40.0);
/// Turning speed of a drag, per point.
const RADIANS_PER_POINT: f64 = 0.008;
/// Zoom per point of wheel scrolling: one wheel notch of 50 points moves 10 % closer.
const ZOOM_PER_SCROLL_POINT: f64 = 0.997_895;
/// Limits of the player's zoom, relative to the framing.
const ZOOM_RANGE: (f64, f64) = (0.25, 6.0);

/// A sphere around an object, in the world frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub centre: DVec3,
    pub radius: f64,
}

impl Bounds {
    /// The sphere around the box of `geometry`'s corners, placed at `pose`.
    /// `None` for a geometry without panels.
    pub fn of(geometry: &PlaneGeometry, pose: Pose) -> Option<Bounds> {
        let mut points = geometry.panels().iter().flat_map(|panel| panel.outline().iter().copied());
        let first = points.next()?;
        let (min, max) = points.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
        Some(Bounds { centre: pose.transform_point((min + max) / 2.0), radius: (max - min).length() / 2.0 })
    }
}

/// What a screen asks the shell's orbit camera to do: look at `subject` from
/// a direction, from far enough to see it whole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    pub subject: Bounds,
    /// Where the eye stands around the subject: at 0° behind it, looking
    /// down the hall along `+X`; a positive angle moves the eye toward `+Z`,
    /// the thrower's right.
    pub yaw: Angle,
    /// How high the eye stands above the subject, as an angle: positive
    /// looks down on it.
    pub pitch: Angle,
    /// The distance, as a multiple of the one that fits the subject exactly
    /// into the free part of the view. Above 1 leaves room around it.
    pub room: f64,
}

impl Orbit {
    /// The camera position that shows the subject in a view `aspect` times
    /// as wide as high.
    pub fn framing(&self, aspect: f64) -> Framing {
        let fit = self.subject.radius / narrower_half_angle(aspect).sin();
        Framing { target: self.subject.centre, distance: fit * self.room, yaw: self.yaw, pitch: self.pitch }
    }

    /// The orbit that shows the picture of `camera` in a view `aspect`
    /// times as wide as high, before the player changes it: what
    /// [`Orbit::framing`] undoes. A screen that placed a camera itself
    /// hands the view to the player with it, who then goes on from the
    /// picture they see. `camera` has the orbit camera's field of view.
    pub fn showing(camera: &Camera, aspect: f64) -> Orbit {
        let arm = camera.eye - camera.target;
        let distance = arm.length().max(f64::EPSILON);
        Orbit {
            subject: Bounds { centre: camera.target, radius: distance * narrower_half_angle(aspect).sin() },
            // As `OrbitCamera::eye` places the eye.
            yaw: Angle::from_radians(arm.z.atan2(-arm.x)),
            pitch: Angle::from_radians((arm.y / distance).clamp(-1.0, 1.0).asin()),
            room: 1.0,
        }
    }
}

/// Half the angle the orbit camera sees across the narrower side of a view
/// `aspect` times as wide as high.
fn narrower_half_angle(aspect: f64) -> f64 {
    let half_y = FIELD_OF_VIEW.radians() / 2.0;
    let half_x = (half_y.tan() * aspect.max(f64::EPSILON)).atan();
    half_y.min(half_x)
}

/// The orbit camera before the player's changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    pub target: DVec3,
    pub distance: f64,
    pub yaw: Angle,
    pub pitch: Angle,
}

/// What the player changed about the view since the step opened.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewOffset {
    yaw: f64,
    pitch: f64,
    zoom: f64,
    pan: DVec3,
}

impl Default for ViewOffset {
    fn default() -> Self {
        ViewOffset { yaw: 0.0, pitch: 0.0, zoom: 1.0, pan: DVec3::ZERO }
    }
}

impl ViewOffset {
    pub fn orbit_camera(&self, framing: &Framing) -> OrbitCamera {
        let mut orbit = OrbitCamera::new(
            framing.target + self.pan,
            framing.distance * self.zoom,
            Angle::from_radians(framing.yaw.radians() + self.yaw),
            Angle::from_radians(framing.pitch.radians() + self.pitch),
        );
        orbit.fov_y = FIELD_OF_VIEW;
        orbit
    }

    pub fn camera(&self, framing: &Framing) -> Camera {
        self.orbit_camera(framing).camera()
    }

    /// Turns the view by a drag of `drag` points: right turns the eye
    /// left around the object, down lifts it. A drag by no number does
    /// nothing.
    pub fn turn(&mut self, framing: &Framing, drag: [f64; 2]) {
        if !drag.iter().all(|points| points.is_finite()) {
            return;
        }
        self.yaw -= drag[0] * RADIANS_PER_POINT;
        let pitch = framing.pitch.radians() + self.pitch + drag[1] * RADIANS_PER_POINT;
        let clamped = pitch.clamp(OrbitCamera::MIN_PITCH.radians(), OrbitCamera::MAX_PITCH.radians());
        self.pitch = clamped - framing.pitch.radians();
    }

    /// Multiplies the distance by `factor`: below 1 moves closer.
    pub fn zoom(&mut self, factor: f64) {
        if factor.is_finite() && factor > 0.0 {
            self.zoom = (self.zoom * factor).clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        }
    }

    /// Zooms by a wheel scroll of `points`: scrolling up (positive) moves closer.
    pub fn scroll(&mut self, points: f64) {
        self.zoom(ZOOM_PER_SCROLL_POINT.powf(points));
    }

    /// Moves the view so that the scene follows a drag of `drag` points in a
    /// view `view_height` points high, along the axes of the picture (which
    /// the orbit camera gives without dividing by a length that can be
    /// zero). A drag by no number does nothing.
    pub fn pan(&mut self, framing: &Framing, drag: [f64; 2], view_height: f64) {
        if !drag.iter().all(|points| points.is_finite()) {
            return;
        }
        let orbit = self.orbit_camera(framing);
        let metres_per_point = 2.0 * orbit.distance() * (orbit.fov_y.radians() / 2.0).tan() / view_height.max(1.0);
        self.pan += (-orbit.right() * drag[0] + orbit.up() * drag[1]) * metres_per_point;
    }
}

#[cfg(test)]
mod tests {
    use paper_render::ViewRect;

    use super::*;
    use crate::plane::{Origin, Plane};

    fn orbit(subject: Bounds) -> Orbit {
        Orbit { subject, yaw: Angle::from_degrees(-38.0), pitch: Angle::from_degrees(22.0), room: 1.2 }
    }

    const SPHERE: Bounds = Bounds { centre: DVec3::new(1.2, 0.7, 0.0), radius: 0.18 };

    /// A sheet on the floor fits the view at a phone's and at a desktop's
    /// shape: every corner lands inside the picture.
    #[test]
    fn an_orbit_frames_its_whole_subject_at_any_aspect() {
        let plane = Plane::new(Origin::BlankSheet);
        let flat = plane.flat().expect("lies flat");
        let pose = Pose::at(DVec3::new(1.2, 0.002, 0.0));
        let subject = Bounds::of(flat, pose).expect("a sheet has corners");
        let looking_down =
            Orbit { subject, yaw: Angle::from_degrees(0.0), pitch: Angle::from_degrees(58.0), room: 1.2 };
        for aspect in [390.0 / 500.0, 16.0 / 9.0, 3.0] {
            let camera = ViewOffset::default().camera(&looking_down.framing(aspect));
            for panel in flat.panels() {
                for &corner in panel.outline() {
                    let ndc = camera.to_ndc_in(pose.transform_point(corner), ViewRect::FULL, aspect);
                    let ndc = ndc.expect("in front of the camera");
                    assert!(ndc.x.abs() < 0.95 && ndc.y.abs() < 0.95, "corner at {ndc} for aspect {aspect}");
                }
            }
        }
    }

    /// A camera a screen placed itself, such as one that follows a flight,
    /// becomes an orbit that shows the same picture, at any shape of view.
    #[test]
    fn an_orbit_can_take_over_the_picture_of_any_camera() {
        let camera =
            Camera { eye: DVec3::new(-2.1, 2.6, -1.4), target: DVec3::new(3.0, 1.1, 0.4), fov_y: FIELD_OF_VIEW };
        for aspect in [390.0 / 500.0, 16.0 / 9.0, 3.0] {
            let orbit = Orbit::showing(&camera, aspect);
            let shown = ViewOffset::default().camera(&orbit.framing(aspect));
            assert!(shown.eye.distance(camera.eye) < 1e-9 && shown.target.distance(camera.target) < 1e-9, "{shown:?}");
            assert_eq!(shown.fov_y, camera.fov_y);
        }
    }

    #[test]
    fn turning_stops_at_the_pitch_limits_without_storing_more() {
        let framing = orbit(SPHERE).framing(1.0);
        let mut offset = ViewOffset::default();
        offset.turn(&framing, [0.0, 1e6]);
        offset.turn(&framing, [0.0, -10.0]);
        let pitch = framing.pitch.radians() + offset.pitch;
        assert!(pitch < OrbitCamera::MAX_PITCH.radians(), "a drag back moves at once");
    }

    #[test]
    fn panning_moves_the_target_across_the_screen() {
        let framing = orbit(SPHERE).framing(1.0);
        let mut offset = ViewOffset::default();
        let before = offset.camera(&framing);
        offset.pan(&framing, [100.0, 0.0], 500.0);
        let after = offset.camera(&framing);
        // A drag to the right pulls the scene right, so the old target moves right on screen.
        let screen = after.to_ndc_in(before.target, ViewRect::FULL, 1.0).expect("in front");
        assert!(screen.x > 0.0, "{screen}");
    }

    /// No gesture turns the camera to NaN or to a view without "up". Many
    /// random turns, zooms, pans and wheel scrolls, also by no number,
    /// around subjects above, on and below the floor: the eye is finite and
    /// above the floor, and the picture's right, up and line of sight are
    /// unit vectors at right angles to each other.
    #[test]
    fn no_gesture_breaks_the_camera() {
        use crate::throw_stage::settings::Dice;

        fn assert_sound(orbit: &OrbitCamera, gesture: &str) {
            let camera = orbit.camera();
            assert!(camera.eye.is_finite() && camera.target.is_finite() && camera.view().is_finite(), "{gesture}");
            assert!(camera.eye.y > 0.0, "{gesture}: the eye at {} is below the floor", camera.eye);
            let sight = (camera.target - camera.eye) / orbit.distance();
            let axes = [orbit.right(), orbit.up(), sight];
            for (i, a) in axes.iter().enumerate() {
                assert!((a.length() - 1.0).abs() < 1e-9, "{gesture}: {a} is no unit vector");
                for b in &axes[i + 1..] {
                    assert!(a.dot(*b).abs() < 1e-9, "{gesture}: {a} and {b} are not at right angles");
                }
            }
        }

        let mut dice = Dice::seeded(1);
        let mut spread = |scale: f64| dice.spread() * scale;
        for _ in 0..300 {
            let centre = DVec3::new(spread(20.0), spread(2.0), spread(5.0));
            let subject = Bounds { centre, radius: 0.01 + spread(0.5).abs() };
            let pitch = Angle::from_degrees(spread(120.0));
            let orbit =
                Orbit { subject, yaw: Angle::from_degrees(spread(360.0)), pitch, room: 1.0 + spread(3.0).abs() };
            let framing = orbit.framing(0.2 + spread(3.0).abs());
            let mut offset = ViewOffset::default();
            for _ in 0..60 {
                let drag = match spread(1.0) {
                    share if share.abs() > 0.97 => [f64::NAN, f64::INFINITY],
                    _ => [spread(600.0), spread(600.0)],
                };
                let gesture = match spread(4.0).abs() as u8 {
                    0 => {
                        offset.turn(&framing, drag);
                        "turn"
                    }
                    1 => {
                        offset.pan(&framing, drag, 1.0 + spread(900.0).abs());
                        "pan"
                    }
                    2 => {
                        offset.zoom(2_f64.powf(spread(6.0)));
                        "zoom"
                    }
                    _ => {
                        offset.scroll(drag[0] * 5.0);
                        "scroll"
                    }
                };
                assert_sound(&offset.orbit_camera(&framing), gesture);
            }
        }
    }

    /// The player's turn carries over when the subject moves, as it does
    /// for a camera that follows a flying plane.
    #[test]
    fn the_offset_follows_a_moving_subject() {
        let mut offset = ViewOffset::default();
        offset.turn(&orbit(SPHERE).framing(1.0), [50.0, 0.0]);
        let moved = Bounds { centre: SPHERE.centre + DVec3::X * 5.0, ..SPHERE };
        let (here, there) = (offset.camera(&orbit(SPHERE).framing(1.0)), offset.camera(&orbit(moved).framing(1.0)));
        assert!((there.eye - here.eye - DVec3::X * 5.0).length() < 1e-9);
    }
}
