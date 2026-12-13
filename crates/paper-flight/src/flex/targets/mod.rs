//! The targets that the bending of the mesh is held against, and what they
//! are built on: the reference for bending with exact angles (D105) against
//! the elastica and the owner's measurements, and the owner's throws of a
//! blank sheet (`docs/flight/blank-sheet.md`). The tests here assert and run
//! with the crate's tests.
//!
//! The same sheets, darts and holds serve the experiments of `paper-lab`,
//! which reaches them through the feature `lab` (D131). The investigations
//! that print tables and assert nothing live there.
//!
//! - [`sheet`]: the heavy elastica of a sheet that hangs over a table's edge,
//!   which turns the owner's drop into the paper's `D`
//!   (`docs/flight/measurements.md`).
//! - [`hanging`]: the hanging sheet on the mesh with exact angles, against
//!   the elastica of a strip and of a plate.
//! - [`held`]: a sheet held at a corner and at an edge, with exact angles.
//! - [`coin`]: the owner's dart, where his coin lay and the holds of his
//!   hand.
//! - [`exact_coin`]: the coin on the wing with exact angles, against the
//!   owner's reading.
//! - [`thrown_sheet`]: the owner's throws of a blank sheet on 2026-12-12.

// Some of what the targets build is read only by the experiments of
// `paper-lab`, which see it with the feature `lab`.
#![cfg_attr(not(feature = "lab"), allow(dead_code))]
// Test code: its types are not printed, and a sheet is built by `new`.
#![allow(missing_debug_implementations, clippy::new_without_default)]

pub mod coin;
pub mod exact_coin;
pub mod hanging;
pub mod held;
pub mod sheet;
pub mod thrown_sheet;

use std::path::Path;
use std::sync::Arc;

use paper_fold::{Panel, Paper, PlaneGeometry, fold, parse_program, shape};
use paper_geom::{Angle, DMat2, DVec2, DVec3};

use super::air::{Bend, LatticeChanges, bent_load, closest_on_triangle};
use super::model::MeshModel;
use super::*;
use crate::aero::Flow;
use crate::structure::{FlightCondition, StiffnessParams, Structure};
use crate::surface::stack_gap;
use crate::{AeroParams, Environment, FlightModel, Simulation, ThrowParams};

pub const GRAVITY: f64 = 9.80665;

/// The wings: the parts that reach furthest from their fold lines, within
/// the rounding of a mirrored half.
pub fn wings(structure: &Structure) -> Vec<usize> {
    let parts = structure.parts();
    let longest = parts.iter().map(|p| p.length()).fold(0.0, f64::max);
    (0..parts.len()).filter(|&i| parts[i].length() > longest - 1e-9).collect()
}

/// Air of `speed` at `alpha` degrees from below the nose, the plane not
/// turning.
pub fn flow_at(params: &AeroParams, speed: f64, alpha: f64) -> Flow<'_> {
    let alpha = alpha.to_radians();
    Flow {
        air: DVec3::new(-alpha.cos(), alpha.sin(), 0.0) * speed,
        omega: DVec3::ZERO,
        density: 1.225,
        viscosity: 1.4607e-5,
        params,
    }
}

/// The air load of the build on the plane bent by `sizes`, standing.
pub fn load_at(flex: &FlexModel, flow: &Flow, sizes: &[f64]) -> air::Load {
    let rates = vec![0.0; sizes.len()];
    let bend = Bend { sizes, rates: &rates };
    bent_load(flex.air(), flow, bend, &LatticeChanges::new(flex.air(), flow, bend)).0
}

/// The largest angle between a triangle's normal at `x` and its normal in
/// the stiff shape, degrees.
pub fn largest_slope(mesh: &MeshModel, x: &[DVec3]) -> f64 {
    let rest = mesh.rest();
    let normal = |p: &[DVec3], t: &[usize; 3]| (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]).normalize();
    let slope = |t: &[usize; 3]| normal(x, t).angle_between(normal(&rest, t)).to_degrees();
    mesh.mesh.triangles.iter().map(|t| slope(&t.corners)).fold(0.0, f64::max)
}

/// The most threads [`on_many_cores`] takes: the machine that runs the
/// probes is shared.
pub const MOST_WORKERS: usize = 16;

/// `run` on each of `cases`, on up to [`MOST_WORKERS`] cores, the results
/// in the order of the cases: the balances of D105 take seconds each.
pub fn on_many_cores<T: Send, R: Send>(cases: Vec<T>, run: impl Fn(T) -> R + Sync) -> Vec<R> {
    use std::sync::Mutex;
    let count = cases.len();
    let queue = Mutex::new(cases.into_iter().enumerate());
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..count).map(|_| None).collect());
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let workers = cores.min(MOST_WORKERS).min(count.max(1));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().expect("no worker panicked").next();
                    let Some((index, case)) = next else { break };
                    let result = run(case);
                    results.lock().expect("no worker panicked")[index] = Some(result);
                }
            });
        }
    });
    results.into_inner().expect("no worker panicked").into_iter().map(|r| r.expect("every case ran")).collect()
}

pub fn preset(name: &str) -> PlaneGeometry {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../paper-fold/presets").join(format!("{name}.ron"));
    let program = parse_program(&std::fs::read_to_string(&path).expect("a preset")).expect("a program");
    shape(&fold(&program).expect("it folds"), &program.shape).expect("it shapes")
}

/// The flexible model of `plane` with the stiffness `params`.
pub fn flex_of(plane: &PlaneGeometry, params: StiffnessParams, layers: Layers) -> FlexModel {
    let model = FlightModel::new(plane).unwrap();
    let structure = Structure::new(plane, &model, params).unwrap();
    FlexModel::new(plane, structure, layers).unwrap()
}

pub const PRESETS: [&str; 8] =
    ["classic_dart", "front_four", "heavy_nosed", "nakamura_lock", "suzanne", "the_basic", "the_champ", "the_stable"];

/// A flat piece of a hand-made sheet: its corners on the paper, and where a
/// paper point lies in space.
pub fn piece(paper: &[[f64; 2]], place: impl Fn(DVec2) -> DVec3) -> Panel {
    let paper: Vec<DVec2> = paper.iter().map(|&p| DVec2::from_array(p)).collect();
    let outline = paper.iter().map(|&p| place(p)).collect();
    Panel::new(outline, paper, 0).expect("a panel")
}

/// The mesh of a hand-made plane, body frame equal to its plane frame.
pub fn mesh_of(panels: Vec<Panel>, params: &StiffnessParams, edge: f64) -> MeshModel {
    let plane = PlaneGeometry::new(Paper::A4_80, panels);
    MeshModel::new(&plane, DVec3::ZERO, params, Layers::Loose, edge).expect("a mesh")
}

/// Paper of one bending stiffness `d`, N·m, in every direction.
pub fn isotropic(d: f64) -> StiffnessParams {
    let modulus = d * 12.0 / Paper::A4_80.thickness.metres().powi(3);
    StiffnessParams { modulus_machine: modulus, modulus_cross: modulus, ..StiffnessParams::default() }
}

/// Every point of `mesh` for which `held` is true, held in all directions.
pub fn holding(mesh: &MeshModel, held: impl Fn(DVec3) -> bool) -> Vec<HeldAxes> {
    mesh.mesh.points.iter().map(|p| if held(p.rest) { HeldAxes::ALL } else { HeldAxes::default() }).collect()
}

/// The weight of every point, newtons, along `−y`.
pub fn weight(mesh: &MeshModel) -> Vec<DVec3> {
    mesh.mesh.points.iter().map(|p| DVec3::NEG_Y * (p.mass * GRAVITY)).collect()
}

/// A flat rectangle of 80 g/m² paper in the plane `y = 0`, with the bending
/// stiffness `d`, N·m, in every direction: `x` from `−table` to `overhang`,
/// `z` from 0 to `width`, metres. With a `table` above zero the part behind
/// `x = 0` is a panel of its own, so a row of mesh points lies on the line
/// `x = 0`; held with that panel, the sheet cannot turn there.
pub fn flat_sheet(table: f64, overhang: f64, width: f64, d: f64, edge: f64) -> MeshModel {
    let place = |p: DVec2| DVec3::new(p.x, 0.0, p.y);
    let rectangle = |from: f64, to: f64| piece(&[[from, 0.0], [to, 0.0], [to, width], [from, width]], place);
    let mut panels = vec![rectangle(0.0, overhang)];
    if table > 0.0 {
        panels.insert(0, rectangle(-table, 0.0));
    }
    mesh_of(panels, &isotropic(d), edge)
}

/// The sag of a strip `length` long under its own weight `q` N/m² with
/// bending stiffness `d`, the beam formula.
pub fn beam_sag(q: f64, length: f64, d: f64) -> f64 {
    q * length.powi(4) / (8.0 * d)
}

/// The flight model and the mesh of a preset with the default paper.
pub fn preset_mesh(name: &str, layers: Layers) -> (PlaneGeometry, FlightModel, Structure, MeshModel) {
    let plane = preset(name);
    let model = FlightModel::new(&plane).expect("a flight model");
    let structure = Structure::new(&plane, &model, StiffnessParams::default()).expect("a structure");
    let mesh = MeshModel::new(&plane, model.center_of_mass(), structure.params(), layers, MESH_EDGE).expect("a mesh");
    (plane, model, structure, mesh)
}

/// The air load on each surface of `model` in its glide at an angle of
/// attack of 5°.
pub fn glide(model: &FlightModel) -> Vec<crate::SurfaceLoad> {
    let (environment, aero) = (Environment::default(), AeroParams::default());
    let condition = FlightCondition::glide(model, Angle::from_degrees(5.0), &environment, &aero).expect("a glide");
    let throw = ThrowParams {
        speed: condition.speed,
        elevation: condition.flight_path,
        pitch_offset: condition.angle_of_attack,
        ..ThrowParams::default()
    };
    Simulation::new(model.clone(), throw, environment, aero).unwrap().surface_loads()
}

/// The surface `loads` spread over the points as a pressure that is linear
/// across each surface, as the stiffness check spreads it. Newtons per
/// point, body frame.
pub fn spread(
    plane: &PlaneGeometry,
    model: &FlightModel,
    mesh: &MeshModel,
    loads: &[crate::SurfaceLoad],
) -> Vec<DVec3> {
    let gap = stack_gap(plane.paper().thickness.metres());
    let surfaces = model.surfaces();
    let surface_of: Vec<Option<usize>> = mesh
        .frames
        .iter()
        .map(|f| surfaces.iter().position(|s| s.normal().dot(f.normal).abs() > 0.99996 && s.covers(f.centroid, gap)))
        .collect();
    let mut force = vec![DVec3::ZERO; mesh.mesh.points.len()];
    for (s, (surface, load)) in surfaces.iter().zip(loads).enumerate() {
        let axes = surface.axes();
        let local = |x: DVec3| DVec2::new((x - surface.centre()).dot(axes[0]), (x - surface.centre()).dot(axes[1]));
        let pieces: Vec<(usize, DVec2, f64)> = mesh
            .mesh
            .triangles
            .iter()
            .filter(|t| surface_of[t.panel] == Some(s))
            .flat_map(|t| t.corners.map(|c| (c, local(mesh.mesh.points[c].rest), t.area() / 3.0)))
            .collect();
        let area: f64 = pieces.iter().map(|p| p.2).sum();
        if area <= 0.0 {
            continue;
        }
        let centroid = pieces.iter().map(|p| p.1 * p.2).sum::<DVec2>() / area;
        let second = pieces.iter().fold(DMat2::ZERO, |m, p| {
            let d = p.1 - centroid;
            m + DMat2::from_cols(d * d.x, d * d.y) * p.2
        });
        let inverse = if second.determinant().abs() > 1e-30 { second.inverse() } else { DMat2::ZERO };
        let moment = load.torque - surface.centre().cross(load.force);
        let numbers = DVec3::new(load.force.dot(surface.normal()), -moment.dot(axes[1]), moment.dot(axes[0]));
        for &(point, xi, weight) in &pieces {
            let gradient = inverse * (xi - centroid);
            let per_unit = DVec3::new(1.0 / area - gradient.dot(centroid), gradient.x, gradient.y);
            force[point] += surface.normal() * (per_unit.dot(numbers) * weight);
        }
    }
    force
}
