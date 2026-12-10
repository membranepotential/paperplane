//! Mirrored folds (decision D19): the partner of a fold across the mirror
//! line of the sheet, a pair of folds as one operation, and the question
//! whether a program is symmetric.
//!
//! Everything is defined on the sheet: the partner of a fold is the fold
//! whose crease on the paper is the mirror image of the first fold's crease.

use paper_geom::{Angle, ConvexPolygon, DVec2, Isometry2, Line2};

use crate::packet::constructed_line;
use crate::split::{Cut, FINEST_DETAIL, cut, cut_for, flap_groups, joined_pairs, numbering_line, settle};
use crate::{
    Bend, Direction, Facet, FlapChoice, FoldError, FoldFailure, FoldProgram, LineSpec, Location, Mark, MirrorLine,
    Packet, PaperPoint, Step, fold_step, preview_step,
};

/// Why a step has no partner.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NoPartner {
    /// The step folds along the mirror line. It is made once.
    #[error("the fold runs along the mirror line")]
    OnMirrorLine,
    /// The crease of the step is its own mirror image: it crosses the mirror
    /// line at a right angle, or it goes through both halves of a sheet that
    /// is folded in half along the mirror line. It is made once.
    #[error("the fold is its own mirror image")]
    OwnMirrorImage,
    /// The packet does not lie symmetric to the mirror line, so the mirror
    /// image of a fold is no fold of this packet. `at` is a place whose
    /// mirror image lies elsewhere than the symmetry puts it: a fold that
    /// was made on one side only.
    #[error("the packet is not symmetric to the mirror line")]
    PacketNotSymmetric { at: Location },
    /// No choice of flaps moves the mirror image of the paper that the step
    /// moves, and nothing else.
    #[error("no flaps hold the mirror image of the paper that the fold moves")]
    NoSuchFlaps,
    /// The mirrored construction does not give the mirror image of the
    /// crease: the step moves paper that the construction of its partner
    /// stands on, as a flap does that reaches over the mirror line onto a
    /// point of the other half.
    #[error("the fold moves paper that its mirror image is built on")]
    NotAMirrorImage,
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
fn packet_symmetry(packet: &Packet, across: &Line2) -> Result<Isometry2, NoPartner> {
    let mirror = Isometry2::reflection(across);
    let image_of = |facet: usize| {
        let Facet { outline, placement, .. } = &packet.facets()[facet];
        let centre = outline.centroid();
        let not_symmetric = NoPartner::PacketNotSymmetric { at: Location { facet, on_sheet: Mark::Point(centre) } };
        let image = packet.facets().iter().find(|other| other.outline.contains(mirror.apply(centre)));
        image
            .map(|image| (placement.apply(centre), placement.inverse().then(&mirror).then(&image.placement)))
            .ok_or(not_symmetric)
    };
    let (_, symmetry) = image_of(0)?;
    for facet in 1..packet.facets().len() {
        let (centre, own) = image_of(facet)?;
        if symmetry.apply(centre).distance(own.apply(centre)) > FINEST_DETAIL
            || symmetry.is_mirrored() != own.is_mirrored()
        {
            let on_sheet = Mark::Point(packet.facets()[facet].outline.centroid());
            return Err(NoPartner::PacketNotSymmetric { at: Location { facet, on_sheet } });
        }
    }
    Ok(symmetry)
}

/// The construction of the mirror image of a line.
fn mirrored(line: &LineSpec, across: &Line2, symmetry: &Isometry2) -> LineSpec {
    let image = |PaperPoint(point): PaperPoint| PaperPoint(across.reflect(point));
    // A reflection of the packet swaps the two sides of a line; the moving
    // side stays the left one if the line is turned round.
    let turned = symmetry.is_mirrored();
    match *line {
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
    }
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
    crate::probe::count();
    let across = mirror.on_paper(packet.paper()).ok_or(NoPartner::NoMirrorLine)?;
    let symmetry = packet_symmetry(packet, &across)?;
    let preview = preview_step(packet, step).map_err(NoPartner::Refused)?;
    match step {
        Step::Crease(spec) => {
            if is_own_image(packet, &symmetry, &preview.line.line)? {
                return Err(NoPartner::OwnMirrorImage);
            }
            Ok(Step::Crease(mirrored(spec, &across, &symmetry)))
        }
        Step::Fold { line: spec, direction, .. } => {
            let moving = preview.moving.iter().map(|piece| piece.outline.clone()).collect();
            let Step::Fold { flaps, .. } = step else { return Err(NoPartner::OwnMirrorImage) };
            let cut = cut_for(packet.facets(), preview.line.constructed, flaps).map_err(NoPartner::Refused)?;
            let crease = crease_of(&cut, *direction);
            let made =
                Made { spec, direction: *direction, line: preview.line.line, moving, crease, after: &preview.after };
            let (line, direction, flaps) = made.partner(packet, &across, &symmetry)?;
            Ok(Step::Fold { line, direction, flaps })
        }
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
    let mut facets = packet.facets().to_vec();
    for earlier in earlier {
        facets = cut_bend(packet, &facets, earlier).map_err(NoPartner::Refused)?.1;
    }
    let (cut, facets) = cut_bend(packet, &facets, bend).map_err(NoPartner::Refused)?;
    let moving = cut.moving.iter().map(|&piece| cut.pieces[piece].facet.outline.clone()).collect();
    let after = packet.with_facets(facets);
    let crease = crease_of(&cut, bend.direction);
    let made = Made { spec: &bend.line, direction: bend.direction, line: cut.line, moving, crease, after: &after };
    let (line, direction, flaps) = made.partner(packet, &across, &symmetry)?;
    Ok(Bend { line, direction, angle: bend.angle, flaps })
}

/// Cuts the facets along a bend, as the shape does it. Returns the cut and
/// the facets after it.
fn cut_bend(packet: &Packet, facets: &[Facet], bend: &Bend) -> Result<(Cut, Vec<Facet>), FoldError> {
    let constructed = constructed_line(&packet.with_facets(facets.to_vec()), &bend.line)?;
    let cut = cut_for(facets, constructed, &bend.flaps)?;
    let after = settle(facets, cut.pieces.clone(), &cut.moving).into_iter().map(|part| part.facet).collect();
    Ok((cut, after))
}

/// True if a line of the packet is its own mirror image. The error if it
/// is the mirror line itself.
fn is_own_image(packet: &Packet, symmetry: &Isometry2, line: &Line2) -> Result<bool, NoPartner> {
    // Two points of the line and their mirror images.
    let size = packet.paper().size;
    let ends = [line.at(0.0), line.at(size.width + size.height)];
    let images = ends.map(|end| symmetry.apply(end));
    if symmetry.is_mirrored() && ends.iter().zip(&images).all(|(end, image)| end.distance(*image) < FINEST_DETAIL) {
        return Err(NoPartner::OnMirrorLine);
    }
    Ok(images.iter().all(|image| line.signed_distance(*image).abs() < FINEST_DETAIL))
}

/// A fold or bend as it was made, to find its partner.
struct Made<'a> {
    spec: &'a LineSpec,
    direction: Direction,
    /// The line it used, on the packet.
    line: Line2,
    /// The paper that it moves, on the sheet.
    moving: Vec<ConvexPolygon>,
    /// The crease that it makes.
    crease: Vec<CreasePiece>,
    /// The packet after it. The flaps of the partner are numbered on it.
    after: &'a Packet,
}

impl Made<'_> {
    /// The line, direction and flaps of the partner.
    fn partner(
        &self,
        packet: &Packet,
        across: &Line2,
        symmetry: &Isometry2,
    ) -> Result<(LineSpec, Direction, FlapChoice), NoPartner> {
        let same_line = is_own_image(packet, symmetry, &self.line)?;
        // The paper that the partner must move, on the sheet.
        let to_image = Isometry2::reflection(across);
        let wanted: Vec<ConvexPolygon> = self.moving.iter().map(|piece| piece.transformed(&to_image)).collect();
        let is_wanted = |outline: &ConvexPolygon| wanted.iter().any(|wanted| wanted.contains(outline.centroid()));
        if same_line && self.moving.iter().all(is_wanted) {
            return Err(NoPartner::OwnMirrorImage);
        }
        let spec = mirrored(self.spec, across, symmetry);
        let direction = match (symmetry.is_mirrored(), self.direction) {
            (true, same) => same,
            (false, Direction::Valley) => Direction::Mountain,
            (false, Direction::Mountain) => Direction::Valley,
        };
        let Ok(constructed) = constructed_line(self.after, &spec) else {
            // The fold of the partner says why its line cannot be built.
            return Ok((spec, direction, FlapChoice::All));
        };
        let numbered = numbering_line(self.after.facets(), constructed).line;
        let pieces = cut(self.after.facets(), &numbered);
        let groups = flap_groups(&pieces, &numbered);
        let mut chosen = Vec::new();
        for (index, group) in groups.iter().enumerate() {
            let wanted = group.iter().filter(|&&piece| is_wanted(&pieces[piece].facet.outline)).count();
            match wanted {
                0 => {}
                all if all == group.len() => chosen.push(index),
                _ => return Err(NoPartner::NoSuchFlaps),
            }
        }
        let flaps = match chosen.len() {
            0 => return Err(NoPartner::NoSuchFlaps),
            all if all == groups.len() => FlapChoice::All,
            _ => FlapChoice::Only(chosen),
        };
        // The construction is read on the packet after the first fold. If
        // that fold moved a point of it, the line lies elsewhere.
        if let Ok(cut) = cut_for(self.after.facets(), constructed, &flaps)
            && !same_crease(&image_of(&self.crease, across), &crease_of(&cut, direction), true)
        {
            return Err(NoPartner::NotAMirrorImage);
        }
        Ok((spec, direction, flaps))
    }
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
    match partner(packet, mirror, step) {
        Ok(partner) => {
            let first = fold_step(packet, step).map_err(PairError::First)?;
            match fold_step(&first, &partner) {
                Ok(after) => Ok(PairFold { partner: Some(partner), after }),
                Err(error) => Err(PairError::Partner { partner: Box::new(partner), error }),
            }
        }
        Err(alone) if alone.needs_none() => {
            let after = fold_step(packet, step).map_err(PairError::First)?;
            Ok(PairFold { partner: None, after })
        }
        Err(NoPartner::Refused(error)) => Err(PairError::First(error)),
        Err(none) => Err(PairError::NoPartner(none)),
    }
}

/// A piece of the crease that a fold or bend makes, on the sheet.
#[derive(Debug, Clone, Copy)]
struct CreasePiece {
    from: DVec2,
    to: DVec2,
    /// True if the crease is a valley as seen on the front of the sheet.
    valley: bool,
}

impl CreasePiece {
    fn distance_to(&self, point: DVec2) -> f64 {
        let along = self.to - self.from;
        let at = ((point - self.from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        point.distance(self.from + along * at)
    }
}

/// The crease of a fold or bend: every edge where paper that it moves is
/// joined to paper that stays.
fn crease_of(cut: &Cut, direction: Direction) -> Vec<CreasePiece> {
    let joined = joined_pairs(cut.pieces.iter().map(|piece| &piece.facet.outline));
    let pieces = joined.into_iter().filter_map(|joined| {
        let lower_moves = cut.moving.contains(&joined.lower);
        if lower_moves == cut.moving.contains(&joined.upper) {
            return None;
        }
        let staying = &cut.pieces[if lower_moves { joined.upper } else { joined.lower }].facet;
        // Paper that lies face down sees the fold from the other side.
        let valley = (direction == Direction::Valley) != staying.placement.is_mirrored();
        Some(CreasePiece { from: joined.edge.0, to: joined.edge.1, valley })
    });
    pieces.collect()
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

/// Pairs up creases with their mirror images. Returns the pairs, the earlier
/// crease first, and the first crease that has no partner and is not its own
/// mirror image. `None` entries are skipped.
fn pair_up(creases: &[Option<Vec<CreasePiece>>], across: &Line2) -> (Vec<(usize, usize)>, Option<usize>) {
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut lone = None;
    for (first, crease) in creases.iter().enumerate() {
        let Some(crease) = crease else { continue };
        if pairs.iter().any(|&(_, partner)| partner == first) {
            continue;
        }
        let image = image_of(crease, across);
        let later = (first + 1..creases.len()).filter(|later| pairs.iter().all(|&(_, partner)| partner != *later));
        let partner =
            { later }.find(|&later| creases[later].as_ref().is_some_and(|other| same_crease(&image, other, true)));
        match partner {
            Some(partner) => pairs.push((first, partner)),
            None if same_crease(&image, crease, false) => {}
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
    let mut packet = Packet::unfolded(program.paper)?;
    let across = program.mirror.on_paper(&program.paper);
    let mut creases: Vec<Option<Vec<CreasePiece>>> = Vec::with_capacity(program.steps.len());
    for (index, step) in program.steps.iter().enumerate() {
        let failure = |error| FoldFailure::Step { step: index, error };
        creases.push(match step {
            Step::Crease(_) => None,
            Step::Fold { line, direction, flaps } => {
                let constructed = constructed_line(&packet, line).map_err(failure)?;
                Some(crease_of(&cut_for(packet.facets(), constructed, flaps).map_err(failure)?, *direction))
            }
        });
        packet = fold_step(&packet, step).map_err(failure)?;
    }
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
    let mut bends: Vec<Option<Vec<CreasePiece>>> = Vec::with_capacity(program.shape.bends.len());
    for bend in &program.shape.bends {
        bends.push(cut_bend(&packet, &facets, bend).ok().map(|(cut, after)| {
            facets = after;
            crease_of(&cut, bend.direction)
        }));
    }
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
