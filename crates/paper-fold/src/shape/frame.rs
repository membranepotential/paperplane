//! Where the shaped plane lies: the facet that keeps its place whatever the
//! shape opens, and the motion from the packet frame to the plane frame.

use glam::DAffine3;
use paper_geom::{DVec2, DVec3, Isometry2};

use super::bend::BendCut;
use super::error::ShapeError;
use super::joint::{Bodies, Joint};
use super::unfold::Lay;
use crate::construction::constructed_line;
use crate::{Facet, FoldError, Orientation, Packet, Up};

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
pub(super) fn anchor(cut: &[Facet], bends: &[BendCut], wholes: &[usize]) -> Option<usize> {
    let moves = |part: usize| cut[part].moved_by.len() + bends.iter().filter(|bend| bend.members[part]).count();
    (0..cut.len()).min_by_key(|&part| (moves(part), wholes[part], part))
}

/// A motion of the flat packet as a motion of the packet frame. Paper that
/// a mirror turns over lies upside down: the height changes its sign.
pub(super) fn lifted(motion: &Isometry2) -> DAffine3 {
    let up = if motion.is_mirrored() { -DVec3::Z } else { DVec3::Z };
    let (x, y) = (motion.apply_dir(DVec2::X).extend(0.0), motion.apply_dir(DVec2::Y).extend(0.0));
    DAffine3::from_mat3_translation(glam::DMat3::from_cols(x, y, up), motion.apply(DVec2::ZERO).extend(0.0))
}

/// The motion from the packet frame to the plane frame: `+x` to the nose,
/// `+y` up, `+z` to the right wing.
pub(super) fn plane_frame(packet: &Packet, orientation: &Orientation) -> Result<DAffine3, ShapeError> {
    let axis = constructed_line(packet.paper(), packet.facets(), &orientation.axis).map_err(ShapeError::Orientation)?;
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

/// `frame` moved so that the anchor goes back to where it lies in the
/// packet as folded, and all other paper with it. Paper that no joint
/// turned and no fold was unfolded from lies there already, exactly.
pub(super) fn anchored(
    frame: DAffine3,
    anchor: Option<usize>,
    cut: &[Facet],
    lay: &Lay,
    joints: &[Joint],
    bodies: &Bodies,
) -> DAffine3 {
    let lies_there = |facet: usize| {
        joints.iter().all(|joint| !joint.members[facet])
            && lay.facets[facet].placement == cut[lay.origins[facet]].placement
    };
    match anchor.and_then(|anchor| lay.origins.iter().position(|&origin| origin == anchor)) {
        Some(facet) if !lies_there(facet) => {
            let back = lay.facets[facet].placement.inverse().then(&cut[lay.origins[facet]].placement);
            frame * lifted(&back) * bodies.pose(facet).inverse()
        }
        _ => frame,
    }
}
