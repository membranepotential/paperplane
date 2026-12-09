//! The crease pattern: the unfolded sheet divided into faces by creases and
//! guide lines, as a mesh of vertices, edges and faces in paper coordinates.

use std::collections::BTreeMap;

use paper_geom::{ConvexPolygon, DVec2, LENGTH_EPS, Line2};

use crate::{Facet, Packet};

/// What an edge of the crease pattern is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Assignment {
    /// The sheet's edge.
    Boundary,
    Mountain,
    Valley,
    /// A guide line, or a crease that later folds laid flat again.
    Flat,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Edge {
    pub from: usize,
    pub to: usize,
    pub assignment: Assignment,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CreasePattern {
    pub vertices: Vec<DVec2>,
    pub edges: Vec<Edge>,
    /// Vertex positions, counter-clockwise. A vertex where another crease
    /// meets the side of a face is a corner of that face too.
    pub faces: Vec<Vec<usize>>,
}

impl CreasePattern {
    pub fn of(packet: &Packet) -> Self {
        let guides: Vec<Line2Segment> = packet.guides().filter_map(Line2Segment::new).collect();
        // Each face with the position of the facet it belongs to.
        let polygons: Vec<(ConvexPolygon, usize)> = packet
            .facets()
            .iter()
            .enumerate()
            .flat_map(|(i, facet)| split_by_guides(&facet.outline, &guides).into_iter().map(move |p| (p, i)))
            .collect();

        let mut vertices: Vec<DVec2> = Vec::new();
        for (polygon, _) in &polygons {
            for &corner in polygon.vertices() {
                if !vertices.iter().any(|v| v.distance(corner) < LENGTH_EPS) {
                    vertices.push(corner);
                }
            }
        }
        // Every corner was added above, or lies on a vertex added before it.
        let index_of = |p: DVec2| vertices.iter().position(|v| v.distance(p) < LENGTH_EPS);

        let faces: Vec<Vec<usize>> = polygons
            .iter()
            .map(|(polygon, _)| {
                let mut ring = Vec::new();
                for (a, b) in polygon.edges() {
                    ring.extend(index_of(a));
                    ring.extend(vertices_inside(&vertices, a, b));
                }
                ring
            })
            .collect();

        // For every undirected edge, the faces on its sides.
        let mut sides: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for (face, ring) in faces.iter().enumerate() {
            for (k, &a) in ring.iter().enumerate() {
                let b = ring[(k + 1) % ring.len()];
                sides.entry((a.min(b), a.max(b))).or_default().push(face);
            }
        }
        let facets = packet.facets();
        let edges = sides
            .into_iter()
            .map(|((from, to), faces)| {
                let assignment = match faces.as_slice() {
                    [first, second, ..] => {
                        let (a, b) = (polygons[*first].1, polygons[*second].1);
                        fold_assignment(facets, a, b)
                    }
                    _ => Assignment::Boundary,
                };
                Edge { from, to, assignment }
            })
            .collect();
        CreasePattern { vertices, edges, faces }
    }
}

/// How the paper folds at the crease between facets `a` and `b`, seen from
/// the front of the sheet.
fn fold_assignment(facets: &[Facet], a: usize, b: usize) -> Assignment {
    if a == b {
        return Assignment::Flat;
    }
    let (pa, pb) = (&facets[a].placement, &facets[b].placement);
    let same_place = [DVec2::ZERO, DVec2::X, DVec2::Y].iter().all(|&p| pa.apply(p).distance(pb.apply(p)) < LENGTH_EPS);
    if same_place {
        return Assignment::Flat;
    }
    // Both facets lie on the same side of the crease, one above the other.
    // If `b` lies on the side that the front of `a` faces, the front closes
    // up toward the viewer: a valley.
    let b_above = b > a;
    let a_face_up = !pa.is_mirrored();
    if b_above == a_face_up { Assignment::Valley } else { Assignment::Mountain }
}

/// The vertices strictly inside the segment from `a` to `b`, ordered from `a`.
fn vertices_inside(vertices: &[DVec2], a: DVec2, b: DVec2) -> Vec<usize> {
    let Some(line) = Line2::through(a, b) else { return Vec::new() };
    let length = a.distance(b);
    let mut inside: Vec<(f64, usize)> = vertices
        .iter()
        .enumerate()
        .filter_map(|(i, &v)| {
            let t = line.param(v);
            (line.signed_distance(v).abs() < LENGTH_EPS && t > LENGTH_EPS && t < length - LENGTH_EPS).then_some((t, i))
        })
        .collect();
    inside.sort_by(|x, y| x.0.total_cmp(&y.0));
    inside.into_iter().map(|(_, i)| i).collect()
}

/// A guide line on the sheet.
#[derive(Debug, Clone, Copy)]
struct Line2Segment {
    line: Line2,
    length: f64,
}

impl Line2Segment {
    fn new((from, to): (DVec2, DVec2)) -> Option<Self> {
        Some(Line2Segment { line: Line2::through(from, to)?, length: from.distance(to) })
    }

    /// True if the part of the line inside `polygon` belongs to the segment.
    /// A guide crosses the facet it was creased on from side to side, and
    /// facets only get smaller later, so testing the middle is enough.
    fn crosses(&self, polygon: &ConvexPolygon) -> bool {
        polygon.line_interval(&self.line).is_some_and(|(enter, exit)| {
            let middle = (enter + exit) / 2.0;
            middle > -LENGTH_EPS && middle < self.length + LENGTH_EPS
        })
    }
}

fn split_by_guides(outline: &ConvexPolygon, guides: &[Line2Segment]) -> Vec<ConvexPolygon> {
    let mut pieces = vec![outline.clone()];
    for guide in guides {
        pieces = pieces
            .into_iter()
            .flat_map(|piece| {
                if !guide.crosses(&piece) {
                    return vec![piece];
                }
                let split = piece.split(&guide.line);
                match (split.left, split.right) {
                    (Some(left), Some(right)) => vec![left, right],
                    // Along an edge: nothing to split.
                    _ => vec![piece],
                }
            })
            .collect();
    }
    pieces
}
