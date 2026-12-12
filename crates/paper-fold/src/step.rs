//! One fold step and a whole program (D8). Before a step: the line it
//! uses ([`resolve_line`]) and the flaps it offers ([`flaps`]). The step:
//! [`preview_step`] cuts the packet along the step's line, checks every
//! rule, moves the chosen flaps where their motion lands them, and records
//! the crease the fold makes. It returns a valid packet or the reason why
//! not; no code path builds a packet that breaks a rule. A whole program:
//! [`fold`], and [`build`], which shapes the packet too.

use paper_geom::{ConvexPolygon, DVec2, Isometry2, Line2};

use crate::construction::constructed_line;
use crate::cut::{Cut, Flap, Part, cut_all, cut_for, flap_groups, flaps_of, settle};
use crate::detail::numbering_line;
use crate::guide::GuideLine;
use crate::joined::{Joined, joined_pairs};
use crate::layers::{Crossing, lie_flat, passes_through};
use crate::motion::{Half, NoSpineAt, Plan, directions, halves};
use crate::packet::{CreasePiece, StepRecord};
use crate::piece::{Piece, cut};
use crate::program::Motion;
use crate::rules::{
    check_blocked, check_tear, check_thickness, require_a_fold, require_few_facets, require_paper_on_both_sides,
};
use crate::{
    Direction, Facet, FoldError, FoldFailure, FoldProgram, LineSpec, Location, Mark, Packet, PaperPoint, PlaneGeometry,
    ShapeError, Step, shape,
};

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
/// choice of flaps too: [`crate::preview_step`] gives it.
pub fn resolve_line(packet: &Packet, line: &LineSpec) -> Result<ResolvedLine, FoldError> {
    crate::probe::count();
    let constructed = constructed_line(packet.paper(), packet.facets(), line)?;
    let Cut { line, onto, .. } = cut_all(packet.facets(), &GuideLine::all(packet), constructed)?;
    Ok(ResolvedLine { constructed, line, snapped_to: onto })
}

/// The flaps that a fold or bend along `line` can choose from: the sets of
/// facets with paper on the left of the line, ordered from the top of the
/// packet down. [`crate::FlapChoice::Only`] names them by their position here.
///
/// The list does not depend on which flaps are then chosen.
pub fn flaps(packet: &Packet, line: &LineSpec) -> Result<Vec<Flap>, FoldError> {
    crate::probe::count();
    let line = numbering_line(packet.facets(), constructed_line(packet.paper(), packet.facets(), line)?).line;
    let pieces = cut(packet.facets(), &line);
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
    let constructed = constructed_line(packet.paper(), packet.facets(), step.line())?;
    let guides = GuideLine::all(packet);
    let Some((motion, choice)) = Motion::of(step) else {
        let Cut { line, onto, pieces, .. } = cut_all(packet.facets(), &guides, constructed)?;
        let after = crease(packet, &pieces, &line)?;
        let line = ResolvedLine { constructed, line, snapped_to: onto };
        return Ok(Preview { line, flaps: Vec::new(), moving: Vec::new(), after });
    };
    let Cut { line, onto, pieces, flaps, moving } = cut_for(packet.facets(), &guides, constructed, choice)?;
    require_a_fold(&pieces, &moving)?;
    let parts = settle(packet.facets(), pieces, &moving);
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
    let spine = step.spine().map(|PaperPoint(point)| point);
    let after = move_parts(packet, parts, &line, motion, spine)?;
    Ok(Preview { line: ResolvedLine { constructed, line, snapped_to: onto }, flaps, moving, after })
}

/// Applies one step. Returns the new packet or the reason the step is impossible.
pub fn fold_step(packet: &Packet, step: &Step) -> Result<Packet, FoldError> {
    preview_step(packet, step).map(|preview| preview.after)
}

/// Applies all steps of a program to the unfolded sheet.
pub fn fold(program: &FoldProgram) -> Result<Packet, FoldFailure> {
    program.steps.iter().enumerate().try_fold(Packet::unfolded(program.paper)?, |packet, (step, s)| {
        fold_step(&packet, s).map_err(|error| FoldFailure::Step { step, error })
    })
}

/// Why [`build`] cannot make a plane of a program: it does not fold, or
/// its packet does not open into the shape.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BuildError {
    #[error(transparent)]
    Fold(#[from] FoldFailure),
    #[error(transparent)]
    Shape(#[from] ShapeError),
}

/// [`fold`] followed by [`shape()`].
pub fn build(program: &FoldProgram) -> Result<PlaneGeometry, BuildError> {
    Ok(shape(&fold(program)?, &program.shape)?)
}

/// A crease step: the line leaves a guide on every facet it crosses.
fn crease(packet: &Packet, pieces: &[Piece], line: &Line2) -> Result<Packet, FoldError> {
    require_paper_on_both_sides(pieces)?;
    let guides = packet
        .facets()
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
    Ok(packet.after_step(packet.facets().to_vec(), StepRecord::Crease { guides }))
}

/// The refusal of a tip that does not open at one spine, on the facets of
/// the packet that `parts` were cut from.
pub(crate) fn no_spine(parts: &[Part], NoSpineAt { why, piece, on_sheet, candidates }: NoSpineAt) -> FoldError {
    let candidates = candidates.into_iter().map(PaperPoint).collect();
    FoldError::NoSpine { at: Location { facet: parts[piece].origin, on_sheet }, why, candidates }
}

/// Checks the rules and moves the parts marked as moving: mirror them across
/// the line, turn each half of them over, and put it where its motion lands
/// it (see `motion`): on top (valley fold), at the bottom (mountain fold),
/// or against the paper it hangs on (tuck, reverse fold). `spine` is the
/// point of the sheet by which a reverse fold names its spine (D110).
///
/// Where the tip of a reverse fold can open in several ways, the paper is
/// moved in the only way that passes every rule; with none or more than one
/// such way the step is refused for its spine.
pub(crate) fn move_parts(
    packet: &Packet,
    parts: Vec<Part>,
    line: &Line2,
    motion: Motion,
    spine: Option<DVec2>,
) -> Result<Packet, FoldError> {
    let outlines: Vec<ConvexPolygon> = parts.iter().map(|part| part.facet.packet_outline()).collect();
    let joined = joined_pairs(parts.iter().map(|part| &part.facet.outline));
    check_tear(&parts, &joined, line)?;
    let pieces: Vec<(&Facet, bool)> = parts.iter().map(|part| (&part.facet, part.moving)).collect();
    let ways = halves(&pieces, &joined, line, motion, spine).map_err(|none| no_spine(&parts, none))?;
    let cut = CutPacket { packet, parts: &parts, outlines: &outlines, joined: &joined, line };
    ways.fold(|halves| cut.land(motion, halves), |none| no_spine(&parts, none))
}

/// A packet cut along the line of a fold, before its paper moves.
#[derive(Clone, Copy)]
pub(crate) struct CutPacket<'a> {
    pub packet: &'a Packet,
    pub parts: &'a [Part],
    /// The parts on the packet.
    pub outlines: &'a [ConvexPolygon],
    /// The pairs of parts that share an edge on the sheet.
    pub joined: &'a [Joined],
    pub line: &'a Line2,
}

impl CutPacket<'_> {
    /// Checks the rules for the moved paper landing as `halves`, and moves
    /// it there.
    pub fn land(self, motion: Motion, halves: Vec<Half>) -> Result<Packet, FoldError> {
        let CutPacket { packet, parts, outlines, joined, line } = self;
        let moving: Vec<bool> = parts.iter().map(|part| part.moving).collect();
        let flat = || {
            let staying = joined.iter().filter(|pair| !moving[pair.lower] && !moving[pair.upper]);
            let flat = staying.filter(|pair| lie_flat(&parts[pair.lower].facet.placement, outlines, pair));
            flat.map(|pair| (pair.lower, pair.upper)).collect()
        };
        let plan = Plan::new(outlines, &moving, flat, halves).map_err(|between| {
            // The halves of a reverse fold would have to lie on both sides of
            // this layer: one of them would pass through it.
            let on_sheet = Mark::Point(parts[between].facet.outline.centroid());
            FoldError::PassesThrough {
                by: parts[between].origin,
                at: Location { facet: parts[between].origin, on_sheet },
            }
        })?;
        for (at, half) in plan.halves().iter().enumerate() {
            check_blocked(parts, outlines, line, half.direction, &half.members, |staying| plan.passes(at, staying))?;
        }
        check_thickness(parts, outlines, line, packet.paper().thickness)?;

        let turns = directions(plan.halves(), parts.len());
        let crease =
            crease_of(&parts.iter().zip(&turns).map(|(part, &turn)| (&part.facet, turn)).collect::<Vec<_>>(), joined);
        let step = packet.step_count();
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
        Ok(packet.after_step(facets, StepRecord::Fold { crease, motion }))
    }
}

/// The crease of a fold or bend: every edge where paper that it moves is
/// joined to paper that stays. `pieces` are the facets cut along its line,
/// each with the way it turns if it moves (the two halves of a reverse fold
/// turn opposite ways); `joined` are the pairs of them that share an edge.
pub(crate) fn crease_of(pieces: &[(&Facet, Option<Direction>)], joined: &[Joined]) -> Vec<CreasePiece> {
    let crease = joined.iter().filter_map(|joined| {
        let (lower, lower_turns) = pieces[joined.lower];
        let (upper, upper_turns) = pieces[joined.upper];
        let (staying, direction) = match (lower_turns, upper_turns) {
            (Some(direction), None) => (upper, direction),
            (None, Some(direction)) => (lower, direction),
            (Some(_), Some(_)) | (None, None) => return None,
        };
        // Paper that lies face down sees the fold from the other side.
        let valley = (direction == Direction::Valley) != staying.placement.is_mirrored();
        Some(CreasePiece { from: joined.edge.0, to: joined.edge.1, valley })
    });
    crease.collect()
}
