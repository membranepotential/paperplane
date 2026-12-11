//! Experiment E3 (`docs/flight/next-model.md`, open question 4): how far the
//! owner's dart and the presets bend under the air's load at release, on
//! the mesh with exact angles, beside the bending shapes of the program and
//! the coupled shapes of [`coupled`](super::coupled), all under the same
//! load.
//!
//! **The load.** The stiff model's air load at the moment of release
//! (`Simulation::surface_loads` of the stiff flight at time 0), spread over
//! the mesh as a pressure that is linear across each surface, less the part
//! that only accelerates the plane as a whole. It is frozen: it keeps its
//! size and direction while the paper bends.
//!
//! **What that leaves out.** A wing that turns up meets the air at another
//! angle and carries less (the program's balance at release has this, D61);
//! the pressure inside a surface is not linear; and the relief is that of
//! the stiff shape. The table has the program's own balance at release
//! beside the frozen load, so the first of the three can be read off.
//!
//! **A second load.** The program's bending shapes do not get their load
//! from that pressure but from the strips of the lattice (D48), and on the
//! stiff dart the lattice puts more work on them. So the table has a second
//! part: the work of the lattice's load on the 8 shapes of the program,
//! with the dart stiff, frozen, put on the mesh as the load that does this
//! work on each shape and none on any other motion (`Σ Q_k M φ_k / m_k`).
//! Under it the program's shapes without relief give the program's own
//! number; how the load is spread inside a shape is then set by the masses,
//! not by the air.

use super::coupled::{Coupled, displacement_of, linear_sizes, work_on};
use super::*;
use crate::flex::checks::{PRESETS, glide, preset};
use crate::flex::energy::balance::{HeldMesh, NoBalance};
use crate::flex::energy::exact::ExactSprings;
use crate::flex::model::PartRegions;
use crate::flex::modes::supports;

/// The owner's throws of 2026-12-11 with his dart, but for the speed: how
/// far up, the nose above the path, heading and bank, degrees.
const OWNERS_THROW: [f64; 4] = [16.751_995_836_854_224, 2.0, -0.121_293_776_513_337_53, 1.141_660_189_010_89];

/// The speeds of open question 4, m/s.
pub(super) const SPEEDS: [f64; 4] = [10.0, 15.0, 20.0, 25.0];

/// The throw of the presets' tables and of the hard throws of the tests
/// (`flex::run`, `tests/flex_flight.rs`), in the order of [`OWNERS_THROW`]:
/// 10° up, the nose 5° above the path.
const PRESET_THROW: [f64; 4] = [10.0, 5.0, 0.0, 0.0];

/// A folded plane, free in the air, on the mesh of the program, and the
/// angles it is thrown with.
pub(super) struct Released {
    /// How far up, the nose above the path, heading and bank, degrees.
    angles: [f64; 4],
    plane: PlaneGeometry,
    model: FlightModel,
    pub structure: Structure,
    pub mesh: MeshModel,
    /// The mesh with small angles, free, in mean axes.
    pub flexibility: Flexibility,
    regions: Vec<PartRegions>,
}

impl Released {
    /// The owner's dart.
    pub fn owners() -> Released {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/owners_dart.ron");
        let program =
            paper_fold::parse_program(&std::fs::read_to_string(path).expect("the fixture")).expect("a program");
        let plane = paper_fold::shape(&paper_fold::fold(&program).expect("it folds"), &program.shape);
        Released::of(plane.expect("it shapes"), OWNERS_THROW)
    }

    fn of(plane: PlaneGeometry, angles: [f64; 4]) -> Released {
        let model = FlightModel::new(&plane).expect("a flight model");
        let structure = Structure::new(&plane, &model, StiffnessParams::default()).expect("a structure");
        let mesh = MeshModel::new(&plane, model.center_of_mass(), structure.params(), Layers::Loose, MESH_EDGE)
            .expect("a mesh");
        let flexibility = Flexibility::free(&mesh.stiffness, &mesh.masses(), &mesh.rest()).expect("no mechanism");
        let regions = mesh.part_regions(&structure);
        Released { angles, plane, model, structure, mesh, flexibility, regions }
    }

    pub fn throw(&self, speed: f64) -> ThrowParams {
        let [elevation, pitch_offset, heading, bank] = self.angles.map(Angle::from_degrees);
        ThrowParams { speed, elevation, pitch_offset, heading, bank, release_height: 1.8, ..ThrowParams::default() }
    }

    /// The program's model of this dart with its first `modes` bending shapes.
    pub fn flex(&self, modes: usize) -> FlexModel {
        FlexModel::on_mesh(&self.plane, self.structure.clone(), Layers::Loose, MESH_EDGE, modes).expect("a model")
    }

    /// As [`Released::flex`], with `shapes` as its bending shapes.
    pub fn flex_of_shapes(&self, shapes: Vec<Mode>) -> FlexModel {
        FlexModel::with_shapes(&self.plane, self.structure.clone(), Layers::Loose, MESH_EDGE, shapes).expect("a model")
    }

    pub fn model(&self) -> &FlightModel {
        &self.model
    }

    /// The surface loads of the stiff model spread over the mesh, less what
    /// accelerates the plane as a whole: newtons per point, body frame.
    fn on_the_mesh(&self, loads: &[crate::SurfaceLoad]) -> Vec<DVec3> {
        self.flexibility.relieved(&spread(&self.plane, &self.model, &self.mesh, loads))
    }

    /// The lowest whole speed from `from` to `to`, m/s, at which the flight
    /// of `flex` ends folded up.
    fn folds_up_from(&self, flex: &Arc<FlexModel>, from: u32, to: u32) -> Option<u32> {
        let folds_up = |speed: u32| {
            let throw = self.throw(f64::from(speed));
            let mut flight = Simulation::flexible(flex.clone(), throw, Environment::default(), AeroParams::default())
                .expect("a flight");
            loop {
                match flight.advance() {
                    Some(ending) => break matches!(ending, crate::Ending::FoldedUp(_)),
                    None if flight.time() > 30.0 => break false,
                    None => {}
                }
            }
        };
        (from..=to).find(|&speed| folds_up(speed))
    }

    /// The frozen load of the module's head for a throw at `speed`.
    pub fn load_at_release(&self, speed: f64) -> Vec<DVec3> {
        let stiff =
            Simulation::new(self.model.clone(), self.throw(speed), Environment::default(), AeroParams::default());
        self.on_the_mesh(&stiff.expect("a flight").surface_loads())
    }

    /// The second load of the module's head for a throw at `speed`: the
    /// work of the lattice's air load on the shapes of `flex`, the dart
    /// stiff, as a load on the mesh.
    pub fn load_through_the_shapes(&self, flex: &FlexModel, speed: f64) -> Vec<DVec3> {
        let aero = AeroParams::default();
        let flow = flow_at(&aero, speed, self.angles[1]);
        let work = load_at(flex, &flow, &vec![0.0; flex.coordinates()]).work;
        let masses = self.mesh.masses();
        let mut load = vec![DVec3::ZERO; masses.len()];
        for (mode, work) in flex.modes().iter().zip(work) {
            let each = load.iter_mut().zip(&mode.pattern).zip(&masses);
            each.for_each(|((f, p), m)| *f += *p * (m * work / mode.mass));
        }
        load
    }

    /// The frozen load of the glide at an angle of attack of 5°.
    pub fn load_in_the_glide(&self) -> Vec<DVec3> {
        self.on_the_mesh(&glide(&self.model))
    }

    /// The balances of the mesh with exact angles under each of `loads`,
    /// every one reached from the one before, ending with the first load
    /// that has none. Six unknowns of three points of the keel are held, so
    /// the plane cannot drift; a load that is in balance needs no force
    /// from them in the stiff shape.
    ///
    /// Where the solver finds no way from one load to the next, the
    /// difference is put on again in [`PARTS`] equal parts
    /// ([`HeldMesh::balance_in_parts`]), which can step over a jump of the
    /// mesh to another balance. A balance found so is marked: which balance
    /// lies beyond a jump depends on the size of the parts.
    pub fn reference(&self, loads: &[Vec<DVec3>]) -> Vec<Result<Bent, NoBalance>> {
        const PARTS: usize = 50;
        let rest = self.mesh.rest();
        let keel: Vec<usize> = (0..rest.len()).filter(|&i| rest[i].z.abs() < 0.006).collect();
        let places: Vec<DVec3> = keel.iter().map(|&i| rest[i]).collect();
        let mut held = vec![HeldAxes::default(); rest.len()];
        for (&point, hold) in keel.iter().zip(supports(&places, DVec3::ZERO)) {
            held[point] = hold;
        }
        let springs = ExactSprings::new(&self.mesh.springs).expect("loose layers");
        let held = HeldMesh::new(&springs, held);
        let mut bent = Vec::new();
        let mut last = held.unloaded();
        for load in loads {
            let found = match held.balance(&last, load) {
                Ok(balance) => Ok((balance, false)),
                Err(why) => {
                    held.balance_in_parts(&last, load, PARTS, |_, _| {}).map(|balance| (balance, true)).map_err(|_| why)
                }
            };
            match found {
                Ok((balance, in_parts)) => {
                    let hold = held.reactions(&balance).iter().map(|f| f.length()).fold(0.0, f64::max);
                    let largest = load.iter().map(|f| f.length()).sum::<f64>();
                    let mut moved: Vec<DVec3> = balance.shape().iter().zip(&rest).map(|(x, r)| *x - *r).collect();
                    self.flexibility.remove_rigid(&mut moved);
                    bent.push(Ok(Bent { moved, held_with: hold / largest, factors: balance.factors, in_parts }));
                    last = balance;
                }
                Err(why) => {
                    bent.push(Err(why));
                    break;
                }
            }
        }
        bent
    }

    /// The largest turn of a part against the paper across its fold line
    /// under the displacement `moved` from the stiff shape, degrees: the
    /// program's measure (D49), a fit that is linear in the displacement.
    pub fn turn(&self, moved: &[DVec3]) -> f64 {
        let rest = self.mesh.rest();
        self.regions.iter().map(|r| r.turn(&rest, moved).length()).fold(0.0, f64::max).to_degrees()
    }

    /// The turn of the program's own balance at release, in which the air's
    /// load follows the bend (D61), with `modes` bending shapes: degrees, or
    /// `None` if the balance did not settle.
    pub fn programs_turn(&self, speed: f64, modes: usize) -> Option<f64> {
        let flex = Arc::new(self.flex(modes));
        let flight =
            Simulation::flexible(flex.clone(), self.throw(speed), Environment::default(), AeroParams::default());
        let flight = flight.expect("a flight");
        let turns = flex.part_turns(flight.shape().expect("a flexible flight"));
        (flight.release_shape() == Some(crate::flex::ReleaseShape::Balanced))
            .then(|| turns.iter().map(|t| t.length()).fold(0.0, f64::max).to_degrees())
    }
}

/// The dart in an exact balance.
pub(super) struct Bent {
    /// The displacement of every point from the stiff shape, in mean axes.
    pub moved: Vec<DVec3>,
    /// The largest force of a hold, as a share of the sum of the load's
    /// sizes: how far the frozen load is out of balance on the bent shape.
    pub held_with: f64,
    pub factors: usize,
    /// The load was put on in equal parts, past a jump of the mesh.
    pub in_parts: bool,
}

/// The table of E3.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_owners_dart_under_the_air_at_release() {
    let dart = Released::owners();
    let masses = dart.mesh.masses();
    let weight: f64 = masses.iter().sum::<f64>() * GRAVITY;
    let springs = ExactSprings::new(&dart.mesh.springs).expect("loose layers");
    let modes = lowest_modes(&dart.flexibility, &dart.mesh.stiffness, 24);
    println!(
        "{} points; the first 8 modes at {:.1} to {:.1} Hz",
        masses.len(),
        modes[0].frequency(),
        modes[7].frequency()
    );
    let coupled: Vec<Coupled> =
        [8, 16, 24].iter().map(|&count| Coupled::new(&springs, &dart.flexibility, modes[..count].to_vec())).collect();
    let flex = dart.flex(8);
    let apart =
        flex.modes().iter().zip(&modes).map(|(a, b)| (a.stiffness / b.stiffness - 1.0).abs()).fold(0.0, f64::max);
    println!("the program's 8 shapes against the first 8 of these modes: stiffness within {apart:.1e}");
    let pressure: Vec<Vec<DVec3>> = SPEEDS.iter().map(|&speed| dart.load_at_release(speed)).collect();
    let through_shapes: Vec<Vec<DVec3>> =
        SPEEDS.iter().map(|&speed| dart.load_through_the_shapes(&flex, speed)).collect();
    for (name, loads) in
        [("the stiff model's pressure", pressure), ("the lattice's work on the 8 shapes", through_shapes)]
    {
        println!("load: {name}");
        println!(
            "speed m/s | lift over weight | exact mesh ° | hold's share | factors | linear mesh ° | 8 shapes ° | 8 coupled ° | 16 shapes ° | 16 coupled ° | 24 shapes ° | 24 coupled ° | the program's balance, 8 shapes °"
        );
        let exact = dart.reference(&loads);
        for ((speed, load), exact) in SPEEDS.iter().zip(&loads).zip(&exact) {
            let stiff =
                Simulation::new(dart.model.clone(), dart.throw(*speed), Environment::default(), AeroParams::default());
            let lift: DVec3 = stiff.expect("a flight").surface_loads().iter().map(|l| l.force).sum();
            let exact = match exact {
                Ok(bent) => format!("{:.1} | {:.4} | {}", dart.turn(&bent.moved), bent.held_with, bent.factors),
                Err(why) => format!("{why:?} | - | -"),
            };
            let by_shapes: Vec<String> = coupled
                .iter()
                .map(|c| {
                    let work = work_on(c.shapes(), load);
                    let linear = dart.turn(&displacement_of(c.shapes(), &linear_sizes(c.shapes(), &work)));
                    format!("{linear:.1} | {:.1}", dart.turn(&c.displacement(&c.balance(&work))))
                })
                .collect();
            println!(
                "{speed} | {:.1} | {exact} | {:.1} | {} | {}",
                lift.length() / weight,
                dart.turn(&dart.flexibility.deflection(load)),
                by_shapes.join(" | "),
                dart.programs_turn(*speed, 8).map_or("not settled".to_owned(), |t| format!("{t:.1}"))
            );
        }
    }
}

/// E3 on every preset (review R23, the first of its deciding runs): the
/// largest turn of a part under both frozen loads of the module's head, for
/// the mesh with exact angles, the mesh with small angles, the program's 8
/// shapes and the same shapes coupled. Each preset is thrown as the owner
/// threw his dart and with the throw of the presets' tables, from 10 m/s
/// up to the speed at which the program's flight of it folds up, or 25 m/s
/// where it does not. The table and what it says are in
/// `docs/flight/next-model.md`, "On every preset".
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_presets_under_the_air_at_release() {
    const SHAPES: usize = 8;
    println!(
        "preset | throw | folds up from, m/s | load | speed m/s | exact mesh ° | hold's share | factors | mesh with small angles ° | {SHAPES} shapes ° | {SHAPES} coupled ° | the program's balance °"
    );
    let cases: Vec<_> = PRESETS
        .into_iter()
        .flat_map(|name| [("owner's", OWNERS_THROW), ("presets'", PRESET_THROW)].map(|throw| (name, throw)))
        .collect();
    let rows = on_many_cores(cases, |(name, (throw, angles))| {
        let mut rows = Vec::new();
        let plane = Released::of(preset(name), angles);
        let flex = Arc::new(plane.flex(SHAPES));
        let springs = ExactSprings::new(&plane.mesh.springs).expect("loose layers");
        let coupled = Coupled::new(&springs, &plane.flexibility, flex.modes().to_vec());
        let folds_up = plane.folds_up_from(&flex, 10, 25);
        let last = folds_up.unwrap_or(25);
        let speeds: Vec<f64> = (10..last).step_by(5).chain([last]).map(f64::from).collect();
        let limit = folds_up.map_or("not up to 25".to_owned(), |speed| speed.to_string());
        let pressure: Vec<Vec<DVec3>> = speeds.iter().map(|&speed| plane.load_at_release(speed)).collect();
        let through: Vec<Vec<DVec3>> =
            speeds.iter().map(|&speed| plane.load_through_the_shapes(&flex, speed)).collect();
        for (load, loads) in [(1, pressure), (2, through)] {
            let exact = plane.reference(&loads);
            for (k, (speed, load_at)) in speeds.iter().zip(&loads).enumerate() {
                let work = work_on(coupled.shapes(), load_at);
                let shapes = [
                    plane.turn(&plane.flexibility.deflection(load_at)),
                    plane.turn(&displacement_of(coupled.shapes(), &linear_sizes(coupled.shapes(), &work))),
                    plane.turn(&coupled.displacement(&coupled.balance(&work))),
                ];
                let balance =
                    plane.programs_turn(*speed, SHAPES).map_or("not settled".to_owned(), |t| format!("{t:.1}"));
                let (exact, shapes) = match exact.get(k) {
                    Some(Ok(bent)) => {
                        let turn = plane.turn(&bent.moved);
                        let off = |value: f64| format!("{value:.1} ({:+.0} %)", (value / turn - 1.0) * 100.0);
                        let parts = if bent.in_parts { " (in parts)" } else { "" };
                        (format!("{turn:.1}{parts} | {:.4} | {}", bent.held_with, bent.factors), shapes.map(off))
                    }
                    Some(Err(why)) => (format!("{why:?} | - | -"), shapes.map(|turn| format!("{turn:.1}"))),
                    None => ("not run | - | -".to_owned(), shapes.map(|turn| format!("{turn:.1}"))),
                };
                rows.push(format!(
                    "{name} | {throw} | {limit} | {load} | {speed} | {exact} | {} | {balance}",
                    shapes.join(" | ")
                ));
            }
        }
        rows
    });
    rows.iter().flatten().for_each(|row| println!("{row}"));
}
