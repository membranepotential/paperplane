//! Moves (D130, `docs/folding/moves.md`): what the player makes in one act.
//! A move stores what generates its steps, never the steps: a mirrored move
//! stores the unit of one side, a squash stores the arguments of
//! [`crate::squash`]. The engine derives the steps each time it folds the
//! move, with the functions it has (`fold_step`, the partner of D19,
//! `squash`). So a move cannot contradict itself, and the number of steps
//! it makes follows from the move alone.
//!
//! `FoldProgram` still stores a flat list of steps. The functions here take
//! the paper, the mirror line and a list of moves, so that they can be
//! built and tested before the program holds moves.

mod regroup;
#[cfg(test)]
mod tests;

use std::ops::Range;

pub use regroup::{regrouped, ungrouped};

use crate::mirror::{Paired, fold_with_partner};
use crate::squash::squash_with;
use crate::{
    Direction, FlapChoice, FoldError, LineSpec, MirrorLine, Packet, PairError, Paper, PaperError, PaperPoint, Preview,
    SquashError, Step, StepRefused, partner, preview_step,
};

/// What the player makes in one act (D130).
#[derive(Debug, Clone, PartialEq)]
pub enum Move {
    /// The unit, made once.
    Single(Unit),
    /// The unit, and its mirror image across the program's mirror line.
    /// Every step of the unit is followed by its partner (D19).
    Mirrored(Unit),
}

/// What a move makes on one side of the mirror line.
#[derive(Debug, Clone, PartialEq)]
pub enum Unit {
    /// One step of the engine: a crease, a fold, a tuck or a reverse fold.
    Step(Step),
    /// A squash fold (D109): two steps that the engine builds from the hinge.
    Squash(Squash),
}

/// What generates a squash fold: the arguments of [`crate::squash`], and
/// nothing else. Every combination of values is a request that `squash`
/// answers, so the fields are public, as those of [`Step`] are.
#[derive(Debug, Clone, PartialEq)]
pub struct Squash {
    /// The hinge. The flap is the paper of the chosen flaps on its left.
    pub hinge: LineSpec,
    /// Which side of the flap is laid over the hinge: valley the upper,
    /// mountain the lower.
    pub direction: Direction,
    pub flaps: FlapChoice,
    /// Names the spine by a point of the paper on it, where the flap can
    /// open at more than one fold (D110).
    pub spine: Option<PaperPoint>,
}

impl Unit {
    /// 1 for a step, 2 for a squash.
    pub fn step_count(&self) -> usize {
        match self {
            Unit::Step(_) => 1,
            Unit::Squash(_) => 2,
        }
    }
}

impl Move {
    /// The steps of the unit for a single move, twice as many for a
    /// mirrored one: 1, 2 or 4. It follows from the move alone, so step
    /// numbers can be counted without folding (D130).
    pub fn step_count(&self) -> usize {
        match self {
            Move::Single(unit) => unit.step_count(),
            Move::Mirrored(unit) => 2 * unit.step_count(),
        }
    }

    pub fn unit(&self) -> &Unit {
        match self {
            Move::Single(unit) | Move::Mirrored(unit) => unit,
        }
    }

    pub fn is_mirrored(&self) -> bool {
        matches!(self, Move::Mirrored(_))
    }
}

/// The number of steps that a list of moves derives.
pub fn total_steps(moves: &[Move]) -> usize {
    moves.iter().map(Move::step_count).sum()
}

/// The step numbers of the move at position `at`: the positions of its
/// steps among the derived steps of the whole list.
pub fn steps_of(moves: &[Move], at: usize) -> Option<Range<usize>> {
    let start = total_steps(moves.get(..at)?);
    Some(start..start + moves.get(at)?.step_count())
}

/// The position of the move that makes the step with this number.
pub fn move_of(moves: &[Move], step: usize) -> Option<usize> {
    let mut end = 0;
    moves.iter().position(|mv| {
        end += mv.step_count();
        step < end
    })
}

/// One step folded alone, or with its partner, as a move folds it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Folded {
    pub first: (Step, Preview),
    pub partner: Option<(Step, Preview)>,
}

impl Folded {
    /// The step folded once.
    pub fn alone(packet: &Packet, step: &Step) -> Result<Folded, FoldError> {
        Ok(Folded { first: (step.clone(), preview_step(packet, step)?), partner: None })
    }

    /// The step and its partner. A step that needs no partner refuses a
    /// mirrored move with the reason (D130: the step count of a move
    /// follows from the move, never from the paper).
    pub fn paired(packet: &Packet, mirror: &MirrorLine, step: &Step) -> Result<Folded, PairError> {
        match fold_with_partner(packet, mirror, step)? {
            Paired::Both { first, partner } => Ok(Folded { first: (step.clone(), first), partner: Some(*partner) }),
            Paired::Alone { why, .. } => Err(PairError::NoPartner(why)),
        }
    }

    /// The packet after the step, and after its partner if there is one.
    pub fn after(&self) -> &Packet {
        &self.partner.as_ref().unwrap_or(&self.first).1.after
    }

    fn into_steps(self) -> impl Iterator<Item = (Step, Preview)> {
        std::iter::once(self.first).chain(self.partner)
    }
}

/// A move as it was folded: its derived steps, what each did, and the
/// packet after it. It holds `mv.step_count()` steps, at least one.
#[derive(Debug, Clone, PartialEq)]
pub struct MoveFold {
    steps: Vec<Step>,
    previews: Vec<Preview>,
}

impl MoveFold {
    /// `made` is never empty: every unit makes a step.
    fn new(made: impl IntoIterator<Item = Folded>) -> MoveFold {
        let (steps, previews) = made.into_iter().flat_map(Folded::into_steps).unzip();
        MoveFold { steps, previews }
    }

    /// The steps the move made, in the order they were folded.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// What each step did: its line, its flaps, the paper it moved, the
    /// packet after it. One per step.
    pub fn previews(&self) -> &[Preview] {
        &self.previews
    }

    /// The packet after the whole move.
    pub fn after(&self) -> &Packet {
        // Never empty, see `new`.
        &self.previews[self.previews.len() - 1].after
    }

    /// The steps with the packet after each.
    pub(crate) fn into_parts(self) -> (Vec<Step>, Vec<Preview>) {
        (self.steps, self.previews)
    }
}

/// Why a move cannot be made: one variant per kind of move. A refused move
/// folds nothing.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MoveError {
    /// `Single(Step)`: the step is refused.
    #[error("{0}")]
    Step(FoldError),
    /// `Mirrored(Step)`: the step is refused, has no partner, needs none,
    /// or its partner is refused.
    #[error("{0}")]
    Pair(PairError),
    /// `Single(Squash)`: the flap, the reverse fold or the fold over the hinge.
    #[error("{0}")]
    Squash(SquashError),
    /// `Mirrored(Squash)`: the same places; a step is refused as a pair.
    #[error("{0}")]
    SquashPair(SquashError<PairError>),
}

impl MoveError {
    /// Which step of the move is refused, counted from 0 within the move.
    pub fn step(&self) -> usize {
        let in_pair = |error: &PairError| usize::from(matches!(error, PairError::Partner { .. }));
        let in_squash = |refused: &StepRefused<PairError>| match refused {
            StepRefused::Refused { error, .. } => in_pair(error),
            StepRefused::NoSuchFlaps => 0,
        };
        match self {
            MoveError::Step(_) => 0,
            MoveError::Pair(error) => in_pair(error),
            MoveError::Squash(SquashError::Flap(_) | SquashError::Open(_)) => 0,
            MoveError::Squash(SquashError::Flatten { .. }) => 1,
            MoveError::SquashPair(SquashError::Flap(_)) => 0,
            MoveError::SquashPair(SquashError::Open(refused)) => in_squash(refused),
            MoveError::SquashPair(SquashError::Flatten { refused, .. }) => 2 + in_squash(refused),
        }
    }
}

/// Folds one move on a packet. Makes all of its steps or none. A mirrored
/// move folds every step of its unit together with that step's partner;
/// a step that has none, or needs none, refuses it (D130).
pub fn fold_move(packet: &Packet, mirror: &MirrorLine, mv: &Move) -> Result<MoveFold, MoveError> {
    let paired = |packet: &Packet, step: &Step| Folded::paired(packet, mirror, step);
    match mv {
        Move::Single(Unit::Step(step)) => Ok(MoveFold::new([Folded::alone(packet, step).map_err(MoveError::Step)?])),
        Move::Mirrored(Unit::Step(step)) => Ok(MoveFold::new([paired(packet, step).map_err(MoveError::Pair)?])),
        Move::Single(Unit::Squash(squash)) => {
            squash_of(packet, squash, &Folded::alone).map(MoveFold::new).map_err(MoveError::Squash)
        }
        Move::Mirrored(Unit::Squash(squash)) => {
            squash_of(packet, squash, &paired).map(MoveFold::new).map_err(MoveError::SquashPair)
        }
    }
}

fn squash_of<E>(
    packet: &Packet,
    squash: &Squash,
    fold: &impl Fn(&Packet, &Step) -> Result<Folded, E>,
) -> Result<[Folded; 2], SquashError<E>> {
    let Squash { hinge, direction, flaps, spine } = squash;
    squash_with(packet, hinge, flaps, *direction, *spine, fold)
}

/// The move that the fold screen stores for a unit made while "Mirror" is
/// on (D130): mirrored if every step of the unit has a partner, single if
/// every step is symmetric alone. Refused otherwise, with the reason.
pub fn with_mirror(packet: &Packet, mirror: &MirrorLine, unit: Unit) -> Result<(Move, MoveFold), MoveError> {
    match unit {
        Unit::Step(step) => match fold_with_partner(packet, mirror, &step).map_err(MoveError::Pair)? {
            Paired::Both { first, partner } => {
                let folded = Folded { first: (step.clone(), first), partner: Some(*partner) };
                Ok((Move::Mirrored(Unit::Step(step)), MoveFold::new([folded])))
            }
            Paired::Alone { first, .. } => {
                let folded = Folded { first: (step.clone(), first), partner: None };
                Ok((Move::Single(Unit::Step(step)), MoveFold::new([folded])))
            }
        },
        Unit::Squash(squash) => {
            let refused = match squash_of(packet, &squash, &|packet: &Packet, step: &Step| {
                Folded::paired(packet, mirror, step)
            }) {
                Ok(made) => return Ok((Move::Mirrored(Unit::Squash(squash)), MoveFold::new(made))),
                Err(refused) if needs_none(&refused) => refused,
                Err(refused) => return Err(MoveError::SquashPair(refused)),
            };
            let single = Move::Single(Unit::Squash(squash));
            let made = fold_move(packet, mirror, &single)?;
            symmetric_alone(packet, mirror, &made, refused)?;
            Ok((single, made))
        }
    }
}

/// True if a mirrored squash is refused because one of its steps is its
/// own mirror image.
fn needs_none(refused: &SquashError<PairError>) -> bool {
    let step = |refused: &StepRefused<PairError>| matches!(refused, StepRefused::Refused { error: PairError::NoPartner(why), .. } if why.needs_none());
    match refused {
        SquashError::Flap(_) => false,
        SquashError::Open(refused) | SquashError::Flatten { refused, .. } => step(refused),
    }
}

/// Checks that every step of a squash made once is its own mirror image.
/// The first step that has no partner and needs one refuses it as a
/// mirrored squash with the reason; a step that has a partner refuses it
/// with `refused`, the refusal of the mirrored squash.
fn symmetric_alone(
    packet: &Packet,
    mirror: &MirrorLine,
    made: &MoveFold,
    refused: SquashError<PairError>,
) -> Result<(), MoveError> {
    let before = std::iter::once(packet).chain(made.previews().iter().map(|preview| &preview.after));
    for (index, (step, before)) in made.steps().iter().zip(before).enumerate() {
        let why = match partner(before, mirror, step) {
            Ok(_) => return Err(MoveError::SquashPair(refused)),
            Err(why) if why.needs_none() => continue,
            Err(why) => why,
        };
        let refused = StepRefused::Refused { step: Box::new(step.clone()), error: PairError::NoPartner(why) };
        return Err(MoveError::SquashPair(match index {
            0 => SquashError::Open(refused),
            _ => SquashError::Flatten { open: Box::new(made.steps()[0].clone()), refused },
        }));
    }
    Ok(())
}

/// A move that is refused, by its position in the list of moves.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("move {at}: {error}")]
pub struct RefusedMove {
    pub at: usize,
    pub error: MoveError,
}

/// Why a list of moves cannot be folded.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MoveFailure {
    /// The sheet itself is out of range, so no move was tried.
    #[error("the paper: {0}")]
    Paper(#[from] PaperError),
    /// Boxed: a refusal is large and rare.
    #[error(transparent)]
    Move(Box<RefusedMove>),
}

impl From<RefusedMove> for MoveFailure {
    fn from(refused: RefusedMove) -> Self {
        MoveFailure::Move(Box::new(refused))
    }
}

/// A list of moves folded as far as it folds.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The derived steps of every move before the first that is refused.
    pub steps: Vec<Step>,
    /// The packet before the first step and after each: one more than `steps`.
    pub packets: Vec<Packet>,
    /// The first move that is refused, if one is.
    pub stopped: Option<RefusedMove>,
}

impl Run {
    /// The packet after the last step that folded.
    pub fn last(&self) -> &Packet {
        // Never empty: it starts with the unfolded sheet.
        &self.packets[self.packets.len() - 1]
    }
}

/// Folds a list of moves on the unfolded sheet, up to the first move that
/// is refused.
pub fn run(paper: Paper, mirror: &MirrorLine, moves: &[Move]) -> Result<Run, PaperError> {
    let mut run = Run { steps: Vec::new(), packets: vec![Packet::unfolded(paper)?], stopped: None };
    for (at, mv) in moves.iter().enumerate() {
        match fold_move(run.last(), mirror, mv) {
            Ok(made) => {
                let (steps, previews) = made.into_parts();
                run.steps.extend(steps);
                run.packets.extend(previews.into_iter().map(|preview| preview.after));
            }
            Err(error) => {
                run.stopped = Some(RefusedMove { at, error });
                break;
            }
        }
    }
    Ok(run)
}

/// The packet of a whole list of moves, or why it does not fold.
pub fn fold_moves(paper: Paper, mirror: &MirrorLine, moves: &[Move]) -> Result<Packet, MoveFailure> {
    let mut run = run(paper, mirror, moves)?;
    match run.stopped {
        Some(refused) => Err(refused.into()),
        // Never empty: it starts with the unfolded sheet.
        None => Ok(run.packets.swap_remove(run.packets.len() - 1)),
    }
}
