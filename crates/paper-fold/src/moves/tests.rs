//! The tests of the moves (D130, "The test plan" in `docs/folding/moves.md`)
//! that hold while `FoldProgram` stores a flat list of steps: the squash of
//! the Zero Fighter, grouping every stored program, and property tests of
//! the step count, of mirrored moves that need no partner and of grouping
//! random programs made as the fold screen makes them.

use std::path::Path;

use paper_geom::DVec2;
use proptest::prelude::*;

use super::*;
use crate::{FoldProgram, NoPartner, PairError, Preset, ReverseWay, SheetSize, fold_step, parse_program, squash};

/// The folders of stored programs, relative to the crate root.
const PROGRAM_DIRS: [&str; 4] = ["presets", "tests/corpus", "tests/fuzz_findings", "tests/flat"];

fn at(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

fn through(a: (f64, f64), b: (f64, f64)) -> LineSpec {
    LineSpec::Through(at(a.0, a.1), at(b.0, b.1))
}

fn single(step: &Step) -> Move {
    Move::Single(Unit::Step(step.clone()))
}

/// Every stored program that parses, with its file name.
fn stored_programs() -> Vec<(String, FoldProgram)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut programs = Vec::new();
    for dir in PROGRAM_DIRS {
        let mut files: Vec<_> = std::fs::read_dir(root.join(dir))
            .unwrap_or_else(|error| panic!("{dir}: {error}"))
            .map(|entry| entry.expect("a directory entry").path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "ron") && !path.ends_with("manifest.ron"))
            .collect();
        files.sort();
        for path in files {
            let text = std::fs::read_to_string(&path).expect("a readable program");
            if let Ok(program) = parse_program(&text) {
                programs.push((format!("{dir}/{}", path.file_name().unwrap_or_default().to_string_lossy()), program));
            }
        }
    }
    programs
}

/// The flat program folded step by step as far as it folds: the number of
/// steps that fold and the packet after them. `None` if the paper is refused.
fn folded_flat(program: &FoldProgram) -> Option<(usize, Packet)> {
    let mut packet = Packet::unfolded(program.paper).ok()?;
    for (index, step) in program.steps.iter().enumerate() {
        match fold_step(&packet, step) {
            Ok(after) => packet = after,
            Err(_) => return Some((index, packet)),
        }
    }
    Some((program.steps.len(), packet))
}

/// Ungroups every move of `moves` that makes more than one step, from the
/// last to the first, so that the positions before it stay as they are.
fn ungrouped_all(paper: Paper, mirror: &MirrorLine, moves: &[Move]) -> Vec<Move> {
    (0..moves.len()).rev().filter(|&at| moves[at].step_count() > 1).fold(moves.to_vec(), |moves, at| {
        ungrouped(paper, mirror, &moves, at).unwrap_or_else(|error| panic!("move {at} does not ungroup: {error}"))
    })
}

// The Zero Fighter's nose lock (D109, section 5 of the design): `squash`
// on the paper before step 18 returns the stored steps 18 and 19.

fn zero_fighter() -> FoldProgram {
    parse_program(include_str!("../../tests/corpus/zero_fighter.ron")).expect("the Zero Fighter parses")
}

fn nose_lock(program: &FoldProgram) -> Squash {
    let Step::Fold { line, direction, .. } = &program.steps[19] else { panic!("step 19 is a fold") };
    Squash { hinge: *line, direction: *direction, flaps: FlapChoice::All, spine: program.steps[18].spine() }
}

fn zero_fighter_before_its_squash(program: &FoldProgram) -> Packet {
    program.steps[..18]
        .iter()
        .try_fold(Packet::unfolded(program.paper).unwrap(), |packet, step| fold_step(&packet, step))
        .expect("the Zero Fighter folds up to its squash")
}

/// The difference of a number of the stored step 18 from the one that
/// `squash` computes: the corner and the angle come out of a sum of unit
/// vectors and an `atan2`, so their last digits differ from the round
/// numbers of the file.
const LAST_DIGITS: f64 = 1e-12;

/// Two packets with the same facets, each corner within a nanometre, and
/// the same steps moving them.
fn same_paper_within_a_nanometre(a: &Packet, b: &Packet) -> bool {
    let corners = |facet: &crate::Facet| facet.packet_outline().vertices().to_vec();
    a.facets().len() == b.facets().len()
        && a.facets().iter().zip(b.facets()).all(|(a, b)| {
            a.moved_by == b.moved_by
                && corners(a).len() == corners(b).len()
                && corners(a).iter().zip(corners(b)).all(|(p, q)| p.distance(q) < paper_geom::LENGTH_EPS)
        })
}

/// What section 5 of the design could only check by hand. `squash` gives
/// the stored step 19 exactly. It gives step 18 with the same kind, way,
/// flaps and spine, but its free line is the computed one: through
/// (0.07400000000000002, 0.09375000000000001) at 225.00000000000003°,
/// where the file has (0.074, 0.09375) at 225.0°. The paper after both is
/// the same within a nanometre. So the squash is not grouped from the
/// stored steps (grouping is exact), and step B2's rewritten Zero Fighter
/// is compared within a nanometre, as the design says for that case.
#[test]
fn the_squash_of_the_zero_fighter_gives_its_stored_steps_18_and_19_up_to_the_last_digits() {
    let program = zero_fighter();
    let packet = zero_fighter_before_its_squash(&program);
    let Squash { hinge, direction, flaps, spine } = nose_lock(&program);
    let made = squash(&packet, &hinge, &flaps, direction, spine).expect("the nose lock squashes");
    assert_eq!(made.steps[1], program.steps[19], "the fold over the hinge");
    let free = |step: &Step| match step {
        Step::Reverse { line: LineSpec::Free { point, direction }, way, flaps, spine } => {
            (*point, direction.degrees(), *way, flaps.clone(), *spine)
        }
        other => panic!("step 18 is {other:?}"),
    };
    let (computed, stored) = (free(&made.steps[0]), free(&program.steps[18]));
    assert_eq!((computed.2, &computed.3, computed.4), (stored.2, &stored.3, stored.4));
    assert!(computed.0.distance(stored.0) < LAST_DIGITS && (computed.1 - stored.1).abs() < LAST_DIGITS);
    assert_ne!(made.steps[0], program.steps[18], "now exact: the Zero Fighter's squash groups, update the design");
    let flat = fold_step(&fold_step(&packet, &program.steps[18]).unwrap(), &program.steps[19]).unwrap();
    assert!(same_paper_within_a_nanometre(&made.after, &flat));

    let mv = Move::Single(Unit::Squash(nose_lock(&program)));
    let folded = fold_move(&packet, &program.mirror, &mv).expect("the squash folds as a move");
    assert!(folded.steps().eq(&made.steps));
    assert_eq!(folded.after(), &made.after);
}

/// The squash at the keel is lopsided on the sheet: its reverse fold is its
/// own mirror image, and the fold over the hinge has none. So "Mirror" on
/// refuses it, and the refusal names the fold over the hinge.
#[test]
fn the_squash_of_the_zero_fighter_is_refused_with_mirror_on() {
    let program = zero_fighter();
    let packet = zero_fighter_before_its_squash(&program);
    let mirrored = fold_move(&packet, &program.mirror, &Move::Mirrored(Unit::Squash(nose_lock(&program))));
    assert!(
        matches!(
            &mirrored,
            Err(MoveError::SquashPair(SquashError::Open(StepRefused::Refused {
                error: PairError::NoPartner(why), ..
            }))) if why.needs_none()
        ),
        "{mirrored:?}"
    );
    let refused = with_mirror(&packet, &program.mirror, Unit::Squash(nose_lock(&program)));
    match refused {
        // The fold over the hinge is step 2 of a mirrored squash.
        Err(error @ MoveError::SquashPair(SquashError::Flatten { .. })) => {
            assert_eq!(error.step(), 2);
            let MoveError::SquashPair(SquashError::Flatten { refused, .. }) = error else { unreachable!() };
            assert!(
                matches!(refused, StepRefused::Refused { error: PairError::NoPartner(NoPartner::NotAMirrorImage), .. }),
                "{refused:?}"
            );
        }
        other => panic!("with \"Mirror\" on the nose lock is {other:?}"),
    }
}

// Grouping every stored program.

/// For every preset, corpus program, fuzz finding and frozen flat copy:
/// the grouped moves derive exactly the stored steps, fold to the packet
/// of the flat program, and ungroup to the flat program again.
#[test]
fn grouping_every_stored_program_changes_no_step() {
    let (mut programs, mut steps, mut moves, mut mirrored, mut squashes) = (0, 0, 0, 0, 0);
    for (name, program) in stored_programs() {
        let Some((folds, flat)) = folded_flat(&program) else { continue };
        let grouped = regrouped(program.paper, &program.mirror, &program.steps);
        assert_eq!(total_steps(&grouped), program.steps.len(), "{name}: the step count");
        let derived = run(program.paper, &program.mirror, &grouped).expect("the paper folded flat");
        assert_eq!(derived.steps(), &program.steps[..folds], "{name}: the derived steps");
        assert_eq!(derived.last(), &flat, "{name}: the packet");
        let fold_up_to = derived.stopped().map_or(grouped.len(), |refused| refused.at);
        let (folding, rest) = grouped.split_at(fold_up_to);
        let mut back = ungrouped_all(program.paper, &program.mirror, folding);
        back.extend_from_slice(rest);
        let singles: Vec<Move> = program.steps.iter().map(single).collect();
        assert_eq!(back, singles, "{name}: ungrouped");
        programs += 1;
        steps += program.steps.len();
        moves += grouped.len();
        mirrored += grouped.iter().filter(|mv| mv.is_mirrored()).count();
        squashes += grouped.iter().filter(|mv| matches!(mv.unit(), Unit::Squash(_))).count();
    }
    // The counts when the test was written: 85 programs, 555 steps, 474
    // moves, 81 of them mirrored, no squash. More files may come; fewer
    // groups mean that `regrouped` stopped grouping.
    let counts = format!("{programs} programs, {steps} steps, {moves} moves: {mirrored} mirrored, {squashes} squashes");
    assert!(programs >= 85 && steps >= 555, "{counts}");
    assert!(mirrored >= 81, "too few mirrored moves: {counts}");
    assert!(moves + 81 <= steps, "too few steps grouped: {counts}");
}

/// The Zero Fighter keeps its nose lock as two single moves: the squash
/// derives step 18 up to its last digits only (see above), and grouping is
/// exact. Its steps around it still group where they are exact.
#[test]
fn the_zero_fighter_keeps_its_nose_lock_as_two_steps() {
    let program = zero_fighter();
    let grouped = regrouped(program.paper, &program.mirror, &program.steps);
    for step in [18, 19] {
        let at = move_of(&grouped, step).expect("a move makes the step");
        assert_eq!(grouped[at], single(&program.steps[step]));
    }
    // Section 5 of the design: lines 1, 3, 4 and the refolded lines 3.
    for step in [1, 6, 8, 12] {
        let at = move_of(&grouped, step).expect("a move makes the step");
        assert!(grouped[at].is_mirrored() && steps_of(&grouped, at) == Some(step..step + 2), "step {step}");
    }
}

/// The classic dart: five moves, as the design's example shows.
#[test]
fn the_classic_dart_groups_into_five_moves() {
    let program = Preset::ClassicDart.program();
    let grouped = regrouped(program.paper, &program.mirror, &program.steps);
    let kinds: Vec<usize> = grouped.iter().map(Move::step_count).collect();
    assert_eq!(kinds, [1, 2, 2, 1, 2]);
    assert!(grouped.iter().all(|mv| mv.is_mirrored() == (mv.step_count() == 2)));
}

/// A position past the end of the list is refused with the length of the
/// list, not ignored.
#[test]
fn ungrouping_a_move_past_the_end_is_refused() {
    let dart = Preset::ClassicDart.program();
    let moves = regrouped(dart.paper, &dart.mirror, &dart.steps);
    assert_eq!(
        ungrouped(dart.paper, &dart.mirror, &moves, moves.len()),
        Err(MoveFailure::NoSuchMove { at: 5, count: 5 })
    );
}

// A mirrored squash: the Boomerang's tip squashed on both sides.

/// US Letter folded in half across its length: both tips of the fold lie
/// on the long centre line's two sides.
fn boomerang_in_half() -> (Paper, Step, Packet) {
    let letter = Paper { size: SheetSize { width: 0.2159, height: 0.2794 }, ..Paper::A4_80 };
    let in_half = Step::Fold {
        line: LineSpec::Free { point: DVec2::new(0.0, 0.1397), direction: paper_geom::Angle::from_degrees(180.0) },
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let packet = fold_step(&Packet::unfolded(letter).unwrap(), &in_half).unwrap();
    (letter, in_half, packet)
}

fn boomerang_squash() -> Squash {
    Squash {
        hinge: through((0.05398, 0.1397), (0.0, 0.2794)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
        spine: None,
    }
}

#[test]
fn a_mirrored_squash_makes_four_steps_and_groups_again() {
    let (paper, in_half, packet) = boomerang_in_half();
    let mirror = MirrorLine::default();
    let (mv, made) = with_mirror(&packet, &mirror, Unit::Squash(boomerang_squash())).expect("both tips squash");
    assert!(mv.is_mirrored(), "{mv:?}");
    assert_eq!(made.step_count(), 4);
    let made: Vec<&Step> = made.steps().collect();
    assert!(matches!(made[..2], [Step::Reverse { way: ReverseWay::Inside, .. }, Step::Reverse { .. }]));
    assert!(matches!(made[2..], [Step::Fold { .. }, Step::Fold { .. }]));
    let steps: Vec<Step> = std::iter::once(in_half).chain(made.into_iter().cloned()).collect();
    let grouped = regrouped(paper, &mirror, &steps);
    assert_eq!(grouped.iter().map(Move::step_count).collect::<Vec<_>>(), [1, 4]);
    assert!(matches!(&grouped[1], Move::Mirrored(Unit::Squash(_))));
    assert_eq!(run(paper, &mirror, &grouped).unwrap().steps(), steps);
}

// A mirrored squash differs from a single one (D130, "A mirrored squash is
// folded as a pair"). Both cases were found by a search over hinges through
// two landmarks of the presets' packets.

/// The packet of a preset after its first `steps` steps, with its mirror line.
fn preset_after(preset: Preset, steps: usize) -> (MirrorLine, Packet) {
    let program = preset.program();
    let packet = program.steps[..steps]
        .iter()
        .try_fold(Packet::unfolded(program.paper).unwrap(), |packet, step| fold_step(&packet, step));
    (program.mirror, packet.expect("the preset folds"))
}

#[test]
fn a_mirrored_squash_can_differ_from_the_single_squash_on_one_side() {
    let (mirror, packet) = preset_after(Preset::ALL[0], 3);
    let squash = Squash {
        hinge: through((0.21, 0.0), (0.105, 0.1485)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
        spine: None,
    };
    let single = fold_move(&packet, &mirror, &Move::Single(Unit::Squash(squash.clone()))).expect("single folds");
    let mirrored = fold_move(&packet, &mirror, &Move::Mirrored(Unit::Squash(squash))).expect("mirrored folds");
    let single: Vec<&Step> = single.steps().collect();
    let mirrored: Vec<&Step> = mirrored.steps().collect();
    assert_ne!([single[0], single[1]], [mirrored[0], mirrored[2]], "one side of the mirrored squash");
}

#[test]
fn a_mirrored_squash_can_fold_where_the_single_squash_is_ambiguous() {
    let (mirror, packet) = preset_after(Preset::ALL[1], 7);
    let squash = Squash {
        hinge: through((0.18428571428571427, 0.117), (0.0, 0.08099999999999997)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
        spine: None,
    };
    let single = fold_move(&packet, &mirror, &Move::Single(Unit::Squash(squash.clone())));
    assert!(
        matches!(single, Err(MoveError::Squash(SquashError::Flap(crate::FoldError::NoSpine { .. })))),
        "{single:?}"
    );
    let mirrored = fold_move(&packet, &mirror, &Move::Mirrored(Unit::Squash(squash)));
    assert_eq!(mirrored.map(|made| made.step_count()), Ok(4));
}

/// The refusal of `with_mirror` for a squash whose steps, made once, are
/// one with a partner and one that needs none. No packet that reaches it
/// through `with_mirror` was found (a search of about 230 000 squashes on
/// the presets, the Zero Fighter and the Boomerang found none), so the test
/// gives the check two steps of that kind directly: a crease along the
/// mirror line, then a fold beside it.
#[test]
fn a_squash_with_one_step_paired_and_one_alone_is_refused_as_partly_mirrored() {
    let packet = Packet::unfolded(Paper::A4_80).unwrap();
    let mirror = MirrorLine::default();
    let on_the_mirror_line = Step::Crease(through((0.105, 0.0), (0.105, 0.297)));
    let beside =
        Step::Fold { line: through((0.05, 0.0), (0.05, 0.297)), direction: Direction::Valley, flaps: FlapChoice::All };
    let first = Folded::alone(&packet, &on_the_mirror_line).unwrap();
    let second = Folded::alone(first.after(), &beside).unwrap();
    let made = MoveFold::new(first, [second]);
    let refused = symmetric_alone(&packet, &mirror, &made, SquashError::Open(StepRefused::NoSuchFlaps));
    assert_eq!(
        refused,
        Err(MoveError::PartlyMirrored { paired: SquashStep::Flatten, steps: Box::new([on_the_mirror_line, beside]) })
    );
    let error = refused.unwrap_err();
    assert_eq!(error.step(), 1);
    assert_eq!(
        error.to_string(),
        "the fold over the hinge of the squash has a partner, but the other step is its own mirror image"
    );
}

// The counts.

#[test]
fn the_counts_follow_from_the_moves() {
    let crease = Move::Single(Unit::Step(Step::Crease(through((0.0, 0.1), (0.2, 0.1)))));
    let squash = Unit::Squash(boomerang_squash());
    let moves =
        [crease.clone(), Move::Mirrored(squash.clone()), Move::Single(squash), Move::Mirrored(crease.unit().clone())];
    assert_eq!(moves.iter().map(Move::step_count).collect::<Vec<_>>(), [1, 4, 2, 2]);
    assert_eq!(total_steps(&moves), 9);
    assert_eq!(steps_of(&moves, 1), Some(1..5));
    assert_eq!(steps_of(&moves, 3), Some(7..9));
    assert_eq!(steps_of(&moves, 4), None);
    assert_eq!(
        (0..10).map(|step| move_of(&moves, step)).collect::<Vec<_>>(),
        [Some(0), Some(1), Some(1), Some(1), Some(1), Some(2), Some(2), Some(3), Some(3), None]
    );
}

// Property tests.

/// A step or a squash drawn before the packet is known: lines through two
/// landmarks of the packet, picked by number.
#[derive(Debug, Clone)]
enum UnitDraw {
    Crease(usize, usize),
    Fold(usize, usize, Direction),
    Reverse(usize, usize),
    Squash(usize, usize, Direction),
}

/// How many hinges a squash draw tries, see `UnitDraw::unit`.
const SQUASH_TRIES: usize = 400;

fn direction_draw() -> impl Strategy<Value = Direction> {
    prop_oneof![Just(Direction::Valley), Just(Direction::Mountain)]
}

fn unit_draw() -> impl Strategy<Value = UnitDraw> {
    let pick = || 0..1000_usize;
    prop_oneof![
        1 => (pick(), pick()).prop_map(|(a, b)| UnitDraw::Crease(a, b)),
        4 => (pick(), pick(), direction_draw()).prop_map(|(a, b, d)| UnitDraw::Fold(a, b, d)),
        1 => (pick(), pick()).prop_map(|(a, b)| UnitDraw::Reverse(a, b)),
        5 => (pick(), pick(), direction_draw()).prop_map(|(a, b, d)| UnitDraw::Squash(a, b, d)),
    ]
}

impl UnitDraw {
    fn unit(&self, packet: &Packet) -> Unit {
        let landmarks: Vec<PaperPoint> = packet.landmarks().into_iter().map(|mark| mark.point).collect();
        let line = |a: usize, b: usize| {
            let first = a % landmarks.len();
            let second = (first + 1 + b % (landmarks.len() - 1)) % landmarks.len();
            LineSpec::Through(landmarks[first], landmarks[second])
        };
        match *self {
            UnitDraw::Crease(a, b) => Unit::Step(Step::Crease(line(a, b))),
            UnitDraw::Fold(a, b, direction) => {
                Unit::Step(Step::Fold { line: line(a, b), direction, flaps: FlapChoice::All })
            }
            UnitDraw::Reverse(a, b) => Unit::Step(Step::Reverse {
                line: line(a, b),
                way: ReverseWay::Inside,
                flaps: FlapChoice::All,
                spine: None,
            }),
            // Most hinges through two landmarks cross no flap that opens, so
            // the draw takes the first of several that squashes; the squash
            // paths are then tested in most programs (finding 9 of the review).
            UnitDraw::Squash(a, b, direction) => {
                let squash_at = |k: usize| Squash {
                    hinge: line(a + k / landmarks.len(), b + k),
                    direction,
                    flaps: FlapChoice::All,
                    spine: None,
                };
                let folds = |sq: &Squash| squash(packet, &sq.hinge, &sq.flaps, sq.direction, sq.spine).is_ok();
                Unit::Squash((0..SQUASH_TRIES).map(squash_at).find(folds).unwrap_or_else(|| squash_at(0)))
            }
        }
    }
}

/// The packet of a preset after its first `steps` steps (as many as it has
/// at most): paper that lies symmetric, folded in half, or neither.
fn preset_prefix(preset: usize, steps: usize) -> (MirrorLine, Packet) {
    let program = Preset::ALL[preset % Preset::ALL.len()].program();
    let steps = &program.steps[..steps.min(program.steps.len())];
    let packet =
        steps.iter().try_fold(Packet::unfolded(program.paper).unwrap(), |packet, step| fold_step(&packet, step));
    (program.mirror, packet.expect("a preset folds"))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

    /// Whenever a move folds, it makes exactly `step_count` steps, one
    /// preview each, and its steps folded one by one give its packet.
    #[test]
    fn a_move_makes_as_many_steps_as_it_counts(
        preset in 0..8_usize,
        prefix in 0..12_usize,
        draw in unit_draw(),
        mirrored in any::<bool>(),
    ) {
        let (mirror, packet) = preset_prefix(preset, prefix);
        let unit = draw.unit(&packet);
        let mv = if mirrored { Move::Mirrored(unit) } else { Move::Single(unit) };
        if let Ok(made) = fold_move(&packet, &mirror, &mv) {
            prop_assert_eq!(made.steps().count(), mv.step_count());
            prop_assert_eq!(made.step_count(), mv.step_count());
            let again = made.steps().try_fold(packet.clone(), |packet, step| fold_step(&packet, step));
            prop_assert_eq!(again.as_ref(), Ok(made.after()));
        }
    }

    /// A mirrored step along the mirror line or across it at a right angle
    /// is refused with the reason, and "Mirror" on stores it as single.
    #[test]
    fn a_mirrored_move_is_refused_where_its_unit_needs_no_partner(
        along in any::<bool>(),
        ends in (0.01..0.28_f64, 0.01..0.28_f64),
        fold in prop::option::of(direction_draw()),
    ) {
        prop_assume!((ends.0 - ends.1).abs() > 0.01);
        let packet = Packet::unfolded(Paper::A4_80).unwrap();
        let mirror = MirrorLine::default();
        let line = if along {
            through((0.105, ends.0), (0.105, ends.1))
        } else {
            through((0.0, ends.0), (0.21, ends.0))
        };
        let step = match fold {
            Some(direction) => Step::Fold { line, direction, flaps: FlapChoice::All },
            None => Step::Crease(line),
        };
        let refused = fold_move(&packet, &mirror, &Move::Mirrored(Unit::Step(step.clone())));
        prop_assert!(
            matches!(&refused, Err(MoveError::Pair(PairError::NoPartner(why))) if why.needs_none()),
            "{:?}", refused
        );
        prop_assert_eq!(refused.unwrap_err().step(), 0);
        let (mv, made) = with_mirror(&packet, &mirror, Unit::Step(step)).expect("the step folds alone");
        prop_assert!(!mv.is_mirrored());
        prop_assert_eq!(made.step_count(), 1);
    }

}

/// The cases of the random programs below, and the share of them that must
/// hold a squash, so that the squash paths are tested often (review of the
/// move types, finding 9).
const RANDOM_PROGRAMS: u32 = 48;

/// Random programs made as the fold screen makes them, each unit made once
/// or with "Mirror" on: grouping their flat steps derives the same steps,
/// finds every mirrored move and squash that was made, and ungrouping gives
/// the flat steps back. A program starts with the first steps of a preset,
/// so that it has flaps to squash; at least a third of the programs hold a
/// squash.
#[test]
fn grouping_and_ungrouping_give_the_steps_back() {
    let config = ProptestConfig { cases: RANDOM_PROGRAMS, failure_persistence: None, ..ProptestConfig::default() };
    let (with_squash, with_mirrored_squash) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
    let moved_hinges = std::cell::Cell::new(0);
    let draws = (0..Preset::ALL.len(), 0..6_usize, prop::collection::vec((unit_draw(), any::<bool>()), 2..=8));
    let result = proptest::test_runner::TestRunner::new(config).run(&draws, |(preset, prefix, draws)| {
        let program = Preset::ALL[preset].program();
        let (paper, mirror) = (program.paper, program.mirror);
        let (_, mut packet) = preset_prefix(preset, prefix);
        let mut steps = program.steps[..prefix.min(program.steps.len())].to_vec();
        let mut made_moves: Vec<Move> = steps.iter().map(single).collect();
        for (draw, with_mirror_on) in &draws {
            let unit = draw.unit(&packet);
            let made = if *with_mirror_on {
                with_mirror(&packet, &mirror, unit)
            } else {
                let mv = Move::Single(unit);
                fold_move(&packet, &mirror, &mv).map(|made| (mv, made))
            };
            let Ok((mv, made)) = made else { continue };
            steps.extend(made.steps().cloned());
            packet = made.after().clone();
            made_moves.push(mv);
        }
        let squashes = || made_moves.iter().filter(|mv| matches!(mv.unit(), Unit::Squash(_)));
        with_squash.set(with_squash.get() + u32::from(squashes().next().is_some()));
        with_mirrored_squash.set(with_mirrored_squash.get() + u32::from(squashes().any(Move::is_mirrored)));
        let grouped = regrouped(paper, &mirror, &steps);
        let derived = run(paper, &mirror, &grouped).unwrap();
        prop_assert!(derived.stopped().is_none(), "{:?}", derived.stopped());
        prop_assert_eq!(derived.steps(), &steps[..]);
        prop_assert_eq!(derived.last(), &packet);
        // Every group that was made is a group again, over the same steps.
        // Except a squash whose hinge lies on paper that its reverse fold
        // moves: its fold over the hinge is stated as another line where the
        // paper lay (D109), so `regrouped` cannot name the hinge again and
        // leaves its steps ungrouped. Grouping stays exact; it only misses it.
        for (at, mv) in made_moves.iter().enumerate().filter(|(_, mv)| mv.step_count() > 1) {
            let range = steps_of(&made_moves, at).unwrap();
            if let Unit::Squash(squash) = mv.unit() {
                let over = &steps[range.end - if mv.is_mirrored() { 2 } else { 1 }];
                if *over.line() != squash.hinge {
                    moved_hinges.set(moved_hinges.get() + 1);
                    continue;
                }
            }
            let again = move_of(&grouped, range.start).unwrap();
            prop_assert_eq!(steps_of(&grouped, again), Some(range), "{:?} is not grouped: {:?}", mv, grouped);
        }
        let singles: Vec<Move> = steps.iter().map(single).collect();
        prop_assert_eq!(ungrouped_all(paper, &mirror, &grouped), singles);
        Ok(())
    });
    if let Err(failure) = result {
        panic!("{failure}");
    }
    let (squashed, mirrored) = (with_squash.get(), with_mirrored_squash.get());
    println!(
        "{squashed} of {RANDOM_PROGRAMS} random programs hold a squash, {mirrored} a mirrored one; {} squashes on a moved hinge",
        moved_hinges.get()
    );
    assert!(3 * squashed >= RANDOM_PROGRAMS, "only {squashed} of {RANDOM_PROGRAMS} random programs hold a squash");
}
