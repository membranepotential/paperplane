//! Three ways to couple the air to the modes, compared by their air
//! stiffness, air damping and the speed from which a mode of the held dart
//! grows; and the hinge moment of the tab (FX3).

use super::*;

/// How the paper under each vortex of the forward lattice moves per mode:
/// at its control point and under each of its pieces, per piece of the
/// band, per vortex, per mode.
pub(super) struct VortexMotions {
    control: Vec<Vec<Vec<ModeMotion>>>,
    arms: Vec<Vec<Vec<Vec<ModeMotion>>>>,
}

/// Each vortex moves with its strip, as built (D60: without pitch).
pub(super) fn with_strips(flex: &FlexModel) -> VortexMotions {
    let lattice = &flex.structure().model().lattices()[0];
    let strip = |v: &crate::lattice::KeptVortex| flex.air().footprints[0][v.strip].clone();
    VortexMotions {
        control: lattice.vortices.iter().map(|piece| piece.vortices.iter().map(strip).collect()).collect(),
        arms: lattice
            .vortices
            .iter()
            .map(|piece| piece.vortices.iter().map(|v| vec![strip(v); v.arms.len()]).collect())
            .collect(),
    }
}

/// The panels whose paper lies under the body point `at` with the normal
/// `normal`, within 1 mm of their plane and 0.5 mm of their outline.
pub(super) fn panels_under(plane: &PlaneGeometry, flex: &FlexModel, at: DVec3, normal: DVec3) -> Vec<usize> {
    let com = flex.structure().model().center_of_mass();
    (0..plane.panels().len())
        .filter(|&p| {
            let outline: Vec<DVec3> = plane.panels()[p].outline().iter().map(|c| *c - com).collect();
            let n = (outline[1] - outline[0]).cross(outline[2] - outline[0]).normalize();
            let count = outline.len();
            let sides: Vec<f64> = (0..count)
                .map(|i| n.cross((outline[(i + 1) % count] - outline[i]).normalize()).dot(at - outline[i]))
                .collect();
            !flex.panel_motions[p].is_empty()
                && n.dot(normal).abs() >= 0.8
                && (at - outline[0]).dot(n).abs() <= 1e-3
                && (sides.iter().all(|s| *s > -5e-4) || sides.iter().all(|s| *s < 5e-4))
        })
        .collect()
}

/// Each vortex moves with the mean of the panels under its control point,
/// as a flat piece (one of W3's couplings).
fn with_panels(plane: &PlaneGeometry, flex: &FlexModel) -> VortexMotions {
    let lattice = &flex.structure().model().lattices()[0];
    let motion = |v: &crate::lattice::KeptVortex| -> Vec<ModeMotion> {
        let panels = panels_under(plane, flex, v.control, v.normal);
        if panels.is_empty() {
            return flex.air().footprints[0][v.strip].clone();
        }
        (0..flex.coordinates())
            .map(|k| {
                let (a, t) = panels.iter().fold((DVec3::ZERO, DVec3::ZERO), |(a, t), &p| {
                    let m = flex.panel_motions[p][k];
                    (a + m.shift - m.turn.cross(m.centre), t + m.turn)
                });
                let n = panels.len() as f64;
                ModeMotion { at_origin: a / n, turn: t / n }
            })
            .collect()
    };
    VortexMotions {
        control: lattice.vortices.iter().map(|piece| piece.vortices.iter().map(motion).collect()).collect(),
        arms: lattice
            .vortices
            .iter()
            .map(|piece| piece.vortices.iter().map(|v| vec![motion(v); v.arms.len()]).collect())
            .collect(),
    }
}

/// How the mesh moves at the body point `x` on paper of normal `normal`: the
/// displacement interpolated in the triangle under it, the turn of that
/// triangle.
pub(super) fn at_point(mesh: &MeshModel, modes: &[Mode], x: DVec3, normal: DVec3) -> Vec<ModeMotion> {
    let rest = mesh.rest();
    let (triangle, weights) = mesh
        .mesh
        .triangles
        .iter()
        .filter(|t| {
            let [a, b, c] = t.corners.map(|i| rest[i]);
            (b - a).cross(c - a).normalize().dot(normal).abs() >= 0.8
        })
        .map(|t| {
            let corners = t.corners.map(|i| rest[i]);
            let w = closest_on_triangle(x, corners);
            ((corners[0] * w[0] + corners[1] * w[1] + corners[2] * w[2]).distance_squared(x), t, w)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t, w)| (t, w))
        .expect("a triangle");
    let region: Vec<Weighted> = triangle.corners.iter().map(|&point| Weighted { point, weight: 1.0 }).collect();
    modes
        .iter()
        .map(|mode| {
            let turn = fit(&region, &rest, &mode.pattern).map_or(DVec3::ZERO, |m| m.turn);
            let u: DVec3 = triangle.corners.iter().zip(weights).map(|(&c, w)| mode.pattern[c] * w).sum();
            ModeMotion { at_origin: u - turn.cross(x), turn }
        })
        .collect()
}

/// The coupling of aeroelastic vortex-lattice codes: the condition of each
/// vortex sees the paper at its control point, each piece moves and works
/// with the paper under it.
fn with_points(flex: &FlexModel, mesh: &MeshModel) -> VortexMotions {
    let lattice = &flex.structure().model().lattices()[0];
    VortexMotions {
        control: lattice
            .vortices
            .iter()
            .map(|piece| piece.vortices.iter().map(|v| at_point(mesh, flex.modes(), v.control, v.normal)).collect())
            .collect(),
        arms: lattice
            .vortices
            .iter()
            .map(|piece| {
                piece
                    .vortices
                    .iter()
                    .map(|v| v.arms.iter().map(|a| at_point(mesh, flex.modes(), a.point, a.normal)).collect())
                    .collect()
            })
            .collect(),
    }
}

fn paper(modes: &[ModeMotion], sizes: &[f64], rates: &[f64]) -> PaperMotion {
    let (mut turn, mut velocity, mut spin) = (DVec3::ZERO, DVec3::ZERO, DVec3::ZERO);
    for ((m, q), r) in modes.iter().zip(sizes).zip(rates) {
        turn += m.turn * *q;
        velocity += m.at_origin * *r;
        spin += m.turn * *r;
    }
    PaperMotion { rotation: DMat3::from_quat(DQuat::from_scaled_axis(turn)), velocity, spin }
}

/// The push of the attached flow of the forward lattice on the modes, each
/// piece of each vortex doing work with the motion of its paper.
pub(super) fn lattice_push(
    flex: &FlexModel,
    motions: &VortexMotions,
    flow: &Flow,
    sizes: &[f64],
    rates: &[f64],
) -> Vec<f64> {
    let lattice = &flex.structure().model().lattices()[0];
    let n = sizes.len();
    let mut push = vec![0.0; n];
    for ((piece, control), arms) in lattice.vortices.iter().zip(&motions.control).zip(&motions.arms) {
        let at_control: Vec<_> = control.iter().map(|m| paper(&m[..n], sizes, rates)).collect();
        let at_arms: Vec<Vec<_>> =
            arms.iter().map(|v| v.iter().map(|m| paper(&m[..n], sizes, rates)).collect()).collect();
        let forces = piece.bent_arm_forces(flow.air, flow.omega, &at_control, &at_arms);
        for ((v, forces), arms) in piece.vortices.iter().zip(forces).zip(arms) {
            let share = lattice.strips[v.strip].share * flow.density;
            for ((force, arm), modes) in forces.iter().zip(&v.arms).zip(arms) {
                for k in 0..n {
                    push[k] += share * force.dot(modes[k].at(arm.point));
                }
            }
        }
    }
    push
}

/// `∂push_k/∂x_l`, row-major, by central differences.
pub(super) fn jacobian(n: usize, step: f64, push: impl Fn(&[f64]) -> Vec<f64>) -> Vec<f64> {
    let mut matrix = vec![0.0; n * n];
    for l in 0..n {
        let mut x = vec![0.0; n];
        x[l] = step;
        let up = push(&x);
        x[l] = -step;
        let down = push(&x);
        for k in 0..n {
            matrix[k * n + l] = (up[k] - down[k]) / (2.0 * step);
        }
    }
    matrix
}

/// The lowest speed, in steps of 0.5 m/s up to 40 m/s, at which a bending
/// of the held dart grows: `M q̈ = −(K_s − K_a(V)) q − (C_s − C_a(V)) q̇`,
/// with the air stiffness `K_a` and damping `C_a` of the quasi-steady
/// lattice measured at 10 m/s and scaled with `V²` and `V`. Integrated for
/// 3 s from every mode bent by 1 mm; growing if the bending is then larger
/// than at the start.
pub(super) fn first_growth(flex: &FlexModel, stiffness: &[f64], damping: &[f64]) -> Option<f64> {
    let n = flex.coordinates();
    let mut mass: Vec<f64> = flex.air_mass().iter().map(|a| a * 1.225).collect();
    for k in 0..n {
        mass[k * n + k] += flex.modes()[k].mass;
    }
    let (values, vectors) = symmetric_eigen(&mass, n);
    let inverse: Vec<f64> = (0..n * n)
        .map(|e| (0..n).map(|m| vectors[(e / n) * n + m] * vectors[(e % n) * n + m] / values[m]).sum())
        .collect();
    let size =
        |q: &[f64]| q.iter().zip(flex.modes()).map(|(q, m)| (q * m.stiffness.sqrt()).powi(2)).sum::<f64>().sqrt();
    (4..=80).map(|half| half as f64 / 2.0).find(|&speed| {
        let scale = speed / 10.0;
        let rate = |q: &[f64], v: &[f64]| -> Vec<f64> {
            let force: Vec<f64> = (0..n)
                .map(|k| {
                    let mode = &flex.modes()[k];
                    let own =
                        -mode.mass * mode.stiffness * q[k] - 2.0 * 0.03 * mode.mass * mode.stiffness.sqrt() * v[k];
                    own + (0..n)
                        .map(|l| scale * scale * stiffness[k * n + l] * q[l] + scale * damping[k * n + l] * v[l])
                        .sum::<f64>()
                })
                .collect();
            (0..n).map(|k| (0..n).map(|l| inverse[k * n + l] * force[l]).sum()).collect()
        };
        let (mut q, mut v) = (vec![1e-3; n], vec![0.0; n]);
        let start = size(&q);
        let h = 2e-4;
        let add = |a: &[f64], b: &[f64], f: f64| -> Vec<f64> { a.iter().zip(b).map(|(x, y)| x + y * f).collect() };
        for _ in 0..(3.0 / h) as usize {
            let (k1q, k1v) = (v.clone(), rate(&q, &v));
            let (q2, v2) = (add(&q, &k1q, h / 2.0), add(&v, &k1v, h / 2.0));
            let (k2q, k2v) = (v2.clone(), rate(&q2, &v2));
            let (q3, v3) = (add(&q, &k2q, h / 2.0), add(&v, &k2v, h / 2.0));
            let (k3q, k3v) = (v3.clone(), rate(&q3, &v3));
            let (q4, v4) = (add(&q, &k3q, h), add(&v, &k3v, h));
            let (k4q, k4v) = (v4.clone(), rate(&q4, &v4));
            for k in 0..n {
                q[k] += h / 6.0 * (k1q[k] + 2.0 * k2q[k] + 2.0 * k3q[k] + k4q[k]);
                v[k] += h / 6.0 * (k1v[k] + 2.0 * k2v[k] + 2.0 * k3v[k] + k4v[k]);
            }
            if !size(&q).is_finite() || size(&q) > 1e3 * start {
                return true;
            }
        }
        size(&q) > start
    })
}

/// Task 4 of FX3 (D60): three couplings of the forward lattice to the modes
/// of the dart, the attached flow alone. Per coupling: the diagonal of the
/// air stiffness `∂Q/∂q` (N/m, positive drives) and damping `∂Q/∂q̇`
/// (N·s/m, positive drives) at 10 m/s, the speed from which a mode of the
/// held dart grows, and the wing turn in balance at 20 m/s with one mode
/// and all.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn three_couplings_of_the_air_to_the_modes() {
    let (plane, flex) = dart();
    let (_, _, _, mesh) = preset_mesh("classic_dart", Layers::Loose);
    let params = AeroParams::default();
    let n = flex.coordinates();
    let zero = vec![0.0; n];
    let couplings = [
        ("strips, as built", with_strips(&flex)),
        ("panels", with_panels(&plane, &flex)),
        ("points", with_points(&flex, &mesh)),
    ];
    let structural: Vec<String> = flex.modes().iter().map(|m| format!("{:.2}", m.mass * m.stiffness)).collect();
    println!("m ω² per mode, N/m: {structural:?}");
    for (name, motions) in &couplings {
        let flow = held_at(&params, 10.0);
        let stiffness = jacobian(n, 1e-5, |q| lattice_push(&flex, motions, &flow, q, &zero));
        let damping = jacobian(n, 1e-3, |r| lattice_push(&flex, motions, &flow, &zero, r));
        let diagonal = |m: &[f64], digits: usize| -> Vec<String> {
            (0..n).map(|k| format!("{:+.*}", digits, m[k * n + k])).collect()
        };
        let fast = held_at(&params, 20.0);
        let wing = |count: usize| {
            let sub = flex.first_modes(count);
            let z = vec![0.0; count];
            let mut q = vec![0.0; count];
            for _ in 0..600 {
                let work = lattice_push(&sub, motions, &fast, &q, &z);
                let target: Vec<f64> =
                    (0..count).map(|k| work[k] / (sub.modes()[k].mass * sub.modes()[k].stiffness)).collect();
                q.iter_mut().zip(&target).for_each(|(q, t)| *q += 0.3 * (t - *q));
            }
            if q.iter().all(|x| x.is_finite() && x.abs() < 1.0) {
                format!("{:.1}°", wing_turn(&sub, &q))
            } else {
                "none".into()
            }
        };
        println!("{name}:");
        println!("  ∂Q/∂q at 10 m/s {:?}", diagonal(&stiffness, 3));
        println!("  ∂Q/∂q̇ at 10 m/s {:?}", diagonal(&damping, 5));
        println!("  a mode of the held dart grows from {:?} m/s", first_growth(&flex, &stiffness, &damping));
        println!("  wing turn in balance at 20 m/s: one mode {}, all modes {}", wing(1), wing(n));
    }
}

/// Task 4 of FX3: the trailing-edge tab of the dart (part 1) turned about
/// its fold line, each vortex whose control point lies on it turning with
/// it. Its hinge moment grows as it turns up, and the air drives its turn:
/// the vortex has its control point on the tab and its bound piece ahead of
/// the fold.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_hinge_moment_of_the_tab() {
    let (plane, flex) = dart();
    let params = AeroParams::default();
    let com = flex.structure().model().center_of_mass();
    let lattice = &flex.structure().model().lattices()[0];
    let part = &flex.structure().parts()[1];
    let [a, b] = part.fold().map(|e| e - com);
    let axis = (b - a).normalize();
    let axis = if axis.cross(part.tip() - com - a).y > 0.0 { axis } else { -axis };
    let hinge = ModeMotion { at_origin: -axis.cross(a), turn: axis };
    let on_tab =
        |v: &crate::lattice::KeptVortex| panels_under(&plane, &flex, v.control, v.normal).contains(&part.panels()[0]);
    let moving = |v: &crate::lattice::KeptVortex| vec![if on_tab(v) { hinge } else { ModeMotion::default() }];
    let motions = VortexMotions {
        control: lattice.vortices.iter().map(|piece| piece.vortices.iter().map(moving).collect()).collect(),
        arms: lattice
            .vortices
            .iter()
            .map(|piece| piece.vortices.iter().map(|v| vec![moving(v); v.arms.len()]).collect())
            .collect(),
    };
    let flow = held_at(&params, 10.0);
    let moment = |turn: f64, rate: f64| lattice_push(&flex, &motions, &flow, &[turn], &[rate])[0];
    let pieces: Vec<f64> = lattice
        .vortices
        .iter()
        .flat_map(|piece| piece.vortices.iter())
        .filter(|v| on_tab(v))
        .flat_map(|v| {
            let behind = |x: DVec3| (x - a).cross(axis).length() * (x - a).dot(axis.cross(DVec3::Y)).signum();
            [behind(v.control) * 1e3, behind(v.arms[0].point) * 1e3]
        })
        .collect();
    println!("tab vortices: control point, bound piece, mm from the fold: {pieces:.1?}");
    println!(
        "at 10 m/s: hinge moment {:+.2e} N·m, ∂M/∂δ {:+.2e} N·m/rad (tip up), ∂M/∂δ̇ {:+.2e} N·m·s",
        moment(0.0, 0.0),
        (moment(1e-4, 0.0) - moment(-1e-4, 0.0)) / 2e-4,
        (moment(0.0, 0.1) - moment(0.0, -0.1)) / 0.2
    );
}
