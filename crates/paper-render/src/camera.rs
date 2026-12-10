//! Cameras: the view as plain data, and the orbit camera that input drives.

use glam::dcamera::rh::{proj::directx, view::look_at_mat4};
use glam::{DMat4, DVec2, DVec4};
use paper_geom::{Angle, DVec3};

/// The part of the picture that the camera's view is fitted into, as
/// fractions of the picture's width and height from its top left corner.
///
/// The scene still covers the whole picture. The camera's centre and field of
/// view refer to this rectangle, so an application can frame an object in the
/// space its panels leave free and let the scene continue behind the panels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewRect {
    min: DVec2,
    max: DVec2,
}

impl ViewRect {
    /// The whole picture.
    pub const FULL: ViewRect = ViewRect { min: DVec2::ZERO, max: DVec2::ONE };

    /// `None` unless `min` lies left of and above `max` and both lie within
    /// the picture.
    pub fn new(min: DVec2, max: DVec2) -> Option<Self> {
        let inside = |p: DVec2| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y);
        (inside(min) && inside(max) && min.x < max.x && min.y < max.y).then_some(ViewRect { min, max })
    }

    pub fn min(&self) -> DVec2 {
        self.min
    }

    pub fn max(&self) -> DVec2 {
        self.max
    }

    /// Width over height of the rectangle in a picture of `picture_aspect`.
    pub fn aspect(&self, picture_aspect: f64) -> f64 {
        let size = self.max - self.min;
        picture_aspect * size.x / size.y
    }

    /// Clip space of a camera that fills the picture to clip space of one
    /// that fills this rectangle: scale, then move the centre.
    fn fit(&self) -> DMat4 {
        let size = self.max - self.min;
        let centre = DVec2::new(self.min.x + self.max.x - 1.0, 1.0 - (self.min.y + self.max.y));
        DMat4::from_cols(
            DVec4::new(size.x, 0.0, 0.0, 0.0),
            DVec4::new(0.0, size.y, 0.0, 0.0),
            DVec4::Z,
            DVec4::new(centre.x, centre.y, 0.0, 1.0),
        )
    }
}

/// A perspective camera with `+Y` as up. A camera that looks straight up or
/// down has `+X`, the way down the hall, at the top of its picture; one
/// whose eye is its target looks along `+X`.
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
        let forward = (self.target - self.eye).try_normalize().unwrap_or(DVec3::X);
        // Straight up or down, `+Y` cannot say which way is up in the picture.
        let up = if forward.cross(DVec3::Y).length_squared() < 1e-12 { DVec3::X } else { DVec3::Y };
        look_at_mat4(self.eye, self.eye + forward, up)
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
        self.to_ndc_in(point, ViewRect::FULL, aspect)
    }

    /// World to clip space for a view fitted into `rect` of a picture whose
    /// width over height is `picture_aspect`.
    pub fn view_projection_in(&self, rect: ViewRect, picture_aspect: f64) -> DMat4 {
        rect.fit() * self.view_projection(rect.aspect(picture_aspect))
    }

    /// [`Camera::to_ndc`] for a view fitted into `rect` of the picture.
    pub fn to_ndc_in(&self, point: DVec3, rect: ViewRect, picture_aspect: f64) -> Option<DVec3> {
        let clip = self.view_projection_in(rect, picture_aspect) * DVec4::from((point, 1.0));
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
    fn a_view_rect_moves_the_target_to_its_centre_and_keeps_its_aspect() {
        let camera = level_camera().camera();
        // The right half of a 2:1 picture is a square.
        let rect = ViewRect::new(DVec2::new(0.5, 0.0), DVec2::ONE).expect("valid rect");
        let centre = camera.to_ndc_in(camera.target, rect, 2.0).expect("in front");
        assert!((centre.x - 0.5).abs() < TOLERANCE && centre.y.abs() < TOLERANCE);
        let right = camera.to_ndc_in(camera.target + DVec3::Z * 0.3, rect, 2.0).expect("in front");
        let up = camera.to_ndc_in(camera.target + DVec3::Y * 0.3, rect, 2.0).expect("in front");
        // Equal offsets in the world cover equal pixels: a unit of x spans twice the pixels of y.
        assert!(((right.x - centre.x) * 2.0 - (up.y - centre.y)).abs() < TOLERANCE);
        let full = camera.to_ndc_in(camera.target, ViewRect::FULL, 1.0).expect("in front");
        assert_eq!(Some(full), camera.to_ndc(camera.target, 1.0));
        assert!(ViewRect::new(DVec2::ONE, DVec2::ZERO).is_none());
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
