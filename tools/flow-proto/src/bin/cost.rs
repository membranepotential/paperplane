//! Cost of one air step for a plane of about 50 panels: a rectangular wing
//! of 8 × 4 panels with a keel of 8 × 2 panels under it, held at 8° angle of
//! attack and 5° sideslip. The wing sheds from its trailing and side edges,
//! the keel from its bottom and rear edge.
//!
//! Usage: cost [threads=1]

use flow_proto::meshes::{Shedding, rectangle};
use flow_proto::uvlm::{Grid, Mesh, Motion, Params, Solver};
use glam::{DQuat, DVec3};

fn keel(length: f64, depth: f64, nc: usize, nk: usize) -> Grid {
    let mut nodes = Vec::new();
    for i in 0..=nc {
        for j in 0..=nk {
            nodes.push(DVec3::new(length * (0.5 - i as f64 / nc as f64), -depth * j as f64 / nk as f64, 0.0));
        }
    }
    Grid { ni: nc, nj: nk, nodes, shed: [false, true, true, false], fence: [0.0; 4] }
}

fn main() {
    let threads: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let (length, span, speed) = (0.2, 0.16, 5.0);
    let nc = 8;
    println!("| wake rows per edge | rows that drift freely | wake rings | wake segments | ms per air step | air steps per s of flight | computing per s of flight |");
    println!("|---|---|---|---|---|---|---|");
    for (rows, free) in [(8, 8), (16, 16), (32, 32), (64, 64), (128, 128), (64, 16), (128, 16), (32, 0)] {
        let mesh = Mesh::from_grids(&[rectangle(length, span, nc, 4, Shedding::TrailingAndSides), keel(length, 0.025, nc, 2)]);
        let panels = mesh.panels.len();
        let h = length / nc as f64;
        let dt = h / speed;
        let params = Params { rho: 1.225, dt, core: 0.25 * h, rows_max: rows, rows_free: free, release: 0.0, threads, no_crossing: true, clearance: 0.25 * (0.25 * h) };
        let mut solver = Solver::new(mesh, params);
        let (a, b) = (8f64.to_radians(), 5f64.to_radians());
        let vel = DVec3::new(a.cos() * b.cos(), -a.sin() * b.cos(), b.sin()) * speed;
        let mut mo = Motion { pos: DVec3::ZERO, quat: DQuat::IDENTITY, vel, omega: DVec3::ZERO };
        // Fill the wake first, then time steps at full size.
        for _ in 0..rows + 4 {
            solver.step(&mo);
            mo.pos += mo.vel * dt;
        }
        let timed = 40;
        let start = std::time::Instant::now();
        let mut segs = 0;
        for _ in 0..timed {
            segs = solver.step(&mo).wake_segments;
            mo.pos += mo.vel * dt;
        }
        let per_step = start.elapsed().as_secs_f64() / timed as f64;
        let rate = 1.0 / dt;
        println!(
            "| {rows} | {free} | {} | {segs} | {:.3} | {:.0} | {:.3} s ({} panels) |",
            solver.wake_rings(),
            per_step * 1e3,
            rate,
            per_step * rate,
            panels
        );
    }
}
