//! The vortex lattice: the attached flow about all surfaces at once, computed
//! from the geometry. See `docs/flight/README.md`, decisions D10 and D11.
//!
//! A lattice is built for one direction from which the air comes. Each surface
//! is cut into strips along that direction and each strip into panels. A
//! panel carries one horseshoe vortex: a bound segment across the strip at the
//! panel's quarter chord, two legs along the strip to the trailing edge, and
//! from there two straight lines to infinity, away from where the air comes
//! from. The strength of every vortex follows from one condition per panel: no
//! air flows through the paper at the panel's three-quarter chord point.
//!
//! The geometry is rigid, so the matrix of the conditions is solved once. The
//! result is a table: the strength of every vortex as a linear function of the
//! six numbers that describe the motion.

use std::f64::consts::PI;
use std::ops::Range;

use paper_geom::{DVec2, DVec3};

use crate::surface::Surface;

/// How the air moves relative to the body: the air velocity at the centre of
/// mass, then the angular velocity of the body, both in the body frame.
pub(crate) type Motion = [f64; 6];

pub(crate) fn motion(air: DVec3, omega: DVec3) -> Motion {
    [air.x, air.y, air.z, omega.x, omega.y, omega.z]
}

/// The products `m_i · m_j` of the entries of a motion, for `i ≤ j`.
pub(crate) type Products = [f64; 21];

pub(crate) fn products(m: &Motion) -> Products {
    let mut pairs = (0..6).flat_map(|i| (i..6).map(move |j| (i, j)));
    std::array::from_fn(|_| pairs.next().map_or(0.0, |(i, j)| m[i] * m[j]))
}

/// The force of attached flow on a strip, per unit of air density. Four
/// numbers depend on the motion through the products of its entries: the
/// force along the normal of the strip, and the three components of the sum
/// of position times force over the vortices of the strip. Each is the sum of
/// `coefficients[k][which] · products[k]`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AttachedLoad([[f64; 4]; 21]);

impl AttachedLoad {
    /// The force along the normal, and the sum of position times force.
    /// Divided by the force, the latter is the point where the force acts.
    pub(crate) fn at(&self, products: &Products) -> (f64, DVec3) {
        // Two running sums, so that the processor can add them side by side.
        let mut sums = [[0.0; 4]; 2];
        for (k, (row, product)) in self.0.iter().zip(products).enumerate() {
            for (sum, coefficient) in sums[k % 2].iter_mut().zip(row) {
                *sum += coefficient * product;
            }
        }
        let [force, x, y, z] = std::array::from_fn(|i| sums[0][i] + sums[1][i]);
        (force, DVec3::new(x, y, z))
    }

    /// Adds the force of one piece of a vortex, which acts at `point`. The
    /// force is the product of two numbers that depend on the motion
    /// linearly, `a · m` and `b · m`.
    fn add_force(&mut self, a: &Motion, b: &Motion, point: DVec3) {
        let pairs = (0..6).flat_map(|i| (i..6).map(move |j| (i, j)));
        for (row, (i, j)) in self.0.iter_mut().zip(pairs) {
            let force = if i == j { a[i] * b[i] } else { a[i] * b[j] + a[j] * b[i] };
            for (coefficient, scale) in row.iter_mut().zip([1.0, point.x, point.y, point.z]) {
                *coefficient += scale * force;
            }
        }
    }
}

/// The directions from which the air comes that have a lattice of their own:
/// the nose, the tail, and the four sides.
pub(crate) const DIRECTIONS: [DVec3; 6] = [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z];

/// Strips across the widest surface. Narrower surfaces get strips of about
/// the same width. From the convergence study in `docs/flight/README.md`.
const STRIPS_ACROSS: usize = 12;

/// Two surfaces whose areas differ by less than this fraction count as
/// equally large.
const SAME_AREA: f64 = 1e-9;

/// Every surface gets at least this many strips.
const MIN_STRIPS: usize = 2;

/// Panels along each strip. With four, the load along the chord is resolved
/// well enough that the lift from a pitching motion acts at the right place.
const PANELS_ALONG: usize = 4;

/// At a free end of a surface the lattice ends a quarter of a strip width
/// before the edge (Hough's rule, quoted in Mason, "Applied Computational
/// Aerodynamics", section 6.13). With it the lift converges with few strips.
const TIP_INSET: f64 = 0.25;

/// Core radius of a vortex as seen from another surface, as a fraction of the
/// strip width of the vortex. Without a core the velocity next to a vortex
/// line has no bound, and a control point of one surface can lie on a vortex
/// line of another. Within one surface no control point lies on a line, and a
/// core would only distort the result (AVL does the same).
const CORE: f64 = 0.1;

/// A surface tilted against the direction of the lattice by more than the
/// angle with this sine (30°) carries no vortices in that lattice: its flow is
/// separated whenever the air comes from near that direction.
const MAX_TILT_SINE: f64 = 0.5;

/// Paper that lies above or below a larger surface, closer to it than this,
/// in metres, feels no air of its own: the gap is thinner than the boundary layer, which is 1 to
/// 3 mm thick on a paper plane (`5·√(ν x / u)` for 5 to 20 cm of chord at 3
/// to 10 m/s). Without this rule two sheets that almost touch would each get
/// vortices, and the lattice would push them apart with forces that have no
/// bound.
const COVER: f64 = 0.002;

/// Chords and extents shorter than this, in metres, are left out.
const MIN_CHORD: f64 = 1e-6;

/// A pivot smaller than this fraction of the largest matrix entry is raised to
/// it, so that the solution stays finite for any geometry.
const SINGULAR: f64 = 1e-10;

/// One strip of a surface: a rectangle along the direction of the lattice.
#[derive(Debug, Clone)]
pub(crate) struct Strip {
    /// Index of the surface in the model.
    pub surface: usize,
    /// Middle of the chord, on the centre line of the strip. Body frame.
    pub centre: DVec3,
    pub normal: DVec3,
    /// Unit vector along the chord, from the trailing to the leading edge.
    pub upstream: DVec3,
    pub chord: f64,
    /// The share of the surface's extent that the strip stands for.
    pub width: f64,
    /// Force coefficient of the surface held across the flow.
    pub plate_coefficient: f64,
    /// What the ends of the surface change, see [`FiniteSpan`].
    pub span: FiniteSpan,
    /// The load from the strip's horseshoe vortices. `None` if the surface
    /// carries no vortices in this lattice.
    pub attached: Option<AttachedLoad>,
}

#[derive(Debug, Clone)]
pub(crate) struct Lattice {
    pub strips: Vec<Strip>,
}

/// A horseshoe vortex before the strengths are known.
struct Vortex {
    surface: usize,
    normal: DVec3,
    control: DVec3,
    /// The ends of the bound segment.
    bound: [DVec3; 2],
    /// Where the legs leave the paper.
    trailing: [DVec3; 2],
    width: f64,
}

impl Lattice {
    /// The lattice for air that comes from the unit vector `from`. Two
    /// surfaces are joined where they come closer than `joint_reach` metres.
    pub(crate) fn new(surfaces: &[Surface], from: DVec3, joint_reach: f64) -> Lattice {
        let lifting = |surface: &Surface| surface.normal().dot(from).abs() <= MAX_TILT_SINE;
        let upstream_of = |surface: &Surface| {
            let along = from - surface.normal() * surface.normal().dot(from);
            if lifting(surface) {
                return along.normalize();
            }
            // Air that meets a surface steeply flows around it the short way:
            // the strips lie across the longer side, as on a wing.
            let length = |axis: DVec2| surface.extent(axis).1 - surface.extent(axis).0;
            surface.axes()[if length(DVec2::X) <= length(DVec2::Y) { 0 } else { 1 }]
        };
        let extent_of = |surface: &Surface| {
            let (low, high) = surface.extent(surface.in_plane(upstream_of(surface)).perp());
            high - low
        };
        let widest = surfaces.iter().filter(|s| lifting(s)).map(extent_of).fold(0.0, f64::max);
        let areas: Vec<f64> = surfaces.iter().map(Surface::area).collect();
        let mut strips = Vec::new();
        // The vortices of each strip, from the leading edge back.
        let mut ranges: Vec<Range<usize>> = Vec::new();
        let mut vortices = Vec::new();
        for (index, surface) in surfaces.iter().enumerate() {
            let upstream = upstream_of(surface);
            let flow = surface.in_plane(upstream);
            let across = flow.perp();
            let (low, high) = surface.extent(across);
            let extent = high - low;
            if extent.partial_cmp(&MIN_CHORD) != Some(std::cmp::Ordering::Greater) {
                continue;
            }
            let wanted = if widest > 0.0 { (extent * STRIPS_ACROSS as f64 / widest).ceil() as usize } else { 0 };
            let count = wanted.clamp(MIN_STRIPS, STRIPS_ACROSS);
            let at = |s: f64, t: f64| surface.point(across * s + flow * t);
            // Two surfaces of the same area, such as the two sides of a keel,
            // both keep their vortices: neither is the one that lies on the
            // other, and a mirror-symmetric plane stays symmetric.
            let covered = |point: DVec3| {
                surfaces
                    .iter()
                    .zip(&areas)
                    .any(|(other, &area)| area > areas[index] * (1.0 + SAME_AREA) && other.covers(point, COVER))
            };
            let chords = |s: f64| Surface::line(flow, s).map_or(Vec::new(), |line| surface.chords(&line));
            // The other surfaces that come closer than `reach` to an end,
            // each with a point of the end that it comes close to.
            let half_strip = extent / (2.0 * count as f64);
            let near = |end: f64, inward: f64, reach: f64| -> Vec<(usize, DVec3)> {
                let edges = chords(end + inward * half_strip);
                let edges: Vec<DVec3> = edges.into_iter().map(|(t0, t1)| at(end, (t0 + t1) / 2.0)).collect();
                let touched = |s: &Surface| edges.iter().copied().find(|&edge| s.reaches(edge, reach));
                (0..surfaces.len())
                    .filter(|&other| other != index)
                    .filter_map(|other| Some((other, touched(&surfaces[other])?)))
                    .collect()
            };
            // A free end is one where no other surface continues the paper.
            let free = |end: f64, inward: f64| {
                if lifting(surface) && near(end, inward, joint_reach).is_empty() { 1.0 } else { 0.0 }
            };
            let (free_low, free_high) = (free(low, 1.0), free(high, -1.0));
            // A surface that goes on beyond an end in nearly the same plane,
            // like the other half of a wing with dihedral, makes the two a
            // wider wing: it adds its extent and its area by the cosine of
            // the angle by which the paper turns at the joint. Two halves in
            // one plane then have the aspect ratio of the whole wing, as one
            // surface would; a keel or a winglet at a right angle adds
            // nothing, and neither does paper that folds back. The halves of
            // a wing meet across the thickness of the keel between them: a
            // gap narrower than half a strip is below what the lattice
            // resolves and counts as none.
            // The direction across the flow, from the low end to the high end.
            let outward = at(1.0, 0.0) - at(0.0, 0.0);
            let continued = |end: f64, inward: f64| {
                near(end, inward, joint_reach.max(half_strip)).into_iter().fold(
                    (0.0, 0.0),
                    |(wider, larger), (other, edge)| {
                        let other_surface = &surfaces[other];
                        let across = other_surface.in_plane(upstream_of(other_surface)).perp();
                        let theirs = other_surface.point(across) - other_surface.point(DVec2::ZERO);
                        // The direction in which the other surface leaves the joint.
                        let leaves = theirs * (other_surface.centre() - edge).dot(theirs).signum();
                        let share = (outward * -inward).dot(leaves).max(0.0);
                        (wider + share * extent_of(other_surface), larger + share * areas[other])
                    },
                )
            };
            let (beyond_low, beyond_high) = (continued(low, 1.0), continued(high, -1.0));
            let (wider, larger) = (extent + beyond_low.0 + beyond_high.0, areas[index] + beyond_low.1 + beyond_high.1);
            let span = FiniteSpan::new(wider * wider / larger);
            let width = extent / (count as f64 + TIP_INSET * (free_low + free_high));
            let start = low + TIP_INSET * width * free_low;
            for k in 0..count {
                let (left, right) = (start + k as f64 * width, start + (k + 1) as f64 * width);
                let middle = (left + right) / 2.0;
                for (t0, t1) in chords(middle) {
                    let chord = t1 - t0;
                    let centre = at(middle, (t0 + t1) / 2.0);
                    if chord <= MIN_CHORD || covered(centre) {
                        continue;
                    }
                    let first = vortices.len();
                    if lifting(surface) {
                        let panels = (0..PANELS_ALONG).map(|j| {
                            let along = |part: f64| t1 - chord * (j as f64 + part) / PANELS_ALONG as f64;
                            Vortex {
                                surface: index,
                                normal: surface.normal(),
                                control: at(middle, along(0.75)),
                                bound: [at(left, along(0.25)), at(right, along(0.25))],
                                trailing: [at(left, t0), at(right, t0)],
                                width,
                            }
                        });
                        vortices.extend(panels.filter(|panel| !covered(panel.control)));
                    }
                    strips.push(Strip {
                        surface: index,
                        centre,
                        normal: surface.normal(),
                        upstream,
                        chord,
                        width: extent / count as f64,
                        plate_coefficient: surface.plate_coefficient(),
                        span,
                        attached: None,
                    });
                    ranges.push(first..vortices.len());
                }
            }
        }
        let circulations = circulations(&vortices, -from);
        for (strip, range) in strips.iter_mut().zip(ranges) {
            if !range.is_empty() {
                strip.attached = Some(attached_load(&vortices[range.clone()], &circulations[range]));
            }
        }
        Lattice { strips }
    }
}

/// What the ends of a surface change in its flow, from its aspect ratio: the
/// square of its extent across the flow of the lattice over its area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FiniteSpan {
    /// The circulation about the surface as a share of the circulation about
    /// the same chord in plane flow: Helmbold's lift slope
    /// `2π·AR / (2 + √(AR² + 4))` over the `2π` of plane flow (verified in
    /// research note 06). The vortices that leave the ends lower the
    /// circulation by this factor, whatever sets the flow through the
    /// surface: an angle of attack or a turning motion.
    pub circulation_share: f64,
    /// The stall angle as a multiple of the stall angle of a wide surface.
    /// The vortices from the ends keep the flow on a narrow surface attached
    /// up to larger angles, see [`STALL_ANGLES`].
    pub stall_delay: f64,
    /// The constant `K_v` of the lift that the vortices along the side edges
    /// add, `C_N = K_v sin² α`: `π` up to an aspect ratio of 2. Torres and
    /// Mueller (2004) fitted their plates of `AR` 0.5 to 2 with this
    /// constant, and a free-wake lattice with wakes from the side edges
    /// gives it from the geometry (research note 11: the lattice's lift
    /// slope plus `π sin² α` lies 4 % to 7 % below the measured fit, with
    /// Larson's `π / (1 + AR/2)` 6 % to 20 % below). Wider surfaces have
    /// no measurement. There the force of each side edge stays what it is
    /// at `AR` 2, so the constant falls as `2π / AR`: the edge vortex
    /// reaches about one chord inward (our assumption).
    pub vortex_lift: f64,
}

/// Stall angles of thin rectangular plates by aspect ratio, in degrees:
/// the highest angle up to which the lift follows the attached-flow fit, as
/// measured by Torres and Mueller (2004) at Reynolds numbers of 7e4 to 1e5.
/// The values are read from their figure 6 by Ortiz, Rival and Wood (2015);
/// research note 06 quotes the table. Between the rows the angle is
/// interpolated; beyond them it stays. The model uses the ratio to the last
/// row, so [`crate::AeroParams::stall_angle`] is the stall angle of a
/// surface with an aspect ratio of 1.75 or more.
const STALL_ANGLES: [(f64, f64); 6] = [(0.5, 35.0), (0.75, 33.0), (1.0, 28.0), (1.25, 20.0), (1.5, 15.0), (1.75, 14.0)];

/// Up to this aspect ratio the side edges give the full vortex lift.
const WIDEST_FULL_VORTEX_LIFT: f64 = 2.0;

impl FiniteSpan {
    pub(crate) fn new(aspect_ratio: f64) -> FiniteSpan {
        let [.., (_, wide)] = STALL_ANGLES;
        let stall_angle = match STALL_ANGLES.iter().position(|&(ratio, _)| aspect_ratio <= ratio) {
            Some(0) => STALL_ANGLES[0].1,
            Some(next) => {
                let ((r0, a0), (r1, a1)) = (STALL_ANGLES[next - 1], STALL_ANGLES[next]);
                a0 + (a1 - a0) * (aspect_ratio - r0) / (r1 - r0)
            }
            None => wide,
        };
        FiniteSpan {
            circulation_share: aspect_ratio / (2.0 + (aspect_ratio * aspect_ratio + 4.0).sqrt()),
            stall_delay: stall_angle / wide,
            vortex_lift: PI * (WIDEST_FULL_VORTEX_LIFT / aspect_ratio).min(1.0),
        }
    }
}

/// Solves for the strengths of the vortices, whose lines leave toward `wake`.
/// The strength of each vortex is the product of its row with the motion.
fn circulations(vortices: &[Vortex], wake: DVec3) -> Vec<Motion> {
    let n = vortices.len();
    let mut matrix = Vec::with_capacity(n * n);
    for at in vortices {
        matrix.extend(vortices.iter().map(|vortex| {
            let core = if vortex.surface == at.surface { 0.0 } else { CORE * vortex.width };
            induced(at.control, vortex, wake, core).dot(at.normal)
        }));
    }
    // No flow through the paper: the velocity the vortices induce along the
    // normal cancels that of the motion, `air − ω × r`, at each control point.
    let through = vortices.iter().map(|v| motion(-v.normal, v.control.cross(v.normal))).collect();
    solve(matrix, through)
}

/// The load on the vortices of one strip. Kutta–Joukowski: a piece `l` of a
/// vortex of strength `Γ` in the air stream `u` feels the force `ρ Γ u × l`.
/// Of that the part along the normal is kept, `ρ Γ u · (l × n)`: a sharp edge
/// carries no suction. The force acts at the middle of the piece. Only the
/// pieces on the paper carry force: the bound piece and the two legs.
fn attached_load(vortices: &[Vortex], circulations: &[Motion]) -> AttachedLoad {
    let mut load = AttachedLoad([[0.0; 4]; 21]);
    for (v, circulation) in vortices.iter().zip(circulations) {
        let [a, b] = v.bound;
        let [ta, tb] = v.trailing;
        for (from, to) in [(a, b), (ta, a), (b, tb)] {
            let point = (from + to) / 2.0;
            let arm = (to - from).cross(v.normal);
            // `u · arm` with the air stream `u = air − ω × point`.
            let stream = motion(arm, -point.cross(arm));
            load.add_force(circulation, &stream, point);
        }
    }
    load
}

/// Velocity at `p` induced by a horseshoe vortex of unit strength.
fn induced(p: DVec3, vortex: &Vortex, wake: DVec3, core: f64) -> DVec3 {
    let [a, b] = vortex.bound;
    let [ta, tb] = vortex.trailing;
    segment(p, ta, a, core) + segment(p, a, b, core) + segment(p, b, tb, core) - ray(p, ta, wake, core)
        + ray(p, tb, wake, core)
}

/// Velocity at `p` induced by a straight vortex of unit strength from `a` to
/// `b` (Biot–Savart; Mason, eq. 6-48, after Bertin and Smith). `core` is the
/// core radius in metres.
fn segment(p: DVec3, a: DVec3, b: DVec3, core: f64) -> DVec3 {
    let (r0, r1, r2) = (b - a, p - a, p - b);
    let cross = r1.cross(r2);
    let denominator = cross.length_squared() + core * core * r0.length_squared();
    let (d1, d2) = (r1.length(), r2.length());
    if denominator < f64::MIN_POSITIVE || d1 < MIN_CHORD * MIN_CHORD || d2 < MIN_CHORD * MIN_CHORD {
        return DVec3::ZERO;
    }
    cross * (r0.dot(r1 / d1 - r2 / d2) / (4.0 * PI * denominator))
}

/// Velocity at `p` induced by a straight vortex of unit strength from `a` to
/// infinity along the unit vector `direction` (Mason, eq. 6-42).
fn ray(p: DVec3, a: DVec3, direction: DVec3, core: f64) -> DVec3 {
    let r1 = p - a;
    let cross = direction.cross(r1);
    let denominator = cross.length_squared() + core * core;
    let d1 = r1.length();
    if denominator < f64::MIN_POSITIVE || d1 < MIN_CHORD * MIN_CHORD {
        return DVec3::ZERO;
    }
    cross * ((1.0 + direction.dot(r1) / d1) / (4.0 * PI * denominator))
}

/// Solves `matrix · x = rhs` for the six columns of `rhs` at once, by Gaussian
/// elimination with row pivoting. `matrix` holds `n × n` numbers row by row.
fn solve(mut matrix: Vec<f64>, mut rhs: Vec<Motion>) -> Vec<Motion> {
    let n = rhs.len();
    let floor = SINGULAR * matrix.iter().fold(0.0, |largest: f64, x| largest.max(x.abs()));
    for col in 0..n {
        let pivot_row =
            (col..n).max_by(|&i, &j| matrix[i * n + col].abs().total_cmp(&matrix[j * n + col].abs())).unwrap_or(col);
        if pivot_row != col {
            for k in 0..n {
                matrix.swap(col * n + k, pivot_row * n + k);
            }
            rhs.swap(col, pivot_row);
        }
        if matrix[col * n + col].abs() < floor {
            matrix[col * n + col] = floor;
        }
        let (upper, lower) = matrix.split_at_mut((col + 1) * n);
        let pivot = &upper[col * n..];
        let (rhs_upper, rhs_lower) = rhs.split_at_mut(col + 1);
        for (row, rhs_row) in lower.chunks_exact_mut(n).zip(rhs_lower) {
            let factor = row[col] / pivot[col];
            if factor != 0.0 {
                row[col..].iter_mut().zip(&pivot[col..]).for_each(|(x, p)| *x -= factor * p);
                rhs_row.iter_mut().zip(&rhs_upper[col]).for_each(|(x, p)| *x -= factor * p);
            }
        }
    }
    for col in (0..n).rev() {
        let (upper, lower) = rhs.split_at_mut(col + 1);
        let row = &mut upper[col];
        for (k, solved) in lower.iter().enumerate() {
            let factor = matrix[col * n + col + 1 + k];
            row.iter_mut().zip(solved).for_each(|(x, s)| *x -= factor * s);
        }
        let pivot = matrix[col * n + col];
        row.iter_mut().for_each(|x| *x /= pivot);
    }
    rhs
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::surface::build_surfaces;
    use paper_fold::Panel;
    use paper_geom::DVec2;

    /// A flat panel in the plane `y = 0` with the given corners `(x, z)`,
    /// counter-clockwise seen from above.
    pub(crate) fn flat(corners: &[(f64, f64)]) -> Panel {
        let outline = corners.iter().map(|&(x, z)| DVec3::new(x, 0.0, z)).collect();
        // Seen from above, `(z, x)` is a right-handed picture of the panel.
        let paper = corners.iter().map(|&(x, z)| DVec2::new(z, x)).collect();
        Panel::new(outline, paper, 0).expect("the corners form a convex panel")
    }

    pub(crate) fn rectangle(chord: f64, span: f64) -> Vec<Panel> {
        let (x, z) = (chord / 2.0, span / 2.0);
        vec![flat(&[(-x, -z), (-x, z), (x, z), (x, -z)])]
    }

    /// A delta wing of two halves with the apex at the nose.
    pub(crate) fn delta(root: f64, span: f64) -> Vec<Panel> {
        let z = span / 2.0;
        vec![flat(&[(0.0, 0.0), (root, 0.0), (0.0, -z)]), flat(&[(0.0, 0.0), (0.0, z), (root, 0.0)])]
    }

    pub(crate) fn lattice(panels: &[Panel], from: DVec3) -> Lattice {
        Lattice::new(&build_surfaces(panels, 1e-4, DVec3::ZERO), from, 1e-3)
    }

    /// Force and torque of the attached flow, per unit of air density.
    pub(crate) fn attached(lattice: &Lattice, air: DVec3, omega: DVec3) -> (DVec3, DVec3) {
        let products = products(&motion(air, omega));
        lattice.strips.iter().filter_map(|strip| Some((strip, strip.attached.as_ref()?))).fold(
            (DVec3::ZERO, DVec3::ZERO),
            |(force, torque), (strip, load)| {
                let (normal_force, lever) = load.at(&products);
                (force + strip.normal * normal_force, torque + lever.cross(strip.normal))
            },
        )
    }

    /// Air of speed 1 that meets the plane at the angle of attack `alpha` and
    /// from the right at the sideslip angle `beta`, both in degrees.
    pub(crate) fn air(alpha: f64, beta: f64) -> DVec3 {
        let (a, b) = (alpha.to_radians(), beta.to_radians());
        -DVec3::new(a.cos() * b.cos(), -a.sin() * b.cos(), b.sin())
    }

    /// Normal force slope `K_p = dC_N/dα` at small angles.
    fn slope(panels: &[Panel], area: f64) -> f64 {
        let (force, _) = attached(&lattice(panels, DVec3::X), air(1.0, 0.0), DVec3::ZERO);
        force.y / (0.5 * area * 1f64.to_radians())
    }

    #[test]
    fn the_lift_slope_of_rectangular_wings_matches_lifting_surface_theory() {
        // Converged values of this lattice (32 × 8 panels in the prototype):
        // 0.773, 1.459, 2.472, 4.21. They lie within 1 % of Helmbold's formula
        // at aspect ratio 0.5 and 7 % below it at 6.
        for (aspect, expected) in [(0.5, 0.773), (1.0, 1.459), (2.0, 2.472), (6.0, 4.21)] {
            let slope = slope(&rectangle(0.1, 0.1 * aspect), 0.01 * aspect);
            println!("rectangle of aspect ratio {aspect}: K_p = {slope:.3}, converged {expected}");
            assert!((slope / expected - 1.0).abs() < 0.02, "{aspect}: {slope}");
        }
    }

    #[test]
    fn the_lift_slope_of_delta_wings_matches_polhamus() {
        // Polhamus (NASA TN D-3767, figure 6, read from the figure, ±0.1).
        for (aspect, expected) in [(0.5, 0.85), (1.0, 1.35), (1.5, 1.9), (2.0, 2.25), (3.0, 2.85)] {
            let (root, span) = (0.2, 0.1 * aspect);
            let slope = slope(&delta(root, span), root * span / 2.0);
            println!("delta of aspect ratio {aspect}: K_p = {slope:.3}, Polhamus {expected}");
            assert!((slope - expected).abs() < 0.15, "{aspect}: {slope}");
        }
    }

    #[test]
    fn a_pitching_wing_of_large_span_has_the_rotational_lift_of_thin_airfoil_theory() {
        // Pitching about mid-chord at zero angle of attack: the circulation
        // follows the normal velocity at three quarters of the chord, `q c/4`,
        // so the lift per span is `π ρ U c · q c/4`, and its moment about
        // mid-chord is cancelled by the damping couple `−π ρ U c³ q / 16`.
        // In Andersen's notation that is `C_R = π/2`; the other half of Munk's
        // `C_R = π` is the added mass (see the doc, "Added mass").
        let (chord, span, rate) = (0.1, 20.0, 0.3);
        let lattice = lattice(&rectangle(chord, span), DVec3::X);
        let (force, torque) = attached(&lattice, air(0.0, 0.0), DVec3::Z * rate);
        let expected = PI * chord * rate * chord / 4.0 * span;
        // The same wing held at the angle of attack that gives the same
        // normal velocity at three quarters of the chord.
        let held = attached(&lattice, DVec3::new(-1.0, rate * chord / 4.0, 0.0), DVec3::ZERO).0;
        println!(
            "rotational lift {:.5}, held {:.5}, thin airfoil theory {expected:.5}; moment {:.2e}",
            force.y, held.y, torque.z
        );
        assert!((force.y / expected - 1.0).abs() < 0.06);
        assert!((force.y / held.y - 1.0).abs() < 0.01);
        assert!(torque.z.abs() < 0.06 * expected * chord / 4.0);
    }

    #[test]
    fn a_flat_wing_in_sideslip_rolls_away_from_the_wind() {
        // Weissinger's model of a rectangular wing: the legs on the paper,
        // three quarters of a chord long, feel the crossflow. That gives
        // `C_lβ / C_L = −0.75 / AR`.
        for aspect in [1.0, 2.0] {
            let span = 0.1 * aspect;
            let (force, torque) = attached(&lattice(&rectangle(0.1, span), DVec3::X), air(5.0, 5.0), DVec3::ZERO);
            let ratio = torque.x / (force.y * span) / 5f64.to_radians();
            println!("rectangle of aspect ratio {aspect}: C_lβ / C_L = {ratio:.3}, Weissinger {:.3}", -0.75 / aspect);
            assert!((ratio * aspect + 0.75).abs() < 0.12, "{ratio}");
        }
    }

    #[test]
    fn a_wing_flies_backwards_as_well_as_forwards() {
        let panels = delta(0.2, 0.2);
        let forwards = attached(&lattice(&panels, DVec3::X), air(4.0, 0.0), DVec3::ZERO).0;
        let backwards = attached(&lattice(&panels, DVec3::NEG_X), -air(-4.0, 0.0), DVec3::ZERO).0;
        println!("lift forwards {:.5}, backwards {:.5}", forwards.y, backwards.y);
        assert!(forwards.y > 0.0 && backwards.y > 0.0);
        // The reversed delta is a wing of the same aspect ratio.
        assert!((backwards.y / forwards.y - 1.0).abs() < 0.25);
    }

    /// A wing of chord 0.1 m and span 0.2 m in two halves, each raised by
    /// `dihedral` degrees, with a keel of 0.02 m depth below the joint.
    fn wing_with_keel(dihedral: f64) -> Vec<Panel> {
        let (sine, cosine) = dihedral.to_radians().sin_cos();
        let half = |side: f64| {
            let corners = [(0.0, 0.0), (0.0, 0.1), (0.1, 0.1), (0.1, 0.0)];
            let mut outline: Vec<DVec3> =
                corners.iter().map(|&(x, z)| DVec3::new(x, z * sine, side * z * cosine)).collect();
            let mut paper: Vec<DVec2> = corners.iter().map(|&(x, z)| DVec2::new(0.1 + side * z, x)).collect();
            if side < 0.0 {
                outline.reverse();
                paper.reverse();
            }
            Panel::new(outline, paper, 0).expect("a wing half is a convex panel")
        };
        let keel = [(0.0, 0.0), (0.1, 0.0), (0.1, -0.02), (0.0, -0.02)];
        let outline = keel.iter().map(|&(x, y)| DVec3::new(x, y, 0.0)).collect();
        let paper = keel.iter().map(|&(x, y)| DVec2::new(0.3 + y, x)).collect();
        vec![half(1.0), half(-1.0), Panel::new(outline, paper, 0).expect("the keel is a convex panel")]
    }

    #[test]
    fn the_halves_of_a_wing_with_dihedral_have_the_span_of_the_whole_wing() {
        // Each half alone has an aspect ratio of 1, the wing one of 2, the
        // keel one of 0.02² / 0.002 = 0.2. The aspect ratio is read back
        // from the share of the circulation, `s = AR / (2 + √(AR² + 4))`.
        let aspect_ratio = |strip: &Strip| {
            let share = strip.span.circulation_share;
            4.0 * share / (1.0 - share * share)
        };
        let ratios = |dihedral: f64, wing: bool| -> Vec<f64> {
            let lattice = lattice(&wing_with_keel(dihedral), DVec3::X);
            lattice.strips.iter().filter(|s| (s.normal.y.abs() > 0.5) == wing).map(aspect_ratio).collect()
        };
        // Flat: the halves are one surface, and the keel at a right angle
        // adds nothing to it or takes anything from it.
        assert!(ratios(0.0, true).iter().all(|r| (r - 2.0).abs() < 1e-9));
        assert!(ratios(0.0, false).iter().all(|r| (r - 0.2).abs() < 1e-9));
        // Raised by 5°: two surfaces, each continued by the other one (and
        // a little by the keel). The value changes smoothly from the flat
        // wing.
        assert!(ratios(5.0, true).iter().all(|r| (1.98..2.02).contains(r)), "{:?}", ratios(5.0, true));
        // Folded up by 80°: the halves stand almost against each other and
        // no longer widen each other.
        assert!(ratios(80.0, true).iter().all(|r| (1.0..1.2).contains(r)), "{:?}", ratios(80.0, true));
    }

    #[test]
    fn a_narrow_surface_stalls_later_and_carries_vortex_lift() {
        // Torres and Mueller's stall angles: 14° from an aspect ratio of
        // 1.75 on, 28° at 1, 35° at 0.5 and below, a straight line between
        // the rows.
        let delay = |aspect_ratio: f64| FiniteSpan::new(aspect_ratio).stall_delay;
        assert_eq!([delay(6.0), delay(1.75), delay(1.0), delay(0.5), delay(0.1)], [1.0, 1.0, 2.0, 2.5, 2.5]);
        assert!((delay(1.125) - 24.0 / 14.0).abs() < 1e-12);
        // The side-edge constant: π up to an aspect ratio of 2, then the
        // same force per edge.
        let vortex = |aspect_ratio: f64| FiniteSpan::new(aspect_ratio).vortex_lift;
        assert_eq!([vortex(0.0), vortex(0.5), vortex(2.0), vortex(4.0)], [PI, PI, PI, PI / 2.0]);
        // Helmbold's lift slope over 2π.
        assert!((FiniteSpan::new(3.0).circulation_share - 3.0 / (2.0 + 13f64.sqrt())).abs() < 1e-12);
    }

    #[test]
    fn the_solver_survives_a_singular_matrix() {
        let solved = solve(vec![1.0, 2.0, 2.0, 4.0], vec![[1.0; 6], [2.0; 6]]);
        assert!(solved.iter().flatten().all(|x| x.is_finite()));
        let solved = solve(vec![2.0, 1.0, 1.0, 3.0], vec![[3.0; 6], [5.0; 6]]);
        assert!((solved[0][0] - 0.8).abs() < 1e-12 && (solved[1][5] - 1.4).abs() < 1e-12);
    }
}
