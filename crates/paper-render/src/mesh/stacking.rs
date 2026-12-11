//! The analysis of a plane's layers ([`Stacking`]): for each panel the
//! layers that lie on it ([`super::covers`]), the creases of other panels
//! that continue its edges ([`super::creases`]), the folds that close over
//! it ([`super::crevice`]) and its faces cut into pieces
//! ([`super::faces`]). It is the slow part of a mesh, so the renderer keeps
//! it while it still fits the plane ([`Stacking::fits`]). Pure geometry;
//! nothing here knows the GPU.

use paper_fold::{EdgeKind, PlaneGeometry};
use paper_geom::{ConvexPolygon, DVec2, DVec3};

use crate::Exaggeration;

use super::covers::{CoverRef, all_covers};
use super::creases::{CreaseMatch, crease_matches};
use super::crevice::{ClosingFold, closing_folds};
use super::faces::{FacePiece, Seam, flat_pieces, piece_steps, pieces, stepped_over};
use super::flat::PanelFrame;
use super::sag::{Sag, held_strip};
use super::shown::Shown;
use super::stack::{Hanging, Links, StackSpread, stacks};

/// How the panels of a plane lie on each other and join at creases: the
/// slow part of building the mesh, for a plane of a thousand panels a
/// noticeable fraction of a second.
///
/// It depends only on the panels' outlines on the paper and where they lie
/// relative to the other panels of their stack. Shaping turns whole stacks
/// about hinges and keeps both, so while the player moves a slider the
/// renderer reuses it (see [`Stacking::fits`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stacking {
    shown: Shown,
    pub(super) panels: Vec<PanelStacking>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct PanelStacking {
    paper: Vec<DVec2>,
    pub(super) kinds: Vec<EdgeKind>,
    /// For each edge, the creases of other panels that continue it.
    pub(super) matches: Vec<Vec<CreaseMatch>>,
    /// The other panels of its stack that overlap it, as seen when this was
    /// worked out.
    pub(super) covers: Vec<CoverRef>,
    pub(super) pieces: Vec<FacePiece>,
    /// The sides its pieces share, where it can step.
    pub(super) seams: Vec<Seam>,
    /// How far each piece steps along the panel's normal, as drawn (D94).
    pub(super) steps: Vec<f64>,
    pub(super) max_layers: u32,
    /// The folds that can close over its faces.
    pub(super) folds: Vec<ClosingFold>,
    /// Where its paper sinks onto the layers under it.
    pub(super) sag: Sag,
}

impl PanelStacking {
    pub(super) fn links(&self) -> Links<'_> {
        Links { covers: &self.covers, matches: &self.matches }
    }
}

impl Stacking {
    pub fn analyse(geometry: &PlaneGeometry, exaggeration: Exaggeration) -> Self {
        let thickness = geometry.paper().thickness.metres();
        let shown = Shown::new(thickness, exaggeration);
        let panels = geometry.panels();
        let frames: Vec<PanelFrame> = panels.iter().map(PanelFrame::new).collect();
        let kinds: Vec<Vec<EdgeKind>> = panels
            .iter()
            .map(|panel| (0..panel.outline().len()).map(|edge| geometry.edge_kind(panel, edge)).collect())
            .collect();
        let mut matches: Vec<Vec<Vec<CreaseMatch>>> = kinds.iter().map(|k| vec![Vec::new(); k.len()]).collect();
        for found in crease_matches(panels, &kinds) {
            matches[found.a.panel][found.a.edge].push(found);
        }
        let covers = all_covers(panels, &frames, thickness);
        let references: Vec<Vec<CoverRef>> =
            covers.iter().map(|list| list.iter().map(|cover| cover.reference.clone()).collect()).collect();
        let stacks = stacks(panels, |index| Links { covers: &references[index], matches: &matches[index] });
        let hanging = Hanging::new(panels, &stacks, |index| &matches[index]);
        // Beside each crease with a partner, the strip where a panel does
        // not step, in the panel's frame.
        let strips: Vec<Vec<ConvexPolygon>> = panels
            .iter()
            .zip(&frames)
            .zip(&matches)
            .map(|((panel, frame), matches)| {
                let corners: Vec<DVec2> = panel.outline().iter().map(|&p| frame.flat(p)).collect();
                let held =
                    |found: &CreaseMatch| held_strip(&corners, found.a.edge, (found.a.from, found.a.to), shown.band());
                matches.iter().flatten().filter_map(held).collect()
            })
            .collect();
        let mut spreads: Vec<Option<StackSpread>> = vec![None; panels.len()];
        for (number, members) in stacks.iter().enumerate() {
            let spread = StackSpread::of(panels, &stacks, &hanging, number, thickness, exaggeration);
            members.iter().for_each(|&index| spreads[index] = Some(spread.clone()));
        }
        // How far each panel lies from its stack's anchor.
        let from_anchor: Vec<f64> = panels
            .iter()
            .zip(&spreads)
            .map(|(panel, spread)| {
                spread.as_ref().map_or(0.0, |spread| (spread.height(panel) - spread.spread.anchor()).abs())
            })
            .collect();
        let mut stacked: Vec<PanelStacking> = panels
            .iter()
            .zip(kinds)
            .zip(matches)
            .zip(covers.into_iter().zip(references))
            .zip(spreads)
            .enumerate()
            .map(|(index, ((((panel, kinds), matches), (covers, references)), spread))| {
                let frame = &frames[index];
                let folds = closing_folds(panels, index, &kinds, &matches, thickness);
                let overhangs: Vec<ConvexPolygon> =
                    folds.iter().filter_map(|fold| frame.paper_polygon(panel, &fold.overhang)).collect();
                let spread = spread.expect("every panel is in a stack");
                let lying: Vec<(usize, f64, ConvexPolygon)> = covers
                    .iter()
                    .map(|cover| {
                        let other = cover.reference.panel;
                        (other, spread.height(&panels[other]), cover.polygon.clone())
                    })
                    .collect();
                let sag = Sag::new(panel, &spread, &lying, strips[index].clone(), &shown, thickness);
                // In a stack that closes, a panel is cut where its steps and
                // those of the layers on it can change: along the strips
                // where they do not step.
                let cuts: Vec<ConvexPolygon> = if sag.closes() {
                    let (frames, strips) = (&frames, &strips);
                    let lying_strips = covers.iter().flat_map(|cover| {
                        let other = cover.reference.panel;
                        strips[other].iter().filter_map(move |strip| frame.carried(&frames[other], strip))
                    });
                    strips[index].iter().cloned().chain(lying_strips).collect()
                } else {
                    Vec::new()
                };
                let (pieces, seams) = pieces(panel, frame, &covers, shown.band(), &overhangs, &cuts);
                PanelStacking {
                    paper: panel.paper_points().to_vec(),
                    steps: vec![0.0; pieces.len()],
                    pieces,
                    seams,
                    kinds,
                    matches,
                    max_layers: 1 + covers.len() as u32,
                    covers: references,
                    folds,
                    sag,
                }
            })
            .collect();
        // The steps, from the anchor outward: each layer rests on the layers
        // between it and the anchor as they are drawn (`piece_steps`).
        let mut order: Vec<usize> = (0..panels.len()).collect();
        order.sort_by(|&a, &b| from_anchor[a].total_cmp(&from_anchor[b]));
        let mut flat: Vec<Vec<(Vec<DVec2>, DVec2)>> = vec![Vec::new(); panels.len()];
        // Whether a panel steps anywhere; most do not.
        let mut stepping = vec![false; panels.len()];
        for index in order {
            let (panel, stack) = (&panels[index], &stacked[index]);
            let stepped = |other: usize, corners: &[DVec3]| {
                if !stepping[other] {
                    return (0.0, 0.0);
                }
                let (layer, frame) = (&panels[other], &frames[other]);
                stepped_over((layer, frame), (&flat[other], &stacked[other].steps), corners, panel.normal())
            };
            let steps = piece_steps(panel, &stack.pieces, &stack.sag, stepped);
            flat[index] = flat_pieces(panel, &stack.pieces);
            stepping[index] = steps.iter().any(|&step| step != 0.0);
            stacked[index].steps = steps;
        }
        Stacking { shown, panels: stacked }
    }

    /// True if this stacking holds for `geometry`: the same panels on the
    /// paper, the same exaggeration, and every layer that lay on a panel
    /// still lying there ([`CoverRef::still_lies`]): tilted against the
    /// panel by at most [`MAX_TILT`], 0.3°, and each of its corners, seen
    /// from the panel, within half the darkened band of where it lay. So a
    /// plane whose panels only move keeps its stacking, also when the layers
    /// of a stack move a little against each other, as those of a plane that
    /// bends in flight do (by a tenth of a millimetre and 0.087° at most in
    /// the throws measured); its darkening and layer counts are then off by
    /// less than half the band. A flap that opens from pressed flat keeps
    /// the darkening and the layer count of its pressed state until it has
    /// turned by 0.3°; then the stacking is worked out anew. A new stack that
    /// forms when two separate parts come to lie on each other is not
    /// noticed; it only misses the darkening and the layer count there.
    ///
    /// [`MAX_TILT`]: super::covers::MAX_TILT
    pub fn fits(&self, geometry: &PlaneGeometry, exaggeration: Exaggeration) -> bool {
        let thickness = geometry.paper().thickness.metres();
        let panels = geometry.panels();
        let moved = self.shown.band() / 2.0;
        self.shown == Shown::new(thickness, exaggeration)
            && self.panels.len() == panels.len()
            && self.panels.iter().zip(panels).all(|(stack, panel)| {
                let frame = PanelFrame::new(panel);
                stack.paper == panel.paper_points()
                    && stack.covers.iter().all(|cover| cover.still_lies(panels, &frame, moved))
            })
    }
}
