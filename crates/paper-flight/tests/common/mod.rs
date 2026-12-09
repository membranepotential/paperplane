//! Planes for the tests, built by hand from flat parts. They are not folded
//! from one sheet; the flight model only needs panels.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use paper_flight::{AeroParams, Environment, FlightModel, Hall, RigidState, Simulation, ThrowParams};
use paper_fold::{Panel, Paper, PlaneGeometry, fold, parse_program, shape};
use paper_geom::{Angle, DVec2, DVec3};

/// The folder with the designs from published instructions, which fly well
/// in reality, relative to this crate.
const PRESET_DIR: &str = "../paper-fold/presets";
/// The folders with fold programs, relative to this crate.
const PROGRAM_DIRS: [&str; 2] = [PRESET_DIR, "../paper-fold/tests/corpus"];

/// A plane that the fold engine made from a program of the corpus.
pub struct CorpusPlane {
    /// The file name of the program without its ending.
    pub name: String,
    /// Whether the program is one of the presets.
    pub preset: bool,
    pub geometry: PlaneGeometry,
}

/// Every program in the corpus that folds and shapes, in the order of the
/// file names. The corpus test of `paper-fold` checks which ones must; a
/// program that is refused has no plane to fly.
pub fn corpus_planes() -> Vec<CorpusPlane> {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<(PathBuf, bool)> = PROGRAM_DIRS
        .iter()
        .flat_map(|dir| {
            let folder = crate_root.join(dir);
            let entries = fs::read_dir(&folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
            entries.map(move |entry| (entry.expect("a readable folder entry").path(), *dir == PRESET_DIR))
        })
        .filter(|(path, _)| path.extension().is_some_and(|extension| extension == "ron"))
        .collect();
    files.sort();
    let folded = |path: &Path| {
        let program = parse_program(&fs::read_to_string(path).ok()?).ok()?;
        shape(&fold(&program).ok()?, &program.shape).ok()
    };
    files
        .into_iter()
        .filter_map(|(path, preset)| {
            Some(CorpusPlane {
                name: path.file_stem()?.to_string_lossy().into_owned(),
                preset,
                geometry: folded(&path)?,
            })
        })
        .collect()
}

/// A flat piece of paper: its corners in the plane frame and how many layers
/// lie on each other.
#[derive(Debug, Clone)]
pub struct Part {
    pub corners: Vec<DVec3>,
    pub layers: u32,
}

pub fn part(corners: &[[f64; 3]], layers: u32) -> Part {
    Part { corners: corners.iter().map(|&c| DVec3::from_array(c)).collect(), layers }
}

/// The part mirrored at the plane `z = 0`.
pub fn mirrored(part: &Part) -> Part {
    Part { corners: part.corners.iter().rev().map(|c| DVec3::new(c.x, c.y, -c.z)).collect(), ..part.clone() }
}

pub fn plane(parts: &[Part]) -> PlaneGeometry {
    let panels = parts.iter().flat_map(|part| {
        let (origin, first) = (part.corners[0], (part.corners[1] - part.corners[0]).normalize());
        let normal = first.cross(part.corners[2] - origin).normalize();
        let second = normal.cross(first);
        let paper: Vec<DVec2> =
            part.corners.iter().map(|&c| DVec2::new((c - origin).dot(first), (c - origin).dot(second))).collect();
        (0..part.layers)
            .map(move |rank| Panel::new(part.corners.clone(), paper.clone(), rank).expect("the part is a valid panel"))
    });
    PlaneGeometry::new(Paper::A4_80, panels.collect())
}

/// Both halves of a part that exists on each side of the plane.
fn pair(half: Part) -> [Part; 2] {
    [mirrored(&half), half]
}

/// A point of a wing half with the given dihedral, `z` along the half.
fn raised(x: f64, z: f64, dihedral: f64) -> [f64; 3] {
    let tilt = dihedral.to_radians();
    [x, z * tilt.sin(), z * tilt.cos()]
}

/// A delta dart, 28 cm long and 16 cm wide, with four extra layers in the
/// front half of the wing and a keel of 25 mm depth that tapers to the nose.
/// `dihedral` in degrees raises the wing tips. `fins` adds two upright fins
/// of 5 cm by 3 cm on the wing near the tips.
pub fn dart_with(dihedral: f64, fins: bool) -> PlaneGeometry {
    let wing = part(&[[0.28, 0.0, 0.0], [0.0, 0.0, 0.0], raised(0.0, 0.08, dihedral)], 1);
    let ballast = part(&[[0.28, 0.0, 0.0], [0.14, 0.0, 0.0], raised(0.14, 0.04, dihedral)], 4);
    let keel = part(&[[0.28, 0.0, 0.0], [0.22, -0.025, 0.0], [0.0, -0.025, 0.0], [0.0, 0.0, 0.0]], 2);
    let mut parts: Vec<Part> = [pair(wing), pair(ballast)].concat();
    parts.push(keel);
    if fins {
        let foot = raised(0.0, 0.06, dihedral);
        let fin = |x: f64, y: f64| [x, foot[1] + y, foot[2]];
        parts.extend(pair(part(&[fin(0.0, 0.0), fin(0.05, 0.0), fin(0.05, 0.03), fin(0.0, 0.03)], 1)));
    }
    plane(&parts)
}

/// A rectangular wing of 10 cm chord and 24 cm span with three extra layers
/// in its front quarter. `dihedral` raises the tips, `winglets` adds upright
/// end plates of 2 cm height.
pub fn glider_with(dihedral: f64, winglets: bool) -> PlaneGeometry {
    let half = |x0: f64, x1: f64, layers: u32| {
        part(
            &[
                raised(x0, 0.0, dihedral),
                raised(x0, 0.12, dihedral),
                raised(x1, 0.12, dihedral),
                raised(x1, 0.0, dihedral),
            ],
            layers,
        )
    };
    let mut parts: Vec<Part> = [pair(half(0.0, 0.1, 1)), pair(half(0.075, 0.1, 3))].concat();
    if winglets {
        let tip = raised(0.0, 0.12, dihedral);
        let at = |x: f64, y: f64| [x, tip[1] + y, tip[2]];
        parts.extend(pair(part(&[at(0.0, 0.0), at(0.1, 0.0), at(0.1, 0.02), at(0.0, 0.02)], 1)));
    }
    plane(&parts)
}

/// A wing with a small wing ahead of it, joined by a narrow body strip.
pub fn canard() -> PlaneGeometry {
    let rect = |x0: f64, x1: f64, half_span: f64, layers: u32| {
        part(&[[x0, 0.0, -half_span], [x0, 0.0, half_span], [x1, 0.0, half_span], [x1, 0.0, -half_span]], layers)
    };
    plane(&[rect(0.0, 0.08, 0.11, 1), rect(0.08, 0.2, 0.01, 2), rect(0.2, 0.24, 0.05, 1), rect(0.2, 0.24, 0.01, 8)])
}

/// A wing with a tailplane and an upright fin behind it on a body strip.
/// `dihedral` in degrees raises the tips of the wing.
pub fn plane_with_tail(dihedral: f64) -> PlaneGeometry {
    let rect = |x0: f64, x1: f64, half_span: f64, layers: u32| {
        part(&[[x0, 0.0, -half_span], [x0, 0.0, half_span], [x1, 0.0, half_span], [x1, 0.0, -half_span]], layers)
    };
    let half = |x0: f64, x1: f64, layers: u32| {
        let at = |x: f64, z: f64| raised(x, z, dihedral);
        part(&[at(x0, 0.0), at(x0, 0.12), at(x1, 0.12), at(x1, 0.0)], layers)
    };
    let fin = part(&[[0.0, 0.0, 0.0], [0.04, 0.0, 0.0], [0.04, 0.04, 0.0], [0.0, 0.04, 0.0]], 1);
    let mut parts: Vec<Part> = [pair(half(0.14, 0.22, 1)), pair(half(0.2, 0.22, 4))].concat();
    parts.extend([rect(0.04, 0.14, 0.01, 2), rect(0.0, 0.04, 0.05, 1), fin]);
    plane(&parts)
}

/// A dart whose left wing half is shorter and narrower than the right one.
pub fn lopsided() -> PlaneGeometry {
    let right = part(&[[0.28, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.08]], 1);
    let left = part(&[[0.28, 0.0, 0.0], [0.0, 0.0, -0.05], [0.06, 0.0, 0.0]], 1);
    let nose = part(&[[0.28, 0.0, 0.0], [0.14, 0.0, 0.0], [0.14, 0.0, 0.04]], 5);
    plane(&[right, left, nose])
}

/// A flat wing with a keel of two walls that meet at the bottom and stand
/// `opening` degrees apart.
pub fn dart_with_open_keel(opening: f64) -> PlaneGeometry {
    let half = (opening / 2.0).to_radians();
    let wall = |side: f64| {
        let top = side * 0.025 * half.tan();
        part(&[[0.28, 0.0, top], [0.0, 0.0, top], [0.0, -0.025, 0.0], [0.22, -0.025, 0.0]], 1)
    };
    let wing = part(&[[0.28, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.08]], 1);
    let ballast = part(&[[0.28, 0.0, 0.0], [0.14, 0.0, 0.0], [0.14, 0.0, 0.04]], 4);
    let mut parts: Vec<Part> = [pair(wing), pair(ballast)].concat();
    parts.extend([wall(1.0), wall(-1.0)]);
    plane(&parts)
}

/// Standard air in a hall so large that only the floor, 500 m below the
/// release, can end a flight.
pub fn open_air() -> Environment {
    let hall = Hall { length: 10_000.0, width: 10_000.0, height: 1_000.0, throw_line: 100.0 };
    Environment { hall, ..Environment::default() }
}

pub fn high_throw(speed: f64, pitch: f64, yaw: f64, bank: f64) -> ThrowParams {
    ThrowParams {
        speed,
        pitch_offset: Angle::from_degrees(pitch),
        yaw_offset: Angle::from_degrees(yaw),
        bank: Angle::from_degrees(bank),
        release_height: 500.0,
        ..ThrowParams::default()
    }
}

pub fn start(plane: &PlaneGeometry, throw: ThrowParams) -> Simulation {
    let model = FlightModel::new(plane).expect("the test planes can fly");
    Simulation::new(model, throw, open_air(), AeroParams::default()).expect("the throws of the tests are valid")
}

/// Angle of attack, sideslip angle (positive while the plane moves toward its
/// right wing) and bank (positive with the right wing down), in degrees.
pub fn attitude(state: &RigidState) -> (f64, f64, f64) {
    let v = state.orientation.inverse() * state.velocity;
    let wing = state.orientation * DVec3::Z;
    ((-v.y).atan2(v.x).to_degrees(), (v.z / v.length()).asin().to_degrees(), (-wing.y).asin().to_degrees())
}

/// Kinetic and potential energy of the plane, and the kinetic energy of the
/// air that moves with it (the added mass).
pub fn energy(model: &FlightModel, environment: &Environment, state: &RigidState) -> f64 {
    let omega = state.angular_velocity;
    let v = state.orientation.inverse() * state.velocity;
    let motion = [v.x, v.y, v.z, omega.x, omega.y, omega.z];
    let air: f64 = model
        .added_mass()
        .iter()
        .zip(motion)
        .map(|(row, a)| a * row.iter().zip(motion).map(|(m, b)| m * b).sum::<f64>())
        .sum();
    model.mass() * (0.5 * state.velocity.length_squared() + environment.gravity * state.position.y)
        + 0.5 * omega.dot(model.inertia() * omega)
        + 0.5 * environment.air_density * air
}
