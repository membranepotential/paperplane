//! The fold program corpus: every preset and every program in
//! `tests/corpus/` runs through `parse_program`, `fold` and `shape`, and is
//! checked against its entry in `tests/corpus/manifest.ron`. A program must
//! never make the engine panic; one that cannot be built must be refused
//! with the error its entry names.
//!
//! An entry with a `defect` names a known defect of the engine that makes
//! the program fail its (correct) expectation today. Such entries are
//! reported as known failures and do not fail the test. Once the defect is
//! fixed and the program meets its expectation, the test fails until the
//! `defect` field is removed, so the manifest stays true.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use paper_fold::{
    FoldError, FoldFailure, FoldProgram, PaperError, ParseError, PlaneGeometry, ProgramError, ShapeError, Step, fold,
    parse_program, shape,
};
use paper_geom::DVec3;
use serde::Deserialize;

/// Relative to the crate root.
const MANIFEST: &str = "tests/corpus/manifest.ron";
/// The folders whose `.ron` files must all appear in the manifest.
const PROGRAM_DIRS: [&str; 2] = ["presets", "tests/corpus"];
/// How long all programs together may take to fold and shape in a test
/// build. A program still running then counts as failed.
const TIME_BUDGET: Duration = Duration::from_secs(20);

#[derive(Debug, Deserialize)]
struct Entry {
    /// Relative to the crate root.
    file: String,
    about: String,
    expect: Expectation,
    #[serde(default)]
    defect: Option<Defect>,
}

/// What a program must do. For a program that hits a known defect, this is
/// the correct behaviour, not today's.
#[derive(Debug, Clone, Deserialize)]
enum Expectation {
    /// Folds and shapes without error.
    Builds {
        /// The number of `Step::Fold` steps, guide creases not counted.
        folds: usize,
        /// Whether the shaped plane is mirror-symmetric about a plane
        /// through its nose-to-tail axis, see [`is_mirror_symmetric`].
        symmetric: bool,
        /// Where the centre of mass lies along the nose-to-tail axis, as a
        /// range of fractions of the plane's length from the nose.
        centre_of_mass: (f64, f64),
    },
    /// The text is refused when it is read, before anything is folded.
    ParseFails(ExpectedParseError),
    /// The fold refuses the step at this position.
    FoldFails { step: usize, error: ExpectedFoldError },
    /// The program folds, but the shape is refused.
    ShapeFails(ExpectedShapeError),
}

/// Known defects of the engine (2026-12), each fixed in its own workstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
enum Defect {
    /// Opening two folds at once is refused as a collision although the
    /// opened flaps do not touch: each flap is checked against the other one
    /// as if that stayed in place.
    HingesCollideWithEachOther,
    /// A bend is never checked for collisions, so it can pass through paper.
    BendNotChecked,
    /// A fold whose crease no later fold crosses is refused as locked when
    /// a later fold moved its flap together with the paper it hinges on.
    FalseLock,
    /// `EdgeOnto` picks one of the two bisectors from the order of the two
    /// moving points, so the same edge in the other order folds elsewhere.
    EdgeOntoPointOrder,
    /// A fold line along the packet's outline is refused as
    /// `LineMissesPaper`, even when the chosen flaps lie on one side of it
    /// and the rest on the other, as when a fold is opened again.
    FoldAlongOutline,
}

/// What [`parse_program`] finds wrong with a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
enum ExpectedParseError {
    /// Not RON, not of the shape of a fold program, or a number that its
    /// type refuses, such as a paper weight below zero.
    Syntax,
    PaperSize,
    PaperWeight,
    PaperThickness,
    TooLong,
    /// A point of the step's line lies off the sheet or is not finite.
    Step {
        step: usize,
    },
    HingeAngle {
        step: usize,
    },
    Bend {
        bend: usize,
    },
    BendAngle {
        bend: usize,
    },
    Orientation,
}

impl From<&ParseError> for ExpectedParseError {
    fn from(error: &ParseError) -> Self {
        match *error {
            ParseError::Syntax(_) => ExpectedParseError::Syntax,
            ParseError::Invalid(ProgramError::Paper(PaperError::Size { .. })) => ExpectedParseError::PaperSize,
            ParseError::Invalid(ProgramError::Paper(PaperError::Grammage { .. })) => ExpectedParseError::PaperWeight,
            ParseError::Invalid(ProgramError::Paper(PaperError::Thickness { .. })) => {
                ExpectedParseError::PaperThickness
            }
            ParseError::Invalid(ProgramError::TooLong { .. }) => ExpectedParseError::TooLong,
            ParseError::Invalid(ProgramError::Step { step, .. }) => ExpectedParseError::Step { step },
            ParseError::Invalid(ProgramError::HingeAngle { step }) => ExpectedParseError::HingeAngle { step },
            ParseError::Invalid(ProgramError::Bend { bend, .. }) => ExpectedParseError::Bend { bend },
            ParseError::Invalid(ProgramError::BendAngle { bend }) => ExpectedParseError::BendAngle { bend },
            ParseError::Invalid(ProgramError::Orientation(_)) => ExpectedParseError::Orientation,
        }
    }
}

/// Mirrors [`FoldError`], which has no `Deserialize`.
#[derive(Debug, Clone, Copy, Deserialize)]
enum ExpectedFoldError {
    LineUndefined,
    LineMissesPaper,
    NoSuchFlap { index: usize },
    NoFlapChosen,
    WouldTear,
    Blocked { by: usize },
    TooThick { layers: usize },
}

impl From<ExpectedFoldError> for FoldError {
    fn from(error: ExpectedFoldError) -> Self {
        match error {
            ExpectedFoldError::LineUndefined => FoldError::LineUndefined,
            ExpectedFoldError::LineMissesPaper => FoldError::LineMissesPaper,
            ExpectedFoldError::NoSuchFlap { index } => FoldError::NoSuchFlap { index },
            ExpectedFoldError::NoFlapChosen => FoldError::NoFlapChosen,
            ExpectedFoldError::WouldTear => FoldError::WouldTear,
            ExpectedFoldError::Blocked { by } => FoldError::Blocked { by },
            ExpectedFoldError::TooThick { layers } => FoldError::TooThick { layers },
        }
    }
}

/// Mirrors [`ShapeError`] without its internal `Panel` variant.
#[derive(Debug, Clone, Copy, Deserialize)]
enum ExpectedShapeError {
    NotAFold { step: usize },
    DuplicateHinge { step: usize },
    HingeAngleOutOfRange { step: usize },
    Locked { step: usize },
    LaidFlat { step: usize },
    Collides { step: usize },
    BendCollides { bend: usize },
    Bend { bend: usize, error: ExpectedFoldError },
    BendAngleOutOfRange { bend: usize },
    BendCrosses { bend: usize },
    Orientation(ExpectedFoldError),
}

impl From<ExpectedShapeError> for ShapeError {
    fn from(error: ExpectedShapeError) -> Self {
        match error {
            ExpectedShapeError::NotAFold { step } => ShapeError::NotAFold { step },
            ExpectedShapeError::DuplicateHinge { step } => ShapeError::DuplicateHinge { step },
            ExpectedShapeError::HingeAngleOutOfRange { step } => ShapeError::HingeAngleOutOfRange { step },
            ExpectedShapeError::Locked { step } => ShapeError::Locked { step },
            ExpectedShapeError::LaidFlat { step } => ShapeError::LaidFlat { step },
            ExpectedShapeError::Collides { step } => ShapeError::Collides { step },
            ExpectedShapeError::BendCollides { bend } => ShapeError::BendCollides { bend },
            ExpectedShapeError::Bend { bend, error } => ShapeError::Bend { bend, error: error.into() },
            ExpectedShapeError::BendAngleOutOfRange { bend } => ShapeError::BendAngleOutOfRange { bend },
            ExpectedShapeError::BendCrosses { bend } => ShapeError::BendCrosses { bend },
            ExpectedShapeError::Orientation(error) => ShapeError::Orientation(error.into()),
        }
    }
}

fn crate_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn manifest() -> Vec<Entry> {
    let text = std::fs::read_to_string(crate_root().join(MANIFEST)).expect("the manifest is readable");
    ron::from_str(&text).unwrap_or_else(|error| panic!("{MANIFEST}: {error}"))
}

/// Every `.ron` program in the corpus folders, relative to the crate root.
fn program_files() -> BTreeSet<String> {
    PROGRAM_DIRS
        .iter()
        .flat_map(|dir| {
            std::fs::read_dir(crate_root().join(dir))
                .unwrap_or_else(|error| panic!("{dir}: {error}"))
                .map(|entry| entry.expect("a readable folder entry").path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "ron"))
                .map(move |path| format!("{dir}/{}", path.file_name().unwrap().to_string_lossy()))
        })
        .filter(|file| file != MANIFEST)
        .collect()
}

#[test]
fn every_program_is_in_the_manifest() {
    let listed: Vec<String> = manifest().into_iter().map(|entry| entry.file).collect();
    let unique: BTreeSet<String> = listed.iter().cloned().collect();
    assert_eq!(unique.len(), listed.len(), "a file is listed twice in {MANIFEST}");
    let files = program_files();
    let missing: Vec<&String> = files.difference(&unique).collect();
    let stale: Vec<&String> = unique.difference(&files).collect();
    assert!(missing.is_empty(), "programs missing from {MANIFEST}: {missing:?}");
    assert!(stale.is_empty(), "{MANIFEST} lists files that do not exist: {stale:?}");
}

#[test]
fn every_program_meets_its_expectation() {
    let entries = manifest();
    // Each program runs on its own thread, so that one slow program cannot
    // hold up the report on the others.
    let (sender, receiver) = mpsc::channel();
    for (index, entry) in entries.iter().enumerate() {
        let (sender, path) = (sender.clone(), crate_root().join(&entry.file));
        let expect = entry.expect.clone();
        std::thread::spawn(move || {
            let _ = sender.send((index, check(&path, &expect)));
        });
    }
    drop(sender);
    let deadline = Instant::now() + TIME_BUDGET;
    let mut outcomes: Vec<Option<Result<(), String>>> = entries.iter().map(|_| None).collect();
    while let Ok((index, outcome)) = receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        outcomes[index] = Some(outcome);
    }

    let mut problems = Vec::new();
    println!("{:<52} result", "program");
    for (entry, outcome) in entries.iter().zip(outcomes) {
        let outcome = outcome.unwrap_or_else(|| Err(format!("did not finish within {} s", TIME_BUDGET.as_secs())));
        let line = match (outcome, entry.defect) {
            (Ok(()), None) => "ok".to_string(),
            (Err(why), None) => {
                problems.push(format!("{}: {why}", entry.file));
                format!("FAILED: {why}")
            }
            (Err(why), Some(defect)) => format!("known failure ({defect:?}): {why}"),
            (Ok(()), Some(defect)) => {
                let why = format!("meets its expectation, so {defect:?} no longer shows: remove the defect field");
                problems.push(format!("{}: {why}", entry.file));
                format!("FAILED: {why}")
            }
        };
        println!("{:<52} {line}   ({})", entry.file, entry.about);
    }
    assert!(problems.is_empty(), "{} programs do not meet their expectation:\n{}", problems.len(), problems.join("\n"));
}

/// Runs one program and compares it with its expectation.
fn check(path: &Path, expect: &Expectation) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("cannot read: {error}"))?;
    let parsed = parse_program(&text);
    if let Expectation::ParseFails(expected) = expect {
        return match parsed {
            Ok(_) => Err(format!("parses, but should be refused with {expected:?}")),
            Err(error) if ExpectedParseError::from(&error) == *expected => Ok(()),
            Err(error) => Err(format!("refused with \"{error}\", expected {expected:?}")),
        };
    }
    let program = parsed.map_err(|error| format!("does not parse: {error}"))?;
    let folded = fold(&program);
    match expect {
        Expectation::ParseFails(_) => Ok(()),
        Expectation::FoldFails { step, error } => match folded {
            Ok(_) => Err(format!("folds, but step {step} should fail with {error:?}")),
            Err(FoldFailure::Step { step: at, error: actual }) if at == *step && actual == FoldError::from(*error) => {
                Ok(())
            }
            Err(failure) => Err(format!("{failure:?}, expected step {step} to fail with {error:?}")),
        },
        Expectation::ShapeFails(error) => {
            let packet = folded.map_err(|failure| format!("does not fold: {failure}"))?;
            match shape(&packet, &program.shape) {
                Ok(_) => Err(format!("shapes, but should fail with {error:?}")),
                Err(actual) if actual == ShapeError::from(*error) => Ok(()),
                Err(actual) => Err(format!("{actual:?}, expected {error:?}")),
            }
        }
        Expectation::Builds { folds, symmetric, centre_of_mass } => {
            let packet = folded.map_err(|failure| format!("does not fold: {failure}"))?;
            if packet.step_count() != program.steps.len() {
                return Err(format!("the packet records {} of {} steps", packet.step_count(), program.steps.len()));
            }
            let fold_steps = program.steps.iter().filter(|step| matches!(step, Step::Fold { .. })).count();
            if fold_steps != *folds {
                return Err(format!("{fold_steps} fold steps, the manifest says {folds}"));
            }
            serde_json::from_str::<serde_json::Value>(&packet.to_fold_json())
                .map_err(|error| format!("the FOLD export is not JSON: {error}"))?;
            let plane = shape(&packet, &program.shape).map_err(|error| format!("does not shape: {error}"))?;
            check_plane(&program, &plane, *symmetric, *centre_of_mass)
        }
    }
}

fn check_plane(
    program: &FoldProgram,
    plane: &PlaneGeometry,
    symmetric: bool,
    (front, back): (f64, f64),
) -> Result<(), String> {
    let paper = program.paper;
    let area: f64 = plane.panels().iter().map(|panel| panel.area()).sum();
    if (area - paper.size.area()).abs() > 1e-9 {
        return Err(format!("the panels cover {area} m², the sheet {} m²", paper.size.area()));
    }
    if (plane.mass() - paper.mass()).abs() > 1e-12 {
        return Err(format!("the plane weighs {} kg, the sheet {} kg", plane.mass(), paper.mass()));
    }
    let measured = is_mirror_symmetric(plane);
    if measured != symmetric {
        return Err(format!("mirror-symmetric is {measured}, the manifest says {symmetric}"));
    }
    let position = centre_of_mass_from_nose(plane);
    if !(front..=back).contains(&position) {
        return Err(format!(
            "the centre of mass lies {position:.3} of the length from the nose, not in {front}..{back}"
        ));
    }
    Ok(())
}

fn corners(plane: &PlaneGeometry) -> impl Iterator<Item = DVec3> + '_ {
    plane.panels().iter().flat_map(|panel| panel.outline().iter().copied())
}

fn centre_of_mass(plane: &PlaneGeometry) -> DVec3 {
    let weighted: DVec3 = plane.panels().iter().map(|panel| panel.centroid() * panel.area()).sum();
    weighted / plane.panels().iter().map(|panel| panel.area()).sum::<f64>()
}

/// The centre of mass along the plane's `x` axis (nose), as a fraction of
/// the plane's length measured from the nose.
fn centre_of_mass_from_nose(plane: &PlaneGeometry) -> f64 {
    let (tail, nose) = corners(plane).fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.x), hi.max(p.x)));
    (nose - centre_of_mass(plane).x) / (nose - tail)
}

/// Compares the two halves of the plane on either side of the middle plane
/// of its span, `z = mid`. The paper close to that plane (the keel, whose
/// layers stack sideways, and the wing roots) is left out. Beyond it, both
/// halves must hold the same area at the same mean position along `x` and
/// `y`, at the same mean distance from the middle plane, and tilted the same
/// way: the area-weighted sums of `n nᵀ` over the panel normals `n` must be
/// mirror images. The tilt catches a bend on one wing that moves too little
/// paper to shift the mean position.
fn is_mirror_symmetric(plane: &PlaneGeometry) -> bool {
    /// Mean positions may differ by this much. A packet that is folded the
    /// same way on both sides is stacked the same way on both sides; what is
    /// left comes from coordinates in the program files, which are rounded.
    const POSITION_TOLERANCE: f64 = 1e-4;
    /// The halves' areas, and each entry of their tilt sums, may differ by
    /// this fraction of the halves' area.
    const AREA_TOLERANCE: f64 = 1e-4;
    /// The band around the middle plane is at least this wide on each side.
    const MIN_BAND: f64 = 3e-3;

    let (lo, hi) = corners(plane).fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.z), hi.max(p.z)));
    let mid = (lo + hi) / 2.0;
    let stack = plane.panels().iter().map(|panel| panel.stack_rank()).max().unwrap_or(0) + 1;
    let band = (2.0 * f64::from(stack) * plane.paper().thickness.metres()).max(MIN_BAND);
    let half = |side: f64| {
        let mut half = Half::default();
        for panel in plane.panels() {
            let part = clip(panel.outline(), |p| side * (p.z - mid) - band);
            // Mirroring the right half onto the left flips z.
            let n = panel.normal() * DVec3::new(1.0, 1.0, -side);
            let tilt = glam::DMat3::from_cols(n * n.x, n * n.y, n * n.z);
            for i in 1..part.len().saturating_sub(1) {
                let (a, b, c) = (part[0], part[i], part[i + 1]);
                let area = (b - a).cross(c - a).length() / 2.0;
                let centroid = (a + b + c) / 3.0;
                half.area += area;
                half.moment += area * DVec3::new(centroid.x, centroid.y, (centroid.z - mid).abs());
                half.tilt += tilt * area;
            }
        }
        half
    };
    let (left, right) = (half(-1.0), half(1.0));
    let total = left.area + right.area;
    if total == 0.0 {
        return true;
    }
    let tilts_match = (left.tilt - right.tilt).to_cols_array().iter().all(|d| d.abs() <= AREA_TOLERANCE * total);
    (left.area - right.area).abs() <= AREA_TOLERANCE * total
        && left.area > 0.0
        && right.area > 0.0
        && (left.moment / left.area - right.moment / right.area).abs().max_element() <= POSITION_TOLERANCE
        && tilts_match
}

/// Sums over the paper on one side of the middle plane.
#[derive(Debug, Default)]
struct Half {
    area: f64,
    /// Area times (x, y, distance from the middle plane).
    moment: DVec3,
    /// Area times `n nᵀ`, z mirrored for the right half.
    tilt: glam::DMat3,
}

/// The part of a convex polygon where `keep` is at least zero
/// (Sutherland–Hodgman).
fn clip(polygon: &[DVec3], keep: impl Fn(DVec3) -> f64) -> Vec<DVec3> {
    let mut part = Vec::with_capacity(polygon.len() + 1);
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (da, db) = (keep(a), keep(b));
        if da >= 0.0 {
            part.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            part.push(a + (b - a) * (da / (da - db)));
        }
    }
    part
}
