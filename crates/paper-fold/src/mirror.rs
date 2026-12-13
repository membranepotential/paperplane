//! Mirrored folds (decision D19): the partner of a fold across the mirror
//! line of the sheet, a pair of folds as one operation, and the question
//! whether a program is symmetric.
//!
//! Everything is defined on the sheet: the partner of a fold is the fold
//! whose crease on the paper is the mirror image of the first fold's crease.

use paper_geom::{Angle, ConvexPolygon, DVec2, Isometry2, Line2};

use crate::construction::constructed_line;
use crate::cut::{Cut, Part, cut_bend, cut_for, flaps_holding};
use crate::detail::{FINEST_DETAIL, place};
use crate::guide::GuideLine;
use crate::joined::joined_pairs;
use crate::motion::{Ways, directions, halves};
use crate::packet::{CreasePiece, StepRecord};
use crate::paper::Paper;
use crate::program::Motion;
use crate::step::crease_of;
use crate::{
    Bend, Direction, Facet, FlapChoice, FoldError, FoldFailure, FoldProgram, LineSpec, Location, Mark, MirrorLine,
    Packet, PaperPoint, Preview, Step, fold, preview_step,
};

/// Why a step has no partner.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NoPartner {
    /// The crease of the step lies on the mirror line of the sheet. It is
    /// made once.
    #[error("the fold runs along the mirror line")]
    OnMirrorLine,
    /// The crease of the step is its own mirror image: it crosses the mirror
    /// line at a right angle, or it goes through both halves of a sheet that
    /// is folded in half along the mirror line. It is made once.
    #[error("the fold is its own mirror image")]
    OwnMirrorImage,
    /// The packet does not lie symmetric to the mirror line, so the mirror
    /// image of a fold is no fold of this packet: an earlier fold has no
    /// partner and is not its own mirror image, judged on the sheet as
    /// [`symmetry`] judges it. `at` is a stretch of that fold's crease.
    #[error("the packet is not symmetric to the mirror line")]
    PacketNotSymmetric { at: Location },
    /// No choice of flaps moves the mirror image of the paper that the step
    /// moves, and nothing else.
    #[error("no flaps hold the mirror image of the paper that the fold moves")]
    NoSuchFlaps,
    /// No fold on the packet as the step leaves it makes the mirror image of
    /// the step's crease: neither the mirrored construction nor a fold
    /// through that image, either way. The step moved paper that the image
    /// crosses, so that one fold would crease it the other way or elsewhere,
    /// as a flap does that reaches over the mirror line.
    #[error("no single fold makes the mirror image of the fold's crease")]
    NotAMirrorImage,
    /// The search found no fold that makes the mirror image of the step's
    /// crease, but it did not see the crease of every fold it tried: where
    /// the cut is refused or a tip opens in more than one way, only folding
    /// shows the crease, and the search folds no more than the partner it
    /// chose. So one fold may still make the image.
    #[error("the search found no single fold that makes the mirror image of the fold's crease")]
    NoneFound,
    /// The two points of the mirror line coincide.
    #[error("the mirror line is no line")]
    NoMirrorLine,
    /// The step itself is refused.
    #[error("the fold is refused: {0}")]
    Refused(FoldError),
}

impl NoPartner {
    /// True if the step is symmetric alone and needs no partner.
    pub fn needs_none(&self) -> bool {
        matches!(self, NoPartner::OnMirrorLine | NoPartner::OwnMirrorImage)
    }
}

/// How the packet maps onto itself when the sheet is mirrored: a facet
/// placed by `p` has its mirror image placed by "mirror, then `p`, then
/// this". It is a reflection of the packet while the paper lies open across
/// the mirror line, and the identity while it is folded in half along it.
///
/// Whether the packet is symmetric at all is judged on the sheet, by the
/// creases of its folds, with the rule of [`symmetry`]: each crease has a
/// partner or is its own mirror image (D19). So a packet is symmetric
/// exactly when the program that folded it is. A comparison of the facets
/// on the packet would judge otherwise: a fold line moved onto a corner
/// (D7) can leave the two halves some micrometres apart, where their
/// creases on the sheet are mirror images. The error names a place on the
/// first crease that has no partner. The map is read off the first facet
/// and the facet that holds its mirror image.
pub(crate) fn packet_symmetry(packet: &Packet, across: &Line2) -> Result<Isometry2, NoPartner> {
    let creases: Vec<Option<(Motion, &[CreasePiece])>> = packet.fold_creases().collect();
    if let (_, Some(lone)) = pair_up(&creases, across) {
        let longest = creases[lone]
            .map(|(_, crease)| crease)
            .unwrap_or_default()
            .iter()
            .max_by(|a, b| a.from.distance(a.to).total_cmp(&b.from.distance(b.to)));
        let on_sheet = longest
            .map_or(Mark::Point(packet.facets()[0].outline.centroid()), |piece| Mark::Segment(piece.from, piece.to));
        return Err(NoPartner::PacketNotSymmetric { at: Location::of(packet, on_sheet) });
    }
    let mirror = Isometry2::reflection(across);
    let first = &packet.facets()[0];
    let image = Location::of(packet, Mark::Point(mirror.apply(first.outline.centroid()))).facet;
    Ok(first.placement.inverse().then(&mirror).then(&packet.facets()[image].placement))
}

/// The construction of the mirror image of a line. `None` if two points
/// that the construction keeps apart become one in the mirror.
pub(crate) fn mirrored(line: &LineSpec, across: &Line2, symmetry: &Isometry2) -> Option<LineSpec> {
    let image = |PaperPoint(point): PaperPoint| PaperPoint(across.reflect(point));
    // A reflection of the packet swaps the two sides of a line; the moving
    // side stays the left one if the line is turned round.
    let turned = symmetry.is_mirrored();
    Some(match *line {
        LineSpec::Through(from, to) if turned => LineSpec::Through(image(to), image(from)),
        LineSpec::Through(from, to) => LineSpec::Through(image(from), image(to)),
        LineSpec::PointOnto { moving, target } => LineSpec::PointOnto { moving: image(moving), target: image(target) },
        LineSpec::EdgeOnto { moving, target } => LineSpec::EdgeOnto {
            moving: (image(moving.0), image(moving.1)),
            target: (image(target.0), image(target.1)),
        },
        LineSpec::Free { point, direction } => {
            let along = symmetry.apply_dir(DVec2::from_angle(direction.radians()));
            let along = if turned { -along } else { along };
            LineSpec::Free { point: symmetry.apply(point), direction: Angle::from_radians(along.to_angle()) }
        }
        // The moving side follows from the moving features (and, for a
        // line onto itself alone, from the end that stays), which the
        // mirror carries along.
        LineSpec::Aligned { pair, lands } => LineSpec::Aligned { pair: pair.mapped(image)?, lands: image(lands) },
    })
}

/// The partner of a step: the step whose crease on the paper is the mirror
/// image of this step's crease across the mirror line.
///
/// `packet` is the packet before the step, which must lie symmetric to the
/// mirror line. The partner is a step for the packet **after** the step.
/// - While the paper lies open across the mirror line, the partner folds
///   along the mirrored line in the same direction.
/// - While the paper is folded in half along the mirror line, the halves
///   lie on each other. The partner folds along the same line, through the
///   flaps of the other half, in the opposite direction.
///
/// The partner is not tried: [`fold_pair`] does that.
pub fn partner(packet: &Packet, mirror: &MirrorLine, step: &Step) -> Result<Step, NoPartner> {
    search(packet, mirror, step)?.partner
}

/// A step that was made, and the result of the search for its partner.
struct Search {
    /// What the step did, with the packet after it.
    preview: Preview,
    /// The mirror image of the step's crease on the sheet, which its
    /// partner must make. Empty for a crease step.
    image: Vec<CreasePiece>,
    /// The partner, or why the step has none.
    partner: Result<Step, NoPartner>,
}

/// Makes a step and looks for its partner, see [`partner`]. The error if
/// the packet is not symmetric or the step is refused: then nothing is made.
fn search(packet: &Packet, mirror: &MirrorLine, step: &Step) -> Result<Search, NoPartner> {
    crate::probe::count();
    let across = mirror.on_paper(packet.paper()).ok_or(NoPartner::NoMirrorLine)?;
    let symmetry = packet_symmetry(packet, &across)?;
    let preview = preview_step(packet, step).map_err(NoPartner::Refused)?;
    let crease = preview.after.fold_creases().last().flatten().map(|(_, crease)| crease).unwrap_or_default();
    let image = if Motion::of(step).is_some() { image_of(crease, &across) } else { Vec::new() };
    let partner = match Motion::of(step) {
        None => match alone(&guides_of_last_step(&preview.after), &across) {
            Some(alone) => Err(alone.into()),
            None => mirrored(step.line(), &across, &symmetry).map(Step::Crease).ok_or(NoPartner::NotAMirrorImage),
        },
        Some((motion, _)) => {
            let moving = preview.moving.iter().map(|piece| piece.outline.clone()).collect();
            let guides = GuideLine::all(&preview.after);
            let (paper, after) = (preview.after.paper(), preview.after.facets());
            let spine = step.spine().map(|PaperPoint(point)| point);
            let made = Made { spec: step.line(), motion, spine, moving, crease, paper, after, guides: &guides };
            made.partner(&across, &symmetry).map(|(line, motion, flaps)| match motion.step(line, flaps) {
                Step::Reverse { line, way, flaps, .. } => {
                    Step::Reverse { line, way, flaps, spine: made.partner_spine(&across).map(PaperPoint) }
                }
                step => step,
            })
        }
    };
    Ok(Search { preview, image, partner })
}

/// The guide lines that the last step of a packet left, as a crease on the
/// sheet. Empty if that step was a fold.
fn guides_of_last_step(packet: &Packet) -> Vec<CreasePiece> {
    match packet.steps().last() {
        Some(StepRecord::Crease { guides }) => {
            guides.iter().map(|&(from, to)| CreasePiece { from, to, valley: true }).collect()
        }
        Some(StepRecord::Fold { .. }) | None => Vec::new(),
    }
}

/// The partner of a bend of the shape, as [`partner`] gives it for a step.
///
/// `packet` is the folded packet, and `bend` a bend that comes after the
/// bends of `earlier`. The partner comes right after `bend`, and has the
/// same angle.
pub fn partner_bend(packet: &Packet, mirror: &MirrorLine, earlier: &[Bend], bend: &Bend) -> Result<Bend, NoPartner> {
    crate::probe::count();
    let across = mirror.on_paper(packet.paper()).ok_or(NoPartner::NoMirrorLine)?;
    let symmetry = packet_symmetry(packet, &across)?;
    let paper = packet.paper();
    let mut facets = packet.facets().to_vec();
    for earlier in earlier {
        facets = facets_of(cut_bend(paper, &facets, earlier).map_err(NoPartner::Refused)?.1);
    }
    let (cut, parts) = cut_bend(paper, &facets, bend).map_err(NoPartner::Refused)?;
    let moving = cut.moving.iter().map(|&piece| cut.pieces[piece].facet.outline.clone()).collect();
    let after = facets_of(parts);
    let motion = Motion::Fold(bend.direction);
    let crease = crease_of_cut(&cut, motion, None).unwrap_or_default();
    let made =
        Made { spec: &bend.line, motion, spine: None, moving, crease: &crease, paper, after: &after, guides: &[] };
    let (line, partner, flaps) = made.partner(&across, &symmetry)?;
    let direction = match partner {
        Motion::Fold(direction) | Motion::Tuck(direction) => direction,
        Motion::Reverse(_) => bend.direction,
    };
    Ok(Bend { line, direction, angle: bend.angle, flaps })
}

/// The facets of the parts after a cut.
fn facets_of(parts: Vec<Part>) -> Vec<Facet> {
    parts.into_iter().map(|part| part.facet).collect()
}

/// Why a crease is symmetric alone and needs no partner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alone {
    /// It lies on the mirror line.
    OnMirrorLine,
    /// It is its own mirror image and leaves the mirror line.
    OwnMirrorImage,
}

impl From<Alone> for NoPartner {
    fn from(alone: Alone) -> Self {
        match alone {
            Alone::OnMirrorLine => NoPartner::OnMirrorLine,
            Alone::OwnMirrorImage => NoPartner::OwnMirrorImage,
        }
    }
}

/// Tells whether a crease on the sheet is symmetric alone: it is its own
/// mirror image, folded either way. This is the one rule for "needs no
/// partner": the search for a partner and [`symmetry`] both ask it, so
/// they cannot disagree.
///
/// It is decided on the sheet, as D19 defines mirrored folds. A line that
/// is the mirror line of the packet can still crease one flap only, whose
/// mirror image is another flap.
fn alone(crease: &[CreasePiece], across: &Line2) -> Option<Alone> {
    if !same_crease(&image_of(crease, across), crease, false) {
        return None;
    }
    let on_line = |point: DVec2| across.signed_distance(point).abs() < FINEST_DETAIL;
    let along = !crease.is_empty() && crease.iter().all(|piece| on_line(piece.from) && on_line(piece.to));
    Some(if along { Alone::OnMirrorLine } else { Alone::OwnMirrorImage })
}

/// A fold or bend as it was made, to find its partner.
struct Made<'a> {
    spec: &'a LineSpec,
    motion: Motion,
    /// The point of the sheet by which a reverse fold names its spine.
    spine: Option<DVec2>,
    /// The paper that it moves, on the sheet.
    moving: Vec<ConvexPolygon>,
    /// The crease that it makes.
    crease: &'a [CreasePiece],
    paper: &'a Paper,
    /// The facets after it. The flaps of the partner are numbered on them.
    after: &'a [Facet],
    /// The guide lines that the partner's line must keep clear of: those of
    /// `after` for a fold, none for a bend (D71).
    guides: &'a [GuideLine],
}

impl Made<'_> {
    /// The point by which the partner names its spine: the mirror image
    /// of the point of this fold.
    fn partner_spine(&self, across: &Line2) -> Option<DVec2> {
        self.spine.map(|point| Isometry2::reflection(across).apply(point))
    }

    /// The line, motion and flaps of the partner.
    fn partner(&self, across: &Line2, symmetry: &Isometry2) -> Result<(LineSpec, Motion, FlapChoice), NoPartner> {
        if let Some(alone) = alone(self.crease, across) {
            return Err(alone.into());
        }
        // The paper that the partner must move, on the sheet.
        let to_image = Isometry2::reflection(across);
        let wanted: Vec<ConvexPolygon> = self.moving.iter().map(|piece| piece.transformed(&to_image)).collect();
        let is_wanted = |outline: &ConvexPolygon| wanted.iter().any(|wanted| wanted.contains(outline.centroid()));
        let spec = mirrored(self.spec, across, symmetry);
        // A reflection of the packet shows the partner from the same side of
        // the paper; the identity, on a packet folded in half, from the other.
        let motion = if symmetry.is_mirrored() { self.motion } else { self.motion.turned_over() };
        let image = image_of(self.crease, across);
        // The partner makes the mirror image of the crease (D19), on the
        // paper as the first fold leaves it. The mirrored construction names
        // its line while the first fold leaves the construction's points and
        // lines where their images were; where it moved them, the mirrored
        // construction names another line or none, and the line through two
        // points of the mirrored crease is the partner's. Where the first
        // fold turned the partner's paper over, the partner is made the other
        // way on the packet, so that its crease is a valley where the first
        // one is.
        //
        // The flaps along the line of `spec` made by `motion`, and whether
        // its crease was read and is the mirrored one. A crease that cannot
        // be read here (the cut is refused, or a tip opens in no single way)
        // is left to the fold of the partner, which says why, if the image
        // lies on its line: a crease lies on the line of its fold, so a line
        // that leaves the image is not the partner's (fuzz seed 8, a reverse
        // fold whose mirrored construction names another line). Each of the
        // two lines may have been moved onto a corner by up to
        // `FINEST_DETAIL` (D7).
        let image_ends: Vec<DVec2> = image
            .iter()
            .flat_map(|piece| [piece.from, piece.to])
            .filter_map(|end| place(self.after, PaperPoint(end)).ok())
            .collect();
        let along = |spec: &LineSpec, motion: Motion| -> Result<(FlapChoice, bool), NoPartner> {
            let constructed = constructed_line(self.paper, self.after, spec).map_err(NoPartner::Refused)?;
            let flaps = flaps_holding(self.after, constructed, is_wanted).ok_or(NoPartner::NoSuchFlaps)?;
            let crease = cut_for(self.after, self.guides, constructed, &flaps)
                .ok()
                .and_then(|cut| crease_of_cut(&cut, motion, self.partner_spine(across)));
            let on_line = |&end: &DVec2| constructed.signed_distance(end).abs() < 2.0 * FINEST_DETAIL;
            match crease {
                Some(crease) if !same_crease(&image, &crease, true) => Err(NoPartner::NotAMirrorImage),
                None if !image_ends.iter().all(on_line) => Err(NoPartner::NotAMirrorImage),
                crease => Ok((flaps, crease.is_some())),
            }
        };
        let refused = match spec.map(|spec| (spec, along(&spec, motion))) {
            Some((spec, Ok((flaps, _)))) => return Ok((spec, motion, flaps)),
            Some((spec, Err(refused))) => Some((spec, refused)),
            None => None,
        };
        let through = farthest_points(&image, self.after)
            .map(|(from, to)| [LineSpec::Through(from, to), LineSpec::Through(to, from)])
            .into_iter()
            .flatten();
        // Whether a fold was skipped because its crease could not be read:
        // then the search cannot tell that no fold makes the image.
        let mut unread = false;
        for spec in spec.into_iter().chain(through) {
            for motion in [motion, motion.turned_over()] {
                match along(&spec, motion) {
                    Ok((flaps, true)) => return Ok((spec, motion, flaps)),
                    Ok((_, false)) => unread = true,
                    Err(_) => {}
                }
            }
        }
        match refused {
            // The fold of the partner says why its line cannot be built.
            Some((spec, NoPartner::Refused(_))) => Ok((spec, motion, FlapChoice::All)),
            _ if unread => Err(NoPartner::NoneFound),
            Some((_, refused)) => Err(refused),
            None => Err(NoPartner::NotAMirrorImage),
        }
    }
}

/// The two ends of the pieces of a crease that lie farthest apart on the
/// packet of `facets`, as points of the paper: the line through them is
/// the crease's line on that packet. Ends far apart on the sheet can lie on
/// each other in the packet, where a fold across laid one half onto the
/// other. `None` if no two ends lie apart there.
fn farthest_points(crease: &[CreasePiece], facets: &[Facet]) -> Option<(PaperPoint, PaperPoint)> {
    let ends: Vec<(PaperPoint, DVec2)> = crease
        .iter()
        .flat_map(|piece| [piece.from, piece.to])
        .filter_map(|end| place(facets, PaperPoint(end)).ok().map(|placed| (PaperPoint(end), placed)))
        .collect();
    let pairs =
        ends.iter().enumerate().flat_map(|(index, one)| ends[index + 1..].iter().map(move |other| (one, other)));
    let apart = |(one, other): &(&(PaperPoint, DVec2), &(PaperPoint, DVec2))| one.1.distance(other.1);
    let (one, other) = pairs.max_by(|a, b| apart(a).total_cmp(&apart(b)))?;
    (one.1.distance(other.1) > FINEST_DETAIL).then_some((one.0, other.0))
}

/// A step folded together with its partner.
#[derive(Debug, Clone, PartialEq)]
pub struct PairFold {
    /// The partner, which was folded after the step. `None` if the step
    /// needs none, see [`NoPartner::needs_none`]: it was folded alone.
    pub partner: Option<Step>,
    /// The packet after both folds.
    pub after: Packet,
}

/// Why a pair of folds is refused. Neither fold is made.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PairError {
    /// The step itself is refused.
    #[error("the fold is refused: {0}")]
    First(FoldError),
    /// The step has no partner, and is not symmetric alone.
    #[error("the fold has no partner: {0}")]
    NoPartner(NoPartner),
    /// The step can be folded, its partner cannot.
    #[error("the partner of the fold is refused: {error}")]
    Partner { partner: Box<Step>, error: FoldError },
}

/// Folds a step and then its partner across the mirror line, see
/// [`partner`]. Makes both folds or neither. A step that is symmetric alone
/// is folded alone.
pub fn fold_pair(packet: &Packet, mirror: &MirrorLine, step: &Step) -> Result<PairFold, PairError> {
    Ok(match fold_with_partner(packet, mirror, step)? {
        Paired::Both { partner, .. } => {
            let (partner, preview) = *partner;
            PairFold { partner: Some(partner), after: preview.after }
        }
        Paired::Alone { first, .. } => PairFold { partner: None, after: first.after },
    })
}

/// A step folded with its partner, or alone because it needs none, with
/// what each fold did. The moves of a program (D130) keep the previews.
pub(crate) enum Paired {
    Both { first: Preview, partner: Box<(Step, Preview)> },
    Alone { first: Preview, why: NoPartner },
}

/// [`fold_pair`] with the previews of both folds and the reason why a step
/// is folded alone.
pub(crate) fn fold_with_partner(packet: &Packet, mirror: &MirrorLine, step: &Step) -> Result<Paired, PairError> {
    let Search { preview: first, image, partner } = search(packet, mirror, step).map_err(|none| match none {
        NoPartner::Refused(error) => PairError::First(error),
        none => PairError::NoPartner(none),
    })?;
    match partner {
        Ok(partner) => match preview_step(&first.after, &partner) {
            // Where the search could not foresee the crease (a tip that opens
            // in more than one way), the fold made shows whether it is the
            // mirror image.
            Ok(made)
                if !image.is_empty()
                    && made
                        .after
                        .fold_creases()
                        .last()
                        .flatten()
                        .is_some_and(|(_, crease)| !same_crease(&image, crease, true)) =>
            {
                Err(PairError::NoPartner(NoPartner::NoneFound))
            }
            Ok(made) => Ok(Paired::Both { first, partner: Box::new((partner, made)) }),
            Err(error) => Err(PairError::Partner { partner: Box::new(partner), error }),
        },
        Err(why) if why.needs_none() => Ok(Paired::Alone { first, why }),
        Err(none) => Err(PairError::NoPartner(none)),
    }
}

/// The crease of a cut along the line of a fold or bend that moves its
/// paper by `motion`. `None` if the paper cannot move so: the moved paper
/// of a reverse fold does not open at the spine that `spine` names, or at
/// one place without a name. Also `None` if the tip of a reverse fold can
/// open in several ways: only the fold itself tells which of them it takes.
fn crease_of_cut(cut: &Cut, motion: Motion, spine: Option<DVec2>) -> Option<Vec<CreasePiece>> {
    let pieces: Vec<(&Facet, bool)> =
        cut.pieces.iter().enumerate().map(|(index, piece)| (&piece.facet, cut.moving.contains(&index))).collect();
    let joined = joined_pairs(pieces.iter().map(|(facet, _)| &facet.outline));
    let Ways::One(halves) = halves(&pieces, &joined, &cut.line, motion, spine).ok()? else { return None };
    let turns = directions(&halves, pieces.len());
    let turns: Vec<(&Facet, Option<Direction>)> =
        pieces.iter().zip(turns).map(|(&(facet, _), turn)| (facet, turn)).collect();
    Some(crease_of(&turns, &joined))
}

/// True if two creases cover the same stretches of the sheet. The pieces of
/// one crease do not overlap, so they cover the same stretches if every
/// piece of one begins, ends and has its middle on the other, and both are
/// equally long. With `same_side`, the pieces that lie on each other must
/// also be folded the same way.
fn same_crease(a: &[CreasePiece], b: &[CreasePiece], same_side: bool) -> bool {
    let lies_on = |piece: &CreasePiece, others: &[CreasePiece]| {
        [piece.from, (piece.from + piece.to) / 2.0, piece.to].iter().all(|&point| {
            others
                .iter()
                .any(|other| (!same_side || other.valley == piece.valley) && other.distance_to(point) < FINEST_DETAIL)
        })
    };
    let length = |pieces: &[CreasePiece]| pieces.iter().map(|piece| piece.from.distance(piece.to)).sum::<f64>();
    a.iter().all(|piece| lies_on(piece, b))
        && b.iter().all(|piece| lies_on(piece, a))
        && (length(a) - length(b)).abs() < FINEST_DETAIL * (a.len() + b.len()) as f64
}

/// The mirror image of a crease.
fn image_of(crease: &[CreasePiece], across: &Line2) -> Vec<CreasePiece> {
    let mirrored =
        |piece: &CreasePiece| CreasePiece { from: across.reflect(piece.from), to: across.reflect(piece.to), ..*piece };
    crease.iter().map(mirrored).collect()
}

/// Pairs up creases with their mirror images, made by the same kind of
/// move (D45). Returns the pairs, the earlier crease first, and the first
/// crease that has no partner and is not its own mirror image. `None`
/// entries are skipped.
fn pair_up(creases: &[Option<(Motion, &[CreasePiece])>], across: &Line2) -> (Vec<(usize, usize)>, Option<usize>) {
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut lone = None;
    for (first, made) in creases.iter().enumerate() {
        let Some((motion, crease)) = *made else { continue };
        if pairs.iter().any(|&(_, partner)| partner == first) {
            continue;
        }
        let image = image_of(crease, across);
        let later = (first + 1..creases.len()).filter(|later| pairs.iter().all(|&(_, partner)| partner != *later));
        let partner = { later }.find(|&later| {
            creases[later].is_some_and(|(kind, other)| kind.same_kind(motion) && same_crease(&image, other, true))
        });
        match partner {
            Some(partner) => pairs.push((first, partner)),
            None if alone(crease, across).is_some() => {}
            None => lone = lone.or(Some(first)),
        }
    }
    (pairs, lone)
}

/// The first thing that keeps a program from being symmetric.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asymmetry {
    /// The fold of this step has no partner, and its crease is not its own
    /// mirror image.
    Step { step: usize },
    /// The folds of these two steps are partners, but the shape opens them
    /// to different angles, or only one of them.
    Hinges { step: usize, partner: usize },
    /// This bend has no partner with the same angle, and its crease is not
    /// its own mirror image.
    Bend { bend: usize },
}

/// How a program lies to its mirror line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symmetry {
    /// The fold steps that are partners, the earlier step first. The shape
    /// of a symmetric plane opens the two hinges of a pair to one angle.
    pub pairs: Vec<(usize, usize)>,
    /// The bends that are partners, the earlier bend first.
    pub bend_pairs: Vec<(usize, usize)>,
    /// `None` if the program is symmetric.
    pub broken: Option<Asymmetry>,
}

impl Symmetry {
    pub fn is_symmetric(&self) -> bool {
        self.broken.is_none()
    }

    /// The step whose fold is the partner of the fold of `step`.
    pub fn partner_of(&self, step: usize) -> Option<usize> {
        self.pairs.iter().find_map(|&(a, b)| {
            if a == step {
                Some(b)
            } else if b == step {
                Some(a)
            } else {
                None
            }
        })
    }
}

/// Tells whether a program is symmetric to its mirror line, on the sheet:
/// - every fold has a partner, a fold whose crease is the mirror image of
///   its own and is folded the same way as seen on the sheet, or its crease
///   is its own mirror image;
/// - the shape opens the two folds of a pair to the same angle;
/// - every bend has a partner with the same angle in the same sense.
///
/// Crease steps leave guide lines only and are not judged, nor is the axis
/// of the plane. Returns the reason if the program cannot be folded.
pub fn symmetry(program: &FoldProgram) -> Result<Symmetry, FoldFailure> {
    crate::probe::count();
    let packet = fold(program)?;
    let across = program.mirror.on_paper(&program.paper);
    let creases: Vec<Option<(Motion, &[CreasePiece])>> = packet.fold_creases().collect();
    let Some(across) = across else {
        // Without a mirror line, the first fold already has no partner.
        let first = creases.iter().position(Option::is_some);
        let broken = first.map(|step| Asymmetry::Step { step });
        return Ok(Symmetry { pairs: Vec::new(), bend_pairs: Vec::new(), broken });
    };
    let (pairs, lone_step) = pair_up(&creases, &across);

    let angle_of = |step: usize| program.shape.hinges.iter().find(|hinge| hinge.step == step).map(|hinge| hinge.angle);
    let same = |a: Option<Angle>, b: Option<Angle>| match (a, b) {
        (Some(a), Some(b)) => (a.radians() - b.radians()).abs() < ANGLE_EPS,
        (None, None) => true,
        _ => false,
    };
    let uneven = pairs.iter().find(|&&(step, partner)| !same(angle_of(step), angle_of(partner)));

    // The bends cut the packet one after the other, as the shape does it.
    // A bend that cannot be cut has no crease to compare.
    let mut facets = packet.facets().to_vec();
    let mut bends: Vec<Option<(Motion, Vec<CreasePiece>)>> = Vec::with_capacity(program.shape.bends.len());
    for bend in &program.shape.bends {
        let motion = Motion::Fold(bend.direction);
        bends.push(cut_bend(packet.paper(), &facets, bend).ok().map(|(cut, parts)| {
            facets = facets_of(parts);
            (motion, crease_of_cut(&cut, motion, None).unwrap_or_default())
        }));
    }
    let bends: Vec<Option<(Motion, &[CreasePiece])>> =
        bends.iter().map(|bend| bend.as_ref().map(|(motion, crease)| (*motion, crease.as_slice()))).collect();
    let (bend_pairs, lone_bend) = pair_up(&bends, &across);
    let bend_angle = |bend: usize| Some(program.shape.bends[bend].angle);
    let uneven_bend = bend_pairs.iter().find(|&&(bend, partner)| !same(bend_angle(bend), bend_angle(partner)));
    let uncut = bends.iter().position(Option::is_none);

    let broken = lone_step
        .map(|step| Asymmetry::Step { step })
        .or(uneven.map(|&(step, partner)| Asymmetry::Hinges { step, partner }))
        .or(lone_bend.or(uncut).or(uneven_bend.map(|&(bend, _)| bend)).map(|bend| Asymmetry::Bend { bend }));
    Ok(Symmetry { pairs, bend_pairs, broken })
}

/// Two angles of a shape count as equal up to this, in radians.
const ANGLE_EPS: f64 = 1e-9;
