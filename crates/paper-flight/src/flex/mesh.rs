//! The mesh of D47: every panel cut into triangles with an edge of about
//! [`MESH_EDGE`], one sheet of paper. Points on a stretch of edge that two
//! panels share on the unfolded sheet (a [`Joint`]) belong to both panels;
//! the joints come from the same code as the stiffness check's.
//!
//! The panels are cut in paper coordinates, where they tile the sheet. Each
//! panel's outline gets points about one mesh edge apart; a shared stretch
//! gets its points once, from its own two ends, so both panels see the same
//! ones. Inside, the points of one equilateral lattice over the whole sheet
//! are kept where they stand clear of the outline, and the panel is
//! triangulated ([`triangulate`]).

use paper_geom::{DVec2, DVec3};

use super::triangulate::triangulate;
use crate::mass::Moments;
use crate::structure::joints::{Joint, shared_edges};
use crate::structure::panel::PanelFrame;

/// The edge of the triangles, metres (D47). 578 points on the classic dart.
pub const MESH_EDGE: f64 = 0.012;

/// Paper points closer than this, metres, are one point. The shortest joint
/// the stiffness check knows (`SHORTEST_JOINT` in `joints.rs`).
const SAME_POINT: f64 = 1e-6;

/// A lattice point inside a panel is kept if it lies at least this share of
/// a mesh edge from the panel's outline; nearer, it would make a thin
/// triangle with the outline's points.
const CLEARANCE: f64 = 0.45;

/// One point of the mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshPoint {
    /// Where the point lies in the stiff shape, body frame, metres. A point
    /// on a joint lies between the places its panels give it: the layers of
    /// a stack lie a little apart.
    pub rest: DVec3,
    /// Where it lies on the unfolded sheet, metres.
    pub paper: DVec2,
    /// Lumped mass, kg: a third of each triangle it is a corner of.
    pub mass: f64,
}

/// One triangle of one panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    /// Indices of [`Mesh::points`], counter-clockwise seen from where the
    /// panel's normal points.
    pub corners: [usize; 3],
    /// Index of the panel in the `PlaneGeometry`.
    pub panel: usize,
    /// The corners on the unfolded sheet as the panel has them, metres. A
    /// point shared with another panel may lie a rounding error apart there.
    pub paper: [DVec2; 3],
}

impl Triangle {
    /// m².
    pub fn area(&self) -> f64 {
        let [a, b, c] = self.paper;
        (b - a).perp_dot(c - a).abs() / 2.0
    }
}

/// The mesh of a plane.
#[derive(Debug, Clone)]
pub struct Mesh {
    pub points: Vec<MeshPoint>,
    pub triangles: Vec<Triangle>,
    /// Per panel: the points of its triangles, ascending.
    pub panel_points: Vec<Vec<usize>>,
}

/// A panel that could not be cut into triangles: index into the panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeshError {
    pub panel: usize,
}

/// Provisional point numbers that are merged where two of them are found to
/// be the same paper point.
#[derive(Debug, Default)]
struct Numbers {
    leader: Vec<usize>,
}

impl Numbers {
    fn fresh(&mut self) -> usize {
        self.leader.push(self.leader.len());
        self.leader.len() - 1
    }

    fn root(&mut self, mut i: usize) -> usize {
        while self.leader[i] != i {
            self.leader[i] = self.leader[self.leader[i]];
            i = self.leader[i];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.root(a), self.root(b));
        self.leader[ra.max(rb)] = ra.min(rb);
    }
}

/// A point on the edge of a panel: how far along the edge, metres, and its
/// provisional number.
#[derive(Debug, Clone, Copy)]
struct OnEdge {
    along: f64,
    number: usize,
}

/// A stretch of a panel's edge that is shared with another panel: its
/// points, by distance along the edge.
#[derive(Debug, Clone)]
struct Shared {
    edge: usize,
    points: Vec<OnEdge>,
}

impl Mesh {
    /// The mesh of the panels in `frames` with triangles of about `edge`
    /// metres. `joints` are the joints of the same panels: which pairs share
    /// paper. `mass_per_area` is the grammage, kg/m².
    pub fn new(frames: &[PanelFrame], joints: &[Joint], mass_per_area: f64, edge: f64) -> Result<Mesh, MeshError> {
        let mut numbers = Numbers::default();
        let corner_numbers: Vec<Vec<usize>> =
            frames.iter().map(|f| f.paper.iter().map(|_| numbers.fresh()).collect()).collect();
        let mut shared: Vec<Vec<Shared>> = vec![Vec::new(); frames.len()];
        // The joints of each pair of panels, in paper coordinates, from the
        // same code that found them.
        let mut pairs: Vec<[usize; 2]> = joints.iter().map(|j| j.panels).collect();
        pairs.sort_unstable();
        pairs.dedup();
        for [i, j] in pairs {
            for stretch in shared_edges(&frames[i], &frames[j]) {
                let (start, end) = in_order(stretch);
                let pieces = pieces(start.distance(end), edge);
                let points: Vec<(DVec2, usize)> =
                    (0..=pieces).map(|k| (start.lerp(end, k as f64 / pieces as f64), numbers.fresh())).collect();
                for panel in [i, j] {
                    let frame = &frames[panel];
                    let edge_index = (0..frame.paper.len())
                        .find(|&k| on_edge(frame, k, start) && on_edge(frame, k, end))
                        .ok_or(MeshError { panel })?;
                    let (a, b) = edge_ends(frame, edge_index);
                    let along = (b - a).normalize();
                    let points = points.iter().map(|&(p, number)| OnEdge { along: along.dot(p - a), number }).collect();
                    shared[panel].push(Shared { edge: edge_index, points });
                }
            }
        }

        // Each panel's outline: its corners, the points of its shared
        // stretches, and points on the rest of its edges, which are edges of
        // the sheet.
        let mut outlines: Vec<Vec<(DVec2, usize)>> = Vec::with_capacity(frames.len());
        for (panel, frame) in frames.iter().enumerate() {
            let n = frame.paper.len();
            let mut outline = Vec::new();
            for k in 0..n {
                let (a, b) = edge_ends(frame, k);
                let length = a.distance(b);
                let mut events = vec![
                    OnEdge { along: 0.0, number: corner_numbers[panel][k] },
                    OnEdge { along: length, number: corner_numbers[panel][(k + 1) % n] },
                ];
                let stretches: Vec<&Shared> = shared[panel].iter().filter(|s| s.edge == k).collect();
                events.extend(stretches.iter().flat_map(|s| s.points.iter().copied()));
                events.sort_by(|x, y| x.along.total_cmp(&y.along));
                // Points closer than `SAME_POINT` along the edge are one; a
                // corner keeps its place.
                let mut merged: Vec<OnEdge> = Vec::new();
                for event in events {
                    match merged.last_mut() {
                        Some(last) if event.along - last.along < SAME_POINT => {
                            numbers.join(last.number, event.number);
                            if (event.along - length).abs() < SAME_POINT {
                                last.along = length;
                            }
                        }
                        _ => merged.push(event),
                    }
                }
                let covered = |t: f64| {
                    stretches.iter().any(|s| {
                        let (low, high) = s
                            .points
                            .iter()
                            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.along), hi.max(p.along)));
                        t > low && t < high
                    })
                };
                let at = |t: f64| a + (b - a) * (t / length);
                for pair in merged.windows(2) {
                    let (from, to) = (pair[0], pair[1]);
                    outline.push((at(from.along), from.number));
                    if !covered((from.along + to.along) / 2.0) {
                        let count = pieces(to.along - from.along, edge);
                        for m in 1..count {
                            let t = from.along + (to.along - from.along) * m as f64 / count as f64;
                            outline.push((at(t), numbers.fresh()));
                        }
                    }
                }
            }
            outlines.push(outline);
        }

        // Number the points for good, cut each panel into triangles. Every
        // point of the outlines is numbered before the first lattice point.
        let mut final_number: Vec<Option<usize>> = vec![None; numbers.leader.len()];
        // Per point: the panels it belongs to and where each has it on the sheet.
        let mut placed: Vec<Vec<(usize, DVec2)>> = Vec::new();
        for outline in &outlines {
            for &(_, provisional) in outline {
                let root = numbers.root(provisional);
                if final_number[root].is_none() {
                    final_number[root] = Some(placed.len());
                    placed.push(Vec::new());
                }
            }
        }
        let mut triangles = Vec::new();
        for (panel, frame) in frames.iter().enumerate() {
            let mut ring: Vec<(DVec2, usize)> = Vec::new();
            for &(p, provisional) in &outlines[panel] {
                let point = final_number[numbers.root(provisional)].expect("every outline point is numbered");
                if ring.last().is_none_or(|last| last.1 != point) {
                    ring.push((p, point));
                }
            }
            while ring.len() > 1 && ring[0].1 == ring[ring.len() - 1].1 {
                ring.pop();
            }
            let mut seen: Vec<usize> = ring.iter().map(|r| r.1).collect();
            seen.sort_unstable();
            seen.dedup();
            if seen.len() != ring.len() || ring.len() < 3 {
                return Err(MeshError { panel });
            }
            let inside = lattice(&frame.paper, edge);
            let outline: Vec<DVec2> = ring.iter().map(|r| r.0).collect();
            let local = triangulate(&outline, &inside).ok_or(MeshError { panel })?;
            let mut corners: Vec<(DVec2, usize)> = ring;
            for &p in &inside {
                corners.push((p, placed.len()));
                placed.push(Vec::new());
            }
            for &(p, point) in &corners {
                placed[point].push((panel, p));
            }
            for [a, b, c] in local {
                let (mut ids, mut paper) =
                    ([corners[a].1, corners[b].1, corners[c].1], [corners[a].0, corners[b].0, corners[c].0]);
                let space = paper.map(|p| frame.to_space(p));
                if (space[1] - space[0]).cross(space[2] - space[0]).dot(frame.normal) < 0.0 {
                    ids.swap(1, 2);
                    paper.swap(1, 2);
                }
                triangles.push(Triangle { corners: ids, panel, paper });
            }
        }

        let mut points: Vec<MeshPoint> = placed
            .iter()
            .map(|places| {
                let rest =
                    places.iter().map(|&(panel, p)| frames[panel].to_space(p)).sum::<DVec3>() / places.len() as f64;
                MeshPoint { rest, paper: places[0].1, mass: 0.0 }
            })
            .collect();
        let mut panel_points = vec![Vec::new(); frames.len()];
        for triangle in &triangles {
            for &corner in &triangle.corners {
                points[corner].mass += mass_per_area * triangle.area() / 3.0;
                panel_points[triangle.panel].push(corner);
            }
        }
        for list in &mut panel_points {
            list.sort_unstable();
            list.dedup();
        }
        Ok(Mesh { points, triangles, panel_points })
    }

    /// The moments of the triangles, each placed exactly where its panel
    /// lies: they equal the flight model's if the triangles cover every
    /// panel once.
    pub fn exact_moments(&self, frames: &[PanelFrame], mass_per_area: f64) -> Moments {
        self.triangles.iter().fold(Moments::ZERO, |sum, t| {
            sum.plus_triangle(t.paper.map(|p| frames[t.panel].to_space(p)), mass_per_area * t.area())
        })
    }

    /// The moments of the lumped masses at the points.
    #[cfg(test)]
    pub fn lumped_moments(&self) -> Moments {
        self.points.iter().fold(Moments::ZERO, |sum, p| Moments {
            mass: sum.mass + p.mass,
            first: sum.first + p.rest * p.mass,
            second: sum.second + crate::linalg::outer(p.rest, p.rest) * p.mass,
        })
    }
}

/// The number of equal pieces of about `edge` for a length.
fn pieces(length: f64, edge: f64) -> usize {
    ((length / edge).round() as usize).max(1)
}

/// The corners of edge `k` of a panel on the sheet.
fn edge_ends(frame: &PanelFrame, k: usize) -> (DVec2, DVec2) {
    (frame.paper[k], frame.paper[(k + 1) % frame.paper.len()])
}

/// True if the paper point `p` lies on edge `k` of the panel.
fn on_edge(frame: &PanelFrame, k: usize, p: DVec2) -> bool {
    let (a, b) = edge_ends(frame, k);
    let length = a.distance(b);
    let along = (b - a) / length;
    let t = along.dot(p - a);
    along.perp_dot(p - a).abs() < SAME_POINT && t > -SAME_POINT && t < length + SAME_POINT
}

/// The two ends of a shared stretch in one order, whichever panel found
/// them, so both panels get the same points.
fn in_order((start, end): (DVec2, DVec2)) -> (DVec2, DVec2) {
    if (start.x, start.y) <= (end.x, end.y) { (start, end) } else { (end, start) }
}

/// The points of an equilateral lattice of spacing `edge`, laid over the
/// whole sheet from its origin, that lie inside the convex `polygon` at
/// least [`CLEARANCE`] edges from its outline.
fn lattice(polygon: &[DVec2], edge: f64) -> Vec<DVec2> {
    let n = polygon.len();
    let turning: f64 = (0..n).map(|k| polygon[k].perp_dot(polygon[(k + 1) % n])).sum();
    let inward = turning.signum();
    let clear = |p: DVec2| {
        (0..n).all(|k| {
            let (a, b) = (polygon[k], polygon[(k + 1) % n]);
            inward * (b - a).perp_dot(p - a) / a.distance(b) >= CLEARANCE * edge
        })
    };
    let low = polygon.iter().fold(DVec2::INFINITY, |acc, &p| acc.min(p));
    let high = polygon.iter().fold(DVec2::NEG_INFINITY, |acc, &p| acc.max(p));
    let row = edge * 3f64.sqrt() / 2.0;
    let rows = (low.y / row).floor() as i64..=(high.y / row).ceil() as i64;
    rows.flat_map(|j| {
        let shift = if j.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        let columns = ((low.x / edge).floor() as i64 - 1)..=((high.x / edge).ceil() as i64 + 1);
        columns.map(move |i| DVec2::new((i as f64 + shift) * edge, j as f64 * row))
    })
    .filter(|&p| clear(p))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gap 17 of `docs/architecture/test-quality.md`: the inner points of a
    /// panel's mesh. For a rectangle the points of the equilateral lattice
    /// that lie `CLEARANCE` edges inside it can be counted row by row: row
    /// `j` lies at `y = j · edge · √3 / 2` and holds the points
    /// `x = (i + shift) · edge`, `shift` ½ on odd rows. The rectangle
    /// reaches below the origin, and a clear point lies in the first and
    /// the last row and column that the lattice looks at, so a row or a
    /// column lost at either end shows.
    #[test]
    fn the_inner_points_of_a_rectangle_are_the_lattice_points_clear_of_its_sides() {
        let (low, high, edge) = (DVec2::new(-0.299, -0.283), DVec2::new(0.837, 0.641), 0.05);
        let rectangle = [low, DVec2::new(high.x, low.y), high, DVec2::new(low.x, high.y)];
        let points = lattice(&rectangle, edge);
        let (row, margin) = (edge * 3f64.sqrt() / 2.0, CLEARANCE * edge);
        let expected: i64 = (-100i64..100)
            .filter(|&j| (low.y + margin..=high.y - margin).contains(&(j as f64 * row)))
            .map(|j| {
                let shift = if j % 2 != 0 { 0.5 } else { 0.0 };
                let first = ((low.x + margin) / edge - shift).ceil() as i64;
                let last = ((high.x - margin) / edge - shift).floor() as i64;
                last - first + 1
            })
            .sum();
        assert_eq!(points.len() as i64, expected);
        assert!(expected > 50, "{expected}");
        // The lattice is laid from the sheet's origin, so that the lattices
        // of all panels of a sheet are one: the origin is one of its points.
        assert!(points.contains(&DVec2::ZERO));
        // Every point is clear of the sides, and its nearest neighbour is
        // one edge away: the lattice is equilateral.
        for p in &points {
            assert!(p.cmpge(low + margin).all() && p.cmple(high - margin).all(), "{p}");
            let nearest = points.iter().filter(|q| *q != p).map(|q| q.distance(*p)).fold(f64::INFINITY, f64::min);
            assert!((nearest - edge).abs() < 1e-12, "{p}: {nearest}");
        }
    }
}
