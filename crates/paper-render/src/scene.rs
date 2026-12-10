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

/// A translucent copy of a folded plane in the interface's ghost style, such
/// as the place where a flap will lie after a fold. Its colours show on
/// screen as given, like those of an overlay line; the light of the scene
/// only shades its faces a little, so that its shape reads. It casts no
/// shadow and hides nothing: the paper behind it shows through.
#[derive(Debug, Clone, Copy)]
pub struct Ghost<'a> {
    pub plane: PlacedPlane<'a>,
    pub fill: Colour,
    /// The line along its edges and folds, opaque.
    pub outline: Colour,
    /// Of the fill: 0 is invisible, 1 opaque.
    pub opacity: f64,
}

/// How much work the renderer spends on each pixel. The difference shows
/// in the sharpness of the picture, at the edges of the paper and in the
/// width of the shadows' soft edges; the light and the haze are the same
/// (D35).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    /// Shadows filtered over 3 × 3 comparisons and 4× multisampling where
    /// the GPU supports it.
    #[default]
    High,
    /// For weak GPUs, such as integrated graphics in phones and laptops:
    /// the same look for less work. The scene has three quarters of the
    /// width and height (the interface stays sharp) and no multisampling,
    /// and shadows are filtered over 2 × 2 comparisons, so their edges are
    /// a little narrower. Nothing else differs: the light, the haze and the
    /// paper are the same.
    Low,
}

/// The square of depth comparisons a shadow is filtered over (D35). Each
/// comparison mixes four texels, so the wider square softens more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ShadowFilter {
    TwoByTwo,
    ThreeByThree,
}

impl ShadowFilter {
    /// The comparisons along one side of the square, as the shaders read it
    /// from the field `quality` of the frame uniform (`shaders/frame.wesl`).
    pub(crate) fn side(self) -> f32 {
        match self {
            ShadowFilter::TwoByTwo => 2.0,
            ShadowFilter::ThreeByThree => 3.0,
        }
    }
}

impl Quality {
    /// How the shadows are filtered: the plane's and the hall's alike.
    pub(crate) fn shadow_filter(self) -> ShadowFilter {
        match self {
            Quality::High => ShadowFilter::ThreeByThree,
            Quality::Low => ShadowFilter::TwoByTwo,
        }
    }

    /// Whether the scene is multisampled where the GPU supports it.
    pub(crate) fn multisamples(self) -> bool {
        self == Quality::High
    }

    /// The scene's width and height relative to the output's, before the
    /// resolution cap.
    pub(crate) fn scale(self) -> f32 {
        match self {
            Quality::High => 1.0,
            Quality::Low => 0.75,
        }
    }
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
/// It has round caps; a segment whose ends coincide draws a dot as wide as
/// the line, such as a snap mark. Its colour shows on screen as given,
/// unchanged by the light of the scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayLine {
    /// World frame, metres.
    pub from: DVec3,
    pub to: DVec3,
    pub colour: Colour,
    /// Width on screen in physical pixels.
    pub width: f64,
}

/// How a line is broken up along its length. Origami diagrams draw valley
/// folds dashed and mountain folds dash-dotted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinePattern {
    #[default]
    Solid,
    /// Dashes with gaps 0.6 times as long.
    Dashed,
    /// A dash, a gap, a dot, a gap; each gap 0.4 times the dash.
    DashDot,
}

impl LinePattern {
    /// The gap after a dash and whether a dot follows, both relative to the
    /// dash; `None` for a solid line.
    fn gap(self) -> Option<(f64, bool)> {
        match self {
            LinePattern::Solid => None,
            LinePattern::Dashed => Some((0.6, false)),
            LinePattern::DashDot => Some((0.4, true)),
        }
    }
}

impl OverlayLine {
    /// The line broken up into the segments of `pattern`, with dashes about
    /// `dash` metres long. The dashes stretch a little so that the line
    /// starts and ends with a whole dash; a line shorter than two dashes
    /// stays solid, and so does any line when `dash` is not positive.
    pub fn with_pattern(self, pattern: LinePattern, dash: f64) -> Vec<OverlayLine> {
        let length = self.from.distance(self.to);
        let Some((gap, dot)) = pattern.gap() else { return vec![self] };
        if dash.is_nan() || dash <= 0.0 || length < 2.0 * dash {
            return vec![self];
        }
        // Dash, gap, [dot, gap,] repeated, and a last dash.
        let gaps = if dot { 2.0 } else { 1.0 };
        let period = 1.0 + gaps * gap;
        let repeats = ((length / dash - 1.0) / period).round().max(1.0);
        let unit = length / (repeats * period + 1.0);
        let point = |at: f64| self.from.lerp(self.to, at / length);
        let piece = |from: f64, to: f64| OverlayLine { from: point(from), to: point(to), ..self };
        (0..repeats as usize)
            .flat_map(|i| {
                let start = i as f64 * period * unit;
                let dash = piece(start, start + unit);
                let dot_at = start + unit * (1.0 + gap);
                [Some(dash), dot.then(|| piece(dot_at, dot_at))].into_iter().flatten()
            })
            .chain([piece(length - unit, length)])
            .collect()
    }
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

    fn line(length: f64) -> OverlayLine {
        OverlayLine {
            from: DVec3::ZERO,
            to: DVec3::new(length, 0.0, 0.0),
            colour: Colour { r: 1.0, g: 0.0, b: 0.0 },
            width: 2.0,
        }
    }

    #[test]
    fn a_dashed_line_starts_and_ends_with_a_dash_and_keeps_its_style() {
        let original = line(1.0);
        let pieces = original.with_pattern(LinePattern::Dashed, 0.1);
        // 1 m in 0.1 m dashes and 0.06 m gaps: 6.6 periods and a dash,
        // rounded to seven dashes stretched to 0.094 m.
        assert_eq!(pieces.len(), 7);
        assert_eq!(pieces[0].from, original.from);
        assert_eq!(pieces[6].to, original.to);
        assert!(pieces.iter().all(|p| p.colour == original.colour && p.width == original.width));
        let dash = pieces[0].from.distance(pieces[0].to);
        let gap = pieces[0].to.distance(pieces[1].from);
        assert!((gap / dash - 0.6).abs() < 1e-12);
    }

    #[test]
    fn a_dash_dot_line_puts_a_dot_midway_between_dashes() {
        let pieces = line(1.0).with_pattern(LinePattern::DashDot, 0.1);
        let dots: Vec<_> = pieces.iter().filter(|p| p.from == p.to).collect();
        assert_eq!(dots.len(), pieces.len() / 2);
        let middle = (pieces[0].to + pieces[2].from) / 2.0;
        assert!(pieces[1].from.distance(middle) < 1e-12);
    }

    #[test]
    fn short_lines_and_bad_dashes_stay_solid() {
        assert_eq!(line(0.15).with_pattern(LinePattern::Dashed, 0.1), vec![line(0.15)]);
        assert_eq!(line(1.0).with_pattern(LinePattern::DashDot, 0.0), vec![line(1.0)]);
        assert_eq!(line(1.0).with_pattern(LinePattern::Dashed, f64::NAN), vec![line(1.0)]);
        assert_eq!(line(1.0).with_pattern(LinePattern::Solid, 0.1), vec![line(1.0)]);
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
