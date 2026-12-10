//! The measurements behind D60 and D61 (`docs/flight/flexible-plane.md`,
//! "How far the paper bends, checked"). They print and assert nothing. Run
//! them with
//! `cargo test --release -p paper-flight --lib flex::probe -- --ignored --nocapture --test-threads 1`.
//!
//! The classic dart, loose layers, held in a flow at 5°: how far its wings
//! turn by the number of modes, against the full mesh and step 1; the first
//! moments of a hard throw; and three ways to couple the air to the modes,
//! compared by their air stiffness, air damping and the speed from which a
//! mode of the held dart grows.

use std::sync::Arc;

use paper_geom::{Angle, DMat3, DQuat, DVec3};

use super::air::{Bend, ModeMotion, bent_load, closest_on_triangle, renew};
use super::checks::{preset, preset_mesh, spread};
use super::modes::symmetric_eigen;
use super::motion::Weighted;
use super::run::balance;
use super::*;
use crate::aero::Flow;
use crate::lattice::PaperMotion;
use crate::structure::{MemberState, StiffnessParams};
use crate::{AeroParams, Environment, FlightModel, Simulation, ThrowParams};

const GRAVITY: f64 = 9.80665;

fn dart() -> (PlaneGeometry, FlexModel) {
    dart_of(StiffnessParams::default())
}

fn dart_of(params: StiffnessParams) -> (PlaneGeometry, FlexModel) {
    let plane = preset("classic_dart");
    let model = FlightModel::new(&plane).unwrap();
    let structure = Structure::new(&plane, &model, params).unwrap();
    let flex = FlexModel::new(&plane, structure, Layers::Loose).unwrap();
    (plane, flex)
}

/// The crease stiffness of the literature (FX3): the wing turn of the held
/// dart in balance with all modes, with `κ` of the build (0.015 N), the
/// best value of the sources for 80 g/m² (0.025 N) and their upper end
/// (0.045 N); and the first mode's air mass as a share of its own mass.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_wing_turn_by_the_crease_stiffness() {
    let params = AeroParams::default();
    for crease in [0.015, 0.025, 0.045] {
        let (_, flex) = dart_of(StiffnessParams { crease_stiffness: crease, ..StiffnessParams::default() });
        let first = &flex.modes[0];
        let share = flex.air_mass[0] * 1.225 / first.mass;
        let turns: Vec<String> = [6.95, 10.0, 15.0, 20.0, 30.0]
            .into_iter()
            .map(|speed| {
                balance(&flex, &held_at(&params, speed))
                    .map_or("none".into(), |q| format!("{:.1}°", wing_turn(&flex, &q)))
            })
            .collect();
        println!(
            "κ {crease} N: first mode {:.1} Hz, in air {:.1} Hz (air mass {:.0} %); wing turn at 6.95, 10, 15, 20, 30 m/s {turns:?}",
            first.stiffness.sqrt() / std::f64::consts::TAU,
            (first.stiffness / (1.0 + share)).sqrt() / std::f64::consts::TAU,
            share * 100.0
        );
    }
}

/// The wings: the parts that reach furthest from their fold lines.
fn wings(flex: &FlexModel) -> Vec<usize> {
    let parts = flex.structure().parts();
    let longest = parts.iter().map(|p| p.length()).fold(0.0, f64::max);
    (0..parts.len()).filter(|&i| parts[i].length() == longest).collect()
}

/// The larger turn of the two wings, degrees.
fn wing_turn(flex: &FlexModel, sizes: &[f64]) -> f64 {
    let turns = flex.part_turns(&Shape::new(sizes.to_vec(), vec![0.0; sizes.len()]));
    wings(flex).iter().map(|&w| turns[w].length().to_degrees()).fold(0.0, f64::max)
}

/// D61: in how many throws of the presets the release finds no balance and
/// starts in the stiff shape. The throws of `table_of_the_presets` in
/// `tests/flex_flight.rs` and 25 and 30 m/s, loose layers.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_balance_at_release_of_every_preset_throw() {
    let (env, params) = (Environment::default(), AeroParams::default());
    let mut failed = Vec::new();
    let mut count = 0;
    for name in super::checks::PRESETS {
        let plane = preset(name);
        let model = FlightModel::new(&plane).unwrap();
        let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
        let flex = Arc::new(FlexModel::new(&plane, structure, Layers::Loose).unwrap());
        for speed in [5.0, 10.0, 15.0, 20.0, 25.0, 30.0] {
            for sloppy in [0.0, 3.0] {
                let throw = ThrowParams {
                    speed,
                    elevation: Angle::from_degrees(10.0),
                    yaw_offset: Angle::from_degrees(sloppy),
                    bank: Angle::from_degrees(sloppy),
                    ..ThrowParams::default()
                };
                let simulation = Simulation::flexible(flex.clone(), throw, env, params).unwrap();
                count += 1;
                if simulation.shape().is_some_and(|s| s.sizes().iter().all(|q| *q == 0.0)) {
                    failed.push(format!("{name} {speed} m/s {sloppy}°"));
                }
            }
        }
    }
    println!("no balance at the release in {} of {count} throws: {failed:?}", failed.len());
}

/// The owner's measurement (FX3): the dart held upside down, a coin of
/// 1 g on the lower side of wing 0, half-way along it, its centre 10 mm in
/// from the outer edge. Prints how far the outer edge there moves (the sag
/// per gram), for three crease stiffnesses and two grips: the fold line of
/// the wing held, and the keel pinched between two fingers (every point of
/// the keel walls more than 10 mm below the wing's fold line held).
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_sag_of_a_wing_under_a_coin() {
    for crease in [0.015, 0.025, 0.045] {
        let params = StiffnessParams { crease_stiffness: crease, ..StiffnessParams::default() };
        let plane = preset("classic_dart");
        let model = FlightModel::new(&plane).unwrap();
        let com = model.center_of_mass();
        let structure = Structure::new(&plane, &model, params).unwrap();
        let mesh = MeshModel::new(&plane, com, &params, Layers::Loose, super::MESH_EDGE).unwrap();
        let rest = mesh.rest();
        let part = &structure.parts()[0];
        let [a, b] = part.fold().map(|e| e - com);
        let tip = part.tip() - com;
        let middle = (a + b) / 2.0;
        let across = (tip - middle).normalize();
        let coin = tip - across * 0.010;
        let nearest =
            |x: DVec3| (0..rest.len()).min_by(|&i, &j| rest[i].distance(x).total_cmp(&rest[j].distance(x))).unwrap();
        let mut load = vec![DVec3::ZERO; rest.len()];
        load[nearest(coin)] = DVec3::Y * (1e-3 * GRAVITY);
        let edge = nearest(tip);
        let regions = &mesh.part_regions(&structure)[0];
        let in_wing = regions.part.iter().fold(vec![false; rest.len()], |mut v, w| {
            v[w.point] = true;
            v
        });
        let on_fold = regions.across.iter().fold(vec![false; rest.len()], |mut v, w| {
            v[w.point] = true;
            v
        });
        let fold_height = |x: f64| a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
        let grips: [(&str, Vec<Held>); 2] = [
            (
                "fold held",
                (0..rest.len()).map(|i| if in_wing[i] && !on_fold[i] { Held::default() } else { Held::ALL }).collect(),
            ),
            (
                "keel pinched",
                rest.iter()
                    .map(
                        |p| {
                            if p.z.abs() < 0.006 && p.y < fold_height(p.x) - 0.010 {
                                Held::ALL
                            } else {
                                Held::default()
                            }
                        },
                    )
                    .collect(),
            ),
        ];
        for (grip, held) in grips {
            let count = held.iter().filter(|h| **h == Held::ALL).count();
            let Ok(flexibility) = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held) else {
                println!("κ {crease} N, {grip}: not held");
                continue;
            };
            let bent = flexibility.deflection(&load);
            println!(
                "κ {crease} N, {grip} ({count} points held): lever {:.1} mm, edge moves {:.3} mm per gram (along y {:+.3})",
                (coin - middle).dot(across) * 1e3,
                bent[edge].length() * 1e3,
                bent[edge].y * 1e3
            );
        }
    }
}

/// Air of `speed` at 5° from below the nose, the plane not turning.
fn held_at(params: &AeroParams, speed: f64) -> Flow<'_> {
    let alpha = 5_f64.to_radians();
    Flow {
        air: DVec3::new(-alpha.cos(), alpha.sin(), 0.0) * speed,
        omega: DVec3::ZERO,
        density: 1.225,
        viscosity: 1.4607e-5,
        params,
    }
}

/// The air load of the build on the plane bent by `sizes`, standing.
fn load_at(flex: &FlexModel, flow: &Flow, sizes: &[f64]) -> air::Load {
    let rates = vec![0.0; sizes.len()];
    let bend = Bend { sizes, rates: &rates };
    bent_load(flex.air(), flow, bend, &renew(flex.air(), flow, bend)).0
}

/// Tasks 1 and 3 of FX3: the wing turn of the held dart, linear and in
/// balance with the air, with 1, 2, 4 and 8 modes, against the full mesh
/// (linear, loads spread as step 1 spreads them) and step 1.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_wing_turn_of_the_held_dart_by_the_number_of_modes() {
    let (plane, all) = dart();
    let params = AeroParams::default();
    let model = all.structure().model().clone();
    let weight = model.mass() * GRAVITY;
    let (_, _, structure, mesh) = preset_mesh("classic_dart", Layers::Loose);
    let rest = mesh.rest();
    let flexibility = Flexibility::free(&mesh.stiffness, &mesh.masses(), &rest).unwrap();
    let regions = mesh.part_regions(&structure);
    for speed in [6.95, 10.0, 15.0, 20.0, 30.0] {
        let flow = held_at(&params, speed);
        let throw = ThrowParams {
            speed,
            elevation: Angle::ZERO,
            pitch_offset: Angle::from_degrees(5.0),
            ..ThrowParams::default()
        };
        let loads = Simulation::new(model.clone(), throw, Environment::default(), params).unwrap().surface_loads();
        let full = flexibility.deflection(&spread(&plane, &model, &mesh, &loads));
        let mesh_turn =
            wings(&all).iter().map(|&w| regions[w].turn(&rest, &full).length().to_degrees()).fold(0.0, f64::max);
        let step_1 = structure.bending(&loads).ok().and_then(|b| match b.parts[wings(&all)[0]] {
            MemberState::Holds(bend) => Some(bend.angle().degrees()),
            _ => None,
        });
        let at_rest = load_at(&all, &flow, &[0.0; 8]).force.length() / weight;
        println!("{speed} m/s, load {at_rest:.2}: full mesh {mesh_turn:.1}°, step 1 {step_1:?}°");
        for count in [1, 2, 4, 8] {
            let flex = all.first_modes(count);
            let work = load_at(&flex, &flow, &vec![0.0; count]).work;
            let linear: Vec<f64> =
                (0..count).map(|k| work[k] / (flex.modes[k].mass * flex.modes[k].stiffness)).collect();
            let balanced = balance(&flex, &flow)
                .map(|q| (wing_turn(&flex, &q), load_at(&flex, &flow, &q).force.length() / weight));
            println!(
                "  {count} modes: linear {:.1}°, in balance {balanced:.2?} (turn °, load)",
                wing_turn(&flex, &linear)
            );
        }
    }
}

/// Task 5 of FX3: the first 0.4 s of the hard throw at 20 m/s, stiff, with
/// the first mode and with all modes: angle of attack, load, wing turn.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_first_moments_of_a_hard_throw() {
    let (_, all) = dart();
    let all = Arc::new(all);
    let one = Arc::new(all.first_modes(1));
    let model = all.structure().model().clone();
    let weight = model.mass() * GRAVITY;
    let throw = ThrowParams {
        speed: 20.0,
        elevation: Angle::from_degrees(10.0),
        pitch_offset: Angle::from_degrees(5.0),
        release_height: 1.8,
        ..ThrowParams::default()
    };
    let (env, params) = (Environment::default(), AeroParams::default());
    let runs = [
        ("stiff", Simulation::new(model, throw, env, params).unwrap(), None),
        ("1 mode", Simulation::flexible(one.clone(), throw, env, params).unwrap(), Some(one)),
        ("8 modes", Simulation::flexible(all.clone(), throw, env, params).unwrap(), Some(all)),
    ];
    for (name, mut simulation, flex) in runs {
        println!("-- {name}");
        for step in 0..=800 {
            if step % 10 == 0 {
                let state = simulation.state();
                let air = state.orientation.normalize().inverse() * -state.velocity;
                let force: DVec3 = simulation.surface_loads().iter().map(|l| l.force).sum();
                let wing = flex.as_ref().zip(simulation.shape()).map_or(0.0, |(f, s)| wing_turn(f, s.sizes()));
                println!(
                    "t {:.3} alpha {:+.1}° load {:.2} wing {wing:.1}°",
                    simulation.time(),
                    air.y.atan2(-air.x).to_degrees(),
                    force.length() / weight
                );
            }
            if simulation.advance().is_some() {
                break;
            }
        }
    }
}

/// How the paper under each vortex of the forward lattice moves per mode:
/// at its control point and under each of its pieces, per piece of the
/// band, per vortex, per mode.
struct VortexMotions {
    control: Vec<Vec<Vec<ModeMotion>>>,
    arms: Vec<Vec<Vec<Vec<ModeMotion>>>>,
}

/// Each vortex moves with its strip, as built (D60: without pitch).
fn with_strips(flex: &FlexModel) -> VortexMotions {
    let lattice = &flex.structure().model().lattices()[0];
    let strip = |v: &crate::lattice::KeptVortex| flex.footprints[0][v.strip].clone();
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
fn panels_under(plane: &PlaneGeometry, flex: &FlexModel, at: DVec3, normal: DVec3) -> Vec<usize> {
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
            return flex.footprints[0][v.strip].clone();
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
fn at_point(mesh: &MeshModel, modes: &[Mode], x: DVec3, normal: DVec3) -> Vec<ModeMotion> {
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
            .map(|piece| piece.vortices.iter().map(|v| at_point(mesh, &flex.modes, v.control, v.normal)).collect())
            .collect(),
        arms: lattice
            .vortices
            .iter()
            .map(|piece| {
                piece
                    .vortices
                    .iter()
                    .map(|v| v.arms.iter().map(|a| at_point(mesh, &flex.modes, a.point, a.normal)).collect())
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
fn lattice_push(flex: &FlexModel, motions: &VortexMotions, flow: &Flow, sizes: &[f64], rates: &[f64]) -> Vec<f64> {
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
fn jacobian(n: usize, step: f64, push: impl Fn(&[f64]) -> Vec<f64>) -> Vec<f64> {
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
fn first_growth(flex: &FlexModel, stiffness: &[f64], damping: &[f64]) -> Option<f64> {
    let n = flex.coordinates();
    let mut mass: Vec<f64> = flex.air_mass.iter().map(|a| a * 1.225).collect();
    for k in 0..n {
        mass[k * n + k] += flex.modes[k].mass;
    }
    let (values, vectors) = symmetric_eigen(&mass, n);
    let inverse: Vec<f64> = (0..n * n)
        .map(|e| (0..n).map(|m| vectors[(e / n) * n + m] * vectors[(e % n) * n + m] / values[m]).sum())
        .collect();
    let size = |q: &[f64]| q.iter().zip(&flex.modes).map(|(q, m)| (q * m.stiffness.sqrt()).powi(2)).sum::<f64>().sqrt();
    (4..=80).map(|half| half as f64 / 2.0).find(|&speed| {
        let scale = speed / 10.0;
        let rate = |q: &[f64], v: &[f64]| -> Vec<f64> {
            let force: Vec<f64> = (0..n)
                .map(|k| {
                    let mode = &flex.modes[k];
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
    let structural: Vec<String> = flex.modes.iter().map(|m| format!("{:.2}", m.mass * m.stiffness)).collect();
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
                    (0..count).map(|k| work[k] / (sub.modes[k].mass * sub.modes[k].stiffness)).collect();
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
