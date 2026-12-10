//! The flat-folded packet: its facets from the bottom up, what each step
//! left behind, and the questions a screen asks of it (D6: all of it is
//! derived from the program, nothing is stored twice).

use paper_geom::{ConvexPolygon, DVec2, Isometry2};

use crate::crease_pattern::{Assignment, CreasePattern};
use crate::pile::{ThickestPlace, thickest_place};
use crate::program::Motion;
use crate::{Paper, PaperError, PaperPoint, PaperSide};

/// A region of the sheet that is never bent.
#[derive(Debug, Clone, PartialEq)]
pub struct Facet {
    /// In paper coordinates.
    pub outline: ConvexPolygon,
    /// Maps paper coordinates to packet coordinates. Mirrored if the facet
    /// lies face down.
    pub placement: Isometry2,
    /// Positions in [`crate::FoldProgram::steps`] of the fold steps that moved this
    /// part of the paper, oldest first. Shaping needs it to know which facets
    /// open with a fold.
    pub moved_by: Vec<usize>,
}

impl Facet {
    /// The outline in packet coordinates.
    pub fn packet_outline(&self) -> ConvexPolygon {
        self.outline.transformed(&self.placement)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreaseKind {
    Mountain,
    Valley,
    /// Folded and unfolded again.
    Guide,
}

/// A crease as a segment on the unfolded sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crease {
    pub from: DVec2,
    pub to: DVec2,
    pub kind: CreaseKind,
}

/// What one step of the program left behind, besides the facets.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StepRecord {
    /// Guide lines on the sheet, in paper coordinates.
    Crease { guides: Vec<(DVec2, DVec2)> },
    /// A fold, tuck or reverse fold, with its crease on the sheet as it was
    /// made. Mirrored folds judge the symmetry of the packet by these
    /// creases and the kind of move (D19, D45). Shaping finds the crease
    /// again from the facets, so that later folds can carry it along.
    Fold { crease: Vec<CreasePiece>, motion: Motion },
}

/// A piece of the crease that a fold or bend makes, on the sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CreasePiece {
    pub from: DVec2,
    pub to: DVec2,
    /// True if the crease is a valley as seen on the front of the sheet.
    pub valley: bool,
}

impl CreasePiece {
    /// How far `point` lies from the piece.
    pub fn distance_to(&self, point: DVec2) -> f64 {
        let along = self.to - self.from;
        let at = ((point - self.from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        point.distance(self.from + along * at)
    }
}

/// The paper after some fold steps, pressed flat.
#[derive(Debug, Clone, PartialEq)]
pub struct Packet {
    paper: Paper,
    /// Bottom to top.
    facets: Vec<Facet>,
    /// One record per step applied, so its length is the position of the
    /// next step in the program.
    steps: Vec<StepRecord>,
}

impl Packet {
    /// The most facets a packet can have. A fold or bend that would make
    /// more is refused as [`crate::FoldError::TooManyFacets`].
    ///
    /// The limit keeps every query fast enough for a fold screen that asks
    /// for a preview whenever the dragged line changes. One fold step takes about 3 µs
    /// per facet, so 6 ms at the limit; the flat shape, whose cost grows
    /// faster, takes about 35 ms there. It is far above what paper holds:
    /// the preset planes have 8 to 64 facets, and random folds of a sheet of
    /// A4 come to a stop near 1,600 facets, where every further fold is too
    /// thick. Only sheets much larger and thinner than writing paper reach
    /// the limit. See also [`crate::FoldProgram::MAX_ITEMS`].
    pub const MAX_FACETS: usize = 2000;

    /// The unfolded sheet. Refuses a paper that fails [`Paper::validate`].
    pub fn unfolded(paper: Paper) -> Result<Self, PaperError> {
        paper.validate()?;
        let facets = vec![Facet { outline: paper.outline(), placement: Isometry2::IDENTITY, moved_by: Vec::new() }];
        Ok(Packet { paper, facets, steps: Vec::new() })
    }

    pub fn paper(&self) -> &Paper {
        &self.paper
    }

    /// The facets from bottom to top. If two facets overlap, the later one
    /// lies on top.
    pub fn facets(&self) -> &[Facet] {
        &self.facets
    }

    /// The number of steps applied to the unfolded sheet.
    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    pub(crate) fn steps(&self) -> &[StepRecord] {
        &self.steps
    }

    /// The packet after one more step: its facets, and what the step left
    /// behind.
    pub(crate) fn after_step(&self, facets: Vec<Facet>, record: StepRecord) -> Packet {
        let mut steps = self.steps.clone();
        steps.push(record);
        Packet { paper: self.paper, facets, steps }
    }

    /// The same packet with other facets: for tests that build a packet
    /// that breaks a rule.
    #[cfg(test)]
    pub(crate) fn with_facets(&self, facets: Vec<Facet>) -> Packet {
        Packet { paper: self.paper, facets, steps: self.steps.clone() }
    }

    /// The crease of each step on the sheet, as it was made, with the kind
    /// of move: `None` for a crease step, which leaves guide lines only.
    pub(crate) fn fold_creases(&self) -> impl Iterator<Item = Option<(Motion, &[CreasePiece])>> + '_ {
        self.steps.iter().map(|record| match record {
            StepRecord::Fold { crease, motion } => Some((*motion, crease.as_slice())),
            StepRecord::Crease { .. } => None,
        })
    }

    /// Guide lines left by crease steps, in paper coordinates, each with the
    /// position of its step in the program.
    pub(crate) fn guides(&self) -> impl Iterator<Item = (usize, (DVec2, DVec2))> + '_ {
        self.steps.iter().enumerate().flat_map(|(step, record)| {
            let guides = match record {
                StepRecord::Crease { guides } => guides.as_slice(),
                StepRecord::Fold { .. } => &[],
            };
            guides.iter().map(move |&guide| (step, guide))
        })
    }

    /// Where a point of the paper lies on the packet. `None` if it is off the sheet.
    pub fn locate(&self, point: PaperPoint) -> Option<DVec2> {
        locate(&self.facets, point)
    }

    /// The points that a fold line can snap to (decision D7): the corners
    /// of the sheet, the ends and crossings of creases and guide lines, and
    /// the middles between two neighbours of these along an edge of the
    /// sheet or a crease. The corners, ends and crossings come first.
    ///
    /// The time grows about in step with the number of landmarks; see the
    /// folding doc for measurements.
    pub fn landmarks(&self) -> Vec<Landmark> {
        crate::probe::count();
        CreasePattern::of(self).landmarks(self)
    }

    /// The layers of paper at a point of the packet, the layer nearest to
    /// the viewer first: the first entry is the paper that a click at `at`
    /// hits. Empty if the point lies beside the packet.
    pub fn layers_at(&self, at: DVec2, from: ViewFrom) -> Vec<Layer> {
        crate::probe::count();
        let layer = |(position, facet): (usize, &Facet)| {
            // The unfolded sheet lies front up; a facet that was turned
            // over shows its back to a viewer above.
            let showing = match (from, facet.placement.is_mirrored()) {
                (ViewFrom::Above, false) | (ViewFrom::Below, true) => PaperSide::Front,
                (ViewFrom::Above, true) | (ViewFrom::Below, false) => PaperSide::Back,
            };
            Layer { facet: position, point: PaperPoint(facet.placement.inverse().apply(at)), showing }
        };
        let bottom_up =
            self.facets.iter().enumerate().filter(|(_, facet)| facet.packet_outline().contains(at)).map(layer);
        match from {
            ViewFrom::Above => bottom_up.rev().collect(),
            ViewFrom::Below => bottom_up.collect(),
        }
    }

    /// Where the most layers lie on each other, and how many: the thickest
    /// place of the packet. Layers that only touch along an edge do not
    /// lie on each other.
    ///
    /// This is a count at one place. [`crate::Panel::stack_rank`] is the
    /// length of a chain of facets that overlap pair by pair, which can be
    /// longer: the facets of such a chain need not share a place.
    pub fn thickest_place(&self) -> ThickestPlace {
        crate::probe::count();
        let outlines: Vec<ConvexPolygon> = self.facets.iter().map(Facet::packet_outline).collect();
        // A packet has paper: the sheet itself is a facet.
        thickest_place(&outlines).unwrap_or(ThickestPlace { layers: 1, at: DVec2::ZERO })
    }

    /// All creases on the unfolded sheet: the crease pattern. Long creases
    /// come in pieces, split wherever another crease meets them.
    pub fn creases(&self) -> Vec<Crease> {
        crate::probe::count();
        let pattern = CreasePattern::of(self);
        pattern
            .edges
            .iter()
            .filter_map(|edge| {
                let kind = match edge.assignment {
                    Assignment::Boundary => return None,
                    Assignment::Mountain => CreaseKind::Mountain,
                    Assignment::Valley => CreaseKind::Valley,
                    Assignment::Flat => CreaseKind::Guide,
                };
                Some(Crease { from: pattern.vertices[edge.from], to: pattern.vertices[edge.to], kind })
            })
            .collect()
    }

    /// The crease pattern as a FOLD file (JSON), for Origami Simulator and
    /// other tools.
    pub fn to_fold_json(&self) -> String {
        crate::fold_file::to_json(&CreasePattern::of(self))
    }
}

/// What a landmark is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandmarkKind {
    /// One of the four corners of the sheet.
    SheetCorner,
    /// Where a crease or guide line meets the edge of the sheet.
    CreaseEnd,
    /// Where creases or guide lines meet or cross inside the sheet.
    CreaseCrossing,
    /// The middle of a stretch of the sheet's edge, between two neighbouring
    /// corners and crease ends.
    EdgeMidpoint,
    /// The middle of a piece of a crease or guide line, between two
    /// neighbouring ends and crossings.
    CreaseMidpoint,
}

/// A point that a fold line can snap to (decision D7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landmark {
    /// On the unfolded sheet. A line construction names the landmark by this.
    pub point: PaperPoint,
    /// Where the point lies on the packet.
    pub on_packet: DVec2,
    pub kind: LandmarkKind,
}

/// The side from which a packet is looked at. The unfolded sheet lies with
/// its front toward a viewer above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewFrom {
    Above,
    Below,
}

/// One layer of paper at a point of the packet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    /// Position of the facet in [`Packet::facets`].
    pub facet: usize,
    /// The point on the unfolded sheet.
    pub point: PaperPoint,
    /// The side of the paper that the viewer sees.
    pub showing: PaperSide,
}

/// Where a point of the paper lies on the facets. `None` if it is off the
/// sheet.
pub(crate) fn locate(facets: &[Facet], point: PaperPoint) -> Option<DVec2> {
    // A point on a crease belongs to two facets; both place it alike.
    facets.iter().find(|facet| facet.outline.contains(point.0)).map(|facet| facet.placement.apply(point.0))
}
