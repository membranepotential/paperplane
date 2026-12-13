//! The force arrows (D115): weight, lift and drag, drawn on the plane in
//! flight and in the replay, each with its size in times the weight. The
//! forces are `paper-flight`'s ([`paper_flight::Forces`]); this module only
//! places them: where each arrow starts, how long it is, and its label.

use egui::{Align2, Pos2, Rect, Ui};
use paper_flight::Forces;
use paper_geom::DVec3;

use super::text;
use crate::screen::{SceneContent, SceneLine};
use crate::ui::pen::Pen;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;

/// The longest arrow, in lengths of the weight's arrow. A larger force is
/// drawn this long, with a gap in its shaft, and its label keeps its value.
const LONGEST: f64 = 3.0;
/// Below this share of the weight the air's force has no point of action
/// worth drawing: it would be the quotient of two small numbers. Lift and
/// drag then start at the centre of mass.
const SMALL_AIR: f64 = 0.05;
/// The gap in the shaft of a cut arrow, as shares of its length: just
/// before its head, which takes the last fifth.
const CUT: (f64, f64) = (0.68, 0.74);
/// Points of paper around the text of a label.
const TAG_MARGIN: f32 = 2.0;

/// The three forces of D115.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Force {
    Weight,
    Lift,
    Drag,
}

impl Force {
    /// The pens of D115: the weight in `ink`, lift dashed in `valley`, drag
    /// dash-dot in `mountain`, so the dashes tell them apart without colour.
    fn pen(self) -> Pen {
        match self {
            Force::Weight => Pen::INK,
            Force::Lift => Pen::VALLEY,
            Force::Drag => Pen::MOUNTAIN,
        }
    }

    fn test_name(self) -> &'static str {
        match self {
            Force::Weight => "forces-weight",
            Force::Lift => "forces-lift",
            Force::Drag => "forces-drag",
        }
    }
}

/// One arrow in the hall, world frame, metres.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ForceArrow {
    pub(super) force: Force,
    pub(super) from: DVec3,
    pub(super) to: DVec3,
    /// Longer than [`LONGEST`] weights: drawn at that length with a gap.
    pub(super) cut: bool,
    /// The force in times the weight, as the label gives it.
    pub(super) times_weight: f64,
}

/// The arrows of `forces` on a plane whose centre of mass is at `centre`:
/// the weight's arrow `length` metres long, the plane's nose to tail, lift
/// and drag at their ratio to it. Lift and drag start where the air's force
/// acts, at most `reach` metres from the centre of mass, so they stay on
/// the plane.
pub(super) fn arrows(forces: &Forces, centre: DVec3, length: f64, reach: f64) -> [ForceArrow; 3] {
    let weight = forces.weight().length();
    let per_newton = if weight > 0.0 { length / weight } else { 0.0 };
    let acts_at = forces
        .acts_at()
        .filter(|_| forces.air().length() >= SMALL_AIR * weight)
        .map_or(DVec3::ZERO, |offset| offset.clamp_length_max(reach));
    let arrow = |force: Force, vector: DVec3, from: DVec3| {
        let times_weight = if weight > 0.0 { vector.length() / weight } else { 0.0 };
        let cut = times_weight > LONGEST;
        let drawn = if cut { vector * (LONGEST / times_weight) } else { vector };
        ForceArrow { force, from, to: from + drawn * per_newton, cut, times_weight }
    };
    [
        arrow(Force::Weight, forces.weight(), centre),
        arrow(Force::Lift, forces.lift(), centre + acts_at),
        arrow(Force::Drag, forces.drag(), centre + acts_at),
    ]
}

/// Adds `arrows` to the scene, their heads flat to an eye at `eye`.
pub(super) fn draw(scene: &mut SceneContent, arrows: &[ForceArrow], eye: DVec3) {
    for arrow in arrows {
        let pen = arrow.force.pen();
        let first = scene.lines.len();
        scene.arrow(arrow.from, arrow.to, pen, eye);
        if arrow.cut {
            // `SceneContent::arrow` lays its shaft first: it becomes two
            // pieces with the gap between them.
            let at = |share: f64| arrow.from.lerp(arrow.to, share);
            scene.lines[first] = SceneLine { from: arrow.from, to: at(CUT.0), pen };
            scene.lines.insert(first + 1, SceneLine { from: at(CUT.1), to: arrow.to, pen });
        }
    }
}

/// The labels of `arrows` at their heads, over the view `view`: in the
/// arrow's colour on a tag of paper, so they read over the hall. `to_screen`
/// places a point of the hall on the screen. Test names `forces-weight`,
/// `forces-lift`, `forces-drag`.
pub(super) fn labels(ui: &Ui, view: Rect, arrows: &[ForceArrow], to_screen: impl Fn(DVec3) -> Option<Pos2>) {
    let painter = ui.painter().with_clip_rect(view);
    let font = egui::FontId::proportional(theme::TEXT_SMALL);
    for arrow in arrows {
        let Some(at) = to_screen(arrow.to).filter(|at| view.contains(*at)) else { continue };
        let colour = arrow.force.pen().colour();
        let galley = painter.layout_no_wrap(text::force_label(arrow.force, arrow.times_weight), font.clone(), colour);
        let text = Align2::CENTER_CENTER.anchor_size(at, galley.size());
        let tag = text.expand(TAG_MARGIN);
        painter.rect_filled(tag, TAG_MARGIN, theme::PAPER);
        painter.galley(text.min, galley, colour);
        registry::record_rect(ui, TestId::new(arrow.force.test_name()), tag);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use paper_flight::{AeroParams, Environment, FlightModel, Loaded, RigidState, ThrowParams};
    use paper_fold::Preset;
    use paper_geom::{Angle, DVec3};

    use super::*;

    fn forces_of(speed: f64, elevation: f64) -> (Forces, RigidState) {
        let program = Preset::ClassicDart.program();
        let plane = Arc::new(paper_fold::shape(&paper_fold::fold(&program).unwrap(), &program.shape).unwrap());
        let model = FlightModel::new(&plane).unwrap();
        let throw = ThrowParams { speed, elevation: Angle::from_degrees(elevation), ..ThrowParams::default() };
        let state = throw.release();
        (paper_flight::forces(Loaded::Stiff(&model), &state, &Environment::default(), &AeroParams::default()), state)
    }

    /// D115: lengths in units of the weight's arrow, lift and drag from
    /// one point, the weight's from the centre of mass, straight down.
    #[test]
    fn the_arrows_are_as_long_as_the_forces_in_weights() {
        let (forces, state) = forces_of(8.0, 0.0);
        let [weight, lift, drag] = arrows(&forces, state.position, 0.3, 0.15);
        assert_eq!(weight.from, state.position);
        assert!((weight.to - weight.from - DVec3::new(0.0, -0.3, 0.0)).length() < 1e-12);
        assert_eq!(lift.from, drag.from);
        assert!((lift.from - state.position).length() <= 0.15 + 1e-12);
        let ratio = |arrow: &ForceArrow| (arrow.to - arrow.from).length() / 0.3;
        assert!((ratio(&lift) - forces.lift().length() / forces.weight().length()).abs() < 1e-9);
        assert!((ratio(&drag) - drag.times_weight).abs() < 1e-9);
        assert!(!lift.cut && !drag.cut);
    }

    /// D115: a force beyond three weights is drawn three weights long, cut,
    /// and its label keeps its value.
    #[test]
    fn a_hard_throw_cuts_the_lift_and_keeps_its_value() {
        let (forces, state) = forces_of(30.0, 0.0);
        let [_, lift, _] = arrows(&forces, state.position, 0.3, 0.15);
        assert!(lift.times_weight > LONGEST, "{}", lift.times_weight);
        assert!(lift.cut);
        assert!(((lift.to - lift.from).length() - LONGEST * 0.3).abs() < 1e-9);
        let label = text::force_label(Force::Lift, lift.times_weight);
        assert_eq!(label, format!("Lift {:.1}×", lift.times_weight));
        let mut scene = SceneContent::default();
        draw(&mut scene, &[lift], DVec3::new(0.0, 0.0, 5.0));
        assert_eq!(scene.lines.len(), 4, "two pieces of shaft and two barbs");
    }
}
