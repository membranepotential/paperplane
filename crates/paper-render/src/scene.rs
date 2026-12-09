//! What to draw: plain data that the caller builds every frame. The GPU state
//! that draws it lives in [`crate::Renderer`].

use paper_fold::PlaneGeometry;
use paper_geom::{DQuat, DVec3};

use crate::Camera;

/// Everything one frame shows. The hall is always drawn.
#[derive(Debug, Clone, Copy)]
pub struct Scene<'a> {
    pub camera: Camera,
    pub plane: Option<PlacedPlane<'a>>,
    /// Drawn after the scene, as thin lines of constant pixel width.
    pub overlay: &'a [OverlayLine],
}

/// A folded plane at a place in the world.
#[derive(Debug, Clone, Copy)]
pub struct PlacedPlane<'a> {
    pub geometry: &'a PlaneGeometry,
    pub pose: Pose,
    pub exaggeration: Exaggeration,
}

/// A rigid motion from the plane frame to the world frame: first rotate, then
/// move. The world frame is the one of `paper-flight`: `+X` down the hall,
/// `+Y` up, `+Z` to the thrower's right, the floor at `Y = 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// A unit quaternion.
    pub rotation: DQuat,
    pub translation: DVec3,
}

impl Pose {
    /// The plane frame moved to `translation`, axes parallel to the world's.
    pub fn at(translation: DVec3) -> Self {
        Pose { rotation: DQuat::IDENTITY, translation }
    }

    pub fn transform_point(&self, point: DVec3) -> DVec3 {
        self.rotation * point + self.translation
    }
}

/// How many times thicker than the real paper the sheet is drawn. At true
/// scale, 0.1 mm is invisible on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exaggeration(f64);

impl Exaggeration {
    /// True thickness.
    pub const NONE: Exaggeration = Exaggeration(1.0);

    /// `None` unless `factor` is finite and at least 1. Thinner than real
    /// would let the faces of neighbouring layers swap places.
    pub fn new(factor: f64) -> Option<Self> {
        (factor.is_finite() && factor >= 1.0).then_some(Exaggeration(factor))
    }

    pub fn factor(self) -> f64 {
        self.0
    }
}

/// One straight segment of the overlay: trails, force arrows, fold lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayLine {
    /// World frame, metres.
    pub from: DVec3,
    pub to: DVec3,
    pub colour: Colour,
    /// Width on screen in physical pixels.
    pub width: f64,
}

/// A linear-light RGB colour. Components are 0 to 1 for surfaces; light and
/// emissive colours may go above 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colour {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Colour {
    /// Converts an 8-bit sRGB colour, as colour pickers show it.
    pub fn from_srgb8(r: u8, g: u8, b: u8) -> Self {
        let linear = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        Colour { r: linear(r), g: linear(g), b: linear(b) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exaggeration_rejects_thinner_than_real() {
        assert!(Exaggeration::new(0.5).is_none());
        assert!(Exaggeration::new(f64::NAN).is_none());
        assert_eq!(Exaggeration::new(4.0).map(Exaggeration::factor), Some(4.0));
    }

    #[test]
    fn srgb_white_and_black_are_linear_white_and_black() {
        assert_eq!(Colour::from_srgb8(255, 255, 255), Colour { r: 1.0, g: 1.0, b: 1.0 });
        assert_eq!(Colour::from_srgb8(0, 0, 0), Colour { r: 0.0, g: 0.0, b: 0.0 });
        assert!((Colour::from_srgb8(188, 188, 188).r - 0.5).abs() < 0.01);
    }
}

/// Where the scene takes place. The renderer keeps it until it changes:
/// [`Renderer::set_setting`](crate::Renderer::set_setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Setting {
    /// The empty hall; a flat packet lies on the floor.
    #[default]
    Hall,
    /// The hall with a workbench behind the throw line: a green cutting mat
    /// with a grid on a birch table, under a warm lamp. For the Fold step.
    Workbench,
}

impl Setting {
    /// Where a flat packet lies: the middle of the cutting mat's upper face,
    /// in the world frame, with the mat's long side along `X`. `None` in the
    /// hall, which leaves the spot on the floor to the caller.
    pub fn work_surface(self) -> Option<DVec3> {
        match self {
            Setting::Hall => None,
            Setting::Workbench => Some(crate::hall::BENCH.mat_top()),
        }
    }
}
