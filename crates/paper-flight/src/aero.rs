//! The force model: normal force with a moving centre of pressure, and skin
//! friction, summed over strips and stations. See `docs/flight/README.md`,
//! decisions D10 and D11.

use std::f64::consts::{FRAC_PI_2, PI};

use paper_geom::{DVec2, DVec3};

use crate::surface::Surface;
use crate::{AeroParams, Environment};

/// In-plane flow slower than this fraction of the air speed has no usable
/// direction: the strips then run along the first axis of the surface. The
/// value is far above rounding error and far below any flow that matters.
const NO_FLOW_DIRECTION: f64 = 1e-9;

/// The air load on one aerodynamic surface, for drawing force arrows and for
/// summing up the total.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceLoad {
    /// Body frame, newtons.
    pub force: DVec3,
    /// About the centre of mass, body frame, N·m.
    pub torque: DVec3,
    /// Body frame. The mean position of the stations, weighted by the size of
    /// their normal force. It moves along the chord with the angle of attack
    /// (decision D11). The surface's centre while no normal force acts.
    pub centre_of_pressure: DVec3,
}

/// One station on a chord: where it sits and which share of the chord's load
/// it carries, for a uniform load and for the load of attached flow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Station {
    /// Position along the chord: 0 at the leading edge, 1 at the trailing edge.
    xi: f64,
    /// Integral of the uniform load `w = 1` over the part of the chord the
    /// station stands for. All of them sum to 1.
    uniform: f64,
    /// Integral of `w_att` over the same part. All of them sum to 1.
    attached: f64,
}

/// `count` stations at `ξ = (1 − cos φ) / 2`, evenly spaced in `φ`.
///
/// Station `k` stands for the interval `φ_k ± h/2` with `h = π / count`. With
/// `ξ = (1 − cos φ) / 2` the load of attached flow becomes
/// `w_att dξ = (1 + cos φ) / π dφ`, which has no peak, so both integrals are
/// exact: `∫ dξ = sin φ_k · sin(h/2)` and `∫ w_att dξ = (h + 2 cos φ_k · sin(h/2)) / π`.
pub(crate) fn chord_stations(count: usize) -> Vec<Station> {
    let h = PI / count as f64;
    (0..count)
        .map(|k| {
            let phi = (k as f64 + 0.5) * h;
            Station {
                xi: (1.0 - phi.cos()) / 2.0,
                uniform: phi.sin() * (h / 2.0).sin(),
                attached: (h + 2.0 * phi.cos() * (h / 2.0).sin()) / PI,
            }
        })
        .collect()
}

/// The air load on one surface.
///
/// `air` is the air velocity relative to the centre of mass, `omega` the
/// angular velocity, both in the body frame.
pub(crate) fn surface_load(
    surface: &Surface,
    stations: &[Station],
    air: DVec3,
    omega: DVec3,
    environment: &Environment,
    params: &AeroParams,
) -> SurfaceLoad {
    let normal = surface.normal();
    let lift_slope = lift_slope(surface.aspect_ratio());
    let half_rho = 0.5 * environment.air_density;
    // Air velocity relative to a point of the plane, body frame.
    let air_at = |r: DVec3| air - omega.cross(r);

    // The flow direction comes from the air at the surface's centre. Without
    // in-plane flow, as for a plate falling flat, any direction will do; the
    // first surface axis keeps the strips of a level wing along its chord.
    let at_centre = air_at(surface.centre());
    let flow = surface.in_plane(at_centre);
    let flow = if flow.length() > NO_FLOW_DIRECTION * at_centre.length() { flow.normalize() } else { DVec2::X };

    let (width, lines) = surface.strips(flow, params.strips);
    let mut force = DVec3::ZERO;
    let mut torque = DVec3::ZERO;
    let (mut pressure_weight, mut pressure_moment) = (0.0, DVec3::ZERO);
    for line in lines {
        for (leading, trailing) in surface.chords(&line) {
            let chord = trailing - leading;
            let area = chord * width;
            for station in stations {
                let r = surface.point(line.at(leading + station.xi * chord));
                let u = air_at(r);
                let speed = u.length();
                if speed == 0.0 {
                    continue;
                }
                let u_n = u.dot(normal);
                let u_t = u - normal * u_n;
                let alpha = u_n.abs().atan2(u_t.length());
                let attached = attached_fraction(alpha, params);
                let lambda = attached_load_share(alpha, attached);
                let weight = station.uniform + lambda * (station.attached - station.uniform);
                let c_n = normal_coefficient(alpha, attached, lift_slope, params.c90);
                let normal_force = half_rho * speed * speed * c_n * weight * area;
                // Friction acts along the in-plane air velocity. It is scaled
                // with |u|·u_t, not with |u|²·u_t/|u_t| as written in D10
                // ("Force at one station"). Both agree in a glide, but only
                // this one goes to zero as the in-plane flow vanishes. The
                // other keeps its full size in a direction that rounding
                // picks, which pushes a plate falling flat sideways.
                let reynolds = speed * chord / environment.kinematic_viscosity;
                let c_f = laminar_friction(reynolds) + params.extra_friction;
                let friction = u_t * (half_rho * speed * c_f * station.uniform * area);
                let station_force = normal * (normal_force * u_n.signum()) + friction;
                force += station_force;
                torque += r.cross(station_force);
                pressure_weight += normal_force;
                pressure_moment += r * normal_force;
            }
        }
    }
    let centre_of_pressure = if pressure_weight > 0.0 { pressure_moment / pressure_weight } else { surface.centre() };
    SurfaceLoad { force, torque, centre_of_pressure }
}

/// `f(α)`: 1 for attached flow, 0 for separated flow (D11).
fn attached_fraction(alpha: f64, params: &AeroParams) -> f64 {
    0.5 * (1.0 - ((alpha - params.stall_angle.radians()) / params.stall_width.radians()).tanh())
}

/// `C_N(α)` (D11).
fn normal_coefficient(alpha: f64, attached: f64, lift_slope: f64, c90: f64) -> f64 {
    (attached * lift_slope + (1.0 - attached) * c90) * alpha.sin()
}

/// `ℓ(α)`: the centre of pressure measured by Li et al. (2022), as distance
/// ahead of mid-chord in chords. `α` in radians. The numbers are their fit,
/// see `docs/research/02-aerodynamics.md`.
fn measured_centre_of_pressure(alpha: f64, attached: f64) -> f64 {
    attached * (0.3 - 3.5 * alpha * alpha) + (1.0 - attached) * 0.2 * (1.0 - alpha / FRAC_PI_2)
}

/// `λ(α)`: how much of the load follows the attached-flow shape. The centre of
/// pressure then sits `0.25·λ` ahead of mid-chord, matching `ℓ(α)` up to 0.25.
fn attached_load_share(alpha: f64, attached: f64) -> f64 {
    (4.0 * measured_centre_of_pressure(alpha, attached)).clamp(0.0, 1.0)
}

/// Helmbold's lift slope for a wing of the given aspect ratio (D11,
/// unverified).
pub(crate) fn lift_slope(aspect_ratio: f64) -> f64 {
    2.0 * PI * aspect_ratio / (2.0 + (aspect_ratio * aspect_ratio + 4.0).sqrt())
}

/// Laminar skin friction of a flat plate, both sides (D11, unverified).
fn laminar_friction(reynolds: f64) -> f64 {
    2.0 * 1.328 / reynolds.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn centre(stations: &[Station], weight: impl Fn(&Station) -> f64) -> f64 {
        stations.iter().map(|s| s.xi * weight(s)).sum::<f64>() / stations.iter().map(&weight).sum::<f64>()
    }

    #[test]
    fn stations_integrate_both_loads_exactly() {
        for count in [1, 4, 8, 32] {
            let stations = chord_stations(count);
            assert!((stations.iter().map(|s| s.uniform).sum::<f64>() - 1.0).abs() < 1e-12);
            assert!((stations.iter().map(|s| s.attached).sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn the_load_centre_moves_from_mid_chord_to_the_quarter_chord() {
        let stations = chord_stations(8);
        assert!((centre(&stations, |s| s.uniform) - 0.5).abs() < 1e-12);
        // Exactly 0.25 needs infinitely many stations; 8 give 0.2516.
        assert!((centre(&stations, |s| s.attached) - 0.25).abs() < 0.002);
    }

    #[test]
    fn attached_flow_has_the_centre_of_pressure_near_the_quarter_chord() {
        let params = AeroParams::default();
        let share = |degrees: f64| {
            let alpha = degrees.to_radians();
            attached_load_share(alpha, attached_fraction(alpha, &params))
        };
        assert_eq!(share(3.0), 1.0);
        assert!(share(30.0) < share(10.0));
        assert!(share(90.0) < 1e-9);
    }

    #[test]
    fn a_plate_across_the_flow_has_the_coefficient_c90() {
        let params = AeroParams::default();
        let alpha = FRAC_PI_2;
        let c_n = normal_coefficient(alpha, attached_fraction(alpha, &params), lift_slope(3.0), params.c90);
        assert!((c_n - params.c90).abs() < 1e-9);
    }

    /// The surface load of the plain 5 cm plate, centred on the origin, in air
    /// coming from the front at `degrees` angle of attack.
    fn plate_load(degrees: f64) -> SurfaceLoad {
        let plane = paper_fold::fixtures::weighted_plate(0);
        let surfaces = crate::surface::build_surfaces(plane.panels(), 1e-4, DVec3::ZERO);
        let alpha = degrees.to_radians();
        let air = DVec3::new(-alpha.cos(), alpha.sin(), 0.0) * 5.0;
        let params = AeroParams::default();
        surface_load(&surfaces[0], &chord_stations(params.stations), air, DVec3::ZERO, &Environment::default(), &params)
    }

    #[test]
    fn the_centre_of_pressure_moves_back_as_the_angle_of_attack_grows() {
        let chord = 0.05;
        let ahead_of_mid_chord = |degrees: f64| plate_load(degrees).centre_of_pressure.x / chord;
        // 8 stations put the attached-flow centre at 0.2516 of the chord.
        assert!((ahead_of_mid_chord(4.0) - 0.2484).abs() < 1e-3);
        assert!(ahead_of_mid_chord(20.0) < ahead_of_mid_chord(10.0));
        assert!(ahead_of_mid_chord(90.0).abs() < 1e-3);
    }

    #[test]
    fn a_plate_at_an_angle_lifts_and_pitches_up() {
        let load = plate_load(5.0);
        assert!(load.force.y > 0.0 && load.force.x < 0.0);
        assert!(load.torque.z > 0.0, "the centre of pressure lies ahead of the centre of the plate");
        assert!(load.force.z.abs() < 1e-12 && load.torque.x.abs() < 1e-12 && load.torque.y.abs() < 1e-12);
    }

    #[test]
    fn a_long_wing_approaches_the_lift_slope_of_thin_airfoil_theory() {
        assert!((lift_slope(1e6) - 2.0 * PI).abs() < 1e-4);
        assert!(lift_slope(1.0) < lift_slope(3.0));
    }
}
