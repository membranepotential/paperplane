//! Unsteady vortex lattice with a free wake shed from any sharp edge.
//!
//! The surface is a mesh of quadrilateral panels. Each panel carries a
//! vortex ring on its outline; the collocation point is the panel centre.
//! Every edge marked as shedding releases one row of wake rings per time
//! step. The newest wake ring of an edge panel has the panel's own
//! circulation (solved implicitly), so the edge itself carries no net
//! vortex: this is the Kutta condition at a sharp edge. Older wake rings
//! keep their circulation and drift with the local air velocity.
//!
//! The layout follows Konstadinopoulos, Mook and Nayfeh (1985): rings on the
//! panel outlines, shedding from the leading, side and trailing edges.
//!
//! Forces: a sharp-edged thin plate carries no edge suction, so only the
//! part of the Kutta-Joukowski force along the panel normal is kept, plus
//! the unsteady term `-ρ A dΓ/dt`.

use glam::{DMat3, DQuat, DVec3};
use std::collections::VecDeque;

use crate::linalg;

const FOUR_PI: f64 = 4.0 * std::f64::consts::PI;

/// What lies across one side of a panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    /// Another panel of the same surface.
    Panel(usize),
    /// A shedding edge: segment `seg` of wake strip `strip`.
    Shed { strip: usize, seg: usize },
    /// A free edge that sheds nothing (attached flow around it, or a joint).
    Free,
}

/// One structured surface: `(ni+1) × (nj+1)` nodes in the body frame, node
/// `(i, j)` at index `i * (nj + 1) + j`. `shed` marks the four edges in the
/// order `i = 0`, `j = nj`, `i = ni`, `j = 0`.
#[derive(Clone, Debug)]
pub struct Grid {
    pub ni: usize,
    pub nj: usize,
    pub nodes: Vec<DVec3>,
    pub shed: [bool; 4],
    /// For each edge: length of the first, body-fixed piece of the wake. It
    /// leaves the edge in the plane of the surface, perpendicular to the
    /// edge (Elzebda 1986, section 2.6). Given in units of the width of the
    /// edge panel across the edge; 0 means the wake starts at the edge.
    pub fence: [f64; 4],
}

/// The edge of a surface that sheds a wake: its nodes in the order in which
/// the panel rings run along it, and the panel behind each segment.
#[derive(Clone, Debug)]
pub struct Strip {
    pub nodes: Vec<usize>,
    pub panels: Vec<usize>,
    /// Factor of the fence length, see `Grid::fence`.
    pub fence: f64,
    /// Body-frame positions from which the wake is released: the edge nodes,
    /// or the outer ends of the fence. Filled in by `Mesh::from_grids`.
    pub release: Vec<DVec3>,
}

#[derive(Clone, Debug)]
pub struct Mesh {
    pub nodes: Vec<DVec3>,
    pub panels: Vec<[usize; 4]>,
    pub sides: Vec<[Side; 4]>,
    pub strips: Vec<Strip>,
    pub centre: Vec<DVec3>,
    pub normal: Vec<DVec3>,
    pub area: Vec<f64>,
}

impl Mesh {
    pub fn from_grids(grids: &[Grid]) -> Mesh {
        let mut nodes = Vec::new();
        let mut panels = Vec::new();
        let mut sides = Vec::new();
        let mut strips = Vec::new();
        for g in grids {
            let node0 = nodes.len();
            let panel0 = panels.len();
            nodes.extend_from_slice(&g.nodes);
            let nd = |i: usize, j: usize| node0 + i * (g.nj + 1) + j;
            let pn = |i: usize, j: usize| panel0 + i * g.nj + j;
            // Strips for the shedding edges; remember their index.
            let mut strip_of = [usize::MAX; 4];
            for e in 0..4 {
                if !g.shed[e] {
                    continue;
                }
                let (ns, ps): (Vec<usize>, Vec<usize>) = match e {
                    0 => ((0..=g.nj).map(|j| nd(0, j)).collect(), (0..g.nj).map(|j| pn(0, j)).collect()),
                    1 => ((0..=g.ni).map(|i| nd(i, g.nj)).collect(), (0..g.ni).map(|i| pn(i, g.nj - 1)).collect()),
                    2 => (
                        (0..=g.nj).map(|k| nd(g.ni, g.nj - k)).collect(),
                        (0..g.nj).map(|k| pn(g.ni - 1, g.nj - 1 - k)).collect(),
                    ),
                    _ => (
                        (0..=g.ni).map(|k| nd(g.ni - k, 0)).collect(),
                        (0..g.ni).map(|k| pn(g.ni - 1 - k, 0)).collect(),
                    ),
                };
                strip_of[e] = strips.len();
                strips.push(Strip { nodes: ns, panels: ps, fence: g.fence[e], release: Vec::new() });
            }
            for i in 0..g.ni {
                for j in 0..g.nj {
                    panels.push([nd(i, j), nd(i, j + 1), nd(i + 1, j + 1), nd(i + 1, j)]);
                    let edge = |e: usize, seg: usize| {
                        if g.shed[e] { Side::Shed { strip: strip_of[e], seg } } else { Side::Free }
                    };
                    let s0 = if i == 0 { edge(0, j) } else { Side::Panel(pn(i - 1, j)) };
                    let s1 = if j == g.nj - 1 { edge(1, i) } else { Side::Panel(pn(i, j + 1)) };
                    let s2 = if i == g.ni - 1 { edge(2, g.nj - 1 - j) } else { Side::Panel(pn(i + 1, j)) };
                    let s3 = if j == 0 { edge(3, g.ni - 1 - i) } else { Side::Panel(pn(i, j - 1)) };
                    sides.push([s0, s1, s2, s3]);
                }
            }
        }
        let mut centre = Vec::new();
        let mut normal = Vec::new();
        let mut area = Vec::new();
        for p in &panels {
            let c: [DVec3; 4] = [nodes[p[0]], nodes[p[1]], nodes[p[2]], nodes[p[3]]];
            let cr = (c[2] - c[0]).cross(c[3] - c[1]);
            area.push(0.5 * cr.length());
            normal.push(cr.normalize());
            // Area-weighted centre of the two triangles, so that a panel
            // that degenerates to a triangle gets the triangle's centroid.
            let a1 = 0.5 * (c[1] - c[0]).cross(c[2] - c[0]).length();
            let a2 = 0.5 * (c[2] - c[0]).cross(c[3] - c[0]).length();
            let g1 = (c[0] + c[1] + c[2]) / 3.0;
            let g2 = (c[0] + c[2] + c[3]) / 3.0;
            centre.push((g1 * a1 + g2 * a2) / (a1 + a2));
        }
        // Release points of every strip.
        for strip in &mut strips {
            let m = strip.panels.len();
            let mut out = vec![DVec3::ZERO; m + 1];
            for j in 0..m {
                let (a, b) = (nodes[strip.nodes[j]], nodes[strip.nodes[j + 1]]);
                let p = strip.panels[j];
                let dir = (b - a).cross(normal[p]).normalize_or_zero();
                // Width of the panel across the edge: area over edge length.
                let len = (b - a).length();
                let width = if len > 1e-12 { area[p] / len } else { 0.0 };
                out[j] += dir * width;
                out[j + 1] += dir * width;
            }
            strip.release = (0..=m)
                .map(|k| {
                    let share = if k == 0 || k == m { 1.0 } else { 0.5 };
                    nodes[strip.nodes[k]] + out[k] * (share * strip.fence)
                })
                .collect();
        }
        Mesh { nodes, panels, sides, strips, centre, normal, area }
    }

    pub fn total_area(&self) -> f64 {
        self.area.iter().sum()
    }
}

/// Velocity that a straight vortex segment `a → b` of unit circulation
/// induces at `p`. `rc2` is the squared core radius: the velocity next to
/// the line stays bounded and has its maximum at the distance `rc`.
#[inline]
pub fn seg_vel(p: DVec3, a: DVec3, b: DVec3, rc2: f64) -> DVec3 {
    let r1 = p - a;
    let r2 = p - b;
    let l = b - a;
    let cr = r1.cross(r2);
    let n1 = r1.length();
    let n2 = r2.length();
    let denom = cr.length_squared() + rc2 * l.length_squared();
    if denom < 1e-28 || n1 < 1e-14 || n2 < 1e-14 {
        return DVec3::ZERO;
    }
    cr * (l.dot(r1 / n1 - r2 / n2) / (FOUR_PI * denom))
}

/// A set of vortex segments with their circulations, stored as arrays.
#[derive(Default, Clone)]
pub struct Soup {
    a: Vec<[f64; 3]>,
    b: Vec<[f64; 3]>,
    g: Vec<f64>,
}

impl Soup {
    pub fn push(&mut self, a: DVec3, b: DVec3, g: f64) {
        if g != 0.0 && (b - a).length_squared() > 1e-24 {
            self.a.push(a.to_array());
            self.b.push(b.to_array());
            self.g.push(g);
        }
    }
    pub fn len(&self) -> usize {
        self.g.len()
    }
    pub fn is_empty(&self) -> bool {
        self.g.is_empty()
    }
    pub fn eval(&self, p: DVec3, rc2: f64) -> DVec3 {
        let mut v = DVec3::ZERO;
        for k in 0..self.g.len() {
            v += seg_vel(p, DVec3::from_array(self.a[k]), DVec3::from_array(self.b[k]), rc2) * self.g[k];
        }
        v
    }
    /// The velocity at many points. Written so that the inner loop runs over
    /// the points and the compiler can vectorise it.
    pub fn eval_many(&self, pts: &[DVec3], rc2: f64, threads: usize) -> Vec<DVec3> {
        let mut out = vec![DVec3::ZERO; pts.len()];
        if pts.is_empty() || self.g.is_empty() {
            return out;
        }
        let threads = threads.max(1).min(pts.len());
        if threads == 1 || pts.len() * self.g.len() < 200_000 {
            self.eval_chunk(pts, &mut out, rc2);
        } else {
            let chunk = pts.len().div_ceil(threads);
            std::thread::scope(|s| {
                for (p, o) in pts.chunks(chunk).zip(out.chunks_mut(chunk)) {
                    s.spawn(move || self.eval_chunk(p, o, rc2));
                }
            });
        }
        out
    }
    fn eval_chunk(&self, pts: &[DVec3], out: &mut [DVec3], rc2: f64) {
        let n = pts.len();
        let px: Vec<f64> = pts.iter().map(|p| p.x).collect();
        let py: Vec<f64> = pts.iter().map(|p| p.y).collect();
        let pz: Vec<f64> = pts.iter().map(|p| p.z).collect();
        let mut vx = vec![0.0; n];
        let mut vy = vec![0.0; n];
        let mut vz = vec![0.0; n];
        for k in 0..self.g.len() {
            let [ax, ay, az] = self.a[k];
            let [bx, by, bz] = self.b[k];
            let (lx, ly, lz) = (bx - ax, by - ay, bz - az);
            let l2 = lx * lx + ly * ly + lz * lz;
            let gk = self.g[k] / FOUR_PI;
            let core = rc2 * l2 + 1e-28;
            for i in 0..n {
                let (r1x, r1y, r1z) = (px[i] - ax, py[i] - ay, pz[i] - az);
                let (r2x, r2y, r2z) = (px[i] - bx, py[i] - by, pz[i] - bz);
                let cx = r1y * r2z - r1z * r2y;
                let cy = r1z * r2x - r1x * r2z;
                let cz = r1x * r2y - r1y * r2x;
                let n1 = (r1x * r1x + r1y * r1y + r1z * r1z + 1e-28).sqrt();
                let n2 = (r2x * r2x + r2y * r2y + r2z * r2z + 1e-28).sqrt();
                let d1 = (lx * r1x + ly * r1y + lz * r1z) / n1;
                let d2 = (lx * r2x + ly * r2y + lz * r2z) / n2;
                let f = gk * (d1 - d2) / (cx * cx + cy * cy + cz * cz + core);
                vx[i] += f * cx;
                vy[i] += f * cy;
                vz[i] += f * cz;
            }
        }
        for i in 0..n {
            out[i] = DVec3::new(vx[i], vy[i], vz[i]);
        }
    }
}

/// Pose and motion of the body. Velocities in the world frame.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub pos: DVec3,
    pub quat: DQuat,
    pub vel: DVec3,
    pub omega: DVec3,
}

impl Motion {
    pub fn point(&self, body: DVec3) -> DVec3 {
        self.pos + self.quat * body
    }
    pub fn velocity_at(&self, world: DVec3) -> DVec3 {
        self.vel + self.omega.cross(world - self.pos)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub rho: f64,
    pub dt: f64,
    /// Core radius of wake segments, absolute length.
    pub core: f64,
    /// Rows of wake rings kept per edge. Older rows are deleted.
    pub rows_max: usize,
    /// Rows that drift with the induced velocity. Older rows stay where
    /// they are in the still air.
    pub rows_free: usize,
    /// Share of the induced air velocity at the edge with which a newly
    /// released wake node is moved in its first step: 0 leaves it where the
    /// edge was, 1 moves it like any other wake node.
    pub release: f64,
    /// Threads for the wake velocities.
    pub threads: usize,
    /// Push wake nodes that crossed the surface back to the side they came
    /// from.
    pub no_crossing: bool,
    /// Smallest distance a wake node may have from the surface while it is
    /// above or below a panel (Elzebda: 0.05 chords). Absolute length.
    pub clearance: f64,
}

/// Result of one step.
#[derive(Clone, Debug)]
pub struct Loads {
    /// World frame.
    pub force: DVec3,
    /// About the body origin, world frame.
    pub moment: DVec3,
    /// Part of `force` from `-ρ A dΓ/dt`.
    pub force_unsteady: DVec3,
    pub moment_unsteady: DVec3,
    /// How the bound circulation reacts to the motion of this moment, as a
    /// 6×6 matrix in the body frame: the load `-added · d(v, ω)/dt` is the
    /// part of the unsteady load that follows the body's acceleration (the
    /// added mass, with the newest wake rings attached).
    pub added: [[f64; 6]; 6],
    /// The load on each panel along its normal, newtons.
    pub panel_force: Vec<f64>,
    /// Number of wake segments used in this step.
    pub wake_segments: usize,
    /// Number of wake nodes pushed back out of the surface.
    pub crossings: usize,
}

pub struct Solver {
    pub mesh: Mesh,
    pub params: Params,
    /// Normal velocity at the centre of panel `i` from the ring of panel
    /// `j` without its shedding sides, per unit circulation.
    a0: Vec<f64>,
    /// Free wake rows per strip, newest first.
    pub rows: Vec<VecDeque<Vec<DVec3>>>,
    /// Circulation of the ring between row `k` and row `k + 1`.
    pub gam: Vec<VecDeque<Vec<f64>>>,
    pub gamma: Vec<f64>,
    pub steps: usize,
}

impl Solver {
    pub fn new(mesh: Mesh, params: Params) -> Solver {
        let n = mesh.panels.len();
        let mut a0 = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..n {
                let p = mesh.panels[j];
                let mut v = DVec3::ZERO;
                for s in 0..4 {
                    if matches!(mesh.sides[j][s], Side::Shed { .. }) {
                        continue;
                    }
                    v += seg_vel(mesh.centre[i], mesh.nodes[p[s]], mesh.nodes[p[(s + 1) % 4]], 0.0);
                }
                a0[i * n + j] = v.dot(mesh.normal[i]);
            }
        }
        let strips = mesh.strips.len();
        Solver {
            mesh,
            params,
            a0,
            rows: vec![VecDeque::new(); strips],
            gam: vec![VecDeque::new(); strips],
            gamma: vec![0.0; n],
            steps: 0,
        }
    }

    pub fn wake_rings(&self) -> usize {
        self.rows.iter().zip(&self.mesh.strips).map(|(r, s)| r.len() * s.panels.len()).sum()
    }

    /// The wake as segments with net circulation. With `g0` the newest rings
    /// (between the edge and the first free row) carry the panel
    /// circulations; without it they are left out.
    fn wake_soup(&self, edges: &[Vec<DVec3>], roots: &[Vec<DVec3>], g0: Option<&[f64]>) -> Soup {
        let mut soup = Soup::default();
        for (s, strip) in self.mesh.strips.iter().enumerate() {
            let m = strip.panels.len();
            let rows = &self.rows[s];
            let k_max = rows.len();
            let row = |k: usize| -> &Vec<DVec3> { if k == 0 { &edges[s] } else { &rows[k - 1] } };
            let g = |k: usize, j: isize| -> f64 {
                if j < 0 || j as usize >= m || k >= k_max {
                    return 0.0;
                }
                if k == 0 { g0.map_or(0.0, |g0| g0[strip.panels[j as usize]]) } else { self.gam[s][k - 1][j as usize] }
            };
            for k in 1..=k_max {
                let r = row(k);
                for j in 0..m {
                    soup.push(r[j], r[j + 1], g(k - 1, j as isize) - g(k, j as isize));
                }
            }
            for k in 0..k_max {
                let (ra, rb) = (row(k), row(k + 1));
                for j in 0..=m {
                    soup.push(ra[j], rb[j], g(k, j as isize) - g(k, j as isize - 1));
                }
            }
            if strip.fence > 0.0 {
                for j in 0..=m {
                    soup.push(roots[s][j], edges[s][j], g(0, j as isize) - g(0, j as isize - 1));
                }
            }
        }
        soup
    }

    /// The bound rings as segments with net circulation, world frame.
    fn body_soup(&self, world: &[DVec3], gamma: &[f64]) -> Soup {
        let mut soup = Soup::default();
        for (i, p) in self.mesh.panels.iter().enumerate() {
            for s in 0..4 {
                let (a, b) = (world[p[s]], world[p[(s + 1) % 4]]);
                match self.mesh.sides[i][s] {
                    Side::Panel(nb) if nb > i => soup.push(a, b, gamma[i] - gamma[nb]),
                    Side::Free => soup.push(a, b, gamma[i]),
                    _ => {}
                }
            }
        }
        soup
    }

    /// Advances the air by one time step for a body at the given pose and
    /// motion, and returns the load on the body at that moment. The caller
    /// then moves the body by `dt`.
    pub fn step(&mut self, mo: &Motion) -> Loads {
        let n = self.mesh.panels.len();
        let Params { rho, dt, core, rows_max, rows_free, release, threads, no_crossing, clearance } = self.params;
        let rc2 = core * core;
        let rot = DMat3::from_quat(mo.quat);
        let world: Vec<DVec3> = self.mesh.nodes.iter().map(|&x| mo.point(x)).collect();
        let centre: Vec<DVec3> = self.mesh.centre.iter().map(|&x| mo.point(x)).collect();
        let normal: Vec<DVec3> = self.mesh.normal.iter().map(|&x| rot * x).collect();
        // `edges` are the lines from which the wake is released: the edge
        // itself or the outer end of its fence. `roots` are the edge nodes.
        let roots: Vec<Vec<DVec3>> =
            self.mesh.strips.iter().map(|s| s.nodes.iter().map(|&k| world[k]).collect()).collect();
        let edges: Vec<Vec<DVec3>> =
            self.mesh.strips.iter().map(|s| s.release.iter().map(|&x| mo.point(x)).collect()).collect();

        if self.steps == 0 {
            // The first wake row lies where the edge was one step ago.
            for (s, e) in edges.iter().enumerate() {
                self.rows[s].push_front(e.iter().map(|&x| x - mo.velocity_at(x) * dt).collect());
            }
        }

        // Matrix: bound rings plus, for edge panels, the newest wake ring.
        let mut a = self.a0.clone();
        for (s, strip) in self.mesh.strips.iter().enumerate() {
            let r1 = &self.rows[s][0];
            for (j, &p) in strip.panels.iter().enumerate() {
                let (e0, e1, w0, w1) = (edges[s][j], edges[s][j + 1], r1[j], r1[j + 1]);
                let (t0, t1) = (roots[s][j], roots[s][j + 1]);
                for i in 0..n {
                    let c = centre[i];
                    let mut v = seg_vel(c, e0, w0, rc2) + seg_vel(c, w0, w1, rc2) + seg_vel(c, w1, e1, rc2);
                    if strip.fence > 0.0 {
                        v += seg_vel(c, t0, e0, rc2) + seg_vel(c, e1, t1, rc2);
                    }
                    a[i * n + p] += v.dot(normal[i]);
                }
            }
        }
        let free = self.wake_soup(&edges, &roots, None);
        let v_free = free.eval_many(&centre, rc2, threads);
        let rhs: Vec<f64> = (0..n).map(|i| -normal[i].dot(v_free[i] - mo.velocity_at(centre[i]))).collect();
        // Six more right-hand sides: unit motions of the body, body frame.
        let unit = |i: usize| -> [f64; 6] {
            let (nb, rb) = (self.mesh.normal[i], self.mesh.centre[i]);
            let m = rb.cross(nb);
            [nb.x, nb.y, nb.z, m.x, m.y, m.z]
        };
        let mut all = vec![rhs];
        for k in 0..6 {
            all.push((0..n).map(|i| unit(i)[k]).collect());
        }
        let mut solved = linalg::solve_multi(&mut a, &mut all, n);
        let gamma = solved.remove(0);
        let mut added = [[0.0; 6]; 6];
        for i in 0..n {
            let u = unit(i);
            for k in 0..6 {
                for l in 0..6 {
                    added[k][l] += rho * self.mesh.area[i] * u[k] * solved[l][i];
                }
            }
        }

        // Loads: Kutta-Joukowski on every bound segment, with the air
        // velocity at the middle of the segment. Only the part along the
        // surface normal is kept.
        let full = self.wake_soup(&edges, &roots, Some(&gamma));
        let body = self.body_soup(&world, &gamma);
        struct Piece {
            a: DVec3,
            b: DVec3,
            dg: f64,
            i: usize,
            j: usize,
        }
        let mut pieces = Vec::new();
        for (i, p) in self.mesh.panels.iter().enumerate() {
            for s in 0..4 {
                let (a, b) = (world[p[s]], world[p[(s + 1) % 4]]);
                match self.mesh.sides[i][s] {
                    Side::Panel(nb) if nb > i => pieces.push(Piece { a, b, dg: gamma[i] - gamma[nb], i, j: nb }),
                    Side::Free => pieces.push(Piece { a, b, dg: gamma[i], i, j: i }),
                    _ => {}
                }
            }
        }
        let mids: Vec<DVec3> = pieces.iter().map(|p| 0.5 * (p.a + p.b)).collect();
        let v_wake = full.eval_many(&mids, rc2, threads);
        let v_body = body.eval_many(&mids, 1e-12, threads);
        let mut force = DVec3::ZERO;
        let mut moment = DVec3::ZERO;
        let mut force_unsteady = DVec3::ZERO;
        let mut moment_unsteady = DVec3::ZERO;
        let mut panel_force = vec![0.0; n];
        for (k, p) in pieces.iter().enumerate() {
            let v_rel = v_wake[k] + v_body[k] - mo.velocity_at(mids[k]);
            let nrm = (normal[p.i] + normal[p.j]).normalize_or_zero();
            let f = rho * p.dg * v_rel.cross(p.b - p.a).dot(nrm);
            force += nrm * f;
            moment += (mids[k] - mo.pos).cross(nrm * f);
            panel_force[p.i] += 0.5 * f;
            panel_force[p.j] += 0.5 * f;
        }
        if self.steps > 0 {
            for i in 0..n {
                let fu = -rho * self.mesh.area[i] * (gamma[i] - self.gamma[i]) / dt;
                panel_force[i] += fu;
                force_unsteady += normal[i] * fu;
                moment_unsteady += (centre[i] - mo.pos).cross(normal[i] * fu);
            }
        }
        force += force_unsteady;
        moment += moment_unsteady;

        // Move the free wake rows with the local air velocity.
        let mut pts = Vec::new();
        for rows in &self.rows {
            for row in rows.iter().take(rows_free) {
                pts.extend_from_slice(row);
            }
        }
        let vw = full.eval_many(&pts, rc2, threads);
        let vb = body.eval_many(&pts, rc2, threads);
        let mut crossings = 0;
        // The pose after the step, for the crossing test.
        let next = Motion {
            pos: mo.pos + mo.vel * dt,
            quat: (DQuat::from_scaled_axis(mo.omega * dt) * mo.quat).normalize(),
            ..*mo
        };
        let mut k = 0;
        for rows in &mut self.rows {
            for row in rows.iter_mut().take(rows_free) {
                for x in row.iter_mut() {
                    let new = *x + (vw[k] + vb[k]) * dt;
                    k += 1;
                    if no_crossing {
                        let before = mo.quat.inverse() * (*x - mo.pos);
                        let after = next.quat.inverse() * (new - next.pos);
                        if let Some(fixed) = keep_side(&self.mesh, before, after, clearance) {
                            crossings += 1;
                            *x = next.point(fixed);
                            continue;
                        }
                    }
                    *x = new;
                }
            }
        }
        // Release: the edge nodes of this moment become the first free row.
        for (s, strip) in self.mesh.strips.iter().enumerate() {
            let mut row = edges[s].clone();
            if release > 0.0 {
                let v1 = full.eval_many(&row, rc2, 1);
                let v2 = body.eval_many(&row, rc2, 1);
                for (k, x) in row.iter_mut().enumerate() {
                    *x += (v1[k] + v2[k]) * (release * dt);
                }
            }
            self.rows[s].push_front(row);
            self.gam[s].push_front(strip.panels.iter().map(|&p| gamma[p]).collect());
            while self.rows[s].len() > rows_max {
                self.rows[s].pop_back();
                self.gam[s].pop_back();
            }
        }
        self.gamma = gamma;
        self.steps += 1;
        Loads { force, moment, force_unsteady, moment_unsteady, added, panel_force, wake_segments: full.len(), crossings }
    }
}

/// If the path `before → after` (body frame) passes through a panel, or ends
/// closer than `gap` above or below one, returns the point at the distance
/// `gap` from that panel, on the side of `before`.
fn keep_side(mesh: &Mesh, before: DVec3, after: DVec3, gap: f64) -> Option<DVec3> {
    for (i, p) in mesh.panels.iter().enumerate() {
        let n = mesh.normal[i];
        let c = mesh.centre[i];
        let (h0, h1) = ((before - c).dot(n), (after - c).dot(n));
        let crossed = h0 * h1 < 0.0;
        if !crossed && h1.abs() >= gap {
            continue;
        }
        let foot = if crossed { before + (after - before) * (h0 / (h0 - h1)) } else { after - n * h1 };
        let q = [mesh.nodes[p[0]], mesh.nodes[p[1]], mesh.nodes[p[2]], mesh.nodes[p[3]]];
        let inside = (0..4).all(|s| (q[(s + 1) % 4] - q[s]).cross(foot - q[s]).dot(n) >= -1e-12);
        if inside {
            let side = if h0 != 0.0 { h0.signum() } else { h1.signum() };
            return Some(after - n * h1 + n * (gap.max(1e-9) * side));
        }
    }
    None
}
