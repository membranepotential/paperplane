//! Shaping: opening the flat packet into a 3D plane (decision D9).
//!
//! The flat packet lies in a "packet frame": packet coordinates in `x` and
//! `y`, the layers stacking toward `+z` around the middle plane of the
//! packet at `z = 0`. Each facet is flat and has one height (see `stack`).
//!
//! Each opened fold and each bend is a joint: a set of facets that turns
//! about a line of the packet. Joints nest (a later fold inside an earlier
//! flap), so applying them from the innermost outward, all about their axes
//! in the flat packet, gives every facet its pose. Facets that share their
//! set of joints move as one rigid body and keep their heights from the flat
//! packet.
//!
//! One simplification remains, below the thickness of the stack: a joint has
//! one straight axis at one height, although the facets it hangs on can lie
//! at different heights along the crease.

use std::collections::{BTreeMap, BTreeSet};

use glam::{DAffine3, DQuat};
use paper_geom::{Angle, ConvexPolygon, DVec2, DVec3, Isometry2, LENGTH_EPS, Line2, Side};

use crate::collide::{EDGE_MARGIN_IN_THICKNESSES, Sheet, find_collision};
use crate::construction::constructed_line;
use crate::cut::{Cut, Part, cut_for, settle};
use crate::joined::shared_edge;
use crate::overlap::Bounds;
use crate::packet::StepRecord;
use crate::rules::{check_blocked, require_a_fold, require_few_facets};
use crate::stack::{Level, levels_of_parts};
use crate::{
    Direction, Facet, FoldError, Location, Mark, Orientation, Packet, Panel, PanelError, PlaneGeometry, Shape, Up,
};

/// Why a packet cannot be opened into the requested shape (decision D9).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ShapeError {
    #[error("step {step} does not exist or is not a fold")]
    NotAFold { step: usize },
    #[error("the fold of step {step} is opened twice")]
    DuplicateHinge { step: usize },
    #[error("the angle of the fold of step {step} must lie between 0° and 180°")]
    HingeAngleOutOfRange { step: usize },
    /// Another fold holds this fold closed: it crosses the crease of this
    /// fold, or wraps its flap, or it is opened too and would have to turn
    /// a part of the same flap in a different way.
    ///
    /// `by` is the step of that fold, which is closed in the requested
    /// shape; opening it flat first (a hinge at 0°) can free this fold.
    /// `None` if no single fold can be named.
    #[error("the fold of step {step} is locked by another fold")]
    Locked { step: usize, by: Option<usize> },
    /// A later fold along the same line folded the flap back, so there is no
    /// fold left to open.
    #[error("the fold of step {step} was laid flat again by a later fold")]
    LaidFlat { step: usize },
    /// In the requested shape, the flap of this fold or its crease passes
    /// through other paper. `at` is a place on that other paper, on the
    /// packet as folded.
    #[error("opening the fold of step {step} makes the paper collide with itself")]
    Collides { step: usize, at: Location },
    /// In the requested shape, the flap of this bend or its crease passes
    /// through other paper. `at` is a place on that other paper, on the
    /// packet as folded.
    #[error("bend {bend} makes the paper collide with itself")]
    BendCollides { bend: usize, at: Location },
    /// The bend is refused as a fold along its line would be. A place in
    /// the error lies on the packet as folded.
    #[error("bend {bend}: {error}")]
    Bend { bend: usize, error: FoldError },
    #[error("the angle of bend {bend} must lie between 0° and 180°")]
    BendAngleOutOfRange { bend: usize },
    #[error("bend {bend} crosses an opened fold or an earlier bend, so the paper would tear")]
    BendCrosses { bend: usize },
    #[error("the axis of the plane: {0}")]
    Orientation(FoldError),
    #[error("internal error, a panel came out invalid: {0}")]
    Panel(#[from] PanelError),
}

/// Something that turns a set of facets about a line of the flat packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum JointId {
    Hinge { step: usize },
    Bend { index: usize },
}

impl JointId {
    fn collides(self, at: Location) -> ShapeError {
        match self {
            JointId::Hinge { step } => ShapeError::Collides { step, at },
            JointId::Bend { index } => ShapeError::BendCollides { bend: index, at },
        }
    }
}

/// A stretch of a pressed crease as a place on the packet as folded.
fn crease_in_packet(packet: &Packet, facets: &[Facet], crease: &PressedCrease) -> Location {
    let to_paper = facets[crease.facets.0].placement.inverse();
    let (from, to) = (to_paper.apply(crease.line.at(crease.from)), to_paper.apply(crease.line.at(crease.to)));
    Location::of(packet, Mark::Segment(from, to))
}

/// The step that folded a pressed crease: the latest one that moved one of
/// its two facets and not the other.
fn folded_by(facets: &[Facet], crease: &PressedCrease) -> Option<usize> {
    let (lower, upper) = (&facets[crease.facets.0].moved_by, &facets[crease.facets.1].moved_by);
    let only = |a: &[usize], b: &[usize]| a.iter().filter(|step| !b.contains(step)).max().copied();
    only(lower, upper).max(only(upper, lower))
}

/// How the flap of a joint turns about its line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turn {
    /// On the flat packet.
    line: Line2,
    /// True if the flap lies on the left of the line.
    left: bool,
    /// True if the flap moves toward the viewer, `+z` in the packet frame.
    rises: bool,
    /// In radians. Zero leaves the flap as it lies in the flat packet.
    angle: f64,
}

#[derive(Debug, Clone)]
struct Joint {
    id: JointId,
    /// One flag per facet.
    members: Vec<bool>,
    turn: Turn,
}

/// Opens the flat packet into a 3D plane.
pub fn shape(packet: &Packet, shape: &Shape) -> Result<PlaneGeometry, ShapeError> {
    crate::probe::count();
    let opened = opened_hinges(packet, shape)?;
    let CutPacket { facets: cut, bends, wholes } = cut_bends(packet, shape)?;
    let frame = plane_frame(packet, &shape.orientation)?;
    let anchor = anchor(&cut, &bends, &wholes);

    // A fold that is opened flat is unfolded on the flat packet, the latest
    // first, as a hand would do it. The other folds and the bends then open
    // on the packet as it lies after that: a crease is locked by a later
    // fold only while that fold is closed.
    let mut flat: Vec<usize> = opened.iter().filter(|hinge| hinge.is_flat()).map(|hinge| hinge.step).collect();
    flat.sort_unstable_by(|a, b| b.cmp(a));
    let start = Lay { origins: (0..cut.len()).collect(), facets: cut.clone() };
    let lay = flat.into_iter().try_fold(start, |lay, step| lay.unfolded(packet, step, &bends))?;
    let bends: Vec<BendCut> = bends.iter().map(|bend| bend.carried(&cut, &lay)).collect();
    let Lay { facets, origins } = lay;
    let hinges = opened
        .iter()
        .filter(|hinge| !hinge.is_flat())
        .map(|hinge| Ok((hinge.step, hinge_turn(&facets, hinge.step, hinge.turn_angle())?)))
        .collect::<Result<Vec<(usize, Turn)>, ShapeError>>()?;

    let mut joints: Vec<Joint> = Vec::with_capacity(hinges.len() + bends.len());
    for (step, turn) in hinges {
        let members: Vec<bool> = facets.iter().map(|facet| facet.moved_by.contains(&step)).collect();
        // Two opened folds that each turn only a part of the other's flap
        // cannot both turn it rigidly.
        if let Some(other) = joints.iter().find(|other| !nested_either_way(&members, &other.members)) {
            let (earlier, later) = match other.id {
                JointId::Hinge { step: other } => (step.min(other), Some(step.max(other))),
                JointId::Bend { .. } => (step, None),
            };
            return Err(ShapeError::Locked { step: earlier, by: later });
        }
        joints.push(Joint { id: JointId::Hinge { step }, members, turn });
    }
    for (index, BendCut { turn, members }) in bends.into_iter().enumerate() {
        if joints.iter().any(|hinge| !nested_either_way(&members, &hinge.members)) {
            return Err(ShapeError::BendCrosses { bend: index });
        }
        joints.push(Joint { id: JointId::Bend { index }, members, turn });
    }
    // Inner joints first: a nested flap has fewer facets than the one that
    // holds it. Among equal sets, the later joint is the inner one.
    let size = |joint: &Joint| joint.members.iter().filter(|&&m| m).count();
    joints.sort_by(|a, b| size(a).cmp(&size(b)).then(b.id.cmp(&a.id)));

    let thickness = packet.paper().thickness.metres();
    let outlines: Vec<ConvexPolygon> = facets.iter().map(Facet::packet_outline).collect();
    if !joints.is_empty() {
        let pressed = pressed_creases(&facets, &outlines);
        let wrapped = joints.iter().find_map(|joint| Some((joint, wrapped_by(&pressed, &joint.members)?)));
        if let Some((joint, outer)) = wrapped {
            return Err(match joint.id {
                JointId::Hinge { step } => ShapeError::Locked { step, by: folded_by(&facets, outer) },
                JointId::Bend { index } => {
                    ShapeError::BendCollides { bend: index, at: crease_in_packet(packet, &facets, outer) }
                }
            });
        }
    }
    // The parts into which the bends cut a facet lie at one height.
    let wholes: Vec<usize> = origins.iter().map(|&origin| wholes[origin]).collect();
    let levels = levels_of_parts(&outlines, &wholes);
    let roots: Vec<Vec<Root>> =
        joints.iter().map(|joint| roots(&facets, &outlines, &joint.members, &joint.turn.line)).collect();
    let motions: Vec<DAffine3> = joints
        .iter()
        .zip(&roots)
        .map(|(joint, roots)| motion(&joint.turn, axis_height(joint.turn.rises, roots, &levels, thickness)))
        .collect();

    // Facets with the same joints form one rigid body.
    let mut bodies: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
    let body_of: Vec<usize> = (0..facets.len())
        .map(|facet| {
            let key: Vec<usize> = (0..joints.len()).filter(|&j| joints[j].members[facet]).collect();
            let next = bodies.len();
            *bodies.entry(key).or_insert(next)
        })
        .collect();
    let mut poses = vec![DAffine3::IDENTITY; bodies.len()];
    for (key, &body) in &bodies {
        poses[body] = key.iter().fold(DAffine3::IDENTITY, |pose, &j| motions[j] * pose);
    }

    // A point of the flat packet, at a height, placed in the packet frame.
    let place = |facet: usize, at: DVec2, height: f64| poses[body_of[facet]].transform_point3(at.extend(height));
    // The anchor goes back to where it lies in the packet as folded, and
    // all other paper with it. Paper that no joint turned and no fold was
    // unfolded from lies there already, exactly.
    let lies_there = |facet: usize| {
        joints.iter().all(|joint| !joint.members[facet]) && facets[facet].placement == cut[origins[facet]].placement
    };
    let frame = match anchor.and_then(|anchor| origins.iter().position(|&origin| origin == anchor)) {
        Some(facet) if !lies_there(facet) => {
            let back = facets[facet].placement.inverse().then(&cut[origins[facet]].placement);
            frame * lifted(&back) * poses[body_of[facet]].inverse()
        }
        _ => frame,
    };
    let mut panels = Vec::with_capacity(facets.len());
    for (facet, &origin) in origins.iter().enumerate() {
        // The corners in the order they have on the packet as folded, also
        // for a facet that was unfolded: a panel then is the same polygon,
        // corner for corner, whether its fold is opened flat or almost flat.
        let (folded, height) = (&cut[origin], levels[facet].height(thickness));
        let to_paper = folded.placement.inverse();
        let paper_points: Vec<DVec2> = folded.packet_outline().vertices().iter().map(|&v| to_paper.apply(v)).collect();
        let on_the_lay = paper_points.iter().map(|&point| facets[facet].placement.apply(point));
        let in_space = on_the_lay.map(|v| frame.transform_point3(place(facet, v, height))).collect();
        panels.push(Panel::new(in_space, paper_points, levels[facet].below)?);
    }

    // One body cannot collide with itself: it lies as in the flat packet.
    if bodies.len() > 1 {
        let margin = EDGE_MARGIN_IN_THICKNESSES * thickness;
        let bounds: Vec<Bounds> = outlines.iter().map(Bounds::of).collect();

        // A crease stays in place while its flap turns. Paper that lies on
        // the flap at the crease is therefore in the way at any angle,
        // unless a joint of its own moved it away from there by more than
        // the stack is high.
        let highest_pile = levels.iter().map(|level| level.pile()).max().unwrap_or(1);
        let stack_height = f64::from(highest_pile) * thickness;
        let stays = |facet: usize, rest: usize, at: DVec2| {
            place(facet, at, 0.0).distance(place(rest, at, 0.0)) < stack_height + margin
        };
        for (joint, roots) in joints.iter().zip(&roots) {
            for root in roots {
                let Some(beside) = beside_crease(&joint.turn, margin / 2.0) else { continue };
                let in_the_way = (0..facets.len()).filter(|&facet| !joint.members[facet]).find_map(|facet| {
                    covered_point(&beside, root, &outlines[facet])
                        .filter(|&probe| {
                            // The facet order tells which of two facets lies above the other.
                            let lifts = |member: usize| if joint.turn.rises { member < facet } else { member > facet };
                            let pushed = (0..facets.len()).any(|member| {
                                joint.members[member]
                                    && lifts(member)
                                    && bounds[member].touches(&bounds[facet])
                                    && outlines[member].contains(probe)
                            });
                            pushed && stays(facet, root.rest, probe)
                        })
                        .map(|probe| Mark::Point(facets[facet].placement.inverse().apply(probe)))
                });
                if let Some(on_sheet) = in_the_way {
                    return Err(joint.id.collides(Location::of(packet, on_sheet)));
                }
            }
        }

        // Each sheet with its facet.
        let (sheets, of_facet): (Vec<Sheet>, Vec<usize>) = (0..facets.len())
            .filter_map(|facet| {
                let (inner, height) = (inset(&outlines[facet], margin)?, levels[facet].height(thickness));
                let corners = inner.vertices().iter().map(|&v| place(facet, v, height)).collect();
                Some((Sheet::new(body_of[facet], corners), facet))
            })
            .unzip();
        if let Some((first, second)) = find_collision(&sheets, thickness) {
            let key_of = |sheet: usize| {
                bodies.iter().find(|&(_, &body)| body == sheets[sheet].body).map_or(&[][..], |(key, _)| key.as_slice())
            };
            let (a, b) = (key_of(first), key_of(second));
            // The joint to blame turns one of the two bodies and not the
            // other; of several, the innermost. The other paper is the
            // sheet that it does not turn.
            if let Some(joint) = (0..joints.len()).find(|j| a.contains(j) != b.contains(j)) {
                let other = of_facet[if a.contains(&joint) { second } else { first }];
                let at = Location::of(packet, Mark::Point(facets[other].outline.centroid()));
                return Err(joints[joint].id.collides(at));
            }
        }
    }
    // The panels in the order of the facets of the packet as folded, so
    // that a panel is the same paper whichever folds are opened flat.
    let mut panels: Vec<(usize, Panel)> = origins.into_iter().zip(panels).collect();
    panels.sort_by_key(|&(origin, _)| origin);
    Ok(PlaneGeometry::new(*packet.paper(), panels.into_iter().map(|(_, panel)| panel).collect()))
}

/// A stretch of a crease on the flat packet where the paper is folded onto
/// itself: two facets that are joined on the sheet and lie on each other.
#[derive(Debug, Clone, Copy)]
struct PressedCrease {
    /// The two facets, the lower one first.
    facets: (usize, usize),
    line: Line2,
    /// The stretch, as positions along `line`.
    from: f64,
    to: f64,
    /// True if the two facets lie on the left of `line`.
    left: bool,
}

fn pressed_creases(facets: &[Facet], outlines: &[ConvexPolygon]) -> Vec<PressedCrease> {
    let bounds: Vec<Bounds> = outlines.iter().map(Bounds::of).collect();
    let mut creases = Vec::new();
    for lower in 0..facets.len() {
        for upper in lower + 1..facets.len() {
            // The two parts of a facet that a bend cut are not folded.
            if !bounds[lower].touches(&bounds[upper]) || facets[lower].moved_by == facets[upper].moved_by {
                continue;
            }
            let placement = &facets[lower].placement;
            let Some((a, b)) = shared_edge(&facets[lower].outline, &facets[upper].outline) else { continue };
            let Some(line) = Line2::through(placement.apply(a), placement.apply(b)) else { continue };
            let left = |facet: usize| line.signed_distance(outlines[facet].centroid()) > 0.0;
            if left(lower) == left(upper) {
                let (at_a, at_b) = (line.param(placement.apply(a)), line.param(placement.apply(b)));
                let (from, to) = (at_a.min(at_b), at_a.max(at_b));
                creases.push(PressedCrease { facets: (lower, upper), line, from, to, left: left(lower) });
            }
        }
    }
    creases
}

/// The crease outside the set of `members` that a crease inside it is
/// folded into, if there is one: they lie on the same stretch of the packet, and
/// the two facets of one lie between the two facets of the other. The inner
/// paper cannot leave the outer fold, so the set cannot turn away from the
/// rest of the paper.
fn wrapped_by<'a>(creases: &'a [PressedCrease], members: &[bool]) -> Option<&'a PressedCrease> {
    let all = |crease: &&PressedCrease, member: bool| {
        members[crease.facets.0] == member && members[crease.facets.1] == member
    };
    let inside = |outer: &PressedCrease, inner: &PressedCrease| {
        outer.facets.0 < inner.facets.0 && inner.facets.1 < outer.facets.1
    };
    creases.iter().filter(|crease| all(crease, true)).find_map(|own| {
        creases.iter().filter(|crease| all(crease, false)).find(|other| {
            let same_stretch = own.left
                == (own.line.signed_distance(other.line.at(other.from) + other_side(other)) > 0.0)
                && own.line.side(other.line.at(other.from)) == Side::On
                && own.line.side(other.line.at(other.to)) == Side::On
                && {
                    let (a, b) = (own.line.param(other.line.at(other.from)), own.line.param(other.line.at(other.to)));
                    a.max(b).min(own.to) - a.min(b).max(own.from) > LENGTH_EPS
                };
            same_stretch && (inside(own, other) || inside(other, own))
        })
    })
}

/// A step from the line of a pressed crease toward its two facets.
fn other_side(crease: &PressedCrease) -> DVec2 {
    crease.line.left_normal() * if crease.left { 1.0 } else { -1.0 }
}

/// The line of a joint, moved by `distance` into its flap.
fn beside_crease(turn: &Turn, distance: f64) -> Option<Line2> {
    let into_flap = turn.line.left_normal() * if turn.left { distance } else { -distance };
    Line2::new(turn.line.point() + into_flap, turn.line.dir())
}

/// A point just beside the crease of `root`, on the flap, that `outline`
/// covers. `beside` is the joint's line moved a little into the flap.
fn covered_point(beside: &Line2, root: &Root, outline: &ConvexPolygon) -> Option<DVec2> {
    let (enter, exit) = outline.line_interval(beside)?;
    let (from, to) = (enter.max(root.from), exit.min(root.to));
    (to - from > LENGTH_EPS).then(|| beside.at((from + to) / 2.0))
}

/// The polygon made smaller by `margin` on every side. `None` if nothing is left.
fn inset(outline: &ConvexPolygon, margin: f64) -> Option<ConvexPolygon> {
    outline.edges().try_fold(outline.clone(), |rest, (a, b)| {
        // The inside lies on the left of every edge.
        let edge = Line2::through(a, b)?;
        let moved = Line2::new(edge.point() + edge.left_normal() * margin, edge.dir())?;
        rest.split(&moved).left
    })
}

/// A fold that the shape opens.
#[derive(Debug, Clone, Copy)]
struct Opened {
    step: usize,
    /// The hinge angle (D9): 180° is pressed flat, as folded, 0° opened
    /// flat again. An opened fold has less than 180°.
    angle: Angle,
}

impl Opened {
    /// True if the fold is opened all the way: the paper lies flat there.
    fn is_flat(&self) -> bool {
        self.angle.radians() == 0.0
    }

    /// How far the flap turns back from where it lies in the flat packet,
    /// in radians.
    fn turn_angle(&self) -> f64 {
        Angle::HALF_TURN.radians() - self.angle.radians()
    }
}

/// The hinges that open, after checking the list. A hinge at 180° stays as
/// folded and is left out.
fn opened_hinges(packet: &Packet, shape: &Shape) -> Result<Vec<Opened>, ShapeError> {
    let mut opened = Vec::new();
    for hinge in &shape.hinges {
        let step = hinge.step;
        let Some(StepRecord::Fold { .. }) = packet.steps().get(step) else {
            return Err(ShapeError::NotAFold { step });
        };
        if shape.hinges.iter().filter(|h| h.step == step).count() > 1 {
            return Err(ShapeError::DuplicateHinge { step });
        }
        if !(0.0..=180.0).contains(&hinge.angle.degrees()) {
            return Err(ShapeError::HingeAngleOutOfRange { step });
        }
        if hinge.angle.degrees() < 180.0 {
            opened.push(Opened { step, angle: hinge.angle });
        }
    }
    Ok(opened)
}

/// The facets of the packet, cut by the bends, while the folds that are
/// opened flat are unfolded one after the other.
#[derive(Debug, Clone)]
struct Lay {
    /// Bottom to top.
    facets: Vec<Facet>,
    /// For each facet, its position in the list before any fold was unfolded.
    origins: Vec<usize>,
}

impl Lay {
    /// Unfolds the fold of `step`: its flap turns over about its crease and
    /// comes to lie on the other side of it, on top of the paper there if it
    /// was folded on top, else below it. The flap must be free to open, by
    /// the rules for any opened fold, and no paper that stays may lie on it.
    fn unfolded(self, packet: &Packet, step: usize, bends: &[BendCut]) -> Result<Lay, ShapeError> {
        let turn = hinge_turn(&self.facets, step, Angle::HALF_TURN.radians())?;
        let members: Vec<bool> = self.facets.iter().map(|facet| facet.moved_by.contains(&step)).collect();
        let outlines: Vec<ConvexPolygon> = self.facets.iter().map(Facet::packet_outline).collect();
        let pressed = pressed_creases(&self.facets, &outlines);
        if let Some(outer) = wrapped_by(&pressed, &members) {
            return Err(ShapeError::Locked { step, by: folded_by(&self.facets, outer) });
        }
        // A bend line that runs across the crease would be torn in two.
        let turns_with = |bend: &BendCut| self.origins.iter().map(|&origin| bend.members[origin]).collect::<Vec<_>>();
        if let Some(bend) = bends.iter().position(|bend| !nested_either_way(&turns_with(bend), &members)) {
            return Err(ShapeError::BendCrosses { bend });
        }
        let parts: Vec<Part> = (self.facets.into_iter().zip(&members).enumerate())
            .map(|(origin, (facet, &moving))| Part { facet, origin, moving })
            .collect();
        // Unfolding is a fold of the flap about the same line, the other
        // way round: toward the viewer if the flap lies on top.
        let line = if turn.left { turn.line } else { turn.line.reversed() };
        let direction = if turn.rises { Direction::Valley } else { Direction::Mountain };
        let flap: Vec<usize> = (0..parts.len()).filter(|&part| parts[part].moving).collect();
        check_blocked(&parts, &outlines, &line, direction, &flap, |_| false)
            .map_err(|in_the_way| ShapeError::Collides { step, at: Location::of(packet, in_the_way.at.on_sheet) })?;

        let mirror = Isometry2::reflection(&line);
        let (flap, rest): (Vec<Part>, Vec<Part>) = parts.into_iter().partition(|part| part.moving);
        let flap = flap.into_iter().rev().map(|mut part| {
            part.facet.placement = part.facet.placement.then(&mirror);
            part.facet.moved_by.retain(|&moved_by| moved_by != step);
            part
        });
        let parts: Vec<Part> =
            if turn.rises { rest.into_iter().chain(flap).collect() } else { flap.chain(rest).collect() };
        let origins = parts.iter().map(|part| self.origins[part.origin]).collect();
        Ok(Lay { facets: parts.into_iter().map(|part| part.facet).collect(), origins })
    }
}

/// Finds the crease of a fold step on the flat packet and how its flap opens.
///
/// The crease is every edge on the sheet where paper the step moved meets
/// paper it did not move. Later folds carry these edges along. The fold can
/// open as a hinge if all of them still lie on one line of the packet, with
/// the flap on one side of it and folded the same way, either on top of the
/// paper it hangs on or below it (decision D9).
fn hinge_turn(facets: &[Facet], step: usize, angle: f64) -> Result<Turn, ShapeError> {
    let bounds: Vec<Bounds> = facets.iter().map(|facet| Bounds::of(&facet.outline)).collect();
    // Each crease edge as a segment on the packet, with its two facets.
    let mut crease: Vec<(usize, usize, DVec2, DVec2)> = Vec::new();
    for (flap, facet) in facets.iter().enumerate().filter(|(_, facet)| facet.moved_by.contains(&step)) {
        for (rest, other) in facets.iter().enumerate().filter(|(_, other)| !other.moved_by.contains(&step)) {
            if bounds[flap].touches(&bounds[rest])
                && let Some((a, b)) = shared_edge(&facet.outline, &other.outline)
            {
                crease.push((flap, rest, facet.placement.apply(a), facet.placement.apply(b)));
            }
        }
    }
    // The earliest later fold that moved a part of the paper at the crease
    // and not all of it.
    let at_crease = || crease.iter().flat_map(|&(flap, rest, ..)| [flap, rest]);
    let moved = |facet: usize, by: usize| facets[facet].moved_by.contains(&by);
    let later: BTreeSet<usize> =
        at_crease().flat_map(|facet| facets[facet].moved_by.iter().copied()).filter(|&by| by > step).collect();
    let by = later.into_iter().find(|&by| at_crease().any(|facet| moved(facet, by) != moved(crease[0].0, by)));
    let locked = ShapeError::Locked { step, by };
    // The longest edge gives the most exact line.
    let longest = crease.iter().max_by(|a, b| a.2.distance(a.3).total_cmp(&b.2.distance(b.3)));
    let line = longest.and_then(|&(_, _, a, b)| Line2::through(a, b)).ok_or(locked.clone())?;
    if crease.iter().any(|&(_, _, a, b)| line.side(a) != Side::On || line.side(b) != Side::On) {
        // A later fold crossed the crease and bent it.
        return Err(locked);
    }
    let side_of = |facet: usize| line.signed_distance(facets[facet].packet_outline().centroid()) > 0.0;
    let mut turn: Option<(bool, bool)> = None;
    for &(flap, rest, _, _) in &crease {
        let left = side_of(flap);
        if left != side_of(rest) {
            // The two facets lie side by side: the paper is flat here.
            return Err(ShapeError::LaidFlat { step });
        }
        let here = (left, flap > rest);
        if *turn.get_or_insert(here) != here {
            // A later fold folded the crease onto itself.
            return Err(locked);
        }
    }
    let (left, rises) = turn.ok_or(locked)?;
    Ok(Turn { line, left, rises, angle })
}

/// What a bend turns.
#[derive(Debug, Clone)]
struct BendCut {
    turn: Turn,
    /// One flag per facet.
    members: Vec<bool>,
}

impl BendCut {
    /// The bend after the folds that are opened flat were unfolded: its
    /// flags follow the facets to their new places, and its line goes with
    /// the paper it lies on. Paper that was turned over bends the other way
    /// round, seen from above.
    ///
    /// `cut` are the facets as the bends cut them, `lay` the same facets
    /// after the unfolding.
    fn carried(&self, cut: &[Facet], lay: &Lay) -> BendCut {
        let members: Vec<bool> = lay.origins.iter().map(|&origin| self.members[origin]).collect();
        // The line lies where the flap of the bend hangs on the other paper.
        // All these places went the same way: an unfolded fold holds the
        // whole bend or none of its line, see `Lay::unfolded`.
        let outlines: Vec<ConvexPolygon> = cut.iter().map(Facet::packet_outline).collect();
        let at_the_line = roots(cut, &outlines, &self.members, &self.turn.line).first().map(|root| root.flap);
        let now = at_the_line.and_then(|origin| lay.origins.iter().position(|&o| o == origin).map(|at| (origin, at)));
        let Some((origin, at)) = now else { return BendCut { turn: self.turn, members } };
        let moved = cut[origin].placement.inverse().then(&lay.facets[at].placement);
        let line = Line2::new(moved.apply(self.turn.line.point()), moved.apply_dir(self.turn.line.dir()));
        let turn = Turn {
            line: line.unwrap_or(self.turn.line),
            left: self.turn.left != moved.is_mirrored(),
            rises: self.turn.rises != moved.is_mirrored(),
            angle: self.turn.angle,
        };
        BendCut { turn, members }
    }
}

/// The flat packet, cut along every bend line.
struct CutPacket {
    /// The cut facets, bottom to top.
    facets: Vec<Facet>,
    /// What each bend turns.
    bends: Vec<BendCut>,
    /// For each cut facet, the facet of the packet it is a part of.
    wholes: Vec<usize>,
}

/// Cuts the flat packet along every bend line.
fn cut_bends(packet: &Packet, shape: &Shape) -> Result<CutPacket, ShapeError> {
    let mut facets = packet.facets().to_vec();
    let mut wholes: Vec<usize> = (0..facets.len()).collect();
    // Rebuilt whenever a later bend cuts the facets again.
    let mut cuts: Vec<BendCut> = Vec::new();
    for (index, bend) in shape.bends.iter().enumerate() {
        // A refusal names a facet as cut by the bends before this one.
        let error = |error| {
            let error = match error {
                FoldError::Sliver { at, instead } => {
                    FoldError::Sliver { at: Location::of(packet, at.on_sheet), instead }
                }
                other => other,
            };
            ShapeError::Bend { bend: index, error }
        };
        if !(0.0..=180.0).contains(&bend.angle.degrees()) {
            return Err(ShapeError::BendAngleOutOfRange { bend: index });
        }
        let constructed = constructed_line(&packet.with_facets(facets.clone()), &bend.line).map_err(error)?;
        let Cut { line, pieces, moving, .. } = cut_for(&facets, &[], constructed, &bend.flaps).map_err(error)?;
        require_a_fold(&pieces, &moving).map_err(error)?;
        let parts = settle(&facets, pieces, &moving);
        require_few_facets(&parts).map_err(error)?;
        for earlier in &mut cuts {
            earlier.members = parts.iter().map(|part| earlier.members[part.origin]).collect();
        }
        wholes = parts.iter().map(|part| wholes[part.origin]).collect();
        let members: Vec<bool> = parts.iter().map(|part| part.moving).collect();
        if cuts.iter().any(|earlier| !nested_either_way(&members, &earlier.members)) {
            return Err(ShapeError::BendCrosses { bend: index });
        }
        // The flap of a bend lies on the left of its line, flat on the packet.
        let turn = Turn { line, left: true, rises: bend.direction == Direction::Valley, angle: bend.angle.radians() };
        cuts.push(BendCut { turn, members });
        facets = parts.into_iter().map(|part| part.facet).collect();
    }
    Ok(CutPacket { facets, bends: cuts, wholes })
}

/// True if the set `inner` lies inside `outer` or shares nothing with it.
fn nested_or_apart(inner: &[bool], outer: &[bool]) -> bool {
    let pairs = || inner.iter().zip(outer).filter(|(i, _)| **i);
    pairs().all(|(_, o)| *o) || pairs().all(|(_, o)| !*o)
}

/// True if one set lies inside the other or they share nothing. Joints
/// whose sets relate like this can be applied one after the other, inner
/// first; any other overlap would tear the paper along a joint.
fn nested_either_way(a: &[bool], b: &[bool]) -> bool {
    nested_or_apart(a, b) || nested_or_apart(b, a)
}

/// A place where the flap of a joint hangs on paper that does not turn with
/// it: two facets that meet on the sheet along the joint's line.
#[derive(Debug, Clone, Copy)]
struct Root {
    /// The facet of the flap.
    flap: usize,
    /// The facet of the staying paper.
    rest: usize,
    /// Where the two facets meet, as positions along the joint's line.
    from: f64,
    to: f64,
}

fn roots(facets: &[Facet], outlines: &[ConvexPolygon], members: &[bool], line: &Line2) -> Vec<Root> {
    let touching = |member: bool| {
        let on_line = move |i: &usize| members[*i] == member && edge_on(&outlines[*i], line).is_some();
        (0..facets.len()).filter(on_line).collect::<Vec<_>>()
    };
    let (flaps, rests) = (touching(true), touching(false));
    let mut roots = Vec::new();
    for &flap in &flaps {
        for &rest in &rests {
            let placement = &facets[flap].placement;
            let shared = shared_edge(&facets[flap].outline, &facets[rest].outline)
                .map(|(a, b)| (placement.apply(a), placement.apply(b)))
                .filter(|&(a, b)| line.side(a) == Side::On && line.side(b) == Side::On);
            if let Some((a, b)) = shared {
                let (at_a, at_b) = (line.param(a), line.param(b));
                roots.push(Root { flap, rest, from: at_a.min(at_b), to: at_a.max(at_b) });
            }
        }
    }
    roots
}

/// The part of `line` that an edge of the polygon lies on, as a range of
/// positions along the line.
fn edge_on(outline: &ConvexPolygon, line: &Line2) -> Option<(f64, f64)> {
    let (a, b) = outline.edges().find(|&(a, b)| line.side(a) == Side::On && line.side(b) == Side::On)?;
    let (at_a, at_b) = (line.param(a), line.param(b));
    Some((at_a.min(at_b), at_a.max(at_b)))
}

/// The height of a joint's axis above the middle plane of the flat packet.
///
/// The axis lies on the face of the staying paper that the flap turns away
/// from or closes over: on its upper face for a flap that rises, on its
/// lower face for one that drops. Where the flap hangs on several facets at
/// different heights, the axis takes the outermost one, so the flap never
/// starts inside the paper it hangs on.
fn axis_height(rises: bool, roots: &[Root], levels: &[Level], thickness: f64) -> f64 {
    let rests = roots.iter().map(|root| levels[root.rest]);
    if rises {
        rests.map(|level| level.top(thickness)).reduce(f64::max).unwrap_or(0.0)
    } else {
        rests.map(|level| level.bottom(thickness)).reduce(f64::min).unwrap_or(0.0)
    }
}

/// The facet that keeps its place in the packet frame, whatever the shape
/// opens: of the facets that the fewest folds and bends moved, the lowest
/// in the packet as folded. A position in `cut`; `wholes` gives the facet
/// of the packet each part of `cut` belongs to. `None` only for no paper.
///
/// Each opened fold turns its flap and leaves the rest in place. Paper that
/// no fold and no bend moved therefore always stays where it lies in the
/// packet, as in every preset. But the flaps can cover the whole sheet, as
/// when the crease of each of two folds lies in the flap of the other; then
/// no paper stays by itself, and some paper must be chosen to stay. The
/// choice looks at the folds and bends of the program, not at the hinges
/// that the shape lists or at their angles: a hinge at 180° turns nothing,
/// and the fold screen takes it out of the list, so a choice that depended
/// on the list would jump there. With the choice fixed, the plane moves
/// with its angles as its paper does, through 0° and through 180°.
fn anchor(cut: &[Facet], bends: &[BendCut], wholes: &[usize]) -> Option<usize> {
    let moves = |part: usize| cut[part].moved_by.len() + bends.iter().filter(|bend| bend.members[part]).count();
    (0..cut.len()).min_by_key(|&part| (moves(part), wholes[part], part))
}

/// A motion of the flat packet as a motion of the packet frame. Paper that
/// a mirror turns over lies upside down: the height changes its sign.
fn lifted(motion: &Isometry2) -> DAffine3 {
    let up = if motion.is_mirrored() { -DVec3::Z } else { DVec3::Z };
    let (x, y) = (motion.apply_dir(DVec2::X).extend(0.0), motion.apply_dir(DVec2::Y).extend(0.0));
    DAffine3::from_mat3_translation(glam::DMat3::from_cols(x, y, up), motion.apply(DVec2::ZERO).extend(0.0))
}

/// The rigid motion of a joint: a turn about its line at `height`.
fn motion(turn: &Turn, height: f64) -> DAffine3 {
    // Turning about the line's direction moves points on its left toward +z.
    let sign = if turn.left == turn.rises { 1.0 } else { -1.0 };
    let axis = turn.line.dir().extend(0.0) * sign;
    let pivot = turn.line.point().extend(height);
    DAffine3::from_translation(pivot)
        * DAffine3::from_quat(DQuat::from_axis_angle(axis, turn.angle))
        * DAffine3::from_translation(-pivot)
}

/// The motion from the packet frame to the plane frame: `+x` to the nose,
/// `+y` up, `+z` to the right wing.
fn plane_frame(packet: &Packet, orientation: &Orientation) -> Result<DAffine3, ShapeError> {
    let axis = constructed_line(packet, &orientation.axis).map_err(ShapeError::Orientation)?;
    let (along, left) = (axis.dir().extend(0.0), axis.left_normal().extend(0.0));
    let (nose, up) = match orientation.up {
        Up::TowardViewer => (along, DVec3::Z),
        Up::AwayFromViewer => (along, -DVec3::Z),
        Up::LeftOfAxis => (along, left),
        Up::RightOfAxis => (along, -left),
        Up::Turned { pitch, roll } => {
            if !(pitch.radians().is_finite() && roll.radians().is_finite()) {
                return Err(ShapeError::Orientation(FoldError::LineUndefined));
            }
            // The nose lifts toward the viewer, and what was up tips back.
            let nose = along * pitch.cos() + DVec3::Z * pitch.sin();
            let pitched = DVec3::Z * pitch.cos() - along * pitch.sin();
            (nose, pitched * roll.cos() + left * roll.sin())
        }
    };
    let right = nose.cross(up);
    // The rows of the rotation are the plane axes in packet coordinates.
    let rotation = glam::DMat3::from_cols(nose, up, right).transpose();
    let origin = axis.point().extend(0.0);
    Ok(DAffine3::from_mat3_translation(rotation, -(rotation * origin)))
}
