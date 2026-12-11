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
    /// The paper of this level between the panel and the stack's anchor.
    between: f64,
    /// The outlines of the layers of this level that lie on the panel.
    layers: Vec<ConvexPolygon>,
}

impl Level {
    fn lies_at(&self, point: DVec2) -> bool {
        self.layers.iter().any(|layer| layer.contains(point))
    }
}

/// How far a panel steps toward its stack's anchor in each part, and how
/// far its stack reaches from it there.
///
/// At a point `q` the panel rests on the paper under it: if some level on
/// the anchor's side of the panel lies at `q` (between the panel and the
/// anchor, or beyond the anchor), the panel steps down by `factor` times the
/// paper of the levels between it and the farthest such level that do not
/// lie at `q`. Drawn, the paper is `factor` times thicker and gaps keep
/// their width, as in the [`Spread`](super::stack::Spread); so the panels of
/// one column agree and none crosses another. A panel with no paper under
/// it at `q` stays where it is. Within the band of a crease that has a
/// partner panel the panel does not step, so the joint around that crease
/// stays where it is (the price: a narrow step where a keel's walls meet
/// their wings).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sag {
    /// The levels, nearest to the panel first.
    levels: Vec<Level>,
    /// The strips along the parts of edges with a partner across their
    /// crease, in the panel's frame.
    held: Vec<ConvexPolygon>,
    factor: f64,
    thickness: f64,
    /// 1 if the anchor lies along the panel's normal, -1 against it.
    toward: f64,
}

impl Sag {
    /// The sag of `panel`, of stack `stack`, with the layers `lying` on it
    /// (its covers): their heights along the stack's normal and their
    /// outlines in the panel's 2D frame. Levels farther away than the covers
    /// reach count as lying everywhere: the panel never steps through them.
    /// `held` are the strips where it does not step.
    pub(super) fn new(
        panel: &Panel,
        stack: &StackSpread,
        lying: &[(f64, ConvexPolygon)],
        held: Vec<ConvexPolygon>,
        shown: &Shown,
        thickness: f64,
    ) -> Self {
        let height = stack.height(panel);
        let sign = stack.normal.dot(panel.normal()).signum();
        let anchor = stack.spread.anchor();
        let (low, high) = (height.min(anchor), height.max(anchor));
        let mut levels: Vec<Level> = stack
            .spread
            .levels()
            .iter()
            .filter(|&&level| (level - height).abs() >= thickness / 4.0)
            .filter(|&&level| (level - height).abs() <= STACK_REACH_LAYERS * thickness)
            .map(|&level| {
                let layers = lying
                    .iter()
                    .filter(|(at, _)| (at - level).abs() < thickness / 4.0)
                    .map(|(_, outline)| outline.clone())
                    .collect();
                let (from, to) = ((level - thickness / 2.0).max(low), (level + thickness / 2.0).min(high));
                Level { offset: sign * (level - height), between: (to - from).max(0.0), layers }
            })
            .filter(|level| level.between > 0.0 || !level.layers.is_empty())
            .collect();
        levels.sort_by(|a, b| a.offset.abs().total_cmp(&b.offset.abs()));
        let toward = if anchor < height { -sign } else { sign };
        Sag { levels, held, factor: shown.factor(), thickness, toward }
    }

    /// True if the panel can step somewhere: some paper lies between it and
    /// its anchor.
    pub(super) fn sinks(&self) -> bool {
        self.levels.iter().any(|level| level.between > 0.0)
    }

    /// How far the panel's paper lies from the panel at `point` of its 2D
    /// frame, along its normal, as drawn. The same all over a part where the
    /// same layers lie.
    pub(super) fn offset(&self, point: DVec2) -> f64 {
        if !self.sinks() || self.held.iter().any(|strip| strip.contains(point)) {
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
    /// The levels that lie there count; so a wall of a keel whose other
    /// wall lies on it only near the nose reaches across both walls there
    /// and across its own layer behind the nose.
    pub(super) fn reach(&self, point: DVec2, shown: &Shown) -> [StackReach; 2] {
        let extent = |side: f64| {
            // Drawn from the panel's middle to each level's: the real
            // distance, the paper between grown by the factor, less the
            // paper of the levels between that do not lie here.
            let (mut paper, mut absent, mut reach) = (self.thickness, 0.0, 0.0_f64);
            for level in self.levels.iter().filter(|level| level.offset * side > 0.0) {
                if level.lies_at(point) {
                    reach = level.offset.abs() + (self.factor - 1.0) * paper - self.factor * absent;
                } else {
                    absent += self.thickness;
                }
                paper += self.thickness;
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
