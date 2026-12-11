//! Which panel edges are the same crease of the paper ([`CreaseMatch`]):
//! two edges on one line of the paper, of panels on opposite sides of it,
//! as far as they overlap. Worked out on the flat paper alone, so it holds
//! however the folds turn.

use paper_fold::{EdgeKind, Panel};
use paper_geom::{DVec2, Line2};

use super::flat::{paper_centre, paper_edge};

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
pub(super) fn crease_matches(panels: &[Panel], kinds: &[Vec<EdgeKind>]) -> Vec<CreaseMatch> {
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
