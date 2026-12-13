//! The force arrows (D115): weight, lift and drag, drawn on the plane in
//! flight and in the replay, each with its size in times the weight. The
//! forces are `paper-flight`'s ([`paper_flight::Forces`]); this module only
//! places them: where each arrow starts, how long it is, and its label.

use egui::{Pos2, Rect, Ui, Vec2};
use paper_flight::Forces;
use paper_geom::DVec3;

use super::text;
use crate::screen::{Placed, SceneContent, SceneLine};
use crate::ui::pen::Pen;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;

/// The longest arrow, in lengths of the weight's arrow. A larger force is
/// drawn this long, with a gap in its shaft, and its label keeps its value.
const LONGEST: f64 = 3.0;
/// The gap in the shaft of a cut arrow, as shares of its length: just
/// before its head, which takes the last fifth.
const CUT: (f64, f64) = (0.68, 0.74);
/// Points of paper around the text of a label.
const TAG_MARGIN: f32 = 2.0;
/// Points between a label and what it keeps clear of: the edge of the
/// view, the tools, the panels, the plane and the other labels.
const CLEAR: f32 = 4.0;
/// The places along an arrow a label tries, from its head back to its
/// start, as shares of its length.
const ALONG: [f32; 11] = [1.0, 0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 0.1, 0.0];
/// The rings of places around an arrow's head a label tries last, each a
/// tag's half width and a gap further out.
const RINGS: usize = 8;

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
    let acts_at = forces.acts_at().map_or(DVec3::ZERO, |offset| offset.clamp_length_max(reach));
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

/// The labels of `arrows` over the view `view`, each in its arrow's colour
/// on a tag of paper. Every arrow that is drawn has its label in sight
/// (review findings H1 and M3 of step A3): at its head where the head lies
/// in the free part of the view, else where the arrow leaves it, beside the
/// shaft; never under a tool, a panel, the hint or a card drawn before it,
/// off the outline of `plane` on the screen and off the other labels.
/// `to_screen` places a point of the hall on the screen. Test names
/// `forces-weight`, `forces-lift`, `forces-drag`.
pub(super) fn labels(
    ui: &Ui,
    view: Rect,
    arrows: &[ForceArrow],
    plane: Option<&Placed>,
    to_screen: impl Fn(DVec3) -> Option<Pos2>,
) {
    let painter = ui.painter().with_clip_rect(view);
    let font = egui::FontId::proportional(theme::TEXT_SMALL);
    let free = view.shrink(CLEAR);
    // What lies over the view: not the view itself, which is a control too.
    let mut taken: Vec<Rect> = registry::drawn_so_far(ui.ctx())
        .into_iter()
        .filter(|rect| rect.intersects(free) && !rect.contains_rect(free))
        .map(|rect| rect.expand(CLEAR))
        .collect();
    if let Some(outline) = plane.and_then(|plane| outline(plane, &to_screen)) {
        taken.push(outline.expand(CLEAR));
    }
    for arrow in arrows {
        let colour = arrow.force.pen().colour();
        let galley = painter.layout_no_wrap(text::force_label(arrow.force, arrow.times_weight), font.clone(), colour);
        let tag = galley.size() + Vec2::splat(2.0 * TAG_MARGIN);
        let Some(tag) = place(arrow, tag, free, &taken, &to_screen) else { continue };
        painter.rect_filled(tag, TAG_MARGIN, theme::PAPER);
        painter.galley(tag.min + Vec2::splat(TAG_MARGIN), galley, colour);
        registry::record_rect(ui, TestId::new(arrow.force.test_name()), tag);
        taken.push(tag.expand(CLEAR));
    }
}

/// Where the tag of `arrow`, `size` points large, goes: the first place
/// from its head back to its start, beyond the point along the arrow or
/// beside it, that lies in `free` and clear of `taken`; for a short arrow
/// whose places all lie on the plane, the first clear place in rings ever
/// further around its head. Where there is none, the place at the head
/// held inside `free`. `None` for an arrow that is not on the screen.
fn place(
    arrow: &ForceArrow,
    size: Vec2,
    free: Rect,
    taken: &[Rect],
    to_screen: impl Fn(DVec3) -> Option<Pos2>,
) -> Option<Rect> {
    let (from, to) = (to_screen(arrow.from)?, to_screen(arrow.to)?);
    let along = (to - from).normalized();
    let along = if along.is_finite() && along != Vec2::ZERO { along } else { Vec2::UP };
    let across = along.rot90();
    // How far a tag's centre stands from the point it labels, in a
    // direction: half its extent that way, and a gap.
    let off = |direction: Vec2| direction * (direction.x.abs() * size.x + direction.y.abs() * size.y) / 2.0;
    let clear = |tag: &Rect| free.contains_rect(*tag) && !taken.iter().any(|rect| rect.intersects(*tag));
    let candidates = ALONG.iter().flat_map(|&share| {
        let at = to_screen(arrow.from.lerp(arrow.to, f64::from(share))).unwrap_or(from + (to - from) * share);
        [along, across, -across, -along].map(|direction| Rect::from_center_size(at + off(direction), size))
    });
    let step = size.max_elem() / 2.0 + CLEAR;
    let rings = (1..=RINGS).flat_map(|ring| {
        (0..8).map(move |eighth| {
            let direction = Vec2::angled(eighth as f32 * std::f32::consts::FRAC_PI_4);
            Rect::from_center_size(to + direction * (step * ring as f32) + off(direction), size)
        })
    });
    let mut candidates = candidates.chain(rings).peekable();
    let first = *candidates.peek()?;
    Some(candidates.find(clear).unwrap_or_else(|| inside(first, free)))
}

/// `tag` moved, as little as it takes, into `free`.
fn inside(tag: Rect, free: Rect) -> Rect {
    let shift = Vec2::new(
        (free.left() - tag.left()).max(0.0) + (free.right() - tag.right()).min(0.0),
        (free.top() - tag.top()).max(0.0) + (free.bottom() - tag.bottom()).min(0.0),
    );
    tag.translate(shift)
}

/// The plane's outline on the screen: the rectangle around its corners.
fn outline(plane: &Placed, to_screen: impl Fn(DVec3) -> Option<Pos2>) -> Option<Rect> {
    let corners = plane.geometry.panels().iter().flat_map(|panel| panel.outline().iter());
    let points: Option<Vec<Pos2>> = corners.map(|corner| to_screen(plane.pose.transform_point(*corner))).collect();
    points.filter(|points| !points.is_empty()).map(|points| Rect::from_points(&points))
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
        assert!((ratio(&drag) - forces.drag().length() / forces.weight().length()).abs() < 1e-9);
        assert!(!lift.cut && !drag.cut);
    }

    /// D115: a force beyond three weights is drawn three weights long, cut,
    /// and its label keeps its value.
    #[test]
    fn a_hard_throw_cuts_the_lift_and_keeps_its_value() {
        let (forces, state) = forces_of(30.0, 0.0);
        let [_, lift, _] = arrows(&forces, state.position, 0.3, 0.15);
        let true_value = forces.lift().length() / forces.weight().length();
        assert!(true_value > LONGEST, "{true_value}");
        assert_eq!(lift.times_weight, true_value, "the label keeps the true value");
        assert!(lift.cut);
        assert!(((lift.to - lift.from).length() - LONGEST * 0.3).abs() < 1e-9);
        let label = text::force_label(Force::Lift, lift.times_weight);
        assert_eq!(label, format!("Lift {true_value:.1}×"));
        let mut scene = SceneContent::default();
        draw(&mut scene, &[lift], DVec3::new(0.0, 0.0, 5.0));
        assert_eq!(scene.lines.len(), 4, "two pieces of shaft and two barbs");
    }
}
