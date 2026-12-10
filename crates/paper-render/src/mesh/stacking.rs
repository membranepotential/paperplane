//! Which panels lie on which, and which edges are creases of which other
//! panel: the analysis of a plane's layers ([`Stacking`]). It is the slow part
//! of a mesh, so the renderer keeps it while only the shape changes
//! ([`Stacking::fits`]). Pure geometry on the flat paper and the placed
//! panels; nothing here knows the GPU.

use paper_fold::{EdgeKind, Panel, PlaneGeometry};
use paper_geom::{ConvexPolygon, DVec2, DVec3, LENGTH_EPS, Line2};

use crate::Exaggeration;

use super::crevice::{ClosingFold, closing_folds};
use super::faces::{FacePiece, pieces};
use super::flat::{Box2, PanelFrame, paper_centre, paper_edge};
use super::pile::Shown;

/// Parallel panels closer than this many paper thicknesses belong to one
/// stack. A stack of 30 layers is already thick for a paper plane; separate
/// parts of a plane lie farther apart.
const STACK_REACH_LAYERS: f64 = 32.0;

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
    band: f64,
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

/// Where another panel of the stack lay, seen from this panel: its corners
/// in this panel's [`PanelFrame`], with their heights.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CoverRef {
    pub(super) panel: usize,
    corners: Vec<DVec3>,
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
        let covers = all_covers(panels, &frames, thickness * STACK_REACH_LAYERS);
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
                    pieces: pieces(panel, &frames[index], &covers, shown.band, &overhangs),
                    kinds,
                    matches,
                    max_layers: 1 + covers.len() as u32,
                    covers: covers.iter().map(|cover| cover.reference.clone()).collect(),
                    folds,
                }
            })
            .collect();
        Stacking { band: shown.band, panels }
    }

    /// True if this stacking holds for `geometry`: the same panels on the
    /// paper, the same exaggeration, and every layer that lay on a panel
    /// still lying there: each of its corners, seen from the panel, within
    /// half the darkened band of where it lay. So a plane whose panels only
    /// move keeps its stacking, also when the layers of a stack move a
    /// little against each other, as those of a plane that bends in flight
    /// do (by a tenth of a millimetre at most in the throws measured); its
    /// darkening and layer counts are then off by less than half the band.
    /// A flap that opens leaves the band within a degree or two, and the
    /// stacking is worked out anew. A new stack that forms when two separate
    /// parts come to lie on each other is not noticed; it only misses the
    /// darkening and the layer count there.
    pub fn fits(&self, geometry: &PlaneGeometry, exaggeration: Exaggeration) -> bool {
        let thickness = geometry.paper().thickness.metres();
        let panels = geometry.panels();
        let moved = self.band / 2.0;
        self.band == Shown::new(thickness, exaggeration).band
            && self.panels.len() == panels.len()
            && self.panels.iter().zip(panels).all(|(stack, panel)| {
                let frame = PanelFrame::new(panel);
                stack.paper == panel.paper_points()
                    && stack.covers.iter().all(|cover| {
                        let corners = panels[cover.panel].outline();
                        corners.len() == cover.corners.len()
                            && corners
                                .iter()
                                .zip(&cover.corners)
                                .all(|(&now, &was)| frame.seen(now).distance(was) < moved)
                    })
            })
    }
}

/// One end of a crease match: an edge of a panel and a part of it, as
/// fractions of the way from its first corner to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct EdgePart {
    pub(super) panel: usize,
    pub(super) edge: usize,
    pub(super) from: f64,
    pub(super) to: f64,
}

/// Two panel edges that are the same crease of the paper, as far as they
/// overlap. `a.from` and `b.from` are the same point of the paper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CreaseMatch {
    pub(super) a: EdgePart,
    pub(super) b: EdgePart,
}

/// Every pair of crease edges that lie on the same line of the paper, overlap
/// there and belong to panels on opposite sides of it, in both orders.
///
/// The edges are sorted by the direction of their line, so only edges of
/// nearly the same direction are compared: a plane of a thousand panels has
/// thousands of crease edges.
fn crease_matches(panels: &[Panel], kinds: &[Vec<EdgeKind>]) -> Vec<CreaseMatch> {
    // Paper coordinates come from exact reflections, far finer than these.
    const ANGLE: f64 = 1e-6;
    const OFFSET: f64 = 1e-6;
    let centres: Vec<DVec2> = panels.iter().map(paper_centre).collect();
    // (direction of the line in 0..π, its distance from the origin, panel, edge)
    let mut lines: Vec<(f64, f64, usize, usize)> = Vec::new();
    for (p, panel) in panels.iter().enumerate() {
        for edge in (0..kinds[p].len()).filter(|&e| kinds[p][e] == EdgeKind::Crease) {
            let (a, b) = paper_edge(panel, edge);
            let Some(line) = Line2::through(a, b) else { continue };
            let dir = if line.dir().y < 0.0 || (line.dir().y == 0.0 && line.dir().x < 0.0) {
                -line.dir()
            } else {
                line.dir()
            };
            let angle = dir.y.atan2(dir.x);
            let offset = dir.perp().dot(a);
            lines.push((angle, offset, p, edge));
            // Directions near π are also near 0, with the offset turned round.
            if angle > std::f64::consts::PI - ANGLE {
                lines.push((angle - std::f64::consts::PI, -offset, p, edge));
            }
        }
    }
    lines.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut pairs = std::collections::BTreeSet::new();
    for (i, &(angle, offset, p, edge)) in lines.iter().enumerate() {
        for &(other_angle, other_offset, q, other_edge) in &lines[i + 1..] {
            if other_angle - angle > ANGLE {
                break;
            }
            if p != q && (offset - other_offset).abs() < OFFSET {
                pairs.insert(((p, edge), (q, other_edge)));
                pairs.insert(((q, other_edge), (p, edge)));
            }
        }
    }
    pairs
        .into_iter()
        .filter_map(|((p, edge), (q, other_edge))| shared_part(panels, &centres, (p, edge), (q, other_edge)))
        .collect()
}

/// The part that two crease edges on one line of the paper share, if their
/// panels lie on opposite sides of it.
fn shared_part(
    panels: &[Panel],
    centres: &[DVec2],
    (p, edge): (usize, usize),
    (q, other_edge): (usize, usize),
) -> Option<CreaseMatch> {
    const ON_LINE: f64 = 1e-7;
    let (a, b) = paper_edge(&panels[p], edge);
    let line = Line2::through(a, b)?;
    if line.signed_distance(centres[p]) * line.signed_distance(centres[q]) >= 0.0 {
        return None;
    }
    let (c, d) = paper_edge(&panels[q], other_edge);
    if line.signed_distance(c).abs() > ON_LINE || line.signed_distance(d).abs() > ON_LINE {
        return None;
    }
    let length = a.distance(b);
    let (sc, sd) = (line.param(c) - line.param(a), line.param(d) - line.param(a));
    let (from, to) = (sc.min(sd).max(0.0), sc.max(sd).min(length));
    if to - from <= ON_LINE {
        return None;
    }
    // Fractions along each edge of the shared part.
    let along_other = |s: f64| (line.at(line.param(a) + s) - c).length() / c.distance(d);
    Some(CreaseMatch {
        a: EdgePart { panel: p, edge, from: from / length, to: to / length },
        b: EdgePart { panel: q, edge: other_edge, from: along_other(from), to: along_other(to) },
    })
}

/// Another panel of the same stack that overlaps a panel, in the panel's 2D
/// frame.
#[derive(Debug, Clone)]
pub(super) struct Cover {
    pub(super) polygon: ConvexPolygon,
    /// True if it lies on the normal side of the panel.
    pub(super) above: bool,
    reference: CoverRef,
}

/// The box around `points`, grown by `margin` on every side.
pub(super) fn box3(points: &[DVec3], margin: f64) -> (DVec3, DVec3) {
    let start = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    let (min, max) = points.iter().fold(start, |(min, max), &p| (min.min(p), max.max(p)));
    (min - DVec3::splat(margin), max + DVec3::splat(margin))
}

/// The covers of every panel. Only panels whose boxes overlap are compared,
/// found by sweeping the boxes along `x`.
fn all_covers(panels: &[Panel], frames: &[PanelFrame], reach: f64) -> Vec<Vec<Cover>> {
    let boxes: Vec<(DVec3, DVec3)> = panels.iter().map(|panel| box3(panel.outline(), reach)).collect();
    let mut order: Vec<usize> = (0..panels.len()).collect();
    order.sort_by(|&a, &b| boxes[a].0.x.total_cmp(&boxes[b].0.x));
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); panels.len()];
    for (k, &i) in order.iter().enumerate() {
        for &j in &order[k + 1..] {
            if boxes[j].0.x >= boxes[i].1.x {
                break;
            }
            let ((a_min, a_max), (b_min, b_max)) = (boxes[i], boxes[j]);
            if a_min.cmplt(b_max).all() && b_min.cmplt(a_max).all() {
                near[i].push(j);
                near[j].push(i);
            }
        }
    }
    // In panel order, so the covers and the cuts do not depend on where the
    // plane lies.
    near.iter_mut().for_each(|list| list.sort_unstable());
    (0..panels.len()).map(|index| covers(panels, &frames[index], index, &near[index], reach)).collect()
}

/// The panels among `near` that belong to the stack of panel `index` and
/// overlap it.
pub(super) fn covers(panels: &[Panel], frame: &PanelFrame, index: usize, near: &[usize], reach: f64) -> Vec<Cover> {
    let panel = &panels[index];
    let flat: Vec<DVec2> = panel.outline().iter().map(|&p| frame.flat(p)).collect();
    let own_box = Box2::around(&flat);
    let Ok(own) = ConvexPolygon::new(flat) else {
        return Vec::new();
    };
    near.iter()
        .map(|&other| (other, &panels[other]))
        .filter(|(_, other)| other.normal().dot(panel.normal()).abs() > 1.0 - PARALLEL)
        .filter_map(|(index, other)| {
            let height = panel.normal().dot(other.outline()[0] - panel.outline()[0]);
            if height.abs() > reach || height.abs() < 1e-12 {
                return None;
            }
            let flat: Vec<DVec2> = other.outline().iter().map(|&p| frame.flat(p)).collect();
            if !own_box.overlaps(&Box2::around(&flat)) {
                return None;
            }
            if !overlap(&own, &flat) {
                return None;
            }
            let reference =
                CoverRef { panel: index, corners: other.outline().iter().map(|&p| frame.seen(p)).collect() };
            let polygon = ConvexPolygon::new(flat).ok()?;
            Some(Cover { polygon, above: height > 0.0, reference })
        })
        .collect()
}

/// True if a convex polygon and convex corners share some area: no edge of
/// either separates them. Allocates nothing, unlike a full intersection.
fn overlap(polygon: &ConvexPolygon, corners: &[DVec2]) -> bool {
    let separates = |a: DVec2, b: DVec2, inside: &[DVec2], other: &[DVec2]| {
        let normal = (b - a).perp();
        let length = normal.length();
        if length < 1e-15 {
            return false;
        }
        // The side of the edge where its own polygon lies.
        let sign = inside
            .iter()
            .map(|&p| normal.dot(p - a))
            .fold(0.0, |acc: f64, d| if d.abs() > acc.abs() { d } else { acc })
            .signum();
        other.iter().all(|&p| sign * normal.dot(p - a) / length <= LENGTH_EPS)
    };
    let own = polygon.vertices();
    let edges = |points: &[DVec2]| {
        let n = points.len();
        (0..n).map(move |i| (points[i], points[(i + 1) % n])).collect::<Vec<_>>()
    };
    !edges(own).into_iter().any(|(a, b)| separates(a, b, own, corners))
        && !edges(corners).into_iter().any(|(a, b)| separates(a, b, corners, own))
}

/// Normals of one stack are equal up to rounding; separate parts of a plane
/// differ by far more.
pub(super) const PARALLEL: f64 = 1e-6;
