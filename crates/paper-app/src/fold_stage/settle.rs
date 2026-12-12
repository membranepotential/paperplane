//! Edits of the steps of a program, and what of the shape stays after one
//! (decision D27).
//!
//! The shape of a plane names folds by their step and bends by a line and
//! flaps of the finished packet. When the steps change, these names can
//! come to mean other paper, or none. [`edited`] is the one place that
//! decides what stays:
//!
//! - An **angle** of an opened fold stays if a step still folds the fold's
//!   paper, see "The same paper" below. It goes to the step that folds
//!   that paper now.
//! - A **bend** stays if it bends the same paper of the finished packet as
//!   before. A bend goes together with its mirror image: half a pair would
//!   bend the plane to one side.
//! - What the engine then still refuses goes too, a fold together with its
//!   mirror image.
//! - A plane that is left with no fold open gets its **first shape**: every
//!   mirrored pair of folds that was made while the two halves of the plane
//!   lay on each other opens to a right angle, where the engine allows it.
//!   These are the wings. The fold along the mirror line, the keel, and all
//!   other folds stay shut.
//! - The **nose and the upper side** are found again from the plane, see
//!   `orient`.
//!
//! A program that no longer folds to its end keeps the angles of the folds
//! before the step that fails, and no bends: a bend is a line on the
//! finished packet, which there is none of.
//!
//! # The same paper
//!
//! The paper of a fold is the set of pieces of the sheet it moves. Two sets
//! are the same if they differ by less than [`SAME_PAPER`].
//!
//! - **A single fold** keeps its angle if the step it moved to after the
//!   edit moves the same paper as before. A fold after a deleted step is
//!   folded anew and can move other paper: then its angle goes.
//! - **A pair** of mirrored folds keeps its angles if both of its folds
//!   still find their paper. Each fold finds it at its own new step, or at
//!   the step of its partner: the two folds of a pair may trade their
//!   paper. Each angle goes with its paper, so a pair shaped apart stays
//!   apart the right way round. If only one fold of a pair finds its paper,
//!   both angles go: half a pair would open the plane to one side.
//! - **A turned fold**, made the other way, is the same rule: it moves the
//!   same paper to the other side, so it keeps its angle. The folds after
//!   it are folded anew. They may move other paper, and lose their angles;
//!   or the two folds of a later pair may trade their paper, as after the
//!   fold that folds the plane in half is turned, and the angles trade
//!   places with it.
//!
//! [`Edited::renumbered`] gives, for each old step, the step that moves its
//! paper after the edit. The screen moves everything else it keeps under a
//! step number along the same way.
//!
//! The player is told what went in the units of the Shape step: a slider of
//! a fold or a pair of folds that lost its angle, and a bend or a pair of
//! bends. It is counted after the first shape and the refusals of the
//! engine, so an angle that comes back as it was is not counted.

use std::collections::BTreeSet;
use std::ops::Range;

use paper_fold::{
    Bend, FoldProgram, HingeAngle, Packet, Shape, ShapeError, Step, fold_pair, preview_step, shape, symmetry,
};
use paper_geom::{Angle, ConvexPolygon};

use super::orient::{Folded, orientation_of};
use super::propose::{self, halves_lie_on_each_other};
use super::steps::other_way;

/// An edit of the steps of a program.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// Take these steps out.
    Delete(Range<usize>),
    /// Make the fold of these steps the other way, valley for mountain: one
    /// fold, or the two of a mirrored pair.
    Turn(Range<usize>),
    /// Keep the first `keep` steps and make `steps` after them.
    FoldOn { keep: usize, steps: Vec<Step> },
    /// Make `steps` in place of as many steps from `at` on: an aligned line
    /// chosen again (D112), with its mirror image. The later steps stay.
    Replace { at: usize, steps: Vec<Step> },
}

/// What an edit of the steps took from the shape, in the controls of the
/// Shape step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dropped {
    /// Sliders of a fold or of a mirrored pair whose angle is gone or
    /// changed.
    pub angles: usize,
    /// Bends, a mirrored pair counted once.
    pub bends: usize,
}

impl Dropped {
    pub fn is_nothing(self) -> bool {
        self == Dropped::default()
    }
}

/// Where the steps of a program went in an edit: for each step before it,
/// the step that moves its paper after it, see "The same paper".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renumbering(Vec<Option<usize>>);

impl Renumbering {
    /// The step after the edit that moves the paper of `old`, if any.
    pub fn step(&self, old: usize) -> Option<usize> {
        self.0.get(old).copied().flatten()
    }
}

/// A program after an edit of its steps.
#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    pub program: FoldProgram,
    pub dropped: Dropped,
    pub renumbered: Renumbering,
}

/// Two sets of pieces of the sheet cover the same paper if they differ by
/// less than this area, in m²: a hundredth of a square millimetre.
const SAME_PAPER: f64 = 1e-8;
/// The angle of the wings in the first shape of a plane: level.
const FIRST_ANGLE: Angle = Angle::from_degrees(90.0);

/// A program folded step by step, as far as it folds.
struct Run {
    /// The packet before each step that folds.
    before: Vec<Packet>,
    /// The paper that each of these steps moves, on the sheet.
    moved: Vec<Vec<ConvexPolygon>>,
    /// The finished packet. `None` if a step does not fold.
    end: Option<Packet>,
}

fn run(program: &FoldProgram) -> Run {
    let mut run = Run { before: Vec::new(), moved: Vec::new(), end: None };
    let Ok(mut packet) = Packet::unfolded(program.paper) else { return run };
    for step in &program.steps {
        let Ok(preview) = preview_step(&packet, step) else { return run };
        run.moved.push(preview.moving.into_iter().map(|piece| piece.outline).collect());
        run.before.push(std::mem::replace(&mut packet, preview.after));
    }
    run.end = Some(packet);
    run
}

fn same_paper(a: &[ConvexPolygon], b: &[ConvexPolygon]) -> bool {
    let area = |pieces: &[ConvexPolygon]| pieces.iter().map(ConvexPolygon::area).sum::<f64>();
    let shared: f64 =
        a.iter().flat_map(|a| b.iter().filter_map(move |b| a.intersection(b))).map(|part| part.area()).sum();
    (area(a) - shared).abs() < SAME_PAPER && (area(b) - shared).abs() < SAME_PAPER
}

/// The paper that a bend turns, on the sheet. A bend chooses its paper as
/// a fold along its line does.
fn bent(packet: &Packet, bend: &Bend) -> Option<Vec<ConvexPolygon>> {
    let fold = Step::Fold { line: bend.line, direction: bend.direction, flaps: bend.flaps.clone() };
    let preview = preview_step(packet, &fold).ok()?;
    Some(preview.moving.into_iter().map(|piece| piece.outline).collect())
}

/// The steps with the fold at `steps` made the other way: a fold or a tuck
/// in the other direction, a reverse fold inside for outside. The second
/// step of a pair is made again by the engine, as the mirror image of the
/// first: which of its flaps move depends on where the first went. `None`
/// if these steps are a crease, or the engine refuses the pair.
fn turned(program: &FoldProgram, before: &[Packet], steps: Range<usize>) -> Option<Vec<Step>> {
    let mut all = program.steps.clone();
    let first = steps.start;
    let other = match all.get(first)?.clone() {
        Step::Crease(_) => return None,
        Step::Fold { line, direction, flaps } => Step::Fold { line, direction: other_way(direction), flaps },
        Step::Tuck { line, direction, flaps } => Step::Tuck { line, direction: other_way(direction), flaps },
        Step::Reverse { line, way, flaps, spine } => Step::Reverse { line, way: propose::other_way(way), flaps, spine },
    };
    match steps.len() {
        1 => {}
        2 => *all.get_mut(first + 1)? = fold_pair(before.get(first)?, &program.mirror, &other).ok()?.partner?,
        _ => return None,
    }
    all[first] = other;
    Some(all)
}

/// The steps after an edit, and for each old step its new position.
fn steps_after(program: &FoldProgram, old: &Run, edit: &Edit) -> Option<(Vec<Step>, Vec<Option<usize>>)> {
    let count = program.steps.len();
    Some(match edit {
        Edit::Delete(gone) => {
            let gone = gone.start.min(count)..gone.end.min(count);
            let kept = (0..count).filter(|at| !gone.contains(at));
            let places = (0..count)
                .map(|at| (!gone.contains(&at)).then(|| if at < gone.start { at } else { at - gone.len() }))
                .collect();
            (kept.map(|at| program.steps[at].clone()).collect(), places)
        }
        Edit::Turn(steps) => (turned(program, &old.before, steps.clone())?, (0..count).map(Some).collect()),
        Edit::FoldOn { keep, steps } => {
            let keep = (*keep).min(count);
            let all = program.steps[..keep].iter().chain(steps).cloned().collect();
            (all, (0..count).map(|at| (at < keep).then_some(at)).collect())
        }
        Edit::Replace { at, steps } => {
            let mut all = program.steps.clone();
            all.get_mut(*at..*at + steps.len())?.clone_from_slice(steps);
            (all, (0..count).map(Some).collect())
        }
    })
}

/// The fold or bend that a refused shape names.
enum Refused {
    Fold(usize),
    Bend(usize),
    /// Nothing that could be taken out.
    Other,
}

fn refused(error: &ShapeError) -> Refused {
    match *error {
        ShapeError::NotAFold { step }
        | ShapeError::DuplicateHinge { step }
        | ShapeError::HingeAngleOutOfRange { step }
        | ShapeError::Locked { step, .. }
        | ShapeError::LaidFlat { step }
        | ShapeError::Collides { step, .. } => Refused::Fold(step),
        ShapeError::BendCollides { bend, .. }
        | ShapeError::Bend { bend, .. }
        | ShapeError::BendAngleOutOfRange { bend }
        | ShapeError::BendCrosses { bend } => Refused::Bend(bend),
        ShapeError::Orientation(_) | ShapeError::Panel(_) => Refused::Other,
    }
}

/// The mirrored pairs of folds among the first `folded` steps of a
/// program: those that fold.
fn pairs_of(program: &FoldProgram, folded: usize) -> Vec<(usize, usize)> {
    let mut unshaped = FoldProgram { shape: Shape::default(), ..program.clone() };
    unshaped.truncate_steps(folded);
    symmetry(&unshaped).map(|symmetry| symmetry.pairs).unwrap_or_default()
}

/// The partner of the fold at `step` among `pairs`.
fn partner_in(pairs: &[(usize, usize)], step: usize) -> Option<usize> {
    pairs.iter().find_map(|&(a, b)| {
        if a == step {
            Some(b)
        } else if b == step {
            Some(a)
        } else {
            None
        }
    })
}

/// The hinges of the first shape of a plane: see the module documentation.
fn first_hinges(program: &FoldProgram, run: &Run, end: &Packet) -> Vec<HingeAngle> {
    let mut hinges: Vec<HingeAngle> = Vec::new();
    for (a, b) in pairs_of(program, run.before.len()) {
        let in_half = run.before.get(a).is_some_and(|before| halves_lie_on_each_other(before, &program.mirror));
        if !in_half {
            continue;
        }
        let mut wider = hinges.clone();
        wider.extend([a, b].map(|step| HingeAngle { step, angle: FIRST_ANGLE }));
        wider.sort_by_key(|hinge| hinge.step);
        let tried = Shape { hinges: wider.clone(), bends: Vec::new(), orientation: program.shape.orientation };
        if shape(end, &tried).is_ok() {
            hinges = wider;
        }
    }
    hinges
}

/// True if [`edited`] makes this edit. It folds the steps and shapes
/// nothing, so the step list can ask it for the row it shows.
pub fn can_be_made(program: &FoldProgram, edit: &Edit) -> bool {
    let old = run(program);
    let Some((steps, _)) = steps_after(program, &old, edit) else { return false };
    let after = FoldProgram { steps, shape: Shape::default(), ..program.clone() };
    !matches!(edit, Edit::Turn(_)) || run(&after).end.is_some()
}

/// The program after an edit of its steps, with what its shape keeps.
///
/// `None` if the edit cannot be made: a fold that cannot be made the other
/// way, because the engine refuses it or a later step then no longer folds.
pub fn edited(program: &FoldProgram, edit: &Edit) -> Option<Edited> {
    let old = run(program);
    let (steps, places) = steps_after(program, &old, edit)?;
    let mut after = FoldProgram {
        steps,
        shape: Shape { hinges: Vec::new(), bends: Vec::new(), orientation: program.shape.orientation },
        ..program.clone()
    };
    let new = run(&after);
    if matches!(edit, Edit::Turn(_)) && new.end.is_none() {
        return None;
    }

    // Where the paper of each old step went: see "The same paper".
    let (old_pairs, new_pairs) = (pairs_of(program, old.before.len()), pairs_of(&after, new.before.len()));
    let follow = |step: usize| {
        let at = places.get(step).copied().flatten()?;
        let paper = old.moved.get(step)?;
        let candidates = std::iter::once(at).chain(partner_in(&new_pairs, at));
        { candidates }.find(|&candidate| new.moved.get(candidate).is_some_and(|moved| same_paper(paper, moved)))
    };
    let renumbered = Renumbering((0..program.steps.len()).map(follow).collect());
    // A pair keeps its angles only where both of its folds find their paper.
    let kept = |step: usize| {
        let whole = partner_in(&old_pairs, step).is_none_or(|partner| renumbered.step(partner).is_some());
        renumbered.step(step).filter(|_| whole)
    };
    let fold_stays = |hinge: &HingeAngle| kept(hinge.step).map(|step| HingeAngle { step, angle: hinge.angle });
    after.shape.hinges = program.shape.hinges.iter().filter_map(fold_stays).collect();
    after.shape.hinges.sort_by_key(|hinge| hinge.step);
    let bend_stays = |bend: &Bend| {
        let papers = old.end.as_ref().zip(new.end.as_ref());
        papers
            .and_then(|(old, new)| bent(old, bend).zip(bent(new, bend)))
            .is_some_and(|(old, new)| same_paper(&old, &new))
    };
    // A bend goes with its mirror image: half a pair would bend the plane
    // to one side.
    let bends = &program.shape.bends;
    let old_bend_pairs = symmetry(program).map(|symmetry| symmetry.bend_pairs).unwrap_or_default();
    let pair_of = |bend: usize| old_bend_pairs.iter().position(|&(a, b)| a == bend || b == bend);
    let alone: Vec<bool> = bends.iter().map(bend_stays).collect();
    let stays = |bend: usize| match pair_of(bend).map(|pair| old_bend_pairs[pair]) {
        Some((a, b)) => alone.get(a) == Some(&true) && alone.get(b) == Some(&true),
        None => alone[bend],
    };
    let kept: Vec<usize> = (0..bends.len()).filter(|&bend| stays(bend)).collect();
    after.shape.bends = kept.iter().map(|&bend| bends[bend].clone()).collect();
    let mut bend_pairs: Vec<Option<usize>> = kept.iter().map(|&bend| pair_of(bend)).collect();

    if let Some(end) = &new.end {
        take_out_what_the_engine_refuses(&mut after, end, &new_pairs, &mut bend_pairs);
        if after.shape.hinges.is_empty() {
            after.shape.hinges = first_hinges(&after, &new, end);
        }
        if let Some(orientation) = orientation_of(Folded::of(end), after.mirror, &after.shape.hinges) {
            after.shape.orientation = orientation;
        }
    }
    let dropped = dropped(program, &after, &renumbered, &old_pairs, &old_bend_pairs);
    Some(Edited { program: after, dropped, renumbered })
}

/// What the player sees gone after an edit that made `after` of `before`:
/// the sliders whose angle the folds that hold their paper no longer have,
/// and the bends that are no longer there, a pair counted once.
fn dropped(
    before: &FoldProgram,
    after: &FoldProgram,
    renumbered: &Renumbering,
    pairs: &[(usize, usize)],
    bend_pairs: &[(usize, usize)],
) -> Dropped {
    // A pair is one slider and one bend control: named by its earlier half.
    let control = |pairs: &[(usize, usize)], at: usize| partner_in(pairs, at).map_or(at, |partner| partner.min(at));
    let still = |hinge: &HingeAngle| {
        let now = renumbered.step(hinge.step);
        after.shape.hinges.iter().any(|kept| Some(kept.step) == now && kept.angle == hinge.angle)
    };
    let angles: BTreeSet<usize> =
        before.shape.hinges.iter().filter(|hinge| !still(hinge)).map(|hinge| control(pairs, hinge.step)).collect();
    let bends: BTreeSet<usize> = (0..before.shape.bends.len())
        .filter(|&bend| !after.shape.bends.contains(&before.shape.bends[bend]))
        .map(|bend| control(bend_pairs, bend))
        .collect();
    Dropped { angles: angles.len(), bends: bends.len() }
}

/// Takes the folds and bends out of the shape that the engine refuses on
/// the packet `end`, each together with its mirror image. `pairs` are the
/// mirrored pairs of folds of the program, `bend_pairs` names the pair of
/// each bend, where it has one.
fn take_out_what_the_engine_refuses(
    program: &mut FoldProgram,
    end: &Packet,
    pairs: &[(usize, usize)],
    bend_pairs: &mut Vec<Option<usize>>,
) {
    while let Err(error) = shape(end, &program.shape) {
        match refused(&error) {
            Refused::Fold(step) => {
                let partner = partner_in(pairs, step);
                let count = program.shape.hinges.len();
                program.shape.hinges.retain(|hinge| hinge.step != step && Some(hinge.step) != partner);
                if program.shape.hinges.len() == count {
                    program.shape.hinges.clear();
                }
            }
            Refused::Bend(bend) if bend < program.shape.bends.len() => {
                let pair = bend_pairs.get(bend).copied().flatten();
                let goes = |at: usize| at == bend || (pair.is_some() && bend_pairs.get(at) == Some(&pair));
                let stay: Vec<bool> = (0..program.shape.bends.len()).map(|at| !goes(at)).collect();
                let mut at = 0;
                program.shape.bends.retain(|_| {
                    at += 1;
                    stay[at - 1]
                });
                let mut at = 0;
                bend_pairs.retain(|_| {
                    at += 1;
                    stay.get(at - 1).copied().unwrap_or(true)
                });
            }
            Refused::Bend(_) | Refused::Other => {
                // The engine names nothing to take out: the plane lies flat.
                let nothing_left = program.shape.hinges.is_empty() && program.shape.bends.is_empty();
                program.shape.hinges.clear();
                program.shape.bends.clear();
                if nothing_left {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use paper_fold::{Direction, Preset, build, fold};

    use super::*;

    fn dart() -> FoldProgram {
        Preset::ClassicDart.program()
    }

    fn directions(steps: &[Step]) -> Vec<Direction> {
        steps
            .iter()
            .filter_map(|step| match step {
                Step::Fold { direction, .. } | Step::Tuck { direction, .. } => Some(*direction),
                Step::Crease(_) | Step::Reverse { .. } => None,
            })
            .collect()
    }

    /// An edit that leaves the paper of the wings alone keeps their angle
    /// and their bends; one that changes it takes both, and says so.
    #[test]
    fn the_shape_keeps_what_still_means_the_same_paper() {
        let dart = dart();
        // The centre crease of the dart changes no paper.
        let without_crease = edited(&dart, &Edit::Delete(0..1)).expect("a deletion is always made");
        assert_eq!(without_crease.dropped, Dropped::default());
        let hinges: Vec<usize> = without_crease.program.shape.hinges.iter().map(|hinge| hinge.step).collect();
        assert_eq!(hinges, [5, 6], "the angles go with their folds");
        assert_eq!(without_crease.program.shape.bends, dart.shape.bends);
        assert!(build(&without_crease.program).is_ok());

        // Without its wings the dart has no fold to open and no wing to bend.
        let without_wings = edited(&dart, &Edit::Delete(6..8)).expect("made");
        assert_eq!(without_wings.dropped, Dropped { angles: 1, bends: 1 }, "one slider, one pair of bends");
        assert_eq!(without_wings.program.shape.hinges, []);
        assert!(build(&without_wings.program).is_ok(), "what is left shapes");

        // The wings folded again are the same paper: nothing stays behind
        // from before, and the new wings stand level.
        let again = Edit::FoldOn { keep: 6, steps: dart.steps[6..].to_vec() };
        let again = edited(&without_wings.program, &again).expect("made");
        assert_eq!(again.program.steps, dart.steps);
        let angles: Vec<(usize, f64)> =
            again.program.shape.hinges.iter().map(|hinge| (hinge.step, hinge.angle.degrees().round())).collect();
        assert_eq!(angles, [(6, 90.0), (7, 90.0)], "the first shape: wings level, keel shut");
        assert!(build(&again.program).is_ok());
    }

    /// The finding of the review: a fold made at an earlier step, or a step
    /// deleted, left bends behind that no longer fit, and the plane could
    /// not be shaped.
    #[test]
    fn a_plane_shapes_after_every_edit_of_its_steps_or_names_the_step_that_fails() {
        for preset in Preset::ALL {
            let program = preset.program();
            let count = program.steps.len();
            let mut edits: Vec<Edit> = (0..count).map(|at| Edit::Delete(at..at + 1)).collect();
            edits.extend((0..count.saturating_sub(1)).map(|at| Edit::Delete(at..at + 2)));
            edits.extend((0..count).map(|at| Edit::Turn(at..at + 1)));
            edits.extend((0..count.saturating_sub(1)).map(|at| Edit::Turn(at..at + 2)));
            edits.extend((0..count).map(|keep| Edit::FoldOn { keep, steps: Vec::new() }));
            edits.extend(
                (1..count).map(|keep| Edit::FoldOn { keep: keep - 1, steps: vec![program.steps[keep].clone()] }),
            );
            for edit in edits {
                let Some(after) = edited(&program, &edit) else {
                    assert!(matches!(edit, Edit::Turn(_)), "{preset:?}: only a turn can be refused: {edit:?}");
                    continue;
                };
                match fold(&after.program) {
                    Ok(_) => {
                        let built = build(&after.program);
                        assert!(built.is_ok(), "{preset:?} after {edit:?}: {:?}", built.err());
                    }
                    Err(_) => assert!(after.program.shape.bends.is_empty(), "{preset:?} after {edit:?}"),
                }
                // A second edit starts from a program that may not fold.
                let last = after.program.steps.len().saturating_sub(1);
                let once_more = edited(&after.program, &Edit::Delete(last..last + 1)).expect("made");
                if fold(&once_more.program).is_ok() {
                    assert!(build(&once_more.program).is_ok(), "{preset:?} after {edit:?} and a deletion");
                }
            }
        }
    }

    /// The other finding: turning the two wing folds of the dart one by
    /// one kept their flap numbers, and the second fold was blocked. Each
    /// row of the dart, turned: what is made folds and shapes, and the
    /// engine refuses the rest.
    #[test]
    fn a_pair_is_turned_through_the_engine_or_not_at_all() {
        let dart = dart();
        // The corner folds and the second corner folds go behind the sheet
        // as well as in front of it.
        for row in [1..3, 3..5] {
            let turned = edited(&dart, &Edit::Turn(row.clone())).expect("made");
            assert_eq!(directions(&turned.program.steps[row.clone()]), [Direction::Mountain, Direction::Mountain]);
            assert!(build(&turned.program).is_ok(), "{row:?}");
            assert!(turned.dropped.is_nothing(), "{row:?} leaves the wings alone");
        }
        // The keel and the wings turned leave the paper where nothing can
        // fold it next; a crease has no direction.
        for row in [0..1, 5..6, 6..8] {
            assert_eq!(edited(&dart, &Edit::Turn(row.clone())), None, "{row:?}");
            assert!(!can_be_made(&dart, &Edit::Turn(row.clone())), "{row:?}: the list offers no turn");
        }
    }

    fn angles(program: &FoldProgram) -> Vec<(usize, f64)> {
        program.shape.hinges.iter().map(|hinge| (hinge.step, hinge.angle.degrees().round())).collect()
    }

    fn with_angles(mut program: FoldProgram, angles: &[(usize, f64)]) -> FoldProgram {
        for &(step, degrees) in angles {
            let hinge = program.shape.hinges.iter_mut().find(|hinge| hinge.step == step).expect("open");
            hinge.angle = Angle::from_degrees(degrees);
        }
        program
    }

    /// The finding of the second review: the Front Four with its wings at
    /// 60°, and the fold that folds it in half made the other way. The
    /// wings came back level, and the player read "Removed 4 angles".
    #[test]
    fn a_turned_fold_keeps_the_angles_of_the_folds_after_it() {
        let front_four = with_angles(Preset::FrontFour.program(), &[(5, 60.0), (6, 60.0)]);
        let turned = edited(&front_four, &Edit::Turn(4..5)).expect("made");
        assert_eq!(angles(&turned.program), [(5, 60.0), (6, 60.0), (7, 90.0), (8, 90.0)]);
        assert!(turned.dropped.is_nothing(), "nothing the player sees changed: {:?}", turned.dropped);
        assert!(build(&turned.program).is_ok());
        // The two folds of each later pair trade their paper.
        assert_eq!([5, 6, 7, 8].map(|step| turned.renumbered.step(step)), [6, 5, 8, 7].map(Some));

        // A pair shaped apart stays apart the right way round: each angle
        // goes with its paper.
        let apart = with_angles(Preset::FrontFour.program(), &[(5, 50.0), (6, 70.0)]);
        let turned = edited(&apart, &Edit::Turn(4..5)).expect("made");
        assert_eq!(&angles(&turned.program)[..2], [(5, 70.0), (6, 50.0)]);
    }

    /// A pair turned moves the same paper: the wings keep their angle.
    #[test]
    fn a_turned_pair_keeps_the_angles_of_the_folds_after_it() {
        let dart = with_angles(dart(), &[(6, 70.0), (7, 70.0)]);
        let turned = edited(&dart, &Edit::Turn(1..3)).expect("made");
        assert_eq!(angles(&turned.program), [(6, 70.0), (7, 70.0)]);
        assert!(turned.dropped.is_nothing());
    }

    /// A fold after a turned one that moves other paper loses its angle,
    /// and the player is told what they see: the wings stand level again,
    /// one slider, and the bends are gone.
    #[test]
    fn a_fold_that_moves_other_paper_loses_its_angle() {
        let heavy = Preset::HeavyNosed.program();
        assert_eq!(angles(&heavy), [(9, 85.0), (10, 85.0)]);
        let turned = edited(&heavy, &Edit::Turn(5..6)).expect("made");
        assert_eq!(turned.renumbered.step(9), None, "the wings fold other paper now");
        assert_eq!(angles(&turned.program), [(9, 90.0), (10, 90.0)], "the first shape");
        assert_eq!(turned.dropped, Dropped { angles: 1, bends: 1 });
    }
}
