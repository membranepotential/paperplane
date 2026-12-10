//! The crease pattern: the unfolded sheet divided into faces by creases and
//! guide lines, as a mesh of vertices, edges and faces in paper coordinates.
//! It answers [`Packet::landmarks`] and [`Packet::creases`].
//!
//! The pattern is built anew from the packet on every query (decision D6:
//! nothing is stored that could go stale). Its cost grows about in step
//! with the number of faces: corners are looked up in a grid of cells, see
//! [`VertexGrid`], and never compared with all other corners.

use std::collections::BTreeMap;

use paper_geom::{ConvexPolygon, DVec2, LENGTH_EPS, Line2};

use crate::detail::FINEST_DETAIL;
use crate::overlap::Bounds;
use crate::{Facet, Packet, PaperPoint, SheetSize};

impl Packet {
    /// The points that a fold line can snap to (decision D7): the corners
    /// of the sheet, the ends and crossings of creases and guide lines, and
    /// the middles between two neighbours of these along an edge of the
    /// sheet or a crease. The corners, ends and crossings come first.
    ///
    /// The time grows about in step with the number of landmarks; see the
    /// folding doc for measurements.
    pub fn landmarks(&self) -> Vec<Landmark> {
        crate::probe::count();
        CreasePattern::of(self).landmarks(self)
    }

    /// All creases on the unfolded sheet: the crease pattern. Long creases
    /// come in pieces, split wherever another crease meets them.
    pub fn creases(&self) -> Vec<Crease> {
        crate::probe::count();
        let pattern = CreasePattern::of(self);
        pattern
            .edges
            .iter()
            .filter_map(|edge| {
                let kind = match edge.assignment {
                    Assignment::Boundary => return None,
                    Assignment::Mountain => CreaseKind::Mountain,
                    Assignment::Valley => CreaseKind::Valley,
                    Assignment::Flat => CreaseKind::Guide,
                };
                Some(Crease { from: pattern.vertices[edge.from], to: pattern.vertices[edge.to], kind })
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreaseKind {
    Mountain,
    Valley,
    /// Folded and unfolded again.
    Guide,
}

/// A crease as a segment on the unfolded sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crease {
    pub from: DVec2,
    pub to: DVec2,
    pub kind: CreaseKind,
}

/// What a landmark is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandmarkKind {
    /// One of the four corners of the sheet.
    SheetCorner,
    /// Where a crease or guide line meets the edge of the sheet.
    CreaseEnd,
    /// Where creases or guide lines meet or cross inside the sheet.
    CreaseCrossing,
    /// The middle of a stretch of the sheet's edge, between two neighbouring
    /// corners and crease ends.
    EdgeMidpoint,
    /// The middle of a piece of a crease or guide line, between two
    /// neighbouring ends and crossings.
    CreaseMidpoint,
}

/// A point that a fold line can snap to (decision D7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landmark {
    /// On the unfolded sheet. A line construction names the landmark by this.
    pub point: PaperPoint,
    /// Where the point lies on the packet.
    pub on_packet: DVec2,
    pub kind: LandmarkKind,
}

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
    /// A face that the edge is a side of.
    pub face: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CreasePattern {
    pub vertices: Vec<DVec2>,
    pub edges: Vec<Edge>,
    /// Vertex positions, counter-clockwise. A vertex where another crease
    /// meets the side of a face is a corner of that face too.
    pub faces: Vec<Vec<usize>>,
    /// For each face, the position of the facet that it is a part of.
    pub facets: Vec<usize>,
}

impl CreasePattern {
    pub fn of(packet: &Packet) -> Self {
        let guides = GuideLine::all(packet);
        // Each face with the position of the facet it belongs to.
        let polygons: Vec<(ConvexPolygon, usize)> = packet
            .facets()
            .iter()
            .enumerate()
            .flat_map(|(i, facet)| split_by_guides(&facet.outline, &guides).into_iter().map(move |p| (p, i)))
            .collect();

        let corners = polygons.iter().map(|(polygon, _)| polygon.vertices().len()).sum();
        let mut grid = VertexGrid::new(packet.paper().size, corners);
        for (polygon, _) in &polygons {
            for &corner in polygon.vertices() {
                grid.insert(corner);
            }
        }

        let faces: Vec<Vec<usize>> = polygons
            .iter()
            .map(|(polygon, _)| {
                let mut ring = Vec::new();
                for (a, b) in polygon.edges() {
                    // Every corner was inserted above.
                    ring.extend(grid.find(a));
                    ring.extend(grid.inside(a, b));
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
                Edge { from, to, assignment, face: faces[0] }
            })
            .collect();
        let facets = polygons.iter().map(|&(_, facet)| facet).collect();
        CreasePattern { vertices: grid.vertices, edges, faces, facets }
    }

    /// The landmarks of the pattern: its vertices, then the middles of its
    /// edges.
    pub fn landmarks(&self, packet: &Packet) -> Vec<Landmark> {
        // A facet that holds each vertex, and whether the vertex lies on
        // the edge of the sheet.
        let mut facet_at = vec![0; self.vertices.len()];
        for (ring, &facet) in self.faces.iter().zip(&self.facets) {
            for &vertex in ring {
                facet_at[vertex] = facet;
            }
        }
        let mut on_the_edge = vec![false; self.vertices.len()];
        for edge in self.edges.iter().filter(|edge| edge.assignment == Assignment::Boundary) {
            on_the_edge[edge.from] = true;
            on_the_edge[edge.to] = true;
        }
        let SheetSize { width, height } = packet.paper().size;
        let sheet_corners = [DVec2::ZERO, DVec2::new(width, 0.0), DVec2::new(width, height), DVec2::new(0.0, height)];
        // A point on a crease belongs to two facets; both place it alike.
        let landmark = |facet: usize, point: DVec2, kind: LandmarkKind| Landmark {
            point: PaperPoint(point),
            on_packet: packet.facets()[facet].placement.apply(point),
            kind,
        };
        let corners = self.vertices.iter().enumerate().map(|(vertex, &point)| {
            let kind = if sheet_corners.iter().any(|corner| corner.distance(point) < FINEST_DETAIL) {
                LandmarkKind::SheetCorner
            } else if on_the_edge[vertex] {
                LandmarkKind::CreaseEnd
            } else {
                LandmarkKind::CreaseCrossing
            };
            landmark(facet_at[vertex], point, kind)
        });
        let middles = self.edges.iter().map(|edge| {
            let kind = match edge.assignment {
                Assignment::Boundary => LandmarkKind::EdgeMidpoint,
                Assignment::Mountain | Assignment::Valley | Assignment::Flat => LandmarkKind::CreaseMidpoint,
            };
            landmark(self.facets[edge.face], (self.vertices[edge.from] + self.vertices[edge.to]) / 2.0, kind)
        });
        corners.chain(middles).collect()
    }
}

/// The vertices of a crease pattern, sorted into the square cells of a grid
/// over the sheet. The vertices near a place are found by looking into the
/// cells around it, so the cost of a lookup does not grow with the number
/// of vertices.
#[derive(Debug)]
struct VertexGrid {
    vertices: Vec<DVec2>,
    /// The side of a cell, in metres.
    cell: f64,
    columns: usize,
    rows: usize,
    /// For each cell, row by row, the positions of its vertices in `vertices`.
    cells: Vec<Vec<usize>>,
}

impl VertexGrid {
    /// A grid for about `expected` vertices: about one falls into each cell.
    fn new(size: SheetSize, expected: usize) -> Self {
        // A cell holds its neighbourhood of [`LENGTH_EPS`] many times over.
        // Below the finest detail of a fold, more cells would only be empty.
        let cell = (size.area() / expected.max(1) as f64).sqrt().max(FINEST_DETAIL);
        let count = |length: f64| (length / cell).ceil().max(1.0) as usize;
        let (columns, rows) = (count(size.width), count(size.height));
        VertexGrid {
            vertices: Vec::with_capacity(expected),
            cell,
            columns,
            rows,
            cells: vec![Vec::new(); columns * rows],
        }
    }

    /// The column and row of the cell that holds a point. A point beside the
    /// sheet counts to the cell at the edge.
    fn cell_of(&self, point: DVec2) -> (usize, usize) {
        // A cast from a float saturates: a number below zero gives 0.
        let index = |along: f64, count: usize| ((along / self.cell) as usize).min(count - 1);
        (index(point.x, self.columns), index(point.y, self.rows))
    }

    /// The positions of the vertices in the cell of `point` and the eight
    /// cells around it: all vertices closer to `point` than one cell.
    fn around(&self, point: DVec2) -> impl Iterator<Item = usize> + '_ {
        let (column, row) = self.cell_of(point);
        let columns = column.saturating_sub(1)..=(column + 1).min(self.columns - 1);
        let rows = row.saturating_sub(1)..=(row + 1).min(self.rows - 1);
        rows.flat_map(move |row| columns.clone().map(move |column| row * self.columns + column))
            .flat_map(|cell| self.cells[cell].iter().copied())
    }

    /// The vertex at `point`, up to [`LENGTH_EPS`].
    fn find(&self, point: DVec2) -> Option<usize> {
        self.around(point).find(|&vertex| self.vertices[vertex].distance(point) < LENGTH_EPS)
    }

    /// Adds a vertex, unless one lies at `point` already.
    fn insert(&mut self, point: DVec2) {
        if self.find(point).is_none() {
            let (column, row) = self.cell_of(point);
            self.cells[row * self.columns + column].push(self.vertices.len());
            self.vertices.push(point);
        }
    }

    /// The vertices strictly inside the segment from `a` to `b`, ordered
    /// from `a`.
    fn inside(&self, a: DVec2, b: DVec2) -> Vec<usize> {
        let Some(line) = Line2::through(a, b) else { return Vec::new() };
        let length = a.distance(b);
        // Stations at most one cell apart along the segment: every vertex
        // on the segment lies within one cell of a station.
        let steps = (length / self.cell).ceil().max(1.0) as usize;
        // Nine cells are looked into at every station. A pattern with fewer
        // vertices than that is gone through as a whole.
        let near: Vec<usize> = if 9 * (steps + 1) < self.vertices.len() {
            (0..=steps).flat_map(|station| self.around(line.at(length * station as f64 / steps as f64))).collect()
        } else {
            (0..self.vertices.len()).collect()
        };
        let mut inside: Vec<(f64, usize)> = near
            .into_iter()
            .filter_map(|vertex| {
                let (at, along) = (self.vertices[vertex], line.param(self.vertices[vertex]));
                let on_segment =
                    line.signed_distance(at).abs() < LENGTH_EPS && along > LENGTH_EPS && along < length - LENGTH_EPS;
                on_segment.then_some((along, vertex))
            })
            .collect();
        inside.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        // Neighbouring stations find the same vertex.
        inside.dedup_by_key(|found| found.1);
        inside.into_iter().map(|(_, vertex)| vertex).collect()
    }
}

/// How the paper folds at the crease between facets `a` and `b`, seen from
/// the front of the sheet.
pub(crate) fn fold_assignment(facets: &[Facet], a: usize, b: usize) -> Assignment {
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

/// A guide line on the sheet: a segment that a crease step left on a facet.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GuideLine {
    /// The position of the crease step in the program.
    pub step: usize,
    /// In paper coordinates, from one end of the segment toward the other.
    pub line: Line2,
    length: f64,
    bounds: Bounds,
}

impl GuideLine {
    fn new(step: usize, (from, to): (DVec2, DVec2)) -> Option<Self> {
        Some(GuideLine {
            step,
            line: Line2::through(from, to)?,
            length: from.distance(to),
            bounds: Bounds::around([from, to]),
        })
    }

    /// Every guide line of the packet.
    pub fn all(packet: &Packet) -> Vec<GuideLine> {
        packet.guides().filter_map(|(step, guide)| GuideLine::new(step, guide)).collect()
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

/// The faces into which the guides divide a facet: the faces of the crease
/// pattern that it holds, in paper coordinates.
pub(crate) fn split_by_guides(outline: &ConvexPolygon, guides: &[GuideLine]) -> Vec<ConvexPolygon> {
    let bounds = Bounds::of(outline);
    let crossing: Vec<&GuideLine> =
        guides.iter().filter(|guide| guide.bounds.touches(&bounds) && guide.crosses(outline)).collect();
    let mut faces = Vec::with_capacity(crossing.len() + 1);
    split_into_faces(outline.clone(), &crossing, &mut faces);
    faces
}

/// Divides `piece` along the guides that cross it and adds the faces to
/// `faces`.
///
/// The piece is cut along the middle guide of the list first, and each half
/// goes on with the guides that cross it. A grid of guides is so halved
/// again and again, and each face meets only a few guides on its way down.
/// Cutting along one guide after the other instead tests every face against
/// every later guide.
fn split_into_faces(piece: ConvexPolygon, guides: &[&GuideLine], faces: &mut Vec<ConvexPolygon>) {
    let Some(&guide) = guides.get(guides.len() / 2) else {
        faces.push(piece);
        return;
    };
    let others = || guides.iter().copied().filter(|&other| !std::ptr::eq(other, guide));
    let split = piece.split(&guide.line);
    match (split.left, split.right) {
        (Some(left), Some(right)) => {
            for half in [left, right] {
                let crossing: Vec<&GuideLine> = others().filter(|other| other.crosses(&half)).collect();
                split_into_faces(half, &crossing, faces);
            }
        }
        // Along an edge: nothing to split.
        _ => split_into_faces(piece, &others().collect::<Vec<_>>(), faces),
    }
}
