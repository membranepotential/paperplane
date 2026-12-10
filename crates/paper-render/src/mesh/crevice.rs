//! The crease line and the shade inside folds (D66): how far the paper turns
//! at each edge of a panel ([`EdgeBend`]), the folds that close over a face
//! ([`ClosingFold`]), and which of them a face keeps in its slots
//! ([`CreviceSlots`]). The distances are measured on the flat paper, so they
//! are worked out once; only the depths follow the fold's angle (D76).

use paper_fold::{EdgeKind, Panel};
use paper_geom::{ConvexPolygon, DVec2, DVec3, LENGTH_EPS, Line2};

use super::flat::{distance_outside, paper_edge, sides};
use super::stacking::{CreaseMatch, PanelStacking};

/// A fold opened less than this, in radians, is no fold: the two panels are
/// pieces of one flat layer, cut where the layers below them change.
const FLAT_ANGLE: f64 = 0.02;

/// The farthest the shade inside a fold reaches from its crease, in metres:
/// deep enough to darken the inner faces of a dart's keel. Nearer where the
/// paper folded over the face is narrower (see [`ClosingFold`]).
const CREVICE_REACH: f64 = 0.045;

/// Width over which the shade inside a fold fades beyond the sides of the
/// paper that hangs over the face, in metres: about the darkened band
/// beside a layer's edge ([`Shown::band`]), so a flap pressed flat shows no
/// shade beside it that its edge does not already cast.
///
/// [`Shown::band`]: super::shown::Shown::band
pub(super) const CREVICE_SIDE_FADE: f64 = 0.002;

/// The folds a face's vertices can name for the shade inside them: the
/// width of a `vec4`. Of more folds a face keeps those whose shade shows
/// (see [`CreviceSlots::choose`]).
pub(super) const CREVICE_ROOM: usize = 4;

/// A fold closed this far (see [`FoldShading::crevice_depth`]) is pressed
/// flat: within [`FLAT_ANGLE`] of lying on the face. Its shade lies under its
/// flap, where no one sees it.
///
/// [`FoldShading::crevice_depth`]: super::vertex::FoldShading::crevice_depth
const PRESSED_FLAT: f64 = 1.0 - FLAT_ANGLE / std::f64::consts::PI;

/// How the paper bends at each edge of panel `index`.
pub(super) fn edge_bends(panels: &[Panel], stack: &PanelStacking, index: usize, thickness: f64) -> Vec<EdgeBend> {
    (0..stack.kinds.len())
        .map(|edge| edge_bend(panels, &stack.matches[edge], index, edge, stack.kinds[edge], thickness))
        .collect()
}

/// The face along a panel's normal, and the face against it, as the sign
/// of the normal.
pub(super) const SIDES: [f64; 2] = [1.0, -1.0];

/// How the paper bends at an edge of a panel, for the shading of the faces
/// beside it: what [`FoldShading::crease`] and [`FoldShading::bend`] say.
///
/// [`FoldShading::crease`]: super::vertex::FoldShading::crease
/// [`FoldShading::bend`]: super::vertex::FoldShading::bend
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct EdgeBend {
    pub(super) crease: bool,
    /// [`FoldShading::bend`] seen from the face along the panel's normal.
    ///
    /// [`FoldShading::bend`]: super::vertex::FoldShading::bend
    pub(super) bend: f64,
}

/// Where panel `other`, on the other side of edge `edge` of panel `this`,
/// would lie on `this` if their fold were pressed flat: its outline on the
/// paper mirrored across the crease. Folding changes no length on the
/// paper, so this is exact, and it does not change while the fold turns.
pub(super) fn overhang(this: &Panel, edge: usize, other: &Panel) -> Option<ConvexPolygon> {
    let (a, b) = paper_edge(this, edge);
    let crease = Line2::through(a, b)?;
    ConvexPolygon::new(other.paper_points().iter().map(|&point| crease.reflect(point)).collect()).ok()
}

/// A fold that can close over a face of its panel: a crease of the panel
/// with another panel on its far side. Inside such a fold the face sees less
/// of the sky, the nearer the crease and the further the fold is closed
/// (D66).
///
/// The shade covers the part of the face that the other panel would cover
/// if the fold were pressed flat, its [`overhang`], up to `reach` from the
/// crease, and fades out across [`CREVICE_SIDE_FADE`] beyond its sides. It
/// follows the crease over the whole face, not only over the fan triangle
/// that touches it. Pressed flat, the shade lies under the flap, where no one
/// sees it, and not beside it.
///
/// All of this lies on the paper and is worked out with the [`Stacking`];
/// only how far the fold is closed changes while it turns.
///
/// [`Stacking`]: super::stacking::Stacking
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ClosingFold {
    /// The panel's edge on the crease.
    pub(super) edge: usize,
    /// The crease, in paper coordinates.
    pub(super) crease: Line2,
    /// The [`overhang`], in paper coordinates.
    pub(super) overhang: ConvexPolygon,
    /// The lines of the overhang's sides.
    pub(super) sides: Vec<Line2>,
    /// How far the shade reaches from the crease, in metres: as far as the
    /// overhang, at most [`CREVICE_REACH`].
    pub(super) reach: f64,
}

impl ClosingFold {
    /// The fold at edge `edge` of `this`, with `other` on its far side;
    /// `None` where the other panel hangs over nothing.
    fn new(this: &Panel, edge: usize, other: &Panel) -> Option<Self> {
        let overhang = overhang(this, edge, other)?;
        let (a, b) = paper_edge(this, edge);
        let crease = Line2::through(a, b)?;
        let across = overhang.vertices().iter().map(|&point| crease.signed_distance(point).abs());
        let reach = across.fold(0.0, f64::max).min(CREVICE_REACH);
        (reach > LENGTH_EPS).then(|| ClosingFold { edge, crease, sides: sides(&overhang), overhang, reach })
    }

    /// [`PaperVertex::crevice_distance`] at the point `paper` of the face,
    /// in paper coordinates: the distance from the crease over the reach,
    /// or beyond the overhang's sides over the fade, whichever is larger.
    ///
    /// [`PaperVertex::crevice_distance`]: super::vertex::PaperVertex::crevice_distance
    fn distance(&self, paper: DVec2) -> f64 {
        let from_crease = self.crease.signed_distance(paper).abs() / self.reach;
        let beside = distance_outside(&self.sides, paper) / CREVICE_SIDE_FADE;
        from_crease.max(beside)
    }

    /// [`FoldShading::crevice_depth`] on the face on `side` of [`SIDES`],
    /// where the fold's edge bends by `bend`: how far the fold is closed over
    /// that face, 0 where it opens away from it.
    ///
    /// [`FoldShading::crevice_depth`]: super::vertex::FoldShading::crevice_depth
    fn depth(bend: &EdgeBend, side: f64) -> f64 {
        (-bend.bend * side).max(0.0)
    }
}

/// The folds that can close over the faces of panel `index`, whose edges
/// are of `kinds` and continued by `matches`.
pub(super) fn closing_folds(
    panels: &[Panel],
    index: usize,
    kinds: &[EdgeKind],
    matches: &[Vec<CreaseMatch>],
    thickness: f64,
) -> Vec<ClosingFold> {
    (0..kinds.len())
        .filter(|&edge| edge_bend(panels, &matches[edge], index, edge, kinds[edge], thickness).crease)
        .filter_map(|edge| ClosingFold::new(&panels[index], edge, &panels[longest(&matches[edge])?.b.panel]))
        .collect()
}

/// The shade inside folds at one point of a face, as a vertex holds it:
/// [`PaperVertex::crevice_distance`] and [`FoldShading::crevice_depth`].
///
/// [`PaperVertex::crevice_distance`]: super::vertex::PaperVertex::crevice_distance
/// [`FoldShading::crevice_depth`]: super::vertex::FoldShading::crevice_depth
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Crevice {
    pub(super) distance: [f64; CREVICE_ROOM],
    pub(super) depth: [f64; CREVICE_ROOM],
}

/// Which of its panel's [`ClosingFold`]s each of the [`CREVICE_ROOM`] slots
/// of one face shows, by their index among the panel's folds. A slot is
/// given to a fold, not to how far it is closed, so while the fold turns its
/// distances stay and only its depth changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct CreviceSlots(pub(super) [Option<usize>; CREVICE_ROOM]);

impl CreviceSlots {
    /// The slots of the face on `side` of [`SIDES`] of a panel with `folds`,
    /// whose edges bend by `bends`. A panel with room for all its folds gives
    /// each a slot, in edge order, whatever their angles. Of more, a face
    /// keeps first the folds that close over it and are not pressed flat,
    /// the most closed first, since their shade shows; then those pressed
    /// flat, whose shade lies under their flap; then those that open away
    /// from it.
    pub(super) fn choose(folds: &[ClosingFold], bends: &[EdgeBend], side: f64) -> Self {
        let depth = |k: usize| ClosingFold::depth(&bends[folds[k].edge], side);
        let shows = |k: usize| depth(k) > 0.0 && depth(k) < PRESSED_FLAT;
        let mut order: Vec<usize> = (0..folds.len()).collect();
        // Stable: equal folds stay in edge order.
        order.sort_by(|&a, &b| shows(b).cmp(&shows(a)).then(depth(b).total_cmp(&depth(a))));
        order.truncate(CREVICE_ROOM);
        order.sort_unstable();
        let mut slots = [None; CREVICE_ROOM];
        slots.iter_mut().zip(order).for_each(|(slot, k)| *slot = Some(k));
        CreviceSlots(slots)
    }

    /// [`Crevice::distance`] at the point `paper` of the face.
    pub(super) fn distances(&self, folds: &[ClosingFold], paper: DVec2) -> [f64; CREVICE_ROOM] {
        self.0.map(|slot| slot.map_or(0.0, |k| folds[k].distance(paper)))
    }

    /// [`Crevice::depth`] on the face on `side`, whose edges bend by `bends`.
    pub(super) fn depths(&self, folds: &[ClosingFold], bends: &[EdgeBend], side: f64) -> [f64; CREVICE_ROOM] {
        self.0.map(|slot| slot.map_or(0.0, |k| ClosingFold::depth(&bends[folds[k].edge], side)))
    }
}

/// Unit vector in the panel's plane, at right angles to `edge`, pointing out
/// of the panel.
pub(super) fn outward(panel: &Panel, edge: usize) -> DVec3 {
    let outline = panel.outline();
    (outline[(edge + 1) % outline.len()] - outline[edge]).cross(panel.normal()).normalize()
}

/// The crease of another panel that continues an edge over most of it.
fn longest(matches: &[CreaseMatch]) -> Option<&CreaseMatch> {
    matches.iter().max_by(|x, y| (x.a.to - x.a.from).total_cmp(&(y.a.to - y.a.from)))
}

/// `matches` are the creases that continue edge `edge` of panel `panel`.
fn edge_bend(
    panels: &[Panel],
    matches: &[CreaseMatch],
    panel: usize,
    edge: usize,
    kind: EdgeKind,
    thickness: f64,
) -> EdgeBend {
    let Some(found) = longest(matches) else {
        return EdgeBend { crease: kind == EdgeKind::Crease, bend: 0.0 };
    };
    let (this, other) = (&panels[panel], &panels[found.b.panel]);
    let (out_this, out_other) = (outward(this, edge), outward(other, found.b.edge));
    // 0 where the paper goes straight on, π where it folds back on itself.
    let angle = (-out_this.dot(out_other)).clamp(-1.0, 1.0).acos();
    let at_edge = this.outline()[edge];
    let to_other = other.centroid() - at_edge;
    let height = this.normal().dot(other.outline()[found.b.edge] - at_edge);
    if angle < FLAT_ANGLE && height.abs() > thickness / 2.0 {
        // One flat layer stepping over the edge of the layer below: no crease.
        return EdgeBend { crease: false, bend: 0.0 };
    }
    // The other panel lies on this panel's normal side: the crease is a
    // groove on the face along the normal.
    let groove = this.normal().dot(to_other) > 0.0;
    let amount = angle / std::f64::consts::PI;
    EdgeBend { crease: true, bend: if groove { -amount } else { amount } }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A face inside more folds than it has slots gives them first to the
    /// folds whose shade shows: those that close over it and are not pressed
    /// flat, the most closed first; then those pressed flat, whose shade lies
    /// under their flap; then those that open away from it. With room for
    /// all, each fold keeps the slot of its edge whatever its angle.
    #[test]
    fn a_face_inside_more_folds_than_it_has_slots_keeps_those_whose_shade_shows() {
        let square = ConvexPolygon::new(vec![DVec2::ZERO, DVec2::X * 0.01, DVec2::ONE * 0.01, DVec2::Y * 0.01])
            .expect("a square");
        let crease = Line2::through(DVec2::ZERO, DVec2::X).expect("a line");
        let fold = |edge| ClosingFold { edge, crease, sides: sides(&square), overhang: square.clone(), reach: 0.01 };
        let folds: Vec<ClosingFold> = (0..6).map(fold).collect();
        // Seen from the face along the normal, a negative bend closes over
        // it: edges 0 and 2 pressed flat, 1, 4 and 5 half closed, 3 opening.
        let bends = [-1.0, -0.5, -1.0, 0.4, -0.3, -0.6].map(|bend| EdgeBend { crease: true, bend });
        let along = CreviceSlots::choose(&folds, &bends, 1.0);
        assert_eq!(along, CreviceSlots([Some(0), Some(1), Some(4), Some(5)]), "edge 2 lies flat under its flap");
        let against = CreviceSlots::choose(&folds, &bends, -1.0);
        assert_eq!(against, CreviceSlots([Some(0), Some(1), Some(2), Some(3)]), "only edge 3 closes over the back");
        assert_eq!(along.depths(&folds, &bends, 1.0), [1.0, 0.5, 0.3, 0.6]);
        let few = CreviceSlots::choose(&folds[..3], &bends, -1.0);
        assert_eq!(few, CreviceSlots([Some(0), Some(1), Some(2), None]), "with room, every fold keeps its edge's slot");
    }
}
