//! A dart in sideslip: a flat delta wing with a keel under its centre line
//! (the hand-built dart of crates/paper-flight/tests/common/mod.rs: 28 cm
//! long, 16 cm wide, keel 25 mm deep, tapering to the nose over 6 cm).
//!
//! The wing sheds from its trailing edge. The keel sheds from its bottom
//! edge and its rear edge, or (mode `te`) from its rear edge only. Prints
//! the side force and where it acts, from the prototype and from the
//! present model of paper-flight.
//!
//! Usage: dart <out.csv> [nc=10] [speed=15]

use flow_proto::meshes::{Shedding, delta};
use flow_proto::uvlm::{Grid, Mesh, Motion, Params, Solver};
use glam::{DQuat, DVec3};
use paper_flight::{AeroParams, Environment, FlightModel, Hall, Simulation, ThrowParams};
use paper_fold::{Panel, Paper, PlaneGeometry};
use paper_geom::{Angle, DVec2};
use std::io::Write;

const LENGTH: f64 = 0.28;
const SPAN: f64 = 0.16;
const DEPTH: f64 = 0.025;
const TAPER: f64 = 0.06;

fn keel(nc: usize, nk: usize, bottom_sheds: bool) -> Grid {
    let mut nodes = Vec::new();
    for i in 0..=nc {
        let x = LENGTH * (1.0 - i as f64 / nc as f64);
        let depth = DEPTH * ((LENGTH - x) / TAPER).min(1.0);
        for j in 0..=nk {
            nodes.push(DVec3::new(x, -depth * j as f64 / nk as f64, 0.0));
        }
    }
    // Edges: front (a point), bottom, rear, top (joined to the wing).
    Grid { ni: nc, nj: nk, nodes, shed: [false, bottom_sheds, true, false], fence: [0.0; 4] }
}

fn wing_ns() -> usize {
    std::env::var("DART_NS").ok().and_then(|s| s.parse().ok()).unwrap_or(4)
}

fn keel_rows() -> usize {
    std::env::var("DART_NK").ok().and_then(|s| s.parse().ok()).unwrap_or(2)
}

struct Result {
    side: f64,
    side_keel: f64,
    behind_nose: f64,
    roll: f64,
}

fn lattice(nc: usize, speed: f64, alpha: f64, beta: f64, bottom_sheds: bool, with_wing: bool) -> Result {
    let rho = Environment::default().air_density;
    let mut grids = Vec::new();
    let wing_panels = if with_wing {
        grids.push(delta(LENGTH, SPAN, nc, wing_ns(), Shedding::Trailing));
        nc * wing_ns()
    } else {
        0
    };
    grids.push(keel(nc, keel_rows(), bottom_sheds));
    let mesh = Mesh::from_grids(&grids);
    let h = LENGTH / nc as f64;
    let dt = h / speed;
    // The wake matters over a few keel depths; three body lengths are ample.
    let rows = 3 * nc;
    let params = Params { rho, dt, core: 0.25 * h, rows_max: rows, rows_free: rows, release: 0.0, threads: 4, no_crossing: true, clearance: 0.25 * (0.25 * h) };
    let mut solver = Solver::new(mesh, params);
    let (a, b) = (alpha.to_radians(), beta.to_radians());
    let vel = DVec3::new(a.cos() * b.cos(), -a.sin() * b.cos(), b.sin()) * speed;
    let mut mo = Motion { pos: DVec3::ZERO, quat: DQuat::IDENTITY, vel, omega: DVec3::ZERO };
    let steps = 5 * nc;
    let (mut f, mut m, mut fk, mut count) = (DVec3::ZERO, DVec3::ZERO, 0.0, 0.0);
    for k in 0..steps {
        let l = solver.step(&mo);
        if std::env::var("DART_TRACE").is_ok() {
            let wing: f64 = l.panel_force[..wing_panels].iter().map(|f| f.abs()).sum();
            eprintln!("  step {k}: Fz={:.5} keel={:.5} |wing|={:.5} unsteady z={:.5} crossings={}", l.force.z, l.panel_force[wing_panels..].iter().sum::<f64>(), wing, l.force_unsteady.z, l.crossings);
        }
        if k >= steps * 6 / 10 {
            f += l.force;
            m += l.moment; // about the body origin, the trailing edge on the centre line
            fk += l.panel_force[wing_panels..].iter().sum::<f64>();
            count += 1.0;
        }
        mo.pos += mo.vel * dt;
    }
    let (f, m) = (f / count, m / count);
    // Side force along z at x: moment about y is -x * F_z (plus z * F_x, zero here).
    Result { side: f.z, side_keel: fk / count, behind_nose: LENGTH + m.y / f.z, roll: m.x }
}

fn part(corners: &[[f64; 3]], layers: u32) -> Vec<Panel> {
    let c: Vec<DVec3> = corners.iter().map(|&p| DVec3::from_array(p)).collect();
    let first = (c[1] - c[0]).normalize();
    let normal = first.cross(c[2] - c[0]).normalize();
    let second = normal.cross(first);
    let paper: Vec<DVec2> = c.iter().map(|&p| DVec2::new((p - c[0]).dot(first), (p - c[0]).dot(second))).collect();
    (0..layers).map(|rank| Panel::new(c.clone(), paper.clone(), rank).expect("valid panel")).collect()
}

fn present(speed: f64, alpha: f64, beta: f64, with_wing: bool) -> Result {
    let mut panels = Vec::new();
    if with_wing {
        for s in [1.0, -1.0] {
            let mut wing = vec![[LENGTH, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, s * SPAN / 2.0]];
            if s < 0.0 {
                wing.reverse();
            }
            panels.extend(part(&wing, 1));
        }
    }
    panels.extend(part(&[[LENGTH, 0.0, 0.0], [LENGTH - TAPER, -DEPTH, 0.0], [0.0, -DEPTH, 0.0], [0.0, 0.0, 0.0]], 2));
    let plane = PlaneGeometry::new(Paper::A4_80, panels);
    let model = FlightModel::new(&plane).expect("model");
    let com = model.center_of_mass();
    let hall = Hall { length: 10_000.0, width: 10_000.0, height: 1_000.0, throw_line: 100.0 };
    let throw = ThrowParams {
        speed,
        pitch_offset: Angle::from_degrees(alpha),
        yaw_offset: Angle::from_degrees(-beta),
        release_height: 500.0,
        ..ThrowParams::default()
    };
    let sim = Simulation::new(model, throw, Environment { hall, ..Environment::default() }, AeroParams::default())
        .expect("simulation");
    let loads = sim.surface_loads();
    let (mut f, mut t) = (DVec3::ZERO, DVec3::ZERO);
    for l in &loads {
        f += l.force;
        t += l.torque;
    }
    // The keel is the surface whose force is mostly sideways.
    let side_keel = loads.iter().map(|l| l.force.z).fold(0.0, |a: f64, b| if b.abs() > a.abs() { b } else { a });
    Result { side: f.z, side_keel, behind_nose: LENGTH - (com.x - t.y / f.z), roll: t.x }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).expect("output file");
    let nc: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
    let speed: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(15.0);
    if let Some(beta) = args.get(4).and_then(|s| s.parse::<f64>().ok()) {
        let r = lattice(nc, speed, 0.0, beta, true, true);
        eprintln!("F={:.5} keel={:.5} at {:.3}", r.side, r.side_keel, r.behind_nose / LENGTH);
        return;
    }
    let mut file = std::fs::File::create(out).unwrap();
    writeln!(file, "config,model,beta,side_force_N,keel_force_N,behind_nose_m,behind_nose_share,roll_Nm").unwrap();
    for with_wing in [false, true] {
        let config = if with_wing { "wing+keel" } else { "keel alone" };
        for beta in [1.0, 3.0, 5.0, 10.0, 20.0, 30.0] {
            let rows = [
                ("present", present(speed, 0.0, beta, with_wing)),
                ("lattice, rear edge sheds", lattice(nc, speed, 0.0, beta, false, with_wing)),
                ("lattice, bottom and rear shed", lattice(nc, speed, 0.0, beta, true, with_wing)),
            ];
            for (name, r) in rows {
                writeln!(
                    file,
                    "{config},{name},{beta},{:.5},{:.5},{:.4},{:.3},{:.6}",
                    r.side.abs(),
                    r.side_keel.abs(),
                    r.behind_nose,
                    r.behind_nose / LENGTH,
                    r.roll
                )
                .unwrap();
                eprintln!("{config} {name} beta={beta}: F={:.5} N at {:.3} of the length", r.side.abs(), r.behind_nose / LENGTH);
            }
        }
    }
}
