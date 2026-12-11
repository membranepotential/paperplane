//! How far each panel of a stack is drawn apart from the others: the layers
//! are drawn thicker than the paper is (the exaggeration), and a stack grows
//! from its lowest face when it lies flat and from the plane's origin when it
//! stands upright (D31). [`DrawnPile`] tells the app where a flat packet's
//! drawn faces lie.

use paper_fold::{Panel, PlaneGeometry};
use paper_geom::DVec3;

use crate::Exaggeration;

use super::covers::{CoverRef, PARALLEL};
use super::shown::Shown;
use super::stacking::Stacking;
use super::vertex::StackReach;

/// How one stack of layers spreads when the thickness is exaggerated.
///
/// Heights are measured along the stack's normal, turned so that it points
/// up in the plane frame (`+Y`), from the plane through the frame's origin.
/// The stack grows from one height, its anchor. Each layer moves away from
/// the anchor by `factor - 1` times the paper between the anchor and its
/// middle, so the paper is scaled by `factor` about the anchor while gaps
/// keep their width.
///
/// The anchor of a stack that lies flat (normal along `Y`) is its bottom:
/// the lower face of its lowest layer. The pile stands where the real pile
/// stands and grows upward. The anchor of an upright stack (normal
/// horizontal) is the height of the plane frame's origin, or the middle of
/// the layer nearest to it when the plane through the origin misses the
/// stack; a dart's keel then grows to both sides alike. A leaning stack
/// takes the height between the two in proportion to how far it leans, so
/// nothing jumps while a hinge turns.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Spread {
    /// The middles of the layers, lowest first.
    levels: Vec<f64>,
    thickness: f64,
    anchor: f64,
    /// `factor - 1`.
    extra: f64,
}

impl Spread {
    /// The spread of a stack with layers at `heights`, at least one, whose
    /// normal has the share `up` (0 to 1) along `+Y`.
    pub(super) fn new(mut heights: Vec<f64>, thickness: f64, up: f64, exaggeration: Exaggeration) -> Self {
        heights.sort_by(f64::total_cmp);
        // Layers of one level differ by rounding only.
        heights.dedup_by(|later, kept| *later - *kept < thickness / 4.0);
        let (lowest, highest) = (heights[0], heights[heights.len() - 1]);
        let bottom = lowest - thickness / 2.0;
        let through_origin = 0.0_f64.clamp(lowest, highest);
        let anchor = through_origin + (bottom - through_origin) * up;
        Spread { levels: heights, thickness, anchor, extra: exaggeration.factor() - 1.0 }
    }

    /// The paper between the heights `low` and `high`: how much of that
    /// range the layers fill. Layers of two piles that share a height count
    /// once.
    fn paper_between(&self, low: f64, high: f64) -> f64 {
        let mut filled = 0.0;
        let mut reached = low;
        for &level in &self.levels {
            let (from, to) = ((level - self.thickness / 2.0).max(reached), (level + self.thickness / 2.0).min(high));
            if to > from {
                filled += to - from;
                reached = to;
            }
        }
        filled
    }

    /// How far the layer with its middle at `height` moves along the normal.
    pub(super) fn lift(&self, height: f64) -> f64 {
        let paper = self.paper_between(height.min(self.anchor), height.max(self.anchor));
        if height < self.anchor { -paper * self.extra } else { paper * self.extra }
    }
}

/// Where the paper of a flat packet is drawn when its thickness is
/// exaggerated: the heights of its lowest and its highest face along `+Y` of
/// the plane frame, in metres.
///
/// The bottom is the lower face of the lowest layer, where it really is: the
/// exaggeration does not move it. The top lies `factor` times the height of
/// the real pile above it. A caller that puts the packet on a surface places
/// the plane frame's origin `bottom` below the surface, and draws marks on
/// the paper at `top`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnPile {
    pub bottom: f64,
    pub top: f64,
}

impl DrawnPile {
    /// The pile of `flat` drawn with `exaggeration`. `None` unless `flat`
    /// has panels and every one lies flat, its normal along `+Y` or `-Y`.
    pub fn of(flat: &PlaneGeometry, exaggeration: Exaggeration) -> Option<DrawnPile> {
        let panels = flat.panels();
        if panels.is_empty() || panels.iter().any(|panel| panel.normal().y.abs() < 1.0 - PARALLEL) {
            return None;
        }
        let thickness = flat.paper().thickness.metres();
        // The paper is one piece, so a flat packet is one stack.
        let heights = panels.iter().map(|panel| panel.outline()[0].y).collect();
        let spread = Spread::new(heights, thickness, 1.0, exaggeration);
        let (lowest, highest) = (spread.levels[0], spread.levels[spread.levels.len() - 1]);
        let half = Shown::new(thickness, exaggeration).half();
        Some(DrawnPile { bottom: lowest + spread.lift(lowest) - half, top: highest + spread.lift(highest) + half })
    }

    /// The height of the drawn pile.
    pub fn height(self) -> f64 {
        self.top - self.bottom
    }
}

/// How far each panel moves when the thickness is exaggerated: added to
/// every point of its outline.
///
/// Panels that lie on each other form a stack: parallel panels that overlap
/// within `STACK_REACH_LAYERS` paper thicknesses, or meet at a crease (a fold pressed flat, a
/// layer stepping over the edge of another, a flat layer cut in pieces).
/// Each stack spreads by its own [`Spread`]. So layers that touched still
/// touch and gaps between separate parts keep their width. The rule uses
/// only where the panels lie, not their ranks in the flat packet, so a plane
/// that is mirror-symmetric about an upright plane through its origin stays
/// symmetric.
pub(super) fn lifts(panels: &[Panel], stacking: &Stacking, thickness: f64, exaggeration: Exaggeration) -> Vec<DVec3> {
    let extra = exaggeration.factor() - 1.0;
    if extra == 0.0 {
        return vec![DVec3::ZERO; panels.len()];
    }
    // The stacks, as sets joined by union-find.
    let mut parent: Vec<usize> = (0..panels.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let parallel = |a: &Panel, b: &Panel| a.normal().dot(b.normal()).abs() > 1.0 - PARALLEL;
    for (index, stack) in stacking.panels.iter().enumerate() {
        let creases = stack.matches.iter().flatten().map(|m| m.b.panel);
        let joined: Vec<usize> = stack
            .covers
            .iter()
            .map(|cover| cover.panel)
            .chain(creases.filter(|&other| parallel(&panels[index], &panels[other])))
            .collect();
        for other in joined {
            let (a, b) = (root(&mut parent, index), root(&mut parent, other));
            parent[a] = b;
        }
    }
    let mut stacks: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for index in 0..panels.len() {
        stacks.entry(root(&mut parent, index)).or_default().push(index);
    }

    let mut lifts = vec![DVec3::ZERO; panels.len()];
    for members in stacks.values() {
        // Heights along the stack's normal that points up, from the plane
        // through the origin.
        let first = panels[members[0]].normal();
        let normal = if first.y < 0.0 { -first } else { first };
        let height = |index: usize| normal.dot(panels[index].outline()[0]);
        let heights = members.iter().map(|&index| height(index)).collect();
        let spread = Spread::new(heights, thickness, normal.y, exaggeration);
        for &index in members {
            lifts[index] = normal * spread.lift(height(index));
        }
    }
    lifts
}

/// How far the paper stacked with panel `index` reaches from each of its
/// faces, as drawn: for the face along the panel's normal and for the face
/// against it, in the order of [`SIDES`](super::crevice::SIDES). The
/// farthest of the layers lying on the panel (`covers`) count, wherever on
/// the panel they lie: so the reach also spans a gap that a layer leaves
/// where it hovers over thinner parts of the stack, such as the two walls
/// of a dart's keel behind its tail.
pub(super) fn stack_reach(
    panels: &[Panel],
    lifts: &[DVec3],
    index: usize,
    covers: &[CoverRef],
    shown: &Shown,
) -> [StackReach; 2] {
    let normal = panels[index].normal();
    let middle = |panel: usize| normal.dot(panels[panel].outline()[0] + lifts[panel]);
    let (against, along) = covers
        .iter()
        .map(|cover| middle(cover.panel) - middle(index))
        .fold((0.0_f64, 0.0_f64), |(against, along), offset| (against.max(-offset), along.max(offset)));
    // From one face to the outside of the farthest layer on its side is the
    // offset of that layer's middle; behind the face lies its own layer too.
    let reach = |behind: f64, ahead: f64| StackReach { behind: behind + shown.thickness(), ahead };
    [reach(against, along), reach(along, against)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An upright stack grows to both sides of the plane through the origin
    /// alike, and a stack that leans grows from a height between that and
    /// its bottom.
    #[test]
    fn a_stack_spreads_from_its_bottom_the_more_the_flatter_it_lies() {
        let exaggeration = Exaggeration::new(4.0).expect("a valid factor");
        let t = 1e-4;
        let heights = vec![-1.5 * t, -0.5 * t, 0.5 * t, 1.5 * t];
        let upright = Spread::new(heights.clone(), t, 0.0, exaggeration);
        assert!((upright.lift(1.5 * t) + upright.lift(-1.5 * t)).abs() < 1e-12);
        assert!((upright.lift(0.5 * t) - 1.5 * t).abs() < 1e-12);
        let flat = Spread::new(heights.clone(), t, 1.0, exaggeration);
        assert!((flat.lift(-1.5 * t) - 1.5 * t).abs() < 1e-12, "the lowest layer rises by half its extra thickness");
        let leaning = Spread::new(heights, t, 0.5, exaggeration);
        assert!(leaning.lift(0.5 * t) > upright.lift(0.5 * t) && leaning.lift(0.5 * t) < flat.lift(0.5 * t));
    }
}
