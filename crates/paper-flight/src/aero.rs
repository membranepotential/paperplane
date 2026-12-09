//! The force model: on every strip the force of attached flow from the
//! vortex lattice, the force of separated flow from the plate model, a blend
//! of the two by the local angle of attack, and skin friction. See
//! `docs/flight/README.md`, decisions D10 and D11.

use std::f64::consts::{FRAC_PI_2, PI};

use paper_geom::DVec3;

use crate::AeroParams;
use crate::lattice::{DIRECTIONS, Lattice, Products, Strip, motion, products};

/// Air slower than this, in m/s, has no usable direction.
const NO_FLOW: f64 = 1e-9;

/// A lattice takes part while the air meets the centre of mass from within
/// 60° of the lattice's direction: its weight is
/// `max(0, cos θ − LATTICE_CONE)²`, with `θ` the angle between the two. From
/// any direction at least one of the six lattices lies within 55°, and within
/// 30° of a lattice no other one takes part.
const LATTICE_CONE: f64 = 0.5;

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

/// The air load on one aerodynamic surface, for drawing force arrows and for
/// summing up the total.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceLoad {
    /// Body frame, newtons.
    pub force: DVec3,
    /// About the centre of mass, body frame, N·m.
    pub torque: DVec3,
    /// Body frame. The mean position at which the normal forces of the
    /// strips act, weighted by their size. It moves along the chord with the
    /// angle of attack (decision D11). The surface's centre while no normal
    /// force acts.
    pub centre_of_pressure: DVec3,
}

/// The air as the plane meets it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Flow<'a> {
    /// Air velocity relative to the centre of mass, body frame.
    pub air: DVec3,
    /// Angular velocity of the body, body frame.
    pub omega: DVec3,
    pub density: f64,
    pub viscosity: f64,
    pub params: &'a AeroParams,
}

/// The air load on one strip.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StripLoad {
    pub surface: usize,
    pub force: DVec3,
    /// About the centre of mass.
    pub torque: DVec3,
    /// The part of the force along the normal of the strip.
    pub normal_force: f64,
    /// Sum of position times normal force. Divided by `normal_force` it is
    /// the point where the normal force acts.
    pub lever: DVec3,
}

/// How much each lattice counts for air with the given velocity relative to
/// the centre of mass. The weights sum to one and change smoothly with the
/// direction.
pub(crate) fn lattice_weights(air: DVec3) -> [f64; 6] {
    let speed = air.length();
    if speed < NO_FLOW {
        return [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    }
    // The air moves along `air`, so it comes from the opposite direction.
    let from = -air / speed;
    let raw = DIRECTIONS.map(|direction| (from.dot(direction) - LATTICE_CONE).max(0.0).powi(2));
    let sum: f64 = raw.iter().sum();
    raw.map(|w| w / sum)
}

/// Calls `each` with the load on every strip of every lattice that takes
/// part. The loads are already weighted; their sum is the air load on the
/// plane.
pub(crate) fn air_loads(lattices: &[Lattice; 6], flow: &Flow, mut each: impl FnMut(StripLoad)) {
    if flow.density <= 0.0 {
        return;
    }
    let products = products(&motion(flow.air, flow.omega));
    for (lattice, weight) in lattices.iter().zip(lattice_weights(flow.air)) {
        if weight > 0.0 {
            for strip in &lattice.strips {
                each(strip_load(strip, flow, &products).scaled(weight));
            }
        }
    }
}

impl StripLoad {
    fn scaled(self, weight: f64) -> StripLoad {
        StripLoad {
            force: self.force * weight,
            torque: self.torque * weight,
            normal_force: self.normal_force * weight,
            lever: self.lever * weight,
            ..self
        }
    }
}

fn strip_load(strip: &Strip, flow: &Flow, products: &Products) -> StripLoad {
    let u = flow.air - flow.omega.cross(strip.centre);
    let through = u.dot(strip.normal);
    let tangential = u - strip.normal * through;
    let in_plane = tangential.length();
    let speed = (through * through + in_plane * in_plane).sqrt();
    let flowing = speed >= NO_FLOW;
    let alpha = if flowing { through.abs().atan2(in_plane) } else { FRAC_PI_2 };
    let area = strip.chord * strip.width;

    // The normal force of attached flow and its first moment.
    let (attached, mut attached_lever) = strip.attached.as_ref().map_or((0.0, DVec3::ZERO), |load| {
        let (force, lever) = load.at(products);
        (force * flow.density, lever * flow.density)
    });
    // The lattice holds for a strip only while three angles are small (see
    // the doc, D11): the angle of attack at mid-chord, the angle at which the
    // air meets the edge that turns against it, and the angle at which a
    // plate in plane flow would carry the load that the lattice puts on the
    // strip, `C_N = 2π sin α`. The second one is larger on a plane that
    // turns fast, the third one where other surfaces close by load the
    // strip. In a steady glide the first one decides. The second is never
    // smaller than the first, so the larger sine of the last two decides.
    let span_axis = strip.normal.cross(strip.upstream);
    let turning = flow.omega.dot(span_axis);
    let attached_fraction = if strip.attached.is_none() || !flowing {
        0.0
    } else {
        let at_edge = through.abs() + 0.5 * strip.chord * turning.abs();
        let edge_sine = at_edge / (at_edge * at_edge + in_plane * in_plane).sqrt();
        let load_sine = attached.abs() / (PI * flow.density * speed * speed * area);
        attached_fraction(edge_sine.max(load_sine).min(1.0).asin(), flow.params)
    };

    // Normal force and its first moment, for attached and for separated flow.
    let (mut normal_force, mut lever) = (0.0, DVec3::ZERO);
    if attached_fraction > 0.0 {
        // The measured centre of pressure moves back as the stall comes
        // closer (Li et al. 2022); the lattice alone keeps it in place.
        let back = (flow.params.pressure_centre_shift * alpha * alpha).min(MAX_CENTRE_SHIFT) * strip.chord;
        attached_lever -= strip.upstream * (back * attached);
        normal_force += attached_fraction * attached;
        lever += attached_lever * attached_fraction;
    }
    // Forces of separated flow that do not act along the normal.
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
        let against = if in_plane > NO_FLOW { -u.dot(strip.upstream) / in_plane } else { 0.0 };
        normal_force += share * separated;
        lever += (strip.centre + strip.upstream * (against * ahead)) * (share * separated);
        // A plate that turns about its span axis carries the circulation
        // `½ C_R c² ω`, which gives a force at mid-chord, across the air
        // stream there; this force does no work. `C_R` was fitted to plates
        // in plane flow; a finite span keeps the share `span_factor` of that
        // circulation, as it does for the lattice. The plate drag of the
        // turning alone brakes the turning.
        let circulation = 0.5 * flow.params.rotational_lift * strip.span_factor * strip.chord.powi(2) * turning;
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

    StripLoad {
        surface: strip.surface,
        force: strip.normal * normal_force + friction + turning_force,
        torque: lever.cross(strip.normal) + strip.centre.cross(friction + turning_force) + turning_couple,
        normal_force,
        lever,
    }
}

/// The share of attached flow at the angle of attack `alpha`, in radians:
/// `f = ½·[1 − tanh((α − α_s) / δ)]` (Li et al. 2022), written as
/// `1 / (1 + e^(2(α − α_s)/δ))`, which is the same function.
fn attached_fraction(alpha: f64, params: &AeroParams) -> f64 {
    1.0 / (1.0 + (2.0 * (alpha - params.stall_angle.radians()) / params.stall_width.radians()).exp())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lattice::tests::{air, lattice, rectangle};

    fn loads(lattices: &[Lattice; 6], air: DVec3, omega: DVec3, params: &AeroParams) -> (DVec3, DVec3) {
        let flow = Flow { air, omega, density: 1.225, viscosity: 1.46e-5, params };
        let mut sum = (DVec3::ZERO, DVec3::ZERO);
        air_loads(lattices, &flow, |load| sum = (sum.0 + load.force, sum.1 + load.torque));
        sum
    }

    fn lattices(panels: &[paper_fold::Panel]) -> [Lattice; 6] {
        DIRECTIONS.map(|from| lattice(panels, from))
    }

    #[test]
    fn the_weights_of_the_lattices_sum_to_one_for_every_direction() {
        for i in 0..200 {
            let (a, b) = (i as f64 * 0.37, i as f64 * 0.11);
            let air = DVec3::new(a.cos() * b.cos(), a.sin() * b.cos(), b.sin()) * 3.0;
            let weights = lattice_weights(air);
            assert!((weights.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            assert!(weights.iter().all(|w| (0.0..=1.0).contains(w)));
        }
        // Air from within 30° of the nose uses the forward lattice alone.
        assert_eq!(lattice_weights(air(25.0, 10.0) * 7.0), [1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_plate_across_the_flow_feels_its_plate_coefficient() {
        // Aspect ratio 2: 1.11 + 0.02·(2 + 1/2) = 1.16.
        let lattices = lattices(&rectangle(0.1, 0.2));
        let (force, torque) = loads(&lattices, DVec3::Y * 5.0, DVec3::ZERO, &AeroParams::default());
        let expected = 0.5 * 1.225 * 25.0 * 0.02 * 1.16;
        println!("force {force}, expected {expected}");
        assert!((force.y / expected - 1.0).abs() < 1e-6 && force.x.abs() < 1e-12 && force.z.abs() < 1e-12);
        assert!(torque.length() < 1e-9);
    }

    #[test]
    fn the_force_changes_smoothly_through_every_direction() {
        let lattices = lattices(&rectangle(0.1, 0.2));
        let params = AeroParams::default();
        let at = |angle: f64| {
            let air = DVec3::new(-angle.cos(), angle.sin(), 0.3 * (2.0 * angle).sin()).normalize() * 6.0;
            loads(&lattices, air, DVec3::new(0.2, -0.1, 0.5), &params).0
        };
        let step = 1e-3;
        let largest = (0..6283).map(|i| (at(i as f64 * step) - at((i + 1) as f64 * step)).length()).fold(0.0, f64::max);
        let scale = 0.5 * 1.225 * 36.0 * 0.02;
        println!("largest change over {step} rad: {:.4} of the dynamic pressure force", largest / scale);
        assert!(largest < 0.02 * scale);
    }

    #[test]
    fn a_plate_that_turns_across_the_flow_keeps_the_rotational_lift_of_its_span() {
        // Chord 0.1 m, span 0.2 m, held across air of 5 m/s and turning about
        // its span axis at 3 rad/s. The flow is separated. A plate without
        // ends would carry `Γ = ½ C_R c² ω`; aspect ratio 2 keeps the share
        // `2 / (2 + √8)` of it. The force `ρ Γ u` per span lies in the plate.
        let lattices = lattices(&rectangle(0.1, 0.2));
        let params = AeroParams::default();
        let (force, _) = loads(&lattices, DVec3::Y * 5.0, DVec3::Z * 3.0, &params);
        let share = 2.0 / (2.0 + 8f64.sqrt());
        let expected = 1.225 * 0.5 * params.rotational_lift * share * 0.1f64.powi(2) * 3.0 * 5.0 * 0.2;
        println!("force {force}, expected in the plate {expected}");
        assert!((force.x.abs() / expected - 1.0).abs() < 1e-6 && force.z.abs() < 1e-12);
    }

    #[test]
    fn a_spinning_plate_in_still_air_is_braked() {
        let lattices = lattices(&rectangle(0.1, 0.2));
        let omega = DVec3::new(0.0, 0.0, 20.0);
        let (force, torque) = loads(&lattices, DVec3::ZERO, omega, &AeroParams::default());
        // ∫ ½ ρ C |ω x| ω x · x dx over the chord, per span, against the spin.
        let expected = 0.5 * 1.225 * 1.16 * 400.0 * 0.1f64.powi(4) / 32.0 * 0.2;
        println!("torque {torque}, expected {expected}; force {force}");
        assert!((-torque.z / expected - 1.0).abs() < 1e-6);
        assert!(force.length() < 1e-12);
    }
}
