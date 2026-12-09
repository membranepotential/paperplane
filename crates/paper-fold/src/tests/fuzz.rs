//! The fuzz test: random fold programs built from the landmarks of the packet,
//! as a player builds them, with random shapes after every step.
//!
//! Every step may be illegal and every shape impossible. The engine must then
//! refuse with an error. What it accepts must be whole paper: the checks are
//! in [`check_packet`] and [`check_plane`]. The check for paper in the same
//! place, [`overlapping_panels`], shares no code with the engine's own check.

use std::cell::RefCell;
use std::collections::BTreeMap;

use paper_geom::{Angle, DVec2, DVec3, Grammage, Thickness};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestRng, TestRunner};

use super::{flat_foldability_violation, torn_crease};
use crate::{
    Bend, Direction, FlapChoice, FoldProgram, HingeAngle, LandmarkKind, LineSpec, MirrorLine, Orientation, Packet,
    Panel, Paper, PaperPoint, PlaneGeometry, Preset, Shape, ShapeError, SheetSize, Step, Up, flaps, fold, fold_step,
    parse_program, shape,
};

/// A fold line, drawn before the packet is known. The numbers pick among the
/// landmarks, creases and facets that the packet has when the line is used.
#[derive(Debug, Clone)]
enum LineDraw {
    Through(usize, usize),
    PointOnto(usize, usize),
    /// Two edges of facets, each as (facet, edge).
    EdgeOnto((usize, usize), (usize, usize)),
    /// Along an existing crease.
    AlongCrease(usize),
    /// Through a corner, at any angle.
    ThroughCorner(usize, f64),
    /// Anywhere: a point as a fraction of the sheet, and an angle.
    Free((f64, f64), f64),
}

fn line_draw() -> impl Strategy<Value = LineDraw> {
    let pick = || 0..1000_usize;
    let degrees = || prop_oneof![0.0..360.0_f64, (0..8_u32).prop_map(|eighth| f64::from(eighth) * 45.0)];
    prop_oneof![
        3 => (pick(), pick()).prop_map(|(a, b)| LineDraw::Through(a, b)),
        3 => (pick(), pick()).prop_map(|(a, b)| LineDraw::PointOnto(a, b)),
        3 => ((pick(), pick()), (pick(), pick())).prop_map(|(a, b)| LineDraw::EdgeOnto(a, b)),
        1 => pick().prop_map(LineDraw::AlongCrease),
        2 => (pick(), degrees()).prop_map(|(corner, angle)| LineDraw::ThroughCorner(corner, angle)),
        1 => ((0.0..1.0_f64, 0.0..1.0_f64), degrees()).prop_map(|(at, angle)| LineDraw::Free(at, angle)),
    ]
}

impl LineDraw {
    fn line(&self, packet: &Packet) -> LineSpec {
        // The corners, ends and crossings; the middles between them would
        // only repeat what "point onto point" constructs.
        let is_corner = |kind| !matches!(kind, LandmarkKind::EdgeMidpoint | LandmarkKind::CreaseMidpoint);
        let landmarks: Vec<PaperPoint> =
            packet.landmarks().into_iter().filter(|mark| is_corner(mark.kind)).map(|mark| mark.point).collect();
        let landmark = |pick: usize| landmarks[pick % landmarks.len()];
        // Two picks name two different landmarks, except one time in 16.
        let pair = |a: usize, b: usize| {
            let other = if b.is_multiple_of(16) { a } else { a + 1 + b % (landmarks.len() - 1) };
            (landmark(a), landmark(other))
        };
        let edge = |(facet, edge): (usize, usize)| {
            let corners = packet.facets()[facet % packet.facets().len()].outline.vertices();
            (PaperPoint(corners[edge % corners.len()]), PaperPoint(corners[(edge + 1) % corners.len()]))
        };
        match *self {
            LineDraw::Through(a, b) => {
                let (a, b) = pair(a, b);
                LineSpec::Through(a, b)
            }
            LineDraw::PointOnto(moving, target) => {
                let (moving, target) = pair(moving, target);
                LineSpec::PointOnto { moving, target }
            }
            LineDraw::EdgeOnto(moving, target) => LineSpec::EdgeOnto { moving: edge(moving), target: edge(target) },
            LineDraw::AlongCrease(pick) => {
                let creases = packet.creases();
                match creases.get(pick % creases.len().max(1)) {
                    Some(crease) => LineSpec::Through(PaperPoint(crease.from), PaperPoint(crease.to)),
                    None => LineSpec::Through(landmark(pick), landmark(pick + 1)),
                }
            }
            LineDraw::ThroughCorner(corner, degrees) => LineSpec::Free {
                point: packet.locate(landmark(corner)).expect("a landmark lies on the sheet"),
                direction: Angle::from_degrees(degrees),
            },
            LineDraw::Free((x, y), degrees) => {
                let size = packet.paper().size;
                LineSpec::Free {
                    point: DVec2::new(x * size.width, y * size.height),
                    direction: Angle::from_degrees(degrees),
                }
            }
        }
    }
}

/// Which flaps move, drawn before the flaps are known.
#[derive(Debug, Clone)]
enum FlapDraw {
    All,
    /// Flaps that exist: each number counts around the flaps of the line.
    Among(Vec<usize>),
    /// Flap numbers as they are. Many name no flap, and the list can be empty.
    Numbers(Vec<usize>),
}

fn flap_draw() -> impl Strategy<Value = FlapDraw> {
    prop_oneof![
        4 => Just(FlapDraw::All),
        4 => prop::collection::vec(0..1000_usize, 1..3).prop_map(FlapDraw::Among),
        1 => prop::collection::vec(0..6_usize, 0..4).prop_map(FlapDraw::Numbers),
    ]
}

impl FlapDraw {
    fn choice(&self, packet: &Packet, line: &LineSpec) -> FlapChoice {
        match self {
            FlapDraw::All => FlapChoice::All,
            FlapDraw::Numbers(numbers) => FlapChoice::Only(numbers.clone()),
            FlapDraw::Among(picks) => match flaps(packet, line).map(|flaps| flaps.len()) {
                Ok(count) if count > 0 => FlapChoice::Only(picks.iter().map(|pick| pick % count).collect()),
                _ => FlapChoice::All,
            },
        }
    }
}

fn direction_draw() -> impl Strategy<Value = Direction> {
    prop_oneof![Just(Direction::Valley), Just(Direction::Mountain)]
}

#[derive(Debug, Clone)]
struct StepDraw {
    line: LineDraw,
    crease: bool,
    direction: Direction,
    flaps: FlapDraw,
}

fn step_draw() -> impl Strategy<Value = StepDraw> {
    (line_draw(), prop::bool::weighted(0.1), direction_draw(), flap_draw())
        .prop_map(|(line, crease, direction, flaps)| StepDraw { line, crease, direction, flaps })
}

impl StepDraw {
    fn step(&self, packet: &Packet) -> Step {
        let line = self.line.line(packet);
        if self.crease {
            Step::Crease(line)
        } else {
            let flaps = self.flaps.choice(packet, &line);
            Step::Fold { line, direction: self.direction, flaps }
        }
    }
}

/// Mostly a legal angle, often one of the special ones, sometimes out of range.
fn angle_draw() -> impl Strategy<Value = f64> {
    prop_oneof![
        6 => 0.0..=180.0_f64,
        1 => Just(0.0),
        2 => Just(90.0),
        1 => Just(180.0),
        2 => 170.0..=180.0_f64,
        1 => -20.0..200.0_f64,
    ]
}

#[derive(Debug, Clone)]
struct BendDraw {
    line: LineDraw,
    direction: Direction,
    degrees: f64,
    flaps: FlapDraw,
}

#[derive(Debug, Clone)]
struct ShapeDraw {
    /// Fold steps to open, each counted from the last fold back, with its angle.
    hinges: BTreeMap<usize, f64>,
    /// A hinge on any step number: often a crease step, no step, or a step
    /// that is opened already.
    stray_hinge: Option<(usize, f64)>,
    bends: Vec<BendDraw>,
    axis: Option<LineDraw>,
    up: Up,
}

fn shape_draw() -> impl Strategy<Value = ShapeDraw> {
    let bend = (line_draw(), direction_draw(), prop_oneof![3 => 0.0..30.0_f64, 1 => angle_draw()], flap_draw())
        .prop_map(|(line, direction, degrees, flaps)| BendDraw { line, direction, degrees, flaps });
    let up = prop_oneof![Just(Up::TowardViewer), Just(Up::AwayFromViewer), Just(Up::LeftOfAxis), Just(Up::RightOfAxis)];
    (
        prop::collection::btree_map(0..8_usize, angle_draw(), 0..4),
        prop::option::weighted(0.08, (0..16_usize, angle_draw())),
        prop::collection::vec(bend, 0..3),
        prop::option::of(line_draw()),
        up,
    )
        .prop_map(|(hinges, stray_hinge, bends, axis, up)| ShapeDraw { hinges, stray_hinge, bends, axis, up })
}

impl ShapeDraw {
    /// `folds` are the positions of the fold steps among the steps of the packet.
    fn shape(&self, packet: &Packet, folds: &[usize]) -> Shape {
        let hinge = |step: usize, degrees: f64| HingeAngle { step, angle: Angle::from_degrees(degrees) };
        let opened = self.hinges.iter().filter_map(|(&back, &degrees)| {
            let step = folds.len().checked_sub(back + 1).map(|index| folds[index])?;
            Some(hinge(step, degrees))
        });
        Shape {
            hinges: opened.chain(self.stray_hinge.map(|(step, degrees)| hinge(step, degrees))).collect(),
            bends: self
                .bends
                .iter()
                .map(|bend| {
                    let line = bend.line.line(packet);
                    let flaps = bend.flaps.choice(packet, &line);
                    Bend { line, direction: bend.direction, angle: Angle::from_degrees(bend.degrees), flaps }
                })
                .collect(),
            orientation: match &self.axis {
                Some(axis) => Orientation { axis: axis.line(packet), up: self.up },
                None => Orientation { up: self.up, ..Orientation::default() },
            },
        }
    }
}

/// A fold program before its packets are known. Each round tries one step;
/// if the step is legal, the new packet is shaped with the round's shape.
#[derive(Debug, Clone)]
struct ProgramDraw {
    paper: Paper,
    rounds: Vec<(StepDraw, ShapeDraw)>,
}

fn paper_draw() -> impl Strategy<Value = Paper> {
    let card = Paper { size: SheetSize::A4, grammage: Grammage::from_gsm(300.0), thickness: Thickness::from_mm(0.4) };
    let letter =
        Paper { size: SheetSize::LETTER, grammage: Grammage::from_gsm(75.0), thickness: Thickness::from_mm(0.1) };
    let square = Paper { size: SheetSize { width: 0.15, height: 0.15 }, ..Paper::A4_80 };
    prop_oneof![4 => Just(Paper::A4_80), 1 => Just(Paper::A4_100), 2 => Just(letter), 1 => Just(square), 1 => Just(card)]
}

fn program_draw(max_rounds: usize) -> impl Strategy<Value = ProgramDraw> {
    (paper_draw(), prop::collection::vec((step_draw(), shape_draw()), 1..=max_rounds))
        .prop_map(|(paper, rounds)| ProgramDraw { paper, rounds })
}

/// What the runs met, by name, for the report at the end of the long run.
type Tally = BTreeMap<String, u64>;

/// The name of an error without its numbers.
fn variant(error: &impl std::fmt::Debug) -> String {
    let text = format!("{error:?}");
    text.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_string()
}

/// The checks on a packet: all the paper is there, in one piece, and it
/// lies flat.
fn check_packet(packet: &Packet) -> Result<(), String> {
    let paper = packet.paper();
    let area: f64 = packet.facets().iter().map(|facet| facet.outline.area()).sum();
    if (area - paper.size.area()).abs() > 1e-9 {
        return Err(format!("the facets cover {area} m², the sheet {} m²", paper.size.area()));
    }
    if let Some((a, b)) = torn_crease(packet) {
        return Err(format!("the paper is torn between facets {a} and {b}"));
    }
    match flat_foldability_violation(packet) {
        Some(violation) => Err(violation),
        None => Ok(()),
    }
}

/// The finest detail of a fold, written out here so that a change of the
/// engine's constant shows up as a failure.
const HUNDREDTH_OF_A_MILLIMETRE: f64 = 1e-5;

/// The check on the line of a fold: the paper was folded along the line that
/// the step asks for, up to the finest detail.
///
/// The line that was folded is found from the result: a facet that the step
/// moved lies mirrored across it. A fold along it must put every corner of
/// the packet within two hundredths of a millimetre of the place where the
/// line as constructed puts it. For a fold "point onto point" the moving
/// point must then lie on the target. A point of the construction that lies
/// closer than the finest detail to a corner means the corner, which allows
/// each of the two points another hundredth.
fn check_fold_line(before: &Packet, after: &Packet, line: &LineSpec) -> Result<(), String> {
    let step = before.step_count();
    let Ok(asked) = crate::packet::constructed_line(before, line) else {
        return Err("the fold has no line".to_string());
    };
    let corners = || before.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
    for moved in after.facets().iter().filter(|facet| facet.moved_by.last() == Some(&step)) {
        let centre = moved.outline.centroid();
        let Some(origin) = before.facets().iter().find(|facet| facet.outline.contains(centre)) else {
            return Err("a moved facet comes from no facet".to_string());
        };
        let mirror = origin.placement.inverse().then(&moved.placement);
        let off = corners().map(|corner| mirror.apply(corner).distance(asked.reflect(corner))).fold(0.0, f64::max);
        if off > 2.0 * HUNDREDTH_OF_A_MILLIMETRE {
            return Err(format!("the fold puts a corner {off} m from where its line puts it"));
        }
    }
    if let LineSpec::PointOnto { moving, target } = *line {
        let on_packet = |packet: &Packet, point: PaperPoint| packet.locate(point).ok_or("a point lies off the sheet");
        let (from, to, landed) = (on_packet(before, moving)?, on_packet(before, target)?, on_packet(after, moving)?);
        // A point beside a corner, but not on it, may stand for the corner.
        let beside_a_corner = |point: PaperPoint| {
            let corners = before.facets().iter().flat_map(|facet| facet.outline.vertices());
            let nearest = corners.map(|corner| corner.distance(point.0)).fold(f64::INFINITY, f64::min);
            nearest > 0.0 && nearest < HUNDREDTH_OF_A_MILLIMETRE
        };
        let allowed = [moving, target].into_iter().filter(|&point| beside_a_corner(point)).count() as f64 + 2.0;
        // The point stays where it was if its flap was not chosen.
        let miss = landed.distance(to);
        if landed.distance(from) > 1e-9 && miss > allowed * HUNDREDTH_OF_A_MILLIMETRE {
            return Err(format!("the moving point lands {miss} m beside its target"));
        }
    }
    Ok(())
}

/// The checks on a shaped plane: every panel is a valid panel, all the paper
/// is there, and no two panels share a place.
fn check_plane(plane: &PlaneGeometry) -> Result<(), String> {
    let paper = plane.paper();
    for (index, panel) in plane.panels().iter().enumerate() {
        Panel::new(panel.outline().to_vec(), panel.paper_points().to_vec(), panel.stack_rank())
            .map_err(|error| format!("panel {index} is not a valid panel: {error}"))?;
    }
    let area: f64 = plane.panels().iter().map(Panel::area).sum();
    if (area - paper.size.area()).abs() > 1e-9 {
        return Err(format!("the panels cover {area} m², the sheet {} m²", paper.size.area()));
    }
    if (plane.mass() - paper.mass()).abs() > 1e-12 {
        return Err(format!("the plane weighs {} kg, the sheet {} kg", plane.mass(), paper.mass()));
    }
    match overlapping_panels(plane) {
        Some((a, b, how)) => Err(format!("panels {a} and {b} {how}")),
        None => Ok(()),
    }
}

/// A panel prepared for [`overlapping_panels`].
struct Probe {
    corner: DVec3,
    normal: DVec3,
    /// A point of each edge and the direction from that edge into the panel.
    edges: Vec<(DVec3, DVec3)>,
    /// Points well inside the panel.
    points: Vec<DVec3>,
    /// Segments well inside the panel: a ring near the rim and its spokes.
    segments: Vec<(DVec3, DVec3)>,
    centre: DVec3,
    radius: f64,
}

impl Probe {
    fn new(panel: &Panel, margin: f64) -> Probe {
        let corners = panel.outline();
        let centre = panel.centroid();
        let normal = panel.normal();
        let edges = (0..corners.len())
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
                let inward = normal.cross(b - a).normalize_or_zero();
                (a, if inward.dot(centre - a) < 0.0 { -inward } else { inward })
            })
            .collect();
        let mut probe = Probe {
            corner: corners[0],
            normal,
            edges,
            points: Vec::new(),
            segments: Vec::new(),
            centre,
            radius: corners.iter().map(|c| c.distance(centre)).fold(0.0, f64::max),
        };
        if !probe.holds(centre, margin) {
            return probe;
        }
        // For every corner, the points toward it that still lie well inside.
        let toward = |corner: DVec3, share: f64| centre + (corner - centre) * share;
        let rim: Vec<DVec3> = corners
            .iter()
            .filter_map(|&corner| {
                [0.995, 0.98, 0.95, 0.9, 0.8, 0.6, 0.4, 0.2]
                    .into_iter()
                    .map(|share| toward(corner, share))
                    .find(|&point| probe.holds(point, margin))
            })
            .collect();
        probe.points = rim.iter().flat_map(|&point| [point, (point + centre) / 2.0]).chain([centre]).collect();
        probe.segments = (0..rim.len()).flat_map(|i| [(rim[i], rim[(i + 1) % rim.len()]), (rim[i], centre)]).collect();
        probe
    }

    /// The height of a point over the plane of the panel.
    fn height(&self, point: DVec3) -> f64 {
        (point - self.corner).dot(self.normal)
    }

    /// True if the point, dropped onto the plane of the panel, lies inside
    /// the panel and at least `margin` from every edge.
    fn holds(&self, point: DVec3, margin: f64) -> bool {
        self.edges.iter().all(|&(on_edge, inward)| (point - on_edge).dot(inward) >= margin)
    }
}

/// Two panels that share a place, and how: they lie in each other, or one
/// passes through the other.
///
/// The engine promises that the middle surfaces of two panels stay half a
/// paper thickness apart, except within two thicknesses of an edge. This
/// check asks for less, a quarter of a thickness and three thicknesses, so
/// that rounding never makes it fail. It works on the corners of the panels
/// alone, with sample points and segments.
fn overlapping_panels(plane: &PlaneGeometry) -> Option<(usize, usize, &'static str)> {
    let thickness = plane.paper().thickness.metres();
    let (margin, gap) = (3.0 * thickness, 0.25 * thickness);
    let probes: Vec<Probe> = plane.panels().iter().map(|panel| Probe::new(panel, margin)).collect();
    for (a, first) in probes.iter().enumerate() {
        for (b, second) in probes.iter().enumerate() {
            if a == b || first.centre.distance(second.centre) > first.radius + second.radius {
                continue;
            }
            if first.points.iter().any(|&point| second.height(point).abs() < gap && second.holds(point, margin)) {
                return Some((a, b, "lie in the same place"));
            }
            let passes = first.segments.iter().any(|&(from, to)| {
                let (start, end) = (second.height(from), second.height(to));
                // A nanometre: on a common plane, rounding decides the sign.
                let crosses = start * end < 0.0 && start.abs() > 1e-9 && end.abs() > 1e-9;
                crosses && second.holds(from + (to - from) * (start / (start - end)), margin)
            });
            if passes {
                return Some((a, b, "pass through each other"));
            }
        }
    }
    None
}

/// The farthest that a corner moves between two planes with the same panels.
fn largest_move(a: &PlaneGeometry, b: &PlaneGeometry) -> f64 {
    let corners = |plane: &PlaneGeometry| plane.panels().iter().flat_map(|p| p.outline().to_vec()).collect::<Vec<_>>();
    corners(a).into_iter().zip(corners(b)).map(|(p, q)| p.distance(q)).fold(0.0, f64::max)
}

/// Shapes the packet and checks what comes out. A flat shape must succeed.
fn check_shape(packet: &Packet, drawn: &Shape, tally: &mut Tally) -> Result<(), String> {
    let flat = shape(packet, &Shape::default()).map_err(|error| format!("the flat packet does not shape: {error}"))?;
    check_plane(&flat).map_err(|why| format!("flat packet: {why}"))?;

    let plane = match shape(packet, drawn) {
        Ok(plane) => plane,
        Err(ShapeError::Panel(error)) => return Err(format!("shape {drawn:?} gives an invalid panel: {error}")),
        Err(error) => {
            *tally.entry(format!("shape refused: {}", variant(&error))).or_default() += 1;
            return Ok(());
        }
    };
    *tally.entry("shape built".to_string()).or_default() += 1;
    let opened = drawn.hinges.iter().filter(|hinge| hinge.angle.degrees() < 179.0).count();
    if opened > 0 {
        *tally
            .entry(format!("shape built with {} opened", if opened > 1 { "several folds" } else { "one fold" }))
            .or_default() += 1;
    }
    if !drawn.bends.is_empty() {
        *tally.entry("shape built with bends".to_string()).or_default() += 1;
    }
    // A bend cuts a facet in two at most.
    if plane.panels().len() > flat.panels().len() << drawn.bends.len() {
        return Err(format!("{} panels from {} facets", plane.panels().len(), flat.panels().len()));
    }
    check_plane(&plane).map_err(|why| format!("shape {drawn:?}: {why}"))?;

    // A small change of one angle moves the paper a little: no part jumps.
    // A point turns about an axis at most a sheet away.
    // A fold opened flat is unfolded, and its layers get the heights of the
    // packet as it lies then; a fold opened almost flat keeps the heights
    // of the folded packet, turned over. The two differ by less than the
    // height of all layers on each other.
    const NUDGE_DEGREES: f64 = 0.25;
    let reach = packet.paper().size.width + packet.paper().size.height;
    let stack = packet.facets().len() as f64 * packet.paper().thickness.metres();
    for index in 0..drawn.hinges.len() {
        let mut nudged = drawn.clone();
        let degrees = nudged.hinges[index].angle.degrees();
        let toward_middle = if degrees > 90.0 { -NUDGE_DEGREES } else { NUDGE_DEGREES };
        nudged.hinges[index].angle = Angle::from_degrees(degrees + toward_middle);
        if let Ok(near) = shape(packet, &nudged) {
            let moved = largest_move(&plane, &near);
            let unfolded = if degrees == 0.0 { stack } else { 0.0 };
            if moved > NUDGE_DEGREES.to_radians() * reach + unfolded {
                return Err(format!(
                    "shape {drawn:?}: {NUDGE_DEGREES}° more on hinge {index} moves a corner by {moved} m"
                ));
            }
        }
    }
    Ok(())
}

/// Folds and shapes one drawn program, with all checks after every step.
fn check_program(draw: &ProgramDraw, tally: &mut Tally) -> Result<(), String> {
    let mut packet = Packet::unfolded(draw.paper).map_err(|error| error.to_string())?;
    let mut steps = Vec::new();
    let mut folds = Vec::new();
    let mut last_shape = Shape::default();
    for (step_draw, shape_draw) in &draw.rounds {
        let step = step_draw.step(&packet);
        match fold_step(&packet, &step) {
            Ok(next) => {
                if let Step::Fold { line, .. } = &step {
                    check_fold_line(&packet, &next, line).map_err(|why| {
                        let program = FoldProgram {
                            paper: draw.paper,
                            steps: steps.iter().chain([&step]).cloned().collect(),
                            shape: Shape::default(),
                            mirror: MirrorLine::default(),
                        };
                        format!(
                            "{why}\n{}",
                            ron::ser::to_string_pretty(&program, Default::default()).unwrap_or_default()
                        )
                    })?;
                    folds.push(steps.len());
                }
                packet = next;
                steps.push(step.clone());
                *tally.entry("step folded".to_string()).or_default() += 1;
            }
            Err(error) => {
                *tally.entry(format!("step refused: {}", variant(&error))).or_default() += 1;
                continue;
            }
        }
        // A failure names the program as text, ready for a file.
        let so_far = |shape: &Shape| {
            let program = FoldProgram {
                paper: draw.paper,
                steps: steps.clone(),
                shape: shape.clone(),
                mirror: MirrorLine::default(),
            };
            ron::ser::to_string_pretty(&program, ron::ser::PrettyConfig::default()).unwrap_or_default()
        };
        check_packet(&packet).map_err(|why| format!("{why}\n{}", so_far(&Shape::default())))?;
        last_shape = shape_draw.shape(&packet, &folds);
        check_shape(&packet, &last_shape, tally).map_err(|why| format!("{why}\n{}", so_far(&last_shape)))?;
    }

    // The legal steps are a program. It passes the checks of a program read
    // from a file, and it folds to the same packet from its text.
    let program = FoldProgram { paper: draw.paper, steps, shape: last_shape, mirror: MirrorLine::default() };
    program.validate().map_err(|error| format!("the folded program is not valid: {error}"))?;
    let text = ron::to_string(&program).map_err(|error| error.to_string())?;
    let read = parse_program(&text).map_err(|error| format!("the program does not read back: {error}"))?;
    let again = fold(&read).map_err(|error| format!("the program read back does not fold: {error}"))?;
    if again.facets().len() != packet.facets().len() {
        return Err(format!("read back, {} facets instead of {}", again.facets().len(), packet.facets().len()));
    }
    *tally.entry("program".to_string()).or_default() += 1;
    *tally.entry(format!("programs with {} facets", size_class(packet.facets().len()))).or_default() += 1;
    Ok(())
}

fn size_class(facets: usize) -> &'static str {
    match facets {
        0..=4 => "1 to 4",
        5..=16 => "5 to 16",
        17..=64 => "17 to 64",
        _ => "65 and more",
    }
}

/// Runs `cases` random programs of up to `max_rounds` tried steps. The programs
/// depend on `seed` alone, so a failure shows again on the next run.
fn run(cases: u32, max_rounds: usize, seed: u64) -> Tally {
    let config = Config { cases, failure_persistence: None, max_shrink_iters: 2000, ..Config::default() };
    let mut bytes = [0_u8; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    let mut runner = TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &bytes));
    let tally = RefCell::new(Tally::new());
    let result = runner.run(&program_draw(max_rounds), |draw| {
        check_program(&draw, &mut tally.borrow_mut()).map_err(TestCaseError::fail)
    });
    if let Err(failure) = result {
        panic!("seed {seed}: {failure}");
    }
    tally.into_inner()
}

/// The seed of a run: `PAPER_FOLD_FUZZ_SEED`, or 1.
fn seed() -> u64 {
    std::env::var("PAPER_FOLD_FUZZ_SEED").ok().and_then(|text| text.parse().ok()).unwrap_or(1)
}

#[test]
fn random_programs_keep_the_paper_whole() {
    let tally = run(150, 12, seed());
    assert!(tally["step folded"] > 100 && tally["shape built"] > 100, "the run folded too little: {tally:?}");
}

/// The long run: `cargo test -p paper-fold -- --ignored`. It prints what the
/// programs met. `PAPER_FOLD_FUZZ_SEED` chooses other programs.
#[test]
#[ignore = "takes minutes"]
fn many_random_programs_keep_the_paper_whole() {
    let tally = run(20_000, 14, seed());
    for (what, count) in &tally {
        println!("{count:>8}  {what}");
    }
    assert_eq!(tally["program"], 20_000);
}

/// Programs that a fuzz run failed on are kept in `tests/fuzz_findings/`.
/// A step that the engine now refuses ends its program.
#[test]
fn fuzz_findings_stay_fixed() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fuzz_findings");
    let mut files: Vec<_> = std::fs::read_dir(folder).expect("the folder is readable").flatten().collect();
    files.sort_by_key(|file| file.path());
    for file in files {
        let name = file.file_name().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(file.path()).expect("the file is readable");
        let program = parse_program(&text).unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut packet = Packet::unfolded(program.paper).unwrap();
        let mut folded_all = true;
        for (index, step) in program.steps.iter().enumerate() {
            match fold_step(&packet, step) {
                Ok(next) => packet = next,
                Err(error) => {
                    println!("{name}: step {index} is refused: {error}");
                    folded_all = false;
                    break;
                }
            }
            check_packet(&packet).unwrap_or_else(|why| panic!("{name}, after step {index}: {why}"));
        }
        let drawn = if folded_all { program.shape.clone() } else { Shape::default() };
        check_shape(&packet, &drawn, &mut Tally::new()).unwrap_or_else(|why| panic!("{name}: {why}"));
    }
}

#[test]
fn the_presets_have_no_two_panels_in_one_place() {
    for preset in Preset::ALL {
        let program = preset.program();
        let packet = fold(&program).unwrap_or_else(|error| panic!("{}: {error}", preset.id()));
        check_packet(&packet).unwrap_or_else(|why| panic!("{}: {why}", preset.id()));
        let plane = shape(&packet, &program.shape).unwrap_or_else(|error| panic!("{}: {error}", preset.id()));
        check_plane(&plane).unwrap_or_else(|why| panic!("{}: {why}", preset.id()));
    }
}

#[test]
fn the_check_of_the_fold_line_finds_a_line_that_was_turned() {
    let free = |x: f64, y: f64, degrees: f64| LineSpec::Free {
        point: DVec2::new(x, y),
        direction: Angle::from_degrees(degrees),
    };
    let fold_along = |line: LineSpec| Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All };
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let folded = fold_step(&sheet, &fold_along(free(0.21, 0.1, 180.0))).unwrap();
    assert_eq!(check_fold_line(&sheet, &folded, &free(0.21, 0.1, 180.0)), Ok(()));
    // The same packet does not come from a fold along a line turned by a
    // hundredth of a degree: across the sheet that is 37 µm.
    let turned = check_fold_line(&sheet, &folded, &free(0.21, 0.1, 180.01));
    assert!(turned.is_err_and(|why| why.contains("from where its line puts it")));

    // The bottom left corner folded onto the top right one, checked against
    // a target a tenth of a millimetre away.
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let onto = |target: PaperPoint| LineSpec::PointOnto { moving: at(0.0, 0.0), target };
    let folded = fold_step(&sheet, &fold_along(onto(at(0.21, 0.297)))).unwrap();
    assert_eq!(check_fold_line(&sheet, &folded, &onto(at(0.21, 0.297))), Ok(()));
    assert!(check_fold_line(&sheet, &folded, &onto(at(0.21, 0.2969))).is_err());
}

#[test]
fn the_check_for_overlapping_panels_finds_them() {
    let paper = || vec![DVec2::new(0.0, 0.0), DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.1), DVec2::new(0.0, 0.1)];
    // A square that lies level at a height, and one that stands upright.
    let level = |height: f64| {
        let outline = paper().into_iter().map(|p| DVec3::new(p.x, height, p.y)).collect();
        Panel::new(outline, paper(), 0).unwrap()
    };
    let upright = |x: f64| {
        let outline = paper().into_iter().map(|p| DVec3::new(x, p.x - 0.03, p.y)).collect();
        Panel::new(outline, paper(), 0).unwrap()
    };
    let found = |panels: Vec<Panel>| overlapping_panels(&PlaneGeometry::new(Paper::A4_80, panels));
    // One paper thickness apart, as two layers of a packet.
    assert_eq!(found(vec![level(0.0), level(0.0001)]), None);
    assert_eq!(found(vec![level(0.0), level(0.00002)]), Some((0, 1, "lie in the same place")));
    assert_eq!(found(vec![level(0.0), upright(0.03)]), Some((0, 1, "pass through each other")));
    // Standing on the edge of the level square, and beside it.
    assert_eq!(found(vec![level(0.0), upright(0.0)]), None);
    assert_eq!(found(vec![level(0.0), upright(0.2)]), None);
}
