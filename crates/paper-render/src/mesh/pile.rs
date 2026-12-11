//! How far each panel is drawn from where it lies ([`lifts`]): the layers
//! are drawn thicker than the paper is (the exaggeration), each stack
//! spreads from its anchor (D31), and the stacks that hang on others at
//! creases move along (D102). [`DrawnPile`] tells the app where a flat
//! packet's drawn faces lie.

use paper_fold::{Panel, PlaneGeometry};
use paper_geom::DVec3;

use crate::Exaggeration;

use super::covers::PARALLEL;
use super::shown::Shown;
use super::stack::{Anchor, Hanging, Spread, StackSpread, edge_middle, stacks};
use super::stacking::Stacking;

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
        let spread = Spread::new(heights, thickness, Anchor::Leaning { up: 1.0 }, exaggeration);
        let (lowest, highest) = (spread.levels()[0], spread.levels()[spread.levels().len() - 1]);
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
/// Each stack ([`stacks`]) spreads by its own [`Spread`], so layers that
/// touched still touch and gaps between separate parts keep their width.
/// Then each stack that hangs on another ([`Hanging`]) moves as a whole so
/// that the two meet at their creases as the real paper does, with each
/// fold grown by the exaggeration about its axis (D102). At a crease
/// between panel `p` of the stack hung on and panel `q`, the real edges lie
/// at `e_p` and `e_q` and move by `d_p` and `d_q`; a fold drawn `factor`
/// times thicker is the real fold grown by `factor`, so across the crease
/// `d_q = d_p - (factor - 1) (e_p - e_q)`. A stack moves by the mean of
/// what its creases ask; along a crease nothing is asked. So a wing moves
/// with the keel wall it is folded from, and a trim flap with its wing.
///
/// The rule uses only where the panels lie, not their ranks in the flat
/// packet, so a plane that is mirror-symmetric about an upright plane
/// through its origin stays symmetric.
pub(super) fn lifts(panels: &[Panel], stacking: &Stacking, thickness: f64, exaggeration: Exaggeration) -> Vec<DVec3> {
    let extra = exaggeration.factor() - 1.0;
    if extra == 0.0 {
        return vec![DVec3::ZERO; panels.len()];
    }
    let stacks = stacks(panels, |index| stacking.panels[index].links());
    let hanging = Hanging::new(panels, &stacks, |index| &stacking.panels[index].matches);
    let mut lifts = vec![DVec3::ZERO; panels.len()];
    for &stack in &hanging.order {
        let spread = StackSpread::of(panels, &stacks, &hanging, stack, thickness, exaggeration);
        let own = |index: usize| spread.normal * spread.spread.lift(spread.height(&panels[index]));
        // The stacks it hangs on come first, so their lifts are known.
        let asked: Vec<DVec3> = hanging.on[stack]
            .iter()
            .map(|found| {
                let (p, q) = (&panels[found.a.panel], &panels[found.b.panel]);
                let apart = edge_middle(p, found.a) - edge_middle(q, found.b);
                let outline = p.outline();
                let axis = (outline[(found.a.edge + 1) % outline.len()] - outline[found.a.edge]).normalize();
                let across = apart - axis * axis.dot(apart);
                lifts[found.a.panel] - across * extra - own(found.b.panel)
            })
            .collect();
        let shift = if asked.is_empty() { DVec3::ZERO } else { asked.iter().sum::<DVec3>() / asked.len() as f64 };
        for &index in &stacks[stack] {
            lifts[index] = own(index) + shift;
        }
    }
    lifts
}
