//! Cameras: the view as plain data, and the orbit camera that input drives.

use glam::dcamera::rh::{proj::directx, view::look_at_mat4};
use glam::{DMat4, DVec4};
use paper_geom::{Angle, DVec3};

/// A perspective camera with `+Y` as up. The eye must not lie straight above
/// or below the target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub eye: DVec3,
    pub target: DVec3,
    /// Vertical field of view.
    pub fov_y: Angle,
}

impl Camera {
    /// Distance of the near plane in metres. Small, because the fold screen
    /// looks at a sheet from a few centimetres. The far plane is at infinity.
    pub const NEAR: f64 = 0.01;

    /// World to view space, right-handed, looking along `-Z`.
    pub fn view(&self) -> DMat4 {
        look_at_mat4(self.eye, self.target, DVec3::Y)
    }

    /// View to clip space with reversed depth: the near plane maps to depth 1
    /// and infinity to 0. Floating-point depth then keeps its precision far
    /// down the hall.
    pub fn projection(&self, aspect: f64) -> DMat4 {
        directx::perspective_infinite_reverse(self.fov_y.radians(), aspect, Self::NEAR)
    }

    pub fn view_projection(&self, aspect: f64) -> DMat4 {
        self.projection(aspect) * self.view()
    }

    /// Where a world point lands in normalised device coordinates: `x` and
    /// `y` from -1 to 1 across the screen (`y` up), `z` the depth. `None` if
    /// the point lies behind the near plane.
    pub fn to_ndc(&self, point: DVec3, aspect: f64) -> Option<DVec3> {
        let clip = self.view_projection(aspect) * DVec4::from((point, 1.0));
        (clip.w > Self::NEAR).then(|| clip.truncate() / clip.w)
    }
}

/// A camera that circles a target, driven by drag and pinch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitCamera {
    pub target: DVec3,
    pub fov_y: Angle,
    distance: f64,
    /// Rotation about `+Y` of the direction from the target to the eye. Zero
    /// puts the eye behind the target, on its `-X` side.
    yaw: Angle,
    /// Height of the eye above the target, as an angle. Positive looks down.
    pitch: Angle,
}

impl OrbitCamera {
    pub const MIN_DISTANCE: f64 = 0.1;
    pub const MAX_DISTANCE: f64 = 40.0;
    pub const MIN_PITCH: Angle = Angle::from_degrees(-80.0);
    pub const MAX_PITCH: Angle = Angle::from_degrees(85.0);
    /// The eye stays this far above the floor at `Y = 0`, so that the camera
    /// never looks at the hall from below.
    pub const FLOOR_CLEARANCE: f64 = 0.05;

    pub fn new(target: DVec3, distance: f64, yaw: Angle, pitch: Angle) -> Self {
        let mut camera = OrbitCamera { target, fov_y: Angle::from_degrees(50.0), distance: 1.0, yaw, pitch };
        camera.orbit(Angle::ZERO, Angle::ZERO);
        camera.zoom(distance);
        camera
    }

    pub fn distance(&self) -> f64 {
        self.distance
    }

    /// Turns the eye around the target. Positive `yaw` moves it toward `+Z`
    /// when it looks down the hall, positive `pitch` moves it up.
    pub fn orbit(&mut self, yaw: Angle, pitch: Angle) {
        let full_turn = std::f64::consts::TAU;
        self.yaw = Angle::from_radians((self.yaw.radians() + yaw.radians()).rem_euclid(full_turn));
        let pitch = self.pitch.radians() + pitch.radians();
        self.pitch = Angle::from_radians(pitch.clamp(Self::MIN_PITCH.radians(), Self::MAX_PITCH.radians()));
    }

    /// Multiplies the distance to the target. Below 1 moves closer.
    pub fn zoom(&mut self, factor: f64) {
        if factor.is_finite() && factor > 0.0 {
            self.distance = (self.distance * factor).clamp(Self::MIN_DISTANCE, Self::MAX_DISTANCE);
        }
    }

    pub fn eye(&self) -> DVec3 {
        // Lift the eye just enough to stay above the floor. Derived here, not
        // stored, so the stored pitch comes back when the camera moves away.
        let lowest = ((Self::FLOOR_CLEARANCE - self.target.y) / self.distance).clamp(-1.0, 1.0).asin();
        let pitch = self.pitch.radians().max(lowest);
        let (yaw_sin, yaw_cos) = self.yaw.radians().sin_cos();
        let (pitch_sin, pitch_cos) = pitch.sin_cos();
        self.target + self.distance * DVec3::new(-pitch_cos * yaw_cos, pitch_sin, pitch_cos * yaw_sin)
    }

    pub fn camera(&self) -> Camera {
        Camera { eye: self.eye(), target: self.target, fov_y: self.fov_y }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f64 = 1e-9;

    fn level_camera() -> OrbitCamera {
        OrbitCamera::new(DVec3::new(2.0, 1.5, 0.0), 3.0, Angle::ZERO, Angle::ZERO)
    }

    #[test]
    fn zero_yaw_and_pitch_looks_down_the_hall() {
        let orbit = level_camera();
        assert!(orbit.eye().distance(DVec3::new(-1.0, 1.5, 0.0)) < TOLERANCE);
    }

    #[test]
    fn positive_yaw_moves_the_eye_to_the_right_and_keeps_the_distance() {
        let mut orbit = level_camera();
        orbit.orbit(Angle::from_degrees(90.0), Angle::ZERO);
        assert!(orbit.eye().distance(DVec3::new(2.0, 1.5, 3.0)) < TOLERANCE);
        orbit.orbit(Angle::from_degrees(37.0), Angle::from_degrees(20.0));
        assert!((orbit.eye().distance(orbit.target) - 3.0).abs() < TOLERANCE);
    }

    #[test]
    fn pitch_and_distance_are_clamped() {
        let mut orbit = level_camera();
        orbit.orbit(Angle::ZERO, Angle::from_degrees(200.0));
        let eye = orbit.eye() - orbit.target;
        assert!((eye.y / eye.length() - OrbitCamera::MAX_PITCH.sin()).abs() < TOLERANCE);
        orbit.zoom(1e-6);
        assert_eq!(orbit.distance(), OrbitCamera::MIN_DISTANCE);
        orbit.zoom(1e9);
        assert_eq!(orbit.distance(), OrbitCamera::MAX_DISTANCE);
        orbit.zoom(f64::NAN);
        assert_eq!(orbit.distance(), OrbitCamera::MAX_DISTANCE);
    }

    #[test]
    fn the_eye_stays_above_the_floor() {
        let mut orbit = level_camera();
        orbit.orbit(Angle::ZERO, Angle::from_degrees(-80.0));
        assert!((orbit.eye().y - OrbitCamera::FLOOR_CLEARANCE).abs() < TOLERANCE);
        assert!((orbit.eye().distance(orbit.target) - 3.0).abs() < TOLERANCE);
    }

    #[test]
    fn the_target_projects_to_the_centre_with_reversed_depth() {
        let camera = level_camera().camera();
        let centre = camera.to_ndc(camera.target, 16.0 / 9.0).expect("target is in front");
        assert!(centre.truncate().length() < TOLERANCE);
        let far = camera.to_ndc(camera.target + DVec3::X * 100.0, 16.0 / 9.0).expect("in front");
        assert!(0.0 < far.z && far.z < centre.z && centre.z < 1.0);
        assert!(camera.to_ndc(camera.eye - DVec3::X, 1.0).is_none());
    }

    #[test]
    fn up_and_right_in_the_world_are_up_and_right_on_screen() {
        // Looking down the hall (+X), the thrower's right (+Z) is screen right.
        let camera = level_camera().camera();
        let right = camera.to_ndc(camera.target + DVec3::Z * 0.1, 1.0).expect("in front");
        let up = camera.to_ndc(camera.target + DVec3::Y * 0.1, 1.0).expect("in front");
        assert!(right.x > 0.0 && right.y.abs() < TOLERANCE);
        assert!(up.y > 0.0 && up.x.abs() < TOLERANCE);
    }
}
