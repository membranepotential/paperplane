//! Planes for the tests, built by hand from flat parts. They are not folded
//! from one sheet; the flight model only needs panels.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use paper_flight::flex::{FlexError, FlexModel, Layers};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{AeroParams, Environment, FlightModel, RigidState, Simulation, SurfaceLoad, ThrowParams};
use paper_fold::{FoldProgram, Panel, Paper, PlaneGeometry, fold, parse_program, shape};
use paper_geom::{Angle, DVec2, DVec3, HALL, Hall};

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

/// The preset planes, folded and shaped.
pub fn presets() -> Vec<CorpusPlane> {
    corpus_planes().into_iter().filter(|plane| plane.preset).collect()
}

/// The preset of the program file `name`, folded and shaped.
pub fn preset(name: &str) -> PlaneGeometry {
    presets().into_iter().find(|plane| plane.name == name).unwrap_or_else(|| panic!("no preset {name}")).geometry
}

/// The flexible model of `plane` with the stiffness `params`.
pub fn flex_model(plane: &PlaneGeometry, params: StiffnessParams, layers: Layers) -> Result<FlexModel, FlexError> {
    let model = FlightModel::new(plane).expect("a flight model");
    let structure = Structure::new(plane, &model, params).expect("a structure");
    FlexModel::new(plane, structure, layers)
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

/// The fold program of every preset, by file name without its ending, in
/// the order of the names.
pub fn preset_programs() -> Vec<(String, FoldProgram)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(PRESET_DIR);
    let entries = fs::read_dir(&folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
    let mut files: Vec<PathBuf> = entries
        .map(|entry| entry.expect("a readable folder entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "ron"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            let program = parse_program(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            (path.file_stem().expect("a file name").to_string_lossy().into_owned(), program)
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
    let hall = Hall { start: -100.0, end: 9_900.0, half_width: 5_000.0, wall_height: 1_000.0, ..HALL };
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

/// Watts: the power of the force of D103 on the plane, `(−ω × p) · v`, with
/// `p` the momentum of the air that moves with it, the first three rows of
/// `ρ M_a (v, ω)`, all in the body frame. Written here from the doc, not
/// taken from the model, so that the energy tests check the model's sum.
pub fn power_of_the_turning_air(model: &FlightModel, environment: &Environment, state: &RigidState) -> f64 {
    let omega = state.angular_velocity;
    let v = state.orientation.inverse() * state.velocity;
    let motion = [v.x, v.y, v.z, omega.x, omega.y, omega.z];
    let rows = model.added_mass().map(|row| row.iter().zip(motion).map(|(m, b)| m * b).sum::<f64>());
    let momentum = DVec3::new(rows[0], rows[1], rows[2]) * environment.air_density;
    -omega.cross(momentum).dot(v)
}

/// A plane with the area and the span that make coefficients of its loads.
///
/// The coefficients follow the textbooks of flight mechanics: forces over
/// `q S`, moments over `q S b`, rates as `p b / 2V` and `r b / 2V`, per
/// radian. The sideslip `β` is positive while the plane moves toward its
/// right tip. A positive roll moment lowers the right tip, a positive yaw
/// moment turns the nose to the right. The axes are those of the body, not
/// of the air stream, and the moments are taken about the centre of mass.
pub struct Wing {
    pub model: FlightModel,
    pub area: f64,
    pub span: f64,
    /// Air speed of the measurements, m/s.
    pub speed: f64,
}

/// How the air meets a wing: angles in radians, rates as `p b / 2V` and
/// `r b / 2V`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Motion {
    pub alpha: f64,
    pub beta: f64,
    pub roll_rate: f64,
    pub yaw_rate: f64,
}

/// The load on a wing as coefficients.
#[derive(Debug, Clone, Copy)]
pub struct Coefficients {
    /// Along the upward axis of the body.
    pub normal: f64,
    /// Toward the right tip.
    pub side: f64,
    pub roll: f64,
    pub yaw: f64,
}

impl Coefficients {
    pub fn minus(self, other: Coefficients) -> Coefficients {
        Coefficients {
            normal: self.normal - other.normal,
            side: self.side - other.side,
            roll: self.roll - other.roll,
            yaw: self.yaw - other.yaw,
        }
    }

    fn over(self, step: f64) -> Coefficients {
        Coefficients {
            normal: self.normal / step,
            side: self.side / step,
            roll: self.roll / step,
            yaw: self.yaw / step,
        }
    }
}

/// The steps of the differences: 1° of angle and 0.02 of a rate.
const ANGLE_STEP: f64 = 0.017_453_292_519_943_295;
const RATE_STEP: f64 = 0.02;

impl Wing {
    /// A wing of flat parts, measured at 5 m/s.
    pub fn new(parts: &[Part], area: f64, span: f64) -> Wing {
        Wing { model: FlightModel::new(&plane(parts)).expect("the test wings can fly"), area, span, speed: 5.0 }
    }

    /// Where the centre of mass lies, in the frame of the parts.
    pub fn centre(&self) -> DVec3 {
        self.model.center_of_mass()
    }

    /// The load on each aerodynamic surface, with the point at which its
    /// normal forces act, in the body frame.
    pub fn surface_loads(&self, motion: Motion) -> Vec<(Coefficients, DVec3)> {
        let rate = 2.0 * self.speed / self.span;
        let throw = ThrowParams {
            speed: self.speed,
            pitch_offset: Angle::from_radians(motion.alpha),
            // The nose to the right of the velocity: the wing moves toward
            // its left tip.
            yaw_offset: Angle::from_radians(-motion.beta),
            // A turn about `+x` lowers the right tip; one about `−y` turns
            // the nose to the right.
            spin: DVec3::new(motion.roll_rate * rate, -motion.yaw_rate * rate, 0.0),
            release_height: 500.0,
            ..ThrowParams::default()
        };
        let environment = open_air();
        let simulation = Simulation::new(self.model.clone(), throw, environment, AeroParams::default())
            .expect("the throws of the tests are valid");
        let pressure = 0.5 * environment.air_density * self.speed * self.speed * self.area;
        let coefficients = |load: &SurfaceLoad| Coefficients {
            normal: load.force.y / pressure,
            side: load.force.z / pressure,
            roll: load.torque.x / (pressure * self.span),
            yaw: -load.torque.y / (pressure * self.span),
        };
        simulation.surface_loads().iter().map(|load| (coefficients(load), load.centre_of_pressure)).collect()
    }

    pub fn load(&self, motion: Motion) -> Coefficients {
        let none = Coefficients { normal: 0.0, side: 0.0, roll: 0.0, yaw: 0.0 };
        self.surface_loads(motion).iter().fold(none, |sum, (load, _)| Coefficients {
            normal: sum.normal + load.normal,
            side: sum.side + load.side,
            roll: sum.roll + load.roll,
            yaw: sum.yaw + load.yaw,
        })
    }

    /// For each surface: the change of its load per radian of sideslip
    /// about `at`, and where its normal forces act.
    pub fn surfaces_per_beta(&self, at: Motion) -> Vec<(Coefficients, DVec3)> {
        let side = |beta: f64| self.surface_loads(Motion { beta: at.beta + beta, ..at });
        let (plus, minus) = (side(ANGLE_STEP), side(-ANGLE_STEP));
        plus.iter().zip(&minus).map(|(p, m)| (p.0.minus(m.0).over(2.0 * ANGLE_STEP), (p.1 + m.1) / 2.0)).collect()
    }

    /// The change of the load per radian or per unit of rate, by a central
    /// difference about `at`.
    fn slope(&self, at: Motion, step: f64, moved: impl Fn(Motion, f64) -> Motion) -> Coefficients {
        self.load(moved(at, step)).minus(self.load(moved(at, -step))).over(2.0 * step)
    }

    pub fn per_alpha(&self, at: Motion) -> Coefficients {
        self.slope(at, ANGLE_STEP, |motion, step| Motion { alpha: motion.alpha + step, ..motion })
    }

    pub fn per_beta(&self, at: Motion) -> Coefficients {
        self.slope(at, ANGLE_STEP, |motion, step| Motion { beta: motion.beta + step, ..motion })
    }

    pub fn per_roll_rate(&self, at: Motion) -> Coefficients {
        self.slope(at, RATE_STEP, |motion, step| Motion { roll_rate: motion.roll_rate + step, ..motion })
    }

    pub fn per_yaw_rate(&self, at: Motion) -> Coefficients {
        self.slope(at, RATE_STEP, |motion, step| Motion { yaw_rate: motion.yaw_rate + step, ..motion })
    }
}

/// The sideways state of a plane: its velocity toward the right tip in m/s,
/// its roll rate and its yaw rate about the axes of the body in rad/s, and
/// its bank in radians.
fn sideways(state: &RigidState) -> [f64; 4] {
    let velocity = state.orientation.inverse() * state.velocity;
    let wing = state.orientation * DVec3::Z;
    [velocity.z, state.angular_velocity.x, state.angular_velocity.y, (-wing.y).asin()]
}

/// The sideways motion of a plane about the straight flight of `throw`,
/// linearised: the matrix `A` of `ẏ = A y` for the state of [`sideways`].
/// The flight model itself is asked: each of four small disturbances of
/// the release (sideslip, bank, roll rate, yaw rate) is flown for one step.
pub fn sideways_matrix(model: &FlightModel, throw: ThrowParams) -> [[f64; 4]; 4] {
    let (angle, rate) = (1e-3, 1e-2);
    let disturbed = |which: usize, sign: f64| {
        let mut throw = ThrowParams { release_height: 500.0, ..throw };
        match which {
            0 => throw.yaw_offset = Angle::from_radians(sign * angle),
            1 => throw.bank = Angle::from_radians(sign * angle),
            2 => throw.spin.x = sign * rate,
            _ => throw.spin.y = sign * rate,
        }
        let mut simulation = Simulation::new(model.clone(), throw, open_air(), AeroParams::default())
            .expect("the throws of the tests are valid");
        let before = sideways(simulation.state());
        simulation.step();
        let after = sideways(simulation.state());
        let change: [f64; 4] = std::array::from_fn(|i| (after[i] - before[i]) / paper_flight::PHYSICS_DT);
        (before, change)
    };
    // Columns: the difference of the states and of their rates between the
    // two signs of each disturbance.
    let mut states = [[0.0; 4]; 4];
    let mut rates = [[0.0; 4]; 4];
    for which in 0..4 {
        let ((plus, plus_rate), (minus, minus_rate)) = (disturbed(which, 1.0), disturbed(which, -1.0));
        for row in 0..4 {
            states[row][which] = plus[row] - minus[row];
            rates[row][which] = plus_rate[row] - minus_rate[row];
        }
    }
    // `A = rates · states⁻¹`: each row of `A` solves `statesᵀ · row = rate row`.
    let transposed: [[f64; 4]; 4] = std::array::from_fn(|i| std::array::from_fn(|j| states[j][i]));
    std::array::from_fn(|row| solve4(transposed, rates[row]))
}

/// Solves `a · x = b` by Gaussian elimination with row pivoting.
fn solve4(mut a: [[f64; 4]; 4], mut b: [f64; 4]) -> [f64; 4] {
    for col in 0..4 {
        let pivot = (col..4).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs())).unwrap_or(col);
        a.swap(col, pivot);
        b.swap(col, pivot);
        let (pivot_row, pivot_value) = (a[col], b[col]);
        for row in col + 1..4 {
            let factor = a[row][col] / pivot_row[col];
            for (entry, above) in a[row].iter_mut().zip(pivot_row).skip(col) {
                *entry -= factor * above;
            }
            b[row] -= factor * pivot_value;
        }
    }
    let mut x = [0.0; 4];
    for row in (0..4).rev() {
        let rest: f64 = (row + 1..4).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - rest) / a[row][row];
    }
    x
}

/// The four roots of the motion `ẏ = A y`, each as real and imaginary part
/// in 1/s, in rising order of the real part. A motion with the root `λ`
/// grows as `e^(λ t)`.
pub fn roots(matrix: &[[f64; 4]; 4]) -> [(f64, f64); 4] {
    // The characteristic polynomial `λ⁴ + c₁ λ³ + c₂ λ² + c₃ λ + c₄` by the
    // method of Faddeev and LeVerrier.
    let multiply = |a: &[[f64; 4]; 4], b: &[[f64; 4]; 4]| -> [[f64; 4]; 4] {
        std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum()))
    };
    let trace = |a: &[[f64; 4]; 4]| (0..4).map(|i| a[i][i]).sum::<f64>();
    let mut coefficients = [0.0; 4];
    let mut power = *matrix;
    for (k, coefficient) in coefficients.iter_mut().enumerate() {
        *coefficient = -trace(&power) / (k as f64 + 1.0);
        let mut shifted = power;
        for (i, row) in shifted.iter_mut().enumerate() {
            row[i] += *coefficient;
        }
        power = multiply(matrix, &shifted);
    }
    // The roots by the iteration of Durand and Kerner, with complex numbers
    // as pairs.
    let times = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let over = |a: (f64, f64), b: (f64, f64)| {
        let size = b.0 * b.0 + b.1 * b.1;
        ((a.0 * b.0 + a.1 * b.1) / size, (a.1 * b.0 - a.0 * b.1) / size)
    };
    let value = |z: (f64, f64)| {
        coefficients.iter().fold((1.0, 0.0), |sum, &c| {
            let next = times(sum, z);
            (next.0 + c, next.1)
        })
    };
    let scale = 1.0 + coefficients.iter().fold(0.0f64, |largest, c| largest.max(c.abs()));
    let mut found: [(f64, f64); 4] = std::array::from_fn(|k| {
        let turn = 0.4 + 1.7 * k as f64;
        (scale.powf(0.25) * turn.cos(), scale.powf(0.25) * turn.sin())
    });
    for _ in 0..2000 {
        for k in 0..4 {
            let others = (0..4)
                .filter(|&j| j != k)
                .fold((1.0, 0.0), |product, j| times(product, (found[k].0 - found[j].0, found[k].1 - found[j].1)));
            let step = over(value(found[k]), others);
            found[k] = (found[k].0 - step.0, found[k].1 - step.1);
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    found
}
