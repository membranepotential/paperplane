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

use glam::DAffine3;
use paper_geom::{ConvexPolygon, DVec2, DVec3};

use bend::{BendCut, CutPacket, cut_bends};
use collide::{Posed, refuse_collisions};
use frame::{anchor, anchored, plane_frame};
use joint::{Bodies, Root, axis_height, joints, motion, roots};
use pressed::refuse_wrapped;
use stack::{Level, levels_of_parts};
use unfold::{Lay, lay_flat, opened_hinges};

use crate::{Facet, FoldError, Location, Packet, Panel, PanelError, PlaneGeometry, Shape};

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
    let lay = lay_flat(packet, &opened, &cut, &bends)?;
    let bends: Vec<BendCut> = bends.iter().map(|bend| bend.carried(&cut, &lay)).collect();
    let joints = joints(&lay.facets, &opened, bends)?;

    let facets = &lay.facets;
    let thickness = packet.paper().thickness.metres();
    let outlines: Vec<ConvexPolygon> = facets.iter().map(Facet::packet_outline).collect();
    refuse_wrapped(packet, facets, &outlines, &joints)?;
    // The parts into which the bends cut a facet lie at one height.
    let wholes: Vec<usize> = lay.origins.iter().map(|&origin| wholes[origin]).collect();
    let levels = levels_of_parts(&outlines, &wholes);
    let roots: Vec<Vec<Root>> =
        joints.iter().map(|joint| roots(facets, &outlines, &joint.members, &joint.turn.line)).collect();
    let motions: Vec<DAffine3> = joints
        .iter()
        .zip(&roots)
        .map(|(joint, roots)| motion(&joint.turn, axis_height(joint.turn.rises, roots, &levels, thickness)))
        .collect();
    let bodies = Bodies::new(&joints, &motions, facets.len());
    let frame = anchored(frame, anchor, &cut, &lay, &joints, &bodies);
    let in_space = |facet: usize, at: DVec2, height: f64| frame.transform_point3(bodies.place(facet, at, height));
    let panels = panels(&cut, &lay, &levels, thickness, in_space)?;
    let posed = Posed { facets, outlines: &outlines, levels: &levels, joints: &joints, roots: &roots, bodies: &bodies };
    refuse_collisions(packet, &posed, thickness)?;
    Ok(PlaneGeometry::new(*packet.paper(), panels))
}

/// The panels of the plane, in the order of the facets of the packet as
/// folded, so that a panel is the same paper whichever folds are opened
/// flat. `in_space` places a point of the lay, at a height, in the plane
/// frame.
fn panels(
    cut: &[Facet],
    lay: &Lay,
    levels: &[Level],
    thickness: f64,
    in_space: impl Fn(usize, DVec2, f64) -> DVec3,
) -> Result<Vec<Panel>, ShapeError> {
    let mut panels = Vec::with_capacity(lay.facets.len());
    for (facet, &origin) in lay.origins.iter().enumerate() {
        // The corners in the order they have on the packet as folded, also
        // for a facet that was unfolded: a panel then is the same polygon,
        // corner for corner, whether its fold is opened flat or almost flat.
        let (folded, height) = (&cut[origin], levels[facet].height(thickness));
        let to_paper = folded.placement.inverse();
        let paper_points: Vec<DVec2> = folded.packet_outline().vertices().iter().map(|&v| to_paper.apply(v)).collect();
        let on_the_lay = paper_points.iter().map(|&point| lay.facets[facet].placement.apply(point));
        let corners = on_the_lay.map(|v| in_space(facet, v, height)).collect();
        panels.push((origin, Panel::new(corners, paper_points, levels[facet].below)?));
    }
    panels.sort_by_key(|&(origin, _)| origin);
    Ok(panels.into_iter().map(|(_, panel)| panel).collect())
}
