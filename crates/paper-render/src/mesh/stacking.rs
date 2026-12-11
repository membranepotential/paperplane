//! The analysis of a plane's layers ([`Stacking`]): for each panel the
//! layers that lie on it ([`super::covers`]), the creases of other panels
//! that continue its edges ([`super::creases`]), the folds that close over
//! it ([`super::crevice`]) and its faces cut into pieces
//! ([`super::faces`]). It is the slow part of a mesh, so the renderer keeps
//! it while it still fits the plane ([`Stacking::fits`]). Pure geometry;
//! nothing here knows the GPU.

use paper_fold::{EdgeKind, PlaneGeometry};
use paper_geom::{ConvexPolygon, DVec2};

use crate::Exaggeration;

use super::covers::{CoverRef, all_covers};
use super::creases::{CreaseMatch, crease_matches};
use super::crevice::{ClosingFold, closing_folds};
use super::faces::{FacePiece, pieces};
use super::flat::PanelFrame;
use super::shown::Shown;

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
    pub(super) max_layers: u32,
    /// The folds that can close over its faces.
    pub(super) folds: Vec<ClosingFold>,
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
        let panels = panels
            .iter()
            .zip(kinds)
            .zip(matches)
            .zip(covers)
            .enumerate()
            .map(|(index, (((panel, kinds), matches), covers))| {
                let folds = closing_folds(panels, index, &kinds, &matches, thickness);
                let overhangs: Vec<ConvexPolygon> =
                    folds.iter().filter_map(|fold| frames[index].paper_polygon(panel, &fold.overhang)).collect();
                PanelStacking {
                    paper: panel.paper_points().to_vec(),
                    pieces: pieces(panel, &frames[index], &covers, shown.band(), &overhangs),
                    kinds,
                    matches,
                    max_layers: 1 + covers.len() as u32,
                    covers: covers.iter().map(|cover| cover.reference.clone()).collect(),
                    folds,
                }
            })
            .collect();
        Stacking { shown, panels }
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
