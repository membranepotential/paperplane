//! The force model: on every strip the force of attached flow from the
//! vortex lattice, the force of separated flow from the plate model, a blend
//! of the two by the local angle of attack, and skin friction. See
//! `docs/flight/README.md`, decisions D10 and D11.
//!
//! This file names the terms of a strip's load ([`AirLoad`]), blends the
//! six lattices and sums the loads of their strips.
//!
//! - [`lattice`]: the vortex lattice of attached flow, solved once per
//!   plane and direction of the air, with its sheets and strips.
//! - [`strip`]: the terms of the load on one strip ([`strip_load`]) and
//!   their two groups ([`AirLoad::groups`]).
//! - [`guard`]: the guard that keeps the air from adding energy to the
//!   motion ([`EnergyGuard`]).
//! - [`plane`]: the whole load of the air on the plane in one state, with
//!   the force of the turning air (D103): [`plane_air_load`] for the stiff
//!   plane, [`PlaneAirLoad::of_strips`] for strip loads summed elsewhere.

pub(crate) mod guard;
pub(crate) mod lattice;
mod plane;
mod strip;

use paper_geom::DVec3;

use crate::AeroParams;
use crate::air::lattice::{DIRECTIONS, KeptVortex, Lattice, PaperMotion, PieceVortices, Strip, motion, products};
use crate::surface::Surface;

pub(crate) use guard::{EnergyGuard, kept, power};
use guard::{GroupSums, energy_guard, group_sums};
pub(crate) use plane::{Kept, PlaneAirLoad, plane_air_load};
use strip::strip_load;

/// Air slower than this, in m/s, has no usable direction.
const NO_FLOW: f64 = 1e-9;

/// A lattice takes part while the air meets the centre of mass from within
/// 60° of the lattice's direction: its weight is
/// `max(0, cos θ − LATTICE_CONE)²`, with `θ` the angle between the two. From
/// any direction at least one of the six lattices lies within 55°, and within
/// 30° of a lattice no other one takes part.
const LATTICE_CONE: f64 = 0.5;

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
pub struct Flow<'a> {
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

/// A force, N, and its torque about the centre of mass, N·m, body frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForceTorque {
    pub force: DVec3,
    pub torque: DVec3,
}

impl ForceTorque {
    pub(crate) const ZERO: ForceTorque = ForceTorque { force: DVec3::ZERO, torque: DVec3::ZERO };
}

/// The air load on one strip, term by term, as [`strip_load`] computes it:
/// before the weight of the strip's lattice and before the guard. The terms
/// are those of the strip model (D10, D11; `docs/flight/model.md`, "The
/// model at a glance"). [`AirLoad::groups`] sums them into the two groups
/// that the guard judges, attached flow and the rest (D11, "The blend");
/// the force of the turning air (D103) belongs to the whole plane, not to a
/// strip.
///
/// Each term holds what gives its force and its torque. A term that acts
/// at the middle of the strip, `centre`, holds its force alone: its torque
/// is `centre × force`. The groups take that torque for friction and
/// rotational lift together, as the flight always has.
#[derive(Debug, Clone, Copy)]
pub struct AirLoad {
    /// The aerodynamic surface the strip lies on.
    pub surface: usize,
    /// The normal of the strip as it lies, turned with the paper in a bent
    /// plane (D48). Unit vector, body frame.
    pub normal: DVec3,
    /// The middle of the strip, body frame, metres.
    pub centre: DVec3,
    /// The share of attached flow, 0 to 1: the blend by the strip's angle
    /// of attack (D11, D29). The attached terms below are before the blend;
    /// the strip carries this share of them.
    pub attached_fraction: f64,
    /// Attached flow: the force of the lattice from the load table, times
    /// the air density, and its torque, with the change by the bending
    /// (D48). Before the blend and before the centre-of-pressure shift.
    pub lattice: ForceTorque,
    /// Attached flow: how far the lattice's force moves back as the stall
    /// comes closer, later on a narrow surface (D11, D23), metres, body
    /// frame. It adds the torque `−centre_shift × lattice.force`. Zero while
    /// the strip has no attached flow.
    pub centre_shift: DVec3,
    /// Attached flow: the lift of the vortices along the side edges of a
    /// narrow surface, `K_v sin² α` (D11, D29), before the blend. Zero while
    /// the strip has no attached flow.
    pub edge_vortices: ForceTorque,
    /// Separated flow: the normal force of the plate model (D11), N, with
    /// the share of separated flow in it. Its force is this times `normal`.
    pub separated: f64,
    /// The first moment of the separated normal force: position times
    /// force, N·m. Its torque is `separated_lever × normal`.
    pub separated_lever: DVec3,
    /// Separated flow: the rotational lift of a plate that turns about its
    /// span axis (D11), N, at the middle of the strip.
    pub rotational_lift: DVec3,
    /// Separated flow: the turning drag that brakes a spin (D11), a couple,
    /// N·m.
    pub turning_drag: DVec3,
    /// Skin friction on both sides (D11), N, at the middle of the strip;
    /// not blended.
    pub friction: DVec3,
}

/// The terms of the air load on one strip of one lattice that takes part.
#[derive(Debug, Clone, Copy)]
pub struct WeightedAirLoad {
    /// The strip: index of its lattice and index in the lattice.
    pub lattice: usize,
    pub strip: usize,
    /// The weight of the lattice times the share of the strip in it.
    pub weight: f64,
    /// The terms of the load, before the `weight`.
    pub load: AirLoad,
}

/// The air load on one strip of one lattice that takes part, in the two
/// groups of [`AirLoad::groups`], times the weight of the strip. The sums
/// of the flight read these alone, so the terms do not travel with them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StripParts {
    /// The strip: index of its lattice and index in the lattice.
    pub lattice: usize,
    pub strip: usize,
    pub attached: StripLoad,
    pub rest: StripLoad,
}

/// How a strip of a bent plane lies and moves (D48). The strip keeps its
/// place; its directions turn with the paper under it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// The normal and the upstream direction of the strip, turned. Unit
    /// vectors, body frame.
    pub normal: DVec3,
    pub upstream: DVec3,
    /// The velocity of the paper at the centre of the strip by the bending,
    /// m/s, body frame.
    pub moving: DVec3,
    /// What the bending changes in the force of the lattice on the strip, N,
    /// and in its torque about the centre of mass, N·m, body frame. Zero
    /// for a strip without vortices.
    pub change: (DVec3, DVec3),
}

/// The terms of the load on every strip of every lattice that takes part,
/// with the weight of each strip: the weight of its lattice times its share
/// in it. `pose` gives how the strip with the given index in the lattice
/// with the given index lies in a bent plane; `None` for the stiff plane.
pub fn strip_air_loads<'a>(
    lattices: &'a [Lattice; 6],
    flow: &'a Flow,
    pose: impl Fn(usize, usize) -> Option<Pose> + Copy + 'a,
) -> impl Iterator<Item = WeightedAirLoad> + 'a {
    let products = products(&motion(flow.air, flow.omega));
    let weights = if flow.density > 0.0 { lattice_weights(flow.air) } else { [0.0; 6] };
    lattices.iter().zip(weights).enumerate().filter(|(_, (_, weight))| *weight > 0.0).flat_map(
        move |(index, (lattice, weight))| {
            lattice.strips.iter().enumerate().map(move |(number, strip)| WeightedAirLoad {
                lattice: index,
                strip: number,
                weight: weight * strip.share,
                load: strip_load(strip, pose(index, number).as_ref(), flow, &products),
            })
        },
    )
}

/// The load on every strip of [`strip_air_loads`] in its two groups,
/// already weighted.
pub(crate) fn strip_parts<'a>(
    lattices: &'a [Lattice; 6],
    flow: &'a Flow,
    pose: impl Fn(usize, usize) -> Option<Pose> + Copy + 'a,
) -> impl Iterator<Item = StripParts> + 'a {
    strip_air_loads(lattices, flow, pose).map(|load| load.parts())
}

impl WeightedAirLoad {
    /// The load in its two groups of [`AirLoad::groups`], times the weight.
    // Inlined: the flight's hot path calls it for every strip (see `AirLoad::groups`).
    #[inline(always)]
    pub(crate) fn parts(&self) -> StripParts {
        let [attached, rest] = self.load.groups();
        StripParts {
            lattice: self.lattice,
            strip: self.strip,
            attached: attached.scaled(self.weight),
            rest: rest.scaled(self.weight),
        }
    }
}

impl StripParts {
    /// The load on the strip as the guard `guard` leaves it.
    pub(crate) fn guarded(&self, guard: EnergyGuard) -> StripLoad {
        self.rest.scaled(guard.rest).plus(self.attached.scaled(guard.attached))
    }
}

/// The pose of every strip of the stiff plane: none.
fn stiff(_: usize, _: usize) -> Option<Pose> {
    None
}

impl Pose {
    /// The pose of `strip` on paper that moved as `paper` says, with the
    /// change `change` of the load of its lattice from [`lattice_changes`].
    pub(crate) fn new(strip: &Strip, paper: &PaperMotion, change: (DVec3, DVec3)) -> Pose {
        Pose {
            normal: paper.rotation * strip.normal,
            upstream: paper.rotation * strip.upstream,
            moving: paper.velocity_at(strip.centre),
            change,
        }
    }
}

/// What bending changes in the force of `lattice` on each of its strips, N,
/// and in its torque about the centre of mass, N·m, body frame (D48): the
/// loads of its vortices on the bent paper against the stored load of the
/// stiff strip. Fills `changes`, one entry per strip. `bent` gives, for each
/// piece of the band in turn, the loads of
/// [`PieceVortices::bent_loads`](crate::air::lattice::PieceVortices::bent_loads)
/// at the motion of `flow`.
pub(crate) fn lattice_changes(
    lattice: &Lattice,
    flow: &Flow,
    mut bent: impl FnMut(&PieceVortices, &mut dyn FnMut(&KeptVortex, DVec3, DVec3)),
    changes: &mut Vec<(DVec3, DVec3)>,
) {
    changes.clear();
    changes.resize(lattice.strips.len(), (DVec3::ZERO, DVec3::ZERO));
    for piece in lattice.vortices.iter() {
        bent(piece, &mut |vortex, force, torque| {
            let sum = &mut changes[vortex.strip];
            *sum = (sum.0 + force, sum.1 + torque);
        });
    }
    let products = products(&motion(flow.air, flow.omega));
    for (strip, (force, torque)) in lattice.strips.iter().zip(changes.iter_mut()) {
        (*force, *torque) = strip.attached.as_ref().map_or((DVec3::ZERO, DVec3::ZERO), |load| {
            let (stiff_force, stiff_torque) = load.at(&products);
            ((*force - stiff_force) * flow.density, (*torque - stiff_torque) * flow.density)
        });
    }
}

/// The air force on a group of strips, by what causes it, as the guard left
/// it. Body frame, newtons. The five parts add up to the force on the
/// group. The turning drag is a couple and has no force.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct ForceParts {
    /// Attached flow: the vortices of the lattice.
    pub lattice: DVec3,
    /// Attached flow: the vortices along the side edges of narrow surfaces.
    pub edge_vortices: DVec3,
    /// The plate force of separated flow.
    pub separated: DVec3,
    /// Skin friction.
    pub friction: DVec3,
    /// The rotational lift of separated flow.
    pub rotational_lift: DVec3,
}

/// The air load on every strip of the stiff plane in one flow, term by
/// term, and the guard on their power: each strip's [`AirLoad`] computed
/// once and read in several ways. The read-outs take their loads from here:
/// the loads per surface for drawing and for the stiffness check
/// ([`SurfaceLoad::per_surface`]), the parts of the force for the polar.
/// The flight itself sums the strips without keeping them
/// ([`air_load_and_kept`]), to the same bits.
pub(crate) struct StripAirLoads {
    loads: Vec<WeightedAirLoad>,
    /// The sums of the attached loads and of the other loads over all
    /// strips.
    sums: GroupSums,
    guard: EnergyGuard,
}

impl StripAirLoads {
    pub(crate) fn new(lattices: &[Lattice; 6], flow: &Flow) -> StripAirLoads {
        let loads: Vec<WeightedAirLoad> = strip_air_loads(lattices, flow, stiff).collect();
        let sums = group_sums(loads.iter().map(WeightedAirLoad::parts));
        StripAirLoads { loads, sums, guard: energy_guard(sums, flow) }
    }

    /// The load on every strip, as the guard left it. The sum of the loads
    /// is [`StripAirLoads::total`].
    pub(crate) fn strips(&self) -> impl Iterator<Item = StripLoad> + '_ {
        self.loads.iter().map(|load| load.parts().guarded(self.guard))
    }

    /// The air load on the plane, force and torque about the centre of
    /// mass, body frame: the one of [`air_load`] for a flow with every term.
    pub(crate) fn total(&self) -> ForceTorque {
        let [attached, rest] = self.sums;
        let guard = self.guard;
        ForceTorque {
            force: attached.0 * guard.attached + rest.0 * guard.rest,
            torque: attached.1 * guard.attached + rest.1 * guard.rest,
        }
    }

    /// The air force on the strips whose normal `chosen` accepts, in parts.
    /// Summed over all strips the parts add up to the force of
    /// [`StripAirLoads::total`].
    ///
    /// The lattice's part is the attached group less the edge vortices, and
    /// the separated part is the other group less friction and rotational
    /// lift: the sums the polar has always made, kept to the last bit.
    pub(crate) fn force_parts(&self, chosen: impl Fn(DVec3) -> bool) -> ForceParts {
        let chosen = self.loads.iter().filter(|strip| chosen(strip.load.normal));
        chosen.fold(ForceParts::default(), |mut sum, &WeightedAirLoad { weight, load: terms, .. }| {
            let [attached_group, rest_group] = terms.groups();
            let (attached, rest) = (weight * self.guard.attached, weight * self.guard.rest);
            let edge_vortices = terms.edge_vortices.force * terms.attached_fraction;
            sum.lattice += (attached_group.force - edge_vortices) * attached;
            sum.edge_vortices += edge_vortices * attached;
            sum.separated += (rest_group.force - terms.friction - terms.rotational_lift) * rest;
            sum.friction += terms.friction * rest;
            sum.rotational_lift += terms.rotational_lift * rest;
            sum
        })
    }
}

/// The air load on the plane: force and torque about the centre of mass, in
/// the body frame.
pub(crate) fn air_load(lattices: &[Lattice; 6], flow: &Flow) -> (DVec3, DVec3) {
    air_load_and_kept(lattices, flow).0
}

/// [`air_load`], and the share of the loads that the guard on the power of
/// the air loads kept: 1 where it did not act, less where it scaled a group
/// of loads down (the smaller factor of the two groups).
pub(crate) fn air_load_and_kept(lattices: &[Lattice; 6], flow: &Flow) -> ((DVec3, DVec3), f64) {
    let sums = group_sums(strip_parts(lattices, flow, stiff));
    let guard = energy_guard(sums, flow);
    let [attached, rest] = sums;
    let load = (attached.0 * guard.attached + rest.0 * guard.rest, attached.1 * guard.attached + rest.1 * guard.rest);
    (load, guard.attached.min(guard.rest))
}

impl SurfaceLoad {
    /// The loads of the strips `strips` summed per surface of `surfaces`,
    /// in their order, with the centre of pressure of each.
    pub(crate) fn per_surface(surfaces: &[Surface], strips: impl IntoIterator<Item = StripLoad>) -> Vec<SurfaceLoad> {
        // Per surface: force, torque, sum of the sizes of the normal forces,
        // and sum of the points where they act, weighted by size.
        let mut sums = vec![(DVec3::ZERO, DVec3::ZERO, 0.0, DVec3::ZERO); surfaces.len()];
        for load in strips {
            let sum = &mut sums[load.surface];
            *sum = (
                sum.0 + load.force,
                sum.1 + load.torque,
                sum.2 + load.normal_force.abs(),
                sum.3 + load.lever * load.normal_force.signum(),
            );
        }
        let loads = sums.into_iter().zip(surfaces);
        loads
            .map(|((force, torque, size, lever), surface)| SurfaceLoad {
                force,
                torque,
                centre_of_pressure: if size > 0.0 { lever / size } else { surface.centre() },
            })
            .collect()
    }
}

impl StripLoad {
    fn none(surface: usize) -> StripLoad {
        StripLoad { surface, force: DVec3::ZERO, torque: DVec3::ZERO, normal_force: 0.0, lever: DVec3::ZERO }
    }

    pub(crate) fn scaled(self, weight: f64) -> StripLoad {
        StripLoad {
            force: self.force * weight,
            torque: self.torque * weight,
            normal_force: self.normal_force * weight,
            lever: self.lever * weight,
            ..self
        }
    }

    pub(crate) fn plus(self, other: StripLoad) -> StripLoad {
        StripLoad {
            force: self.force + other.force,
            torque: self.torque + other.torque,
            normal_force: self.normal_force + other.normal_force,
            lever: self.lever + other.lever,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FlightModel;
    use crate::air::lattice::tests::{air, lattice, rectangle, turned};
    use paper_geom::DMat3;

    fn loads(lattices: &[Lattice; 6], air: DVec3, omega: DVec3, params: &AeroParams) -> (DVec3, DVec3) {
        let flow = Flow { air, omega, density: 1.225, viscosity: 1.46e-5, params };
        StripAirLoads::new(lattices, &flow)
            .strips()
            .fold((DVec3::ZERO, DVec3::ZERO), |sum, load| (sum.0 + load.force, sum.1 + load.torque))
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
    fn the_load_has_no_step_where_the_guard_sets_in() {
        // Two squares of 10 cm that meet along an edge, each raised by 75°,
        // in air of 3.4 m/s from ahead, below and the side. The sheet turns
        // about all three axes at once, ever faster. At 0.8 of the full
        // rate the vortices of the lattice put in 58 mW and all other
        // loads take out 26 mW. The motion was found by a search over
        // random ones; a flat plate does not gain energy in any of them to
        // speak of. Since the vortices along the side edges carry half
        // their force (D28), the same search finds no such motion for a
        // sheet raised by 60° or less.
        let half = |side: f64| turned((-0.05, 0.05), (0.0, side * 0.1), DVec3::ZERO, DVec3::X, -side * 75.0);
        let lattices = lattices(&[half(1.0), half(-1.0)]);
        let params = AeroParams::default();
        let flow = |share: f64| Flow {
            air: DVec3::new(-2.681, 1.36, -1.58),
            omega: DVec3::new(-40.2, 13.58, 79.0) * share,
            density: 1.225,
            viscosity: 1.46e-5,
            params: &params,
        };
        let guard = |share: f64| StripAirLoads::new(&lattices, &flow(share)).guard;
        let steps = 3000;
        let shares: Vec<f64> = (0..=steps).map(|i| 1.5 * i as f64 / steps as f64).collect();
        // The way passes the rate at which the guard sets in and the rate
        // at which it lets go again.
        let active: Vec<f64> = shares.iter().copied().filter(|&share| guard(share).attached < 1.0).collect();
        let (first, last) = (active[0], active[active.len() - 1]);
        let least = active.iter().map(|&share| guard(share).attached).fold(1.0, f64::min);
        println!(
            "the guard acts from {first:.3} to {last:.3} of the rate and keeps {least:.3} of the attached loads at least"
        );
        let [attached, rest] = StripAirLoads::new(&lattices, &flow(0.8)).sums;
        println!(
            "at 0.8 of the rate the attached loads put in {:.1} mW, the others {:.1} mW",
            power(attached, &flow(0.8)) * 1e3,
            power(rest, &flow(0.8)) * 1e3
        );
        assert!(first > 0.2 && last < 1.4 && least < 0.8);
        assert!(shares.iter().all(|&share| guard(share).rest == 1.0));

        // Force in newtons and torque over the chord, as one vector.
        let load = |share: f64| {
            let (force, torque) = air_load(&lattices, &flow(share));
            [force.x, force.y, force.z, torque.x / 0.1, torque.y / 0.1, torque.z / 0.1]
        };
        let size = |load: &[f64; 6]| load.iter().map(|x| x * x).sum::<f64>().sqrt();
        let change = |pair: &[[f64; 6]]| size(&std::array::from_fn(|i| pair[1][i] - pair[0][i]));
        let largest_change = |shares: &[f64]| {
            let loads: Vec<[f64; 6]> = shares.iter().map(|&share| load(share)).collect();
            loads.windows(2).map(change).fold(0.0, f64::max) / loads.iter().map(size).fold(0.0, f64::max)
        };
        // Without a step, the largest change between two neighbours halves
        // with the distance between them. A factor that dropped by the
        // margin at the onset would leave a change of 2 % of the attached
        // load at any distance.
        let coarse: Vec<f64> = shares.iter().copied().step_by(2).collect();
        let (fine, coarse) = (largest_change(&shares), largest_change(&coarse));
        println!(
            "largest change between neighbours, as a share of the largest load: {fine:.1e}, {coarse:.1e} at twice the distance"
        );
        assert!(fine < 0.003 && fine < 0.6 * coarse);
        // The guarded loads together put nothing in anywhere on the way.
        let most = shares
            .iter()
            .map(|&share| power(air_load(&lattices, &flow(share)), &flow(share)))
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(most <= 0.0, "{most}");
    }

    /// The air load on the plane of `model` whose paper under each strip
    /// and each vortex has turned by `turn` of its place and its normal and
    /// stands still, through the path of a bent plane (D48). Not guarded:
    /// the states of these tests are glides.
    fn turned_air_load(model: &FlightModel, flow: &Flow, turn: impl Fn(DVec3, DVec3) -> DMat3) -> (DVec3, DVec3) {
        let still = |rotation: DMat3| PaperMotion { rotation, velocity: DVec3::ZERO, spin: DVec3::ZERO };
        let poses: Vec<Vec<Pose>> = model
            .lattices()
            .iter()
            .map(|lattice| {
                let (mut strengths, mut changes) = (Vec::new(), Vec::new());
                let paper = |v: &KeptVortex| still(turn(v.control, v.normal));
                let bent = |piece: &PieceVortices, each: &mut dyn FnMut(&KeptVortex, DVec3, DVec3)| {
                    piece.bent_loads(flow.air, flow.omega, paper, &mut strengths, each)
                };
                lattice_changes(lattice, flow, bent, &mut changes);
                let strips = lattice.strips.iter().zip(changes);
                strips
                    .map(|(strip, change)| Pose::new(strip, &still(turn(strip.centre, strip.normal)), change))
                    .collect()
            })
            .collect();
        let poses = &poses;
        strip_parts(model.lattices(), flow, move |lattice, strip| Some(poses[lattice][strip])).fold(
            (DVec3::ZERO, DVec3::ZERO),
            |(force, torque), parts| {
                (force + parts.attached.force + parts.rest.force, torque + parts.attached.torque + parts.rest.torque)
            },
        )
    }

    /// The classic dart with both wings raised by `degrees` against the
    /// keel, by its shaping.
    fn dart_raised(degrees: f64) -> FlightModel {
        let mut program = paper_fold::Preset::ClassicDart.program();
        for hinge in &mut program.shape.hinges {
            hinge.angle = paper_geom::Angle::from_degrees(hinge.angle.degrees() - degrees);
        }
        let plane = paper_fold::shape(&paper_fold::fold(&program).unwrap(), &program.shape).unwrap();
        FlightModel::new(&plane).unwrap()
    }

    /// Air of `speed` at the angle of attack `alpha` and from the right at
    /// `beta`, radians, and the flow of the standard atmosphere.
    fn glide_flow(params: &AeroParams, speed: f64, alpha: f64, beta: f64) -> Flow<'_> {
        let (a, b) = (alpha.to_degrees(), beta.to_degrees());
        Flow { air: air(a, b) * speed, omega: DVec3::ZERO, density: 1.225, viscosity: 1.4607e-5, params }
    }

    /// The force across the air and in the plane of symmetry: the lift.
    fn lift(force: DVec3, alpha: f64) -> f64 {
        force.dot(DVec3::new(alpha.sin(), alpha.cos(), 0.0))
    }

    #[test]
    fn paper_turned_by_nothing_carries_the_stored_loads_of_the_lattice() {
        let model = dart_raised(0.0);
        let params = AeroParams::default();
        let flow = Flow { omega: DVec3::new(0.3, -0.8, 1.1), ..glide_flow(&params, 7.0, 0.09, 0.05) };
        let stiff = air_load(model.lattices(), &flow);
        let turned = turned_air_load(&model, &flow, |_, _| DMat3::IDENTITY);
        let scale = stiff.0.length();
        println!("stiff {stiff:?}\nturned by nothing {turned:?}");
        assert!(turned.0.distance(stiff.0) < 1e-12 * scale && turned.1.distance(stiff.1) < 1e-12 * scale);
    }

    /// D48, "Checks": the fixed lattice with the normals of both wings
    /// turned up by 10° lifts within 2 % of the dart reshaped with its
    /// wings 10° higher, at the stiff glide.
    #[test]
    fn turned_normals_lift_as_the_reshaped_wings_do() {
        let params = AeroParams::default();
        let level = dart_raised(0.0);
        let trim = level.handling(&crate::Environment::default(), &params).balance.trim.expect("the dart balances");
        let alpha = trim.angle_of_attack.radians();
        let speed = trim.glide.expect("the dart glides").speed;
        let flow = |beta: f64| glide_flow(&params, speed, alpha, beta);
        // Each wing turns about the body's `x` axis, its tip up; the keel
        // stays. Paper whose normal is within 45° of `y` is wing.
        let raised = |degrees: f64| {
            move |at: DVec3, normal: DVec3| {
                if normal.y.abs() < std::f64::consts::FRAC_1_SQRT_2 || at.z == 0.0 {
                    DMat3::IDENTITY
                } else {
                    DMat3::from_rotation_x(-degrees.to_radians() * at.z.signum())
                }
            }
        };
        // The roll torque per radian of sideslip, N·m.
        let roll = |load: &dyn Fn(f64) -> (DVec3, DVec3)| {
            let beta = 3f64.to_radians();
            (load(beta).1.x - load(-beta).1.x) / (2.0 * beta)
        };
        let base = lift(air_load(level.lattices(), &flow(0.0)).0, alpha);
        println!("glide of the stiff dart: {:.2}° at {speed:.2} m/s", alpha.to_degrees());
        println!("turn | lift reshaped | lift turned | roll per sideslip reshaped | turned (mN·m/rad)");
        let mut at_ten = (0.0, 0.0);
        for degrees in [2.0, 5.0, 10.0, 14.0, 20.0, 30.0] {
            let reshaped = dart_raised(degrees);
            let reshaped_load = |beta: f64| air_load(reshaped.lattices(), &flow(beta));
            let turned_load = |beta: f64| turned_air_load(&level, &flow(beta), raised(degrees));
            let (by_shape, by_turn) =
                (lift(reshaped_load(0.0).0, alpha) / base, lift(turned_load(0.0).0, alpha) / base);
            println!(
                "{degrees:>4}° | {by_shape:.3} | {by_turn:.3} | {:.2} | {:.2}",
                roll(&reshaped_load) * 1e3,
                roll(&turned_load) * 1e3
            );
            if degrees == 10.0 {
                at_ten = (by_shape, by_turn);
            }
        }
        let (by_shape, by_turn) = at_ten;
        assert!(by_shape < 0.97, "raised wings lift less: {by_shape}");
        assert!((by_turn / by_shape - 1.0).abs() < 0.02, "{by_turn} against {by_shape}");
    }

    /// Gap 5 of `docs/architecture/test-quality.md`: the parts of the force
    /// that the polar reads, each pinned by its own formula, not by their
    /// sum. A flat 10 cm × 20 cm plate (aspect ratio 2) meets air of 6 m/s at
    /// 12° from ahead, without turning: only the forward lattice takes part
    /// (within 30° of the nose, weight 1), each strip has share 1, and the
    /// guard keeps everything (a plate in steady air takes energy out).
    /// Then, with `f` the attached share that each strip reports and `S`
    /// its area, `V` the speed and `α` the angle:
    /// - edge vortices: `Σ f · ½ ρ K_v S V² sin² α` along the normal, with
    ///   `K_v = π` at aspect ratio 2 (D11, D29);
    /// - lattice: `f` times the stored lattice force of the strip, times `ρ`;
    /// - separated: `Σ (1 − f) · ½ ρ C_90 S V² sin α / (0.56 + 0.44 sin α)`,
    ///   Lindenburg, with `C_90 = 1.16` at aspect ratio 2;
    /// - friction: `Σ ½ ρ V² cos α · S · (2 · 1.328 / √Re + extra)` against
    ///   the chord, Blasius on both sides;
    /// - rotational lift: zero, the plate does not turn.
    #[test]
    fn each_part_of_the_force_of_a_tilted_plate_has_its_own_value() {
        use std::f64::consts::PI;
        let lattices = lattices(&rectangle(0.1, 0.2));
        let params = AeroParams::default();
        let (speed, alpha, density, viscosity) = (6.0, 12f64.to_radians(), 1.225, 1.46e-5);
        let flow = Flow { air: air(12.0, 0.0) * speed, omega: DVec3::ZERO, density, viscosity, params: &params };
        let loads = StripAirLoads::new(&lattices, &flow);
        assert_eq!((loads.guard.attached, loads.guard.rest), (1.0, 1.0));
        assert!(loads.loads.iter().all(|load| load.lattice == 0 && load.weight == 1.0));
        let strips = &lattices[0].strips;
        let area: f64 = strips.iter().map(|strip| strip.chord * strip.width).sum();
        assert!((area - 0.02).abs() < 1e-12, "the strips cover the plate: {area}");

        let (sin, cos) = alpha.sin_cos();
        let q = 0.5 * density * speed * speed;
        let (mut edge, mut lattice, mut separated, mut friction) = (0.0, DVec3::ZERO, 0.0, 0.0);
        let products = products(&motion(flow.air, flow.omega));
        for (load, strip) in loads.loads.iter().zip(strips) {
            let (f, s) = (load.load.attached_fraction, strip.chord * strip.width);
            edge += f * q * PI * s * sin * sin;
            lattice += strip.attached.as_ref().unwrap().at(&products).0 * density * f;
            separated += (1.0 - f) * q * 1.16 * s * sin / (0.56 + 0.44 * sin);
            let reynolds = speed * strip.chord / viscosity;
            friction += q * cos * s * (2.0 * 1.328 / reynolds.sqrt() + params.extra_friction);
        }
        let f = loads.loads[0].load.attached_fraction;
        println!("attached share {f:.4}; edge {edge:.5} N, separated {separated:.5} N, friction {friction:.6} N");
        // The test means something only while both kinds of flow carry.
        assert!(f > 0.05 && f < 0.999, "{f}");

        let parts = loads.force_parts(|_| true);
        println!("{parts:?}");
        let close = |got: DVec3, want: DVec3| got.distance(want) <= 1e-9 * want.length().max(1e-6);
        // Air from below pushes the plate up; friction drags it back.
        assert!(close(parts.edge_vortices, DVec3::Y * edge), "edge vortices {} against {edge}", parts.edge_vortices);
        assert!(close(parts.lattice, lattice), "lattice {} against {lattice}", parts.lattice);
        assert!(close(parts.separated, DVec3::Y * separated), "separated {} against {separated}", parts.separated);
        assert!(close(parts.friction, -DVec3::X * friction), "friction {} against {friction}", parts.friction);
        assert_eq!(parts.rotational_lift, DVec3::ZERO);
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
