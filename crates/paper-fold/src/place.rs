//! Where on the paper an answer of the engine points: the one way in which
//! refusals, moved lines and previews say "here".

use paper_geom::{DVec2, Isometry2, LENGTH_EPS};

use crate::{Facet, Packet};

/// A point or a stretch of a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Point(DVec2),
    Segment(DVec2, DVec2),
}

impl Mark {
    /// The mark moved by `placement`.
    pub fn placed(&self, placement: &Isometry2) -> Mark {
        match *self {
            Mark::Point(point) => Mark::Point(placement.apply(point)),
            Mark::Segment(from, to) => Mark::Segment(placement.apply(from), placement.apply(to)),
        }
    }

    /// The middle of the mark.
    pub fn middle(&self) -> DVec2 {
        match *self {
            Mark::Point(point) => point,
            Mark::Segment(from, to) => (from + to) / 2.0,
        }
    }
}

/// A place on one facet of a packet.
///
/// The fold screen draws it twice from the same value: on the unfolded
/// sheet with [`Location::on_sheet`], and on the packet as it lies with
/// [`Location::on_packet`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location {
    /// Position of the facet in [`Packet::facets`] of the packet that the
    /// question was asked about: for a refused step, the packet before the
    /// step.
    pub facet: usize,
    /// The place in paper coordinates.
    pub on_sheet: Mark,
}

impl Location {
    /// A place on the paper as a place on the packet. It is named on the
    /// first facet that holds its middle. A middle that rounding puts a
    /// hair outside the paper goes to the nearest facet, never to an
    /// arbitrary one.
    pub(crate) fn of(packet: &Packet, on_sheet: Mark) -> Location {
        let middle = on_sheet.middle();
        // How far the middle lies outside a facet; zero where the facet
        // holds it, as `ConvexPolygon::contains` decides.
        let outside = |facet: &Facet| {
            let beyond = |(a, b): (DVec2, DVec2)| (b - a).perp_dot(a - middle) / (b - a).length();
            (facet.outline.edges().map(beyond).fold(f64::NEG_INFINITY, f64::max) - LENGTH_EPS).max(0.0)
        };
        // The first of equally near facets; a packet has at least one.
        let nearest = packet.facets().iter().map(outside).enumerate().min_by(|(_, a), (_, b)| a.total_cmp(b));
        Location { facet: nearest.map_or(0, |(facet, _)| facet), on_sheet }
    }

    /// The place in packet coordinates. `packet` is the packet that the
    /// question was asked about. `None` if the packet has no such facet,
    /// which means it is another packet.
    pub fn on_packet(&self, packet: &Packet) -> Option<Mark> {
        packet.facets().get(self.facet).map(|facet| self.on_sheet.placed(&facet.placement))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Preset, fold};

    #[test]
    fn a_place_a_hair_off_the_paper_is_named_on_the_nearest_facet() {
        let packet = fold(&Preset::ClassicDart.program()).unwrap();
        let holder = |point: DVec2| packet.facets().iter().position(|facet| facet.outline.contains(point));
        // Inside the paper: the facet that holds the place.
        let inside = DVec2::new(0.2, 0.01);
        assert_eq!(Some(Location::of(&packet, Mark::Point(inside)).facet), holder(inside));
        // A micrometre right of the sheet: the facet at that edge.
        let outside = Mark::Point(inside + DVec2::new(0.01 + 1e-6, 0.0));
        assert_eq!(Some(Location::of(&packet, outside).facet), holder(DVec2::new(0.21, 0.01)));
        assert_ne!(holder(DVec2::new(0.21, 0.01)), Some(0));
    }
}
