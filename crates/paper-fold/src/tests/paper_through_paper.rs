//! Conditions 2 to 4 of the rule against paper through paper (D43): two
//! creases on one stretch of a line (`layers::passes_through`, its second
//! loop, and `layers::conflict`). Computed by hand on an A4 sheet, 0.21 m
//! wide and 0.297 m high.
//!
//! A tuck places its paper by layers, so most wrong orders never reach the
//! check (see `motion.rs`). Condition 3 is reached by a tuck below. For
//! conditions 2 and 4 the tests take a legal packet, move facets into a
//! wrong order by hand, and ask the check directly, as the test of
//! condition 1 in `layers.rs` does. No tuck builds those orders; reverse
//! folds can, and the rule for reverse folds is being changed by another
//! round, so a whole program for conditions 2 and 4 is still missing.

use paper_geom::{Angle, DVec2};

use super::fuzz::check_packet;
use crate::joined::joined_pairs;
use crate::layers::{Crossing, passes_through};
use crate::{
    Direction, Facet, FlapChoice, FoldError, FoldFailure, FoldProgram, LineSpec, Mark, MirrorLine, Packet, Paper,
    Shape, Step, fold,
};

const WIDTH: f64 = 0.21;

fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

fn valley(line: LineSpec) -> Step {
    Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All }
}

/// The horizontal line at `y`; the paper below it moves.
fn below(y: f64) -> LineSpec {
    free(0.0, y, 180.0)
}

fn program(steps: Vec<Step>) -> FoldProgram {
    FoldProgram { paper: Paper::A4_80, steps, shape: Shape::default(), mirror: MirrorLine::default() }
}

/// The top folded down along y = 0.2: a roof from y = 0.103 to 0.2 over a
/// pocket whose closed end is the crease at y = 0.2.
fn roof() -> Step {
    valley(free(0.0, 0.2, 0.0))
}

/// The bottom tucked up into the pocket along y = 0.12. Flap 0 is the corner
/// of the roof that the line cuts off, flap 1 the sheet below the line. The
/// sheet from y = 0.04 to 0.12 lands on y = 0.12 to 0.2, so whatever lay at
/// y = 0.04 lands on the closed end of the pocket.
fn tuck() -> Step {
    Step::Tuck { line: below(0.12), direction: Direction::Valley, flaps: FlapChoice::Only(vec![1]) }
}

/// The position of the facet that holds the paper point.
fn holding(facets: &[Facet], x: f64, y: f64) -> usize {
    let at = facets.iter().position(|facet| facet.outline.contains(DVec2::new(x, y)));
    at.unwrap_or_else(|| panic!("no facet holds ({x}, {y})"))
}

/// The check on `facets` in this order, with `moved` marking the facets
/// that the last step moved.
fn check(facets: &[Facet], moved: &[bool]) -> Option<Crossing> {
    let joined = joined_pairs(facets.iter().map(|facet| &facet.outline));
    passes_through(facets, moved, &joined)
}

/// `facets` with the facet at `from` taken out and put back at `to`.
fn moved_to(facets: &[Facet], from: usize, to: usize) -> Vec<Facet> {
    let mut order = facets.to_vec();
    let facet = order.remove(from);
    order.insert(to, facet);
    order
}

fn on_line_y(mark: Mark, y: f64) -> bool {
    matches!(mark, Mark::Segment(a, b) if (a.y - y).abs() < 1e-9 && (b.y - y).abs() < 1e-9)
}

fn on_line_x(mark: (DVec2, DVec2), x: f64) -> bool {
    (mark.0.x - x).abs() < 1e-9 && (mark.1.x - x).abs() < 1e-9
}

// Condition 3: flat paper on the line of a folded crease does not lie
// between its layers.

/// A strip folded up along y = 0.04 and laid back flat leaves a flat crease
/// there. Tucked as above, that crease lands exactly on the closed end of
/// the pocket at y = 0.2: the paper beyond it, from y = 0.2 to 0.24, would
/// stick out of the pocket through the roof's crease. Neither of its two
/// facets runs across y = 0.2, so condition 1 does not see it; only the
/// flat crease inside the folded one does.
#[test]
fn a_flat_crease_tucked_onto_the_closed_end_of_a_pocket_passes_through_it() {
    let steps = vec![
        valley(below(0.04)),
        Step::Fold { line: free(0.0, 0.04, 0.0), direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) },
        roof(),
        tuck(),
    ];
    let before = fold(&program(steps[..3].to_vec())).unwrap();
    // The facet of the sheet from y = 0.04 to 0.2: the tuck cuts it in two.
    // Its moved part lies flat beside the strip and inside the roof's crease;
    // its staying part is the lower layer of that crease.
    let sheet = holding(before.facets(), 0.1, 0.1);
    let Err(FoldFailure::Step { step: 3, error: FoldError::PassesThrough { by, at } }) = fold(&program(steps)) else {
        panic!("the tuck folds");
    };
    assert_eq!(by, sheet, "the flat paper inside the crease");
    assert_eq!(at.facet, sheet, "the lower layer of the crease");
    assert!(on_line_y(at.on_sheet, 0.2), "the roof's crease at y = 0.2, not {:?}", at.on_sheet);
}

/// The same with a strip of 0.4 mm, tucked along y = 0.09995 so that its
/// flat crease lands at y = 0.1995: half a millimetre inside the closed end
/// of the pocket, and the strip's edge a tenth of a millimetre before it.
/// Nothing reaches past the end, so the tuck folds: a crease half a
/// millimetre from another is not on its line (`layers::ON_THE_LINE` is a
/// tenth of a micrometre, far below anything a fold makes).
#[test]
fn a_flat_crease_tucked_just_inside_the_closed_end_of_a_pocket_folds() {
    let packet = fold(&program(vec![
        valley(below(0.0004)),
        Step::Fold { line: free(0.0, 0.0004, 0.0), direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) },
        roof(),
        Step::Tuck { line: below(0.09995), direction: Direction::Valley, flaps: FlapChoice::All },
    ]))
    .unwrap();
    check_packet(&packet).unwrap();
}

// Condition 2: two folded creases on one stretch of a line, folded to the
// same side, nest or lie apart.

/// The strip folded up along y = 0.04 and left folded. Tucked as above, its
/// folded edge lands on the closed end of the pocket, between the sheet and
/// the roof: two folds to the same side, one inside the other. That nests,
/// and folds.
fn nested() -> Packet {
    fold(&program(vec![valley(below(0.04)), roof(), tuck()])).unwrap()
}

#[test]
fn a_folded_edge_tucked_into_the_closed_end_of_a_pocket_nests_and_folds() {
    let packet = nested();
    check_packet(&packet).unwrap();
    let facets = packet.facets();
    // From the bottom up: the sheet the flap hangs on, the strip (turned
    // under the flap by the tuck), the tucked sheet, the roof.
    let order = [(0.1, 0.15), (0.1, 0.02), (0.1, 0.1), (0.1, 0.25)].map(|(x, y)| holding(facets, x, y));
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "sheet, strip, tucked sheet, roof: {order:?}");
}

/// The same packet with the strip laid on top of the roof: the fold
/// between strip and tucked sheet (inside the pocket and above the roof)
/// and the roof's fold interleave on y = 0.2, so one passes through the
/// other. The facet that passes through is the inner one of the later
/// fold: the tucked sheet.
#[test]
fn a_fold_that_reaches_around_the_roof_of_its_pocket_passes_through_it() {
    let packet = nested();
    let facets = packet.facets();
    let moved: Vec<bool> = facets.iter().map(|facet| facet.moved_by.last() == Some(&2)).collect();
    assert_eq!(check(facets, &moved), None, "the nested order is legal");

    let strip = holding(facets, 0.1, 0.02);
    let wrong = moved_to(facets, strip, facets.len() - 1);
    let moved: Vec<bool> = wrong.iter().map(|facet| facet.moved_by.last() == Some(&2)).collect();
    let tucked = holding(&wrong, 0.1, 0.1);
    let crossing = check(&wrong, &moved).expect("the strip's fold passes through the roof's");
    assert_eq!(crossing.by, tucked);
}

/// The other way round: the strip laid under the sheet that the flap hangs
/// on. Now the strip's fold reaches around the bottom layer of the pocket,
/// and the facet that passes through is that sheet.
#[test]
fn a_fold_that_reaches_around_the_floor_of_its_pocket_passes_through_it() {
    let packet = nested();
    let facets = packet.facets();
    let wrong = moved_to(facets, holding(facets, 0.1, 0.02), 0);
    let moved: Vec<bool> = wrong.iter().map(|facet| facet.moved_by.last() == Some(&2)).collect();
    let sheet = holding(&wrong, 0.1, 0.15);
    let crossing = check(&wrong, &moved).expect("the strip's fold passes through the sheet's");
    assert_eq!(crossing.by, sheet);
}

// Condition 4: two flat creases on one line do not cross.

/// The sheet folded in half along x = 0.105 and laid back flat, then the
/// roof folded down: sheet and roof each lie flat across x = 0.105.
/// Returns the packet and the positions of the sheet's left and right
/// halves and the roof's left and right halves.
fn two_flat_creases() -> (Packet, [usize; 4]) {
    let packet = fold(&program(vec![
        valley(free(WIDTH / 2.0, 0.0, 270.0)),
        Step::Fold {
            line: free(WIDTH / 2.0, 0.0, 90.0),
            direction: Direction::Valley,
            flaps: FlapChoice::Only(vec![0]),
        },
        roof(),
    ]))
    .unwrap();
    let at = [(0.05, 0.1), (0.15, 0.1), (0.05, 0.25), (0.15, 0.25)].map(|(x, y)| holding(packet.facets(), x, y));
    (packet, at)
}

/// Only the right half of the roof counts as moved, so that the pair of
/// flat creases is checked through that one facet.
#[test]
fn two_flat_creases_on_one_line_may_not_cross() {
    let (packet, [sheet_left, sheet_right, roof_left, roof_right]) = two_flat_creases();
    let in_order = |order: [usize; 4]| -> (Vec<Facet>, Vec<bool>) {
        let facets: Vec<Facet> = order.iter().map(|&at| packet.facets()[at].clone()).collect();
        let moved = order.iter().map(|&at| at == roof_right).collect();
        (facets, moved)
    };
    // Both halves of the roof above both halves of the sheet, as folded; and
    // left roof above left sheet and right roof above right sheet, with the
    // right sheet above the left roof, where they do not overlap: no crossing.
    for order in [[sheet_left, sheet_right, roof_left, roof_right], [sheet_left, roof_left, sheet_right, roof_right]] {
        let (facets, moved) = in_order(order);
        assert_eq!(check(&facets, &moved), None, "{order:?}");
    }
    // The roof above the sheet on the left and below it on the right: the
    // two layers pass through each other along x = 0.105.
    let (facets, moved) = in_order([sheet_left, roof_right, sheet_right, roof_left]);
    let crossing = check(&facets, &moved).expect("the roof passes through the sheet");
    assert!(on_line_x(crossing.stretch, WIDTH / 2.0), "the creases at x = 0.105, not {:?}", crossing.stretch);
}
