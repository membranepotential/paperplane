//! The flat-folded packet and the fold operation (decisions D7 and D8).

use paper_geom::{ConvexPolygon, DVec2, Isometry2, LENGTH_EPS, Line2, Side, Thickness};

use crate::crease_pattern::{Assignment, CreasePattern, GuideLine};
use crate::cut::{
    Cut, Part, cut, cut_all, cut_for, flap_groups, flaps_of, require_a_fold, require_paper_on_both_sides, settle,
};
use crate::detail::{FINEST_DETAIL, numbering_line};
use crate::joined::{Joined, joined_pairs, lies_on};
use crate::layers::{Crossing, lie_flat, passes_through};
use crate::mirror::{CreasePiece, crease_of};
use crate::motion::{Motion, NoSpineAt, Plan, halves};
use crate::overlap::{Bounds, edge_lines, overlap};
use crate::pile::{ThickestPlace, thickest_place};
use crate::{
    Direction, FoldProgram, LineSpec, Location, Mark, Paper, PaperError, PaperPoint, PaperSide, PlaneGeometry,
    ShapeError, Step, shape,
};

/// A region of the sheet that is never bent.
#[derive(Debug, Clone, PartialEq)]
pub struct Facet {
    /// In paper coordinates.
    pub outline: ConvexPolygon,
    /// Maps paper coordinates to packet coordinates. Mirrored if the facet
    /// lies face down.
    pub placement: Isometry2,
    /// Positions in [`FoldProgram::steps`] of the fold steps that moved this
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

/// A set of facets that can only move together in a fold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flap {
    /// Positions in [`Packet::facets`], bottom to top. A facet that the fold
    /// line crosses belongs to the flap with its part on the left.
    pub facets: Vec<usize>,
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

/// Why a fold step is impossible (decision D8).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FoldError {
    /// The construction of the line gives no line: two points of it
    /// coincide or lie off the sheet, the two edges of an `EdgeOnto` are the
    /// same line, or a free line has a point or direction out of range.
    #[error("the fold line is not defined: its points coincide or lie off the paper")]
    LineUndefined,
    #[error("the fold line does not cross the paper")]
    LineMissesPaper,
    /// The line would cut a piece narrower than a hundredth of a millimetre
    /// off a facet that the step creases: it runs along an edge at a very
    /// small angle, or passes several corners that closely, and no line
    /// within a hundredth of a millimetre of it goes through all of them.
    ///
    /// `at` is the corner that the line passes too closely, or the longest
    /// edge of the narrow piece. `instead` is the nearest line that the same
    /// step can take, on the packet: the constructed line moved, without
    /// turning, onto that corner or past the narrow piece. `None` if that
    /// line cuts off a sliver too.
    #[error("the fold would cut off a sliver narrower than a hundredth of a millimetre")]
    Sliver { at: Location, instead: Option<Line2> },
    /// The line runs within a hundredth of a millimetre of the guide line
    /// that the crease step at position `guide` left, across a facet that
    /// the step creases: it crosses the guide line at a very small angle, or
    /// passes its end that closely (D71). The crease pattern could not tell
    /// the two lines apart there.
    ///
    /// `at` is the end of the guide line that the line passes too closely,
    /// or the longest edge of the narrow piece between the two lines.
    /// `instead` is the nearest line that the same step can take, on the
    /// packet: the guide line itself, or else the constructed line moved,
    /// without turning, onto that end or past the narrow piece. `None` if
    /// neither works.
    #[error("the fold line runs a hair beside the guide line of step {guide}")]
    NearGuide { guide: usize, at: Location, instead: Option<Line2> },
    #[error("there is no flap number {index} on the moving side")]
    NoSuchFlap { index: usize },
    #[error("no flap was chosen")]
    NoFlapChosen,
    /// A facet that moves is joined to a facet that stays, away from the
    /// fold line. `at` is the edge that joins them, on the moving facet;
    /// `held_by` is the position of the staying facet.
    #[error("the paper would tear")]
    WouldTear { at: Location, held_by: usize },
    /// The facet at position `by` lies in the way of the flap. `at` is a
    /// point of the flap that it covers.
    #[error("facet {by} lies in the way of the flap")]
    Blocked { by: usize, at: Location },
    /// `layers` layers of the flap lie on each other at the fold line, too
    /// many for a flap this narrow. `at` is the stretch of the line where
    /// they do.
    #[error("{layers} layers are too thick to fold here")]
    TooThick { layers: usize, at: Location },
    /// The fold or bend would cut the paper into more than
    /// [`Packet::MAX_FACETS`] facets.
    #[error("{facets} facets are more than the {} that a packet can hold", Packet::MAX_FACETS)]
    TooManyFacets { facets: usize },
    /// A tuck or reverse fold would put paper through paper (D43): the
    /// paper of facet `by` would lie between the two layers of a fold and
    /// run across its crease, or two folds would pass through each other.
    /// `at` is a stretch of that crease. If the two halves of a reverse fold
    /// would have to lie on both sides of facet `by`, `at` is a point of it.
    ///
    /// `by` and `at.facet` are positions in the packet before the step: the
    /// facet the paper comes from. The fold line may cut that facet into a
    /// part that moves and a part that stays, so `by` alone does not tell
    /// the moved tip from the paper beside it. `at.on_sheet` does: it is a
    /// place of the paper itself, and [`Location::on_packet`] on the packet
    /// before the step shows it where that paper lies while the step is
    /// refused. A screen points at `at`.
    #[error("facet {by} would pass through a fold")]
    PassesThrough { by: usize, at: Location },
    /// The paper of a reverse fold is no flap folded onto itself along one
    /// spine that meets the line, whose two halves each hang on paper that
    /// stays (D44). `at` is a point of the flap, or the second spine, named
    /// as for [`FoldError::PassesThrough`].
    #[error("the flap has no spine at the line to reverse")]
    NoSpine { at: Location },
}

/// Why a fold program cannot be folded.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FoldFailure {
    /// The sheet itself is out of range, so no step was tried.
    #[error("the paper: {0}")]
    Paper(#[from] PaperError),
    /// The step at this position in [`FoldProgram::steps`] is impossible.
    #[error("step {step}: {error}")]
    Step { step: usize, error: FoldError },
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BuildError {
    #[error(transparent)]
    Fold(#[from] FoldFailure),
    #[error(transparent)]
    Shape(#[from] ShapeError),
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

/// A flap must reach at least this many bend radii past the fold line. A flap
/// of `k` layers bends around a radius of about `k` paper thicknesses
/// (decision D8). The value is a guess; see the open points of the folding doc.
const MIN_FLAP_WIDTH_IN_RADII: f64 = 3.0;

impl Packet {
    /// The most facets a packet can have. A fold or bend that would make
    /// more is refused as [`FoldError::TooManyFacets`].
    ///
    /// The limit keeps every query fast enough for a fold screen that asks
    /// for a preview whenever the dragged line changes. One fold step takes about 3 µs
    /// per facet, so 6 ms at the limit; the flat shape, whose cost grows
    /// faster, takes about 35 ms there. It is far above what paper holds:
    /// the preset planes have 8 to 64 facets, and random folds of a sheet of
    /// A4 come to a stop near 1,600 facets, where every further fold is too
    /// thick. Only sheets much larger and thinner than writing paper reach
    /// the limit. See also [`FoldProgram::MAX_ITEMS`].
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

    /// The same packet with other facets, for the bends of the shaping stage.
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
        // A point on a crease belongs to two facets; both place it alike.
        self.facets.iter().find(|facet| facet.outline.contains(point.0)).map(|facet| facet.placement.apply(point.0))
    }

    /// The corner of a facet that a point of a line construction means: the
    /// nearest one within [`FINEST_DETAIL`], or the point itself. A
    /// coordinate written with five or six decimals lies some micrometres
    /// beside the corner it names; a line through it would cut a sliver off there.
    fn snapped(&self, point: PaperPoint) -> PaperPoint {
        let corners = self.facets.iter().flat_map(|facet| facet.outline.vertices());
        let nearest = corners.min_by(|a, b| a.distance_squared(point.0).total_cmp(&b.distance_squared(point.0)));
        match nearest {
            Some(&corner) if corner.distance(point.0) < FINEST_DETAIL => PaperPoint(corner),
            _ => point,
        }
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

/// The line of a step on the packet, and how it came from its construction.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedLine {
    /// The line exactly as the construction gives it.
    pub constructed: Line2,
    /// The line that the step uses. The paper on its left moves.
    pub line: Line2,
    /// The corners that the line was moved onto, one or two. Empty if the
    /// step uses the constructed line as it is.
    pub snapped_to: Vec<Location>,
}

impl ResolvedLine {
    /// True if the line was moved onto corners.
    pub fn is_snapped(&self) -> bool {
        !self.snapped_to.is_empty()
    }
}

/// Turns a line construction into the directed line on the packet that a
/// crease step along it marks. The paper on its left is the part that a
/// fold moves.
///
/// A line that passes a corner at less than a hundredth of a millimetre
/// without going through it is moved onto the corner. The moved line stays
/// within a hundredth of a millimetre of the constructed one over the whole
/// packet, so a fold along it puts every point of the paper within two
/// hundredths of the place the construction asks for. If no such line goes
/// through all these corners, the line is refused as [`FoldError::Sliver`].
/// The ends and crossings of guide lines count as corners, and a line that
/// runs a hair beside a guide line is refused as [`FoldError::NearGuide`] (D71).
///
/// A fold looks only at the paper it moves, so its line depends on the
/// choice of flaps too: [`preview_step`] gives it.
pub fn resolve_line(packet: &Packet, line: &LineSpec) -> Result<ResolvedLine, FoldError> {
    crate::probe::count();
    let constructed = constructed_line(packet, line)?;
    let Cut { line, onto, .. } = cut_all(&packet.facets, &GuideLine::all(packet), constructed)?;
    Ok(ResolvedLine { constructed, line, snapped_to: onto })
}

/// The line exactly as its construction gives it.
pub(crate) fn constructed_line(packet: &Packet, line: &LineSpec) -> Result<Line2, FoldError> {
    line.validate(&packet.paper).map_err(|_| FoldError::LineUndefined)?;
    let locate = |point: PaperPoint| packet.locate(packet.snapped(point)).ok_or(FoldError::LineUndefined);
    match *line {
        LineSpec::Through(a, b) => Line2::through(locate(a)?, locate(b)?).ok_or(FoldError::LineUndefined),
        LineSpec::PointOnto { moving, target } => {
            Line2::bisector(locate(moving)?, locate(target)?).ok_or(FoldError::LineUndefined)
        }
        LineSpec::EdgeOnto { moving, target } => {
            edge_onto((locate(moving.0)?, locate(moving.1)?), (locate(target.0)?, locate(target.1)?))
        }
        LineSpec::Free { point, direction } => {
            Line2::new(point, DVec2::from_angle(direction.radians())).ok_or(FoldError::LineUndefined)
        }
    }
}

/// Two lines count as parallel if the sine of the angle between them is
/// below this. Across a sheet of a metre they then stay within a nanometre
/// ([`LENGTH_EPS`]) of being parallel; lines closer to parallel than that
/// would cross too far away to compute the crossing.
const PARALLEL_SINE: f64 = 1e-9;

/// The fold line that lays the edge `moving` onto the line through `target`
/// (Huzita–Justin axiom 3), with the moving edge on its left.
///
/// Two lines that cross have two bisectors. Folding along either lays the
/// moving line on the target line, but on opposite sides of the crossing.
/// We take the one that lays the middle of the moving edge on the side of
/// the crossing where the middle of the target edge lies. The order of the
/// two points of an edge does not matter. Parallel lines fold along the line
/// halfway between them.
fn edge_onto(moving: (DVec2, DVec2), target: (DVec2, DVec2)) -> Result<Line2, FoldError> {
    let moving_line = Line2::through(moving.0, moving.1).ok_or(FoldError::LineUndefined)?;
    let target_line = Line2::through(target.0, target.1).ok_or(FoldError::LineUndefined)?;
    let (u, v) = (moving_line.dir(), target_line.dir());
    let (moving_middle, target_middle) = ((moving.0 + moving.1) / 2.0, (target.0 + target.1) / 2.0);
    let sine = u.perp_dot(v);
    let fold = if sine.abs() < PARALLEL_SINE {
        let foot = moving.0 - target_line.signed_distance(moving.0) * target_line.left_normal();
        Line2::new((moving.0 + foot) / 2.0, u)
    } else {
        // Where the two lines cross.
        let crossing = moving.0 + u * (v.perp_dot(moving.0 - target.0) / sine);
        // How far each middle lies from the crossing, along its own line.
        let (along_moving, along_target) = (u.dot(moving_middle - crossing), v.dot(target_middle - crossing));
        if along_moving.abs() < LENGTH_EPS || along_target.abs() < LENGTH_EPS {
            // An edge with its middle on the crossing fits both ways.
            return Err(FoldError::LineUndefined);
        }
        // The fold along `u + v` lays the point at `s` along `u` on the
        // point at `s` along `v`; the fold along `u - v` on the point at `-s`.
        let same_way = (along_moving > 0.0) == (along_target > 0.0);
        let (along, sign) = if same_way { (u + v, -1.0) } else { (u - v, 1.0) };
        // The line starts at its point nearest to the middle of the moving
        // edge, not at the crossing: two edges that are almost parallel
        // cross thousands of kilometres away, and a mirror across a line
        // that starts there is exact to nanometres only, which tears the
        // paper apart at its creases.
        let from_target = target_line.signed_distance(moving_middle);
        let nearest = moving_middle + along.perp() * (sign * from_target / along.length_squared());
        Line2::new(nearest, along)
    }
    .ok_or(FoldError::LineUndefined)?;
    // Orient the line so that the moving edge is on the left.
    let probe = [moving_middle, moving.0, moving.1]
        .into_iter()
        .map(|p| fold.signed_distance(p))
        .find(|d| d.abs() > LENGTH_EPS)
        .ok_or(FoldError::LineUndefined)?;
    Ok(if probe > 0.0 { fold } else { fold.reversed() })
}

/// The flaps that a fold or bend along `line` can choose from: the sets of
/// facets with paper on the left of the line, ordered from the top of the
/// packet down. [`FlapChoice::Only`] names them by their position here.
///
/// The list does not depend on which flaps are then chosen.
pub fn flaps(packet: &Packet, line: &LineSpec) -> Result<Vec<Flap>, FoldError> {
    crate::probe::count();
    let line = numbering_line(&packet.facets, constructed_line(packet, line)?).line;
    let pieces = cut(&packet.facets, &line);
    Ok(flaps_of(&pieces, &flap_groups(&pieces, &line)))
}

/// A piece of paper that a fold moves: a facet, or the part of a facet on
/// the moving side of the fold line.
#[derive(Debug, Clone, PartialEq)]
pub struct MovingPiece {
    /// Position in [`Packet::facets`] of the facet it is, or is cut from.
    pub facet: usize,
    /// In paper coordinates.
    pub outline: ConvexPolygon,
    /// Where the piece lies before the fold: paper to packet coordinates.
    pub from: Isometry2,
    /// Where it lies after the fold: mirrored across the fold line.
    pub to: Isometry2,
}

/// What a step would do, for a preview before the step is committed.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// The line of the step and whether it was moved onto corners.
    pub line: ResolvedLine,
    /// The flaps that the line offers, from the top of the packet down. The
    /// flap choice of the step names them by position. Empty for a crease step.
    pub flaps: Vec<Flap>,
    /// The pieces of paper that move, bottom to top as they lie before the
    /// fold. Empty for a crease step.
    pub moving: Vec<MovingPiece>,
    /// The packet after the step.
    pub after: Packet,
}

/// Tries one step and tells what it would do: the line it uses, the flaps
/// it could choose from, the paper that moves, and the packet it gives.
/// Returns the reason if the step is impossible.
///
/// [`fold_step`] is the same without the details.
pub fn preview_step(packet: &Packet, step: &Step) -> Result<Preview, FoldError> {
    crate::probe::count();
    let constructed = constructed_line(packet, step.line())?;
    let guides = GuideLine::all(packet);
    let Some((motion, choice)) = Motion::of(step) else {
        let Cut { line, onto, pieces, .. } = cut_all(&packet.facets, &guides, constructed)?;
        let after = crease(packet, &pieces, &line)?;
        let line = ResolvedLine { constructed, line, snapped_to: onto };
        return Ok(Preview { line, flaps: Vec::new(), moving: Vec::new(), after });
    };
    let Cut { line, onto, pieces, flaps, moving } = cut_for(&packet.facets, &guides, constructed, choice)?;
    require_a_fold(&pieces, &moving)?;
    let parts = settle(&packet.facets, pieces, &moving);
    require_few_facets(&parts)?;
    let mirror = Isometry2::reflection(&line);
    let moving = parts
        .iter()
        .filter(|part| part.moving)
        .map(|part| MovingPiece {
            facet: part.origin,
            outline: part.facet.outline.clone(),
            from: part.facet.placement,
            to: part.facet.placement.then(&mirror),
        })
        .collect();
    let after = move_parts(packet, parts, &line, motion)?;
    Ok(Preview { line: ResolvedLine { constructed, line, snapped_to: onto }, flaps, moving, after })
}

/// Applies one step. Returns the new packet or the reason the step is impossible.
pub fn fold_step(packet: &Packet, step: &Step) -> Result<Packet, FoldError> {
    preview_step(packet, step).map(|preview| preview.after)
}

/// A fold or bend must not cut the paper into more facets than a packet
/// can hold.
pub(crate) fn require_few_facets(parts: &[Part]) -> Result<(), FoldError> {
    if parts.len() > Packet::MAX_FACETS { Err(FoldError::TooManyFacets { facets: parts.len() }) } else { Ok(()) }
}

/// Applies all steps of a program to the unfolded sheet.
pub fn fold(program: &FoldProgram) -> Result<Packet, FoldFailure> {
    program.steps.iter().enumerate().try_fold(Packet::unfolded(program.paper)?, |packet, (step, s)| {
        fold_step(&packet, s).map_err(|error| FoldFailure::Step { step, error })
    })
}

/// [`fold`] followed by [`shape`].
pub fn build(program: &FoldProgram) -> Result<PlaneGeometry, BuildError> {
    Ok(shape(&fold(program)?, &program.shape)?)
}

/// A crease step: the line leaves a guide on every facet it crosses.
fn crease(packet: &Packet, pieces: &[crate::cut::Piece], line: &Line2) -> Result<Packet, FoldError> {
    require_paper_on_both_sides(pieces)?;
    let guides = packet
        .facets
        .iter()
        .filter_map(|facet| {
            let outline = facet.packet_outline();
            let split = outline.split(line);
            // Only a line through the inside leaves a guide; one along an
            // edge would repeat a crease or the sheet's edge.
            split.left.and(split.right)?;
            let (enter, exit) = outline.line_interval(line)?;
            let to_paper = facet.placement.inverse();
            Some((to_paper.apply(line.at(enter)), to_paper.apply(line.at(exit))))
        })
        .collect();
    let mut steps = packet.steps.clone();
    steps.push(StepRecord::Crease { guides });
    Ok(Packet { paper: packet.paper, facets: packet.facets.clone(), steps })
}

/// Checks the rules and moves the parts marked as moving: mirror them across
/// the line, turn each half of them over, and put it where its motion lands
/// it (see `motion`): on top (valley fold), at the bottom (mountain fold),
/// or against the paper it hangs on (tuck, reverse fold).
pub(crate) fn move_parts(packet: &Packet, parts: Vec<Part>, line: &Line2, motion: Motion) -> Result<Packet, FoldError> {
    let outlines: Vec<ConvexPolygon> = parts.iter().map(|part| part.facet.packet_outline()).collect();
    let joined = joined_pairs(parts.iter().map(|part| &part.facet.outline));
    check_tear(&parts, &joined, line)?;
    let pieces: Vec<(&Facet, bool)> = parts.iter().map(|part| (&part.facet, part.moving)).collect();
    let halves = halves(&pieces, &joined, line, motion).map_err(|NoSpineAt { piece, on_sheet }| {
        FoldError::NoSpine { at: Location { facet: parts[piece].origin, on_sheet } }
    })?;
    let moving: Vec<bool> = parts.iter().map(|part| part.moving).collect();
    let flat = || {
        let staying = joined.iter().filter(|pair| !moving[pair.lower] && !moving[pair.upper]);
        let flat = staying.filter(|pair| lie_flat(&parts[pair.lower].facet.placement, &outlines, pair));
        flat.map(|pair| (pair.lower, pair.upper)).collect()
    };
    let plan = Plan::new(&outlines, &moving, flat, halves).map_err(|between| {
        // The halves of a reverse fold would have to lie on both sides of
        // this layer: one of them would pass through it.
        let on_sheet = Mark::Point(parts[between].facet.outline.centroid());
        FoldError::PassesThrough { by: parts[between].origin, at: Location { facet: parts[between].origin, on_sheet } }
    })?;
    for (at, half) in plan.halves().iter().enumerate() {
        check_blocked(&parts, &outlines, line, half.direction, &half.members, |staying| plan.passes(at, staying))?;
    }
    check_thickness(&parts, &outlines, line, packet.paper.thickness)?;

    let mut turns: Vec<Option<Direction>> = vec![None; parts.len()];
    for half in plan.halves() {
        for &member in &half.members {
            turns[member] = Some(half.direction);
        }
    }
    let crease =
        crease_of(&parts.iter().zip(&turns).map(|(part, &turn)| (&part.facet, turn)).collect::<Vec<_>>(), &joined);
    let step = packet.steps.len();
    let mirror = Isometry2::reflection(line);
    let order = plan.order(&moving);
    let facets: Vec<Facet> = order
        .iter()
        .map(|&at| {
            let mut facet = parts[at].facet.clone();
            if parts[at].moving {
                facet.placement = facet.placement.then(&mirror);
                facet.moved_by.push(step);
            }
            facet
        })
        .collect();
    if !matches!(motion, Motion::Fold(_)) {
        // The facets in their new order, and the pairs of them that are
        // joined, renumbered.
        let mut new_position = vec![0; order.len()];
        for (now, &before) in order.iter().enumerate() {
            new_position[before] = now;
        }
        let renumbered: Vec<Joined> = joined
            .iter()
            .map(|pair| {
                let (a, b) = (new_position[pair.lower], new_position[pair.upper]);
                Joined { lower: a.min(b), upper: a.max(b), edge: pair.edge }
            })
            .collect();
        let moved: Vec<bool> = order.iter().map(|&before| parts[before].moving).collect();
        if let Some(Crossing { by, crease, stretch }) = passes_through(&facets, &moved, &renumbered) {
            let at = Location { facet: parts[order[crease]].origin, on_sheet: Mark::Segment(stretch.0, stretch.1) };
            return Err(FoldError::PassesThrough { by: parts[order[by]].origin, at });
        }
    }
    let mut steps = packet.steps.clone();
    steps.push(StepRecord::Fold { crease, motion });
    Ok(Packet { paper: packet.paper, facets, steps })
}

/// Every connection between a moving and a staying facet must lie on the
/// fold line, or the paper would tear.
fn check_tear(parts: &[Part], joined: &[Joined], line: &Line2) -> Result<(), FoldError> {
    for joined in joined {
        let (lower, upper) = (&parts[joined.lower], &parts[joined.upper]);
        let (moving, staying) = if lower.moving { (lower, upper) } else { (upper, lower) };
        if lower.moving != upper.moving && !lies_on(&moving.facet, joined.edge, line) {
            let at = Location { facet: moving.origin, on_sheet: Mark::Segment(joined.edge.0, joined.edge.1) };
            return Err(FoldError::WouldTear { at, held_by: staying.origin });
        }
    }
    Ok(())
}

/// Paper that stays where it is and lies in the way of a flap.
#[derive(Debug, Clone, Copy)]
pub(crate) struct InTheWay {
    /// Position of the facet in the way.
    pub by: usize,
    /// A point of the flap that the facet covers.
    pub at: Location,
}

impl From<InTheWay> for FoldError {
    fn from(InTheWay { by, at }: InTheWay) -> Self {
        FoldError::Blocked { by, at }
    }
}

/// A valley fold lifts the flap, so nothing that stays may lie on top of it;
/// a mountain fold lowers it, so nothing that stays may lie below it.
///
/// `flap` are the positions of the moving parts that turn this way. A
/// staying part for which `passes` is true is not in the way: it stays on
/// the same side of the flap after the fold, as the roof of a pocket stays
/// on a tucked flap (D43).
pub(crate) fn check_blocked(
    parts: &[Part],
    outlines: &[ConvexPolygon],
    line: &Line2,
    direction: Direction,
    flap: &[usize],
    passes: impl Fn(usize) -> bool,
) -> Result<(), InTheWay> {
    // The flap lies on the left of the line, so only paper that reaches
    // over the line can lie on it or under it. A fold of all flaps leaves
    // no such paper, and most others leave little.
    let reaches_left = |part: usize| outlines[part].vertices().iter().any(|&v| line.signed_distance(v) > LENGTH_EPS);
    let staying: Vec<usize> = (0..parts.len()).filter(|&s| !parts[s].moving && reaches_left(s) && !passes(s)).collect();
    if staying.is_empty() {
        return Ok(());
    }
    let prepared = |part: usize| (Bounds::of(&outlines[part]), edge_lines(&outlines[part]));
    let staying: Vec<(usize, Bounds, Vec<Line2>)> = staying
        .into_iter()
        .map(|s| {
            let (bounds, edges) = prepared(s);
            (s, bounds, edges)
        })
        .collect();
    for &m in flap {
        let (bounds, edges) = prepared(m);
        let in_the_way = staying.iter().find(|(s, staying_bounds, staying_edges)| {
            let on_its_path = match direction {
                Direction::Valley => *s > m,
                Direction::Mountain => *s < m,
            };
            on_its_path
                && staying_bounds.overlaps(&bounds)
                && overlap((&outlines[*s], staying_edges), (&outlines[m], &edges))
        });
        if let Some((s, ..)) = in_the_way {
            // A point of the flap under the facet in the way.
            let shared = outlines[m].intersection(&outlines[*s]).map_or(outlines[m].centroid(), |both| both.centroid());
            let on_sheet = Mark::Point(parts[m].facet.placement.inverse().apply(shared));
            return Err(InTheWay { by: parts[*s].origin, at: Location { facet: parts[m].origin, on_sheet } });
        }
    }
    Ok(())
}

/// Counts the layers that bend at the fold line, where most of them lie on
/// top of each other, and refuses a flap that is too narrow for their bend.
///
/// The width is the farthest reach of any moving part past the line, also
/// of a part that bends elsewhere along the line or that is joined to the
/// stack only through paper that stays. So a deep stack of narrow layers
/// passes if other moving paper reaches far. The exact rule, not built:
/// at each place along the line, the layers that bend there form a stack of
/// `k`; the moving paper joined on the sheet to these layers must reach
/// `MIN_FLAP_WIDTH_IN_RADII · k` thicknesses past the line at that place,
/// measured across the line there, not at the farthest corner of the flap.
/// A narrow layer squeezed between wider ones of its stack bends with them;
/// asking each layer's own flap to be wide refuses ordinary folds that
/// catch a thin corner of an inner layer.
fn check_thickness(
    parts: &[Part],
    outlines: &[ConvexPolygon],
    line: &Line2,
    thickness: Thickness,
) -> Result<(), FoldError> {
    let moving = || parts.iter().zip(outlines).filter(|(part, _)| part.moving);
    // Each bending layer covers an interval of the line, between two
    // positions along it.
    let bending: Vec<(&Part, f64, f64)> = moving()
        .filter_map(|(part, outline)| {
            let (a, b) = outline.edges().find(|&(a, b)| line.side(a) == Side::On && line.side(b) == Side::On)?;
            let (at_a, at_b) = (line.param(a), line.param(b));
            Some((part, at_a.min(at_b), at_a.max(at_b)))
        })
        .collect();
    // The bend is as thick as the deepest stack of intervals.
    let mut events: Vec<(f64, i32)> = bending.iter().flat_map(|&(_, from, to)| [(from, 1), (to, -1)]).collect();
    // At equal positions an interval ends before the next begins: touching
    // layers do not stack.
    events.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut depth = 0_i32;
    // The deepest stack and where it begins.
    let mut deepest = (0_i32, 0.0);
    for &(position, change) in &events {
        depth += change;
        if depth > deepest.0 {
            deepest = (depth, position);
        }
    }
    let layers = usize::try_from(deepest.0).unwrap_or(0);
    let width = moving()
        .flat_map(|(_, outline)| outline.vertices().iter().map(|&v| line.signed_distance(v).abs()))
        .fold(0.0, f64::max);
    if layers == 0 || width >= MIN_FLAP_WIDTH_IN_RADII * layers as f64 * thickness.metres() {
        return Ok(());
    }
    // The stack ends where the next interval ends.
    let from = deepest.1;
    let to = events
        .iter()
        .find(|&&(position, change)| change < 0 && position > from)
        .map_or(from, |&(position, _)| position);
    let middle = (from + to) / 2.0;
    let layer = bending.iter().find(|&&(_, start, end)| start <= middle && middle <= end);
    let Some(&(part, ..)) = layer else { return Ok(()) };
    let to_paper = part.facet.placement.inverse();
    let on_sheet = Mark::Segment(to_paper.apply(line.at(from)), to_paper.apply(line.at(to)));
    Err(FoldError::TooThick { layers, at: Location { facet: part.origin, on_sheet } })
}
