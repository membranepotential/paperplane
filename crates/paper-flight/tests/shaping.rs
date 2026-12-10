//! Shaping a preset with the sliders of the fold screen: the forces and
//! moments of the flight model must follow every angle the player can set
//! without a jump (D55).
//!
//! Every test prints what it measured; run with `--nocapture` to see it.

mod common;

use common::{open_air, preset_programs};
use paper_flight::{AeroParams, Environment, FlightModel, Simulation, ThrowParams};
use paper_fold::{Direction, FoldProgram, HingeAngle, Packet, PlaneGeometry, Shape, Step, fold, shape, symmetry};
use paper_geom::{Angle, DVec3};

/// A fold pressed flat, in degrees: the shape has no hinge for it.
const SHUT: f64 = 180.0;
/// How far the fold screen lets a bend go either way, in degrees.
const BEND_LIMIT: f64 = 45.0;

/// One slider of the shape screen: the folds of these steps opened to one
/// angle, or these bends bent to one signed angle (valley positive), as the
/// fold screen moves the two sides of a plane together or one alone.
#[derive(Debug, Clone, PartialEq)]
enum Knob {
    Hinges(Vec<usize>),
    Bends(Vec<usize>),
}

impl Knob {
    fn name(&self) -> String {
        match self {
            Knob::Hinges(steps) => format!("hinge {steps:?}"),
            Knob::Bends(bends) => format!("bend {bends:?}"),
        }
    }

    /// The range of the slider, in degrees.
    fn range(&self) -> (f64, f64) {
        match self {
            Knob::Hinges(_) => (0.0, SHUT),
            Knob::Bends(_) => (-BEND_LIMIT, BEND_LIMIT),
        }
    }

    /// The part of the range in which the loads follow the slider without
    /// a jump, in degrees: all of it for a bend, and [`HINGE_WINDOW`] for a
    /// fold.
    fn window(&self) -> (f64, f64) {
        match self {
            Knob::Hinges(_) => HINGE_WINDOW,
            Knob::Bends(_) => self.range(),
        }
    }

    /// The angle the program gives the first fold or bend, in degrees.
    fn angle(&self, program: &FoldProgram) -> f64 {
        match self {
            Knob::Hinges(steps) => program
                .shape
                .hinges
                .iter()
                .find(|hinge| hinge.step == steps[0])
                .map_or(SHUT, |hinge| hinge.angle.degrees()),
            Knob::Bends(bends) => {
                let bend = &program.shape.bends[bends[0]];
                match bend.direction {
                    Direction::Valley => bend.angle.degrees(),
                    Direction::Mountain => -bend.angle.degrees(),
                }
            }
        }
    }

    /// The shape of `program` with this slider at `degrees`. A bend whose
    /// sign changes turns the other way, its partner with it.
    fn set(&self, program: &FoldProgram, degrees: f64) -> Shape {
        let mut shape = program.shape.clone();
        match self {
            Knob::Hinges(steps) => {
                shape.hinges.retain(|hinge| !steps.contains(&hinge.step));
                if degrees < SHUT {
                    let angle = Angle::from_degrees(degrees);
                    shape.hinges.extend(steps.iter().map(|&step| HingeAngle { step, angle }));
                }
                shape.hinges.sort_by_key(|hinge| hinge.step);
            }
            Knob::Bends(bends) => {
                let wanted = if degrees < 0.0 { Direction::Mountain } else { Direction::Valley };
                let turns = shape.bends[bends[0]].direction != wanted;
                for &bend in bends {
                    let bend = &mut shape.bends[bend];
                    bend.angle = Angle::from_degrees(degrees.abs());
                    if turns {
                        bend.direction = match bend.direction {
                            Direction::Valley => Direction::Mountain,
                            Direction::Mountain => Direction::Valley,
                        };
                    }
                }
            }
        }
        shape
    }
}

/// Every slider of the shape screen of `program`: each fold that the shape
/// opens and each bend, with its mirror partner and alone.
fn knobs(program: &FoldProgram) -> Vec<Knob> {
    let symmetry = symmetry(program).expect("a preset folds");
    let with_partner = |one: usize, partner: Option<usize>| -> Vec<Vec<usize>> {
        match partner {
            Some(other) if other > one => vec![vec![one, other], vec![one], vec![other]],
            Some(_) => Vec::new(),
            None => vec![vec![one]],
        }
    };
    let opened = program.shape.hinges.iter().map(|hinge| hinge.step);
    let hinges = opened.filter(|&step| matches!(program.steps[step], Step::Fold { .. })).flat_map(|step| {
        let partner = symmetry.partner_of(step).filter(|other| program.shape.hinges.iter().any(|h| h.step == *other));
        with_partner(step, partner)
    });
    let bend_partner = |bend: usize| {
        symmetry.bend_pairs.iter().find_map(|&(a, b)| (a == bend).then_some(b).or((b == bend).then_some(a)))
    };
    let bends = (0..program.shape.bends.len()).flat_map(|bend| with_partner(bend, bend_partner(bend)));
    hinges.map(Knob::Hinges).chain(bends.map(Knob::Bends)).collect()
}

/// The air speed and the angle of attack of the fixed state, m/s and
/// degrees: near the glide of the presets.
const SPEED: f64 = 7.0;
const ALPHA: f64 = 5.0;
/// The sideslip of the difference that gives the roll moment per
/// sideslip, degrees.
const SIDESLIP: f64 = 2.0;

/// The air force and its torque about the centre of mass in the body frame
/// at [`SPEED`], the angle of attack `alpha` and the sideslip `beta`, both
/// in degrees, positive while the plane moves toward its right wing.
fn load(model: &FlightModel, alpha: f64, beta: f64) -> (DVec3, DVec3) {
    let throw = ThrowParams {
        speed: SPEED,
        pitch_offset: Angle::from_degrees(alpha),
        yaw_offset: Angle::from_degrees(-beta),
        release_height: 500.0,
        ..ThrowParams::default()
    };
    let simulation = Simulation::new(model.clone(), throw, open_air(), AeroParams::default()).expect("a valid release");
    simulation.surface_loads().iter().fold((DVec3::ZERO, DVec3::ZERO), |(f, t), l| (f + l.force, t + l.torque))
}

/// What the scan reads of one shape.
#[derive(Debug, Clone, Copy)]
struct Reading {
    /// At the fixed state: newtons, and newton metres.
    lift: f64,
    drag: f64,
    pitch: f64,
    /// Newton metres per degree of sideslip: a torque about `+x` lowers the
    /// right wing.
    roll_per_sideslip: f64,
    /// At the glide: degrees, m/s, no unit. `NaN` if the plane has none.
    trim: f64,
    glide_speed: f64,
    glide_ratio: f64,
}

impl Reading {
    const NAMES: [&str; 7] = ["lift", "drag", "pitch", "roll/beta", "trim", "speed", "ratio"];

    fn values(&self) -> [f64; 7] {
        [self.lift, self.drag, self.pitch, self.roll_per_sideslip, self.trim, self.glide_speed, self.glide_ratio]
    }

    /// The loads at the fixed state, in the order of [`Reading::NAMES`].
    fn loads(&self) -> [f64; 4] {
        [self.lift, self.drag, self.pitch, self.roll_per_sideslip]
    }
}

fn read(plane: &PlaneGeometry, with_glide: bool) -> Option<Reading> {
    let model = FlightModel::new(plane).ok()?;
    let (force, torque) = load(&model, ALPHA, 0.0);
    let (sin, cos) = ALPHA.to_radians().sin_cos();
    let roll = |beta: f64| load(&model, ALPHA, beta).1.x;
    let (trim, glide_speed, glide_ratio) = if with_glide {
        let trim = model.handling(&Environment::default(), &AeroParams::default()).balance.trim;
        let glide = trim.and_then(|trim| trim.glide);
        (
            trim.map_or(f64::NAN, |trim| trim.angle_of_attack.degrees()),
            glide.map_or(f64::NAN, |glide| glide.speed),
            glide.map_or(f64::NAN, |glide| glide.ratio()),
        )
    } else {
        (f64::NAN, f64::NAN, f64::NAN)
    };
    Some(Reading {
        lift: force.dot(DVec3::new(sin, cos, 0.0)),
        drag: force.dot(DVec3::new(-cos, sin, 0.0)),
        pitch: torque.z,
        roll_per_sideslip: (roll(SIDESLIP) - roll(-SIDESLIP)) / (2.0 * SIDESLIP),
        trim,
        glide_speed,
        glide_ratio,
    })
}

/// The packet of a program and a plane for a shape of it.
fn shaped(packet: &Packet, shape_of: &Shape) -> Option<PlaneGeometry> {
    shape(packet, shape_of).ok()
}

/// Prints one line per preset, slider and angle: `SCAN preset;slider;degrees;values…`.
/// The step and whether the glide is read come from the environment:
/// `SCAN_STEP` in degrees (default 1), `SCAN_GLIDE` set to read it,
/// `SCAN_ONLY` a preset name, `SCAN_KNOB` a slider by its printed name,
/// such as `hinge [6, 7]`, `SCAN_FROM` and `SCAN_TO` a range.
#[test]
#[ignore = "a tool: scans every slider of every preset and prints the readings"]
fn scan() {
    let step: f64 = std::env::var("SCAN_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let with_glide = std::env::var("SCAN_GLIDE").is_ok();
    let only = std::env::var("SCAN_ONLY").ok();
    let knob_only = std::env::var("SCAN_KNOB").ok();
    let bound = |name: &str| std::env::var(name).ok().and_then(|s| s.parse::<f64>().ok());
    println!("SCAN preset;slider;degrees;{}", Reading::NAMES.join(";"));
    for (name, program) in preset_programs() {
        if only.as_ref().is_some_and(|only| *only != name) {
            continue;
        }
        let packet = fold(&program).expect("a preset folds");
        for knob in knobs(&program) {
            if knob_only.as_ref().is_some_and(|only| *only != knob.name()) {
                continue;
            }
            let (low, high) = knob.range();
            let (low, high) = (bound("SCAN_FROM").unwrap_or(low), bound("SCAN_TO").unwrap_or(high));
            let count = ((high - low) / step).round() as usize;
            for k in 0..=count {
                let degrees = low + k as f64 * step;
                let Some(plane) = shaped(&packet, &knob.set(&program, degrees)) else { continue };
                let Some(reading) = read(&plane, with_glide) else { continue };
                let values: Vec<String> = reading.values().iter().map(|v| format!("{v:.6e}")).collect();
                println!("SCAN {name};{};{degrees:.4};{}", knob.name(), values.join(";"));
            }
            println!("KNOB {name};{};as shaped {:.2}", knob.name(), knob.angle(&program));
        }
    }
}

/// The angles of a fold between which the loads must not jump, in degrees.
/// Below and above them the lattice still has rules that switch at one
/// angle, which D55 lists as open: paper that covers paper (from about 126°
/// on), and steps of the pitch moment of a few hundredths of a millinewton
/// metre while the wings lie almost flat (below 25°).
const HINGE_WINDOW: (f64, f64) = (25.0, 125.0);

/// The largest change of a load over one degree of a slider, as a share of
/// the largest magnitude the load reaches in the window of the slider. The
/// steepest smooth change of the presets is 0.145 (the pitch moment of the
/// classic dart as its wings close past 31°); the jumps D55 removed were
/// 0.33 to 1.23.
const LARGEST_STEP: f64 = 0.2;

/// The steps of one slider of a preset that break [`LARGEST_STEP`], and the
/// largest step of each load.
fn jumps(name: &str, program: &FoldProgram, knob: &Knob) -> (Vec<String>, [f64; 4]) {
    let packet = fold(program).expect("a preset folds");
    let (low, high) = knob.window();
    let readings: Vec<(f64, [f64; 4])> = (low as i32..=high as i32)
        .map(f64::from)
        .filter_map(|degrees| Some((degrees, read(&shaped(&packet, &knob.set(program, degrees))?, false)?.loads())))
        .collect();
    let mut largest = [0.0_f64; 4];
    let mut broken = Vec::new();
    for load in 0..4 {
        let scale = readings.iter().map(|(_, loads)| loads[load].abs()).fold(0.0, f64::max);
        for pair in readings.windows(2) {
            let ((from, before), (to, after)) = (pair[0], pair[1]);
            if to - from > 1.0 || scale == 0.0 {
                continue;
            }
            let step = (after[load] - before[load]).abs() / scale;
            largest[load] = largest[load].max(step);
            if step > LARGEST_STEP {
                let what = Reading::NAMES[load];
                broken.push(format!("{name} {}: {what} {from}° to {to}°: {step:.3} of its range", knob.name()));
            }
        }
    }
    (broken, largest)
}

#[test]
fn every_slider_of_every_preset_moves_the_loads_without_a_jump() {
    let programs = preset_programs();
    let scans: Vec<(Vec<String>, [f64; 4])> = std::thread::scope(|scope| {
        let threads: Vec<_> = programs
            .iter()
            .flat_map(|(name, program)| knobs(program).into_iter().map(move |knob| (name, program, knob)))
            .map(|(name, program, knob)| scope.spawn(move || jumps(name, program, &knob)))
            .collect();
        threads.into_iter().map(|thread| thread.join().expect("a scan finishes")).collect()
    });
    let largest = scans.iter().fold([0.0_f64; 4], |acc, (_, steps)| std::array::from_fn(|i| acc[i].max(steps[i])));
    println!("largest step per degree, as a share of the range: {:?} {largest:.3?}", &Reading::NAMES[..4]);
    let broken: Vec<&String> = scans.iter().flat_map(|(broken, _)| broken).collect();
    assert!(broken.is_empty(), "loads that jump: {broken:#?}");
}
