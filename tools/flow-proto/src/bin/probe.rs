//! One plate case with a printed time history, for studying sensitivity.
//!
//! Usage: probe <rect|delta> <ar> <te|sides|all> <alpha> <nc> <ns> <core> <travel> <wake> [dtfac=1] [release=0] [fence=0] [clearance=0, in chords]
//! `dtfac` scales the time step against one panel chord of travel.

use flow_proto::meshes::{Shedding, delta_with_fence, rectangle_with_fence};
use flow_proto::uvlm::{Mesh, Motion, Params, Solver};
use glam::{DQuat, DVec3};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = |i: usize| a[i].parse::<f64>().unwrap();
    let shed = match a[3].as_str() {
        "te" => Shedding::Trailing,
        "sides" => Shedding::TrailingAndSides,
        _ => Shedding::All,
    };
    let (ar, alpha, nc, ns, core, travel, wake) = (f(2), f(4), f(5) as usize, f(6) as usize, f(7), f(8), f(9));
    let dtfac = a.get(10).map_or(1.0, |s| s.parse().unwrap());
    let release = a.get(11).map_or(0.0, |s| s.parse().unwrap());
    let fence = a.get(12).map_or(0.0, |s| s.parse().unwrap());
    let clear = a.get(13).map_or(0.0, |s| s.parse().unwrap());
    let grid = if a[1] == "delta" {
        delta_with_fence(1.0, 0.5 * ar, nc, ns, shed, fence)
    } else {
        rectangle_with_fence(1.0, ar, nc, ns, shed, fence)
    };
    let mesh = Mesh::from_grids(&[grid]);
    let area = if a[1] == "delta" { 0.25 * ar } else { ar };
    let h = 1.0 / nc as f64;
    let dt = h * dtfac;
    let rows = (wake / dt).round() as usize;
    let params = Params { rho: 1.0, dt, core: core * h, rows_max: rows, rows_free: rows, release, threads: 4, no_crossing: true, clearance: clear };
    let mut solver = Solver::new(mesh, params);
    let r = alpha.to_radians();
    let mut mo = Motion { pos: DVec3::ZERO, quat: DQuat::IDENTITY, vel: DVec3::new(r.cos(), -r.sin(), 0.0), omega: DVec3::ZERO };
    let steps = (travel / dt).round() as usize;
    let per = (1.0 / dt).round() as usize; // steps per chord of travel
    let (mut acc, mut acc_u, mut accm) = (0.0, 0.0, 0.0);
    let t0 = std::time::Instant::now();
    for k in 0..steps {
        let l = solver.step(&mo);
        acc += l.force.y / (0.5 * area);
        acc_u += l.force_unsteady.y / (0.5 * area);
        accm += l.moment.z / (0.5 * area);
        if (k + 1) % per == 0 {
            let n = per as f64;
            println!(
                "t={:5.1}  CN={:8.4}  unsteady part={:8.4}  xcp={:6.3}  wake segs={}",
                (k + 1) as f64 * dt, acc / n, acc_u / n, 0.5 - accm / acc, l.wake_segments
            );
            (acc, acc_u, accm) = (0.0, 0.0, 0.0);
        }
        mo.pos += mo.vel * dt;
    }
    eprintln!("{:.1} s", t0.elapsed().as_secs_f64());
}
