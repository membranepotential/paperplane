//! What a refusal says beyond its kind: the number of layers of `TooThick`
//! and where they lie, the step that `NearGuide` and `Locked` name, and the
//! line `NearGuide` offers instead. The fold screen shows these values to
//! the player. Found by the mutation run of 2026-12-11
//! (docs/architecture/test-quality.md, weakness rows 119 and 120).

use paper_fold::{
    Direction, FlapChoice, FoldError, HingeAngle, LineSpec, Mark, Packet, Paper, Shape, ShapeError, Step, fold_step,
    shape,
};
use paper_geom::{Angle, DVec2, Line2};

const W: f64 = 0.210;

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

fn folded(steps: &[Step]) -> Packet {
    steps.iter().fold(Packet::unfolded(Paper::A4_80).unwrap(), |packet, step| {
        fold_step(&packet, step).unwrap_or_else(|error| panic!("{step:?} is refused: {error}"))
    })
}

fn holding(packet: &Packet, x: f64, y: f64) -> usize {
    let at = packet.facets().iter().position(|facet| facet.outline.contains(DVec2::new(x, y)));
    at.unwrap_or_else(|| panic!("no facet holds ({x}, {y})"))
}

// TooThick with more than one layer.

/// The sheet folded in three like a letter: the left 7 cm over the middle,
/// then the right 7 cm over both. Three layers lie on each other from
/// x = 0.07 to 0.14.
fn letter_fold() -> Packet {
    folded(&[valley(free(0.07, 0.0, 90.0)), valley(free(0.14, 0.0, 270.0))])
}

/// D8: a flap of `k` layers must reach 3 bend radii of `k` thicknesses past
/// the line. Copy paper is 0.1 mm thick, so a strip along the bottom of
/// three layers needs 0.9 mm, and of one layer 0.3 mm. A strip of 0.5 mm
/// folds on the flat sheet and is too narrow for the three layers.
#[test]
fn a_strip_wide_enough_for_one_layer_is_too_narrow_for_three() {
    let strip = |width: f64| valley(below(width));
    assert!(fold_step(&Packet::unfolded(Paper::A4_80).unwrap(), &strip(0.0005)).is_ok());

    let letter = letter_fold();
    let Err(FoldError::TooThick { layers, at }) = fold_step(&letter, &strip(0.0005)) else {
        panic!("three layers fold over 0.5 mm");
    };
    assert_eq!(layers, 3);
    // The stretch where they lie on each other: the whole width of the
    // folded letter, on the bottom layer, which is the middle of the sheet
    // and never moved.
    assert_eq!(at.facet, holding(&letter, 0.1, 0.1));
    let Mark::Segment(a, b) = at.on_sheet else { panic!("no stretch: {at:?}") };
    let (left, right) = if a.x < b.x { (a, b) } else { (b, a) };
    assert!(left.distance(DVec2::new(0.07, 0.0005)) < 1e-9 && right.distance(DVec2::new(0.14, 0.0005)) < 1e-9);
}

/// The boundary of the rule for three layers, 0.9 mm, from both sides.
#[test]
fn three_layers_fold_from_three_times_their_bend_radius_on() {
    let letter = letter_fold();
    let strip = |width: f64| valley(below(width));
    assert!(matches!(fold_step(&letter, &strip(0.00085)), Err(FoldError::TooThick { layers: 3, .. })));
    assert!(fold_step(&letter, &strip(0.00095)).is_ok());
}

// NearGuide: which guide line, and which line instead.

/// Two crease steps: step 0 along y = 0.2, step 1 along y = 0.1, drawn from
/// right to left. A fold that runs 8 µm beside the second (D71) names step 1,
/// and offers its guide line turned to point the way the fold's line does
/// (left to right), so that the same paper moves.
#[test]
fn a_fold_beside_the_second_guide_line_names_its_step_and_offers_it_turned() {
    let packet = folded(&[Step::Crease(free(0.0, 0.2, 0.0)), Step::Crease(free(W, 0.1, 180.0))]);
    let beside = Line2::through(DVec2::new(0.0, 0.100008), DVec2::new(W, 0.099992)).unwrap();
    let line = LineSpec::Free { point: beside.point(), direction: Angle::from_radians(beside.dir().to_angle()) };
    let Err(FoldError::NearGuide { guide, instead, .. }) = fold_step(&packet, &valley(line)) else {
        panic!("the fold beside the guide line is made");
    };
    assert_eq!(guide, 1);
    let instead = instead.expect("the guide line can be folded");
    assert!(instead.signed_distance(DVec2::new(0.0, 0.1)).abs() < 1e-12);
    assert!(instead.signed_distance(DVec2::new(W, 0.1)).abs() < 1e-12);
    assert!(instead.dir().x > 0.0, "the offered line points {}", instead.dir());
}

// Locked: which fold holds the opened one closed.

fn opened(step: usize) -> Shape {
    Shape { hinges: vec![HingeAngle { step, angle: Angle::from_degrees(90.0) }], ..Shape::default() }
}

/// D44: the spine of a sheet folded in half (step 1) is held shut by an
/// inside reverse fold of its tip (step 2), whose new creases wrap the
/// spine of the tip. Step 0 is a crease elsewhere, so the step numbers
/// differ from the positions of the folds.
#[test]
fn a_spine_held_by_a_reverse_fold_names_that_fold() {
    let packet = folded(&[
        Step::Crease(free(0.0, 0.05, 0.0)),
        valley(free(W / 2.0, 0.0, 270.0)),
        Step::Reverse {
            line: free(W / 2.0, 0.2, 300.0),
            way: paper_fold::ReverseWay::Inside,
            flaps: FlapChoice::All,
            spine: None,
        },
    ]);
    assert_eq!(shape(&packet, &opened(1)), Err(ShapeError::Locked { step: 1, by: Some(2) }));
}

/// The fold that locks a crease is the earliest later fold that moved a
/// part of the paper at the crease and not all of it. Here the sheet is
/// folded in half at y = 0.1485 (step 0), the packet's bottom then folded
/// up at y = 0.25 with the whole crease in its flap (step 1, which moves
/// all paper at the crease alike), and then the packet folded in half at
/// x = 0.105 (step 2, which folds the crease onto itself). Step 2 locks it.
#[test]
fn a_crease_is_locked_by_the_fold_that_moved_part_of_it() {
    let packet = folded(&[valley(below(0.1485)), valley(below(0.25)), valley(free(W / 2.0, 0.0, 270.0))]);
    assert_eq!(shape(&packet, &opened(0)), Err(ShapeError::Locked { step: 0, by: Some(2) }));
}

/// The middle of a marked stretch, where the fold screen puts its label.
#[test]
fn the_middle_of_a_stretch_lies_halfway_between_its_ends() {
    let stretch = Mark::Segment(DVec2::new(0.02, 0.1), DVec2::new(0.08, 0.3));
    assert!(stretch.middle().distance(DVec2::new(0.05, 0.2)) < 1e-15);
    assert_eq!(Mark::Point(DVec2::new(0.02, 0.1)).middle(), DVec2::new(0.02, 0.1));
}
