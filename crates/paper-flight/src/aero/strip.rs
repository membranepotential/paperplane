//! The load on one strip: attached flow from the lattice, separated flow
//! from the plate model, their blend by the local angle of attack, turning
//! in separated flow and skin friction (D11).

use std::f64::consts::{FRAC_PI_2, PI};

use paper_geom::DVec3;

use super::{AirLoad, Flow, ForceTorque, NO_FLOW, Pose, StripLoad};
use crate::AeroParams;
use crate::lattice::{Products, Strip};

/// Normal force of a plate in separated flow (Lindenburg, as quoted in
/// research note 06): `C_N = C_90 · sin α / (0.56 + 0.44 sin α)`.
const LINDENBURG: (f64, f64) = (0.56, 0.44);

/// Centre of pressure in separated flow, in chords ahead of mid-chord:
/// `SEPARATED_CENTRE · (1 − α / 90°)`, measured on plates from stall to 90°
/// (Li et al. 2022). Lindenburg's fit agrees within 0.02 chords from 45° to
/// 90°, the range it was made for (see the doc, D11).
const SEPARATED_CENTRE: f64 = 0.2;

/// The correction of the centre of pressure moves the attached force by at
/// most this many chords.
const MAX_CENTRE_SHIFT: f64 = 0.5;

/// Friction coefficient of one side of a plate in laminar flow (Blasius):
/// `1.328 / √Re`.
const BLASIUS: f64 = 1.328;

/// A plate of chord `c` that turns at the rate `ω` about its mid-chord line
/// in still air is braked by the couple `ρ C_90 c⁴ ω|ω| / 64` per span: the
/// plate drag `½ ρ C_90 |ωx| ωx` at each distance `x`, times `x`, summed over
/// the chord (Andersen et al. 2005, eq. 6.11).
const TURNING_DRAG: f64 = 1.0 / 64.0;

/// The terms of the load on one strip, lying as built or, with a `pose`, as
/// in a bent plane (D48).
pub(super) fn strip_load(strip: &Strip, pose: Option<&Pose>, flow: &Flow, products: &Products) -> AirLoad {
    let (normal, upstream) = pose.map_or((strip.normal, strip.upstream), |pose| (pose.normal, pose.upstream));
    let u = flow.air - flow.omega.cross(strip.centre);
    // The stiff plane adds nothing here, not even a zero: its loads stay
    // what they were before the bent plane, bit for bit.
    let u = pose.map_or(u, |pose| u - pose.moving);
    let through = u.dot(normal);
    let tangential = u - normal * through;
    let in_plane = tangential.length();
    let speed = (through * through + in_plane * in_plane).sqrt();
    let flowing = speed >= NO_FLOW;
    let alpha = if flowing { through.abs().atan2(in_plane) } else { FRAC_PI_2 };
    let area = strip.chord * strip.width;

    // The force of attached flow from the lattice and its torque. On a flat
    // strip the force lies along the normal; on a strip with a kink each
    // part of it lies along the normal of the paper there.
    let (lattice_force, lattice_torque) = strip.attached.as_ref().map_or((DVec3::ZERO, DVec3::ZERO), |load| {
        let (force, torque) = load.at(products);
        let stiff = (force * flow.density, torque * flow.density);
        pose.map_or(stiff, |pose| (stiff.0 + pose.change.0, stiff.1 + pose.change.1))
    });
    let attached = lattice_force.dot(normal);
    // The lattice holds for a strip only while three angles are small (see
    // the doc, D11): the angle of attack at mid-chord, the angle at which the
    // air meets the edge that turns against it, and the angle at which a
    // plate in plane flow would carry the load that the lattice puts on the
    // strip, `C_N = 2π sin α`. The second one is larger on a plane that
    // turns fast, the third one where other surfaces close by load the
    // strip. In a steady glide the first one decides. The second is never
    // smaller than the first, so the larger sine of the last two decides.
    let span_axis = normal.cross(upstream);
    let turning = flow.omega.dot(span_axis);
    let attached_fraction = if strip.attached.is_none() || !flowing {
        0.0
    } else {
        let at_edge = through.abs() + 0.5 * strip.chord * turning.abs();
        let edge_sine = at_edge / (at_edge * at_edge + in_plane * in_plane).sqrt();
        let load_sine = attached.abs() / (PI * flow.density * speed * speed * area);
        attached_fraction(edge_sine.max(load_sine).min(1.0).asin(), strip.span.stalls_later, flow.params)
    };

    // The terms of attached flow besides the lattice's force, before the
    // blend.
    let (mut centre_shift, mut edge_vortices) = (DVec3::ZERO, ForceTorque::ZERO);
    if attached_fraction > 0.0 {
        // The measured centre of pressure of a wide plate moves back as its
        // stall comes closer (Li et al. 2022); the lattice alone keeps it in
        // place. A surface with ends stalls later and reaches each stage
        // of that approach later in the ratio of the two stall angles
        // (D23, D29).
        let stall_angle = flow.params.stall_angle.radians();
        let toward_stall = alpha * stall_angle / (stall_angle + strip.span.stalls_later);
        let back =
            (flow.params.pressure_centre_shift * toward_stall * toward_stall).min(MAX_CENTRE_SHIFT) * strip.chord;
        // The vortices along the side edges of a narrow surface add a
        // normal force, `C_N = K_v sin² α` (Polhamus; Torres and Mueller), spread evenly
        // over the area.
        let vortex = normal * (0.5 * flow.density * strip.span.vortex_lift * area * through * through.abs());
        centre_shift = upstream * back;
        edge_vortices = ForceTorque { force: vortex, torque: strip.centre.cross(vortex) };
    }
    // The normal force of separated flow and its first moment, and the
    // forces of separated flow that do not act along the normal.
    let (mut normal_force, mut lever) = (0.0, DVec3::ZERO);
    let (mut turning_force, mut turning_couple) = (DVec3::ZERO, DVec3::ZERO);
    if attached_fraction < 1.0 {
        let share = 1.0 - attached_fraction;
        let plate = 0.5 * flow.density * strip.plate_coefficient;
        let separated = if speed > 0.0 {
            plate * area * speed * speed * through / (LINDENBURG.0 * speed + LINDENBURG.1 * through.abs())
        } else {
            0.0
        };
        // The force acts ahead of mid-chord, on the side the air comes from.
        let upright = 1.0 - alpha / FRAC_PI_2;
        let ahead = upright * SEPARATED_CENTRE * strip.chord;
        let against = if in_plane > NO_FLOW { -u.dot(upstream) / in_plane } else { 0.0 };
        normal_force += share * separated;
        lever += (strip.centre + upstream * (against * ahead)) * (share * separated);
        // A plate that turns about its span axis carries the circulation
        // `½ C_R c² ω`, which gives a force at mid-chord, across the air
        // stream there; this force does no work. `C_R` was fitted to plates
        // in plane flow; a finite span keeps a share of that circulation,
        // as it does for the lattice. The plate drag of the turning alone
        // brakes the turning.
        let circulation =
            0.5 * flow.params.rotational_lift * strip.span.circulation_share * strip.chord.powi(2) * turning;
        turning_force = span_axis.cross(u) * (-share * flow.density * circulation * strip.width);
        turning_couple = span_axis
            * (-share * 2.0 * plate * TURNING_DRAG * strip.chord.powi(4) * strip.width * turning * turning.abs());
    }

    // Skin friction on both sides, along the flow over the paper.
    let friction = if speed > 0.0 {
        let reynolds = speed * strip.chord / flow.viscosity;
        let coefficient = 2.0 * BLASIUS / reynolds.sqrt() + flow.params.extra_friction;
        tangential * (0.5 * flow.density * speed * coefficient * area)
    } else {
        DVec3::ZERO
    };

    AirLoad {
        surface: strip.surface,
        normal,
        centre: strip.centre,
        attached_fraction,
        lattice: ForceTorque { force: lattice_force, torque: lattice_torque },
        centre_shift,
        edge_vortices,
        separated: normal_force,
        separated_lever: lever,
        rotational_lift: turning_force,
        turning_drag: turning_couple,
        friction,
    }
}

impl AirLoad {
    /// The two groups of loads that the guard judges (D11, "The blend"):
    /// attached flow, and all other loads. The terms are summed in the
    /// order the flight has always summed them, so that the groups stay
    /// the same to the last bit; floating-point addition is not
    /// associative. Always inlined: it runs once per strip in every
    /// evaluation, and as a call of its own, which the compiler chose even
    /// with `#[inline]`, the stiff dart's flight took 6 % more instructions
    /// (round RF-B, measured with `perf stat`).
    #[inline(always)]
    pub(crate) fn groups(&self) -> [StripLoad; 2] {
        let (normal, centre, fraction) = (self.normal, self.centre, self.attached_fraction);
        let mut attached = StripLoad::none(self.surface);
        if fraction > 0.0 {
            let (lattice, edge) = (self.lattice, self.edge_vortices);
            let force = (lattice.force + edge.force) * fraction;
            let torque = (lattice.torque - self.centre_shift.cross(lattice.force) + edge.torque) * fraction;
            // The first moment of a force along the normal that acts in the
            // plane of the strip and has this torque.
            let normal_force = force.dot(normal);
            let lever = normal.cross(torque) + normal * (normal.dot(centre) * normal_force);
            attached = StripLoad { surface: self.surface, force, torque, normal_force, lever };
        }
        let (lever, turning_drag) = (self.separated_lever, self.turning_drag);
        // Experiment E4, in tests only: the moment of Andersen and others in
        // place of the model's own (`aero/probe.rs`). Without the switch the
        // three values stay as they are.
        #[cfg(test)]
        let (attached, lever, turning_drag) =
            super::probe::moment().at_mid_chord(centre, attached, self.separated, lever, turning_drag);
        // Friction and rotational lift both act at the middle of the strip.
        let at_centre = self.friction + self.rotational_lift;
        let rest = StripLoad {
            surface: self.surface,
            force: normal * self.separated + self.friction + self.rotational_lift,
            torque: lever.cross(normal) + centre.cross(at_centre) + turning_drag,
            normal_force: self.separated,
            lever,
        };
        [attached, rest]
    }
}

/// The share of attached flow at the angle of attack `alpha`, in radians:
/// `f = ½·[1 − tanh((α − α_s) / δ)]` (Li et al. 2022), written as
/// `1 / (1 + e^(2(α − α_s)/δ))`, which is the same function. The stall
/// angle `α_s` of the surface lies `stalls_later` radians beyond that of a
/// surface without ends.
fn attached_fraction(alpha: f64, stalls_later: f64, params: &AeroParams) -> f64 {
    let stall_angle = params.stall_angle.radians() + stalls_later;
    1.0 / (1.0 + (2.0 * (alpha - stall_angle) / params.stall_width.radians()).exp())
}
