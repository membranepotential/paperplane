//! The fuzz test: random fold programs built from the landmarks of the packet,
//! as a player builds them, with random shapes after every step.
//!
//! Every step may be illegal and every shape impossible. The engine must then
//! refuse with an error. What it accepts must be whole paper: the checks are
//! in [`check_packet`] and [`check_plane`]. Three of them share no code with
//! the rules of the engine that they watch, only the geometry of
//! `paper_geom`: [`layer_order_fault`] (the order of the layers of a packet,
//! in `layering.rs`, sampled across every crease), [`overlapping_panels`]
//! (paper in the same place) and [`loose_seam`] (paper that is joined on the
//! sheet stays joined in space). The checks of Maekawa, Kawasaki and the
//! recorded crease kinds read the crease pattern that the engine builds.

use std::cell::RefCell;
use std::collections::BTreeMap;

use paper_geom::{Angle, ConvexPolygon, DVec2, DVec3, Grammage, Isometry2, Line2, Thickness};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestRng, TestRunner};

use super::layering::layer_order_fault;
use super::{flat_foldability_violation, torn_crease};
use crate::Facet;
use crate::construction::constructed_line;
use crate::mirror::{mirrored, packet_symmetry};
use crate::overlap::Bounds;
use crate::program::Motion;
use crate::{
    Alignment, Alignments, Bend, CreaseKind, Direction, FlapChoice, FoldError, FoldProgram, HingeAngle, LandmarkKind,
    LineSpec, MirrorLine, NoPartner, Orientation, Packet, PairError, Panel, Paper, PaperPoint, Pick, PlaneGeometry,
    Preset, ReverseWay, Segment, Shape, ShapeError, SheetSize, Step, Up, candidate_lines, flaps, fold, fold_pair,
    fold_step, parse_program, preview_step, readings, shape, symmetry,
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
    /// Like `Through` or `PointOnto`, among all landmarks, the middles of
    /// edges and creases too. Only the run of mirrored folds draws these.
    AnyLandmarks {
        point_onto: bool,
        a: usize,
        b: usize,
    },
    /// A line of two alignments (D108): picks, then a reading of them and
    /// one of its lines, each counted around the list.
    Aligned {
        picks: Vec<PickDraw>,
        reading: usize,
        candidate: usize,
    },
}

/// A pick for a line of two alignments.
#[derive(Debug, Clone, Copy)]
enum PickDraw {
    Landmark(usize),
    /// An edge of a facet, as (facet, edge).
    Edge(usize, usize),
    /// A point of the sheet anywhere, as fractions of its width and height:
    /// unlike landmarks, these have no symmetry.
    Anywhere(f64, f64),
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
        2 => aligned_draw(),
    ]
}

/// A line of two alignments from two to four picks.
fn aligned_draw() -> impl Strategy<Value = LineDraw> {
    let pick = || 0..1000_usize;
    let pick_draw = prop_oneof![
        2 => pick().prop_map(PickDraw::Landmark),
        2 => (pick(), pick()).prop_map(|(facet, edge)| PickDraw::Edge(facet, edge)),
        1 => (0.0..1.0_f64, 0.0..1.0_f64).prop_map(|(x, y)| PickDraw::Anywhere(x, y)),
    ];
    (prop::collection::vec(pick_draw, 2..=4), pick(), pick())
        .prop_map(|(picks, reading, candidate)| LineDraw::Aligned { picks, reading, candidate })
}

impl LineDraw {
    fn line(&self, packet: &Packet) -> LineSpec {
        // The corners, ends and crossings; the middles between them would
        // only repeat what "point onto point" constructs.
        let is_corner = |kind| !matches!(kind, LandmarkKind::EdgeMidpoint | LandmarkKind::CreaseMidpoint);
        let any = matches!(self, LineDraw::AnyLandmarks { .. });
        let landmarks: Vec<PaperPoint> =
            packet.landmarks().into_iter().filter(|mark| any || is_corner(mark.kind)).map(|mark| mark.point).collect();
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
            LineDraw::Through(a, b) | LineDraw::AnyLandmarks { point_onto: false, a, b } => {
                let (a, b) = pair(a, b);
                LineSpec::Through(a, b)
            }
            LineDraw::PointOnto(moving, target) | LineDraw::AnyLandmarks { point_onto: true, a: moving, b: target } => {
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
            LineDraw::Aligned { ref picks, reading, candidate } => {
                let size = packet.paper().size;
                let picks: Vec<Pick> = picks
                    .iter()
                    .filter_map(|&pick| match pick {
                        PickDraw::Landmark(a) => Some(Pick::Point(landmark(a))),
                        PickDraw::Edge(facet, edge_index) => {
                            let (from, to) = edge((facet, edge_index));
                            Segment::new(from, to).ok().map(Pick::Line)
                        }
                        PickDraw::Anywhere(x, y) => {
                            Some(Pick::Point(PaperPoint(DVec2::new(x * size.width, y * size.height))))
                        }
                    })
                    .collect();
                let readings = readings(&picks);
                let chosen = (!readings.is_empty()).then(|| readings[reading % readings.len()]);
                let line = chosen.and_then(|pair| {
                    let candidates = candidate_lines(packet, &pair).ok()?;
                    let lands = candidates.get(candidate % candidates.len().max(1))?.lands;
                    Some(LineSpec::Aligned { pair, lands })
                });
                // Picks that give no line: a line through two landmarks.
                line.unwrap_or_else(|| LineSpec::Through(landmark(reading), landmark(reading + 1)))
            }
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

/// How a drawn step moves its paper: `None` for a crease. Mostly a fold,
/// sometimes a tuck or a reverse fold (D43, D44).
fn motion_draw() -> impl Strategy<Value = Option<Motion>> {
    let way = prop_oneof![Just(ReverseWay::Inside), Just(ReverseWay::Outside)];
    prop_oneof![
        1 => Just(None),
        6 => direction_draw().prop_map(|direction| Some(Motion::Fold(direction))),
        2 => direction_draw().prop_map(|direction| Some(Motion::Tuck(direction))),
        2 => way.prop_map(|way| Some(Motion::Reverse(way))),
    ]
}

#[derive(Debug, Clone)]
struct StepDraw {
    line: LineDraw,
    /// `None` for a crease.
    motion: Option<Motion>,
    flaps: FlapDraw,
}

fn step_draw_with(line: impl Strategy<Value = LineDraw>) -> impl Strategy<Value = StepDraw> {
    (line, motion_draw(), flap_draw()).prop_map(|(line, motion, flaps)| StepDraw { line, motion, flaps })
}

fn step_draw() -> impl Strategy<Value = StepDraw> {
    step_draw_with(line_draw())
}

impl StepDraw {
    fn step(&self, packet: &Packet) -> Step {
        let line = self.line.line(packet);
        match self.motion {
            None => Step::Crease(line),
            Some(motion) => {
                let flaps = self.flaps.choice(packet, &line);
                motion.step(line, flaps)
            }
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
    // Any pitch and roll, with the angles a screen writes most often: none.
    let turn = || prop_oneof![1 => Just(0.0), 3 => -180.0..180.0_f64];
    let turned = (turn(), turn())
        .prop_map(|(pitch, roll)| Up::Turned { pitch: Angle::from_degrees(pitch), roll: Angle::from_degrees(roll) });
    let up = prop_oneof![
        1 => Just(Up::TowardViewer),
        1 => Just(Up::AwayFromViewer),
        1 => Just(Up::LeftOfAxis),
        1 => Just(Up::RightOfAxis),
        2 => turned,
    ];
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
pub(super) fn check_packet(packet: &Packet) -> Result<(), String> {
    let paper = packet.paper();
    let area: f64 = packet.facets().iter().map(|facet| facet.outline.area()).sum();
    if (area - paper.size.area()).abs() > 1e-9 {
        return Err(format!("the facets cover {area} m², the sheet {} m²", paper.size.area()));
    }
    if let Some((a, b)) = torn_crease(packet) {
        return Err(format!("the paper is torn between facets {a} and {b}"));
    }
    if let Some(violation) = flat_foldability_violation(packet) {
        return Err(violation);
    }
    if let Some(fault) = recorded_crease_fault(packet) {
        return Err(fault);
    }
    match layer_order_fault(packet) {
        Some(fault) => Err(fault),
        None => Ok(()),
    }
}

/// Checks the crease that the last step recorded against the crease pattern,
/// which the engine finds anew from the layers: every piece of the record
/// lies on a crease of the pattern, of the kind the record says. Mirrored
/// folds compare the records (D19, D45), so a wrong kind there pairs the
/// wrong steps. A fold that lays a flap back flat leaves a guide line where
/// its record has a crease.
fn recorded_crease_fault(packet: &Packet) -> Option<String> {
    let Some(Some((motion, record))) = packet.fold_creases().last() else { return None };
    let creases = packet.creases();
    for piece in record {
        let (from, to) = (piece.from, piece.to);
        // A point inside the piece that is no landmark.
        let inside = from + (to - from) * 0.3712;
        let found = creases.iter().find(|crease| {
            Line2::through(crease.from, crease.to).is_some_and(|line| line.signed_distance(inside).abs() < 1e-7)
                && (crease.from - inside).dot(crease.to - inside) < 0.0
        });
        let valley = match found.map(|crease| crease.kind) {
            None => return Some(format!("{motion:?} recorded a crease at {inside} that the crease pattern lacks")),
            Some(CreaseKind::Guide) => continue,
            Some(kind) => kind == CreaseKind::Valley,
        };
        if valley != piece.valley {
            return Some(format!(
                "{motion:?} recorded valley = {} at {inside}, the pattern the other kind",
                piece.valley
            ));
        }
    }
    None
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
    let Ok(asked) = crate::construction::constructed_line(before.paper(), before.facets(), line) else {
        return Err("the fold has no line".to_string());
    };
    let corners = || before.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
    // The mirror that the fold applied to each facet that moved.
    let mut folded = Vec::new();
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
        folded.push(mirror);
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
    if let LineSpec::Aligned { pair, .. } = *line {
        check_alignments(before, after, &pair, &folded)?;
    }
    Ok(())
}

/// The alignments of a line of two alignments hold on the folded packet:
/// a point on the fold lies on the crease (on the line of each mirror in
/// `folded`, the mirrors that the fold applied), a moving point lies on its
/// target's line, a moving line passes through its target point, and a
/// line folded onto itself lies on its own line. Each within 0.04 mm: the
/// 0.02 mm of every fold (D7), and a hundredth for each of two points that
/// a corner a hair away stands for. A moving feature whose paper did not
/// move (its flap was not chosen) is not checked.
fn check_alignments(before: &Packet, after: &Packet, pair: &Alignments, folded: &[Isometry2]) -> Result<(), String> {
    let place = |packet: &Packet, point: PaperPoint| packet.locate(point).ok_or("a point lies off the sheet");
    let moved =
        |point: PaperPoint| -> Result<bool, String> { Ok(place(before, point)?.distance(place(after, point)?) > 1e-9) };
    let off_line = |point: DVec2, (a, b): (DVec2, DVec2)| (b - a).normalize().perp_dot(point - a).abs();
    let allowed = 4.0 * HUNDREDTH_OF_A_MILLIMETRE;
    let (first, second) = pair.alignments();
    for alignment in [first, second] {
        let miss = match alignment {
            // A mirror moves a point by twice its distance from the mirror's
            // line, whichever side of it the point lies on.
            Alignment::OnFold(point) => {
                let pivot = place(before, point)?;
                folded.iter().map(|mirror| mirror.apply(pivot).distance(pivot) / 2.0).fold(0.0, f64::max)
            }
            Alignment::PointOntoLine { point, line } if moved(point)? => {
                let (a, b) = line.ends();
                off_line(place(after, point)?, (place(before, a)?, place(before, b)?))
            }
            Alignment::LineOntoPoint { line, point } if moved(line.ends().0)? && moved(line.ends().1)? => {
                let (a, b) = line.ends();
                off_line(place(before, point)?, (place(after, a)?, place(after, b)?))
            }
            Alignment::LineOntoItself(line) => {
                let (a, b) = line.ends();
                let ends = [a, b].map(|end| place(after, end));
                let line_before = (place(before, a)?, place(before, b)?);
                ends.into_iter()
                    .map(|end| end.map(|end| off_line(end, line_before)))
                    .try_fold(0.0, |most: f64, miss| miss.map(|miss| most.max(miss)))?
            }
            _ => 0.0,
        };
        if miss > allowed {
            return Err(format!("the fold misses {alignment:?} by {miss} m"));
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
    if let Some((a, b, gap)) = loose_seam(plane) {
        return Err(format!("panels {a} and {b} are joined on the sheet and lie {gap} m apart"));
    }
    match overlapping_panels(plane) {
        Some((a, b, how)) => Err(format!("panels {a} and {b} {how}")),
        None => Ok(()),
    }
}

/// Two panels that share an edge on the sheet and do not meet along it in
/// space, with the distance between the two places of one point of the edge.
///
/// Layers that are folded onto each other lie at different heights, so the
/// two places of a point of their crease are as far apart as the layers:
/// less than the height of the highest pile of the packet. A fold or bend
/// turns its flap about one axis at one height. A layer that lies a
/// distance above or below that axis comes away from the paper it is
/// joined to by up to twice that distance.
fn loose_seam(plane: &PlaneGeometry) -> Option<(usize, usize, f64)> {
    let panels = plane.panels();
    let piled = panels.iter().map(Panel::stack_rank).max().unwrap_or(0);
    let limit = 2.0 * (f64::from(piled) + 2.0) * plane.paper().thickness.metres();
    let reach = |panel: &Panel| {
        let points = panel.paper_points();
        let low = points.iter().fold(DVec2::INFINITY, |low, &point| low.min(point));
        let high = points.iter().fold(DVec2::NEG_INFINITY, |high, &point| high.max(point));
        (low - DVec2::splat(1e-9), high + DVec2::splat(1e-9))
    };
    let reaches: Vec<(DVec2, DVec2)> = panels.iter().map(reach).collect();
    let edges = |panel: &Panel| {
        let (on_sheet, in_space) = (panel.paper_points().to_vec(), panel.outline().to_vec());
        let count = on_sheet.len();
        (0..count).map(move |i| ((on_sheet[i], on_sheet[(i + 1) % count]), (in_space[i], in_space[(i + 1) % count])))
    };
    for (a, first) in panels.iter().enumerate() {
        for (b, second) in panels.iter().enumerate().skip(a + 1) {
            let apart =
                |axis: usize| reaches[a].0[axis] > reaches[b].1[axis] || reaches[b].0[axis] > reaches[a].1[axis];
            if apart(0) || apart(1) {
                continue;
            }
            for ((p, q), (p_space, q_space)) in edges(first) {
                let length = p.distance(q);
                let along = (q - p) / length;
                for ((r, s), (r_space, s_space)) in edges(second) {
                    if along.perp_dot(r - p).abs() > 1e-9 || along.perp_dot(s - p).abs() > 1e-9 {
                        continue;
                    }
                    let (at_r, at_s) = (along.dot(r - p), along.dot(s - p));
                    let (from, to) = (at_r.min(at_s).max(0.0), at_r.max(at_s).min(length));
                    if to - from < 1e-6 {
                        continue;
                    }
                    for at in [from, to] {
                        let on_first = p_space + (q_space - p_space) * (at / length);
                        let on_second = r_space + (s_space - r_space) * ((at - at_r) / (at_s - at_r));
                        let gap = on_first.distance(on_second);
                        if gap > limit {
                            return Some((a, b, gap));
                        }
                    }
                }
            }
        }
    }
    None
}

/// Checks the heights of the panels of a flat packet against the order of
/// its facets: of two facets that lie on each other, the upper one lies at
/// least a paper thickness higher. [`overlapping_panels`] cannot see a
/// wrong order in a flat packet, where no panel stands at an angle.
fn flat_height_fault(packet: &Packet, flat: &PlaneGeometry) -> Option<String> {
    let (facets, panels) = (packet.facets(), flat.panels());
    if facets.len() != panels.len() {
        return Some(format!("{} panels from {} facets", panels.len(), facets.len()));
    }
    let outlines: Vec<ConvexPolygon> = facets.iter().map(Facet::packet_outline).collect();
    let bounds: Vec<Bounds> = outlines.iter().map(Bounds::of).collect();
    // All panels are parallel. Which way is up shows at the first two
    // facets that lie on each other.
    let normal = panels.first()?.normal();
    let height = |panel: usize| panels[panel].centroid().dot(normal);
    let thickness = flat.paper().thickness.metres();
    let mut up = None;
    for lower in 0..facets.len() {
        for upper in lower + 1..facets.len() {
            if !bounds[lower].overlaps(&bounds[upper]) || !outlines[lower].overlaps(&outlines[upper]) {
                continue;
            }
            let rise = height(upper) - height(lower);
            let up = *up.get_or_insert(rise.signum());
            if rise * up < thickness * (1.0 - 1e-6) {
                return Some(format!(
                    "facet {upper} lies on facet {lower}, but its panel lies {} m above the other's",
                    rise * up
                ));
            }
        }
    }
    None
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
    if let Some(fault) = flat_height_fault(packet, &flat) {
        return Err(format!("flat packet: {fault}"));
    }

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
                if step.is_fold() {
                    check_fold_line(&packet, &next, step.line()).map_err(|why| {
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
                *tally.entry(format!("step folded: {}", variant(&step))).or_default() += 1;
                if let LineSpec::Aligned { pair, .. } = step.line() {
                    let (first, second) = pair.alignments();
                    let axiom = format!("{} with {}", variant(&first), variant(&second));
                    *tally.entry(format!("step folded on aligned line: {axiom}")).or_default() += 1;
                }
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
    // from a file, reads back from its text as the same program, and folds
    // to the same packet.
    let program = FoldProgram { paper: draw.paper, steps, shape: last_shape, mirror: MirrorLine::default() };
    program.validate().map_err(|error| format!("the folded program is not valid: {error}"))?;
    let text = ron::to_string(&program).map_err(|error| error.to_string())?;
    let read = parse_program(&text).map_err(|error| format!("the program does not read back: {error}"))?;
    if read != program {
        return Err(format!("the program reads back as another program:\n{read:?}\n{text}"));
    }
    let again = fold(&read).map_err(|error| format!("the program read back does not fold: {error}"))?;
    if again != packet {
        return Err(format!("the program read back folds to another packet\n{text}"));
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

/// A run of mirrored folds, as the fold screen makes them with "Mirror" on.
#[derive(Debug, Clone)]
struct PairsDraw {
    /// A square sheet with its diagonal as the mirror line; else A4 with its
    /// long centre line.
    diagonal: bool,
    steps: Vec<StepDraw>,
}

fn pairs_draw() -> impl Strategy<Value = PairsDraw> {
    let pick = || 0..1000_usize;
    let any =
        (any::<bool>(), pick(), pick()).prop_map(|(point_onto, a, b)| LineDraw::AnyLandmarks { point_onto, a, b });
    let line = prop_oneof![2 => line_draw(), 2 => any, 1 => aligned_draw()];
    (prop::bool::weighted(0.3), prop::collection::vec(step_draw_with(line), 1..=10))
        .prop_map(|(diagonal, steps)| PairsDraw { diagonal, steps })
}

/// Folds each drawn step with its partner (D19). What [`fold_pair`] makes
/// is symmetric: [`symmetry`] finds nothing that breaks it, the packet is
/// the one that the steps fold to, and the next fold is never refused
/// because the packet is not symmetric.
fn check_pairs(draw: &PairsDraw, tally: &mut Tally) -> Result<(), String> {
    const SIDE: f64 = 0.15;
    let (paper, mirror) = if draw.diagonal {
        let diagonal = MirrorLine::Through(PaperPoint(DVec2::ZERO), PaperPoint(DVec2::splat(SIDE)));
        (Paper { size: SheetSize { width: SIDE, height: SIDE }, ..Paper::A4_80 }, diagonal)
    } else {
        (Paper::A4_80, MirrorLine::default())
    };
    let mut packet = Packet::unfolded(paper).map_err(|error| error.to_string())?;
    let mut steps = Vec::new();
    let as_text = |steps: &[Step]| {
        let program = FoldProgram { paper, steps: steps.to_vec(), shape: Shape::default(), mirror };
        ron::ser::to_string_pretty(&program, ron::ser::PrettyConfig::default()).unwrap_or_default()
    };
    for step_draw in &draw.steps {
        let step = step_draw.step(&packet);
        // On a symmetric packet the mirror image of a line that resolves
        // resolves too: its features lie where the mirror puts the step's.
        if let LineSpec::Aligned { .. } = step.line()
            && let Some(across) = mirror.on_paper(&paper)
            && let Ok(symmetry) = packet_symmetry(&packet, &across)
            && let Some(image) = mirrored(step.line(), &across, &symmetry)
            && constructed_line(&paper, packet.facets(), step.line()).is_ok()
        {
            let resolved = constructed_line(&paper, packet.facets(), &image);
            *tally
                .entry(format!(
                    "aligned mirror image: {}",
                    resolved.as_ref().map_or_else(variant, |_| "resolves".into())
                ))
                .or_default() += 1;
            if let Err(error) = resolved {
                return Err(format!(
                    "the mirror image of an aligned line is refused as {error:?}\n{image:?}\n{}",
                    as_text(&steps)
                ));
            }
        }
        let folded = fold_pair(&packet, &mirror, &step);
        let pair = match folded {
            Ok(pair) => pair,
            Err(PairError::NoPartner(NoPartner::PacketNotSymmetric { at })) => {
                return Err(format!("the pairs leave a packet that is not symmetric at {at:?}\n{}", as_text(&steps)));
            }
            // A crease moves no paper, so the partner's features lie where
            // the mirror puts the step's own: an aligned partner must exist.
            Err(PairError::Partner { error: FoldError::Unaligned(why), .. }) if matches!(step, Step::Crease(_)) => {
                return Err(format!("the partner of a crease is refused as {why:?}\n{step:?}\n{}", as_text(&steps)));
            }
            Err(error) => {
                *tally.entry(format!("pair refused: {}", variant(&error))).or_default() += 1;
                if let LineSpec::Aligned { .. } = step.line()
                    && !matches!(error, PairError::First(_))
                {
                    *tally.entry(format!("aligned partner refused: {}", partner_refusal(&error))).or_default() += 1;
                }
                // D19: the partner is a fold whose crease is the mirror image
                // of the step's, and which moves the mirror image of the
                // paper the step moved. A refusal that says no fold makes it
                // is wrong where one does. A refusal that says only that the
                // search found none is counted.
                if !matches!(error, PairError::First(_))
                    && let Some(hand) = partner_by_hand(&packet, &mirror, &step)
                {
                    if claims_none(&error) {
                        return Err(format!(
                            "the partner is refused as {error:?}, but one fold makes it: {hand:?}\n{step:?}\n{}",
                            as_text(&steps)
                        ));
                    }
                    *tally.entry(format!("found none, one fold makes it: {}", partner_refusal(&error))).or_default() +=
                        1;
                }
                continue;
            }
        };
        let made = if pair.partner.is_some() { "pair folded" } else { "fold symmetric alone" };
        *tally.entry(made.to_string()).or_default() += 1;
        steps.push(step);
        steps.extend(pair.partner);
        let program = FoldProgram { paper, steps: steps.clone(), shape: Shape::default(), mirror };
        match symmetry(&program) {
            Ok(found) if found.is_symmetric() => {}
            found => {
                return Err(format!("the pairs make a program that is not symmetric: {found:?}\n{}", as_text(&steps)));
            }
        }
        if fold(&program).as_ref() != Ok(&pair.after) {
            return Err(format!("the steps of the pairs fold to another packet\n{}", as_text(&steps)));
        }
        packet = pair.after;
    }
    Ok(())
}

/// True if the refusal of a partner says that no fold makes it, where
/// [`NoPartner::NoneFound`] and a mirrored construction refused as
/// `Unaligned` say only that the search found none.
fn claims_none(error: &PairError) -> bool {
    !matches!(
        error,
        PairError::NoPartner(NoPartner::NoneFound) | PairError::Partner { error: FoldError::Unaligned(_), .. }
    )
}

/// What refuses the partner of a step, for the tally.
fn partner_refusal(error: &PairError) -> String {
    match error {
        PairError::Partner { error: FoldError::Unaligned(why), .. } => format!("Unaligned {}", variant(why)),
        PairError::Partner { error, .. } | PairError::NoPartner(NoPartner::Refused(error)) => variant(error),
        PairError::NoPartner(none) => variant(none),
        PairError::First(error) => variant(error),
    }
}

/// A fold that a hand makes on the packet after `step` that is its
/// partner (D19): the same move either way, whose crease is the mirror
/// image of the step's crease, valleys where it has valleys, and which
/// moves the mirror image of the paper that the step moved. `None` if no
/// fold along the line of that image does, with any run of flaps.
///
/// It finds its line by its own method, not by the engine's search
/// (`Made::partner` in `mirror.rs`): the search names the image's line by
/// two ends of the image that it chooses, and a choice can name no line,
/// as two ends that lie on each other in the packet do (review R32). Here
/// every ordered pair of the ends and middles of the image's pieces names
/// a line on the packet, and each line that results is tried once. A
/// crease alone does not tell a partner (review R32, seed 10): a fold can
/// make the image's crease and move other paper.
fn partner_by_hand(packet: &Packet, mirror: &MirrorLine, step: &Step) -> Option<Step> {
    let across = mirror.on_paper(packet.paper())?;
    let (motion, _) = Motion::of(step)?;
    let first = preview_step(packet, step).ok()?;
    let after = &first.after;
    let Some(Some((_, crease))) = after.fold_creases().last() else { return None };
    let image: Vec<(DVec2, DVec2, bool)> =
        crease.iter().map(|piece| (across.reflect(piece.from), across.reflect(piece.to), piece.valley)).collect();
    let to_image = Isometry2::reflection(&across);
    let image_paper: Vec<ConvexPolygon> =
        first.moving.iter().map(|piece| piece.outline.transformed(&to_image)).collect();
    let near = |point: DVec2, valley: bool, pieces: &[(DVec2, DVec2, bool)]| {
        pieces.iter().any(|&(a, b, its)| {
            let along = b - a;
            let at = ((point - a).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            its == valley && point.distance(a + along * at) < 1e-5
        })
    };
    let covers = |these: &[(DVec2, DVec2, bool)], those: &[(DVec2, DVec2, bool)]| {
        these.iter().all(|&(a, b, valley)| [a, (a + b) / 2.0, b].iter().all(|&point| near(point, valley, those)))
    };
    let points: Vec<PaperPoint> = image.iter().flat_map(|&(a, b, _)| [a, (a + b) / 2.0, b]).map(PaperPoint).collect();
    let mut lines: Vec<(LineSpec, Line2)> = Vec::new();
    for &one in &points {
        for &other in &points {
            let spec = LineSpec::Through(one, other);
            let Ok(line) = constructed_line(packet.paper(), after.facets(), &spec) else { continue };
            let seen = |known: &Line2| {
                known.dir().dot(line.dir()) > 1.0 - 1e-9 && known.signed_distance(line.point()).abs() < 1e-7
            };
            if !lines.iter().any(|(_, known)| seen(known)) {
                lines.push((spec, line));
            }
        }
    }
    for (line, _) in lines {
        let count = flaps(after, &line).map_or(0, |flaps| flaps.len());
        let runs =
            (0..count).flat_map(|first| (first..count).map(move |last| FlapChoice::Only((first..=last).collect())));
        for flaps in std::iter::once(FlapChoice::All).chain(runs) {
            for motion in [motion, motion.turned_over()] {
                let hand = motion.step(line, flaps.clone());
                let Ok(made) = preview_step(after, &hand) else { continue };
                let Some(Some((_, pieces))) = made.after.fold_creases().last() else { continue };
                let pieces: Vec<(DVec2, DVec2, bool)> =
                    pieces.iter().map(|piece| (piece.from, piece.to, piece.valley)).collect();
                let moved: Vec<ConvexPolygon> = made.moving.iter().map(|piece| piece.outline.clone()).collect();
                if !pieces.is_empty()
                    && covers(&pieces, &image)
                    && covers(&image, &pieces)
                    && same_paper(&moved, &image_paper)
                {
                    return Some(hand);
                }
            }
        }
    }
    None
}

/// Review R32, seed 10: a fold along an existing crease whose crease's
/// image one fold makes, but that fold moves other paper than the image
/// of what the step moves. No fold by hand is its partner.
#[test]
fn a_fold_that_makes_the_image_crease_and_moves_other_paper_is_no_partner() {
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let free = |x: f64, y: f64, degrees: f64| {
        Step::Crease(LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) })
    };
    let fold = |line: LineSpec, direction: Direction, flaps: FlapChoice| Step::Fold { line, direction, flaps };
    let before = [
        free(0.21, 0.297, 197.95994310257615),
        free(0.0, 0.297, 162.04005689742385),
        fold(
            LineSpec::EdgeOnto { moving: (at(0.0, 0.297), at(0.0, 0.0)), target: (at(0.21, 0.0), at(0.21, 0.297)) },
            Direction::Valley,
            FlapChoice::All,
        ),
        fold(LineSpec::Through(at(0.105, 0.297), at(0.0, 0.0)), Direction::Valley, FlapChoice::Only(vec![0])),
        fold(LineSpec::Through(at(0.105, 0.297), at(0.21, 0.0)), Direction::Mountain, FlapChoice::All),
    ];
    let sheet = Packet::unfolded(Paper::A4_80).expect("A4");
    let packet = before.iter().fold(sheet, |packet, step| fold_step(&packet, step).expect("the step folds"));
    let step = fold(
        LineSpec::Through(at(0.1157955816423046, 0.26646392621176695), at(0.105, 0.297)),
        Direction::Mountain,
        FlapChoice::Only(vec![2, 1]),
    );
    assert_eq!(partner_by_hand(&packet, &MirrorLine::default(), &step), None);
}

/// Review R32: on A4 folded in half across, the image of a fold along
/// `x = 0.15` has two pieces whose far ends lie on each other in the
/// packet. The line through two other points of it makes the partner.
#[test]
fn a_partner_whose_far_ends_lie_on_each_other_is_found_by_hand() {
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let across = Step::Fold {
        line: LineSpec::Through(at(0.0, 0.1485), at(0.21, 0.1485)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let packet = fold_step(&Packet::unfolded(Paper::A4_80).expect("A4"), &across).expect("folds across");
    let step = Step::Fold {
        line: LineSpec::Free { point: DVec2::new(0.15, 0.05), direction: Angle::from_degrees(90.0) },
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let hand = partner_by_hand(&packet, &MirrorLine::default(), &step).expect("one fold makes the partner");
    let pair = fold_pair(&packet, &MirrorLine::default(), &step).expect("the pair folds");
    let after = fold_step(&fold_step(&packet, &step).expect("the step folds"), &hand).expect("the hand folds");
    assert_eq!(super::spine::as_it_lies(&pair.after), super::spine::as_it_lies(&after));
}

/// True if two sets of pieces of the sheet cover the same paper, to a
/// hundredth of a square millimetre (as `same_paper` in the app's
/// `fold_stage/settle.rs` compares the paper that two steps move).
fn same_paper(a: &[ConvexPolygon], b: &[ConvexPolygon]) -> bool {
    const SAME_PAPER: f64 = 1e-8;
    let area = |pieces: &[ConvexPolygon]| pieces.iter().map(ConvexPolygon::area).sum::<f64>();
    let shared: f64 =
        a.iter().flat_map(|a| b.iter().filter_map(move |b| a.intersection(b))).map(|part| part.area()).sum();
    (area(a) - shared).abs() < SAME_PAPER && (area(b) - shared).abs() < SAME_PAPER
}

/// A bend of this angle turns its flap by almost nothing, so the parts of a
/// facet that it cuts must still meet.
const TINY_BEND_DEGREES: f64 = 0.001;

/// The largest distance in space between the two places of a corner that
/// two panels cut from one facet share on the sheet.
fn facet_seam_gap(packet: &Packet, plane: &PlaneGeometry) -> f64 {
    let facet_of = |panel: &Panel| {
        let points = panel.paper_points();
        let middle = points.iter().fold(DVec2::ZERO, |sum, &point| sum + point) / points.len() as f64;
        packet.facets().iter().position(|facet| facet.outline.contains(middle))
    };
    let mut parts: BTreeMap<usize, Vec<&Panel>> = BTreeMap::new();
    for panel in plane.panels() {
        if let Some(facet) = facet_of(panel) {
            parts.entry(facet).or_default().push(panel);
        }
    }
    let mut widest = 0.0_f64;
    for panels in parts.values() {
        for (index, first) in panels.iter().enumerate() {
            for second in &panels[index + 1..] {
                for (p, p_space) in first.paper_points().iter().zip(first.outline()) {
                    for (q, q_space) in second.paper_points().iter().zip(second.outline()) {
                        if p.distance(*q) < 1e-9 {
                            widest = widest.max(p_space.distance(*q_space));
                        }
                    }
                }
            }
        }
    }
    widest
}

/// The shape with each bend turned to [`TINY_BEND_DEGREES`].
fn with_tiny_bends(drawn: &Shape) -> Shape {
    let tiny = |bend: &Bend| Bend { angle: Angle::from_degrees(TINY_BEND_DEGREES), ..bend.clone() };
    Shape { bends: drawn.bends.iter().map(tiny).collect(), ..drawn.clone() }
}

/// Shapes a packet as drawn, and again with no fold opened, with the bends
/// turned to [`TINY_BEND_DEGREES`]. Checks that the parts of each facet
/// that a bend cuts meet: a facet has one height (D30). Returns how many of
/// the two shapes were built.
fn check_one_height(packet: &Packet, drawn: &Shape) -> Result<u64, String> {
    let bent = with_tiny_bends(drawn);
    let mut built = 0;
    for hinges in [drawn.hinges.clone(), Vec::new()] {
        let bent = Shape { hinges, ..bent.clone() };
        let Ok(plane) = shape(packet, &bent) else { continue };
        let (gap, thickness) = (facet_seam_gap(packet, &plane), packet.paper().thickness.metres());
        if gap > 0.01 * thickness {
            return Err(format!(
                "the parts of a facet lie {} paper thicknesses apart, shape {bent:?}",
                gap / thickness
            ));
        }
        built += 1;
    }
    Ok(built)
}

/// Folds the legal steps of a drawn program and checks [`check_one_height`]
/// after each step whose drawn shape has bends.
fn check_heights(draw: &ProgramDraw, tally: &mut Tally) -> Result<(), String> {
    let mut packet = Packet::unfolded(draw.paper).map_err(|error| error.to_string())?;
    let mut folds = Vec::new();
    for (step_draw, shape_draw) in &draw.rounds {
        let step = step_draw.step(&packet);
        let Ok(next) = fold_step(&packet, &step) else { continue };
        if step.is_fold() {
            folds.push(packet.step_count());
        }
        packet = next;
        let drawn = shape_draw.shape(&packet, &folds);
        if !drawn.bends.is_empty() {
            *tally.entry("bent shape built".to_string()).or_default() += check_one_height(&packet, &drawn)?;
        }
    }
    Ok(())
}

/// Runs `cases` random programs of up to `max_rounds` tried steps. The programs
/// depend on `seed` alone, so a failure shows again on the next run.
fn run(cases: u32, max_rounds: usize, seed: u64) -> Tally {
    run_checks(cases, seed, program_draw(max_rounds), check_program)
}

/// Runs `check` on `cases` values of `draw`, which depend on `seed` alone.
/// Returns what the checks met.
fn run_checks<S: Strategy>(
    cases: u32,
    seed: u64,
    draw: S,
    check: impl Fn(&S::Value, &mut Tally) -> Result<(), String>,
) -> Tally {
    let config = Config { cases, failure_persistence: None, max_shrink_iters: 2000, ..Config::default() };
    let mut bytes = [0_u8; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    let mut runner = TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &bytes));
    let tally = RefCell::new(Tally::new());
    let result = runner.run(&draw, |value| check(&value, &mut tally.borrow_mut()).map_err(TestCaseError::fail));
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

#[test]
fn a_pair_of_folds_leaves_the_program_symmetric() {
    let tally = run_checks(1000, seed(), pairs_draw(), check_pairs);
    println!("{tally:?}");
    let refused: u64 =
        tally.iter().filter(|(what, _)| what.starts_with("aligned partner refused")).map(|(_, count)| count).sum();
    let missed: u64 = tally.iter().filter(|(what, _)| what.starts_with("found none")).map(|(_, count)| count).sum();
    println!("partners of aligned folds refused: {refused}; partners found none of that one fold makes: {missed}");
    assert!(tally["pair folded"] > 100, "the run folded too few pairs: {tally:?}");
}

#[test]
fn a_bend_leaves_one_height_per_facet() {
    // Each preset with its own shape, then with drawn shapes. `folds` are
    // the positions of its fold steps.
    let presets: Vec<(Packet, Vec<usize>)> = Preset::ALL
        .iter()
        .map(|preset| {
            let program = preset.program();
            let packet = fold(&program).unwrap_or_else(|error| panic!("{}: {error}", preset.id()));
            assert!(check_one_height(&packet, &program.shape).is_ok_and(|built| built > 0), "{}", preset.id());
            let folds = (0..program.steps.len()).filter(|&at| program.steps[at].is_fold());
            (packet, folds.collect())
        })
        .collect();
    let on_presets = run_checks(1000, seed(), (0..presets.len(), shape_draw()), |(index, shape_draw), tally| {
        let (packet, folds) = &presets[*index];
        let drawn = shape_draw.shape(packet, folds);
        if !drawn.bends.is_empty() {
            *tally.entry("bent shape built".to_string()).or_default() += check_one_height(packet, &drawn)?;
        }
        Ok(())
    });
    let on_programs = run_checks(150, seed(), program_draw(12), check_heights);
    println!("on presets {on_presets:?}, on programs {on_programs:?}");
    assert!(on_presets["bent shape built"] > 200 && on_programs["bent shape built"] > 100);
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

    // A fold along x = 0.1, checked against a point on the fold a tenth of
    // a millimetre beside it, on either side (R25: the point on the side
    // that stays does not move, so its distance from the crease counts).
    let line = Line2::through(DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.297)).unwrap();
    let folded = fold_step(&sheet, &fold_along(LineSpec::Through(at(0.1, 0.0), at(0.1, 0.297)))).unwrap();
    let mirror = [Isometry2::reflection(&line)];
    let bottom = Alignment::LineOntoItself(Segment::new(at(0.0, 0.0), at(0.21, 0.0)).unwrap());
    let with_pivot = |x: f64| Alignments::new(Alignment::OnFold(at(x, 0.15)), bottom).unwrap();
    assert_eq!(check_alignments(&sheet, &folded, &with_pivot(0.1), &mirror), Ok(()));
    for x in [0.0999, 0.1001] {
        assert!(check_alignments(&sheet, &folded, &with_pivot(x), &mirror).is_err(), "{x}");
    }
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

#[test]
fn the_check_of_the_layer_order_finds_a_wrong_order() {
    let free = |x: f64, y: f64, degrees: f64| LineSpec::Free {
        point: DVec2::new(x, y),
        direction: Angle::from_degrees(degrees),
    };
    let fold_along = |line: LineSpec| Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All };
    // The sheet folded in half twice: four layers, with two creases on each
    // other at the second fold, one inside the other.
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let half = fold_step(&sheet, &fold_along(free(0.105, 0.0, 90.0))).unwrap();
    let quarter = fold_step(&half, &fold_along(free(0.21, 0.15, 180.0))).unwrap();
    assert_eq!(quarter.facets().len(), 4);
    assert_eq!(layer_order_fault(&quarter), None);
    // Two neighbouring layers swapped: the two creases now pass through
    // each other, or a layer lies inside a fold that it runs across.
    for swap in 0..3 {
        let mut facets = quarter.facets().to_vec();
        facets.swap(swap, swap + 1);
        let wrong = quarter.with_facets(facets);
        assert!(layer_order_fault(&wrong).is_some(), "layers {swap} and {} swapped", swap + 1);
        // The paper is still whole and joined, so the other checks on a
        // packet have nothing to find but the kind of the creases.
        assert_eq!(torn_crease(&wrong), None);
    }
    // A corner tucked into the pocket under a layer that lies flat across
    // x = 0.105 (`tuck_between_a_flat_seam.ron`), then put between the two
    // facets of that layer, as the engine once did: it runs across their seam.
    let text = include_str!("../../tests/fuzz_findings/tuck_between_a_flat_seam.ron");
    let tucked = fold(&parse_program(text).unwrap()).unwrap();
    assert_eq!(layer_order_fault(&tucked), None);
    let holding = |x: f64, y: f64| tucked.facets().iter().position(|facet| facet.outline.contains(DVec2::new(x, y)));
    let (corner, left, right) =
        (holding(0.2, 0.01).unwrap(), holding(0.05, 0.25).unwrap(), holding(0.15, 0.25).unwrap());
    let mut facets = tucked.facets().to_vec();
    let moved = facets.remove(corner);
    facets.insert(left.min(right), moved);
    let wrong = tucked.with_facets(facets);
    assert!(layer_order_fault(&wrong).is_some());
    assert_eq!(torn_crease(&wrong), None);

    // The heights of the flat shape follow the order of the facets.
    let flat = shape(&quarter, &Shape::default()).unwrap();
    assert_eq!(flat_height_fault(&quarter, &flat), None);
    let mut panels = flat.panels().to_vec();
    panels.swap(0, 1);
    assert!(flat_height_fault(&quarter, &PlaneGeometry::new(*flat.paper(), panels)).is_some());
}

/// Review R8: in `kawasaki_near_edge.ron` after step 6 the outline of a
/// facet runs within a micrometre of a crease along its whole length, and
/// `points_at` gives up on every cross-section of that crease. The bottom
/// facet put at position 31 puts paper through that crease (the engine's
/// own conditions find it), and the check sees nothing.
#[test]
fn the_check_of_the_layer_order_sees_a_crease_beside_an_edge() {
    let text = include_str!("../../tests/fuzz_findings/kawasaki_near_edge.ron");
    let program = parse_program(text).unwrap();
    let packet = program.steps[..7]
        .iter()
        .fold(Packet::unfolded(program.paper).unwrap(), |packet, step| fold_step(&packet, step).unwrap());
    assert_eq!(layer_order_fault(&packet), None);
    let mut facets = packet.facets().to_vec();
    let bottom = facets.remove(0);
    facets.insert(31, bottom);
    assert!(layer_order_fault(&packet.with_facets(facets)).is_some());
}

#[test]
fn the_check_for_loose_seams_finds_a_panel_out_of_place() {
    let program = Preset::ClassicDart.program();
    let plane = shape(&fold(&program).unwrap(), &program.shape).unwrap();
    assert_eq!(loose_seam(&plane), None);
    // One panel moved by a centimetre: its creases come apart.
    let mut panels = plane.panels().to_vec();
    let moved = panels[3].outline().iter().map(|&corner| corner + DVec3::new(0.0, 0.01, 0.0)).collect();
    panels[3] = Panel::new(moved, panels[3].paper_points().to_vec(), panels[3].stack_rank()).unwrap();
    assert!(loose_seam(&PlaneGeometry::new(*plane.paper(), panels)).is_some());
}

#[test]
fn the_check_of_one_height_finds_parts_of_a_facet_apart() {
    let program = Preset::ClassicDart.program();
    let packet = fold(&program).unwrap();
    let plane = shape(&packet, &with_tiny_bends(&program.shape)).unwrap();
    let thickness = packet.paper().thickness.metres();
    assert!(facet_seam_gap(&packet, &plane) < 0.01 * thickness);
    // Each panel moved by another number of paper thicknesses: the two parts
    // of a wing that a bend cuts come apart.
    let apart = plane.panels().iter().enumerate().map(|(index, panel)| {
        let lift = DVec3::new(0.0, index as f64 * thickness, 0.0);
        let moved = panel.outline().iter().map(|&corner| corner + lift).collect();
        Panel::new(moved, panel.paper_points().to_vec(), panel.stack_rank()).unwrap()
    });
    let apart = PlaneGeometry::new(*plane.paper(), apart.collect());
    assert!(facet_seam_gap(&packet, &apart) >= thickness * (1.0 - 1e-9));
}
