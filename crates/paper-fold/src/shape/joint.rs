//! Joints: each opened fold and each bend turns a set of facets about a
//! line of the flat packet (D9). Here the joints of a shape are put in
//! order, inner first; two joints that each turn only a part of the
//! other's flap are refused, and so is one wrapped in a pressed crease.
//! Facets with the same joints make one rigid body.

use std::collections::BTreeMap;

use glam::DAffine3;
use paper_geom::{ConvexPolygon, DVec2, DVec3};

use super::bend::BendCut;
use super::error::ShapeError;
use super::pressed::{crease_in_packet, folded_by, pressed_creases, wrapped_by};
use super::turn::{Turn, hinge_turn, nested_either_way};
use super::unfold::Opened;
use crate::{Facet, Location, Packet};

/// Something that turns a set of facets about a line of the flat packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum JointId {
    Hinge { step: usize },
    Bend { index: usize },
}

impl JointId {
    pub(super) fn collides(self, at: Location) -> ShapeError {
        match self {
            JointId::Hinge { step } => ShapeError::Collides { step, at },
            JointId::Bend { index } => ShapeError::BendCollides { bend: index, at },
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Joint {
    pub(super) id: JointId,
    /// One flag per facet.
    pub(super) members: Vec<bool>,
    pub(super) turn: Turn,
}

/// The joints of a shape on the lay: the opened folds that are not flat,
/// then the bends, inner joints first. Refuses two joints that each turn
/// only a part of the other's flap: neither can turn it rigidly.
pub(super) fn joints(facets: &[Facet], opened: &[Opened], bends: Vec<BendCut>) -> Result<Vec<Joint>, ShapeError> {
    let hinges = opened
        .iter()
        .filter(|hinge| !hinge.is_flat())
        .map(|hinge| Ok((hinge.step, hinge_turn(facets, hinge.step, hinge.turn_angle())?)))
        .collect::<Result<Vec<(usize, Turn)>, ShapeError>>()?;
    let mut joints: Vec<Joint> = Vec::with_capacity(hinges.len() + bends.len());
    for (step, turn) in hinges {
        let members: Vec<bool> = facets.iter().map(|facet| facet.moved_by.contains(&step)).collect();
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
    Ok(joints)
}

/// The rigid bodies of a shape: facets with the same joints move as one.
/// Bodies are numbered in the order their first facet comes.
pub(super) struct Bodies {
    /// The body of each facet.
    of_facet: Vec<usize>,
    /// The positions in the list of joints that turn each body, inner first.
    joints: Vec<Vec<usize>>,
    /// The pose of each body in the packet frame: its joints applied from
    /// the inner one outward.
    poses: Vec<DAffine3>,
}

impl Bodies {
    /// `motions` holds the motion of each joint.
    pub(super) fn new(joints: &[Joint], motions: &[DAffine3], facet_count: usize) -> Bodies {
        let mut numbers: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
        let of_facet: Vec<usize> = (0..facet_count)
            .map(|facet| {
                let key: Vec<usize> = (0..joints.len()).filter(|&j| joints[j].members[facet]).collect();
                let next = numbers.len();
                *numbers.entry(key).or_insert(next)
            })
            .collect();
        let mut keys = vec![Vec::new(); numbers.len()];
        for (key, body) in numbers {
            keys[body] = key;
        }
        let poses = keys.iter().map(|key| key.iter().fold(DAffine3::IDENTITY, |pose, &j| motions[j] * pose)).collect();
        Bodies { of_facet, joints: keys, poses }
    }

    pub(super) fn count(&self) -> usize {
        self.poses.len()
    }

    pub(super) fn of(&self, facet: usize) -> usize {
        self.of_facet[facet]
    }

    /// The positions of the joints that turn `body`.
    pub(super) fn joints(&self, body: usize) -> &[usize] {
        &self.joints[body]
    }

    pub(super) fn pose(&self, facet: usize) -> DAffine3 {
        self.poses[self.of_facet[facet]]
    }

    /// A point of the flat packet on `facet`, at a height, placed in the
    /// packet frame.
    pub(super) fn place(&self, facet: usize, at: DVec2, height: f64) -> DVec3 {
        self.poses[self.of_facet[facet]].transform_point3(at.extend(height))
    }
}

/// Refuses a joint whose facets are wrapped inside a pressed crease that
/// the joint does not turn: a fold is locked by the fold around it, a bend
/// would collide with it.
pub(super) fn refuse_wrapped(
    packet: &Packet,
    facets: &[Facet],
    outlines: &[ConvexPolygon],
    joints: &[Joint],
) -> Result<(), ShapeError> {
    if joints.is_empty() {
        return Ok(());
    }
    let pressed = pressed_creases(facets, outlines);
    let wrapped = joints.iter().find_map(|joint| Some((joint, wrapped_by(&pressed, &joint.members)?)));
    match wrapped {
        Some((joint, outer)) => Err(match joint.id {
            JointId::Hinge { step } => ShapeError::Locked { step, by: folded_by(facets, outer) },
            JointId::Bend { index } => {
                ShapeError::BendCollides { bend: index, at: crease_in_packet(packet, facets, outer) }
            }
        }),
        None => Ok(()),
    }
}
