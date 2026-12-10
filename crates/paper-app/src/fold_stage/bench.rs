//! Where the flat packet lies in the world.
//!
//! The middle of the box around the packet lies on the work spot, as the
//! shell expects of the paper on the mat. The sheet's `+y` points down the
//! hall (`+X`), its `+x` to the right (`+Z`). A fold makes the packet
//! smaller on one side, so its middle moves; while the paper turns, the
//! bench moves with it ([`Bench::centred_on`]) and nothing jumps.
//!
//! A packet that is **turned over** is seen from below: it lies turned
//! about the long axis of the bench, as a page is turned, so the sheet's
//! `+x` points to the left (`-Z`) and its underside is up.

use std::f64::consts::PI;

use paper_fold::{LineSpec, Orientation, Packet, PlaneGeometry, Up, ViewFrom};
use paper_geom::{Angle, DQuat, DVec2, DVec3};
use paper_render::{DrawnPile, Exaggeration, Pose};

use crate::screen::Ray;
use crate::view::Bounds;

/// The gap between the work surface and the lowest layer, and between the
/// top layer and the lines drawn on it, in metres.
const CLEARANCE: f64 = 0.000_3;

/// The smallest sphere the camera frames, in metres: a packet folded very
/// small still shows with some of the bench around it.
const SMALLEST_SUBJECT: f64 = 0.06;

/// The corners of the box around a packet, in packet coordinates.
pub fn extent(packet: &Packet) -> (DVec2, DVec2) {
    let corners = packet.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
    let (min, max) = corners
        .fold((DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)), |(min, max), p| (min.min(p), max.max(p)));
    if min.x <= max.x { (min, max) } else { (DVec2::ZERO, DVec2::ZERO) }
}

/// The middle of the box around a packet, in packet coordinates.
pub fn middle(packet: &Packet) -> DVec2 {
    let (min, max) = extent(packet);
    (min + max) / 2.0
}

/// Where the drawn pile of a packet begins and ends, in metres above the
/// origin of its pose. The renderer says so for a flat geometry
/// ([`DrawnPile::of`]); a packet without one is a single sheet around the
/// height of the origin, which keeps its lower face when drawn thicker.
fn drawn_pile(packet: &Packet, flat: Option<&PlaneGeometry>, exaggeration: Exaggeration) -> DrawnPile {
    flat.and_then(|flat| DrawnPile::of(flat, exaggeration)).unwrap_or_else(|| {
        let sheet = packet.paper().thickness.metres();
        DrawnPile { bottom: -sheet / 2.0, top: -sheet / 2.0 + sheet * exaggeration.factor() }
    })
}

/// The mapping between packet coordinates and the world, for one packet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bench {
    /// Where `middle` lies: the origin of the pose of the packet.
    origin: DVec3,
    /// The point of the packet that lies on the spot, in packet coordinates.
    middle: DVec2,
    /// Where the drawn pile begins and ends above `origin`.
    pile: DrawnPile,
    /// The side of the packet that is up.
    side: ViewFrom,
}

impl Bench {
    /// A packet lying on `spot`, drawn with `exaggeration`. `flat` is its
    /// flat geometry, if it has one. The bottom of the drawn pile lies just
    /// above the work surface, and the lines and marks just above its top.
    pub fn new(spot: DVec3, packet: &Packet, flat: Option<&PlaneGeometry>, exaggeration: Exaggeration) -> Bench {
        let pile = drawn_pile(packet, flat, exaggeration);
        Bench {
            origin: spot + DVec3::Y * (CLEARANCE - pile.bottom),
            middle: middle(packet),
            pile,
            side: ViewFrom::Above,
        }
    }

    /// How far above `origin` the lines and marks on the paper lie.
    fn marks(self) -> f64 {
        self.pile.top + CLEARANCE
    }

    /// The bench with this side of the packet up.
    pub fn seen_from(self, side: ViewFrom) -> Bench {
        Bench { side, ..self }
    }

    /// `+1` if the sheet's `+x` points to the right, `-1` if the packet is
    /// turned over.
    fn handedness(self) -> f64 {
        match self.side {
            ViewFrom::Above => 1.0,
            ViewFrom::Below => -1.0,
        }
    }

    /// The bench with this point of the packet on the spot.
    pub fn centred_on(self, middle: DVec2) -> Bench {
        Bench { middle, ..self }
    }

    /// Where a point of the packet shows, on top of the paper.
    pub fn to_world(self, point: DVec2) -> DVec3 {
        let at = point - self.middle;
        self.origin + DVec3::new(at.y, self.marks(), at.x * self.handedness())
    }

    /// The point of the packet under a point of the world.
    pub fn to_packet(self, point: DVec3) -> DVec2 {
        let at = point - self.origin;
        DVec2::new(at.z * self.handedness(), at.x) + self.middle
    }

    /// How high a point of the world lies above the surface of the bench.
    pub fn height_of(self, point: DVec3) -> f64 {
        point.y - self.origin.y
    }

    /// The point of the packet that a line of sight meets.
    pub fn pick(&self, ray: &Ray) -> Option<DVec2> {
        ray.hit_plane(self.origin + DVec3::Y * self.marks(), DVec3::Y).map(|hit| self.to_packet(hit))
    }

    /// The orientation that shapes a packet into this frame: the plane
    /// frame's origin on the point that lies on the spot, `+x` along the
    /// sheet's `+y`, the front of the sheet up. It is the orientation of
    /// `Plane::flat_after`, unless the bench is centred elsewhere.
    pub fn orientation(&self) -> Orientation {
        Orientation {
            axis: LineSpec::Free { point: self.middle, direction: Angle::from_degrees(90.0) },
            up: Up::TowardViewer,
        }
    }

    /// The pose of a geometry shaped with [`Bench::orientation`], lifted by
    /// `lift` metres.
    pub fn pose_lifted_by(&self, lift: f64) -> Pose {
        let turn = match self.side {
            ViewFrom::Above => 0.0,
            ViewFrom::Below => PI,
        };
        self.turned_by(turn, lift)
    }

    /// The pose of the flat packet turned by `angle` about the long axis
    /// of the bench, through the middle of the pile.
    fn turned_by(&self, angle: f64, lift: f64) -> Pose {
        let rotation = DQuat::from_rotation_x(angle);
        let centre = DVec3::Y * (self.pile.bottom + self.pile.top) / 2.0;
        Pose { rotation, translation: self.origin + centre - rotation * centre + DVec3::Y * lift }
    }

    /// The pose of the flat packet while it is turned over onto the side
    /// of this bench: `share` runs from 0, where it still lies on its other
    /// side, to 1. `half_width` is half the width of the packet, which it
    /// is lifted by on the way so that no edge goes through the bench.
    pub fn pose_turning_over(&self, share: f64, half_width: f64) -> Pose {
        let angle = match self.side {
            ViewFrom::Above => PI * (1.0 - share),
            ViewFrom::Below => PI * share,
        };
        self.turned_by(angle, angle.sin().abs() * half_width)
    }

    /// The pose of `Plane::flat_after`'s geometry of the packet.
    pub fn pose(&self) -> Pose {
        self.pose_lifted_by(0.0)
    }

    /// The sphere the camera frames to show `packet`.
    pub fn bounds(&self, packet: &Packet) -> Bounds {
        let (min, max) = extent(packet);
        Bounds { centre: self.to_world((min + max) / 2.0), radius: ((max - min).length() / 2.0).max(SMALLEST_SUBJECT) }
    }
}

/// A sphere between two, for a camera that moves from one to the other.
pub fn between(from: Bounds, to: Bounds, share: f64) -> Bounds {
    Bounds { centre: from.centre.lerp(to.centre, share), radius: from.radius + (to.radius - from.radius) * share }
}

#[cfg(test)]
mod tests {
    use paper_fold::Preset;

    use super::*;
    use crate::plane::{Origin, Plane};
    use crate::screen::WORK_SPOT;

    /// The bench puts every corner of every panel where the plane's own
    /// flat geometry has it, so lines drawn on the packet lie on the paper:
    /// after every step of `preset`, seen from `side`.
    fn agrees_with_the_flat_geometry(preset: Preset, side: ViewFrom) {
        let plane = Plane::new(Origin::Preset(preset));
        for steps in 0..=plane.folded_steps() {
            let packet = plane.packet_after(steps);
            let flat = plane.flat_after(steps).expect("the packet lies flat");
            let bench = Bench::new(WORK_SPOT, packet, Some(flat), four_times()).seen_from(side);
            let pose = bench.pose();
            for panel in flat.panels() {
                for (corner, on_sheet) in panel.outline().iter().zip(panel.paper_points()) {
                    let facet = packet.facets().iter().find(|facet| {
                        facet.outline.contains(*on_sheet) && facet.outline.contains(panel_middle(panel.paper_points()))
                    });
                    let on_packet = facet.expect("every panel is a facet").placement.apply(*on_sheet);
                    let (shown, wanted) = (pose.transform_point(*corner), bench.to_world(on_packet));
                    let at = format!("{preset:?} from {side:?}, step {steps}");
                    assert!((shown.x - wanted.x).abs() < 1e-9 && (shown.z - wanted.z).abs() < 1e-9, "{at}");
                    assert!(shown.y <= wanted.y, "{at}: lines lie above the paper");
                    assert!((bench.to_packet(wanted) - on_packet).length() < 1e-12, "{at}");
                }
            }
        }
    }

    #[test]
    fn the_bench_agrees_with_the_flat_geometry_of_the_plane() {
        agrees_with_the_flat_geometry(Preset::ClassicDart, ViewFrom::Above);
    }

    /// The second review: only the side from above was tested. The Champ
    /// has 54 layers at its nose: a thick pile turned over.
    #[test]
    fn the_bench_agrees_with_a_thick_packet_turned_over() {
        agrees_with_the_flat_geometry(Preset::ClassicDart, ViewFrom::Below);
        agrees_with_the_flat_geometry(Preset::TheChamp, ViewFrom::Above);
        agrees_with_the_flat_geometry(Preset::TheChamp, ViewFrom::Below);
    }

    fn four_times() -> Exaggeration {
        Exaggeration::new(4.0).expect("a factor of four is allowed")
    }

    fn panel_middle(points: &[DVec2]) -> DVec2 {
        points.iter().sum::<DVec2>() / points.len() as f64
    }

    #[test]
    fn a_ray_from_above_finds_the_point_of_the_packet() {
        let plane = Plane::new(Origin::BlankSheet);
        let bench = Bench::new(WORK_SPOT, plane.packet(), None, four_times());
        let corner = DVec2::new(0.21, 0.297);
        let ray = Ray { origin: bench.to_world(corner) + DVec3::Y, direction: -DVec3::Y };
        assert!((bench.pick(&ray).expect("the ray points down") - corner).length() < 1e-12);
    }
}
