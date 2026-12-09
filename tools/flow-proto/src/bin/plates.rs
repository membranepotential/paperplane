//! Flat plates held at a fixed angle of attack: normal force and centre of
//! pressure from the unsteady lattice.
//!
//! Usage: plates <out.csv> [nc=8] [core=0.25] [travel=12] [wake=8] [threads=8] [set=rect|delta|keel|all] [nocross|cross] [release=0] [modes=te,te+sides,all] [fence=0] [clearance=0, in chords]
//! Lengths in chords; `core` in panel chords.

use flow_proto::meshes::{Shedding, delta_with_fence, rectangle_with_fence};
use flow_proto::uvlm::{Grid, Mesh, Motion, Params, Solver};
use glam::{DQuat, DVec3};
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone)]
struct Case {
    shape: &'static str,
    ar: f64,
    shed: Shedding,
    alpha: f64,
    nc: usize,
    ns: usize,
}

struct Outcome {
    cn: f64,
    cn_sd: f64,
    cn_unsteady: f64,
    xcp: f64,
    seconds: f64,
    rings: usize,
    crossings: usize,
}

fn grid(c: &Case, fence: f64) -> (Grid, f64) {
    // Unit chord. Returns the grid and the x of the leading edge / apex.
    match c.shape {
        "delta" => (delta_with_fence(1.0, 0.5 * c.ar, c.nc, c.ns, c.shed, fence), 1.0),
        _ => (rectangle_with_fence(1.0, c.ar, c.nc, c.ns, c.shed, fence), 0.5),
    }
}

fn run(c: &Case, core: f64, travel: f64, wake: f64, no_crossing: bool, release: f64, fence: f64, clear: f64) -> Outcome {
    let (g, x_le) = grid(c, fence);
    let mesh = Mesh::from_grids(&[g]);
    // The true area, not that of the lattice (which may be inset at the tips).
    let area = if c.shape == "delta" { 0.25 * c.ar } else { c.ar };
    let h = 1.0 / c.nc as f64;
    let dt = h; // speed 1: the wake rings are as long as the panels
    let steps = (travel / dt).round() as usize;
    let rows = (wake / dt).round() as usize;
    let params = Params { rho: 1.0, dt, core: core * h, rows_max: rows, rows_free: rows, release, threads: 1, no_crossing, clearance: if clear > 0.0 { clear } else { 0.25 * core * h } };
    let mut solver = Solver::new(mesh, params);
    let a = c.alpha.to_radians();
    let vel = DVec3::new(a.cos(), -a.sin(), 0.0);
    let mut mo = Motion { pos: DVec3::ZERO, quat: DQuat::IDENTITY, vel, omega: DVec3::ZERO };
    let start = std::time::Instant::now();
    let (mut sum, mut sum2, mut sum_m, mut sum_u, mut count, mut crossings) = (0.0, 0.0, 0.0, 0.0, 0.0, 0);
    for k in 0..steps {
        let l = solver.step(&mo);
        // The body frame equals the world frame here.
        if k >= steps * 6 / 10 {
            let cn = l.force.y / (0.5 * area);
            sum += cn;
            sum2 += cn * cn;
            sum_u += l.force_unsteady.y / (0.5 * area);
            sum_m += l.moment.z / (0.5 * area);
            count += 1.0;
        }
        crossings += l.crossings;
        mo.pos += mo.vel * dt;
    }
    let cn = sum / count;
    // Forces along +y at x give the moment x * F about z.
    let x = sum_m / sum;
    Outcome {
        cn,
        cn_sd: (sum2 / count - cn * cn).max(0.0).sqrt(),
        cn_unsteady: sum_u / count,
        xcp: x_le - x,
        seconds: start.elapsed().as_secs_f64(),
        rings: solver.wake_rings(),
        crossings,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).expect("output file");
    let num = |i: usize, d: f64| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let nc = num(2, 8.0) as usize;
    let core = num(3, 0.25);
    let travel = num(4, 12.0);
    let wake = num(5, 8.0);
    let threads = num(6, 8.0) as usize;
    let set = args.get(7).map(String::as_str).unwrap_or("all").to_string();
    let no_crossing = args.get(8).map(String::as_str) != Some("cross");
    let release = num(9, 0.0);
    let fence = num(11, 0.0);
    let clear = num(12, 0.0);

    let mut cases = Vec::new();
    let alphas = [0.0, 2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0];
    let wanted = args.get(10).cloned().unwrap_or_else(|| "te,te+sides,all".to_string());
    let modes: Vec<Shedding> = [Shedding::Trailing, Shedding::TrailingAndSides, Shedding::All]
        .into_iter()
        .filter(|m| wanted.split(',').any(|w| w == m.name()))
        .collect();
    let modes = modes.as_slice();
    if set == "rect" || set == "all" {
        for ar in [0.5, 1.0, 2.0, 4.0] {
            let ns = ((nc as f64 * ar).round() as usize).clamp(4, 2 * nc);
            for &shed in modes {
                for alpha in alphas {
                    cases.push(Case { shape: "rect", ar, shed, alpha, nc, ns });
                }
            }
        }
    }
    if set == "delta" || set == "all" {
        for &shed in modes.iter().filter(|&&m| m != Shedding::All) {
            for alpha in [2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0] {
                cases.push(Case { shape: "delta", ar: 1.0, shed, alpha, nc: nc + nc / 2, ns: nc.max(6) * 3 / 4, });
            }
        }
    }
    if set == "keel" || set == "all" {
        // A long narrow plate: the keel of a dart seen from the side. The
        // "angle of attack" is the sideslip of the plane.
        for ar in [0.1, 0.2] {
            let n = 2 * nc;
            let ns = ((n as f64 * ar).round() as usize).max(2);
            for &shed in modes {
                for alpha in [2.0, 5.0, 10.0, 15.0, 20.0, 30.0] {
                    cases.push(Case { shape: "keel", ar, shed, alpha, nc: n, ns });
                }
            }
        }
    }

    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, Outcome)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::SeqCst);
                    if k >= cases.len() {
                        break;
                    }
                    let o = run(&cases[k], core, travel, wake, no_crossing, release, fence, clear);
                    let c = &cases[k];
                    eprintln!(
                        "{} AR {} {} a={} CN={:.4} sd={:.4} xcp={:.3} ({:.1}s)",
                        c.shape, c.ar, c.shed.name(), c.alpha, o.cn, o.cn_sd, o.xcp, o.seconds
                    );
                    results.lock().unwrap().push((k, o));
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|r| r.0);
    let mut f = std::fs::File::create(out).unwrap();
    writeln!(f, "shape,ar,shed,alpha,nc,ns,cn,cn_sd,cn_unsteady,xcp,seconds,wake_rings,crossings").unwrap();
    for (k, o) in results {
        let c = &cases[k];
        writeln!(
            f,
            "{},{},{},{},{},{},{:.5},{:.5},{:.5},{:.4},{:.2},{},{}",
            c.shape, c.ar, c.shed.name(), c.alpha, c.nc, c.ns, o.cn, o.cn_sd, o.cn_unsteady, o.xcp, o.seconds, o.rings, o.crossings
        )
        .unwrap();
    }
}
