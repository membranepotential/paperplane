//! The whole load of the air on the plane in one state: the loads of the
//! strips as the guard left them (D10, D11), and the force of the turning
//! air (D103) under its own guard. The equations of motion add gravity and
//! the plane's own turning terms to it (`Simulation::motion_rate`).

use paper_geom::DVec3;

use super::{Flow, ForceTorque, air_load_and_kept, kept, power};
use crate::lattice::Lattice;
use crate::linalg::{Mat6, apply};

/// The shares of the air loads that the guard on their power kept in one
/// evaluation: 1 where it did not act, less where it scaled loads down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Kept {
    /// Of a group of strip loads: the smaller factor of the two groups.
    pub strips: f64,
    /// Of the force of the turning air (D103).
    pub turning_air: f64,
}

impl Kept {
    pub(crate) const ALL: Kept = Kept { strips: 1.0, turning_air: 1.0 };

    /// The smaller share of each.
    pub(crate) fn min(self, other: Kept) -> Kept {
        Kept { strips: self.strips.min(other.strips), turning_air: self.turning_air.min(other.turning_air) }
    }
}

/// The load of the air on the whole plane in one state, body frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlaneAirLoad {
    /// The loads of all strips as the guard left them: force and torque
    /// about the centre of mass (D10, D11).
    pub strips: ForceTorque,
    /// The momentum of the air that moves with the plane (D103), times the
    /// share of it that the guard kept, kg·m/s: the first three rows of
    /// `ρ M_a (v, ω)`. Its force is `−ω × air_momentum`. The equations of
    /// motion take that force together with the plane's own turning term,
    /// `−ω × (m v + air_momentum)`, the sum the flight has always made, so
    /// that every flight stays the same to the last bit.
    pub air_momentum: DVec3,
    /// The shares the guard kept.
    pub kept: Kept,
}

/// The load of the air on the stiff plane with the `lattices` and the
/// added mass `added_mass` (per unit air density) in `flow`.
pub(crate) fn plane_air_load(lattices: &[Lattice; 6], added_mass: &Mat6, flow: &Flow) -> PlaneAirLoad {
    let ((force, torque), strips) = air_load_and_kept(lattices, flow);
    PlaneAirLoad::of_strips(ForceTorque { force, torque }, strips, added_mass, flow)
}

impl PlaneAirLoad {
    /// The load of the air on a plane whose strip loads, as the guard left
    /// them, are `strips`, of which the guard kept the share `kept_strips`:
    /// those of [`plane_air_load`] for the stiff plane, those of the bent
    /// plane for a bending flight (D48). Both take the added mass of the
    /// stiff plane, as the bending flight takes its inertia (D46).
    pub(crate) fn of_strips(strips: ForceTorque, kept_strips: f64, added_mass: &Mat6, flow: &Flow) -> PlaneAirLoad {
        let (v, omega) = (-flow.air, flow.omega);
        // D103: the momentum of the air that moves with the plane, the first
        // three rows of `ρ M_a (v, ω)`. It turns with the body frame as the
        // plane's own momentum does, which gives the force `−ω × p` of Li and
        // others (2022, eq. 4.1 and 4.2). Its partner in the torque, Munk's
        // moment `−v × p`, stays out: the lattice carries it in attached
        // flow. Alone the force does work, so the guard on the power of the
        // air loads judges it as one more group, against the strip loads as
        // the guard left them (`kept`, the doc's "Added mass").
        let of_air = apply(added_mass, &[v.x, v.y, v.z, omega.x, omega.y, omega.z]);
        let air_momentum = DVec3::new(of_air[0], of_air[1], of_air[2]) * flow.density;
        // The force is linear in `p`, so the share kept scales `p`; where the
        // guard keeps all of it, the sum is the one of D103 to the last bit.
        let turning_air = kept(-omega.cross(air_momentum).dot(v), power((strips.force, strips.torque), flow));
        // The probe of the thrown sheet, in tests only (`aero/probe.rs`):
        // the force of D103 without the guard, or no such force.
        #[cfg(test)]
        let turning_air = match super::probe::terms() {
            terms if !terms.turning_force => 0.0,
            terms if !terms.guard => 1.0,
            _ => turning_air,
        };
        PlaneAirLoad {
            strips,
            air_momentum: air_momentum * turning_air,
            kept: Kept { strips: kept_strips, turning_air },
        }
    }
}
