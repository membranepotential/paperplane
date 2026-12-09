//! Shaping: opening the flat packet into a 3D plane (decision D9).
//!
//! Every facet gets a rigid pose in space. The flat packet lies in the plane
//! `z = 0` of a "packet frame" with the layers stacking toward `+z`. Each
//! opened fold and each bend is a joint: a set of facets that turns about a
//! line of the packet. Joints nest (a later fold inside an earlier flap), so
//! applying them from the innermost outward, all about their axes in the flat
//! packet, gives every facet its pose. Facets that share their set of joints
//! move as one rigid body and stack on each other.
//!
//! Layer heights are exact within a rigid body: a facet that partly overlaps
//! facets below it is split into pieces of one height each. Two
//! simplifications remain, both below the thickness of the stack: every
//! hinge axis lies in the bottom plane of the packet, and each rigid body
//! counts its layers from that plane, ignoring the layers of other bodies.

use std::collections::BTreeMap;

use glam::{DAffine3, DQuat};
use paper_geom::{Angle, ConvexPolygon, DVec3, Line2};

use crate::packet::StepRecord;
use crate::split::{choose, cut, flap_groups, lies_on, require_paper_on_both_sides, settle, shared_edge};
use crate::{
    Direction, Facet, FoldError, Orientation, Packet, Panel, PanelError, PlaneGeometry, Shape, Up, resolve_line,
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
    #[error("the fold of step {step} is locked by a later fold")]
    Locked { step: usize },
    #[error("opening the fold of step {step} makes the paper collide with itself")]
    Collides { step: usize },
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

#[derive(Debug, Clone)]
struct Joint {
    id: JointId,
    /// One flag per facet.
    members: Vec<bool>,
    motion: DAffine3,
}

/// Opens the flat packet into a 3D plane.
pub fn shape(packet: &Packet, shape: &Shape) -> Result<PlaneGeometry, ShapeError> {
    let opened = opened_hinges(packet, shape)?;
    let (facets, bend_cuts) = cut_bends(packet, shape)?;
    let flat = packet.with_facets(facets);
    let facets = flat.facets();
    let outlines: Vec<ConvexPolygon> = facets.iter().map(Facet::packet_outline).collect();

    let mut joints = Vec::new();
    for &(step, line, angle) in &opened {
        let members: Vec<bool> = facets.iter().map(|f| f.moved_by.contains(&step)).collect();
        check_lock(packet, facets, step, &members)?;
        let lift = hinge_lift(facets, &members, &line).ok_or(ShapeError::Locked { step })?;
        check_collision(&outlines, &members, lift, step)?;
        // 180° is pressed flat as folded, so the flap turns back by the rest.
        let opening = Angle::HALF_TURN.radians() - angle.radians();
        joints.push(Joint { id: JointId::Hinge { step }, members, motion: turn(&line, lift, opening) });
    }
    for (index, (bend, BendCut { line, members })) in shape.bends.iter().zip(bend_cuts).enumerate() {
        if joints.iter().any(|hinge| !nested_either_way(&members, &hinge.members)) {
            return Err(ShapeError::BendCrosses { bend: index });
        }
        // The flap of a bend lies on the left of its line, flat on the packet.
        let lift = Lift { side: 1.0, up: bend.direction == Direction::Valley };
        joints.push(Joint { id: JointId::Bend { index }, members, motion: turn(&line, lift, bend.angle.radians()) });
    }
    // Inner joints first: a nested flap has fewer facets than the one that
    // holds it. Among equal sets, the later joint is the inner one.
    let size = |joint: &Joint| joint.members.iter().filter(|&&m| m).count();
    joints.sort_by(|a, b| size(a).cmp(&size(b)).then(b.id.cmp(&a.id)));

    let frame = plane_frame(packet, &shape.orientation)?;
    let thickness = packet.paper().thickness.metres();
    // Facets with the same joints form one rigid body.
    let mut bodies: BTreeMap<Vec<usize>, Vec<usize>> = BTreeMap::new();
    for i in 0..facets.len() {
        let key = (0..joints.len()).filter(|&j| joints[j].members[i]).collect();
        bodies.entry(key).or_default().push(i);
    }
    let mut panels = Vec::new();
    for (joint_set, members) in bodies {
        let motion = joint_set.iter().fold(DAffine3::IDENTITY, |pose, &j| joints[j].motion * pose);
        let body_outlines: Vec<ConvexPolygon> = members.iter().map(|&i| outlines[i].clone()).collect();
        for (k, pieces) in stacked_pieces(&body_outlines).into_iter().enumerate() {
            let to_paper = facets[members[k]].placement.inverse();
            for (piece, rank) in pieces {
                let height = (f64::from(rank) + 0.5) * thickness;
                let outline = piece
                    .vertices()
                    .iter()
                    .map(|v| frame.transform_point3(motion.transform_point3(v.extend(height))))
                    .collect();
                let paper_points = piece.vertices().iter().map(|&v| to_paper.apply(v)).collect();
                panels.push(Panel::new(outline, paper_points, rank)?);
            }
        }
    }
    Ok(PlaneGeometry::new(*packet.paper(), panels))
}

/// The hinges that open, with their fold line and angle. A hinge at 180°
/// stays as folded and is left out.
fn opened_hinges(packet: &Packet, shape: &Shape) -> Result<Vec<(usize, Line2, Angle)>, ShapeError> {
    let mut opened: Vec<(usize, Line2, Angle)> = Vec::new();
    for hinge in &shape.hinges {
        let step = hinge.step;
        let Some(StepRecord::Fold { line }) = packet.steps().get(step) else {
            return Err(ShapeError::NotAFold { step });
        };
        if shape.hinges.iter().filter(|h| h.step == step).count() > 1 {
            return Err(ShapeError::DuplicateHinge { step });
        }
        if !(0.0..=180.0).contains(&hinge.angle.degrees()) {
            return Err(ShapeError::HingeAngleOutOfRange { step });
        }
        if hinge.angle.degrees() < 180.0 {
            opened.push((step, *line, hinge.angle));
        }
    }
    Ok(opened)
}

/// A bend line on the flat packet and the facets that turn about it.
#[derive(Debug, Clone)]
struct BendCut {
    line: Line2,
    /// One flag per facet.
    members: Vec<bool>,
}

/// Cuts the flat packet along every bend line. Returns the cut facets and
/// what each bend turns.
fn cut_bends(packet: &Packet, shape: &Shape) -> Result<(Vec<Facet>, Vec<BendCut>), ShapeError> {
    let mut facets = packet.facets().to_vec();
    // Rebuilt whenever a later bend cuts the facets again.
    let mut cuts: Vec<BendCut> = Vec::new();
    for (index, bend) in shape.bends.iter().enumerate() {
        let error = |error| ShapeError::Bend { bend: index, error };
        if !(0.0..=180.0).contains(&bend.angle.degrees()) {
            return Err(ShapeError::BendAngleOutOfRange { bend: index });
        }
        let line = resolve_line(&packet.with_facets(facets.clone()), &bend.line).map_err(error)?;
        let pieces = cut(&facets, &line);
        require_paper_on_both_sides(&pieces).map_err(error)?;
        let moving = choose(&flap_groups(&pieces, &line), &bend.flaps).map_err(error)?;
        let parts = settle(&facets, pieces, &moving);
        for earlier in &mut cuts {
            earlier.members = parts.iter().map(|part| earlier.members[part.origin]).collect();
        }
        let members: Vec<bool> = parts.iter().map(|part| part.moving).collect();
        if cuts.iter().any(|earlier| !nested_either_way(&members, &earlier.members)) {
            return Err(ShapeError::BendCrosses { bend: index });
        }
        cuts.push(BendCut { line, members });
        facets = parts.into_iter().map(|part| part.facet).collect();
    }
    Ok((facets, cuts))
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

/// A fold can open only if every later fold moved facets that lie entirely
/// inside its flap or entirely outside it (decision D9). Otherwise a later
/// fold went through the flap and the paper below it and locked them together.
fn check_lock(packet: &Packet, facets: &[Facet], step: usize, flap: &[bool]) -> Result<(), ShapeError> {
    for later in step + 1..packet.step_count() {
        let moved: Vec<bool> = facets.iter().map(|f| f.moved_by.contains(&later)).collect();
        if !nested_or_apart(&moved, flap) {
            return Err(ShapeError::Locked { step });
        }
    }
    Ok(())
}

/// Which way a flap turns away from the paper it is folded against.
#[derive(Debug, Clone, Copy)]
struct Lift {
    /// +1 if the flap lies on the left of the axis, -1 on the right.
    side: f64,
    /// True if the flap leaves toward the viewer, `+z` in the packet frame.
    up: bool,
}

/// Finds a facet of the flap and a facet outside it that meet along the
/// fold line. The flap lies on their side of the line and above or below the
/// other facet. `None` if the flap no longer lies folded against the rest,
/// because later folds laid it flat again.
fn hinge_lift(facets: &[Facet], flap: &[bool], line: &Line2) -> Option<Lift> {
    (0..facets.len()).filter(|&f| flap[f]).find_map(|f| {
        (0..facets.len()).filter(|&b| !flap[b]).find_map(|b| {
            let edge = shared_edge(&facets[f].outline, &facets[b].outline)?;
            if !lies_on(&facets[f], edge, line) {
                return None;
            }
            let side_of = |i: usize| line.signed_distance(facets[i].packet_outline().centroid()).signum();
            let side = side_of(f);
            (side == side_of(b)).then_some(Lift { side, up: f > b })
        })
    })
}

/// Opening a flap must not push it through paper that stays: for a flap that
/// lifts, nothing that stays may lie on top of it, and the reverse.
fn check_collision(outlines: &[ConvexPolygon], flap: &[bool], lift: Lift, step: usize) -> Result<(), ShapeError> {
    for f in (0..outlines.len()).filter(|&f| flap[f]) {
        let blocked =
            (0..outlines.len()).filter(|&s| !flap[s] && (s > f) == lift.up).any(|s| outlines[s].overlaps(&outlines[f]));
        if blocked {
            return Err(ShapeError::Collides { step });
        }
    }
    Ok(())
}

/// The rigid motion that turns a flap about `line` by `angle` radians, away
/// from the paper it lies against.
fn turn(line: &Line2, lift: Lift, angle: f64) -> DAffine3 {
    // Turning about the line's direction moves points on its left toward +z.
    let sign = lift.side * if lift.up { 1.0 } else { -1.0 };
    let axis = line.dir().extend(0.0) * sign;
    let pivot = line.point().extend(0.0);
    DAffine3::from_translation(pivot)
        * DAffine3::from_quat(DQuat::from_axis_angle(axis, angle))
        * DAffine3::from_translation(-pivot)
}

/// The motion from the packet frame to the plane frame: `+x` to the nose,
/// `+y` up, `+z` to the right wing.
fn plane_frame(packet: &Packet, orientation: &Orientation) -> Result<DAffine3, ShapeError> {
    let axis = resolve_line(packet, &orientation.axis).map_err(ShapeError::Orientation)?;
    let nose = axis.dir().extend(0.0);
    let up = match orientation.up {
        Up::TowardViewer => DVec3::Z,
        Up::AwayFromViewer => -DVec3::Z,
        Up::LeftOfAxis => axis.left_normal().extend(0.0),
        Up::RightOfAxis => -axis.left_normal().extend(0.0),
    };
    let right = nose.cross(up);
    // The rows of the rotation are the plane axes in packet coordinates.
    let rotation = glam::DMat3::from_cols(nose, up, right).transpose();
    let origin = axis.point().extend(0.0);
    Ok(DAffine3::from_mat3_translation(rotation, -(rotation * origin)))
}

/// Splits each facet of a rigid body into pieces of one height, with the
/// number of facets of the body that lie below each piece.
///
/// `outlines` are in packet coordinates, bottom to top. A facet that partly
/// overlaps one below it is cut along that facet's edges.
fn stacked_pieces(outlines: &[ConvexPolygon]) -> Vec<Vec<(ConvexPolygon, u32)>> {
    outlines
        .iter()
        .enumerate()
        .map(|(i, outline)| {
            let below: Vec<&ConvexPolygon> = outlines[..i].iter().filter(|b| b.overlaps(outline)).collect();
            let pieces = below.iter().fold(vec![outline.clone()], |pieces, b| {
                pieces.into_iter().flat_map(|piece| carve(piece, b)).collect()
            });
            pieces
                .into_iter()
                .map(|piece| {
                    let rank = below.iter().filter(|b| b.overlaps(&piece)).count();
                    (piece, u32::try_from(rank).unwrap_or(u32::MAX))
                })
                .collect()
        })
        .collect()
}

/// Cuts `piece` into the part inside `other` and the parts outside it.
fn carve(piece: ConvexPolygon, other: &ConvexPolygon) -> Vec<ConvexPolygon> {
    if !piece.overlaps(other) {
        return vec![piece];
    }
    let mut parts = Vec::new();
    let mut rest = piece;
    for (a, b) in other.edges() {
        let Some(edge) = Line2::through(a, b) else { continue };
        let split = rest.split(&edge);
        parts.extend(split.right);
        match split.left {
            Some(left) => rest = left,
            None => return parts,
        }
    }
    parts.push(rest);
    parts
}
