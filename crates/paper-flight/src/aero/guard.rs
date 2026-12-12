//! The guard on the power of the air loads: it keeps the air from adding
//! energy to the motion (see [`EnergyGuard`]).

use paper_geom::DVec3;

use super::{Flow, stiff, strip_parts};
use crate::lattice::Lattice;

/// The factors that keep the air from adding energy to the motion: one for
/// the attached loads of all strips, one for all other loads.
///
/// The air around a plane at rest has no energy to give, so all air loads
/// together must take energy out of the motion or do no work. The loads of
/// the lattice do not always: its vortex forces act at the quarter chord of
/// a panel and follow the flow at its three-quarter chord, the wake lies
/// fixed in the plane of each strip, and the blend keeps the load of one
/// strip while it drops that of another. On a sheet with parts at an angle
/// that tumbles and spins at once they can push the motion along. The model
/// therefore compares the power of all attached loads together with the
/// power of all other loads together. While the two add up to a loss, as in
/// every glide, nothing is changed. If one group puts in more than the other
/// takes out, that whole group is scaled down until the sum is a small loss,
/// see [`GUARD_MARGIN`].
///
/// Measured 2026-12-10 on the 270 flights of the corpus test: the guard
/// acts in 3 (`KNOWN_GUARDED` in `tests/corpus_flights.rs`). In 20000 random throws
/// of the corpus planes it acts in 193; in 182 of them the two powers sum
/// to a gain at the start of a step, in the other 11 to a loss within the
/// margin. Without it the energy rises in 182.
///
/// Both factors are continuous in the motion: they depend on the two sums
/// only, they leave one as the sum of the powers passes the margin, and
/// where both powers vanish the loads vanish as well. No load is switched by
/// its sign. See the doc, "The blend".
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct EnergyGuard {
    pub attached: f64,
    pub rest: f64,
}

impl EnergyGuard {
    /// `attached` and `rest` are the powers that the two groups of loads put
    /// into the motion, in watts; negative while they take energy out.
    pub(crate) fn new(attached: f64, rest: f64) -> EnergyGuard {
        // The factor for a group that puts in `gain` while the other group
        // takes out `-other`.
        let kept = |gain: f64, other: f64| {
            if gain > 0.0 { ((1.0 - GUARD_MARGIN) * (-other).max(0.0) / gain).min(1.0) } else { 1.0 }
        };
        EnergyGuard { attached: kept(attached, rest), rest: kept(rest, attached) }
    }
}

/// The share of Munk's moment `−v × p` that the plane feels, so that the
/// force of the turning air (D103, `−ω × p`) moves energy from the spin to
/// the path and never makes it. `turning` is the power of that force, and
/// `strips` that of all strip loads after [`EnergyGuard`], in watts.
///
/// In Kirchhoff's equations the force and Munk's moment come as a pair that
/// does no work: what the force puts into the path, the moment takes out of
/// the spin. The model keeps the force and leaves the moment out, because
/// the torques of the strips stand in for it (Li and others 2022, their
/// point iv). Those torques are measured on plates at rest, and at a fast
/// spin they can take out less than the force puts in. The share is zero
/// while the strip loads take out at least the force's power, less
/// [`GUARD_MARGIN`]; above that, it is the part of the moment that brings
/// the sum of the powers back to that small loss. It never exceeds 1, the
/// whole moment of the ideal fluid, and it is continuous in both powers.
/// See the doc, "Added mass".
pub(crate) fn unpaid_share(turning: f64, strips: f64) -> f64 {
    if turning > 0.0 { (1.0 - (1.0 - GUARD_MARGIN) * (-strips).max(0.0) / turning).max(0.0) } else { 0.0 }
}

/// A group that puts energy in keeps what the other group takes out, less
/// this share. With a share of zero the powers sum to zero at the start of
/// each step, and the error of the integration over the step then raises
/// the energy: by up to 2.5e-8 of the kinetic energy at release per step in
/// 11 of 6000 random throws of the corpus planes. With 0.02 no step of 20000
/// such throws raises it.
const GUARD_MARGIN: f64 = 0.02;

/// The sums of the attached loads and of the other loads over all strips:
/// force and torque about the centre of mass, in the body frame.
type GroupSums = [(DVec3, DVec3); 2];

pub(super) fn group_sums(lattices: &[Lattice; 6], flow: &Flow) -> GroupSums {
    strip_parts(lattices, flow, stiff).fold([(DVec3::ZERO, DVec3::ZERO); 2], |[attached, rest], parts| {
        [
            (attached.0 + parts.attached.force, attached.1 + parts.attached.torque),
            (rest.0 + parts.rest.force, rest.1 + parts.rest.torque),
        ]
    })
}

/// The power that a load puts into the motion of the plane through the air,
/// in watts.
pub(crate) fn power((force, torque): (DVec3, DVec3), flow: &Flow) -> f64 {
    torque.dot(flow.omega) - force.dot(flow.air)
}

pub(super) fn energy_guard([attached, rest]: GroupSums, flow: &Flow) -> EnergyGuard {
    EnergyGuard::new(power(attached, flow), power(rest, flow))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_group_of_loads_that_puts_energy_in_is_scaled_to_what_the_other_takes_out() {
        // A glide: both groups take energy out, nothing is scaled.
        assert_eq!(EnergyGuard::new(-2.0, -1.0), EnergyGuard { attached: 1.0, rest: 1.0 });
        // The attached loads put in less than the others take out.
        assert_eq!(EnergyGuard::new(0.5, -1.0), EnergyGuard { attached: 1.0, rest: 1.0 });
        // They put in four times as much: a quarter of them is kept, less
        // the margin. The sum of the powers is then a small loss.
        let kept = 0.25 * (1.0 - GUARD_MARGIN);
        assert_eq!(EnergyGuard::new(4.0, -1.0), EnergyGuard { attached: kept, rest: 1.0 });
        assert!(4.0 * kept - 1.0 < 0.0);
        // The same for the other loads, and nothing is kept of two gains.
        assert_eq!(EnergyGuard::new(-1.0, 4.0), EnergyGuard { attached: 1.0, rest: kept });
        assert_eq!(EnergyGuard::new(1.0, 2.0), EnergyGuard { attached: 0.0, rest: 0.0 });
        assert_eq!(EnergyGuard::new(0.0, 0.0), EnergyGuard { attached: 1.0, rest: 1.0 });
        // The factor leaves one without a step, where the gain reaches what
        // the other group takes out less the margin.
        let onset = 1.0 - GUARD_MARGIN;
        assert_eq!(EnergyGuard::new(onset * (1.0 - 1e-9), -1.0).attached, 1.0);
        let beyond = EnergyGuard::new(onset * (1.0 + 1e-9), -1.0).attached;
        assert!(beyond < 1.0 && beyond > 1.0 - 2e-9);
    }

    #[test]
    fn munks_moment_pays_only_what_the_strip_loads_leave_of_the_turning_airs_power() {
        // The force takes energy out or does no work: no moment.
        assert_eq!(unpaid_share(-1.0, -2.0), 0.0);
        assert_eq!(unpaid_share(0.0, 0.0), 0.0);
        // The strip loads take out more than the force puts in: no moment.
        assert_eq!(unpaid_share(1.0, -2.0), 0.0);
        // They take out half of it: the moment takes out the rest, and the
        // sum of all three powers is the guard's small loss.
        let share = unpaid_share(2.0, -1.0);
        assert!((2.0 - 2.0 * share - 1.0 + GUARD_MARGIN).abs() < 1e-15, "{share}");
        // Nothing to take it out but the moment: the whole moment, which with
        // the force does no work, as in the ideal fluid.
        assert_eq!(unpaid_share(1.0, 0.0), 1.0);
        assert_eq!(unpaid_share(1.0, 0.5), 1.0);
        // The share leaves zero without a step.
        let onset = 1.0 - GUARD_MARGIN;
        assert_eq!(unpaid_share(onset * (1.0 - 1e-9), -1.0), 0.0);
        assert!(unpaid_share(onset * (1.0 + 1e-9), -1.0) < 2e-9);
    }
}
