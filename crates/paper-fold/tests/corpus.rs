//! The fold program corpus: every preset and every program in
//! `tests/corpus/` runs through `parse_program`, `fold` and `shape`, and is
//! checked against its entry in `tests/corpus/manifest.ron`. A program must
//! never make the engine panic; one that cannot be built must be refused
//! with the error its entry names.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use paper_fold::{
    FoldError, FoldFailure, FoldProgram, Packet, Panel, PaperError, PaperPoint, ParseError, PlaneGeometry,
    ProgramError, ShapeError, Unaligned, fold, parse_program, shape,
};
use paper_geom::{DVec2, DVec3};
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
}

/// What a program must do.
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
    MirrorLine,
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
            ParseError::Invalid(ProgramError::MirrorLine(_) | ProgramError::NoMirrorLine) => {
                ExpectedParseError::MirrorLine
            }
        }
    }
}

/// A [`FoldError`] without the place it names: what the manifest states.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
enum ExpectedFoldError {
    LineUndefined,
    LineMissesPaper,
    Sliver,
    NearGuide { guide: usize },
    NoSuchFlap { index: usize },
    NoFlapChosen,
    WouldTear,
    Blocked { by: usize },
    TooThick { layers: usize },
    TooManyFacets { facets: usize },
    PassesThrough { by: usize },
    NoSpine,
    Unaligned(ExpectedUnaligned),
}

/// An [`Unaligned`] without the place it names.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
enum ExpectedUnaligned {
    Parallel,
    Dependent,
    NoLine,
    NoneNear,
    TwoNear,
}

impl From<Unaligned> for ExpectedUnaligned {
    fn from(why: Unaligned) -> Self {
        match why {
            Unaligned::Parallel => ExpectedUnaligned::Parallel,
            Unaligned::Dependent => ExpectedUnaligned::Dependent,
            Unaligned::NoLine => ExpectedUnaligned::NoLine,
            Unaligned::NoneNear { .. } => ExpectedUnaligned::NoneNear,
            Unaligned::TwoNear => ExpectedUnaligned::TwoNear,
        }
    }
}

impl From<&FoldError> for ExpectedFoldError {
    fn from(error: &FoldError) -> Self {
        match *error {
            FoldError::LineUndefined => ExpectedFoldError::LineUndefined,
            FoldError::LineMissesPaper => ExpectedFoldError::LineMissesPaper,
            FoldError::Sliver { .. } => ExpectedFoldError::Sliver,
            FoldError::NearGuide { guide, .. } => ExpectedFoldError::NearGuide { guide },
            FoldError::NoSuchFlap { index } => ExpectedFoldError::NoSuchFlap { index },
            FoldError::NoFlapChosen => ExpectedFoldError::NoFlapChosen,
            FoldError::WouldTear { .. } => ExpectedFoldError::WouldTear,
            FoldError::Blocked { by, .. } => ExpectedFoldError::Blocked { by },
            FoldError::TooThick { layers, .. } => ExpectedFoldError::TooThick { layers },
            FoldError::TooManyFacets { facets } => ExpectedFoldError::TooManyFacets { facets },
            FoldError::PassesThrough { by, .. } => ExpectedFoldError::PassesThrough { by },
            FoldError::NoSpine { .. } => ExpectedFoldError::NoSpine,
            FoldError::Unaligned(why) => ExpectedFoldError::Unaligned(why.into()),
        }
    }
}

/// A [`ShapeError`] without the place or the other fold it names.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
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

impl ExpectedShapeError {
    /// `None` for the internal error, which no manifest expects.
    fn of(error: &ShapeError) -> Option<Self> {
        Some(match *error {
            ShapeError::NotAFold { step } => ExpectedShapeError::NotAFold { step },
            ShapeError::DuplicateHinge { step } => ExpectedShapeError::DuplicateHinge { step },
            ShapeError::HingeAngleOutOfRange { step } => ExpectedShapeError::HingeAngleOutOfRange { step },
            ShapeError::Locked { step, .. } => ExpectedShapeError::Locked { step },
            ShapeError::LaidFlat { step } => ExpectedShapeError::LaidFlat { step },
            ShapeError::Collides { step, .. } => ExpectedShapeError::Collides { step },
            ShapeError::BendCollides { bend, .. } => ExpectedShapeError::BendCollides { bend },
            ShapeError::Bend { bend, ref error } => ExpectedShapeError::Bend { bend, error: error.into() },
            ShapeError::BendAngleOutOfRange { bend } => ExpectedShapeError::BendAngleOutOfRange { bend },
            ShapeError::BendCrosses { bend } => ExpectedShapeError::BendCrosses { bend },
            ShapeError::Orientation(ref error) => ExpectedShapeError::Orientation(error.into()),
            ShapeError::Panel(_) => return None,
        })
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
        let line = match outcome {
            Ok(()) => "ok".to_string(),
            Err(why) => {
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
            Err(FoldFailure::Step { step: at, error: actual })
                if at == *step && ExpectedFoldError::from(&actual) == *error =>
            {
                Ok(())
            }
            Err(failure) => Err(format!("{failure:?}, expected step {step} to fail with {error:?}")),
        },
        Expectation::ShapeFails(error) => {
            let packet = folded.map_err(|failure| format!("does not fold: {failure}"))?;
            match shape(&packet, &program.shape) {
                Ok(_) => Err(format!("shapes, but should fail with {error:?}")),
                Err(actual) if ExpectedShapeError::of(&actual) == Some(*error) => Ok(()),
                Err(actual) => Err(format!("{actual:?}, expected {error:?}")),
            }
        }
        Expectation::Builds { folds, symmetric, centre_of_mass } => {
            let packet = folded.map_err(|failure| format!("does not fold: {failure}"))?;
            if packet.step_count() != program.steps.len() {
                return Err(format!("the packet records {} of {} steps", packet.step_count(), program.steps.len()));
            }
            let fold_steps = program.steps.iter().filter(|step| step.is_fold()).count();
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

/// Toda's Zero Fighter (`docs/folding/zero-fighter.md`).
fn zero_fighter() -> FoldProgram {
    let text = std::fs::read_to_string(crate_root().join("tests/corpus/zero_fighter.ron")).expect("readable");
    parse_program(&text).expect("a fold program")
}

/// The Zero Fighter folded through its first `steps` steps.
fn zero_fighter_after(steps: usize) -> Packet {
    let mut program = zero_fighter();
    program.truncate_steps(steps);
    fold(&program).expect("folds")
}

/// Toda's Zero Fighter, folded to its last step, has the shape that the
/// book's pictures and words of steps 9 to 12 show (Toda and Dewar, "The
/// Zero Fighter"; the readings are in `docs/research/15-books.md`). The
/// pictures give no numbers: each length below is measured in a picture or
/// counted in brackets there, with the tolerance of that reading. Lengths
/// in millimetres in the plane frame: `x` to the nose, `y` up, `z` to the
/// right wing.
#[test]
fn the_zero_fighter_has_the_shape_of_the_books_pictures() {
    let program = zero_fighter();
    let plane = shape(&fold(&program).expect("folds"), &program.shape).expect("shapes");
    let mm = |corner: &DVec3| *corner * 1000.0;
    let upright = |panel: &Panel| panel.normal().z.abs() > 0.99;
    let all: Vec<DVec3> = corners(&plane).map(|corner| corner * 1000.0).collect();
    let keel: Vec<DVec3> = plane
        .panels()
        .iter()
        .filter(|panel| upright(panel) && panel.outline().iter().all(|corner| mm(corner).z.abs() < 10.0))
        .flat_map(|panel| panel.outline().iter().map(mm))
        .collect();
    let fins: Vec<DVec3> = plane
        .panels()
        .iter()
        .filter(|panel| upright(panel) && panel.outline().iter().all(|corner| mm(corner).z.abs() > 50.0))
        .flat_map(|panel| panel.outline().iter().map(mm))
        .collect();
    let lowest = |points: &[DVec3]| points.iter().map(|point| point.y).fold(f64::MAX, f64::min);
    let highest = |points: &[DVec3]| points.iter().map(|point| point.y).fold(f64::MIN, f64::max);
    let tail = all.iter().map(|corner| corner.x).fold(f64::MAX, f64::min);
    let nose = all.iter().map(|corner| corner.x).fold(f64::MIN, f64::max);

    // The nose lies on line 7. Picture 8 sets line 7 above the nose at half
    // the folded tip, 11.8 mm, by brackets read to about 1 mm: the plane is
    // 210 - 81.75 - 11.8 mm long.
    let length = nose - tail;
    assert!((length - 116.45).abs() < 1.0, "the plane is {length} mm long");
    // The keel hangs below the wings as deep as picture 10 draws it on A5:
    // 6.5 to 6.9 mm, with 1 mm more either way for the drawn lines, which
    // are about 0.6 mm wide.
    let depth = -lowest(&keel);
    assert!(
        (5.5..=7.9).contains(&depth) && highest(&keel) < 0.01,
        "the keel reaches {} to {} mm",
        -depth,
        highest(&keel)
    );
    // The nose lock (step 9.4): the front of the keel is a straight edge
    // square to it, from the wing root down to the bottom of the keel.
    let front: Vec<DVec3> = keel.iter().copied().filter(|corner| corner.x > nose - 0.01).collect();
    assert!(lowest(&front) < -depth + 0.01 && highest(&front) > -0.01, "the front of the keel: {front:?}");
    // The rudder (step 11) is reversed into the keel: the keel ends at the
    // tail on a slant from the wing root to its lower edge. Picture 11 puts
    // the end of the slant two of the keel's depths ahead of the tail, by
    // brackets read to about 2 mm: 13 to 13.8 mm with picture 10's depth.
    // Picture 13 draws the slant at 1 to 2; no paper of the keel lies
    // behind it.
    let bottom = keel.iter().filter(|corner| corner.y < -depth + 0.01).map(|corner| corner.x - tail);
    let start = bottom.fold(f64::MAX, f64::min);
    assert!((11.0..=15.8).contains(&start), "the lower edge of the keel begins {start} mm ahead of the tail");
    assert!(
        keel.iter().all(|corner| corner.y >= -(corner.x - tail) / 2.0 - 0.01),
        "paper of the keel behind the rudder"
    );
    // The fins (step 12) stand up at both wing tips, "the same width as the
    // fuselage" (the book's words): as wide as the keel.
    for side in [-1.0, 1.0] {
        let fin: Vec<DVec3> = fins.iter().copied().filter(|corner| corner.z * side > 0.0).collect();
        assert!(!fin.is_empty(), "no fin on the side {side}");
        let width = highest(&fin) - lowest(&fin);
        assert!(
            (width - depth).abs() < 0.01 && lowest(&fin) >= 0.0,
            "the fin reaches {} to {} mm",
            lowest(&fin),
            highest(&fin)
        );
    }
    // "Straighten out the wings": all other paper lies level.
    let tilted: Vec<DVec3> = plane
        .panels()
        .iter()
        .filter(|panel| !upright(panel) && panel.normal().y.abs() < 0.999)
        .map(|panel| mm(&panel.centroid()))
        .collect();
    assert!(tilted.is_empty(), "paper that is neither keel nor fin and not level, at {tilted:?}");
}

/// Step 9.2 folds the free flap of the diamond "over to the right on line
/// 8": in the packet, with the nose at the bottom and the keel on the right
/// (at x = 74 mm), the paper that the step moves lies left of line 8 (at
/// x = 68 mm) before it and between line 8 and the keel after it.
#[test]
fn the_zero_fighter_folds_the_flap_of_step_9_2_towards_the_keel() {
    let (before, after) = (zero_fighter_after(20), zero_fighter_after(21));
    let moved: Vec<(DVec2, DVec2)> = after
        .facets()
        .iter()
        .filter_map(|facet| {
            let was = before.locate(PaperPoint(facet.outline.centroid()))?;
            let is = facet.packet_outline().centroid();
            (was.distance(is) > 1e-6).then_some((was * 1000.0, is * 1000.0))
        })
        .collect();
    assert!(!moved.is_empty(), "step 9.2 moves no paper");
    assert!(
        moved.iter().all(|(was, is)| was.x < 68.0 && (68.0..74.0).contains(&is.x)),
        "the moved paper, from and to (mm): {moved:?}"
    );
}

/// Picture 9.4: after step 9.3 the lock is the triangle above line 7 and,
/// beside it, a square of 6 × 6 mm between line 8 and the keel, whose top
/// edge runs at the height of the diamond's top corner (6 mm above line 7)
/// out to the keel. In the packet, with the nose at the bottom: an edge of
/// paper along y = 99.75 mm from x = 68 to 74 mm.
#[test]
#[ignore = "step 9.2 is an approximation: it makes no square beside the lock (docs/folding/zero-fighter.md)"]
fn the_zero_fighter_lock_has_the_outline_of_picture_9_4() {
    let packet = zero_fighter_after(22);
    let on_top_edge = |(a, b): (DVec2, DVec2)| {
        let (a, b) = (a * 1000.0, b * 1000.0);
        (a.y - 99.75).abs() < 0.01 && (b.y - 99.75).abs() < 0.01 && a.x.min(b.x) < 68.5 && a.x.max(b.x) > 73.5
    };
    let square = packet.facets().iter().any(|facet| facet.packet_outline().edges().any(on_top_edge));
    assert!(square, "no edge of paper along the top of the square beside the lock");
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
