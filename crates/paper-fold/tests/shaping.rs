//! Shaping through the public API: hinges, locks, collisions, bends, layer
//! heights, the plane frame, and the FOLD export.

use paper_fold::{
    Bend, Direction, FlapChoice, FoldError, FoldProgram, HingeAngle, LineSpec, MirrorLine, Orientation, Packet, Paper,
    PaperPoint, PaperSide, PlaneGeometry, Preset, Shape, ShapeError, Step, Up, fixtures, fold, shape,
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
    fold(&FoldProgram { paper: Paper::A4_80, steps, shape: Shape::default(), mirror: MirrorLine::default() }).unwrap()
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
    let plane = shape(&Packet::unfolded(Paper::A4_80).unwrap(), &Shape::default()).unwrap();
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
    // A strip along the bottom, then the sheet folded in half over it: four
    // layers where the strips lie, two elsewhere. Each facet is one flat
    // panel: the two halves lie outside, with the strips between them.
    let strip = valley(free(0.0, 0.05, 180.0));
    let packet = folded(vec![strip, half()]);
    let plane = shape(&packet, &Shape::default()).unwrap();
    let t = Paper::A4_80.thickness.metres();
    // Rank and height above the middle plane of the packet, in thicknesses.
    let mut layers: Vec<(u32, f64)> =
        plane.panels().iter().map(|p| (p.stack_rank(), (p.centroid().y / t * 2.0).round() / 2.0)).collect();
    layers.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(layers, [(0, -1.5), (1, -0.5), (2, 0.5), (3, 1.5)]);
    let off_half_steps = |p: &paper_fold::Panel| (p.centroid().y / t * 2.0 - (p.centroid().y / t * 2.0).round()).abs();
    assert!(plane.panels().iter().all(|p| off_half_steps(p) < 1e-9));
}

#[test]
fn a_fold_locked_by_a_later_fold_does_not_open() {
    // After folding in half, a corner folded through both layers locks the
    // centre fold.
    let corner = valley(free(0.18, 0.297, 45.0));
    let packet = folded(vec![half(), corner]);
    assert!(matches!(shape(&packet, &hinges(vec![open(0, 90.0)])), Err(ShapeError::Locked { step: 0, .. })));
    assert!(shape(&packet, &hinges(vec![open(1, 90.0)])).is_ok());
}

/// Where a point of the paper lies in the plane: the corner of a panel at
/// that point.
fn place_of(plane: &PlaneGeometry, on_paper: DVec2) -> DVec3 {
    let corners = plane.panels().iter().flat_map(|panel| panel.paper_points().iter().zip(panel.outline()));
    let found = corners.filter(|(point, _)| point.distance(on_paper) < 1e-9).map(|(_, &place)| place).next();
    found.expect("a panel has a corner at the point")
}

#[test]
fn a_fold_is_locked_by_a_later_fold_only_while_that_is_closed() {
    // A strip of 5 cm folded up along the bottom edge, then the sheet folded
    // in half across the strip.
    let strip = valley(LineSpec::Through(PaperPoint(DVec2::new(W, 0.05)), PaperPoint(DVec2::new(0.0, 0.05))));
    let packet = folded(vec![strip, half()]);
    // In the folded packet the two halves of the strip's crease lie on each
    // other, folded opposite ways: the strip cannot stand up.
    assert!(matches!(shape(&packet, &hinges(vec![open(0, 90.0)])), Err(ShapeError::Locked { step: 0, .. })));
    // Nor with the fold in half opened to a V, however flat.
    assert!(matches!(
        shape(&packet, &hinges(vec![open(1, 1.0), open(0, 90.0)])),
        Err(ShapeError::Locked { step: 0, .. })
    ));
    // With the fold in half opened flat, the crease is straight again and
    // the strip stands up on the whole width of the sheet.
    let plane = shape(&packet, &hinges(vec![open(1, 0.0), open(0, 90.0)])).unwrap();
    for corner in [DVec2::new(0.0, 0.0), DVec2::new(W, 0.0)] {
        assert!((place_of(&plane, corner).y - 0.05).abs() < 1e-3, "{corner}");
    }
    let span = place_of(&plane, DVec2::new(W, 0.297)).distance(place_of(&plane, DVec2::new(0.0, 0.297)));
    assert!((span - W).abs() < 1e-9);
    // The order in the list does not matter.
    assert_eq!(shape(&packet, &hinges(vec![open(0, 90.0), open(1, 0.0)])).unwrap(), plane);
    // The strip unfolded while the sheet stays folded in half: not by hand
    // either, the strip lies inside the fold.
    assert!(matches!(shape(&packet, &hinges(vec![open(0, 0.0)])), Err(ShapeError::Locked { step: 0, .. })));
}

#[test]
fn a_fold_does_not_unfold_under_paper_that_lies_on_it() {
    // Two strips of 70 mm folded in from the left and from the right. The
    // right one lies on the left one.
    let packet = folded(vec![valley(free(0.07, 0.0, 90.0)), valley(free(0.14, 0.0, 270.0))]);
    assert!(matches!(shape(&packet, &hinges(vec![open(0, 0.0)])), Err(ShapeError::Collides { step: 0, .. })));
    assert!(shape(&packet, &hinges(vec![open(1, 0.0)])).is_ok());
    assert!(shape(&packet, &hinges(vec![open(0, 0.0), open(1, 0.0)])).is_ok());
}

#[test]
fn a_bend_goes_with_the_paper_of_an_unfolded_fold() {
    // The sheet folded in half. The corner of the upper layer at (W, 0) of
    // the packet, the corner (0, 0) of the sheet, is bent up at a right
    // angle along a line 3 cm from it.
    let packet = folded(vec![half()]);
    let corner = Bend {
        line: free(W, 0.03, 225.0),
        direction: Direction::Valley,
        angle: Angle::from_degrees(90.0),
        flaps: FlapChoice::Only(vec![0]),
    };
    let tip_height = 0.03 / 2.0_f64.sqrt();
    let folded_shape = Shape { bends: vec![corner], ..Shape::default() };
    let tip = place_of(&shape(&packet, &folded_shape).unwrap(), DVec2::ZERO);
    assert!((tip.y - tip_height).abs() < 1e-3, "the tip stands {} above the packet", tip.y);
    // With the fold opened flat, the bend lies on the left half of the
    // sheet. That half was turned over, so the corner now points down.
    let unfolded = Shape { hinges: vec![open(0, 0.0)], ..folded_shape };
    let plane = shape(&packet, &unfolded).unwrap();
    let tip = place_of(&plane, DVec2::ZERO);
    assert!((tip.y + tip_height).abs() < 1e-3, "the tip stands {} above the sheet", tip.y);
    // The bend line has not moved on the paper.
    for on_the_line in [DVec2::new(0.03, 0.0), DVec2::new(0.0, 0.03)] {
        assert!(place_of(&plane, on_the_line).y.abs() < 1e-3);
    }
}

#[test]
fn a_fold_opens_when_no_later_fold_crosses_its_crease() {
    // The top left corner folded down, then the left half folded behind
    // the right. The corner's crease moves with the left half and stays a
    // straight line, so the corner still opens, away from the packet.
    let corner = valley(free(0.0, 0.25, 45.0));
    let behind = Step::Fold { line: free(W / 2.0, 0.0, 90.0), direction: Direction::Mountain, flaps: FlapChoice::All };
    let packet = folded(vec![corner.clone(), behind]);
    assert!(shape(&packet, &hinges(vec![open(0, 90.0)])).is_ok());
    assert!(shape(&packet, &hinges(vec![open(0, 0.0), open(1, 0.0)])).is_ok());
    // Folded in front instead, the corner lies between the two halves.
    let packet = folded(vec![corner, half()]);
    assert!(matches!(shape(&packet, &hinges(vec![open(0, 90.0)])), Err(ShapeError::Collides { step: 0, .. })));
    assert!(shape(&packet, &hinges(vec![open(0, 90.0), open(1, 0.0)])).is_ok());
}

#[test]
fn a_fold_laid_flat_again_has_no_hinge() {
    // A strip folded up along the bottom and folded back along the same line.
    let strip = valley(free(0.0, 0.1, 180.0));
    let back = Step::Fold { line: free(0.0, 0.1, 0.0), direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) };
    let packet = folded(vec![strip, back]);
    assert_eq!(packet.facets().iter().map(|f| f.packet_outline().area()).sum::<f64>(), Paper::A4_80.size.area());
    assert_eq!(shape(&packet, &hinges(vec![open(0, 90.0)])), Err(ShapeError::LaidFlat { step: 0 }));
    assert_eq!(shape(&packet, &hinges(vec![open(1, 90.0)])), Err(ShapeError::LaidFlat { step: 1 }));
}

#[test]
fn a_flap_whose_crease_is_covered_does_not_open() {
    // A strip folded up along the bottom, then the top folded down over the
    // strip and its crease.
    let strip = valley(free(0.0, 0.05, 180.0));
    let top = valley(free(0.0, 0.16, 0.0));
    let packet = folded(vec![strip, top]);
    for degrees in [0.0, 90.0, 179.0] {
        assert!(matches!(shape(&packet, &hinges(vec![open(0, degrees)])), Err(ShapeError::Collides { step: 0, .. })));
    }
    assert!(shape(&packet, &hinges(vec![open(1, 90.0)])).is_ok());
    // With the top out of the way, the strip opens.
    assert!(shape(&packet, &hinges(vec![open(0, 90.0), open(1, 90.0)])).is_ok());
    assert!(shape(&packet, &hinges(vec![open(0, 0.0), open(1, 0.0)])).is_ok());
}

#[test]
fn flaps_that_end_up_apart_open_together() {
    // A strip folded up along the bottom, then the top folded down onto the
    // strip's far end. The top does not reach the strip's crease.
    let strip = valley(free(0.0, 0.1, 180.0));
    let top = valley(free(0.0, 0.22, 0.0));
    let packet = folded(vec![strip, top]);
    for degrees in [0.0, 90.0] {
        assert!(shape(&packet, &hinges(vec![open(0, degrees), open(1, degrees)])).is_ok(), "both at {degrees}°");
    }
    assert!(shape(&packet, &hinges(vec![open(1, 90.0)])).is_ok());
    // Standing at a right angle, the strip is clear of the top. The check
    // looks at the finished shape, not at the way there.
    assert!(shape(&packet, &hinges(vec![open(0, 90.0)])).is_ok());
    // Lifted by a tenth of a degree, the strip cuts through the top lying
    // on it, 57 mm from the crease.
    assert!(matches!(shape(&packet, &hinges(vec![open(0, 179.9)])), Err(ShapeError::Collides { step: 0, .. })));
}

#[test]
fn two_opened_flaps_must_not_cross() {
    // Two strips of 70 mm folded in from the left and from the right. The
    // right one lies on the left one.
    let left = valley(free(0.07, 0.0, 90.0));
    let right = valley(free(0.14, 0.0, 270.0));
    let packet = folded(vec![left, right]);
    let both = |lower: f64, upper: f64| shape(&packet, &hinges(vec![open(0, lower), open(1, upper)]));
    // Upright, they stand 70 mm apart.
    assert!(both(90.0, 90.0).is_ok());
    // The lower strip leans toward the upper one and ends 9 mm before it.
    assert!(both(150.0, 90.0).is_ok());
    // Each lifted by 30°, they cross like scissors.
    assert!(matches!(both(150.0, 150.0), Err(ShapeError::Collides { .. })));
    // The lower strip cannot lift while the upper one lies on it.
    assert!(matches!(shape(&packet, &hinges(vec![open(0, 90.0)])), Err(ShapeError::Collides { step: 0, .. })));
    assert!(shape(&packet, &hinges(vec![open(1, 90.0)])).is_ok());
}

/// True if the plane is the unfolded sheet again: any two corners are as far
/// apart in space as on the paper, up to the height of a stack of layers.
fn is_the_flat_sheet(plane: &PlaneGeometry) -> bool {
    let corners: Vec<(DVec3, DVec2)> = plane
        .panels()
        .iter()
        .flat_map(|panel| panel.outline().iter().copied().zip(panel.paper_points().iter().copied()))
        .collect();
    let stack = 8.0 * plane.paper().thickness.metres();
    corners.iter().all(|(p, on_paper)| {
        corners.iter().all(|(q, other)| (p.distance(*q) - on_paper.distance(*other)).abs() < stack)
    })
}

#[test]
fn opening_every_fold_gives_the_flat_sheet_again() {
    // Folded in half, then one wing folded to each side: the wing of the
    // upper half opens inside the centre fold.
    let upper_wing =
        Step::Fold { line: free(0.13, 0.0, 270.0), direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) };
    let lower_wing =
        Step::Fold { line: free(0.13, 0.0, 270.0), direction: Direction::Mountain, flaps: FlapChoice::All };
    let packet = folded(vec![half(), upper_wing, lower_wing]);
    assert_eq!(packet.facets().len(), 4);
    let flat = shape(&packet, &hinges(vec![open(0, 0.0), open(1, 0.0), open(2, 0.0)])).unwrap();
    assert!(is_the_flat_sheet(&flat));
    // The wings alone: a strip of four layers with a wing on each side.
    let wings = shape(&packet, &hinges(vec![open(1, 0.0), open(2, 0.0)])).unwrap();
    assert!(!is_the_flat_sheet(&wings));
    // Pressed flat is the same as not opened.
    let pressed = shape(&packet, &hinges(vec![open(0, 180.0), open(1, 180.0), open(2, 180.0)])).unwrap();
    assert_eq!(pressed, shape(&packet, &Shape::default()).unwrap());

    // A corner folded in before the fold in half opens inside it too.
    let corner = valley(free(0.0, 0.25, 45.0));
    let behind = Step::Fold { line: free(W / 2.0, 0.0, 90.0), direction: Direction::Mountain, flaps: FlapChoice::All };
    let packet = folded(vec![corner, behind]);
    assert!(is_the_flat_sheet(&shape(&packet, &hinges(vec![open(0, 0.0), open(1, 0.0)])).unwrap()));
}

#[test]
fn a_fold_opened_almost_flat_lies_where_it_lies_opened_flat() {
    // The crease of step 1 lies inside the flap of step 2 and the other way
    // round, so with both opened every facet turns with one of them. Opened
    // flat, step 2 is unfolded first; at 0.25° it opens as a hinge after
    // step 1 is unfolded. The paper must not jump between the two.
    let text = include_str!("fuzz_findings/every_facet_turned_by_an_opened_fold_seed31.ron");
    let program = paper_fold::parse_program(text).unwrap();
    let packet = fold(&program).unwrap();
    let flat = shape(&packet, &hinges(vec![open(2, 0.0), open(1, 0.0)])).unwrap();
    let almost = shape(&packet, &hinges(vec![open(2, 0.25), open(1, 0.0)])).unwrap();
    // A turn of 0.25° moves a point 0.2 m from the crease by less than 1 mm.
    for (a, b) in corners(&flat).into_iter().zip(corners(&almost)) {
        assert!(a.distance(b) < 1e-3, "{a} and {b}");
    }
}

fn corners(plane: &PlaneGeometry) -> Vec<DVec3> {
    plane.panels().iter().flat_map(|panel| panel.outline().to_vec()).collect()
}

/// Review R8: the fold screen takes a hinge out of the program when its
/// slider reaches 180°. With step 2 opened flat, step 1 at 179° and step 1
/// shut must give the same plane up to the turn of 1°: a point 0.2 m from
/// the crease moves 3.5 mm. The anchor changed with the list of hinges, and
/// the plane moved by 0.21 m.
#[test]
fn a_hinge_taken_out_at_180_degrees_leaves_the_plane_in_place() {
    let text = include_str!("fuzz_findings/every_facet_turned_by_an_opened_fold_seed31.ron");
    let program = paper_fold::parse_program(text).unwrap();
    let packet = fold(&program).unwrap();
    let almost = shape(&packet, &hinges(vec![open(1, 179.0), open(2, 0.0)])).unwrap();
    let shut = shape(&packet, &hinges(vec![open(2, 0.0)])).unwrap();
    for (a, b) in corners(&almost).into_iter().zip(corners(&shut)) {
        assert!(a.distance(b) < 5e-3, "{a} and {b}");
    }
}

/// Everything a slider can do to a hinge: each fold of a program whose
/// opened folds turn every facet sweeps from 0° to 180° in steps of 1°,
/// each other fold shut, at a right angle or flat, and is then taken out of
/// the list. Between two neighbouring angles no corner moves further than
/// the turn of 1° carries a point of the sheet, plus the height of the
/// stack; taking a hinge at 180° out of the list changes nothing at all.
#[test]
fn no_slider_makes_the_plane_jump() {
    let text = include_str!("fuzz_findings/every_facet_turned_by_an_opened_fold_seed31.ron");
    let program = paper_fold::parse_program(text).unwrap();
    let packet = fold(&program).unwrap();
    let size = program.paper.size;
    let reach = size.width.hypot(size.height);
    let stack = packet.facets().len() as f64 * program.paper.thickness.metres();
    let folds = [0, 1, 2];
    // Shut (not listed), at a right angle, flat.
    let settings = [None, Some(90.0), Some(0.0)];
    let mut compared = 0;
    for &swept in &folds {
        let others: Vec<usize> = folds.iter().copied().filter(|&step| step != swept).collect();
        for (first, second) in settings.iter().flat_map(|&a| settings.iter().map(move |&b| (a, b))) {
            let with = |degrees: Option<f64>| {
                let list = [(others[0], first), (others[1], second), (swept, degrees)];
                let list = list.iter().filter_map(|&(step, angle)| angle.map(|angle| open(step, angle))).collect();
                shape(&packet, &hinges(list)).ok()
            };
            let others = (first, second);
            let planes: Vec<Option<PlaneGeometry>> =
                (0..=180).map(|degrees| with(Some(f64::from(degrees)))).chain([with(None)]).collect();
            let turn = 1f64.to_radians();
            for pair in planes.windows(2) {
                let (Some(a), Some(b)) = (&pair[0], &pair[1]) else { continue };
                compared += 1;
                for (a, b) in corners(a).into_iter().zip(corners(b)) {
                    assert!(a.distance(b) <= reach * turn + stack, "fold {swept}, others {others:?}: {a} and {b}");
                }
            }
            assert_eq!(planes[180], planes[181], "fold {swept}, others {others:?}: listed at 180° or left out");
        }
    }
    assert!(compared > 500, "only {compared} neighbouring shapes compared");
}

#[test]
fn up_says_which_side_of_the_packet_faces_up() {
    // The unfolded sheet, the nose at the middle of its top edge.
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let framed = |up: Up| {
        let orientation = Orientation { axis: LineSpec::Through(at(W / 2.0, 0.0), at(W / 2.0, 0.297)), up };
        shape(&sheet, &Shape { orientation, ..Shape::default() }).unwrap()
    };
    // Where the top left corner of the sheet lies in the plane frame, and
    // the direction in which the front of the sheet faces.
    let seen = |up: Up| {
        let plane = framed(up);
        let panel = &plane.panels()[0];
        let corner = panel.paper_points().iter().position(|p| p.distance(DVec2::new(0.0, 0.297)) < 1e-12).unwrap();
        let front = if panel.facing() == PaperSide::Front { panel.normal() } else { -panel.normal() };
        (panel.outline()[corner], front)
    };
    let close = |(corner, front): (DVec3, DVec3), expected_corner: DVec3, expected_front: DVec3| {
        corner.distance(expected_corner) < 1e-9 && front.distance(expected_front) < 1e-9
    };
    // `+x` is the nose, `+y` is up, `+z` is the right wing. The origin is
    // the tail end of the axis.
    let half = W / 2.0;
    assert!(close(seen(Up::TowardViewer), DVec3::new(0.297, 0.0, -half), DVec3::Y), "{:?}", seen(Up::TowardViewer));
    // Seen from below, left and right change places.
    assert!(close(seen(Up::AwayFromViewer), DVec3::new(0.297, 0.0, half), -DVec3::Y), "{:?}", seen(Up::AwayFromViewer));
    // The sheet stands on edge like a keel, its left edge up.
    assert!(close(seen(Up::LeftOfAxis), DVec3::new(0.297, half, 0.0), DVec3::Z), "{:?}", seen(Up::LeftOfAxis));
    assert!(close(seen(Up::RightOfAxis), DVec3::new(0.297, -half, 0.0), -DVec3::Z), "{:?}", seen(Up::RightOfAxis));
}

/// `Up::Turned` names any frame: without pitch its rolls of a quarter turn
/// are the four named directions, and a pitch lifts the nose out of the
/// packet.
#[test]
fn a_turned_frame_covers_the_named_ones_and_those_between() {
    let dart = Preset::ClassicDart.program();
    let packet = fold(&dart).unwrap();
    let framed = |up: Up| {
        let orientation = Orientation { axis: dart.shape.orientation.axis, up };
        shape(&packet, &Shape { orientation, ..dart.shape.clone() }).unwrap()
    };
    let turned = |pitch: f64, roll: f64| {
        framed(Up::Turned { pitch: Angle::from_degrees(pitch), roll: Angle::from_degrees(roll) })
    };
    let same = |a: &PlaneGeometry, b: &PlaneGeometry| {
        let corners = |plane: &PlaneGeometry| -> Vec<DVec3> {
            plane.panels().iter().flat_map(|panel| panel.outline().to_vec()).collect()
        };
        corners(a).iter().zip(corners(b)).all(|(a, b)| a.distance(b) < 1e-9)
    };
    assert!(same(&turned(0.0, 0.0), &framed(Up::TowardViewer)));
    assert!(same(&turned(0.0, 90.0), &framed(Up::LeftOfAxis)));
    assert!(same(&turned(0.0, -90.0), &framed(Up::RightOfAxis)));
    assert!(same(&turned(0.0, 180.0), &framed(Up::AwayFromViewer)));

    // The top left corner of the sheet lies 0.297 m ahead of the origin
    // and half a width to the left of the axis.
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let axis = LineSpec::Through(PaperPoint(DVec2::new(W / 2.0, 0.0)), PaperPoint(DVec2::new(W / 2.0, 0.297)));
    let (pitch, roll) = (30f64.to_radians(), 40f64.to_radians());
    let up = Up::Turned { pitch: Angle::from_radians(pitch), roll: Angle::from_radians(roll) };
    let plane = shape(&sheet, &Shape { orientation: Orientation { axis, up }, ..Shape::default() }).unwrap();
    let corner = place_of(&plane, DVec2::new(0.0, 0.297));
    assert!((corner.x - 0.297 * pitch.cos()).abs() < 1e-9, "the nose is pitched up: {corner}");
    let height = -0.297 * pitch.sin() * roll.cos() + W / 2.0 * roll.sin();
    assert!((corner.y - height).abs() < 1e-9, "up leans to the left of the axis: {corner}");
    assert!((corner.length() - DVec2::new(W / 2.0, 0.297).length()).abs() < 1e-9, "the frame only turns: {corner}");

    let not_a_number = Up::Turned { pitch: Angle::from_degrees(f64::NAN), roll: Angle::ZERO };
    let refused = shape(&sheet, &Shape { orientation: Orientation { axis, up: not_a_number }, ..Shape::default() });
    assert_eq!(refused, Err(ShapeError::Orientation(FoldError::LineUndefined)));
}

#[test]
fn a_valley_flap_rises_and_a_mountain_flap_drops() {
    let behind = Step::Fold { line: free(W / 2.0, 0.0, 90.0), direction: Direction::Mountain, flaps: FlapChoice::All };
    for (step, sign) in [(half(), 1.0), (behind, -1.0)] {
        let plane = shape(&folded(vec![step]), &hinges(vec![open(0, 90.0)])).unwrap();
        // Up is toward the viewer. The flap stands 105 mm high or deep.
        let heights = plane.panels().iter().flat_map(|p| p.outline()).map(|c| c.y * sign);
        let (lowest, highest) = heights.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), y| (lo.min(y), hi.max(y)));
        assert!((highest - W / 2.0).abs() < 1e-3 && lowest > -1e-3, "{lowest} to {highest}");
    }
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
    let plane = shape(&Packet::unfolded(Paper::A4_80).unwrap(), &strip).unwrap();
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
fn a_bend_must_not_pass_through_other_layers() {
    // Folded in half, the packet has two layers. A line near the open edges
    // has one flap per layer: the upper layer (0) and the lower one (1).
    let packet = folded(vec![half()]);
    let edge = |direction, flaps, degrees| Shape {
        bends: vec![Bend { line: free(0.15, 0.0, 270.0), direction, angle: Angle::from_degrees(degrees), flaps }],
        ..Shape::default()
    };
    let only = |flap| FlapChoice::Only(vec![flap]);
    for degrees in [5.0, 90.0, 180.0] {
        // The lower layer cannot bend up through the upper one, nor the
        // upper layer down through the lower one.
        let up_through = shape(&packet, &edge(Direction::Valley, only(1), degrees));
        assert!(matches!(up_through, Err(ShapeError::BendCollides { bend: 0, .. })), "{degrees}°");
        let down_through = shape(&packet, &edge(Direction::Mountain, only(0), degrees));
        assert!(matches!(down_through, Err(ShapeError::BendCollides { bend: 0, .. })), "{degrees}°");
        // Away from the other layer, or both layers together, is fine.
        assert!(shape(&packet, &edge(Direction::Valley, only(0), degrees)).is_ok());
        assert!(shape(&packet, &edge(Direction::Mountain, only(1), degrees)).is_ok());
        assert!(shape(&packet, &edge(Direction::Valley, FlapChoice::All, degrees)).is_ok());
    }
    // A valley bend lifts the edge toward the viewer, a mountain bend lowers it.
    for (direction, flap, sign) in [(Direction::Valley, 0, 1.0), (Direction::Mountain, 1, -1.0)] {
        let plane = shape(&packet, &edge(direction, only(flap), 90.0)).unwrap();
        let reach = plane.panels().iter().flat_map(|p| p.outline()).map(|c| c.y * sign).fold(0.0, f64::max);
        assert!((reach - 0.06).abs() < 1e-3, "{direction:?}: {reach}");
    }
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
