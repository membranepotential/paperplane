//! Horseshoe vortices: what they induce, the conditions that fix their
//! strengths, the force on their bound pieces, and the strengths and
//! loads on bent paper (D48).

use std::f64::consts::PI;

use paper_geom::{DMat3, DVec3};

use super::MIN_CHORD;
use super::load::{AttachedLoad, Motion, motion};
use crate::linalg::Factors;

/// The share of the Kutta–Joukowski force that a leg of a vortex carries.
/// Air that crosses a wing sideways meets the legs, and in Weissinger's and
/// Queijo's theory the legs at both side edges carry its force in full.
/// Linehan and Mohseni ("Theoretical Prediction of Roll Moment due to
/// Sideslip for Thin Low-Aspect-Ratio Wings", AIAA Journal 57(4), 2019,
/// equations 4 to 11) measured half of the resulting roll moment on thin
/// flat plates of aspect ratio 0.75 to 3 at a Reynolds number of 75 000. On
/// the side that the air comes from, the vortex of the side edge rolls up
/// over the wing and follows the stream, so it carries no force; on the lee
/// side it carries all of it. The lattice does not know which side of a leg
/// faces the wind when it sets up its table of loads, so every leg carries
/// half. For a wing with two side edges that is the same roll moment.
pub(super) const LEG_SHARE: f64 = 0.5;

/// Core radius of a vortex as seen from another sheet, as a fraction of the
/// strip width of the vortex. Without a core the velocity next to a vortex
/// line has no bound, and a control point of one sheet can lie on a vortex
/// line of another. Within one sheet no control point lies on a line, and a
/// core would only distort the result (AVL does the same).
const CORE: f64 = 0.1;

/// A straight piece of a vortex on the paper.
pub(super) struct Segment {
    pub(super) from: DVec3,
    pub(super) to: DVec3,
    /// The normal of the paper under the piece.
    pub(super) normal: DVec3,
}

/// A horseshoe vortex before the strengths are known.
pub(super) struct Vortex {
    /// Index of the sheet in the lattice.
    pub(super) sheet: usize,
    /// The normal of the panel: no air flows through the paper along it.
    pub(super) normal: DVec3,
    pub(super) control: DVec3,
    /// The bound segment, across the strip from its left edge to its right
    /// edge.
    pub(super) bound: Segment,
    /// The pieces of the two legs on the paper, in the direction of the
    /// vortex: from the trailing edge forward along the left edge of the
    /// strip, and back to the trailing edge along the right edge.
    pub(super) legs: Vec<Segment>,
    /// Where the legs leave the paper: where the vortex comes onto the
    /// paper and where it leaves it.
    pub(super) trailing: [DVec3; 2],
    pub(super) width: f64,
}

/// The matrix of the conditions of the vortices, whose lines leave toward
/// `wake`: row `i` holds the velocity that each vortex of unit strength
/// induces at the control point of vortex `i`, along its normal.
pub(super) fn conditions(vortices: &[Vortex], wake: DVec3) -> Vec<f64> {
    let n = vortices.len();
    let mut matrix = Vec::with_capacity(n * n);
    for at in vortices {
        matrix.extend(vortices.iter().map(|vortex| {
            let core = if vortex.sheet == at.sheet { 0.0 } else { CORE * vortex.width };
            induced(at.control, vortex, wake, core).dot(at.normal)
        }));
    }
    matrix
}

/// The strengths of the vortices: the strength of each is the product of its
/// row with the motion. No flow through the paper: the velocity the vortices
/// induce along the normal cancels that of the motion, `air − ω × r`, at each
/// control point.
pub(super) fn circulations(vortices: &[Vortex], factors: &Factors) -> Vec<Motion> {
    let mut through: Vec<Motion> = vortices.iter().map(|v| motion(-v.normal, v.control.cross(v.normal))).collect();
    factors.solve(&mut through);
    through
}

/// The pieces of a vortex that carry force. Kutta–Joukowski: a piece `l` of
/// a vortex of strength `Γ` in the air stream `u` feels the force
/// `ρ Γ u × l`. Of that the part along the normal `n` of the paper under the
/// piece is kept, `ρ Γ u · (l × n)`: a sharp edge carries no suction. The
/// force acts at the middle of the piece. Only the pieces on the paper carry
/// force: the bound piece in full, and the two legs by [`LEG_SHARE`].
pub(super) fn arms(vortex: &Vortex) -> Vec<Arm> {
    let pieces = std::iter::once((&vortex.bound, 1.0)).chain(vortex.legs.iter().map(|leg| (leg, LEG_SHARE)));
    pieces
        .map(|(piece, share)| Arm {
            point: (piece.from + piece.to) / 2.0,
            along: piece.to - piece.from,
            share,
            normal: piece.normal,
        })
        .collect()
}

/// The load on the vortices of one strip, see [`arms`].
pub(super) fn attached_load(vortices: &[KeptVortex], circulations: &[Motion]) -> AttachedLoad {
    let mut load = AttachedLoad([[0.0; 6]; 21]);
    for (v, circulation) in vortices.iter().zip(circulations) {
        for piece in &v.arms {
            let arm = piece.arm(piece.normal);
            // `u · arm` with the air stream `u = air − ω × point`.
            let stream = motion(arm, -piece.point.cross(arm));
            load.add_force(circulation, &stream, piece.point, piece.normal);
        }
    }
    load
}

/// A piece of a vortex that carries force (see [`arms`]), body frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Arm {
    /// Where the force acts: the middle of the piece.
    pub point: DVec3,
    /// The piece `l`, in the direction of the vortex, metres.
    pub along: DVec3,
    /// The share of the force that the piece carries.
    pub share: f64,
    /// The normal of the paper under the piece.
    pub normal: DVec3,
}

impl Arm {
    /// `(l × normal)` times the share: the force per unit of strength and
    /// density is `(u · arm) normal`.
    pub(super) fn arm(&self, normal: DVec3) -> DVec3 {
        self.along.cross(normal) * self.share
    }

    /// The force on this piece on paper turned as `p` turns it, per unit of
    /// air density: `Γ (u · (l × n')) n'` with the turned normal `n'`, the
    /// vortex strength `strength` and the air `stream` at the piece.
    fn bent_force(&self, strength: f64, stream: DVec3, p: &PaperMotion) -> DVec3 {
        let normal = p.rotation * self.normal;
        normal * (strength * stream.dot(self.arm(normal)))
    }
}

/// A vortex as the loads of a bent plane need it (D48).
#[derive(Debug, Clone)]
pub(crate) struct KeptVortex {
    /// Index of its strip in [`Lattice::strips`](super::Lattice::strips).
    pub strip: usize,
    pub normal: DVec3,
    pub control: DVec3,
    pub arms: Vec<Arm>,
}

/// The vortices of the lattice for one piece of the band of parting angles
/// (see [`Lattice::new`](super::Lattice::new)) and the factored matrix of their conditions. Kept
/// for the loads of a bent plane: its turned paper asks for new strengths of
/// the same vortices, one solve with these factors (D48).
#[derive(Debug, Clone)]
pub(crate) struct PieceVortices {
    pub vortices: Vec<KeptVortex>,
    pub(super) factors: Factors,
}

/// How the paper under a strip or a vortex has moved by bending (D48): it
/// has turned by `rotation` and moves with the velocity
/// `velocity + spin × x` at the body point `x`. The lattice keeps the places
/// of its vortices; only their directions turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PaperMotion {
    pub rotation: DMat3,
    /// Velocity of the paper at the origin of the body frame, m/s.
    pub velocity: DVec3,
    /// Rate of turn of the paper, rad/s, body frame.
    pub spin: DVec3,
}

impl PaperMotion {
    /// m/s, body frame.
    pub(crate) fn velocity_at(&self, x: DVec3) -> DVec3 {
        self.velocity + self.spin.cross(x)
    }
}

impl PieceVortices {
    /// Calls `each` with every vortex of the bent paper, the force of
    /// attached flow on it and its torque about the centre of mass, body
    /// frame, per unit of air density, in the order of the vortices.
    /// `paper(v)` is how the paper under the vortex `v` has moved;
    /// `strengths` is room for the solve, kept between calls. The air
    /// velocity `air` at the centre of mass and the angular velocity `omega`
    /// are in the body frame.
    ///
    /// No flow through the turned paper at the control points, which see the
    /// air less the motion of the body and of the paper; the matrix of the
    /// conditions stays: the vortices of a piece of paper that turns as a
    /// whole turn with it, so what they induce along its normal does not
    /// change. The force of each piece is that of [`arms`] with the turned
    /// normal `n'` in place of `n`, `ρ Γ u · (l × n') n'`, and the piece `l`
    /// where it was. Turning `l` with the paper as well lifts the dart's
    /// wings, raised by 10°, by 0.940 of the level wings where the reshaped
    /// dart lifts 0.913; with `l` kept, 0.930 (D48, "Checks").
    pub(crate) fn bent_loads(
        &self,
        air: DVec3,
        omega: DVec3,
        paper: impl Fn(&KeptVortex) -> PaperMotion,
        strengths: &mut Vec<[f64; 1]>,
        each: &mut dyn FnMut(&KeptVortex, DVec3, DVec3),
    ) {
        self.bent_strengths(air, omega, self.vortices.iter().map(&paper), strengths);
        for (v, [strength]) in self.vortices.iter().zip(strengths.iter()) {
            let p = paper(v);
            let (force, torque) = v.arms.iter().fold((DVec3::ZERO, DVec3::ZERO), |(force, torque), piece| {
                let f = piece.bent_force(*strength, stream(air, omega, &p, piece.point), &p);
                (force + f, torque + piece.point.cross(f))
            });
            each(v, force, torque);
        }
    }

    /// The strengths of the vortices on bent paper, into `strengths`:
    /// no flow through the turned paper at the control points. `paper`
    /// gives the motion of the paper at each control point, in the order of
    /// the vortices.
    fn bent_strengths(
        &self,
        air: DVec3,
        omega: DVec3,
        paper: impl Iterator<Item = PaperMotion>,
        strengths: &mut Vec<[f64; 1]>,
    ) {
        strengths.clear();
        strengths.extend(
            self.vortices
                .iter()
                .zip(paper)
                .map(|(v, p)| [-(p.rotation * v.normal).dot(stream(air, omega, &p, v.control))]),
        );
        self.factors.solve(strengths);
    }

    /// FX3 probe: as [`PieceVortices::bent_loads`], but the condition of
    /// each vortex sees the paper at its control point, `control[i]`, and
    /// each piece of it the paper under the piece, `arms[i][j]`. The force
    /// of each piece, per unit of air density, body frame.
    #[cfg(test)]
    pub(crate) fn bent_arm_forces(
        &self,
        air: DVec3,
        omega: DVec3,
        control: &[PaperMotion],
        arms: &[Vec<PaperMotion>],
    ) -> Vec<Vec<DVec3>> {
        let mut strengths = Vec::new();
        self.bent_strengths(air, omega, control.iter().copied(), &mut strengths);
        self.vortices
            .iter()
            .zip(arms)
            .zip(strengths)
            .map(|((v, papers), [strength])| {
                let force = |(piece, p): (&Arm, &PaperMotion)| {
                    piece.bent_force(strength, stream(air, omega, p, piece.point), p)
                };
                v.arms.iter().zip(papers).map(force).collect()
            })
            .collect()
    }
}

/// The air that the point `at` of paper that moves with `p` meets, body
/// frame: the air velocity `air` at the centre of mass less the motion of
/// the body, turning with `omega`, and of the paper.
fn stream(air: DVec3, omega: DVec3, p: &PaperMotion, at: DVec3) -> DVec3 {
    air - omega.cross(at) - p.velocity_at(at)
}

/// Velocity at `p` induced by a horseshoe vortex of unit strength.
fn induced(p: DVec3, vortex: &Vortex, wake: DVec3, core: f64) -> DVec3 {
    let [start, end] = vortex.trailing;
    let pieces = std::iter::once(&vortex.bound).chain(&vortex.legs);
    let on_paper: DVec3 = pieces.map(|piece| segment(p, piece.from, piece.to, core)).sum();
    on_paper - ray(p, start, wake, core) + ray(p, end, wake, core)
}

/// Velocity at `p` induced by a straight vortex of unit strength from `a` to
/// `b` (Biot–Savart; Mason, eq. 6-48, after Bertin and Smith). `core` is the
/// core radius in metres.
pub(super) fn segment(p: DVec3, a: DVec3, b: DVec3, core: f64) -> DVec3 {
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
