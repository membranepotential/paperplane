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

use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DMat3, DQuat, DVec3};

use super::air::{Bend, ModeMotion, bent_load, closest_on_triangle, renew};
use super::checks::{preset, preset_mesh, spread};
use super::model::MeshModel;
use super::motion::Weighted;
use super::run::balance;
use super::*;
use crate::aero::Flow;
use crate::lattice::PaperMotion;
use crate::linalg::symmetric_eigen;
use crate::structure::{MemberState, StiffnessParams, Structure};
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
    let turns = flex.part_turns(&Shape::new(Coordinates::from_slice(sizes), Coordinates::zeros(sizes.len())));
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
                if simulation.release_shape() == Some(super::ReleaseShape::Unsettled) {
                    failed.push(format!("{name} {speed} m/s {sloppy}°"));
                }
            }
        }
    }
    println!("no balance at the release in {} of {count} throws: {failed:?}", failed.len());
}

// ---------------------------------------------------------------------------
// The owner's measurement (FX4, `flexible-plane.md`, "The owner's
// measurement"): the classic dart upside down, its keel clamped between two
// rulers, a coin on wing 0, the drop of the wing's outer edge read beside
// it. Upside down, the weight of the coin pushes the wing along the body's
// `+y`, the way lift pushes it in flight.

/// The coin's centre lies this far in from the outer edge, metres (step 6).
const COIN_IN: f64 = 0.010;

/// Radius of a 1-cent euro coin, 16.25 mm across, metres.
const ONE_CENT_RADIUS: f64 = 0.008125;

/// The places of the owner's measurement on one wing of the dart, body
/// frame. Every place lies on the paper of the wing.
#[derive(Debug, Clone, Copy)]
struct CoinPlaces {
    /// On the wing fold, a given distance in front of its rear end.
    fold: DVec3,
    /// Unit vector in the wing's plane, square to the fold, outward.
    across: DVec3,
    /// Where the line from `fold` along `across` leaves the paper of the
    /// wing: the point whose drop is read.
    edge: DVec3,
    /// The centre of the coin, [`COIN_IN`] from `edge` toward the fold.
    coin: DVec3,
}

impl CoinPlaces {
    /// Distance of the coin's centre from the fold, metres: its lever.
    fn coin_lever(&self) -> f64 {
        (self.coin - self.fold).dot(self.across)
    }

    /// Distance of the reading point from the fold, metres.
    fn edge_lever(&self) -> f64 {
        (self.edge - self.fold).dot(self.across)
    }
}

/// The paper of one wing (a part of the stiffness check): the outlines of
/// its panels, body frame.
struct WingPaper {
    panels: Vec<usize>,
    outlines: Vec<Vec<DVec3>>,
    /// The ends of its fold line, body frame: the rear end first.
    fold: [DVec3; 2],
    /// The point of the wing furthest from its fold line, body frame.
    tip: DVec3,
}

/// A point closer than this to the plane of a panel lies in it, metres: the
/// layers of a wing lie a few hundredths of a millimetre apart, and the
/// fold line runs between them.
const IN_PLANE: f64 = 3e-4;

impl WingPaper {
    fn new(plane: &PlaneGeometry, structure: &Structure, wing: usize) -> WingPaper {
        let com = structure.model().center_of_mass();
        let part = &structure.parts()[wing];
        let outlines =
            part.panels().iter().map(|&p| plane.panels()[p].outline().iter().map(|&c| c - com).collect()).collect();
        // The plane frame's `x` points to the nose (D9): the rear end of the
        // fold has the smaller `x`.
        let [a, b] = part.fold().map(|e| e - com);
        let fold = if a.x < b.x { [a, b] } else { [b, a] };
        WingPaper { panels: part.panels().to_vec(), outlines, fold, tip: part.tip() - com }
    }

    /// Whether `x` lies on a panel of the wing, at least `margin` metres
    /// inside its outline (a negative margin reaches outside).
    fn holds(&self, x: DVec3, margin: f64) -> bool {
        self.outlines.iter().any(|outline| {
            let n = (outline[1] - outline[0]).cross(outline[2] - outline[0]).normalize();
            let count = outline.len();
            let sides =
                (0..count).map(|i| n.cross((outline[(i + 1) % count] - outline[i]).normalize()).dot(x - outline[i]));
            let sides: Vec<f64> = sides.collect();
            // Counter-clockwise outlines put the inside on the left.
            let inside = sides.iter().all(|s| *s >= margin) || sides.iter().all(|s| *s <= -margin);
            (x - outline[0]).dot(n).abs() <= IN_PLANE && inside
        })
    }

    /// The places of the steps with the line across the fold `from_tail`
    /// metres in front of the fold's rear end. Panics if a place is not on
    /// the paper of the wing: the measurement must read and load paper.
    fn places(&self, from_tail: f64) -> CoinPlaces {
        let [rear, front] = self.fold;
        let axis = (front - rear).normalize();
        let fold = rear + axis * from_tail;
        let outward = self.tip - fold;
        let across = (outward - axis * outward.dot(axis)).normalize();
        // Walk out along the line in steps of 0.02 mm until the paper ends,
        // from 1 mm out: the layers' fold lines lie up to 0.4 mm apart.
        let step = 2e-5;
        let last = (50..5000).take_while(|&i| self.holds(fold + across * (i as f64 * step), -1e-9)).last();
        let edge = fold + across * (last.expect("the line starts on the wing") as f64 * step);
        let coin = edge - across * COIN_IN;
        assert!(
            self.holds(coin, ONE_CENT_RADIUS.min(COIN_IN) - 1e-4),
            "the coin {coin} lies on the wing; the edge lies {} mm from the fold",
            (edge - fold).length() * 1e3
        );
        assert!(self.holds(edge, -1e-6) && !self.holds(edge + across * 5e-4, -1e-9), "{edge} is on the edge");
        CoinPlaces { fold, across, edge, coin }
    }

    /// The mesh points around `x` on the wing's own triangles, with the
    /// weights that interpolate there.
    fn under(&self, mesh: &MeshModel, x: DVec3) -> [(usize, f64); 3] {
        let rest = mesh.rest();
        let (triangle, weights) = mesh
            .mesh
            .triangles
            .iter()
            .filter(|t| self.panels.contains(&t.panel))
            .map(|t| {
                let corners = t.corners.map(|i| rest[i]);
                let w = closest_on_triangle(x, corners);
                ((corners[0] * w[0] + corners[1] * w[1] + corners[2] * w[2]).distance(x), t, w)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(distance, t, w)| {
                assert!(distance < IN_PLANE, "{x} lies {distance} m from the mesh of the wing");
                (t, w)
            })
            .expect("the wing has triangles");
        std::array::from_fn(|i| (triangle.corners[i], weights[i]))
    }
}

/// How the dart is held: points of the mesh held still, body frame.
#[derive(Debug, Clone, Copy)]
enum Grip {
    /// Both walls of the keel clamped between two rulers whose edge lies
    /// `free` metres from the wing folds, along the whole keel; `depth`
    /// metres of ruler below that edge (`f64::INFINITY`: all of the keel).
    Rulers { free: f64, depth: f64 },
    /// Clamped as `Rulers` only where the keel lies within `half` metres of
    /// each of the body `x` values in `at`: binder clips without rulers.
    Clips { free: f64, at: [f64; 2], half: f64 },
    /// Both walls clamped between two rulers laid along the keel's bottom
    /// edge (the centre fold), `depth` metres of keel above that edge, where
    /// the keel is at least `depth + clear` deep: the rulers stay `clear`
    /// metres off the wings. The keel walls between rulers and wings give.
    Bottom { depth: f64, clear: f64 },
    /// Right side up, the outer edges of both wings resting on two rulers,
    /// from `from` metres behind the nose to the end of the straight edge:
    /// the dart hangs between them as it hangs from its wings in flight.
    Edges { from: f64 },
}

impl Grip {
    const STEPS: Grip = Grip::Rulers { free: 0.002, depth: f64::INFINITY };

    fn held(self, mesh: &MeshModel, wing: &WingPaper, other: Option<&WingPaper>) -> Vec<Held> {
        let [rear, front] = wing.fold;
        let fold_height = |x: f64| rear.y + (front.y - rear.y) * ((x - rear.x) / (front.x - rear.x)).clamp(0.0, 1.0);
        // The keel walls lie within 0.4 mm of the middle plane `z = 0`.
        let in_keel = |p: DVec3, free: f64, depth: f64| {
            let below = fold_height(p.x) - p.y;
            p.z.abs() < 0.006 && below > free && below <= free + depth
        };
        let rest = mesh.rest();
        // The keel's bottom edge runs from the nose (the front end of the
        // wing fold) to its lowest point, at the tail.
        let lowest = rest.iter().filter(|p| p.z.abs() < 0.006).min_by(|a, b| a.y.total_cmp(&b.y)).copied();
        let lowest = lowest.expect("a keel");
        let keel_depth =
            |x: f64| fold_height(x) - (front.y + (lowest.y - front.y) * (x - front.x) / (lowest.x - front.x));
        rest.iter()
            .map(|&p| {
                let held = match self {
                    Grip::Rulers { free, depth } => in_keel(p, free, depth),
                    Grip::Clips { free, at, half } => {
                        in_keel(p, free, f64::INFINITY) && at.iter().any(|x| (p.x - x).abs() <= half)
                    }
                    Grip::Edges { from } => {
                        // On the outer edge of the wing's paper: paper here,
                        // none half a millimetre further out; ahead of the
                        // kink where the edge turns into the trailing edge.
                        let on_edge = |w: &WingPaper| {
                            let axis = (w.fold[1] - w.fold[0]).normalize();
                            let out = w.tip - w.fold[0];
                            let out = (out - axis * out.dot(axis)).normalize();
                            let behind_nose = (w.fold[1] - p).dot(axis);
                            let kink = (w.fold[1] - w.tip).dot(axis);
                            w.holds(p, -1e-4)
                                && !w.holds(p + out * 5e-4, -1e-9)
                                && behind_nose > from
                                && behind_nose < kink - 0.002
                        };
                        on_edge(wing) || other.is_some_and(on_edge)
                    }
                    Grip::Bottom { depth, clear } => {
                        let free = keel_depth(p.x) - depth;
                        free >= clear && in_keel(p, free, f64::INFINITY)
                    }
                };
                if held { Held::ALL } else { Held::default() }
            })
            .collect()
    }
}

/// The drop of `read`, metres along the body's `+y`, under a coin of 1 g on
/// each of `coins`, the dart held as `held`.
fn sag_per_gram(
    mesh: &MeshModel,
    flexibility: &Flexibility,
    wings: &[&WingPaper],
    coins: &[DVec3],
    read: (usize, DVec3),
) -> f64 {
    let mut load = vec![DVec3::ZERO; mesh.mesh.points.len()];
    for (wing, coin) in wings.iter().zip(coins) {
        for (point, weight) in wing.under(mesh, *coin) {
            load[point] += DVec3::Y * (1e-3 * GRAVITY * weight);
        }
    }
    let bent = flexibility.deflection(&load);
    wings[read.0].under(mesh, read.1).iter().map(|(point, weight)| bent[*point].y * weight).sum()
}

/// The steps' line across the wing lies this far in front of the rear end
/// of the wing fold: half of its 302.8 mm, metres.
const STEPS_FROM_TAIL: f64 = 0.151;

/// The mesh edge for the owner's measurement, metres. The sag under the
/// coin has converged there: a 3 mm mesh changes it by less than 1 %. The
/// flight's mesh of [`MESH_EDGE`](super::MESH_EDGE) (12 mm) sags 24 % more.
const OWNER_MESH_EDGE: f64 = 0.004;

/// The places of the owner's measurement lie on the paper of the dart's
/// wing where the steps put them. Half-way along the 302.8 mm wing fold,
/// which runs from the nose at 11.25° to the centre fold, the wing is
/// `151.4 mm · tan 11.25°` = 30.1 mm wide; the coin lies 20.1 mm from the
/// fold and inside the wing with its whole rim. FX3's probe put the coin and
/// the reading point 43.6 mm from the fold, off the paper of that line
/// (R11, finding 1).
#[test]
fn the_places_of_the_owners_measurement_lie_on_the_wing() {
    let plane = preset("classic_dart");
    let model = FlightModel::new(&plane).unwrap();
    let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
    let wing = WingPaper::new(&plane, &structure, 0);
    let [rear, front] = wing.fold;
    let length = rear.distance(front);
    assert!((length - 0.297 / 11.25f64.to_radians().cos()).abs() < 1e-3, "fold {length} m");
    let places = wing.places(STEPS_FROM_TAIL);
    let width = (length - STEPS_FROM_TAIL) * 11.25f64.to_radians().tan();
    println!(
        "edge {:.2} mm from the fold (closed form {:.2} mm), coin {:.2} mm",
        places.edge_lever() * 1e3,
        width * 1e3,
        places.coin_lever() * 1e3
    );
    assert!((places.edge_lever() - width).abs() < 5e-4);
    assert!((places.coin_lever() - (width - COIN_IN)).abs() < 5e-4);
    assert!(wing.holds(places.coin + places.across * ONE_CENT_RADIUS, -1e-9), "the coin's rim lies on the wing");
    // FX3's places: 10 mm in from the part's tip, straight across the
    // middle of the fold; the tip lies 53.6 mm out, where the wing is widest.
    let com = model.center_of_mass();
    let tip = structure.parts()[0].tip() - com;
    assert!(!wing.holds(tip - places.across * COIN_IN, 1e-4), "FX3's coin lies beyond the edge");
}

/// The owner's measurement in the model (FX4): sag per gram at the steps'
/// places, by crease stiffness `κ` and paper stiffness `D`; how much the
/// grip and a misplaced coin change it; and the candidates for a sharper
/// measurement: a coin on each wing, lines nearer the tail where the wing
/// is wider, the keel walls left free for 10 mm, the keel clamped along its
/// bottom edge, and the dart hung by its wing edges with a weight on the
/// keel.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_sag_of_a_wing_under_a_coin() {
    let plane = preset("classic_dart");
    let base = StiffnessParams::default();
    let bottom = Grip::Bottom { depth: 0.010, clear: 0.005 };
    const TEN_FREE: Grip = Grip::Rulers { free: 0.010, depth: f64::INFINITY };
    let grips = [
        ("rulers, 2 mm free (steps)", Grip::STEPS),
        ("rulers, 1 mm free", Grip::Rulers { free: 0.001, depth: f64::INFINITY }),
        ("rulers, 3 mm free", Grip::Rulers { free: 0.003, depth: f64::INFINITY }),
        ("rulers, 5 mm free", Grip::Rulers { free: 0.005, depth: f64::INFINITY }),
        ("rulers, 10 mm free", TEN_FREE),
        ("rulers, 15 mm free", Grip::Rulers { free: 0.015, depth: f64::INFINITY }),
        ("rulers 25 mm wide, 2 mm free", Grip::Rulers { free: 0.002, depth: 0.025 }),
        ("two clips 30 mm wide, 2 mm free", Grip::Clips { free: 0.002, at: [-0.04, 0.06], half: 0.015 }),
        ("rulers along the keel's bottom, 10 mm", bottom),
    ];
    let build_with = |crease: f64, stiffer: f64, edge: f64| {
        let params = StiffnessParams {
            crease_stiffness: crease,
            modulus_machine: base.modulus_machine * stiffer,
            modulus_cross: base.modulus_cross * stiffer,
            ..base
        };
        let model = FlightModel::new(&plane).unwrap();
        let structure = Structure::new(&plane, &model, params).unwrap();
        let mesh = MeshModel::new(&plane, model.center_of_mass(), &params, Layers::Loose, edge).unwrap();
        let wings = [WingPaper::new(&plane, &structure, 0), WingPaper::new(&plane, &structure, 2)];
        (mesh, wings)
    };
    let build = |crease: f64, stiffer: f64| build_with(crease, stiffer, OWNER_MESH_EDGE);
    // One coin on wing 0, or one on each wing, the line across `from_tail`
    // in front of the rear end of the fold; the drop of wing 0's edge.
    let sag = |mesh: &MeshModel, wings: &[WingPaper; 2], flexibility: &Flexibility, from_tail: f64, both: bool| {
        let [left, right] = wings;
        let (places, mirror) = (left.places(from_tail), right.places(from_tail));
        let coins = [places.coin, mirror.coin];
        let count = if both { 2 } else { 1 };
        sag_per_gram(mesh, flexibility, &[left, right][..count], &coins[..count], (0, places.edge))
    };

    println!("-- the mesh: the steps, D as built, sag per gram by mesh edge 12 / 8 / 6 / 4 / 3 mm");
    for crease in [0.015, 0.025, 0.045] {
        let sags: Vec<String> = [0.012, 0.008, 0.006, 0.004, 0.003]
            .map(|edge| {
                let (mesh, wings) = build_with(crease, 1.0, edge);
                let held = Grip::STEPS.held(&mesh, &wings[0], None);
                let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
                format!("{:.3}", sag(&mesh, &wings, &flexibility, STEPS_FROM_TAIL, false) * 1e3)
            })
            .into();
        println!("κ {crease} N: {} mm/g", sags.join(" / "));
    }
    println!("-- the grip and the places, κ 0.015 N, D as built, the steps' line");
    let (mesh, wings) = build(0.015, 1.0);
    for (name, grip) in grips {
        let held = grip.held(&mesh, &wings[0], Some(&wings[1]));
        let count = held.iter().filter(|h| **h == Held::ALL).count();
        let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
        let places = wings[0].places(STEPS_FROM_TAIL);
        let at = |from_tail: f64, inward: f64| {
            let moved = wings[0].places(from_tail);
            sag_per_gram(&mesh, &flexibility, &[&wings[0]], &[moved.coin - moved.across * inward], (0, moved.edge))
        };
        println!(
            "{name} ({count} points held): coin {:.1} mm, edge {:.1} mm from the fold: {:.3} mm/g, both wings {:.3}; line 3 mm ahead/behind {:.3}/{:.3}; coin 1 mm in/out {:.3}/{:.3}; read 5 mm toward the nose {:.3}",
            places.coin_lever() * 1e3,
            places.edge_lever() * 1e3,
            at(STEPS_FROM_TAIL, 0.0) * 1e3,
            sag(&mesh, &wings, &flexibility, STEPS_FROM_TAIL, true) * 1e3,
            at(STEPS_FROM_TAIL + 0.003, 0.0) * 1e3,
            at(STEPS_FROM_TAIL - 0.003, 0.0) * 1e3,
            at(STEPS_FROM_TAIL, 0.001) * 1e3,
            at(STEPS_FROM_TAIL, -0.001) * 1e3,
            sag_per_gram(
                &mesh,
                &flexibility,
                &[&wings[0]],
                &[places.coin],
                (0, wings[0].places(STEPS_FROM_TAIL + 0.005).edge)
            ) * 1e3,
        );
    }

    println!("-- by κ and D: sag per gram of wing 0's edge, mm/g");
    println!(
        "κ N | D × | steps (151 mm) | steps, a coin on each wing | steps at 106 mm | steps at 34 mm | 10 mm free | keel bottom, one coin | keel bottom, a coin on each wing"
    );
    for crease in [0.015, 0.025, 0.045] {
        for stiffer in [0.8, 1.0, 1.25] {
            let (mesh, wings) = build(crease, stiffer);
            let flexibility = |grip: Grip| {
                Flexibility::held(&mesh.stiffness, &mesh.masses(), &grip.held(&mesh, &wings[0], Some(&wings[1])))
                    .unwrap()
            };
            let (steps, ten, keel) = (flexibility(Grip::STEPS), flexibility(TEN_FREE), flexibility(bottom));
            println!(
                "{crease} | {stiffer} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3}",
                sag(&mesh, &wings, &steps, STEPS_FROM_TAIL, false) * 1e3,
                sag(&mesh, &wings, &steps, STEPS_FROM_TAIL, true) * 1e3,
                sag(&mesh, &wings, &steps, 0.106, false) * 1e3,
                sag(&mesh, &wings, &steps, 0.034, false) * 1e3,
                sag(&mesh, &wings, &ten, STEPS_FROM_TAIL, false) * 1e3,
                sag(&mesh, &wings, &keel, STEPS_FROM_TAIL, false) * 1e3,
                sag(&mesh, &wings, &keel, STEPS_FROM_TAIL, true) * 1e3,
            );
        }
    }

    println!(
        "-- right side up, wing edges on two rulers from 60 mm behind the nose, 1 g hung on the keel's bottom under the centre of mass: drop, mm/g"
    );
    println!("κ N | D × | points held | keel bottom | wing folds there");
    for crease in [0.015, 0.025, 0.045] {
        for stiffer in [0.8, 1.0, 1.25] {
            let (mesh, wings) = build(crease, stiffer);
            let held = Grip::Edges { from: 0.060 }.held(&mesh, &wings[0], Some(&wings[1]));
            let count = held.iter().filter(|h| **h == Held::ALL).count();
            let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
            let rest = mesh.rest();
            // The keel's lowest point within 6 mm of the centre of mass along
            // `x`, and the wing fold's points there.
            let keel = (0..rest.len()).filter(|&i| rest[i].z.abs() < 0.006 && rest[i].x.abs() < 0.006);
            let hook = keel.min_by(|&a, &b| rest[a].y.total_cmp(&rest[b].y)).unwrap();
            let mut load = vec![DVec3::ZERO; rest.len()];
            load[hook] = DVec3::NEG_Y * (1e-3 * GRAVITY);
            let bent = flexibility.deflection(&load);
            let fold_y = wings[0].fold[0].y;
            let folds: Vec<usize> = (0..rest.len())
                .filter(|&i| rest[i].x.abs() < 0.006 && (rest[i].y - fold_y).abs() < 1e-3 && rest[i].z.abs() < 0.002)
                .collect();
            let fold_drop = -folds.iter().map(|&i| bent[i].y).sum::<f64>() / folds.len() as f64;
            println!("{crease} | {stiffer} | {count} | {:.3} | {:.3}", -bent[hook].y * 1e3, fold_drop * 1e3);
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

// ---------------------------------------------------------------------------
// Part 3 of FX4: a chordwise correction of thin aerofoil theory per strip,
// evaluated offline. The lattice sees no bending inside a strip's chord
// (D60); this adds what 2D thin aerofoil theory says that bending does.

/// Panels of the 2D lattice along a chord: the review of R11 found a tab of
/// 15 % of the chord within 1 % of thin aerofoil theory from 200 panels and
/// within 6 % from 20.
const CHORD_PANELS: usize = 60;

/// The 2D lumped-vortex lattice of a chord of unit length with
/// [`CHORD_PANELS`] panels (vortex at the quarter, control point at the
/// three quarters of each): the inverse of the downwash matrix, so that
/// `Γ_j = Σ_i inverse[j][i] · v_i` for the normal inflow `v_i` at the
/// control points, per unit chord.
fn chord_lattice() -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    use std::f64::consts::PI;
    let n = CHORD_PANELS;
    let h = 1.0 / n as f64;
    let vortex: Vec<f64> = (0..n).map(|j| (j as f64 + 0.25) * h).collect();
    let control: Vec<f64> = (0..n).map(|i| (i as f64 + 0.75) * h).collect();
    // Downwash at control point i of a unit vortex at j.
    let mut a = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            a[i * n + j] = 1.0 / (2.0 * PI * (control[i] - vortex[j]));
        }
    }
    (invert(a, n), vortex, control)
}

/// The inverse of a square matrix, row-major, column by column through the
/// factors of the lattice (D48).
fn invert(matrix: Vec<f64>, n: usize) -> Vec<f64> {
    let factors = crate::linalg::Factors::new(matrix, n);
    let mut inverse = vec![0.0; n * n];
    for i in 0..n {
        let mut column = vec![[0.0]; n];
        column[i] = [1.0];
        factors.solve(&mut column);
        column.iter().enumerate().for_each(|(j, x)| inverse[j * n + i] = x[0]);
    }
    inverse
}

/// Thin aerofoil theory (Glauert), a flap of `ratio` of the chord, hinged on
/// the chord line: the flap effectiveness `τ = ∂α_eff/∂δ` and the hinge
/// moment derivative `C_hδ` (on the flap chord, about the hinge, positive
/// trailing edge down), both from the 2D lattice.
fn flap_by_lattice(ratio: f64) -> (f64, f64) {
    use std::f64::consts::PI;
    let n = CHORD_PANELS;
    let (inverse, vortex, control) = chord_lattice();
    let hinge = 1.0 - ratio;
    // Trailing edge down by δ = 1: the surface falls behind the hinge, its
    // slope is −1 there, and the inflow it meets is +1 (per unit V).
    let inflow: Vec<f64> = control.iter().map(|&x| if x > hinge { 1.0 } else { 0.0 }).collect();
    let gamma: Vec<f64> = (0..n).map(|j| (0..n).map(|i| inverse[j * n + i] * inflow[i]).sum()).collect();
    // Per unit V, ρ and chord: lift `Σ Γ`; `c_l = 2 Σ Γ`, and a flat plate
    // gives `c_l = 2π α`.
    let lift: f64 = gamma.iter().sum();
    let tau = 2.0 * lift / (2.0 * PI);
    // Moment of the flap's load about the hinge, trailing edge down
    // positive: the load pushes up behind the hinge, so it is negative.
    let moment: f64 = gamma.iter().zip(&vortex).filter(|(_, x)| **x > hinge).map(|(g, x)| -g * (x - hinge)).sum();
    // `C_h = M / (q c_f²)` with `q = ρ V² / 2`: per unit ρ, V and chord.
    (tau, 2.0 * moment / (ratio * ratio))
}

/// Per strip of the forward lattice and per mode: the paper's displacement
/// along the strip's normal at the panel edges and vortex points of the 2D
/// lattice, less the motion of the strip itself (which excludes the pitch,
/// D60) if `less_strip`. Metres per metre of mode size.
fn chordwise_bending(flex: &FlexModel, mesh: &MeshModel, less_strip: bool) -> Vec<Vec<(Vec<f64>, Vec<f64>)>> {
    let lattice = &flex.structure().model().lattices()[0];
    let n = CHORD_PANELS;
    let (_, vortex, _) = chord_lattice();
    let edges: Vec<f64> = (0..=n).map(|j| j as f64 / n as f64).collect();
    lattice
        .strips
        .iter()
        .zip(&flex.footprints[0])
        .map(|(strip, footprint)| {
            let at = |xi: f64| strip.centre + strip.upstream * (strip.chord * (0.5 - xi));
            let across = |places: &[f64]| -> Vec<Vec<f64>> {
                let motions: Vec<(DVec3, Vec<ModeMotion>)> =
                    places.iter().map(|&xi| (at(xi), at_point(mesh, &flex.modes, at(xi), strip.normal))).collect();
                (0..flex.coordinates())
                    .map(|k| {
                        motions
                            .iter()
                            .map(|(p, m)| {
                                let strip_motion = if less_strip { footprint[k].at(*p) } else { DVec3::ZERO };
                                (m[k].at(*p) - strip_motion).dot(strip.normal)
                            })
                            .collect()
                    })
                    .collect()
            };
            let (at_edges, at_vortices) = (across(&edges), across(&vortex));
            at_edges.into_iter().zip(at_vortices).collect()
        })
        .collect()
}

/// The 2D air stiffness `∂Q_k/∂q_l` and damping `∂Q_k/∂q̇_l` of the
/// chordwise bending, summed over the strips of the forward lattice, in the
/// flow `flow`: the load of each strip's 2D lattice on its paper.
fn chordwise_air(flex: &FlexModel, bending: &[Vec<(Vec<f64>, Vec<f64>)>], flow: &Flow) -> (Vec<f64>, Vec<f64>) {
    let lattice = &flex.structure().model().lattices()[0];
    let (n, modes) = (CHORD_PANELS, flex.coordinates());
    let (inverse, _, _) = chord_lattice();
    let speed = flow.air.length();
    let (mut stiffness, mut damping) = (vec![0.0; modes * modes], vec![0.0; modes * modes]);
    for (strip, per_mode) in lattice.strips.iter().zip(bending) {
        let c = strip.chord;
        let h = c / n as f64;
        let scale = flow.density * strip.width * strip.share;
        // Per unit of mode size: the normal inflow at the control points
        // that a slope (`−z′ V`) and a rate (`−ż`) of the paper give.
        let slope = |edges: &[f64]| -> Vec<f64> { (0..n).map(|i| -(edges[i + 1] - edges[i]) / h).collect() };
        let at_control =
            |edges: &[f64]| -> Vec<f64> { (0..n).map(|i| -(0.25 * edges[i] + 0.75 * edges[i + 1])).collect() };
        // `Γ = c · inverse · inflow` for a chord of length `c` (the downwash
        // matrix scales with 1/c).
        let gamma = |inflow: &[f64]| -> Vec<f64> {
            (0..n).map(|j| c * (0..n).map(|i| inverse[j * n + i] * inflow[i]).sum::<f64>()).collect()
        };
        for l in 0..modes {
            let (by_size, by_rate) = (gamma(&slope(&per_mode[l].0)), gamma(&at_control(&per_mode[l].0)));
            for k in 0..modes {
                let on_k = |g: &[f64]| g.iter().zip(&per_mode[k].1).map(|(g, w)| g * w).sum::<f64>();
                // `Q_k = ρ V Σ Γ_j w_k(x_j)`, Γ per unit inflow: `V · slope` or `ż`.
                stiffness[k * modes + l] += scale * speed * speed * on_k(&by_size);
                damping[k * modes + l] += scale * speed * on_k(&by_rate);
            }
        }
    }
    (stiffness, damping)
}

/// Part 3 of FX4, offline: the hinge moment and flap effectiveness of thin
/// aerofoil theory from the 2D lattice, against the closed forms; then the
/// chordwise correction added to the air of the build (D60) for the held
/// dart: its diagonal at 10 m/s and the speed from which a mode grows.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn a_chordwise_correction_of_thin_aerofoil_theory() {
    use std::f64::consts::PI;
    for ratio in [0.15_f64, 0.25, 0.30] {
        let (tau, hinge) = flap_by_lattice(ratio);
        // Glauert: `cos θ_h = 2E − 1` for the hinge at `1 − E` of the chord.
        let theta = (2.0 * ratio - 1.0).acos();
        let tau_glauert = 1.0 - (theta - theta.sin()) / PI;
        println!(
            "flap of {ratio:.2} of the chord: τ {tau:.3} (Glauert {tau_glauert:.3}), C_hδ {hinge:+.3} on the flap chord"
        );
    }
    let (plane, flex) = dart();
    let (_, _, _, mesh) = preset_mesh("classic_dart", Layers::Loose);
    let params = AeroParams::default();
    let n = flex.coordinates();
    let zero = vec![0.0; n];
    let flow = held_at(&params, 10.0);
    let motions = with_strips(&flex);
    let stiffness = jacobian(n, 1e-5, |q| lattice_push(&flex, &motions, &flow, q, &zero));
    let damping = jacobian(n, 1e-3, |r| lattice_push(&flex, &motions, &flow, &zero, r));
    let bending = chordwise_bending(&flex, &mesh, true);
    let (k2, c2) = chordwise_air(&flex, &bending, &flow);
    let diagonal =
        |m: &[f64], digits: usize| -> Vec<String> { (0..n).map(|k| format!("{:+.*}", digits, m[k * n + k])).collect() };
    println!(
        "m ω² per mode, N/m: {:?}",
        flex.modes.iter().map(|m| format!("{:.2}", m.mass * m.stiffness)).collect::<Vec<_>>()
    );
    println!("D60 lattice: ∂Q/∂q {:?}, ∂Q/∂q̇ {:?}", diagonal(&stiffness, 3), diagonal(&damping, 5));
    println!("chordwise 2D: ∂Q/∂q {:?}, ∂Q/∂q̇ {:?}", diagonal(&k2, 3), diagonal(&c2, 5));
    let sum = |a: &[f64], b: &[f64]| -> Vec<f64> { a.iter().zip(b).map(|(x, y)| x + y).collect() };
    println!(
        "a mode of the held dart grows from: D60 {:?} m/s, with the chordwise correction {:?} m/s",
        first_growth(&flex, &stiffness, &damping),
        first_growth(&flex, &sum(&stiffness, &k2), &sum(&damping, &c2))
    );
    // The same without the pitch of each strip: the straight line that
    // fits the displacement along the chord taken out, camber only.
    let camber: Vec<Vec<(Vec<f64>, Vec<f64>)>> = bending
        .iter()
        .map(|per_mode| {
            per_mode
                .iter()
                .map(|(edges, vortices)| {
                    let m = edges.len() as f64;
                    let xs: Vec<f64> = (0..edges.len()).map(|j| j as f64 / (m - 1.0)).collect();
                    let (mx, my) = (xs.iter().sum::<f64>() / m, edges.iter().sum::<f64>() / m);
                    let slope = xs.iter().zip(edges).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>()
                        / xs.iter().map(|x| (x - mx).powi(2)).sum::<f64>();
                    let line = |x: f64| my + slope * (x - mx);
                    let (_, vortex, _) = chord_lattice();
                    (
                        edges.iter().zip(&xs).map(|(y, &x)| y - line(x)).collect(),
                        vortices.iter().zip(&vortex).map(|(y, &x)| y - line(x)).collect(),
                    )
                })
                .collect()
        })
        .collect();
    let (k3, c3) = chordwise_air(&flex, &camber, &flow);
    println!("camber only 2D: ∂Q/∂q {:?}, ∂Q/∂q̇ {:?}", diagonal(&k3, 3), diagonal(&c3, 5));
    println!("grows from, camber only: {:?} m/s", first_growth(&flex, &sum(&stiffness, &k3), &sum(&damping, &c3)));
    // Scaled by the ratio of a slender wing's lift slope to the 2D one,
    // `(π A / 2) / 2π = A / 4` (Jones), with the dart's aspect ratio.
    let model = flex.structure().model();
    let span = model.corners().iter().map(|c| c.z).fold(f64::NEG_INFINITY, f64::max)
        - model.corners().iter().map(|c| c.z).fold(f64::INFINITY, f64::min);
    let area: f64 = lattice_area(&flex);
    let ratio = span * span / area / 4.0;
    let scaled = |m: &[f64]| -> Vec<f64> { m.iter().map(|x| x * ratio).collect() };
    println!(
        "span {span:.3} m, lifting area {area:.4} m², aspect ratio {:.2}; scaled by {ratio:.2}: grows from {:?} m/s (with pitch), {:?} m/s (camber only)",
        span * span / area,
        first_growth(&flex, &sum(&stiffness, &scaled(&k2)), &sum(&damping, &scaled(&c2))),
        first_growth(&flex, &sum(&stiffness, &scaled(&k3)), &sum(&damping, &scaled(&c3)))
    );
    // The tab of the dart (part 1) turned about its fold line: its hinge
    // moment per radian from the chordwise correction, through the strips
    // that cross it.
    let lattice = &flex.structure().model().lattices()[0];
    let part = &flex.structure().parts()[1];
    let com = flex.structure().model().center_of_mass();
    let [a, b] = part.fold().map(|e| e - com);
    let axis = (b - a).normalize();
    let axis = if axis.cross(part.tip() - com - a).y > 0.0 { axis } else { -axis };
    let on_tab = |p: DVec3, normal: DVec3| panels_under(&plane, &flex, p, normal).contains(&part.panels()[0]);
    let (inverse, vortex, control) = chord_lattice();
    let (mut moment, mut tab_span, mut chords) = (0.0, 0.0, Vec::new());
    for strip in &lattice.strips {
        let at = |xi: f64| strip.centre + strip.upstream * (strip.chord * (0.5 - xi));
        if !on_tab(at(0.995), strip.normal) {
            continue;
        }
        // Tip up by a unit turn: the normal displacement of each place.
        let up = |xi: f64| if on_tab(at(xi), strip.normal) { axis.cross(at(xi) - a).dot(strip.normal) } else { 0.0 };
        let h = 1.0 / CHORD_PANELS as f64;
        let inflow: Vec<f64> =
            control.iter().map(|&x| -(up(x + 0.25 * h) - up(x - 0.75 * h)) / (strip.chord * h)).collect();
        let gamma: Vec<f64> = (0..CHORD_PANELS)
            .map(|j| strip.chord * (0..CHORD_PANELS).map(|i| inverse[j * CHORD_PANELS + i] * inflow[i]).sum::<f64>())
            .collect();
        let speed = flow.air.length();
        let work: f64 = gamma.iter().zip(&vortex).map(|(g, &x)| flow.density * speed * speed * g * up(x)).sum();
        moment += work * strip.width * strip.share;
        tab_span += strip.width;
        let flap = (0..200).filter(|&i| on_tab(at(i as f64 / 200.0), strip.normal)).count() as f64 / 200.0;
        chords.push((strip.chord, flap));
    }
    let q = 0.5 * flow.density * 100.0;
    println!("tab strips (chord m, flap share): {chords:.3?}");
    println!(
        "tab: ∂M/∂δ {moment:+.3e} N·m/rad (tip up) over {tab_span:.3} m of span; per metre {:+.3e}; q {q:.1} Pa",
        moment / tab_span.max(1e-9)
    );
}

/// The area of the strips of the forward lattice that carry vortices, m².
fn lattice_area(flex: &FlexModel) -> f64 {
    let lattice = &flex.structure().model().lattices()[0];
    lattice.strips.iter().filter(|s| s.attached.is_some()).map(|s| s.chord * s.width * s.share).sum()
}

/// The least-squares slope of `values` at `places`.
fn slope_of(places: &[f64], values: &[f64]) -> f64 {
    let m = places.len() as f64;
    let (mx, my) = (places.iter().sum::<f64>() / m, values.iter().sum::<f64>() / m);
    places.iter().zip(values).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>()
        / places.iter().map(|x| (x - mx).powi(2)).sum::<f64>()
}

/// Option (a) of review R11, offline: on the strips that a tab's crease
/// crosses, the tab's turn against the paper ahead of the crease meets the
/// 2D air of thin aerofoil theory (its hinge moment and, through `τ`, its
/// lift), and that load works on the whole motion of each mode. Every
/// other bending inside a chord stays invisible, as in D60.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_hinge_moment_and_lift_of_the_tabs_by_thin_aerofoil_theory() {
    let (plane, flex) = dart();
    let (_, _, _, mesh) = preset_mesh("classic_dart", Layers::Loose);
    let params = AeroParams::default();
    let n = flex.coordinates();
    let zero = vec![0.0; n];
    let flow = held_at(&params, 10.0);
    let motions = with_strips(&flex);
    let stiffness = jacobian(n, 1e-5, |q| lattice_push(&flex, &motions, &flow, q, &zero));
    let damping = jacobian(n, 1e-3, |r| lattice_push(&flex, &motions, &flow, &zero, r));
    let lattice = &flex.structure().model().lattices()[0];
    let tabs: Vec<usize> = [1, 3].map(|p| flex.structure().parts()[p].panels()[0]).to_vec();
    let relative = chordwise_bending(&flex, &mesh, true);
    let full = chordwise_bending(&flex, &mesh, false);
    let edges: Vec<f64> = (0..=CHORD_PANELS).map(|j| j as f64 / CHORD_PANELS as f64).collect();
    let q = 0.5 * flow.density * flow.air.length_squared();
    let (mut theory, mut crossed) = (0.0, 0);
    let tab_only: Vec<Vec<(Vec<f64>, Vec<f64>)>> = lattice
        .strips
        .iter()
        .zip(relative.iter().zip(&full))
        .map(|(strip, (relative, full))| {
            let at = |xi: f64| strip.centre + strip.upstream * (strip.chord * (0.5 - xi));
            let on_tab = |xi: f64| panels_under(&plane, &flex, at(xi), strip.normal).iter().any(|p| tabs.contains(p));
            // The crease: the first place from the leading edge on a tab,
            // if the tab reaches the trailing edge.
            let hinge = (on_tab(0.995)).then(|| (0..400).map(|i| i as f64 / 400.0).find(|&xi| on_tab(xi))).flatten();
            let modes = relative.iter().zip(full);
            match hinge.filter(|&h| h > 2.0 / CHORD_PANELS as f64 && h < 1.0 - 2.0 / CHORD_PANELS as f64) {
                None => modes.map(|(_, (_, at_vortices))| (vec![0.0; edges.len()], at_vortices.clone())).collect(),
                Some(h) => {
                    crossed += 1;
                    let ratio = 1.0 - h;
                    theory += q * (ratio * strip.chord).powi(2) * strip.width * strip.share * flap_by_lattice(ratio).1;
                    modes
                        .map(|((at_edges, _), (_, at_vortices))| {
                            let split = |ahead: bool| -> (Vec<f64>, Vec<f64>) {
                                edges
                                    .iter()
                                    .zip(at_edges)
                                    .filter(|(x, _)| (**x < h) == ahead)
                                    .map(|(x, y)| (*x, *y))
                                    .unzip()
                            };
                            let ((xa, ya), (xb, yb)) = (split(true), split(false));
                            let turn = slope_of(&xb, &yb) - slope_of(&xa, &ya);
                            (edges.iter().map(|&x| turn * (x - h).max(0.0)).collect(), at_vortices.clone())
                        })
                        .collect()
                }
            }
        })
        .collect();
    let (k, c) = chordwise_air(&flex, &tab_only, &flow);
    let diagonal =
        |m: &[f64], digits: usize| -> Vec<String> { (0..n).map(|i| format!("{:+.*}", digits, m[i * n + i])).collect() };
    let sum = |a: &[f64], b: &[f64]| -> Vec<f64> { a.iter().zip(b).map(|(x, y)| x + y).collect() };
    println!(
        "{crossed} strips cross a tab's crease; thin aerofoil theory strip by strip: hinge moment {theory:+.3e} N·m per radian of both tabs at 10 m/s"
    );
    println!("tabs by thin aerofoil theory: ∂Q/∂q {:?}, ∂Q/∂q̇ {:?}", diagonal(&k, 3), diagonal(&c, 5));
    println!(
        "a mode of the held dart grows from: D60 {:?} m/s, with the tabs {:?} m/s",
        first_growth(&flex, &stiffness, &damping),
        first_growth(&flex, &sum(&stiffness, &k), &sum(&damping, &c))
    );
}
