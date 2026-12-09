//! The same plates in the present model of paper-flight (D10, D11): normal
//! force coefficient and centre of pressure at release, no motion history.
//!
//! Usage: present <out.csv>

use paper_flight::{AeroParams, Environment, FlightModel, Hall, Simulation, ThrowParams};
use paper_fold::{Panel, Paper, PlaneGeometry};
use paper_geom::{Angle, DVec2, DVec3};
use std::io::Write;

fn plane(corners: &[DVec3]) -> PlaneGeometry {
    let origin = corners[0];
    let first = (corners[1] - origin).normalize();
    let normal = first.cross(corners[2] - origin).normalize();
    let second = normal.cross(first);
    let paper: Vec<DVec2> = corners.iter().map(|&c| DVec2::new((c - origin).dot(first), (c - origin).dot(second))).collect();
    PlaneGeometry::new(Paper::A4_80, vec![Panel::new(corners.to_vec(), paper, 0).expect("valid panel")])
}

fn loads(plane: &PlaneGeometry, speed: f64, pitch: f64, yaw: f64) -> (DVec3, DVec3, DVec3) {
    let model = FlightModel::new(plane).expect("model");
    let com = model.center_of_mass();
    let hall = Hall { length: 10_000.0, width: 10_000.0, height: 1_000.0, throw_line: 100.0 };
    let env = Environment { hall, ..Environment::default() };
    let throw = ThrowParams {
        speed,
        pitch_offset: Angle::from_degrees(pitch),
        yaw_offset: Angle::from_degrees(yaw),
        release_height: 500.0,
        ..ThrowParams::default()
    };
    let sim = Simulation::new(model, throw, env, AeroParams::default()).expect("simulation");
    let (mut f, mut t) = (DVec3::ZERO, DVec3::ZERO);
    for l in sim.surface_loads() {
        f += l.force;
        t += l.torque;
    }
    (f, t, com)
}

fn main() {
    let out = std::env::args().nth(1).expect("output file");
    let mut file = std::fs::File::create(out).unwrap();
    writeln!(file, "shape,ar,alpha,cn,xcp").unwrap();
    let rho = Environment::default().air_density;
    let speed = 5.0;
    let q = 0.5 * rho * speed * speed;
    let c = 0.05;
    let alphas = [0.0, 2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0];
    for ar in [0.5, 1.0, 2.0, 4.0] {
        let b = c * ar;
        let p = plane(&[
            DVec3::new(0.0, 0.0, -b / 2.0),
            DVec3::new(0.0, 0.0, b / 2.0),
            DVec3::new(c, 0.0, b / 2.0),
            DVec3::new(c, 0.0, -b / 2.0),
        ]);
        for a in alphas {
            let (f, t, com) = loads(&p, speed, a, 0.0);
            let x = com.x + t.z / f.y;
            writeln!(file, "rect,{ar},{a},{:.5},{:.4}", f.y / (q * c * b), (c - x) / c).unwrap();
        }
    }
    {
        // Delta wing of aspect ratio 1: span is half the root chord.
        let (c, b) = (0.1, 0.05);
        let p = plane(&[DVec3::new(0.0, 0.0, -b / 2.0), DVec3::new(0.0, 0.0, b / 2.0), DVec3::new(c, 0.0, 0.0)]);
        for a in [2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0] {
            let (f, t, com) = loads(&p, speed, a, 0.0);
            let x = com.x + t.z / f.y;
            writeln!(file, "delta,1,{a},{:.5},{:.4}", f.y / (q * 0.5 * c * b), (c - x) / c).unwrap();
        }
    }
    for ar in [0.1, 0.2] {
        // An upright plate, 20 cm long: a keel alone, in sideslip.
        let l = 0.2;
        let d = l * ar;
        let p = plane(&[
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(l, 0.0, 0.0),
            DVec3::new(l, d, 0.0),
            DVec3::new(0.0, d, 0.0),
        ]);
        for beta in [2.0, 5.0, 10.0, 15.0, 20.0, 30.0] {
            let (f, t, com) = loads(&p, speed, 0.0, beta);
            // Side force along z at x gives the torque -x * F_z about y.
            let x = com.x - t.y / f.z;
            writeln!(file, "keel,{ar},{beta},{:.5},{:.4}", f.z.abs() / (q * l * d), (l - x) / l).unwrap();
        }
    }
}
