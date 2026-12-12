//! Aligned folds with their partners across the mirror line (D19, D112):
//! where the first fold of a pair moves the points and lines that the
//! partner's construction names, and turns the partner's paper over, the
//! partner is still the fold that makes the mirror image of the first
//! crease, as two folds by hand make it.
//!
//! Each case folds A4 along `x = 0.15`, right of the long centre line,
//! and lays the larger left part over to the right. Its partner folds
//! along `x = 0.06` of the paper, which now lies face down at `x = 0.24`
//! of the packet.

use paper_geom::DVec2;

use super::spine::as_it_lies;
use crate::{
    Alignment, Alignments, Direction, FlapChoice, LineSpec, MirrorLine, Packet, Paper, PaperPoint, Segment, Step,
    candidate_lines, fold_pair, fold_step,
};

const H: f64 = 0.297;
const FOLD: f64 = 0.15;

fn at(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

fn seg(a: (f64, f64), b: (f64, f64)) -> Segment {
    Segment::new(at(a.0, a.1), at(b.0, b.1)).expect("a segment")
}

fn right_edge() -> Segment {
    seg((0.21, 0.0), (0.21, H))
}

fn bottom_edge() -> Segment {
    seg((0.0, 0.0), (0.21, 0.0))
}

/// The point at `(x, y)` onto the right edge: a fold along `x = 0.15`
/// moves it there from `x = 0.09`.
fn onto_the_right_edge(y: f64) -> Alignment {
    Alignment::PointOntoLine { point: at(2.0 * FOLD - 0.21, y), line: right_edge() }
}

/// The valley fold of `pair` along `x = 0.15` that moves the paper left of
/// it.
fn along_the_fold(packet: &Packet, pair: Alignments) -> Step {
    let candidates = candidate_lines(packet, &pair).expect("the pair has lines");
    let fold = candidates
        .iter()
        .find(|candidate| {
            let line = candidate.line;
            line.signed_distance(DVec2::new(FOLD, 0.0)).abs() < 1e-9
                && line.signed_distance(DVec2::new(FOLD, 0.2)).abs() < 1e-9
                && line.signed_distance(DVec2::ZERO) > 0.0
        })
        .unwrap_or_else(|| panic!("x = {FOLD} is a line of {pair:?}: {candidates:?}"));
    let line = LineSpec::Aligned { pair, lands: fold.lands };
    Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All }
}

/// With Mirror on, the fold of `pair` on A4 with `before` folded folds with
/// a partner, and the two lie as two folds by hand do: the fold, then a
/// fold along the mirror image of its crease, `x = 0.06` of the paper,
/// that moves the paper on the side of the mirror line, made the other way
/// on the packet, since that paper lies face down there.
fn folds_as_by_hand(before: &[Step], pair: Alignments) {
    let sheet = folded(before);
    let step = along_the_fold(&sheet, pair);
    pair_folds_as_by_hand(&sheet, &step);
}

/// A4 with `before` folded.
fn folded(before: &[Step]) -> Packet {
    let unfolded = Packet::unfolded(Paper::A4_80).expect("A4");
    before.iter().fold(unfolded, |packet, step| fold_step(&packet, step).expect("the step folds"))
}

/// With Mirror on, `step` folds on `sheet` with a partner, and the two lie
/// as `step` and the fold by hand along `x = 0.06` of the paper do. The
/// hand names that line by two points of the bottom half, which no fold
/// across lays onto each other.
fn pair_folds_as_by_hand(sheet: &Packet, step: &Step) {
    let made = fold_pair(sheet, &MirrorLine::default(), step)
        .unwrap_or_else(|refused| panic!("{step:?}: the partner is refused as {refused:?}"));
    assert!(made.partner.is_some(), "{step:?} has a partner");
    let image = 0.21 - FOLD;
    let by_hand = Step::Fold {
        line: LineSpec::Through(at(image, 0.05), at(image, 0.1)),
        direction: Direction::Mountain,
        flaps: FlapChoice::All,
    };
    let first = fold_step(sheet, step).expect("the step folds alone");
    let second = fold_step(&first, &by_hand).expect("the hand folds the second");
    assert_eq!(as_it_lies(&made.after), as_it_lies(&second), "{step:?}");
}

/// A4 folded in half across, the top half down onto the bottom half. The
/// crease of a later fold along `x = 0.15` then has two pieces, and the
/// far ends of the image of each lie on each other in the packet: the
/// line through those two ends is no line (review R32).
fn folded_across() -> Step {
    Step::Fold {
        line: LineSpec::Through(at(0.0, H / 2.0), at(0.21, H / 2.0)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    }
}

/// A free fold along `x = 0.15` on A4 folded in half across.
#[test]
fn a_free_fold_on_paper_folded_across_folds_its_partner() {
    let sheet = folded(&[folded_across()]);
    let step = Step::Fold {
        line: LineSpec::Free { point: DVec2::new(FOLD, 0.05), direction: paper_geom::Angle::from_degrees(90.0) },
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    pair_folds_as_by_hand(&sheet, &step);
}

/// O4, O5 and O7 on A4 folded in half across.
#[test]
fn aligned_folds_on_paper_folded_across_fold_their_partners() {
    let pairs = [
        Alignments::new(Alignment::OnFold(at(FOLD, 0.1)), Alignment::LineOntoItself(bottom_edge())),
        Alignments::new(Alignment::OnFold(at(FOLD, 0.12)), onto_the_right_edge(0.05)),
        Alignments::new(Alignment::LineOntoItself(bottom_edge()), onto_the_right_edge(0.05)),
    ];
    let sheet = folded(&[folded_across()]);
    for pair in pairs {
        let step = along_the_fold(&sheet, pair.expect("a pair"));
        pair_folds_as_by_hand(&sheet, &step);
    }
}

/// O4: through a point of the fold, square to the bottom edge.
#[test]
fn o4_on_paper_turned_over_folds_its_partner() {
    let pair = Alignments::new(Alignment::OnFold(at(FOLD, 0.2)), Alignment::LineOntoItself(bottom_edge()));
    folds_as_by_hand(&[], pair.expect("a pair"));
}

/// O5: through a point of the fold, a point onto the right edge.
#[test]
fn o5_on_paper_turned_over_folds_its_partner() {
    let pair = Alignments::new(Alignment::OnFold(at(FOLD, 0.25)), onto_the_right_edge(0.1));
    folds_as_by_hand(&[], pair.expect("a pair"));
}

/// O6: a point onto the right edge, and a point onto the crease
/// `x = 0.18`, creased first with its partner `x = 0.03`. The first fold
/// moves the partner's point and its crease.
#[test]
fn o6_on_paper_turned_over_folds_its_partner() {
    let crease = |x: f64| Step::Crease(LineSpec::Through(at(x, 0.0), at(x, H)));
    let onto_the_crease = Alignment::PointOntoLine { point: at(0.12, 0.05), line: seg((0.18, 0.0), (0.18, H)) };
    let pair = Alignments::new(onto_the_right_edge(0.1), onto_the_crease);
    folds_as_by_hand(&[crease(0.18), crease(0.03)], pair.expect("a pair"));
}

/// O7: square to the bottom edge, a point onto the right edge.
#[test]
fn o7_on_paper_turned_over_folds_its_partner() {
    let pair = Alignments::new(Alignment::LineOntoItself(bottom_edge()), onto_the_right_edge(0.1));
    folds_as_by_hand(&[], pair.expect("a pair"));
}
