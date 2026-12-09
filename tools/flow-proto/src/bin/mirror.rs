//! Check of the joint between two surfaces: a keel of depth d under a wide
//! flat wing must feel the same side force coefficient as a free plate of
//! depth 2d (the wing acts as a mirror).
//!
//! Usage: mirror <beta> [nc=16] [nk=2] [wing_ns=8] [wing_span=2]

use flow_proto::meshes::{Shedding, rectangle};
use flow_proto::uvlm::{Grid, Mesh, Motion, Params, Solver};
use glam::{DQuat, DVec3};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: f64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (beta, nc, nk, ns, span) = (num(1, 10.0), num(2, 16.0) as usize, num(3, 2.0) as usize, num(4, 8.0) as usize, num(5, 2.0));
    let depth = 0.1;
    let h = 1.0 / nc as f64;
    let run = |grids: &[Grid], area: f64, keel_from: usize| -> (f64, f64) {
        let mesh = Mesh::from_grids(grids);
        let params = Params { rho: 1.0, dt: h, core: 0.25 * h, rows_max: 2 * nc, rows_free: 2 * nc, release: 0.0, threads: 4, no_crossing: true, clearance: 0.25 * (0.25 * h) };
        let mut solver = Solver::new(mesh, params);
        let b = beta.to_radians();
        let mut mo = Motion { pos: DVec3::ZERO, quat: DQuat::IDENTITY, vel: DVec3::new(b.cos(), 0.0, b.sin()), omega: DVec3::ZERO };
        let steps = 4 * nc;
        let (mut f, mut m, mut count) = (0.0, 0.0, 0.0);
        for k in 0..steps {
            let l = solver.step(&mo);
            if k >= steps / 2 {
                f += l.panel_force[keel_from..].iter().sum::<f64>();
                m += l.moment.y;
                count += 1.0;
            }
            mo.pos += mo.vel * h;
        }
        (f.abs() / count / (0.5 * area), 0.5 + (m / count) / (f / count).abs().max(1e-12) * f.signum())
    };
    let keel = |d: f64, n: usize, top_sheds: bool| {
        let mut nodes = Vec::new();
        for i in 0..=nc {
            for j in 0..=n {
                nodes.push(DVec3::new(0.5 - i as f64 / nc as f64, -d * j as f64 / n as f64, 0.0));
            }
        }
        Grid { ni: nc, nj: n, nodes, shed: [false, true, true, top_sheds], fence: [0.0; 4] }
    };
    let wing = rectangle(1.0, span, nc, ns, Shedding::Trailing);
    let (c1, _) = run(&[wing, keel(depth, nk, false)], depth, nc * ns);
    let (c2, _) = run(&[keel(2.0 * depth, 2 * nk, true)], 2.0 * depth, 0);
    let (c3, _) = run(&[keel(depth, nk, false)], depth, 0);
    println!("beta {beta}°: keel under wing C_N = {c1:.4}; free plate of twice the depth C_N = {c2:.4}; keel alone, top edge attached C_N = {c3:.4}");
}
