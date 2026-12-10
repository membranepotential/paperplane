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

mod bend;
mod collide;
mod frame;
mod joint;
mod pressed;
mod stack;
mod unfold;

use std::collections::BTreeMap;

use glam::DAffine3;
use paper_geom::{ConvexPolygon, DVec2};

use bend::{BendCut, CutPacket, cut_bends};
use collide::{EDGE_MARGIN_IN_THICKNESSES, Sheet, beside_crease, covered_point, find_collision, inset};
use frame::{anchor, lifted, plane_frame};
use joint::{Joint, JointId, Root, Turn, axis_height, hinge_turn, motion, nested_either_way, roots};
use pressed::{crease_in_packet, folded_by, pressed_creases, wrapped_by};
use stack::levels_of_parts;
use unfold::{Lay, opened_hinges};

use crate::overlap::Bounds;
use crate::{Facet, FoldError, Location, Mark, Packet, Panel, PanelError, PlaneGeometry, Shape};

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
