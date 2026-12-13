//! The air on the bent plane (D48): how the paper under every strip of the
//! flight model's lattices moves in each mode, and the loads of the turned
//! strips that follow from the shape coordinates.
//!
//! The lattices keep their places. The shape coordinates turn the normal
//! and the upstream direction of each strip and of its vortices, and the
//! paper moves through the air with their rates. The stored load of the
//! stiff strip follows the rigid motion at every stage of the step; what the
//! bending changes in it needs new vortex strengths, one solve per piece of
//! a lattice, and is renewed at the start of every step
//! ([`LatticeChanges::renew`], D48).
//!
//! A strip turns as one flat piece, as D48 decides, and it does not pitch
//! with the bending (D60): its centre moves and it turns about its chord
//! and its normal as the paper under it does, never about its span axis.
//! Paper that bends along the chord of a strip, such as a trailing edge
//! bent up or a wing bent along its length, gives the strip camber, not a
//! pitch. A strip that pitched with the rigid motion fitted to such paper
//! carried its lift at the quarter chord ahead of the turn: a trailing edge
//! turned down then raised the lift that turned it further, where the air
//! on a real flap pushes it back. Its air stiffness drove the modes of the
//! dart's trailing edges, and a frozen dart fluttered from 17 m/s. The
//! lattice cannot say what camber does: a trailing edge of 18 mm is half a
//! panel of its strip. Each vortex moving with the paper under it (with the
//! panel under it, or with the paper at its control point and under each
//! piece) gives the same driving air stiffness on these modes and makes a
//! mode grow from 5.5 m/s (FX3, `docs/flight/model.md`, D60).

use paper_geom::{DMat3, DQuat, DVec3};

use super::COORDINATE_ROOM;
use super::mesh::Mesh;
use super::modes::Mode;
use super::motion::{RigidMotion, Weighted, fit};
use crate::air::lattice::{KeptVortex, Lattice, PaperMotion, PieceVortices, Strip};
use crate::air::{
    EnergyGuard, Flow, Pose, StripLoad, StripParts, lattice_changes, lattice_weights, power, strip_parts,
};

/// A triangle of the mesh can lie under a strip only if its
/// normal is within 37° of theirs: `|n · n'|` at least this. The flat parts
/// of a strip that crosses a kink lie within the angle of the kink of its
/// mean normal, and the kinks of the lattice's sheets are at most 40°
/// (`PARTING`); a keel under a wing is at 90°.
const PARALLEL: f64 = 0.8;

/// Paper that lies further than this from every point of a region, metres,
/// is not searched for the region: the samples of a strip lie on its paper,
/// and twice the mesh edge leaves room for a strip that ends beside it.
const SEARCH_SLACK: f64 = 0.024;

/// How a piece of paper moves in one mode, as a flat piece: its point at the
/// body point `x` moves by `at_origin + turn × x`, metres per metre of mode
/// size, and it turns by `turn`, radians per metre.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ModeMotion {
    pub at_origin: DVec3,
    pub turn: DVec3,
}

impl ModeMotion {
    /// `motion` without its turn about the span axis of `strip`; the centre
    /// of the strip moves as `motion` moves it (D60).
    fn of_strip(motion: &RigidMotion, strip: &Strip) -> ModeMotion {
        let span = strip.normal.cross(strip.upstream).normalize_or_zero();
        let turn = motion.turn - span * motion.turn.dot(span);
        let centre = motion.shift + motion.turn.cross(strip.centre - motion.centre);
        ModeMotion { at_origin: centre - turn.cross(strip.centre), turn }
    }

    /// The displacement of the body point `x`.
    pub fn at(&self, x: DVec3) -> DVec3 {
        self.at_origin + self.turn.cross(x)
    }

    /// The work of a force `force` with the torque `torque` about the centre
    /// of mass on this motion: the push of the load on the mode, N per
    /// metre of mode size. `Q_k = F · φ_k + T · ψ_k` of D48, with the
    /// displacement taken at the body origin.
    pub fn work(&self, force: DVec3, torque: DVec3) -> f64 {
        force.dot(self.at_origin) + torque.dot(self.turn)
    }
}

/// How the paper under the strips of one lattice moves in each mode: per
/// strip, per mode.
pub type Footprint = Vec<Vec<ModeMotion>>;

/// The footprint of each of `lattices` on the paper of `mesh` in the stiff
/// shape, for the `modes`: the rigid motion that fits the mesh under each
/// strip best, `φ_sk` and `ψ_sk` of D48, without its pitch (D60).
pub(crate) fn footprints(lattices: &[Lattice; 6], mesh: &Mesh, modes: &[Mode]) -> Vec<Footprint> {
    let paper = MeshPaper::new(mesh);
    let motions = |strip: &Strip| -> Vec<ModeMotion> {
        let region = paper.region(&strip_samples(strip), strip.normal);
        // Every sample gives weight to the corners of its triangle, so the
        // fit fails only for a region whose points lie on one line; such a
        // strip does not move.
        let fitted = |mode: &Mode| fit(&region, &paper.rest, &mode.pattern);
        modes
            .iter()
            .map(|mode| fitted(mode).map_or(ModeMotion::default(), |m| ModeMotion::of_strip(&m, strip)))
            .collect()
    };
    lattices.iter().map(|lattice| lattice.strips.iter().map(motions).collect()).collect()
}

/// Places on the paper of a strip: a grid of 6 along its chord and 3 across
/// its width, in the plane of the strip.
fn strip_samples(strip: &Strip) -> Vec<DVec3> {
    let span = strip.normal.cross(strip.upstream);
    let along = [-5.0, -3.0, -1.0, 1.0, 3.0, 5.0].map(|x| x / 12.0 * strip.chord);
    let across = [-1.0, 0.0, 1.0].map(|y| y / 3.0 * strip.width);
    along.iter().flat_map(|&x| across.map(|y| strip.centre + strip.upstream * x + span * y)).collect()
}

/// The triangles of the mesh with what the search for the paper under a
/// region needs.
struct MeshPaper<'a> {
    mesh: &'a Mesh,
    rest: Vec<DVec3>,
    normals: Vec<DVec3>,
    centroids: Vec<DVec3>,
    /// The distance of the farthest corner from the centroid, per triangle.
    radii: Vec<f64>,
}

impl<'a> MeshPaper<'a> {
    fn new(mesh: &'a Mesh) -> MeshPaper<'a> {
        let rest: Vec<DVec3> = mesh.points.iter().map(|p| p.rest).collect();
        let corners = |t: usize| mesh.triangles[t].corners.map(|i| rest[i]);
        let count = mesh.triangles.len();
        let normals = (0..count)
            .map(|t| {
                let [a, b, c] = corners(t);
                (b - a).cross(c - a).normalize_or_zero()
            })
            .collect();
        let centroids: Vec<DVec3> = (0..count).map(|t| corners(t).iter().sum::<DVec3>() / 3.0).collect();
        let radii =
            (0..count).map(|t| corners(t).iter().map(|c| c.distance(centroids[t])).fold(0.0, f64::max)).collect();
        MeshPaper { mesh, rest, normals, centroids, radii }
    }

    /// The mesh points under `samples` with the weight of each: for each
    /// sample, the corners of the nearest triangle that lies about parallel
    /// to `normal`, weighted by where on the triangle the nearest point
    /// lies. Every sample counts alike, so the weights sum to their number.
    fn region(&self, samples: &[DVec3], normal: DVec3) -> Vec<Weighted> {
        let centre = samples.iter().sum::<DVec3>() / samples.len() as f64;
        let reach = samples.iter().map(|s| s.distance(centre)).fold(0.0, f64::max) + SEARCH_SLACK;
        let near = |t: &usize| self.centroids[*t].distance(centre) <= reach + self.radii[*t];
        let all = 0..self.mesh.triangles.len();
        let mut candidates: Vec<usize> =
            all.clone().filter(|t| self.normals[*t].dot(normal).abs() >= PARALLEL).filter(near).collect();
        if candidates.is_empty() {
            candidates = all.collect();
        }
        samples
            .iter()
            .flat_map(|&sample| {
                let (_, triangle, weights) = candidates
                    .iter()
                    .map(|&t| {
                        let corners = self.mesh.triangles[t].corners.map(|i| self.rest[i]);
                        let weights = closest_on_triangle(sample, corners);
                        let nearest = corners[0] * weights[0] + corners[1] * weights[1] + corners[2] * weights[2];
                        (nearest.distance_squared(sample), t, weights)
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .expect("a mesh has triangles");
                let corners = self.mesh.triangles[triangle].corners;
                corners.into_iter().zip(weights).map(|(point, weight)| Weighted { point, weight })
            })
            .filter(|w| w.weight > 0.0)
            .collect()
    }
}

/// The barycentric weights of the point of the triangle `corners` that lies
/// closest to `p` (Ericson, "Real-Time Collision Detection", 2005, 5.1.5).
pub fn closest_on_triangle(p: DVec3, [a, b, c]: [DVec3; 3]) -> [f64; 3] {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let scale = 1.0 / (va + vb + vc);
    let (v, w) = (vb * scale, vc * scale);
    [1.0 - v - w, v, w]
}

/// The air that moves with the modes, per unit of air density, m³ per
/// square metre of mode size: `a_kl` of D46, row-major. The strip formula of
/// the stiff plane (`added_mass.rs`) on the strips of `lattice`, each by its
/// share: a strip of chord `c` and width `w` carries `π/4 · c² w` along its
/// normal, as far as the mode moves it there. The term of the strip formula
/// for a turn about the span axis drops out: the strips do not pitch with
/// the bending (D60).
pub(crate) fn air_mass(lattice: &Lattice, footprint: &Footprint, count: usize) -> Vec<f64> {
    use std::f64::consts::PI;
    let mut matrix = vec![0.0; count * count];
    for (strip, modes) in lattice.strips.iter().zip(footprint) {
        let through: Vec<f64> = modes.iter().map(|m| m.at(strip.centre).dot(strip.normal)).collect();
        let mass = strip.share * PI / 4.0 * strip.chord.powi(2) * strip.width;
        for k in 0..count {
            for l in 0..count {
                matrix[k * count + l] += mass * through[k] * through[l];
            }
        }
    }
    matrix
}

/// How the paper of a region with the mode motions `modes` has moved at the
/// shape coordinates `sizes`, metres, with the rates `rates`, m/s: turned by
/// the exact rotation of `Σ q_k ψ_k` (D48), moving with `Σ q̇_k` times the
/// motion of each mode.
fn paper_motion(modes: &[ModeMotion], sizes: &[f64], rates: &[f64]) -> PaperMotion {
    let (turn, velocity, spin) = modes.iter().zip(sizes).zip(rates).fold(
        (DVec3::ZERO, DVec3::ZERO, DVec3::ZERO),
        |(turn, velocity, spin), ((mode, size), rate)| {
            (turn + mode.turn * *size, velocity + mode.at_origin * *rate, spin + mode.turn * *rate)
        },
    );
    PaperMotion { rotation: DMat3::from_quat(DQuat::from_scaled_axis(turn)), velocity, spin }
}

/// The work of a load on the shape coordinates, N per metre of mode size,
/// one entry per coordinate; the entries beyond the coordinates of the
/// plane stay zero. A fixed array: the stages of a step make no allocation
/// for it.
pub(crate) type Work = [f64; COORDINATE_ROOM];

/// The changes of the lattice loads by the bending, per lattice and strip,
/// at the moment of the last renewal (D48): of the force, N, and of its
/// torque about the centre of mass, N·m, body frame. A lattice that took no
/// part then counts with no change until the next renewal. The buffers stay
/// from one renewal to the next, so a renewal allocates nothing.
#[derive(Debug, Clone)]
pub struct LatticeChanges {
    changes: [Vec<(DVec3, DVec3)>; 6],
    taking_part: [bool; 6],
    /// Room for the renewal: the motion of the paper under each strip, and
    /// the strengths of the vortices of a piece.
    strips: Vec<PaperMotion>,
    strengths: Vec<[f64; 1]>,
}

impl LatticeChanges {
    /// No change: before the first renewal.
    pub const NONE: LatticeChanges = LatticeChanges {
        changes: [const { Vec::new() }; 6],
        taking_part: [false; 6],
        strips: Vec::new(),
        strengths: Vec::new(),
    };

    /// The changes by the bending `bend` in the flow `flow`: a renewal
    /// from no change.
    pub fn new(air: BentAir, flow: &Flow, bend: Bend) -> LatticeChanges {
        let mut changes = LatticeChanges::NONE;
        changes.renew(air, flow, bend);
        changes
    }

    fn change(&self, lattice: usize, strip: usize) -> (DVec3, DVec3) {
        if self.taking_part[lattice] { self.changes[lattice][strip] } else { (DVec3::ZERO, DVec3::ZERO) }
    }

    /// The changes by the bending `bend` in the flow `flow`, for the
    /// lattices that take part in it (D48): one solve per piece of each.
    pub fn renew(&mut self, air: BentAir, flow: &Flow, bend: Bend) {
        let weights = if flow.density > 0.0 { lattice_weights(flow.air) } else { [0.0; 6] };
        for (index, lattice) in air.lattices.iter().enumerate() {
            self.taking_part[index] = weights[index] > 0.0;
            if !self.taking_part[index] {
                continue;
            }
            self.strips.clear();
            self.strips.extend(air.footprints[index].iter().map(|modes| paper_motion(modes, bend.sizes, bend.rates)));
            let (strips, strengths) = (&self.strips, &mut self.strengths);
            // The vortices of a strip turn and move with it.
            let bent = |piece: &PieceVortices, each: &mut dyn FnMut(&KeptVortex, DVec3, DVec3)| {
                piece.bent_loads(flow.air, flow.omega, |v| strips[v.strip], strengths, each)
            };
            lattice_changes(lattice, flow, bent, &mut self.changes[index]);
        }
    }
}

/// The lattices of a flight model with the footprints of the modes on them.
#[derive(Debug, Clone, Copy)]
pub struct BentAir<'a> {
    pub lattices: &'a [Lattice; 6],
    pub footprints: &'a [Footprint],
}

/// The bending at one moment: sizes, metres, and rates, m/s, of the shape
/// coordinates.
#[derive(Debug, Clone, Copy)]
pub struct Bend<'a> {
    pub sizes: &'a [f64],
    pub rates: &'a [f64],
}

/// The air load on a group of strips: force and torque about the centre of
/// mass, body frame, and the work on each shape coordinate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    pub force: DVec3,
    pub torque: DVec3,
    pub work: Work,
}

impl Load {
    const ZERO: Load = Load { force: DVec3::ZERO, torque: DVec3::ZERO, work: [0.0; COORDINATE_ROOM] };

    /// This load and that of a strip that moves with `modes`.
    fn plus(mut self, strip: &StripLoad, modes: &[ModeMotion]) -> Load {
        self.force += strip.force;
        self.torque += strip.torque;
        for (entry, mode) in self.work.iter_mut().zip(modes) {
            *entry += mode.work(strip.force, strip.torque);
        }
        self
    }

    fn scaled(self, factor: f64) -> Load {
        Load { force: self.force * factor, torque: self.torque * factor, work: self.work.map(|w| w * factor) }
    }

    /// The power that the load puts into the motion of the body and of the
    /// paper, W.
    fn power(&self, flow: &Flow, rates: &[f64]) -> f64 {
        power((self.force, self.torque), flow) + self.work.iter().zip(rates).map(|(w, r)| w * r).sum::<f64>()
    }
}

/// The pose of every strip at the bending `bend`, with the `changes` of the
/// lattice loads.
fn poses<'a>(
    air: BentAir<'a>,
    bend: Bend<'a>,
    changes: &'a LatticeChanges,
) -> impl Fn(usize, usize) -> Option<Pose> + Copy + 'a {
    move |lattice: usize, strip: usize| {
        let paper = paper_motion(&air.footprints[lattice][strip], bend.sizes, bend.rates);
        Some(Pose::new(&air.lattices[lattice].strips[strip], &paper, changes.change(lattice, strip)))
    }
}

/// The air load on the bent plane, guarded as the stiff one (D11, "The
/// blend"), with the work on the shape coordinates counted in the power of
/// each group of loads: the guard counts the energy of the shape as well
/// (D46). Also the share of the loads that the guard kept.
pub fn bent_load(air: BentAir, flow: &Flow, bend: Bend, changes: &LatticeChanges) -> (Load, f64) {
    let [attached, rest] = groups(air, strip_parts(air.lattices, flow, poses(air, bend, changes)));
    let guard = EnergyGuard::new(attached.power(flow, bend.rates), rest.power(flow, bend.rates));
    let (attached, rest) = (attached.scaled(guard.attached), rest.scaled(guard.rest));
    let mut work = attached.work;
    work.iter_mut().zip(rest.work).for_each(|(a, b)| *a += b);
    let load = Load { force: attached.force + rest.force, torque: attached.torque + rest.torque, work };
    (load, guard.attached.min(guard.rest))
}

/// The guarded load on every strip of the bent plane that takes part, each
/// strip's load computed once. The sum of the loads is the force and torque
/// of [`bent_load`].
pub(crate) fn bent_strip_loads(air: BentAir, flow: &Flow, bend: Bend, changes: &LatticeChanges) -> Vec<StripLoad> {
    let parts: Vec<StripParts> = strip_parts(air.lattices, flow, poses(air, bend, changes)).collect();
    let [attached, rest] = groups(air, parts.iter().copied());
    let guard = EnergyGuard::new(attached.power(flow, bend.rates), rest.power(flow, bend.rates));
    parts.iter().map(|parts| parts.guarded(guard)).collect()
}

/// The loads of the strips `parts` of the bent plane in their two groups,
/// attached and the rest.
fn groups(air: BentAir, parts: impl Iterator<Item = StripParts>) -> [Load; 2] {
    parts.fold([Load::ZERO; 2], |[attached, rest], parts| {
        let modes = &air.footprints[parts.lattice][parts.strip];
        [attached.plus(&parts.attached, modes), rest.plus(&parts.rest, modes)]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_point_of_a_triangle_is_found_inside_and_on_its_edges() {
        let corners = [DVec3::ZERO, DVec3::X, DVec3::Y];
        let at = |p: DVec3| {
            let w = closest_on_triangle(p, corners);
            corners[0] * w[0] + corners[1] * w[1] + corners[2] * w[2]
        };
        assert!(at(DVec3::new(0.2, 0.3, 0.5)).distance(DVec3::new(0.2, 0.3, 0.0)) < 1e-15);
        assert!(at(DVec3::new(-1.0, -1.0, 0.0)).distance(DVec3::ZERO) < 1e-15);
        assert!(at(DVec3::new(0.5, -1.0, 0.2)).distance(DVec3::new(0.5, 0.0, 0.0)) < 1e-15);
        assert!(at(DVec3::new(1.0, 1.0, 0.0)).distance(DVec3::new(0.5, 0.5, 0.0)) < 1e-15);
    }

    /// Gap 16 of `docs/architecture/test-quality.md`: a point in each of the
    /// seven regions of a triangle (Ericson 5.1.5) gets the weights of its
    /// closest point, worked out by hand. The triangle `a = (0, 0)`,
    /// `b = (4, 0)`, `c = (1, 3)` has no symmetry, so a swapped term shows.
    /// The points lie off its plane by `h`, which changes nothing.
    #[test]
    fn a_point_beyond_each_edge_and_corner_gets_the_weights_of_its_closest_point() {
        let corners = [DVec3::ZERO, DVec3::new(4.0, 0.0, 0.0), DVec3::new(1.0, 3.0, 0.0)];
        let at = |x: f64, y: f64, h: f64| closest_on_triangle(DVec3::new(x, y, h), corners);
        let cases = [
            // Beyond a corner: the corner.
            ((-1.0, -1.0, 0.3), [1.0, 0.0, 0.0]),
            ((5.0, -1.0, 0.0), [0.0, 1.0, 0.0]),
            ((0.5, 5.0, -0.2), [0.0, 0.0, 1.0]),
            // Below `ab` at x = 1.5: 1.5 / 4 of the way from `a` to `b`.
            ((1.5, -2.0, 0.7), [0.625, 0.375, 0.0]),
            // 0.4 of the way along `ac`, moved out along its outer normal
            // `(-3, 1)` by half: `(0.4 - 1.5, 1.2 + 0.5)`.
            ((-1.1, 1.7, 0.0), [0.6, 0.0, 0.4]),
            // A quarter of the way from `b` to `c`, `(3.25, 0.75)`, moved
            // out along the outer normal `(1, 1)` of `bc` by 0.6.
            ((3.85, 1.35, 0.1), [0.0, 0.75, 0.25]),
            // Inside: `(1.5, 1) = a + v (b − a) + w (c − a)` gives `w = 1/3`,
            // `v = (1.5 − w) / 4 = 7/24`.
            ((1.5, 1.0, 0.4), [1.0 - 7.0 / 24.0 - 1.0 / 3.0, 7.0 / 24.0, 1.0 / 3.0]),
        ];
        for ((x, y, h), expected) in cases {
            let weights = at(x, y, h);
            let off = weights.iter().zip(expected).map(|(w, e)| (w - e).abs()).fold(0.0, f64::max);
            assert!(off < 1e-12, "({x}, {y}, {h}): {weights:?} against {expected:?}");
        }
    }

    /// Gap 15 of `docs/architecture/test-quality.md`: the power that a load
    /// puts in is that of its force on the body, which moves at `−air`
    /// through the air, plus its torque times the turn rate, plus the work
    /// on each shape coordinate times its rate. Here `F = (1, 2, 3)`,
    /// `air = (−4, 0.5, 0)`: `−F · air = 3`; `T = (0.5, 0, −1)`,
    /// `ω = (2, 1, 3)`: `T · ω = −2`; work `(0.5, −2)` at rates `(3, 0.25)`:
    /// `1.5 − 0.5 = 1`. In all 2 W. Scaled by 2, every term doubles.
    #[test]
    fn the_power_of_a_load_sums_its_force_torque_and_work_on_the_paper() {
        let params = crate::AeroParams::default();
        let flow = Flow {
            air: DVec3::new(-4.0, 0.5, 0.0),
            omega: DVec3::new(2.0, 1.0, 3.0),
            density: 1.225,
            viscosity: 1.46e-5,
            params: &params,
        };
        let mut work = [0.0; COORDINATE_ROOM];
        work[..2].copy_from_slice(&[0.5, -2.0]);
        let load = Load { force: DVec3::new(1.0, 2.0, 3.0), torque: DVec3::new(0.5, 0.0, -1.0), work };
        let rates = [3.0, 0.25];
        assert_eq!(load.power(&flow, &rates), 2.0);
        let double = load.scaled(2.0);
        assert_eq!((double.force, double.torque), (DVec3::new(2.0, 4.0, 6.0), DVec3::new(1.0, 0.0, -2.0)));
        assert_eq!(&double.work[..2], &[1.0, -4.0]);
        assert_eq!(double.power(&flow, &rates), 4.0);
    }

    /// The footprints of three "modes" that move the plane as a rigid
    /// body: up, nose up, and rolled.
    fn rigid_footprints(lattices: &[Lattice; 6]) -> Vec<Footprint> {
        let modes = vec![
            ModeMotion { at_origin: DVec3::Y, turn: DVec3::ZERO },
            ModeMotion { at_origin: DVec3::ZERO, turn: DVec3::Z },
            ModeMotion { at_origin: DVec3::ZERO, turn: DVec3::X },
        ];
        lattices.iter().map(|lattice| vec![modes.clone(); lattice.strips.len()]).collect()
    }

    /// Paper that moves with the rates of rigid "modes" meets the air as the
    /// rigid plane does that moves so: the push on each mode is the
    /// matching part of the force and torque of the stiff model in the air
    /// of that motion.
    #[test]
    fn paper_that_moves_as_a_rigid_body_feels_the_air_of_the_stiff_plane() {
        let plane = super::super::targets::preset("classic_dart");
        let model = crate::FlightModel::new(&plane).unwrap();
        let footprints = rigid_footprints(model.lattices());
        let air = BentAir { lattices: model.lattices(), footprints: &footprints };
        let params = crate::AeroParams::default();
        let flow = Flow {
            air: DVec3::new(-12.0, -1.3, 0.4),
            omega: DVec3::new(0.2, -0.3, 0.5),
            density: 1.225,
            viscosity: 1.4607e-5,
            params: &params,
        };
        let sizes = [0.0; 3];
        let rates = [0.3, -0.7, 0.4];
        let bend = Bend { sizes: &sizes, rates: &rates };
        let (bent, _) = bent_load(air, &flow, bend, &LatticeChanges::new(air, &flow, bend));
        let moved = Flow {
            air: flow.air - DVec3::Y * rates[0],
            omega: flow.omega + DVec3::Z * rates[1] + DVec3::X * rates[2],
            ..flow
        };
        let (force, torque) = crate::air::air_load(model.lattices(), &moved);
        let expected = [force.y, torque.z, torque.x];
        println!("bent {:?}\nexpected {expected:?}\nforce {:?} against {force:?}", &bent.work[..3], bent.force);
        for (got, want) in bent.work.iter().zip(expected) {
            assert!((got - want).abs() < 1e-6 * force.length(), "{got} against {want}");
        }
        assert!(bent.force.distance(force) < 1e-6 * force.length());
    }
}
