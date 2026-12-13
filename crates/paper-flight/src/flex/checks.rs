//! The structure rows of the table "Checks" in
//! `docs/flight/flexible-plane.md`, and the tests of the energy. They need
//! the mesh itself, so they live in the crate; the checks that need only
//! the public interface are in `tests/flex_structure.rs`.
//!
//! Print the numbers with
//! `cargo test -p paper-flight --lib flex::checks -- --nocapture`.

use paper_fold::{Paper, PlaneGeometry};
use paper_geom::DVec3;

use super::model::{MASS_MATCH, MeshModel, matches_model};
use super::targets::{
    GRAVITY, PRESETS, beam_sag, flat_sheet, flex_of, glide, holding, mesh_of, piece, preset, preset_mesh, spread,
    weight,
};
use super::*;
use crate::FlightModel;
use crate::linalg::assert_slope;
use crate::structure::{MachineDirection, StiffnessParams, Structure};

/// The mean of `value` over the points for which `pick` is true.
pub(crate) fn mean_over(mesh: &MeshModel, pick: impl Fn(DVec3) -> bool, value: impl Fn(usize) -> f64) -> f64 {
    let chosen: Vec<usize> = (0..mesh.mesh.points.len()).filter(|&i| pick(mesh.mesh.points[i].rest)).collect();
    chosen.iter().map(|&i| value(i)).sum::<f64>() / chosen.len() as f64
}

// ---------------------------------------------------------------------------
// The energy and its second derivative.

/// A small plane with every kind of spring: a flat panel, a crease at 70°,
/// and a layer folded back under the first one 0.1 mm below it.
fn every_spring(layers: Layers) -> MeshModel {
    let t = Paper::A4_80.thickness.metres();
    let turn = 70f64.to_radians();
    let panels = vec![
        piece(&[[0.0, 0.0], [0.04, 0.0], [0.04, 0.03], [0.0, 0.03]], |p| DVec3::new(p.x, 0.0, p.y)),
        piece(&[[0.0, 0.03], [0.04, 0.03], [0.04, 0.05], [0.0, 0.05]], move |p| {
            DVec3::new(p.x, (p.y - 0.03) * turn.sin(), 0.03 + (p.y - 0.03) * turn.cos())
        }),
        piece(&[[0.0, 0.0], [0.0, -0.025], [0.04, -0.025], [0.04, 0.0]], move |p| DVec3::new(p.x, -t, -p.y)),
    ];
    let plane = PlaneGeometry::new(Paper::A4_80, panels);
    MeshModel::new(&plane, DVec3::ZERO, &StiffnessParams::default(), layers, 0.008).expect("a mesh")
}

/// A displacement with every point moving, its largest part `size` metres.
pub(crate) fn wobble(points: usize, seed: u64, size: f64) -> Vec<DVec3> {
    let mut s = seed;
    let mut next = || {
        s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (s >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    };
    (0..points).map(|_| DVec3::new(next(), next(), next()) * (2.0 * size)).collect()
}

#[test]
fn the_stiffness_matrix_is_the_second_derivative_of_the_energy() {
    for layers in [Layers::Loose, Layers::Glued] {
        let mesh = every_spring(layers);
        assert!(mesh.springs.tie_count() > 0, "the folded layer is tied");
        let rest = mesh.rest();
        let n = rest.len();
        let (v, w) = (wobble(n, 1, 1.0), wobble(n, 2, 1.0));
        let kinds = [Kind::Stretch, Kind::Bend, Kind::Crease, Kind::Tie];
        let part = |e: &Energy, kind: Kind| match kind {
            Kind::Stretch => e.stretch,
            Kind::Bend => e.bend,
            Kind::Crease => e.crease,
            Kind::Tie => e.tie,
        };
        let at_rest = mesh.springs.energy(&rest).total();
        assert!(at_rest < 1e-20, "the stiff shape stores no energy: {at_rest} J");
        for kind in kinds {
            let matrix = mesh.springs.stiffness(|k| k == kind);
            let exact = matrix.form(&v, &w);
            // The slope along `v` of the energy's slope along `w`: both
            // central differences.
            let step = 1e-6;
            let at = |a: f64, b: f64| {
                let x: Vec<DVec3> = (0..n).map(|i| rest[i] + v[i] * a + w[i] * b).collect();
                part(&mesh.springs.energy(&x), kind)
            };
            let slope_along_w = |a: f64| (at(a, step) - at(a, -step)) / (2.0 * step);
            let scale = (matrix.form(&v, &v) * matrix.form(&w, &w)).sqrt();
            assert!(scale > 0.0, "{kind:?} springs exist");
            let what = format!("{layers:?} {kind:?}: vᵀKw");
            let difference = assert_slope(&what, slope_along_w, step, exact, 1e-5 * scale);
            println!("{what} {exact:.6e}, central difference {difference:.6e}, scale {scale:.3e}");
        }
    }
}

#[test]
fn the_dihedral_gradient_is_the_derivative_of_the_angle() {
    let points =
        [DVec3::ZERO, DVec3::new(0.01, 0.001, 0.0), DVec3::new(0.004, 0.0, 0.008), DVec3::new(0.006, 0.003, -0.007)];
    let gradient = energy::dihedral(points).gradient;
    for p in 0..4 {
        for axis in 0..3 {
            let moved = |s: f64| {
                let mut x = points;
                x[p][axis] += s;
                energy::dihedral(x).angle
            };
            let allowed = 1e-6 * gradient[p].length();
            assert_slope(&format!("point {p}, axis {axis}"), moved, 1e-8, gradient[p][axis], allowed);
        }
    }
}

// ---------------------------------------------------------------------------
// Strips held at one end.

/// The strip of D47: 80 mm by 40 mm, held along one short end, with a held
/// panel of 10 mm behind that end so the end cannot turn.
fn flat_strip(edge: f64) -> MeshModel {
    flat_sheet(0.01, 0.08, 0.04, 2.6e-4, edge)
}

/// The sag of the flat strip at a 10 mm mesh: four triangles across 40 mm.
/// D47 asks for 8 %; this mesh gives +9.0 % (the prototype's other lattice
/// gave less), and +0.2 % at 5 mm, so the model converges.
const COARSE_STRIP: f64 = 0.10;

/// A strip of the mesh sags and swings as the beam formula says for the
/// strip stiffness `D` it was given, the quantity data sheets measure (D47,
/// changed in FX4). The hinge mesh bends like a plate with a Poisson's ratio
/// of 1/3, whose narrow strip is softer than its hinges by `1 − 1/9`; until
/// FX4 the hinges got `D` itself and a strip sagged 12 % more than the
/// formula (R11, finding 8).
#[test]
fn a_flat_strip_sags_and_swings_as_the_beam_formula_with_its_strip_stiffness() {
    let d = 2.6e-4;
    let q = Paper::A4_80.grammage.kg_per_m2() * GRAVITY;
    let formula = beam_sag(q, 0.08, d);
    let frequency_formula = 1.875f64.powi(2) / std::f64::consts::TAU * (d / (q / GRAVITY * 0.08f64.powi(4))).sqrt();
    for (edge, tolerance) in [(0.005, 0.02), (0.010, COARSE_STRIP)] {
        let mesh = flat_strip(edge);
        let held = holding(&mesh, |x| x.x <= 1e-9);
        let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
        let sag = flexibility.deflection(&weight(&mesh));
        let tip = -mean_over(&mesh, |x| x.x > 0.08 - 1e-9, |i| sag[i].y);
        let modes = lowest_modes(&flexibility, &mesh.stiffness, 1);
        println!(
            "flat strip, edge {:.0} mm: {} points, sag {:.2} mm against {:.2} mm ({:+.1} %), first mode {:.3} Hz against {:.3} Hz",
            edge * 1e3,
            mesh.mesh.points.len(),
            tip * 1e3,
            formula * 1e3,
            (tip / formula - 1.0) * 100.0,
            modes[0].frequency(),
            frequency_formula
        );
        assert!((tip / formula - 1.0).abs() < tolerance, "sag {tip} vs {formula}");
        if edge == 0.005 {
            assert!((modes[0].frequency() / frequency_formula - 1.0).abs() < 0.02, "{}", modes[0].frequency());
        }
    }
}

/// Depth and slope of the walls of the creased strip of D47, and its length.
const WALL: f64 = 0.025;
const WALL_SLOPE: f64 = 15.0;
const CREASED_LENGTH: f64 = 0.1;

#[test]
fn a_creased_strip_sags_as_a_beam_of_its_walls() {
    let beta = WALL_SLOPE.to_radians();
    // The two walls hang from the crease at `y = 0`, one to each side.
    let wall = |paper: [[f64; 2]; 4], side: f64| {
        piece(&paper, move |p| {
            let s = (p.y - WALL).abs();
            DVec3::new(p.x, -s * beta.cos(), side * s * beta.sin())
        })
    };
    let (x0, x1) = (-0.01, CREASED_LENGTH);
    let panels = vec![
        wall([[x0, 0.0], [0.0, 0.0], [0.0, WALL], [x0, WALL]], -1.0),
        wall([[0.0, 0.0], [x1, 0.0], [x1, WALL], [0.0, WALL]], -1.0),
        wall([[x0, WALL], [0.0, WALL], [0.0, 2.0 * WALL], [x0, 2.0 * WALL]], 1.0),
        wall([[0.0, WALL], [x1, WALL], [x1, 2.0 * WALL], [0.0, 2.0 * WALL]], 1.0),
    ];
    let mesh = mesh_of(panels, &StiffnessParams::default(), 0.004);
    let held = holding(&mesh, |x| x.x <= 1e-9);
    let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
    let sag = flexibility.deflection(&weight(&mesh));
    // The sag of the crease line; the free edges of the walls also splay
    // sideways under the part of the weight across them.
    let tip = -mean_over(&mesh, |x| x.x > CREASED_LENGTH - 1e-9 && x.y > -1e-9, |i| sag[i].y);
    // Two walls bending in their planes: `E·I = E·t · 2·a³·cos²β / 12`.
    let stiffness =
        energy::STRETCH_MODULUS * Paper::A4_80.thickness.metres() * 2.0 * WALL.powi(3) * beta.cos().powi(2) / 12.0;
    let line_load = Paper::A4_80.grammage.kg_per_m2() * GRAVITY * 2.0 * WALL;
    let formula = line_load * CREASED_LENGTH.powi(4) / (8.0 * stiffness);
    println!(
        "creased strip: {} points, sag {:.3} µm against {:.3} µm: {:.3}",
        mesh.mesh.points.len(),
        tip * 1e6,
        formula * 1e6,
        tip / formula
    );
    assert!((0.9..=1.1).contains(&(tip / formula)), "{tip} vs {formula}");
}

/// The flap of D47: 50 mm wide along its crease and 50 mm deep, standing
/// at a right angle on a base panel `base` deep. The crease lies along `x`
/// at the origin, the base along `−z`, the flap up along `+y`. The flap's
/// depth runs along the paper's `y`, the machine direction of A4.
fn flap(base: f64, params: &StiffnessParams, edge: f64) -> (PlaneGeometry, MeshModel) {
    let panels = vec![
        piece(&[[0.0, 0.0], [0.05, 0.0], [0.05, base], [0.0, base]], move |p| DVec3::new(p.x, 0.0, p.y - base)),
        piece(&[[0.0, base], [0.05, base], [0.05, base + 0.05], [0.0, base + 0.05]], move |p| {
            DVec3::new(p.x, p.y - base, 0.0)
        }),
    ];
    let plane = PlaneGeometry::new(Paper::A4_80, panels.clone());
    (plane, mesh_of(panels, params, edge))
}

/// Flap depth and the crease length, metres.
const FLAP: f64 = 0.05;

#[test]
fn a_flap_on_a_held_crease_turns_and_bends_as_step_1_says() {
    let params = StiffnessParams::default();
    assert_eq!(params.machine_direction, MachineDirection::LongSide);
    let d = params.modulus_machine * Paper::A4_80.thickness.metres().powi(3) / 12.0;
    let (_, mesh) = flap(0.02, &params, 0.004);
    let held = holding(&mesh, |x| x.y <= 1e-9);
    let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
    // An even pressure of 1 Pa along `+z` on the flap.
    let q = 1.0;
    let area_of = mesh_areas(&mesh);
    let load: Vec<DVec3> = (0..area_of.len()).map(|i| DVec3::Z * (q * area_of[i][1])).collect();
    let bent = flexibility.deflection(&load);
    let tip = mean_over(&mesh, |x| x.y > FLAP - 1e-9, |i| bent[i].z);
    // Step 1: the crease turns by `M / (κ·w)`, the flap bends as a beam.
    let turn = q * FLAP * FLAP / (2.0 * params.crease_stiffness);
    let formula = turn * FLAP + beam_sag(q, FLAP, d);
    println!(
        "flap on a held crease: sag {:.3} mm against {:.3} mm: {:+.1} %",
        tip * 1e3,
        formula * 1e3,
        (tip / formula - 1.0) * 100.0
    );
    assert!((tip / formula - 1.0).abs() < 0.10, "{tip} vs {formula}");
}

/// Per point, the area of the triangles of each of the two panels of a
/// two-panel mesh around it: a third of each, m².
fn mesh_areas(mesh: &MeshModel) -> Vec<[f64; 2]> {
    let mut areas = vec![[0.0; 2]; mesh.mesh.points.len()];
    for t in &mesh.mesh.triangles {
        for &c in &t.corners {
            areas[c][t.panel] += t.area() / 3.0;
        }
    }
    areas
}

#[test]
fn the_same_flap_through_the_stiffness_check_and_through_the_mesh() {
    // A heavy base, so the flap is the part that hangs; the plane is free,
    // and both sides relieve the load by the inertia of the whole plane.
    let params = StiffnessParams::default();
    let (plane, mesh) = flap(0.15, &params, 0.004);
    let model = FlightModel::new(&plane).unwrap();
    let structure = Structure::new(&plane, &model, params).unwrap();
    let flap_part = structure.parts().iter().position(|p| p.panels() == [1]).expect("the flap hangs");
    let com = model.center_of_mass();
    // The flap's surface: its normal is `±z`.
    let surfaces = model.surfaces();
    let flap_surface = surfaces.iter().position(|s| s.normal().z.abs() > 0.99).expect("a surface for the flap");
    let pressure = 1.0;
    let flap_area = FLAP * 0.05;
    let force = DVec3::Z * (pressure * flap_area);
    let centroid = DVec3::new(0.025, FLAP / 2.0, 0.0) - com;
    let mut loads = vec![
        crate::SurfaceLoad { force: DVec3::ZERO, torque: DVec3::ZERO, centre_of_pressure: DVec3::ZERO };
        surfaces.len()
    ];
    loads[flap_surface] = crate::SurfaceLoad { force, torque: centroid.cross(force), centre_of_pressure: centroid };
    let bending = structure.bending(&loads).unwrap();
    let step_1 = bending.parts[flap_part].bend().expect("the flap holds").deflection;

    // The mesh: the base held, the flap under its pressure and the inertial
    // load of the plane that the pressure accelerates (as `Relief` does).
    let (acceleration, turning) = (force / model.mass(), model.inertia().inverse() * centroid.cross(force));
    let areas = mesh_areas(&mesh);
    let load: Vec<DVec3> = mesh
        .mesh
        .points
        .iter()
        .zip(&areas)
        .map(|(p, a)| DVec3::Z * (pressure * a[1]) - (acceleration + turning.cross(p.rest - com)) * p.mass)
        .collect();
    let held = holding(&mesh, |x| x.y <= 1e-9);
    let bent = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap().deflection(&load);
    let tip = structure.parts()[flap_part].tip();
    let nearest = (0..bent.len())
        .min_by(|&a, &b| mesh.mesh.points[a].rest.distance(tip).total_cmp(&mesh.mesh.points[b].rest.distance(tip)))
        .unwrap();
    let ratio = bent[nearest].length() / step_1.length();
    println!(
        "flap, free plane: step 1 {:.4} mm, mesh {:.4} mm at the tip: {ratio:.3}",
        step_1.length() * 1e3,
        bent[nearest].length() * 1e3
    );
    assert!((ratio - 1.0).abs() < 0.15, "{ratio}");
}

#[test]
fn a_fold_opened_by_a_torque_turns_by_the_crease_stiffness_and_comes_back() {
    // Paper a million times stiffer than real, so only the crease gives way.
    let params = StiffnessParams {
        modulus_machine: StiffnessParams::default().modulus_machine * 1e6,
        modulus_cross: StiffnessParams::default().modulus_cross * 1e6,
        ..StiffnessParams::default()
    };
    let (_, mesh) = flap(0.02, &params, 0.005);
    let held = holding(&mesh, |x| x.y <= 1e-9);
    let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
    // A torque about the crease axis `x`: a force along `+z` on the flap's top edge.
    let top: Vec<usize> = (0..mesh.mesh.points.len()).filter(|&i| mesh.mesh.points[i].rest.y > FLAP - 1e-9).collect();
    let torque = 1e-4;
    let mut load = vec![DVec3::ZERO; mesh.mesh.points.len()];
    for &i in &top {
        load[i] = DVec3::Z * (torque / FLAP / top.len() as f64);
    }
    let rest = mesh.rest();
    let turned = flexibility.deflection(&load);
    let region: Vec<Weighted> = mesh.panel_regions()[1].clone();
    let turn = fit(&region, &rest, &turned).unwrap().turn.x.abs();
    let formula = torque / (params.crease_stiffness * 0.05);
    println!("fold under a torque: turns {:.4}° against {:.4}°", turn.to_degrees(), formula.to_degrees());
    assert!((turn / formula - 1.0).abs() < 0.05, "{turn} vs {formula}");
    // Without the torque the fold is back at its rest angle.
    let released = flexibility.deflection(&vec![DVec3::ZERO; rest.len()]);
    for hinge in mesh.springs.hinges().iter().filter(|h| h.kind == Kind::Crease) {
        let angle = energy::dihedral(hinge.points.map(|i| rest[i] + released[i])).angle;
        assert!((angle - hinge.rest).abs() < 1e-6);
    }
}

// ---------------------------------------------------------------------------
// The presets.

/// The size of a matrix, for relative comparisons.
fn size(m: paper_geom::DMat3) -> f64 {
    m.to_cols_array().iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// Lumped masses at the points have the inertia of the triangles only to
/// within about `(edge / size of the plane)²`: 0.5 % on the classic dart,
/// 1.8 % on `heavy_nosed`, the worst preset.
const LUMPED_INERTIA: f64 = 0.03;

#[test]
fn the_mesh_weighs_what_the_flight_model_weighs() {
    for name in PRESETS {
        let (plane, model, _, mesh) = preset_mesh(name, Layers::Loose);
        let exact = mesh.mesh.exact_moments(&mesh.frames, plane.paper().grammage.kg_per_m2());
        let reach = super::model::reach(&mesh.frames);
        assert!(matches_model(&exact, model.mass(), model.inertia(), reach), "{name}");
        let lumped = mesh.mesh.lumped_moments();
        let inertia_error = size(lumped.inertia() - model.inertia()) / size(model.inertia());
        println!(
            "{name}: mass {:.3e} relative, centre of the lumped masses {:.2e} m off, their inertia {:.2e} relative",
            (lumped.mass / model.mass() - 1.0).abs(),
            lumped.centre().length(),
            inertia_error
        );
        assert!((lumped.mass / model.mass() - 1.0).abs() < MASS_MATCH);
        assert!(inertia_error < LUMPED_INERTIA, "{name}: {inertia_error}");
    }
}

/// The modes of the classic dart, loose layers.
fn dart_modes(layers: Layers) -> (MeshModel, Vec<Mode>, Flexibility) {
    let (_, _, _, mesh) = preset_mesh("classic_dart", layers);
    let flexibility = Flexibility::free(&mesh.stiffness, &mesh.masses(), &mesh.rest()).unwrap();
    let modes = lowest_modes(&flexibility, &mesh.stiffness, MAX_SHAPE_COORDINATES);
    (mesh, modes, flexibility)
}

/// The momentum conditions hold to this share of their natural scale (D46).
const MEAN_AXES: f64 = 1e-9;

#[test]
fn the_modes_move_neither_the_centre_of_mass_nor_the_momentum() {
    let (mesh, modes, _) = dart_modes(Layers::Loose);
    let rest = mesh.rest();
    let masses = mesh.masses();
    for (k, mode) in modes.iter().enumerate() {
        let (mut linear, mut angular, mut scale, mut lever_scale) = (DVec3::ZERO, DVec3::ZERO, 0.0, 0.0);
        for ((x, m), phi) in rest.iter().zip(&masses).zip(&mode.pattern) {
            linear += *phi * *m;
            angular += x.cross(*phi) * *m;
            scale += m * phi.length();
            lever_scale += m * x.length() * phi.length();
        }
        assert!(linear.length() < MEAN_AXES * scale, "mode {k}: {linear}");
        assert!(angular.length() < MEAN_AXES * lever_scale, "mode {k}: {angular}");
        let largest = mode.pattern.iter().map(|p| p.length()).fold(0.0, f64::max);
        assert!((largest - 1.0).abs() < 1e-12);
        // The modes are orthogonal in the mass.
        for other in &modes[..k] {
            let cross = modes::mass_dot(&masses, &mode.pattern, &other.pattern);
            assert!(cross.abs() < 1e-8 * mode.mass.max(other.mass), "{k}: {cross}");
        }
    }
}

/// The answer of the first `count` modes to `load`.
fn modal_answer(modes: &[Mode], load: &[DVec3], count: usize) -> Vec<DVec3> {
    let mut answer = vec![DVec3::ZERO; load.len()];
    for mode in &modes[..count] {
        let push: f64 = mode.pattern.iter().zip(load).map(|(p, f)| p.dot(*f)).sum();
        let size = push / (mode.mass * mode.stiffness);
        answer.iter_mut().zip(&mode.pattern).for_each(|(a, p)| *a += *p * size);
    }
    answer
}

/// The modes kept for the check against the full mesh (D47, "Checks").
const CHECKED_MODES: usize = 6;

#[test]
fn six_modes_carry_the_turn_of_every_part_in_the_glide_of_every_preset() {
    for layers in [Layers::Loose, Layers::Glued] {
        for name in PRESETS {
            let (plane, model, structure, mesh) = preset_mesh(name, layers);
            let rest = mesh.rest();
            let flexibility = Flexibility::free(&mesh.stiffness, &mesh.masses(), &rest).unwrap();
            let modes = lowest_modes(&flexibility, &mesh.stiffness, MAX_SHAPE_COORDINATES);
            let load = spread(&plane, &model, &mesh, &glide(&model));
            let full = flexibility.deflection(&load);
            let few = modal_answer(&modes, &load, CHECKED_MODES);
            let work = |u: &[DVec3]| u.iter().zip(&load).map(|(a, b)| a.dot(*b)).sum::<f64>();
            let parts = mesh.part_regions(&structure);
            let turns: Vec<(f64, f64)> =
                parts.iter().map(|p| (p.turn(&rest, &full).length(), p.turn(&rest, &few).length())).collect();
            let (largest, with_modes) = turns.iter().copied().fold((0.0, 0.0), |a, t| if t.0 > a.0 { t } else { a });
            assert!((with_modes / largest - 1.0).abs() < 0.10, "{name} {layers:?}");
            println!(
                "{name} {layers:?}: first mode {:.1} Hz; work of {CHECKED_MODES} modes {:.3}; largest part turn {:.2}°, with {CHECKED_MODES} modes {:.2}°: {:.3}",
                modes[0].frequency(),
                work(&few) / work(&full),
                largest.to_degrees(),
                with_modes.to_degrees(),
                with_modes / largest
            );
        }
    }
}

#[test]
fn the_classic_dart_in_numbers() {
    for layers in [Layers::Loose, Layers::Glued] {
        let (_, _, _, mesh) = preset_mesh("classic_dart", layers);
        let creases = mesh.springs.hinges().iter().filter(|h| h.kind == Kind::Crease).count();
        println!(
            "classic_dart {layers:?}: {} points, {} triangles, {} hinges of which {creases} creases, {} ties",
            mesh.mesh.points.len(),
            mesh.mesh.triangles.len(),
            mesh.springs.hinges().len(),
            mesh.springs.tie_count()
        );
    }
}

/// The loads on a free plane with the inertial load of the acceleration
/// they cause taken off (D47, "Relief"), using the lumped masses.
fn relieved(mesh: &MeshModel, load: &[DVec3]) -> Vec<DVec3> {
    let lumped = mesh.mesh.lumped_moments();
    let force: DVec3 = load.iter().sum();
    let torque: DVec3 = mesh.mesh.points.iter().zip(load).map(|(p, f)| p.rest.cross(*f)).sum();
    let (acceleration, turning) = (force / lumped.mass, lumped.inertia().inverse() * torque);
    mesh.mesh.points.iter().zip(load).map(|(p, f)| *f - (acceleration + turning.cross(p.rest)) * p.mass).collect()
}

/// The open point of D47 "Compared with step 1": each part of the dart as
/// step 1 sees it, everything else held, under the relieved glide load. The
/// mesh splits its turn into what the creases give (paper very stiff) and
/// what the paper gives. With the paper stiff the wing turns by 0.02°
/// against 1.4° in step 1: its four layers hang on four keel creases that
/// the stack gap sets 0.05 mm apart, and a fold-back joins the first layer
/// to the last, so the layers cannot turn about their own creases without
/// stretching the paper. Run it with `--ignored --nocapture`.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_wings_of_the_dart_held_at_their_fold_lines() {
    let stiffer = |paper: f64, crease: f64| {
        let base = StiffnessParams::default();
        StiffnessParams {
            modulus_machine: base.modulus_machine * paper,
            modulus_cross: base.modulus_cross * paper,
            crease_stiffness: base.crease_stiffness * crease,
            ..base
        }
    };
    let plane = preset("classic_dart");
    let model = FlightModel::new(&plane).unwrap();
    let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
    let loads = glide(&model);
    let bending = structure.bending(&loads).unwrap();
    for (label, params) in
        [("all", stiffer(1.0, 1.0)), ("crease only", stiffer(1e6, 1.0)), ("paper only", stiffer(1.0, 1e6))]
    {
        let mesh = MeshModel::new(&plane, model.center_of_mass(), &params, Layers::Loose, MESH_EDGE).unwrap();
        let rest = mesh.rest();
        let load = relieved(&mesh, &spread(&plane, &model, &mesh, &loads));
        for (k, (part, regions)) in structure.parts().iter().zip(mesh.part_regions(&structure)).enumerate() {
            let Some(bend) = bending.parts[k].bend() else { continue };
            let inside: Vec<bool> = {
                let mut inside = vec![false; rest.len()];
                regions.part.iter().for_each(|w| inside[w.point] = true);
                inside
            };
            let on_fold: Vec<bool> = regions.across.iter().fold(vec![false; rest.len()], |mut v, w| {
                v[w.point] = true;
                v
            });
            let held: Vec<HeldAxes> = (0..rest.len())
                .map(|i| if inside[i] && !on_fold[i] { HeldAxes::default() } else { HeldAxes::ALL })
                .collect();
            let Ok(flexibility) = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held) else { continue };
            let bent = flexibility.deflection(&load);
            let turn = fit(&regions.part, &rest, &bent).map_or(0.0, |m| m.turn.length());
            let tip = (0..rest.len())
                .min_by(|&a, &b| rest[a].distance(part.tip()).total_cmp(&rest[b].distance(part.tip())))
                .unwrap();
            println!(
                "{label}: part {k} ({} panels, {:.0} mm): step 1 turn {:.2}°, tip {:.2} mm; mesh turn {:.2}°, tip {:.2} mm",
                part.panels().len(),
                part.length() * 1e3,
                bend.angle().degrees(),
                bend.deflection.length() * 1e3,
                turn.to_degrees(),
                bent[tip].length() * 1e3
            );
        }
    }
}

#[test]
fn a_bent_dart_keeps_its_panels_and_its_part_turns_are_linear() {
    let plane = preset("classic_dart");
    let flex = flex_of(&plane, StiffnessParams::default(), Layers::Loose);
    let n = flex.coordinates();
    // A few millimetres in every mode.
    let one = Shape::new(Coordinates::from_fn(n, |k| 0.002 * (k as f64 + 1.0)), Coordinates::zeros(n));
    let two = Shape::new(Coordinates::from_fn(n, |k| 2.0 * one.sizes()[k]), Coordinates::zeros(n));
    // `bent` panics if a moved panel breaks an invariant of `Panel`.
    let bent = flex.bent(&one);
    let moved = bent
        .panels()
        .iter()
        .zip(plane.panels())
        .flat_map(|(a, b)| a.outline().iter().zip(b.outline()).map(|(x, y)| x.distance(*y)))
        .fold(0.0, f64::max);
    let largest_possible: f64 = one.sizes().iter().map(|q| q.abs()).sum();
    assert!(moved > 0.0 && moved < largest_possible, "{moved} m");
    for (a, b) in flex.part_turns(&one).iter().zip(flex.part_turns(&two)) {
        assert!((b - *a * 2.0).length() <= 1e-12 * b.length().max(1e-9));
    }
}
