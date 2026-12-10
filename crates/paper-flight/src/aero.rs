//! The force model: on every strip the force of attached flow from the
//! vortex lattice, the force of separated flow from the plate model, a blend
//! of the two by the local angle of attack, and skin friction. See
//! `docs/flight/README.md`, decisions D10 and D11.

use std::f64::consts::{FRAC_PI_2, PI};

use paper_geom::DVec3;

use crate::AeroParams;
use crate::lattice::{DIRECTIONS, Lattice, PaperMotion, Products, Strip, motion, products};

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

/// The air load on one strip in two parts: what the lattice puts on it, and
/// everything else (separated flow, turning, friction).
#[derive(Debug, Clone, Copy)]
pub(crate) struct StripParts {
    pub attached: StripLoad,
    pub rest: StripLoad,
    /// The part of the attached force that the vortices along the side edges
    /// add. The other part comes from the lattice.
    edge_vortices: DVec3,
    /// The part of the other loads that is skin friction.
    friction: DVec3,
    /// The part of the other loads that comes from turning in separated
    /// flow.
    turning: DVec3,
    /// The share of attached flow on the strip, times the weight of the
    /// strip where the parts are weighted: what scales the load of the
    /// lattice on the strip into its attached load.
    pub attached_share: f64,
}

/// How a strip of a bent plane lies and moves (D48). The strip keeps its
/// place; its directions turn with the paper under it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pose {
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

/// The parts of the load on every strip of every lattice that takes part,
/// already weighted: by the weight of the lattice and by the share of the
/// strip in it. `pose` gives how the strip with the given index in the
/// lattice with the given index lies in a bent plane; `None` for the stiff
/// plane.
pub(crate) fn strip_parts<'a>(
    lattices: &'a [Lattice; 6],
    flow: &'a Flow,
    pose: impl Fn(usize, usize) -> Option<Pose> + Copy + 'a,
) -> impl Iterator<Item = StripParts> + 'a {
    let products = products(&motion(flow.air, flow.omega));
    let weights = if flow.density > 0.0 { lattice_weights(flow.air) } else { [0.0; 6] };
    lattices.iter().zip(weights).enumerate().filter(|(_, (_, weight))| *weight > 0.0).flat_map(
        move |(index, (lattice, weight))| {
            lattice.strips.iter().enumerate().map(move |(number, strip)| {
                let parts = strip_load(strip, pose(index, number).as_ref(), flow, &products);
                let weight = weight * strip.share;
                StripParts {
                    attached: parts.attached.scaled(weight),
                    rest: parts.rest.scaled(weight),
                    edge_vortices: parts.edge_vortices * weight,
                    friction: parts.friction * weight,
                    turning: parts.turning * weight,
                    attached_share: parts.attached_share * weight,
                }
            })
        },
    )
}

/// The pose of every strip of the stiff plane: none.
fn stiff(_: usize, _: usize) -> Option<Pose> {
    None
}

impl Pose {
    /// The pose of `strip` on paper that moved as `paper` says, with the
    /// change `change` of the load of its lattice from [`lattice_changes`].
    #[cfg_attr(not(test), expect(dead_code, reason = "the flexible flight (W3) uses it"))]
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
/// loads of its vortices on the bent paper, `bent`, against the stored load
/// of the stiff strip. `bent` holds, for each piece of the band, the loads of
/// [`PieceVortices::bent_loads`](crate::lattice::PieceVortices::bent_loads)
/// at the motion of `flow`.
#[cfg_attr(not(test), expect(dead_code, reason = "the flexible flight (W3) uses it"))]
pub(crate) fn lattice_changes(lattice: &Lattice, flow: &Flow, bent: &[Vec<(DVec3, DVec3)>]) -> Vec<(DVec3, DVec3)> {
    let mut sums = vec![(DVec3::ZERO, DVec3::ZERO); lattice.strips.len()];
    for (piece, loads) in lattice.vortices.iter().zip(bent) {
        for (vortex, (force, torque)) in piece.vortices.iter().zip(loads) {
            let sum = &mut sums[vortex.strip];
            *sum = (sum.0 + *force, sum.1 + *torque);
        }
    }
    let products = products(&motion(flow.air, flow.omega));
    lattice
        .strips
        .iter()
        .zip(sums)
        .map(|(strip, (force, torque))| {
            strip.attached.as_ref().map_or((DVec3::ZERO, DVec3::ZERO), |load| {
                let (stiff_force, stiff_torque) = load.at(&products);
                ((force - stiff_force) * flow.density, (torque - stiff_torque) * flow.density)
            })
        })
        .collect()
}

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
/// Measured 2026-12 on the 264 flights of the corpus test: the guard acts
/// in 4, the 4 in which the energy rises without it. In 20000 random throws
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

fn group_sums(lattices: &[Lattice; 6], flow: &Flow) -> GroupSums {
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

fn energy_guard([attached, rest]: GroupSums, flow: &Flow) -> EnergyGuard {
    EnergyGuard::new(power(attached, flow), power(rest, flow))
}

/// The air force on a group of strips, by what causes it. Body frame,
/// newtons. The five parts add up to the force on the group.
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
    /// The force from turning in separated flow.
    pub turning: DVec3,
}

/// The air force on the strips whose normal `chosen` accepts, in parts.
/// Summed over all strips the parts add up to the force of [`air_load`].
pub(crate) fn force_parts(lattices: &[Lattice; 6], flow: &Flow, chosen: impl Fn(DVec3) -> bool) -> ForceParts {
    let guard = energy_guard(group_sums(lattices, flow), flow);
    let products = products(&motion(flow.air, flow.omega));
    let weights = if flow.density > 0.0 { lattice_weights(flow.air) } else { [0.0; 6] };
    let mut sum = ForceParts::default();
    for (lattice, weight) in lattices.iter().zip(weights).filter(|(_, weight)| *weight > 0.0) {
        for strip in lattice.strips.iter().filter(|strip| chosen(strip.normal)) {
            let parts = strip_load(strip, None, flow, &products);
            let weight = weight * strip.share;
            let (attached, rest) = (weight * guard.attached, weight * guard.rest);
            sum.lattice += (parts.attached.force - parts.edge_vortices) * attached;
            sum.edge_vortices += parts.edge_vortices * attached;
            sum.separated += (parts.rest.force - parts.friction - parts.turning) * rest;
            sum.friction += parts.friction * rest;
            sum.turning += parts.turning * rest;
        }
    }
    sum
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
    let sums = group_sums(lattices, flow);
    let guard = energy_guard(sums, flow);
    let [attached, rest] = sums;
    let load = (attached.0 * guard.attached + rest.0 * guard.rest, attached.1 * guard.attached + rest.1 * guard.rest);
    (load, guard.attached.min(guard.rest))
}

/// Calls `each` with the load on every strip of every lattice that takes
/// part. The sum of the loads is [`air_load`].
pub(crate) fn air_loads(lattices: &[Lattice; 6], flow: &Flow, mut each: impl FnMut(StripLoad)) {
    let guard = energy_guard(group_sums(lattices, flow), flow);
    for StripParts { attached, rest, .. } in strip_parts(lattices, flow, stiff) {
        each(rest.scaled(guard.rest).plus(attached.scaled(guard.attached)));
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

/// The load on one strip, lying as built or, with a `pose`, as in a bent
/// plane (D48).
fn strip_load(strip: &Strip, pose: Option<&Pose>, flow: &Flow, products: &Products) -> StripParts {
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

    // The load of attached flow, and the normal force and its first moment
    // for separated flow.
    let mut attached_load = StripLoad::none(strip.surface);
    let mut edge_vortices = DVec3::ZERO;
    let (mut normal_force, mut lever) = (0.0, DVec3::ZERO);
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
        let force = (lattice_force + vortex) * attached_fraction;
        let torque =
            (lattice_torque - (upstream * back).cross(lattice_force) + strip.centre.cross(vortex)) * attached_fraction;
        // The first moment of a force along the normal that acts in the
        // plane of the strip and has this torque.
        let normal_force = force.dot(normal);
        let lever = normal.cross(torque) + normal * (normal.dot(strip.centre) * normal_force);
        attached_load = StripLoad { surface: strip.surface, force, torque, normal_force, lever };
        edge_vortices = vortex * attached_fraction;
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

    StripParts {
        attached: attached_load,
        rest: StripLoad {
            surface: strip.surface,
            force: normal * normal_force + friction + turning_force,
            torque: lever.cross(normal) + strip.centre.cross(friction + turning_force) + turning_couple,
            normal_force,
            lever,
        },
        edge_vortices,
        friction,
        turning: turning_force,
        attached_share: attached_fraction,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FlightModel;
    use crate::lattice::tests::{air, lattice, rectangle, turned};
    use paper_geom::DMat3;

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
        let guard = |share: f64| energy_guard(group_sums(&lattices, &flow(share)), &flow(share));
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
        let [attached, rest] = group_sums(&lattices, &flow(0.8));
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
                let bent: Vec<Vec<(DVec3, DVec3)>> = lattice
                    .vortices
                    .iter()
                    .map(|piece| {
                        let paper: Vec<PaperMotion> =
                            piece.vortices.iter().map(|v| still(turn(v.control, v.normal))).collect();
                        piece.bent_loads(flow.air, flow.omega, &paper)
                    })
                    .collect();
                let changes = lattice_changes(lattice, flow, &bent);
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
