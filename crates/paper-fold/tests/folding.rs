//! Fold steps through the public API: line constructions, flaps, and one test
//! per fold rule.

use paper_fold::{
    CreaseKind, Direction, FlapChoice, FoldError, LineSpec, Packet, Paper, PaperPoint, SheetSize, Step, flaps,
    fold_step, resolve_line,
};
use paper_geom::{Angle, DVec2, Grammage, Side, Thickness};

const W: f64 = 0.210;
const H: f64 = 0.297;

fn at(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

/// A line in packet coordinates through `point`, at `degrees` from the x axis.
fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

fn fold(line: LineSpec, direction: Direction, flaps: FlapChoice) -> Step {
    Step::Fold { line, direction, flaps }
}

/// The sheet folded in half: the left half lies face down on the right half.
fn folded_in_half() -> Packet {
    let half = fold(free(W / 2.0, 0.0, 90.0), Direction::Valley, FlapChoice::All);
    fold_step(&Packet::unfolded(Paper::A4_80), &half).unwrap()
}

#[test]
fn a_valley_fold_puts_the_flap_face_down_on_top() {
    let packet = folded_in_half();
    let [bottom, top] = packet.facets() else { panic!("two facets expected") };
    assert!(!bottom.placement.is_mirrored());
    assert!(top.placement.is_mirrored());
    assert_eq!(top.moved_by, [0]);
    // The left edge of the sheet now lies on the right edge.
    assert!(packet.locate(at(0.0, 0.1)).unwrap().distance(DVec2::new(W, 0.1)) < 1e-12);
    let creases = packet.creases();
    assert_eq!(creases.len(), 1);
    assert_eq!(creases[0].kind, CreaseKind::Valley);
}

#[test]
fn a_mountain_fold_puts_the_flap_underneath() {
    let half = fold(free(W / 2.0, 0.0, 90.0), Direction::Mountain, FlapChoice::All);
    let packet = fold_step(&Packet::unfolded(Paper::A4_80), &half).unwrap();
    assert_eq!(packet.facets()[0].moved_by, [0]);
    assert_eq!(packet.creases()[0].kind, CreaseKind::Mountain);
}

#[test]
fn a_line_parallel_to_a_fold_has_one_flap_per_layer() {
    let packet = folded_in_half();
    let line = resolve_line(&packet, &free(0.15, 0.0, 270.0)).unwrap();
    let found = flaps(&packet, &line);
    assert_eq!(found.len(), 2);
    // Top first: the half that was folded over.
    assert_eq!(found[0].facets, [1]);
    assert_eq!(found[1].facets, [0]);
}

#[test]
fn point_onto_moves_the_point_onto_the_target() {
    let packet = Packet::unfolded(Paper::A4_80);
    let line = resolve_line(&packet, &LineSpec::PointOnto { moving: at(0.0, H), target: at(W, 0.0) }).unwrap();
    assert_eq!(line.side(DVec2::new(0.0, H)), Side::Left);
    assert!(line.reflect(DVec2::new(0.0, H)).distance(DVec2::new(W, 0.0)) < 1e-12);
}

#[test]
fn edge_onto_lays_the_top_edge_on_the_centre_line() {
    let packet = Packet::unfolded(Paper::A4_80);
    let nose = at(W / 2.0, H);
    let spec = LineSpec::EdgeOnto { moving: (nose, at(0.0, H)), target: (nose, at(W / 2.0, 0.0)) };
    let line = resolve_line(&packet, &spec).unwrap();
    // The corner lands on the centre line, half a width below the top.
    assert_eq!(line.side(DVec2::new(0.0, H)), Side::Left);
    assert!(line.reflect(DVec2::new(0.0, H)).distance(DVec2::new(W / 2.0, H - W / 2.0)) < 1e-12);
}

#[test]
fn edge_onto_a_parallel_edge_folds_halfway() {
    let packet = Packet::unfolded(Paper::A4_80);
    let spec = LineSpec::EdgeOnto { moving: (at(0.0, 0.0), at(W, 0.0)), target: (at(0.0, H), at(W, H)) };
    let line = resolve_line(&packet, &spec).unwrap();
    assert!((line.point().y - H / 2.0).abs() < 1e-12);
    assert_eq!(line.side(DVec2::new(0.1, 0.0)), Side::Left);
}

#[test]
fn a_crease_leaves_a_guide_and_nothing_else() {
    let sheet = Packet::unfolded(Paper::A4_80);
    let packet = fold_step(&sheet, &Step::Crease(LineSpec::Through(at(W / 2.0, 0.0), at(W / 2.0, H)))).unwrap();
    assert_eq!(packet.facets(), sheet.facets());
    let creases = packet.creases();
    assert_eq!(creases.len(), 1);
    assert_eq!(creases[0].kind, CreaseKind::Guide);
    // The ends of the guide become landmarks.
    let landmarks = packet.landmarks();
    assert!(landmarks.iter().any(|p| p.0.distance(DVec2::new(W / 2.0, H)) < 1e-12));
    assert_eq!(landmarks.len(), 6);
}

// One test per rule.

#[test]
fn rule_the_line_must_be_defined() {
    let packet = Packet::unfolded(Paper::A4_80);
    let same_point = fold(LineSpec::Through(at(0.1, 0.1), at(0.1, 0.1)), Direction::Valley, FlapChoice::All);
    assert_eq!(fold_step(&packet, &same_point), Err(FoldError::LineUndefined));
    let off_sheet = fold(LineSpec::Through(at(0.1, 0.1), at(0.5, 0.1)), Direction::Valley, FlapChoice::All);
    assert_eq!(fold_step(&packet, &off_sheet), Err(FoldError::LineUndefined));
}

#[test]
fn rule_the_line_must_cross_the_paper() {
    let packet = Packet::unfolded(Paper::A4_80);
    let outside = fold(free(0.5, 0.5, 90.0), Direction::Valley, FlapChoice::All);
    assert_eq!(fold_step(&packet, &outside), Err(FoldError::LineMissesPaper));
    // Along the sheet's edge with all paper on the moving side: that would
    // only turn the sheet over.
    let along_edge = fold(free(W, 0.0, 90.0), Direction::Valley, FlapChoice::All);
    assert_eq!(fold_step(&packet, &along_edge), Err(FoldError::LineMissesPaper));
}

#[test]
fn rule_the_chosen_flap_must_exist() {
    let packet = folded_in_half();
    let third_flap = fold(free(0.15, 0.0, 270.0), Direction::Valley, FlapChoice::Only(vec![0, 2]));
    assert_eq!(fold_step(&packet, &third_flap), Err(FoldError::NoSuchFlap { index: 2 }));
    let none = fold(free(0.15, 0.0, 270.0), Direction::Valley, FlapChoice::Only(vec![]));
    assert_eq!(fold_step(&packet, &none), Err(FoldError::NoFlapChosen));
}

#[test]
fn rule_the_flap_must_not_be_blocked() {
    let packet = folded_in_half();
    let line = free(0.15, 0.0, 270.0);
    // The lower layer cannot come up through the upper one, nor the upper
    // layer go down through the lower one.
    let lower_up = fold(line, Direction::Valley, FlapChoice::Only(vec![1]));
    assert_eq!(fold_step(&packet, &lower_up), Err(FoldError::Blocked { by: 1 }));
    let upper_down = fold(line, Direction::Mountain, FlapChoice::Only(vec![0]));
    assert_eq!(fold_step(&packet, &upper_down), Err(FoldError::Blocked { by: 0 }));
    // The other way round both are free.
    assert!(fold_step(&packet, &fold(line, Direction::Valley, FlapChoice::Only(vec![0]))).is_ok());
    assert!(fold_step(&packet, &fold(line, Direction::Mountain, FlapChoice::Only(vec![1]))).is_ok());
}

#[test]
fn rule_the_fold_must_not_be_too_thick() {
    let cardboard =
        Paper { size: SheetSize::A4, grammage: Grammage::from_gsm(400.0), thickness: Thickness::from_mm(2.0) };
    let packet = Packet::unfolded(cardboard);
    // Folding up a strip along the bottom edge; the strip is on the left of
    // a line that points in -x.
    let strip = |width: f64| fold(free(0.0, width, 180.0), Direction::Valley, FlapChoice::All);
    assert_eq!(fold_step(&packet, &strip(0.005)), Err(FoldError::TooThick { layers: 1 }));
    assert!(fold_step(&packet, &strip(0.007)).is_ok());
    // Thin paper folds the narrow strip.
    assert!(fold_step(&Packet::unfolded(Paper::A4_80), &strip(0.005)).is_ok());
}

/// The tear rule cannot be broken by whole flaps; its test is in the crate,
/// see `a_partial_flap_would_tear`.
#[test]
fn whole_flaps_never_tear() {
    let packet = folded_in_half();
    let across = fold(free(0.0, 0.1, 0.0), Direction::Valley, FlapChoice::All);
    assert!(fold_step(&packet, &across).is_ok());
}
