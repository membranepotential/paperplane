//! Shaping through the public API: hinges, locks, collisions, bends, layer
//! heights, the plane frame, and the FOLD export.

use paper_fold::{
    Bend, Direction, FlapChoice, FoldError, FoldProgram, HingeAngle, LineSpec, Packet, Paper, PaperSide, Preset, Shape,
    ShapeError, Step, fixtures, fold, shape,
};
use paper_geom::{Angle, DVec2, DVec3};

const W: f64 = 0.210;

fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

fn valley(line: LineSpec) -> Step {
    Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All }
}

fn folded(steps: Vec<Step>) -> Packet {
    fold(&FoldProgram { paper: Paper::A4_80, steps, shape: Shape::default() }).unwrap()
}

fn open(step: usize, degrees: f64) -> HingeAngle {
    HingeAngle { step, angle: Angle::from_degrees(degrees) }
}

fn hinges(hinges: Vec<HingeAngle>) -> Shape {
    Shape { hinges, ..Shape::default() }
}

/// Step 0 folds the left half over the right.
fn half() -> Step {
    valley(free(W / 2.0, 0.0, 90.0))
}

#[test]
fn opening_a_fold_to_a_right_angle() {
    let packet = folded(vec![half()]);
    let plane = shape(&packet, &hinges(vec![open(0, 90.0)])).unwrap();
    let [a, b] = plane.panels() else { panic!("two panels expected") };
    assert!(a.normal().dot(b.normal()).abs() < 1e-12);
    assert!((plane.mass() - Paper::A4_80.mass()).abs() < 1e-12);
}

#[test]
fn opening_a_fold_fully_lays_the_sheet_flat_again() {
    let packet = folded(vec![half()]);
    let plane = shape(&packet, &hinges(vec![open(0, 0.0)])).unwrap();
    for panel in plane.panels() {
        // The opened half stacks its layers the way it was folded, downward,
        // so its back faces along its normal. Either way the front is up.
        assert!(panel.normal().y.abs() > 1.0 - 1e-12);
        let front_up = (panel.normal().y > 0.0) == (panel.facing() == PaperSide::Front);
        assert!(front_up);
    }
}

#[test]
fn the_default_orientation_matches_the_flat_sheet_fixture() {
    let plane = shape(&Packet::unfolded(Paper::A4_80), &Shape::default()).unwrap();
    let fixture = fixtures::flat_sheet();
    let (ours, theirs) = (&plane.panels()[0], &fixture.panels()[0]);
    assert!(ours.normal().distance(theirs.normal()) < 1e-12);
    // Same paper points at the same places, up to a shift of the origin.
    let shift = theirs.outline()[0] - ours.outline()[0];
    for (p, q) in ours.outline().iter().zip(theirs.outline()) {
        assert!((*p + shift).distance(*q) < 1e-9);
    }
}

#[test]
fn layers_stack_where_they_overlap() {
    // A strip along the bottom, then the sheet folded in half over it: the
    // outer layer lies on three layers over the strips and on one elsewhere.
    let strip = valley(free(0.0, 0.05, 180.0));
    let packet = folded(vec![strip, half()]);
    let plane = shape(&packet, &Shape::default()).unwrap();
    let mut ranks: Vec<u32> = plane.panels().iter().map(|p| p.stack_rank()).collect();
    ranks.sort();
    assert_eq!(ranks, [0, 1, 1, 2, 3]);
    let t = Paper::A4_80.thickness.metres();
    let top = plane.panels().iter().find(|p| p.stack_rank() == 3).unwrap();
    assert!((top.centroid().y - 3.5 * t).abs() < 1e-12);
}

#[test]
fn a_fold_locked_by_a_later_fold_does_not_open() {
    // After folding in half, a corner folded through both layers locks the
    // centre fold.
    let corner = valley(free(0.18, 0.297, 45.0));
    let packet = folded(vec![half(), corner]);
    assert_eq!(shape(&packet, &hinges(vec![open(0, 90.0)])), Err(ShapeError::Locked { step: 0 }));
    assert!(shape(&packet, &hinges(vec![open(1, 90.0)])).is_ok());
}

#[test]
fn a_flap_under_other_paper_does_not_open() {
    // A strip folded up along the bottom, then the top folded down over it.
    let strip = valley(free(0.0, 0.1, 180.0));
    let top = valley(free(0.0, 0.22, 0.0));
    let packet = folded(vec![strip, top]);
    assert_eq!(shape(&packet, &hinges(vec![open(0, 90.0)])), Err(ShapeError::Collides { step: 0 }));
    assert!(shape(&packet, &hinges(vec![open(1, 90.0)])).is_ok());
}

#[test]
fn hinges_are_checked() {
    let crease = Step::Crease(free(0.0, 0.1, 0.0));
    let packet = folded(vec![crease, half()]);
    assert_eq!(shape(&packet, &hinges(vec![open(0, 90.0)])), Err(ShapeError::NotAFold { step: 0 }));
    assert_eq!(shape(&packet, &hinges(vec![open(2, 90.0)])), Err(ShapeError::NotAFold { step: 2 }));
    assert_eq!(shape(&packet, &hinges(vec![open(1, 200.0)])), Err(ShapeError::HingeAngleOutOfRange { step: 1 }));
    assert_eq!(
        shape(&packet, &hinges(vec![open(1, 90.0), open(1, 80.0)])),
        Err(ShapeError::DuplicateHinge { step: 1 })
    );
}

fn bend(line: LineSpec, degrees: f64) -> Bend {
    Bend { line, direction: Direction::Valley, angle: Angle::from_degrees(degrees), flaps: FlapChoice::All }
}

#[test]
fn a_bend_tilts_the_edge() {
    // The strip below y = 0.02 is bent up by 10°.
    let strip = Shape { bends: vec![bend(free(0.0, 0.02, 180.0), 10.0)], ..Shape::default() };
    let plane = shape(&Packet::unfolded(Paper::A4_80), &strip).unwrap();
    assert_eq!(plane.panels().len(), 2);
    let tilts: Vec<f64> = plane.panels().iter().map(|p| p.normal().angle_between(DVec3::Y).to_degrees()).collect();
    assert!(tilts.iter().any(|t| t.abs() < 1e-9) && tilts.iter().any(|t| (t - 10.0).abs() < 1e-9));
    assert!((plane.mass() - Paper::A4_80.mass()).abs() < 1e-12);
}

#[test]
fn bends_are_checked() {
    let packet = folded(vec![half()]);
    let with = |bend| Shape { hinges: vec![open(0, 90.0)], bends: vec![bend], ..Shape::default() };
    // A line parallel to the centre fold, near the open edges, has one flap
    // per half, like the trailing edges of two wings.
    let edges = free(0.19, 0.0, 270.0);
    // Bending both halves would tear the opened centre fold, because they
    // no longer lie in one plane.
    let both = with(bend(edges, 10.0));
    assert_eq!(shape(&packet, &both), Err(ShapeError::BendCrosses { bend: 0 }));
    // Bending only the upper half's edge is fine.
    let upper = with(Bend { flaps: FlapChoice::Only(vec![0]), ..bend(edges, 10.0) });
    assert!(shape(&packet, &upper).is_ok());
    let outside = with(bend(free(0.0, 0.5, 0.0), 10.0));
    assert_eq!(shape(&packet, &outside), Err(ShapeError::Bend { bend: 0, error: FoldError::LineMissesPaper }));
    let too_far = with(bend(edges, -5.0));
    assert_eq!(shape(&packet, &too_far), Err(ShapeError::BendAngleOutOfRange { bend: 0 }));
}

#[test]
fn the_dart_exports_as_a_fold_file() {
    let packet = fold(&Preset::ClassicDart.program()).unwrap();
    let file: serde_json::Value = serde_json::from_str(&packet.to_fold_json()).unwrap();
    assert_eq!(file["file_spec"], 1.2);
    assert_eq!(file["frame_classes"][0], "creasePattern");
    let vertices = file["vertices_coords"].as_array().unwrap().len();
    let edges = file["edges_vertices"].as_array().unwrap();
    let letters: Vec<&str> = file["edges_assignment"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
    assert_eq!(edges.len(), letters.len());
    assert!(edges.iter().flat_map(|e| e.as_array().unwrap()).all(|v| (v.as_u64().unwrap() as usize) < vertices));
    for letter in ["B", "M", "V"] {
        assert!(letters.contains(&letter), "no {letter} edge");
    }
    // The centre crease of step 0 is folded later, so no guide is left.
    assert!(!letters.contains(&"F"));
}
