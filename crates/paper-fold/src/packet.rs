//! The flat-folded packet and the fold operation (decisions D7 and D8).

use paper_geom::{ConvexPolygon, DVec2, Isometry2, LENGTH_EPS, Line2, Side, Thickness};

use crate::crease_pattern::{Assignment, CreasePattern};
use crate::split::{
    Bounds, Cut, FINEST_DETAIL, Layers, Part, cut, cut_for, flap_groups, joined_pairs, lies_on, numbering_line,
    onto_near_corners, require_a_fold, require_no_sliver, require_paper_on_both_sides, settle,
};
use crate::stack::{edge_lines, overlap};
use crate::{Direction, FoldProgram, LineSpec, Paper, PaperError, PaperPoint, PlaneGeometry, ShapeError, Step, shape};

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
    /// off a layer it crosses: it runs along an edge at a very small angle,
    /// or passes several corners that closely, and no line within a
    /// hundredth of a millimetre of it goes through all of them. Moving the
    /// line onto the corner or the edge, or away from it, gives a fold.
    #[error("the fold would cut off a sliver narrower than a hundredth of a millimetre")]
    Sliver,
    #[error("there is no flap number {index} on the moving side")]
    NoSuchFlap { index: usize },
    #[error("no flap was chosen")]
    NoFlapChosen,
    #[error("the paper would tear")]
    WouldTear,
    #[error("facet {by} lies in the way of the flap")]
    Blocked { by: usize },
    #[error("{layers} layers are too thick to fold here")]
    TooThick { layers: usize },
    /// The fold or bend would cut the paper into more than
    /// [`Packet::MAX_FACETS`] facets.
    #[error("{facets} facets are more than the {} that a packet can hold", Packet::MAX_FACETS)]
    TooManyFacets { facets: usize },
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
    /// A fold. Shaping finds its crease again from the facets, so that later
    /// folds can carry the crease along.
    Fold,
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
    /// The limit keeps every query fast enough for a fold screen that folds
    /// again on every move of the pointer. One fold step takes about 3 µs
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

    /// Guide lines left by crease steps, in paper coordinates.
    pub(crate) fn guides(&self) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
        self.steps
            .iter()
            .flat_map(|record| match record {
                StepRecord::Crease { guides } => guides.as_slice(),
                StepRecord::Fold => &[],
            })
            .copied()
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

    /// Points a fold line can snap to, in paper coordinates: the corners of
    /// facets and the ends and crossings of guide lines.
    pub fn landmarks(&self) -> Vec<PaperPoint> {
        CreasePattern::of(self).vertices.into_iter().map(PaperPoint).collect()
    }

    /// All creases on the unfolded sheet: the crease pattern. Long creases
    /// come in pieces, split wherever another crease meets them.
    pub fn creases(&self) -> Vec<Crease> {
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

/// Turns a line construction into the directed line on the packet that a
/// fold, crease or bend along it uses. The paper on its left is the part
/// that moves.
///
/// A line that passes a corner at less than a hundredth of a millimetre
/// without going through it is moved onto the corner. The moved line stays
/// within a hundredth of a millimetre of the constructed one over the whole
/// packet, so a fold along it puts every point of the paper within two
/// hundredths of the place the construction asks for. If no such line goes
/// through all these corners, the line is refused as [`FoldError::Sliver`].
pub fn resolve_line(packet: &Packet, line: &LineSpec) -> Result<Line2, FoldError> {
    onto_near_corners(&packet.facets, Layers::All, constructed_line(packet, line)?)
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
    let line = numbering_line(&packet.facets, constructed_line(packet, line)?);
    let pieces = cut(&packet.facets, &line);
    Ok(flap_groups(&pieces, &line)
        .into_iter()
        .map(|group| Flap { facets: group.into_iter().map(|piece| pieces[piece].origin).collect() })
        .collect())
}

/// Applies one step. Returns the new packet or the reason the step is impossible.
pub fn fold_step(packet: &Packet, step: &Step) -> Result<Packet, FoldError> {
    match step {
        Step::Crease(spec) => crease(packet, &resolve_line(packet, spec)?),
        Step::Fold { line, direction, flaps } => {
            let Cut { line, pieces, moving } = cut_for(&packet.facets, constructed_line(packet, line)?, flaps)?;
            require_a_fold(&pieces, &moving)?;
            let parts = settle(&packet.facets, pieces, &moving);
            require_few_facets(&parts)?;
            move_parts(packet, parts, &line, *direction)
        }
    }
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
fn crease(packet: &Packet, line: &Line2) -> Result<Packet, FoldError> {
    let pieces = cut(&packet.facets, line);
    require_no_sliver(&packet.facets, &pieces, line)?;
    require_paper_on_both_sides(&pieces)?;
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
/// the line, reverse their order, and put them on top (valley) or at the
/// bottom (mountain).
pub(crate) fn move_parts(
    packet: &Packet,
    parts: Vec<Part>,
    line: &Line2,
    direction: Direction,
) -> Result<Packet, FoldError> {
    let outlines: Vec<ConvexPolygon> = parts.iter().map(|part| part.facet.packet_outline()).collect();
    check_tear(&parts, line)?;
    check_blocked(&parts, &outlines, line, direction)?;
    check_thickness(&parts, &outlines, line, packet.paper.thickness)?;

    let step = packet.steps.len();
    let mirror = Isometry2::reflection(line);
    let (moving, staying): (Vec<Part>, Vec<Part>) = parts.into_iter().partition(|part| part.moving);
    let moved = moving.into_iter().rev().map(|part| {
        let mut facet = part.facet;
        facet.placement = facet.placement.then(&mirror);
        facet.moved_by.push(step);
        facet
    });
    let staying = staying.into_iter().map(|part| part.facet);
    let facets = match direction {
        Direction::Valley => staying.chain(moved).collect(),
        Direction::Mountain => moved.chain(staying).collect(),
    };
    let mut steps = packet.steps.clone();
    steps.push(StepRecord::Fold);
    Ok(Packet { paper: packet.paper, facets, steps })
}

/// Every connection between a moving and a staying facet must lie on the
/// fold line, or the paper would tear.
fn check_tear(parts: &[Part], line: &Line2) -> Result<(), FoldError> {
    let torn = joined_pairs(parts.iter().map(|part| &part.facet.outline)).into_iter().any(|joined| {
        let (lower, upper) = (&parts[joined.lower], &parts[joined.upper]);
        let moving = if lower.moving { lower } else { upper };
        lower.moving != upper.moving && !lies_on(&moving.facet, joined.edge, line)
    });
    if torn { Err(FoldError::WouldTear) } else { Ok(()) }
}

/// A valley fold lifts the flap, so nothing that stays may lie on top of it;
/// a mountain fold lowers it, so nothing that stays may lie below it.
pub(crate) fn check_blocked(
    parts: &[Part],
    outlines: &[ConvexPolygon],
    line: &Line2,
    direction: Direction,
) -> Result<(), FoldError> {
    // The flap lies on the left of the line, so only paper that reaches
    // over the line can lie on it or under it. A fold of all flaps leaves
    // no such paper, and most others leave little.
    let reaches_left = |part: usize| outlines[part].vertices().iter().any(|&v| line.signed_distance(v) > LENGTH_EPS);
    let staying: Vec<usize> = (0..parts.len()).filter(|&s| !parts[s].moving && reaches_left(s)).collect();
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
    for m in (0..parts.len()).filter(|&m| parts[m].moving) {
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
            return Err(FoldError::Blocked { by: parts[*s].origin });
        }
    }
    Ok(())
}

/// Counts the layers that bend at the fold line, where most of them lie on
/// top of each other, and refuses a flap that is too narrow for their bend.
fn check_thickness(
    parts: &[Part],
    outlines: &[ConvexPolygon],
    line: &Line2,
    thickness: Thickness,
) -> Result<(), FoldError> {
    let moving = || parts.iter().zip(outlines).filter(|(part, _)| part.moving).map(|(_, outline)| outline);
    // Each bending layer covers an interval of the line; the bend is as thick
    // as the deepest stack of intervals.
    let mut events: Vec<(f64, i32)> = moving()
        .flat_map(|outline| outline.edges().find(|&(a, b)| line.side(a) == Side::On && line.side(b) == Side::On))
        .flat_map(|(a, b)| {
            let (ta, tb) = (line.param(a), line.param(b));
            [(ta.min(tb), 1), (ta.max(tb), -1)]
        })
        .collect();
    // At equal positions an interval ends before the next begins: touching
    // layers do not stack.
    events.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let layers = events
        .iter()
        .scan(0_i32, |depth, &(_, change)| {
            *depth += change;
            Some(*depth)
        })
        .max()
        .unwrap_or(0);
    let layers = usize::try_from(layers).unwrap_or(0);
    let width = moving()
        .flat_map(|outline| outline.vertices().iter().map(|&v| line.signed_distance(v).abs()))
        .fold(0.0, f64::max);
    if layers > 0 && width < MIN_FLAP_WIDTH_IN_RADII * layers as f64 * thickness.metres() {
        Err(FoldError::TooThick { layers })
    } else {
        Ok(())
    }
}
