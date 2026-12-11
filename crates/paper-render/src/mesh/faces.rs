//! The two faces of a panel: its polygon cut into pieces along the layers
//! that lie on it and the flaps that fold over it ([`pieces`]), and the
//! triangles of each piece with their values for the shader ([`faces_of`]).
//! Pure geometry; the corners it returns become vertices in [`super::vertex`].

use paper_fold::{Panel, PaperSide};
use paper_geom::{ConvexPolygon, DVec2, DVec3, Line2};

use super::covers::Cover;
use super::crevice::{CREVICE_SIDE_FADE, ClosingFold, CreviceSlots, EdgeBend, SIDES};
use super::flat::{Box2, PanelFrame, barycentric, cut_along, distance_outside, sides, widened};
use super::shown::Shown;
use super::vertex::{Corner, Crevice, StackReach, Surface};

/// A part of a panel where the same layers lie.
#[derive(Debug, Clone)]
struct Region {
    polygon: ConvexPolygon,
    bounds: Box2,
    /// Layers of paper here, the panel's own included.
    layers: u32,
    /// Whether a layer lies on the face along the normal, and against it.
    hidden: [bool; 2],
}

/// A layer lying on one face: the [`sides`] of its outline, and the box its
/// darkened band fits in.
struct Neighbour {
    sides: Vec<Line2>,
    reach: Box2,
}

/// A convex part of one fan triangle of a panel's faces (see [`faces_of`]),
/// where the same layers lie.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FacePiece {
    /// The fan triangle: the one on edge `fan` of the panel.
    fan: usize,
    /// The corners, counter-clockwise, as weights of the fan triangle's
    /// corners: the panel's centre, and the start and end of edge `fan`.
    corners: Vec<[f64; 3]>,
    layers: u32,
    /// Per face (along the normal, against it), per corner: the distance to
    /// the nearest layer lying on that face, at most the band; 0 under one.
    covered: [Vec<f64>; 2],
}

/// The fan triangles of a panel cut where the layers that overlap it begin
/// and end, and where the darkened band beside them ends; also where the
/// shade inside its folds ends, along their `overhangs` in the panel's 2D
/// frame (see [`ClosingFold`]).
///
/// First the panel is cut into regions along those outlines; then each fan
/// triangle is intersected with each region it meets.
pub(super) fn pieces(
    panel: &Panel,
    frame: &PanelFrame,
    covers: &[Cover],
    band: f64,
    overhangs: &[ConvexPolygon],
) -> Vec<FacePiece> {
    let outline = panel.outline();
    let n = outline.len();
    let flat_outline: Vec<DVec2> = outline.iter().map(|&p| frame.flat(p)).collect();
    let Ok(whole) = ConvexPolygon::new(flat_outline.clone()) else { return Vec::new() };

    let faded: Vec<Option<ConvexPolygon>> =
        overhangs.iter().map(|overhang| widened(overhang, CREVICE_SIDE_FADE)).collect();
    let widened: Vec<Option<ConvexPolygon>> = covers.iter().map(|cover| widened(&cover.polygon, band)).collect();
    let cuts =
        (widened.iter().chain(&faded).flatten()).chain(covers.iter().map(|cover| &cover.polygon)).chain(overhangs);
    let regions: Vec<Region> = cuts
        .fold(vec![whole], cut_along)
        .into_iter()
        .map(|polygon| {
            let inside = polygon.centroid();
            let lying = |above: bool| covers.iter().any(|c| c.above == above && c.polygon.contains(inside));
            Region {
                bounds: Box2::around(polygon.vertices()),
                layers: 1 + covers.iter().filter(|cover| cover.polygon.contains(inside)).count() as u32,
                hidden: [lying(true), lying(false)],
                polygon,
            }
        })
        .collect();
    // The layers lying on each face: above for the face along the normal.
    let neighbours: [Vec<Neighbour>; 2] = [true, false].map(|above| {
        covers
            .iter()
            .zip(&widened)
            .filter(|(cover, _)| cover.above == above)
            .map(|(cover, wide)| Neighbour {
                sides: sides(&cover.polygon),
                reach: Box2::around(wide.as_ref().unwrap_or(&cover.polygon).vertices()),
            })
            .collect()
    });
    let covered = |k: usize, region: &Region, point: DVec2| {
        if region.hidden[k] {
            return 0.0;
        }
        neighbours[k]
            .iter()
            .filter(|neighbour| neighbour.reach.contains(point))
            .map(|neighbour| distance_outside(&neighbour.sides, point))
            .fold(band, f64::min)
    };

    let centre = flat_outline.iter().sum::<DVec2>() / n as f64;
    let mut pieces = Vec::new();
    for i in 0..n {
        let flat = [centre, flat_outline[i], flat_outline[(i + 1) % n]];
        let Ok(fan) = ConvexPolygon::new(flat.to_vec()) else { continue };
        let fan_bounds = Box2::around(fan.vertices());
        for region in regions.iter().filter(|region| region.bounds.overlaps(&fan_bounds)) {
            let Some(piece) = region.polygon.intersection(&fan) else { continue };
            let vertices = piece.vertices();
            pieces.push(FacePiece {
                fan: i,
                corners: vertices.iter().map(|&point| barycentric(flat, point)).collect(),
                layers: region.layers,
                covered: [0, 1].map(|k| vertices.iter().map(|&point| covered(k, region, point)).collect()),
            });
        }
    }
    pieces
}

/// What shades the faces of a panel besides its layers: how its edges bend,
/// the folds that can close over it and the crevice slots of each face.
pub(super) struct FaceShade<'a> {
    pub(super) bends: &'a [EdgeBend],
    pub(super) folds: &'a [ClosingFold],
    pub(super) slots: &'a [CreviceSlots; 2],
}

/// Both faces of a panel: the side along the normal and the side against
/// it. Each is a fan around the panel's centre, so each triangle touches
/// exactly one edge and the distance to that edge is linear across it.
///
/// The triangles come in runs that share the edge they touch and the side
/// of the paper: `(edge, side, triangles)`, the side 1 along the normal and
/// -1 against it. `stack_reach` is how far the paper stacked with the
/// panel reaches from each face ([`super::pile::stack_reach`]).
pub(super) fn faces_of(
    panel: &Panel,
    lift: DVec3,
    stack_reach: [StackReach; 2],
    shade: &FaceShade,
    pieces: &[FacePiece],
    shown: &Shown,
) -> Vec<(usize, f64, Vec<[Corner; 3]>)> {
    let outline = panel.outline();
    let paper = panel.paper_points();
    let n = outline.len();
    // The mean of the corners lies inside a convex polygon, and the map from
    // space to paper is affine, so the two means correspond.
    let centre = outline.iter().sum::<DVec3>() / n as f64;
    let paper_centre = paper.iter().sum::<DVec2>() / n as f64;
    // The distance from the centre to each edge.
    let distances: Vec<f64> = (0..n)
        .map(|i| {
            let along = (outline[(i + 1) % n] - outline[i]).normalize();
            let to_centre = centre - outline[i];
            (to_centre - along * along.dot(to_centre)).length()
        })
        .collect();
    let facing = panel.facing();
    let away = match facing {
        PaperSide::Front => PaperSide::Back,
        PaperSide::Back => PaperSide::Front,
    };
    let FaceShade { bends, folds, slots } = shade;
    let depths = [0, 1].map(|k| slots[k].depths(folds, bends, SIDES[k]));
    let mut runs = Vec::new();
    for piece in pieces {
        let (i, j) = (piece.fan, (piece.fan + 1) % n);
        let bend = &bends[i];
        for (k, (side, paper_side)) in SIDES.into_iter().zip([facing, away]).enumerate() {
            let normal = panel.normal() * side;
            let offset = lift + normal * shown.half();
            let corner = |c: usize| {
                let [w0, w1, w2] = piece.corners[c];
                let on_paper = paper_centre * w0 + paper[i] * w1 + paper[j] * w2;
                Corner {
                    position: centre * w0 + outline[i] * w1 + outline[j] * w2 + offset,
                    normal,
                    paper: on_paper,
                    edge_distance: distances[i] * w0,
                    crease: bend.crease,
                    bend: bend.bend * side,
                    layers: piece.layers,
                    stack_reach: stack_reach[k],
                    covered: piece.covered[k][c],
                    surface: Surface::Face(paper_side),
                    crevice: Crevice { distance: slots[k].distances(folds, on_paper), depth: depths[k] },
                }
            };
            let triangles = (1..piece.corners.len() - 1).map(|c| [corner(0), corner(c), corner(c + 1)]).collect();
            runs.push((i, side, triangles));
        }
    }
    runs
}
