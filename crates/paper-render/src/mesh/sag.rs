//! How far each part of a panel lies from where its panel lies (D94): a
//! panel is one flat piece in the folded geometry, at the height of its
//! thickest place, but the paper rests on the paper under it. Where layers
//! between the panel and its stack's anchor end, the panel steps down by
//! their paper onto the next layer that still lies there ([`Sag`]); so the
//! two walls of a dart's keel touch behind the layers folded in at its
//! nose. Pure geometry in the panel's 2D frame; the faces add it to their
//! pieces, and a riser closes each step ([`super::faces`]).

use paper_fold::Panel;
use paper_geom::{ConvexPolygon, DVec2};

use super::covers::STACK_REACH_LAYERS;
use super::shown::Shown;
use super::stack::StackSpread;
use super::vertex::StackReach;

/// One level of a stack other than a panel's own, as the panel sees it.
#[derive(Debug, Clone, PartialEq)]
struct Level {
    /// From the panel's middle to the level's, along the panel's normal.
    offset: f64,
    /// How much farther the level's far face lies from the panel's near
    /// face as drawn than `offset`: the paper of the two halves and of every
    /// level of the stack between, grown by the factor less one.
    grown: f64,
    /// The paper of this level between the panel and the stack's anchor.
    between: f64,
    /// The layers of this level that lie on the panel: their panels and
    /// outlines.
    layers: Vec<(usize, ConvexPolygon)>,
}

impl Level {
    fn lies_at(&self, point: DVec2) -> bool {
        self.layers.iter().any(|(_, layer)| layer.contains(point))
    }
}

/// How far a panel steps toward its stack's anchor in each part, and how
/// far its stack reaches from it there.
///
/// Only a stack that grows from a height inside its paper steps, such as a
/// keel that grows from the plane of symmetry: there the layers on both
/// sides of the anchor close onto it. A stack that grows from one of its
/// outer faces (a pile on the mat, a wing that hangs on the keel) keeps its
/// panels flat; what is missing under a layer leaves a hollow that the
/// layer closes from outside.
///
/// At a point `q` of a panel that steps, the levels ask for a step: if some
/// level on the anchor's side of the panel lies at `q` (between the panel
/// and the anchor, or beyond the anchor), the panel steps toward the anchor
/// by `factor` times the paper of the levels between it and the farthest
/// such level that do not lie at `q`. Drawn, the paper is `factor` times
/// thicker and gaps keep their width, as in the
/// [`Spread`](super::stack::Spread); so the panels of one column agree and
/// none crosses another. A panel with no paper under it at `q` stays where
/// it is. Within the band of a crease that has a partner panel
/// ([`Sag::holds`]) the panel does not step, so the joint around that
/// crease stays where it is. How far each piece steps in the end, so that
/// no piece sinks into a hollow that paper surrounds, is up to the pieces
/// of the panel together (`piece_steps`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sag {
    /// The levels, nearest to the panel first.
    levels: Vec<Level>,
    /// The strips along the parts of edges with a partner across their
    /// crease, in the panel's frame.
    held: Vec<ConvexPolygon>,
    /// True if the stack grows from a height inside its paper, so that its
    /// layers close onto the anchor where others end.
    closes: bool,
    factor: f64,
    thickness: f64,
    /// 1 if the anchor lies along the panel's normal, -1 against it.
    toward: f64,
}

impl Sag {
    /// The sag of `panel`, of stack `stack`, with the layers `lying` on it
    /// (its covers): their panels, their heights along the stack's normal
    /// and their outlines in the panel's 2D frame. Levels farther away than the covers
    /// reach ([`STACK_REACH_LAYERS`]) are left out: the panel neither steps
    /// over them nor onto them. `held` are the strips where it does not
    /// step.
    pub(super) fn new(
        panel: &Panel,
        stack: &StackSpread,
        lying: &[(usize, f64, ConvexPolygon)],
        held: Vec<ConvexPolygon>,
        shown: &Shown,
        thickness: f64,
    ) -> Self {
        let height = stack.height(panel);
        let sign = stack.normal.dot(panel.normal()).signum();
        let anchor = stack.spread.anchor();
        let (low, high) = (height.min(anchor), height.max(anchor));
        let all = stack.spread.levels();
        let (bottom, top) = (all[0] - thickness / 2.0, all[all.len() - 1] + thickness / 2.0);
        let inside = bottom + thickness / 4.0 < anchor && anchor < top - thickness / 4.0;
        let mut levels: Vec<Level> = stack
            .spread
            .levels()
            .iter()
            .filter(|&&level| (level - height).abs() >= thickness / 4.0)
            .filter(|&&level| (level - height).abs() <= STACK_REACH_LAYERS * thickness)
            .map(|&level| {
                let layers = lying
                    .iter()
                    .filter(|(_, at, _)| (at - level).abs() < thickness / 4.0)
                    .map(|(panel, _, outline)| (*panel, outline.clone()))
                    .collect();
                let (from, to) = ((level - thickness / 2.0).max(low), (level + thickness / 2.0).min(high));
                // A level that only touches the anchor has no paper between,
                // whichever way the heights round.
                let between = if to - from > thickness * 1e-6 { to - from } else { 0.0 };
                let inside = all.iter().filter(|&&other| {
                    let (near, far) = (height.min(level), height.max(level));
                    near + thickness / 4.0 < other && other < far - thickness / 4.0
                });
                let grown = (shown.factor() - 1.0) * thickness * (1 + inside.count()) as f64;
                Level { offset: sign * (level - height), grown, between, layers }
            })
            .filter(|level| level.between > 0.0 || !level.layers.is_empty())
            .collect();
        levels.sort_by(|a, b| a.offset.abs().total_cmp(&b.offset.abs()));
        let toward = if anchor < height { -sign } else { sign };
        Sag { levels, held, closes: inside, factor: shown.factor(), thickness, toward }
    }

    /// True if the stack grows from a height inside its paper, so that its
    /// layers close onto the anchor where others end.
    pub(super) fn closes(&self) -> bool {
        self.closes
    }

    /// 1 if the panel steps along its normal, -1 if against it.
    pub(super) fn toward(&self) -> f64 {
        self.toward
    }

    /// How deep the panel can step toward its anchor at `point` without
    /// passing a layer between it and the anchor that lies there, as that
    /// layer is drawn: the layer of panel `j` has stepped at least
    /// `stepped(j).0` and at most `stepped(j).1` along the panel's normal.
    /// The panel may step as deep as the layer, and further by the paper of
    /// the levels between them that do not lie at `point`, grown by the
    /// factor. Unbounded if no such layer lies there.
    pub(super) fn deepest(&self, point: DVec2, stepped: impl Fn(usize) -> (f64, f64)) -> f64 {
        let (mut absent, mut deepest) = (0.0, f64::INFINITY);
        for level in self.levels.iter().filter(|level| level.offset * self.toward > 0.0 && level.between > 0.0) {
            let mut lying = level.layers.iter().filter(|(_, layer)| layer.contains(point)).peekable();
            if lying.peek().is_none() {
                absent += level.between;
            }
            for (panel, _) in lying {
                let (least, most) = stepped(*panel);
                let depth = (least * self.toward).min(most * self.toward);
                deepest = deepest.min(depth + self.factor * absent);
            }
        }
        deepest
    }

    /// True if the panel can step somewhere: its stack closes, and some
    /// paper lies between it and its anchor.
    pub(super) fn sinks(&self) -> bool {
        self.closes && self.levels.iter().any(|level| level.between > 0.0)
    }

    /// True if `point` lies in a strip beside a crease with a partner, where
    /// the panel does not step.
    pub(super) fn holds(&self, point: DVec2) -> bool {
        self.held.iter().any(|strip| strip.contains(point))
    }

    /// How far the levels ask the panel's paper to step at `point` of its 2D
    /// frame, along its normal, as drawn. The same all over a part where the
    /// same layers lie.
    pub(super) fn offset(&self, point: DVec2) -> f64 {
        if !self.sinks() {
            return 0.0;
        }
        let under: Vec<&Level> = self.levels.iter().filter(|level| level.offset * self.toward > 0.0).collect();
        let Some(resting) = under.iter().rposition(|level| level.lies_at(point)) else { return 0.0 };
        let missing: f64 =
            under[..resting].iter().filter(|level| !level.lies_at(point)).map(|level| level.between).sum();
        self.toward * self.factor * missing
    }

    /// How far the paper stacked with the panel reaches from each of its
    /// faces at `point`, as drawn: for the face along the normal and for the
    /// face against it, in the order of [`SIDES`](super::crevice::SIDES).
    /// The layers that lie there count, where they are drawn: the piece of
    /// the panel there has stepped `step` along the normal, and the layer of
    /// panel `j` over the piece at least `stepped(j).0` and at most
    /// `stepped(j).1` ([`piece_steps`](super::faces::piece_steps)); the reach
    /// takes the far one. So a wall of a keel whose other wall lies on it
    /// only near the nose reaches across both walls there and across its own
    /// layer behind the nose, and a piece held back from its step, or a layer
    /// held back from its, is reached across the gap that is drawn.
    pub(super) fn reach(
        &self,
        point: DVec2,
        step: f64,
        stepped: impl Fn(usize) -> (f64, f64),
        shown: &Shown,
    ) -> [StackReach; 2] {
        let extent = |side: f64| {
            // Drawn from the panel's face to each layer's far face: as
            // spread, and what the two have stepped against each other.
            let mut reach = 0.0_f64;
            for level in self.levels.iter().filter(|level| level.offset * side > 0.0) {
                let spread = level.offset.abs() + level.grown;
                for (panel, _) in level.layers.iter().filter(|(_, layer)| layer.contains(point)) {
                    let (least, most) = stepped(*panel);
                    let far = if side > 0.0 { most } else { least };
                    reach = reach.max(spread + side * (far - step));
                }
            }
            reach
        };
        let (along, against) = (extent(1.0), extent(-1.0));
        let reach = |behind: f64, ahead: f64| StackReach::Face { behind: behind + shown.thickness(), ahead };
        [reach(against, along), reach(along, against)]
    }
}

/// The strip `width` wide along the part `from..to` (fractions of the way)
/// of edge `edge` of a panel whose `corners` in its frame run
/// counter-clockwise: where the panel does not step. A strip that reaches a
/// corner of the panel ends along the panel's next edge there, so that it
/// cuts the faces along one line only.
pub(super) fn held_strip(corners: &[DVec2], edge: usize, (from, to): (f64, f64), width: f64) -> Option<ConvexPolygon> {
    let n = corners.len();
    let (start, end) = (corners[edge], corners[(edge + 1) % n]);
    // Counter-clockwise, the inside lies to the left of each edge.
    let inward = (end - start).try_normalize()?.perp();
    // From an end of the part into the panel, `width` deep: along the
    // panel's edge at its corner, or straight in.
    let into = |at_corner: bool, along: DVec2| {
        let along = along.normalize_or_zero();
        let depth = along.dot(inward);
        if at_corner && depth > 0.2 { along * (width / depth) } else { inward * width }
    };
    let (a, b) = (start.lerp(end, from), start.lerp(end, to));
    let into_a = into(from < 1e-9, corners[(edge + n - 1) % n] - start);
    let into_b = into(to > 1.0 - 1e-9, corners[(edge + 2) % n] - end);
    ConvexPolygon::new(vec![a, b, b + into_b, a + into_a]).ok()
}
