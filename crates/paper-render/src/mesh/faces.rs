//! The two faces of a panel: its polygon cut into pieces along the layers
//! that lie on it and the flaps that fold over it ([`pieces`]), and the
//! triangles of each piece with their values for the shader ([`faces_of`]).
//! Pure geometry; the corners it returns become vertices in [`super::vertex`].

use paper_fold::{Panel, PaperSide};
use paper_geom::{ConvexPolygon, DVec2, DVec3, Line2};

use super::covers::{Cover, overlap};
use super::crevice::{CREVICE_SIDE_FADE, ClosingFold, CreviceSlots, EdgeBend, SIDES};
use super::flat::{Box2, PanelFrame, barycentric, cut_along, distance_outside, sides, widened};
use super::sag::Sag;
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
    pub(super) fan: usize,
    /// The corners, counter-clockwise, as weights of the fan triangle's
    /// corners: the panel's centre, and the start and end of edge `fan`.
    pub(super) corners: Vec<[f64; 3]>,
    layers: u32,
    /// Per face (along the normal, against it), per corner: the distance to
    /// the nearest layer lying on that face, at most the band; 0 under one.
    covered: [Vec<f64>; 2],
}

/// The fan triangles of a panel cut where the layers that overlap it begin
/// and end, and where the darkened band beside them ends; also where the
/// shade inside its folds ends, along their `overhangs` in the panel's 2D
/// frame (see [`ClosingFold`]), and along `steps`: where its [`Sag`] can
/// change.
///
/// First the panel is cut into regions along those outlines; then each fan
/// triangle is intersected with each region it meets. With `steps` the
/// pieces also meet corner to corner, and the sides they share come back as
/// [`Seam`]s, for the risers between pieces that lie apart.
pub(super) fn pieces(
    panel: &Panel,
    frame: &PanelFrame,
    covers: &[Cover],
    band: f64,
    overhangs: &[ConvexPolygon],
    steps: &[ConvexPolygon],
) -> (Vec<FacePiece>, Vec<Seam>) {
    let outline = panel.outline();
    let n = outline.len();
    let flat_outline: Vec<DVec2> = outline.iter().map(|&p| frame.flat(p)).collect();
    let Ok(whole) = ConvexPolygon::new(flat_outline.clone()) else { return (Vec::new(), Vec::new()) };

    let faded: Vec<Option<ConvexPolygon>> =
        overhangs.iter().map(|overhang| widened(overhang, CREVICE_SIDE_FADE)).collect();
    let widened: Vec<Option<ConvexPolygon>> = covers.iter().map(|cover| widened(&cover.polygon, band)).collect();
    let cuts = (widened.iter().chain(&faded).flatten())
        .chain(covers.iter().map(|cover| &cover.polygon))
        .chain(overhangs)
        .chain(steps);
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
    let fans: Vec<[DVec2; 3]> = (0..n).map(|i| [centre, flat_outline[i], flat_outline[(i + 1) % n]]).collect();
    // (fan, corners in the frame, region)
    let mut cut: Vec<(usize, Vec<DVec2>, &Region)> = Vec::new();
    for (i, flat) in fans.iter().enumerate() {
        let Ok(fan) = ConvexPolygon::new(flat.to_vec()) else { continue };
        let fan_bounds = Box2::around(fan.vertices());
        for region in regions.iter().filter(|region| region.bounds.overlaps(&fan_bounds)) {
            let Some(piece) = region.polygon.intersection(&fan) else { continue };
            cut.push((i, piece.vertices().to_vec(), region));
        }
    }
    let seams: Vec<Seam> = if steps.is_empty() {
        Vec::new()
    } else {
        let flat: Vec<&[DVec2]> = cut.iter().map(|(_, corners, _)| corners.as_slice()).collect();
        shared_sides(&flat)
            .into_iter()
            .map(|(piece, ends, other)| Seam {
                piece,
                ends: ends.map(|end| barycentric(fans[cut[piece].0], end)),
                other,
            })
            .collect()
    };
    let pieces = cut
        .into_iter()
        .map(|(fan, vertices, region)| FacePiece {
            fan,
            corners: vertices.iter().map(|&point| barycentric(fans[fan], point)).collect(),
            layers: region.layers,
            covered: [0, 1].map(|k| vertices.iter().map(|&point| covered(k, region, point)).collect()),
        })
        .collect();
    (pieces, seams)
}

/// A stretch of side that two pieces of a panel share: from `ends[0]` to
/// `ends[1]` along a side of piece `piece`, as weights of its fan triangle's
/// corners (as [`FacePiece::corners`]), which piece `other` has too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Seam {
    pub(super) piece: usize,
    ends: [[f64; 3]; 2],
    pub(super) other: usize,
}

/// Corners closer than this, in metres, are one corner.
const SAME_CORNER: f64 = 1e-9;

/// The stretches of side that the convex `pieces` (counter-clockwise) share:
/// `(piece, [from, to], other)`, the stretch along a side of `piece` that
/// piece `other` has too, the other way round.
///
/// Every corner stands for the one corner among all that lies at its place;
/// a side is cut where a corner of another piece lies inside it. Then two
/// pieces that touch along a stretch both have it, with the same ends.
fn shared_sides(pieces: &[&[DVec2]]) -> Vec<(usize, [DVec2; 2], usize)> {
    let mut all: Vec<DVec2> = pieces.iter().flat_map(|corners| corners.iter().copied()).collect();
    all.sort_by(|a, b| a.x.total_cmp(&b.x));
    // One corner for each place, sorted along x.
    let mut points: Vec<DVec2> = Vec::with_capacity(all.len());
    for point in all {
        let start = points.partition_point(|p| p.x < point.x - SAME_CORNER);
        if !points[start..].iter().any(|p| p.distance(point) < SAME_CORNER) {
            let at = points.partition_point(|p| p.x <= point.x);
            points.insert(at, point);
        }
    }
    let near = |low: f64, high: f64| {
        let start = points.partition_point(|p| p.x < low - SAME_CORNER);
        points[start..].iter().take_while(move |p| p.x <= high + SAME_CORNER).copied()
    };
    let one = |point: DVec2| {
        near(point.x, point.x).min_by(|a, b| a.distance(point).total_cmp(&b.distance(point))).unwrap_or(point)
    };
    // Each piece's sides, cut at the corners inside them.
    let stretches: Vec<Vec<[DVec2; 2]>> = pieces
        .iter()
        .map(|corners| {
            let own: Vec<DVec2> = corners.iter().map(|&corner| one(corner)).collect();
            let n = own.len();
            (0..n)
                .flat_map(|i| {
                    let (a, b) = (own[i], own[(i + 1) % n]);
                    let along = b - a;
                    let length = along.length().max(SAME_CORNER);
                    let mut stops: Vec<(f64, DVec2)> = near(a.x.min(b.x), a.x.max(b.x))
                        .filter(|&p| (p - a).perp_dot(along).abs() / length < SAME_CORNER)
                        .map(|p| ((p - a).dot(along) / length, p))
                        .filter(|&(s, _)| s > SAME_CORNER && s < length - SAME_CORNER)
                        .collect();
                    stops.sort_by(|x, y| x.0.total_cmp(&y.0));
                    let stops: Vec<DVec2> =
                        std::iter::once(a).chain(stops.into_iter().map(|(_, p)| p)).chain([b]).collect();
                    stops.windows(2).map(|w| [w[0], w[1]]).collect::<Vec<_>>()
                })
                .collect()
        })
        .collect();
    let key = |[a, b]: [DVec2; 2]| [a.x.to_bits(), a.y.to_bits(), b.x.to_bits(), b.y.to_bits()];
    let mut owners = std::collections::HashMap::new();
    for (piece, sides) in stretches.iter().enumerate() {
        for &stretch in sides {
            owners.insert(key(stretch), piece);
        }
    }
    let mut shared = Vec::new();
    for (piece, sides) in stretches.iter().enumerate() {
        for &[a, b] in sides {
            if let Some(&other) = owners.get(&key([b, a])) {
                shared.push((piece, [a, b], other));
            }
        }
    }
    shared
}

/// What shades the faces of a panel besides its layers: how its edges bend,
/// the folds that can close over it and the crevice slots of each face.
pub(super) struct FaceShade<'a> {
    pub(super) bends: &'a [EdgeBend],
    pub(super) folds: &'a [ClosingFold],
    pub(super) slots: &'a [CreviceSlots; 2],
}

/// The pieces of a panel's faces in its 2D frame: for each, its corners
/// and its middle.
pub(super) fn flat_pieces(panel: &Panel, pieces: &[FacePiece]) -> Vec<(Vec<DVec2>, DVec2)> {
    let frame = PanelFrame::new(panel);
    let outline = panel.outline();
    let n = outline.len();
    let centre = frame.flat(outline.iter().sum::<DVec3>() / n as f64);
    pieces
        .iter()
        .map(|piece| {
            let fan = [centre, frame.flat(outline[piece.fan]), frame.flat(outline[(piece.fan + 1) % n])];
            let points: Vec<DVec2> =
                piece.corners.iter().map(|&[w0, w1, w2]| fan[0] * w0 + fan[1] * w1 + fan[2] * w2).collect();
            let middle = points.iter().sum::<DVec2>() / points.len() as f64;
            (points, middle)
        })
        .collect()
}

/// How far the layer of a panel (`layer` and its `frame`) has stepped over
/// the area with these `corners` (points of space), at least and at most,
/// along `normal`: over its `flat` pieces ([`flat_pieces`]) that overlap the
/// area and their `steps`. (0, 0) where none overlaps it.
pub(super) fn stepped_over(
    (layer, frame): (&Panel, &PanelFrame),
    (flat, steps): (&[(Vec<DVec2>, DVec2)], &[f64]),
    corners: &[DVec3],
    normal: DVec3,
) -> (f64, f64) {
    let Ok(area) = ConvexPolygon::new(corners.iter().map(|&corner| frame.flat(corner)).collect()) else {
        return (0.0, 0.0);
    };
    let reach = Box2::around(area.vertices());
    let over = flat
        .iter()
        .zip(steps)
        .filter(|((outline, _), _)| reach.overlaps(&Box2::around(outline)) && overlap(&area, outline))
        .map(|(_, &step)| step);
    let (least, most) =
        over.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), step| (low.min(step), high.max(step)));
    if least > most {
        return (0.0, 0.0);
    }
    let way = layer.normal().dot(normal);
    if way > 0.0 { (least * way, most * way) } else { (most * way, least * way) }
}

/// How far each piece of a panel's faces steps from the panel along its
/// normal, as drawn: the same all over a piece.
///
/// Each piece steps as far as the levels ask ([`Sag::offset`]), none in a
/// held strip ([`Sag::holds`]), and no deeper than it can without passing a
/// layer between it and its anchor as that layer is drawn ([`Sag::deepest`];
/// the layer of panel `j` has stepped `stepped(j, corners)` over the piece
/// with these corners). The layers nearer the anchor must have their steps
/// already.
pub(super) fn piece_steps(
    panel: &Panel,
    pieces: &[FacePiece],
    sag: &Sag,
    stepped: impl Fn(usize, &[DVec3]) -> (f64, f64),
) -> Vec<f64> {
    if !sag.sinks() {
        return vec![0.0; pieces.len()];
    }
    let frame = PanelFrame::new(panel);
    let in_space = |point: DVec2| frame.origin + frame.u * point.x + frame.v * point.y;
    flat_pieces(panel, pieces)
        .into_iter()
        .map(|(corners, middle)| {
            if sag.holds(middle) {
                return 0.0;
            }
            let corners: Vec<DVec3> = corners.into_iter().map(in_space).collect();
            let depth = sag.offset(middle).abs().min(sag.deepest(middle, |other| stepped(other, &corners)));
            sag.toward() * depth
        })
        .collect()
}

/// What the triangles of a [`Run`] are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RunKind {
    /// A face piece, which the folds that close over it shade.
    Face,
    /// The risers of a piece (D94): lit like a rim, no fold shades them.
    Riser,
}

/// Triangles of one fan triangle of a panel, on one side of the paper.
pub(super) struct Run {
    /// The edge whose crease these triangles show.
    pub(super) edge: usize,
    /// 1 on the face along the panel's normal, -1 on the other.
    pub(super) side: f64,
    pub(super) kind: RunKind,
    pub(super) triangles: Vec<[Corner; 3]>,
}

/// Both faces of a panel: the side along the normal and the side against
/// it. Each is a fan around the panel's centre, so each triangle touches
/// exactly one edge and the distance to that edge is linear across it.
///
/// The triangles come in runs ([`Run`]) that share the edge they touch, the
/// side of the paper and what they are. Each piece lies `steps` from the
/// panel (see [`piece_steps`]) with the reach of its [`Sag`], where the
/// layer of panel `j` has stepped `stepped(j, corners)` over the piece with
/// these corners; where two pieces of a `seam` lie apart, a riser on each
/// face joins them, as a sheet steps down over the end of a layer under it.
pub(super) fn faces_of(
    panel: &Panel,
    lift: DVec3,
    sag: &Sag,
    shade: &FaceShade,
    (pieces, seams): (&[FacePiece], &[Seam]),
    (steps, stepped): (&[f64], impl Fn(usize, &[DVec3]) -> (f64, f64)),
    shown: &Shown,
) -> Vec<Run> {
    let outline = panel.outline();
    let paper = panel.paper_points();
    let n = outline.len();
    let frame = PanelFrame::new(panel);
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
    let flat = flat_pieces(panel, pieces);
    let mut runs = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        let (i, j) = (piece.fan, (piece.fan + 1) % n);
        let bend = &bends[i];
        let fan = [frame.flat(centre), frame.flat(outline[i]), frame.flat(outline[j])];
        let at = |[w0, w1, w2]: [f64; 3]| fan[0] * w0 + fan[1] * w1 + fan[2] * w2;
        let middle = flat[index].1;
        let on_panel: Vec<DVec3> =
            piece.corners.iter().map(|&[w0, w1, w2]| centre * w0 + outline[i] * w1 + outline[j] * w2).collect();
        let reach = sag.reach(middle, steps[index], |other| stepped(other, &on_panel), shown);
        let wall = match reach {
            [StackReach::Face { behind, ahead }, _] => StackReach::Wall { across: behind + ahead },
            [wall, _] => wall,
        };
        let step = panel.normal() * steps[index];
        // The stretches where the piece next to this one lies lower along
        // the normal, with the way into that piece.
        let lower: Vec<(&Seam, DVec3)> = seams
            .iter()
            .filter(|seam| seam.piece == index && steps[seam.other] < steps[index] - 1e-12)
            .map(|seam| {
                let [a, b] = seam.ends.map(&at);
                let into = -(b - a).perp().normalize();
                (seam, frame.u * into.x + frame.v * into.y)
            })
            .collect();
        for (k, (side, paper_side)) in SIDES.into_iter().zip([facing, away]).enumerate() {
            let normal = panel.normal() * side;
            let offset = lift + normal * shown.half();
            // The point with these weights on the piece, with `covered`.
            let point = |[w0, w1, w2]: [f64; 3], covered: f64| {
                let on_paper = paper_centre * w0 + paper[i] * w1 + paper[j] * w2;
                Corner {
                    position: centre * w0 + outline[i] * w1 + outline[j] * w2 + offset + step,
                    normal,
                    paper: on_paper,
                    edge_distance: distances[i] * w0,
                    crease: bend.crease,
                    bend: bend.bend * side,
                    layers: piece.layers,
                    stack_reach: reach[k],
                    covered,
                    surface: Surface::Face(paper_side),
                    crevice: Crevice { distance: slots[k].distances(folds, on_paper), depth: depths[k] },
                }
            };
            let corner = |c: usize| point(piece.corners[c], piece.covered[k][c]);
            let triangles = (1..piece.corners.len() - 1).map(|c| [corner(0), corner(c), corner(c + 1)]).collect();
            runs.push(Run { edge: i, side, kind: RunKind::Face, triangles });
            let mut risers = Vec::new();
            // A riser down each step: the face along the normal faces the
            // lower piece, the other face faces this one. Like a rim, it is
            // lit by its own normal: in the open, and no fold shades it.
            for &(seam, into) in &lower {
                let riser = into * side;
                let drop = panel.normal() * (steps[seam.other] - steps[index]);
                let [high_a, high_b] = seam.ends.map(|ends| Corner {
                    normal: riser,
                    stack_reach: wall,
                    crevice: Crevice::default(),
                    ..point(ends, shown.band())
                });
                let low = |high: Corner| Corner { position: high.position + drop, ..high };
                risers.push([high_a, high_b, low(high_b)]);
                risers.push([high_a, low(high_b), low(high_a)]);
            }
            if !risers.is_empty() {
                runs.push(Run { edge: i, side, kind: RunKind::Riser, triangles: risers });
            }
        }
    }
    runs
}

/// The parts of edge `edge` of a panel that its pieces touch, as fractions
/// of the way along it, each with how far its piece steps (`steps`): what a
/// rim along that edge follows.
pub(super) fn edge_steps(pieces: &[FacePiece], steps: &[f64], edge: usize) -> Vec<(f64, f64, f64)> {
    let mut parts: Vec<(f64, f64, f64)> = pieces
        .iter()
        .zip(steps)
        .filter(|(piece, _)| piece.fan == edge)
        .filter_map(|(piece, &step)| {
            let along = piece.corners.iter().filter(|&&[w0, _, _]| w0.abs() < 1e-9).map(|&[_, _, w2]| w2);
            let (from, to) = along.fold((f64::MAX, f64::MIN), |(from, to), s| (from.min(s), to.max(s)));
            (to - from > 1e-9).then_some((from, to, step))
        })
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    parts
}
