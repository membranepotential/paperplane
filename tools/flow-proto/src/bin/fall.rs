//! A plate in free flight, coupled to the unsteady lattice: the weighted
//! plate of paper-fold (5 cm chord, 15 cm span, its leading edge folded over
//! `folds` times), thrown as in crates/paper-flight/tests/validation.rs
//! (3 m/s, level, nose 10° up). Prints the flight mode by the rules of that
//! test, for the prototype and for the present model.
//!
//! Usage: fall <folds> <te|sides|all> [seconds=6] [nc=6] [core=0.25] [out.csv] [fence=0] [clearance=0, in chords]

use flow_proto::linalg::solve6;
use flow_proto::meshes::{Shedding, rectangle_with_fence};
use flow_proto::uvlm::{Mesh, Motion, Params, Solver};
use glam::{DMat3, DQuat, DVec3};
use paper_flight::{AeroParams, Environment, FlightModel, Hall, ThrowParams, simulate};
use paper_fold::fixtures::weighted_plate;
use paper_geom::Angle;
use std::f64::consts::PI;
use std::io::Write;

/// Pitch turns, largest pitch rate and descent angle over the samples
/// `(time, position, pitch rate)` after `from` seconds.
fn classify(samples: &[(f64, DVec3, f64)], from: f64) -> String {
    let late: Vec<&(f64, DVec3, f64)> = samples.iter().filter(|s| s.0 >= from).collect();
    if late.len() < 2 {
        return "too short".to_string();
    }
    let mut turns = 0.0;
    for w in late.windows(2) {
        turns += w[1].2 * (w[1].0 - w[0].0);
    }
    let turns = turns.abs() / (2.0 * PI);
    let swing = late.iter().map(|s| s.2.abs()).fold(0.0, f64::max);
    let (first, last) = (late[0].1, late[late.len() - 1].1);
    let run = ((last.x - first.x).powi(2) + (last.z - first.z).powi(2)).sqrt();
    let descent = (first.y - last.y).atan2(run).to_degrees();
    let span = late[late.len() - 1].0 - late[0].0;
    let mode = if turns > 3.0 * span / 10.0 {
        "tumbling"
    } else if swing > 5.0 {
        "unsteady"
    } else if descent < 30.0 {
        "gliding"
    } else if descent > 60.0 {
        "diving"
    } else {
        "sinking"
    };
    format!("{mode}: {turns:.1} pitch turns in {span:.1} s, pitch rate up to {swing:.1} rad/s, descent {descent:.1}°")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let folds: u32 = args[1].parse().unwrap();
    let shed = match args[2].as_str() {
        "te" => Shedding::Trailing,
        "sides" => Shedding::TrailingAndSides,
        _ => Shedding::All,
    };
    let seconds: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(6.0);
    let nc: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(6);
    let core: f64 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(0.25);

    let plane = weighted_plate(folds);
    let model = FlightModel::new(&plane).unwrap();
    let (mass, com, inertia) = (model.mass(), model.center_of_mass(), model.inertia());
    let env = Environment {
        hall: Hall { length: 10_000.0, width: 10_000.0, height: 1_000.0, throw_line: 100.0 },
        ..Environment::default()
    };
    let (chord, span) = (0.05, 0.15);
    eprintln!("plate with {folds} folds: mass {:.2} g, centre of mass {:.3} chords ahead of mid-chord", mass * 1e3, com.x / chord);

    // The present model.
    let throw = ThrowParams {
        speed: 3.0,
        pitch_offset: Angle::from_degrees(10.0),
        release_height: 500.0,
        ..ThrowParams::default()
    };
    let flight = simulate(model, throw, env, AeroParams::default(), seconds).unwrap();
    let present: Vec<(f64, DVec3, f64)> = flight
        .samples
        .iter()
        .enumerate()
        .map(|(k, s)| (k as f64 * flight.sample_interval, DVec3::from_array(s.position.to_array()), s.angular_velocity.z))
        .collect();
    println!("present model:   {}", classify(&present, seconds / 2.0));

    // The lattice, with the body origin at the centre of mass.
    let fence: f64 = args.get(7).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let clear: f64 = args.get(8).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let mut grid = rectangle_with_fence(chord, span, nc, 2 * nc, shed, fence);
    for n in &mut grid.nodes {
        n.x -= com.x;
    }
    let mesh = Mesh::from_grids(&[grid]);
    let h = chord / nc as f64;
    let dt = h / 3.0; // one panel of travel per step at the release speed
    let rows = 8 * nc;
    let params = Params { rho: env.air_density, dt, core: core * h, rows_max: rows, rows_free: rows, release: 0.0, threads: 6, no_crossing: true, clearance: if clear > 0.0 { clear * chord } else { 0.25 * core * h } };
    let mut solver = Solver::new(mesh, params);
    let inertia = DMat3::from_cols_array(&inertia.to_cols_array());
    let a = 10f64.to_radians();
    let mut quat = DQuat::from_rotation_z(a);
    let mut pos = DVec3::new(0.0, 500.0, 0.0);
    let mut v = quat.inverse() * DVec3::new(3.0, 0.0, 0.0); // body frame
    let mut w = DVec3::ZERO;
    let mut prev = [v.x, v.y, v.z, w.x, w.y, w.z];
    let gravity = DVec3::new(0.0, -env.gravity, 0.0);
    let mut samples = Vec::new();
    let mut csv = args.get(6).map(|p| std::fs::File::create(p).unwrap());
    if let Some(f) = csv.as_mut() {
        writeln!(f, "t,x,y,pitch_rate,speed,fn").unwrap();
    }
    let steps = (seconds / dt).round() as usize;
    let start = std::time::Instant::now();
    for k in 0..steps {
        let mo = Motion { pos, quat, vel: quat * v, omega: quat * w };
        let l = solver.step(&mo);
        let (f_b, t_b) = (quat.inverse() * l.force, quat.inverse() * l.moment);
        if !f_b.is_finite() || f_b.length() > 1e3 * mass * env.gravity {
            println!("lattice ({}): the force left the range of numbers after {:.3} s", shed.name(), k as f64 * dt);
            break;
        }
        // The load contains the reaction to the acceleration of the last
        // step, -added · ΔW/dt. Take it out and put the added mass on the
        // left-hand side, so that the step is stable for a body lighter
        // than the air it moves.
        let now = [v.x, v.y, v.z, w.x, w.y, w.z];
        let mut load = [f_b.x, f_b.y, f_b.z, t_b.x, t_b.y, t_b.z];
        let mut lhs = l.added;
        for r in 0..6 {
            for c in 0..6 {
                load[r] += l.added[r][c] * (now[c] - prev[c]) / dt;
            }
        }
        let g_b = quat.inverse() * gravity;
        let lin = DVec3::new(load[0], load[1], load[2]) + g_b * mass - w.cross(v * mass);
        let ang = DVec3::new(load[3], load[4], load[5]) - w.cross(inertia * w);
        for r in 0..3 {
            lhs[r][r] += mass;
            for c in 0..3 {
                lhs[3 + r][3 + c] += inertia.col(c)[r];
            }
        }
        let acc = solve6(lhs, [lin.x, lin.y, lin.z, ang.x, ang.y, ang.z]);
        prev = now;
        v += DVec3::new(acc[0], acc[1], acc[2]) * dt;
        w += DVec3::new(acc[3], acc[4], acc[5]) * dt;
        pos += quat * v * dt;
        quat = (quat * DQuat::from_scaled_axis(w * dt)).normalize();
        let t = (k + 1) as f64 * dt;
        samples.push((t, pos, w.z));
        if let Some(f) = csv.as_mut() {
            writeln!(f, "{t:.4},{:.4},{:.4},{:.3},{:.3},{:.5}", pos.x, pos.y - 500.0, w.z, v.length(), f_b.y).unwrap();
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!("lattice ({}): {}", shed.name(), classify(&samples, seconds / 2.0));
    println!(
        "lattice cost: {:.1} s of computing for {:.2} s of flight ({} steps, {} wake rings at the end)",
        elapsed,
        samples.last().map_or(0.0, |s| s.0),
        samples.len(),
        solver.wake_rings()
    );
}
