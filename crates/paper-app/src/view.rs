//! Where each step puts the plane in the hall, and the camera that frames it.
//!
//! The camera is derived every frame: a framing that fits the step's object
//! into the free part of the screen, plus the player's turns, zoom and moves
//! since the step opened. A new window size therefore frames the object
//! again by itself.

use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DVec3};
use paper_render::{Camera, OrbitCamera, Pose};

use crate::state::Step;

/// The flat packet lies on the floor, a little lifted so its exaggerated
/// thickness stays above the boards.
const FOLD_SPOT: DVec3 = DVec3::new(1.2, 0.002, 0.0);
/// The shaped plane hangs at hip height, near where it was folded.
const SHAPE_SPOT: DVec3 = DVec3::new(1.2, 0.7, 0.0);
/// At the throw line, in the thrower's right hand at shoulder height.
const THROW_SPOT: DVec3 = DVec3::new(0.0, 1.5, 0.25);
/// Vertical field of view of every step.
const FIELD_OF_VIEW: Angle = Angle::from_degrees(40.0);
/// How much room the object gets around it: 1 fits it exactly.
const MARGIN: f64 = 1.2;
/// The throw camera stays this many times farther back than a tight fit, so
/// the hall shows ahead of the plane.
const THROW_DISTANCE: f64 = 2.6;
/// Turning speed of a drag, per point.
const RADIANS_PER_POINT: f64 = 0.008;
/// Zoom per point of wheel scrolling: one wheel notch of 50 points moves 10 % closer.
const ZOOM_PER_SCROLL_POINT: f64 = 0.997_895;
/// Limits of the player's zoom, relative to the framing.
const ZOOM_RANGE: (f64, f64) = (0.25, 6.0);
/// The size assumed for a missing object: a sheet of paper.
const DEFAULT_RADIUS: f64 = 0.18;

/// Where the plane of `step` is in the world.
pub fn pose(step: Step) -> Pose {
    Pose::at(match step {
        Step::Fold => FOLD_SPOT,
        Step::Shape => SHAPE_SPOT,
        Step::Throw => THROW_SPOT,
    })
}

/// A sphere around an object, in the world frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub centre: DVec3,
    pub radius: f64,
}

impl Bounds {
    /// The sphere around the box of `geometry`'s corners, placed at `pose`.
    pub fn of(geometry: &PlaneGeometry, pose: Pose) -> Option<Bounds> {
        let mut points = geometry.panels().iter().flat_map(|panel| panel.outline().iter().copied());
        let first = points.next()?;
        let (min, max) = points.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
        Some(Bounds { centre: pose.transform_point((min + max) / 2.0), radius: (max - min).length() / 2.0 })
    }
}

/// The camera a step starts with: a direction and a distance that fits the object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    pub target: DVec3,
    pub distance: f64,
    pub yaw: Angle,
    pub pitch: Angle,
}

impl Framing {
    /// Frames `bounds` for `step` in a view `aspect` times as wide as high.
    pub fn new(step: Step, bounds: Option<Bounds>, aspect: f64) -> Framing {
        let bounds = bounds.unwrap_or(Bounds { centre: pose(step).translation, radius: DEFAULT_RADIUS });
        let half_y = FIELD_OF_VIEW.radians() / 2.0;
        let half_x = (half_y.tan() * aspect.max(f64::EPSILON)).atan();
        let fit = bounds.radius / half_y.min(half_x).sin();
        let (yaw, pitch, distance) = match step {
            // From the near end of the sheet, looking down at it like at a desk.
            Step::Fold => (0.0, 58.0, fit * MARGIN),
            // From the front left, a little above the wings.
            Step::Shape => (-38.0, 22.0, fit * MARGIN),
            // Over the thrower's shoulder, down the hall.
            Step::Throw => (14.0, 9.0, fit * THROW_DISTANCE),
        };
        Framing { target: bounds.centre, distance, yaw: Angle::from_degrees(yaw), pitch: Angle::from_degrees(pitch) }
    }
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
    /// left around the object, down lifts it.
    pub fn turn(&mut self, framing: &Framing, drag: [f64; 2]) {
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
    /// view `view_height` points high.
    pub fn pan(&mut self, framing: &Framing, drag: [f64; 2], view_height: f64) {
        let camera = self.camera(framing);
        let forward = (camera.target - camera.eye).normalize();
        let right = forward.cross(DVec3::Y).normalize();
        let up = right.cross(forward);
        let distance = camera.eye.distance(camera.target);
        let metres_per_point = 2.0 * distance * (camera.fov_y.radians() / 2.0).tan() / view_height.max(1.0);
        self.pan += (-right * drag[0] + up * drag[1]) * metres_per_point;
    }
}

#[cfg(test)]
mod tests {
    use paper_render::ViewRect;

    use super::*;
    use crate::plane::{Origin, Plane};

    /// The sheet on the floor fits the view at a phone's and at a desktop's
    /// shape: every corner lands inside the picture.
    #[test]
    fn the_fold_step_frames_the_whole_sheet_at_any_aspect() {
        let plane = Plane::new(Origin::BlankSheet);
        let flat = plane.flat().expect("lies flat");
        let bounds = Bounds::of(flat, pose(Step::Fold));
        for aspect in [390.0 / 500.0, 16.0 / 9.0, 3.0] {
            let framing = Framing::new(Step::Fold, bounds, aspect);
            let camera = ViewOffset::default().camera(&framing);
            for panel in flat.panels() {
                for &corner in panel.outline() {
                    let ndc = camera.to_ndc_in(pose(Step::Fold).transform_point(corner), ViewRect::FULL, aspect);
                    let ndc = ndc.expect("in front of the camera");
                    assert!(ndc.x.abs() < 0.95 && ndc.y.abs() < 0.95, "corner at {ndc} for aspect {aspect}");
                }
            }
        }
    }

    #[test]
    fn turning_stops_at_the_pitch_limits_without_storing_more() {
        let framing = Framing::new(Step::Shape, None, 1.0);
        let mut offset = ViewOffset::default();
        offset.turn(&framing, [0.0, 1e6]);
        offset.turn(&framing, [0.0, -10.0]);
        let pitch = framing.pitch.radians() + offset.pitch;
        assert!(pitch < OrbitCamera::MAX_PITCH.radians(), "a drag back moves at once");
    }

    #[test]
    fn panning_moves_the_target_across_the_screen() {
        let framing = Framing::new(Step::Shape, None, 1.0);
        let mut offset = ViewOffset::default();
        let before = offset.camera(&framing);
        offset.pan(&framing, [100.0, 0.0], 500.0);
        let after = offset.camera(&framing);
        let moved = after.target - before.target;
        // A drag to the right pulls the scene right, so the target moves left on screen.
        let screen = before.to_ndc_in(after.target, ViewRect::FULL, 1.0).expect("in front");
        assert!(screen.x < 0.0, "{screen}");
        assert!(moved.y.abs() < 1e-9 || moved.length() > 0.0);
    }
}
