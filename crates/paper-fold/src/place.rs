//! Where on the paper an answer of the engine points: the one way in which
//! refusals, moved lines and previews say "here".

use paper_geom::{DVec2, Isometry2};

use crate::Packet;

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
    /// The place in packet coordinates. `packet` is the packet that the
    /// question was asked about. `None` if the packet has no such facet,
    /// which means it is another packet.
    pub fn on_packet(&self, packet: &Packet) -> Option<Mark> {
        packet.facets().get(self.facet).map(|facet| self.on_sheet.placed(&facet.placement))
    }
}
