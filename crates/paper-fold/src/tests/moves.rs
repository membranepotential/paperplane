//! Tucks (D43) and reverse folds (D44, D45), computed by hand on an A4
//! sheet, 0.21 m wide and 0.297 m high. Every packet also passes the checks
//! of the fuzz test, [`check_packet`]. Its layer order check shares no code
//! with the engine's layer rules; its checks of the crease pattern (Maekawa,
//! Kawasaki, the recorded crease kinds) read the pattern that the engine
//! builds from the packet.

use paper_geom::{Angle, ConvexPolygon, DVec2, Line2};

use super::fuzz::check_packet;
use crate::{
    CreaseKind, Direction, FlapChoice, FoldError, FoldProgram, HingeAngle, LineSpec, Location, MirrorLine, NoPartner,
    Packet, Paper, PaperPoint, ReverseWay, Shape, ShapeError, Step, fold_step, parse_program, partner, shape, symmetry,
};

const WIDTH: f64 = 0.21;
const HEIGHT: f64 = 0.297;

fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

fn through(a: (f64, f64), b: (f64, f64)) -> LineSpec {
    LineSpec::Through(PaperPoint(DVec2::new(a.0, a.1)), PaperPoint(DVec2::new(b.0, b.1)))
}

fn fold(line: LineSpec, direction: Direction) -> Step {
    Step::Fold { line, direction, flaps: FlapChoice::All }
}

/// Folds the steps one after the other and checks every packet.
fn folded(steps: &[Step]) -> Packet {
    steps.iter().fold(Packet::unfolded(Paper::A4_80).unwrap(), |packet, step| {
        let next = fold_step(&packet, step).unwrap_or_else(|error| panic!("{step:?} is refused: {error}"));
        check_packet(&next).unwrap_or_else(|why| panic!("after {step:?}: {why}"));
        next
    })
}

/// The packet outline of the facet that holds the paper point, from the
/// bottom up: its height in the packet and where it lies.
fn layer_of(packet: &Packet, x: f64, y: f64) -> (usize, ConvexPolygon) {
    let at = packet.facets().iter().position(|facet| facet.outline.contains(DVec2::new(x, y)));
    let at = at.unwrap_or_else(|| panic!("no facet holds ({x}, {y})"));
    (at, packet.facets()[at].packet_outline())
}

/// The bounding box of an outline, as (min, max).
fn extent(outline: &ConvexPolygon) -> (DVec2, DVec2) {
    let corners = outline.vertices().iter();
    corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), &corner| (lo.min(corner), hi.max(corner)))
}

fn close(a: DVec2, b: DVec2) -> bool {
    a.distance(b) < 1e-9
}

/// The kind of the crease on the sheet that covers the segment from `a` to `b`.
fn crease_kind(packet: &Packet, a: DVec2, b: DVec2) -> CreaseKind {
    let line = Line2::through(a, b).unwrap();
    let mid = (a + b) / 2.0;
    let covers = |crease: &&crate::Crease| {
        line.signed_distance(crease.from).abs() < 1e-9
            && line.signed_distance(crease.to).abs() < 1e-9
            && (crease.from - mid).dot(crease.to - mid) < 0.0
    };
    packet.creases().iter().find(covers).map(|crease| crease.kind).unwrap_or_else(|| panic!("no crease at {mid}"))
}

// Tucks.

/// The top of the sheet folded down: a layer from y = 0.103 to 0.2 on top
/// of the sheet, the roof of a pocket that opens downwards.
fn under_a_roof() -> Packet {
    folded(&[fold(free(0.0, 0.2, 0.0), Direction::Valley)])
}

#[test]
fn a_tuck_slides_under_the_layer_on_its_paper() {
    let roof = under_a_roof();
    // The bottom 8 cm turn up to y = 0.08 to 0.16, inside the pocket.
    let tuck = Step::Tuck { line: free(0.0, 0.08, 180.0), direction: Direction::Valley, flaps: FlapChoice::All };
    let packet = fold_step(&roof, &tuck).unwrap();
    check_packet(&packet).unwrap();

    let (sheet, _) = layer_of(&packet, 0.1, 0.15);
    let (flap, flap_outline) = layer_of(&packet, 0.1, 0.04);
    let (top, _) = layer_of(&packet, 0.1, 0.25);
    assert_eq!((sheet, flap, top), (0, 1, 2), "sheet, flap, roof from the bottom up");
    let (lo, hi) = extent(&flap_outline);
    assert!(close(lo, DVec2::new(0.0, 0.08)) && close(hi, DVec2::new(WIDTH, 0.16)), "the flap lies at {lo} to {hi}");
    assert_eq!(crease_kind(&packet, DVec2::new(0.0, 0.08), DVec2::new(WIDTH, 0.08)), CreaseKind::Valley);

    // A fold of the same flap lands on top of the roof.
    let fold = Step::Fold { line: free(0.0, 0.08, 180.0), direction: Direction::Valley, flaps: FlapChoice::All };
    let on_top = fold_step(&roof, &fold).unwrap();
    assert_eq!(layer_of(&on_top, 0.1, 0.04).0, 2);
}

#[test]
fn a_tuck_passes_the_roof_that_blocks_a_fold() {
    // The line y = 0.12 cuts the roof too; flap 1 is the sheet below it.
    // The roof lies on that flap, so a fold is blocked; a tuck slides under
    // it, but reaches past the closed end of the pocket at y = 0.2.
    let roof = under_a_roof();
    let line = free(0.0, 0.12, 180.0);
    let flaps = FlapChoice::Only(vec![1]);
    let fold = Step::Fold { line, direction: Direction::Valley, flaps: flaps.clone() };
    assert!(matches!(fold_step(&roof, &fold), Err(FoldError::Blocked { by: 1, .. })));

    let tuck = Step::Tuck { line, direction: Direction::Valley, flaps };
    let Err(FoldError::PassesThrough { by, at }) = fold_step(&roof, &tuck) else { panic!("the tuck folds") };
    // The sheet passes through the crease between the sheet and the roof.
    assert_eq!(by, 0);
    let Location { on_sheet: crate::Mark::Segment(a, b), .. } = at else { panic!("no stretch of a crease: {at:?}") };
    assert!((a.y - 0.2).abs() < 1e-9 && (b.y - 0.2).abs() < 1e-9, "the crease runs from {a} to {b}");
}

#[test]
fn a_tuck_under_no_roof_is_a_fold() {
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    for direction in [Direction::Valley, Direction::Mountain] {
        let tuck = Step::Tuck { line: free(0.0, 0.1, 180.0), direction, flaps: FlapChoice::All };
        let fold = Step::Fold { line: free(0.0, 0.1, 180.0), direction, flaps: FlapChoice::All };
        let (tucked, folded) = (fold_step(&sheet, &tuck).unwrap(), fold_step(&sheet, &fold).unwrap());
        assert_eq!(tucked.facets(), folded.facets());
    }
}

#[test]
fn a_mountain_tuck_lands_right_under_its_paper() {
    // The top folded behind, then the bottom tucked behind into that pocket.
    let behind = folded(&[fold(free(0.0, 0.2, 0.0), Direction::Mountain)]);
    let tuck = Step::Tuck { line: free(0.0, 0.08, 180.0), direction: Direction::Mountain, flaps: FlapChoice::All };
    let packet = fold_step(&behind, &tuck).unwrap();
    check_packet(&packet).unwrap();
    let order = [layer_of(&packet, 0.1, 0.25).0, layer_of(&packet, 0.1, 0.04).0, layer_of(&packet, 0.1, 0.15).0];
    assert_eq!(order, [0, 1, 2], "roof, flap, sheet from the bottom up");
}

#[test]
fn a_tuck_lands_under_the_whole_of_a_layer_that_lies_flat_across_a_crease() {
    // The bottom strip folded behind, the sheet folded in half and opened
    // again: the strip and the top part each lie flat across x = 0.105, the
    // strip at the back. The back corner of the strip is tucked into the
    // pocket between them. Its tip reaches across x = 0.105, so it must lie
    // under both facets of the top part, which are one layer (review of the
    // tucks, finding 1).
    let half = free(WIDTH / 2.0, 0.0, 270.0);
    let packet = folded(&[
        fold(free(0.0, 0.15, 180.0), Direction::Mountain),
        fold(half, Direction::Valley),
        Step::Fold {
            line: free(WIDTH / 2.0, 0.0, 90.0),
            direction: Direction::Valley,
            flaps: FlapChoice::Only(vec![0]),
        },
        Step::Tuck {
            line: free(WIDTH, 0.16, 305.5376777919744),
            direction: Direction::Valley,
            flaps: FlapChoice::Only(vec![1]),
        },
    ]);
    let (corner, outline) = layer_of(&packet, 0.2, 0.01);
    let (lo, hi) = extent(&outline);
    assert!(lo.x < WIDTH / 2.0 && hi.x > WIDTH / 2.0, "the tip reaches across the seam: {lo} to {hi}");
    let strip = layer_of(&packet, 0.15, 0.1).0;
    let top = [layer_of(&packet, 0.05, 0.25).0, layer_of(&packet, 0.15, 0.25).0];
    assert!(strip < corner && top.iter().all(|&layer| corner < layer), "strip {strip}, corner {corner}, top {top:?}");
}

// Reverse folds.

/// The sheet folded in half along its long centre line: the left half at
/// the bottom, the right half on top, the spine at x = 0.105.
fn in_half() -> Packet {
    folded(&[fold(free(WIDTH / 2.0, 0.0, 270.0), Direction::Valley)])
}

/// The spine meets the fold line here.
const V: DVec2 = DVec2::new(WIDTH / 2.0, 0.2);

/// A line through `V` whose tip side makes `theta` degrees with the spine
/// above `V`; the tip, on the side of the spine, moves.
fn reverse(theta: f64, way: ReverseWay) -> Step {
    Step::Reverse { line: free(V.x, V.y, 270.0 + theta), way, flaps: FlapChoice::All, spine: None }
}

#[test]
fn an_inside_reverse_fold_puts_the_tip_between_the_layers() {
    let packet = fold_step(&in_half(), &reverse(45.0, ReverseWay::Inside)).unwrap();
    check_packet(&packet).unwrap();
    // The left half on the sheet (x < 0.105) lies at the bottom, the right
    // half on top. The tips lie between the bodies: L l u U.
    let order = [(0.1, 0.1), (0.1, 0.29), (0.11, 0.29), (0.11, 0.1)].map(|(x, y)| layer_of(&packet, x, y).0);
    assert_eq!(order, [0, 1, 2, 3]);
    // The tip turns about the line at 45° to the spine: it now points left,
    // its spine along y = 0.2.
    let (lo, hi) = extent(&layer_of(&packet, 0.1, 0.29).1);
    assert!(close(lo, DVec2::new(0.008, 0.2)) && close(hi, DVec2::new(V.x, HEIGHT)), "the tip lies at {lo} to {hi}");

    // The spine is reversed on the tip; the two new creases are mirror
    // images in it, and both valley folds: three valleys and a mountain.
    let kind = |a: (f64, f64), b: (f64, f64)| crease_kind(&packet, DVec2::from(a), DVec2::from(b));
    assert_eq!(kind((V.x, 0.0), (V.x, V.y)), CreaseKind::Valley);
    assert_eq!(kind((V.x, V.y), (V.x, HEIGHT)), CreaseKind::Mountain);
    assert_eq!(kind((V.x, V.y), (0.008, HEIGHT)), CreaseKind::Valley);
    assert_eq!(kind((V.x, V.y), (0.202, HEIGHT)), CreaseKind::Valley);
}

#[test]
fn an_outside_reverse_fold_wraps_the_tip_around_the_layers() {
    // Outside, the line makes an obtuse angle with the spine of the tip, so
    // that the reversed spine points away from the body: here 135°, and
    // the tip points to the right, its spine along y = 0.2.
    let packet = fold_step(&in_half(), &reverse(135.0, ReverseWay::Outside)).unwrap();
    check_packet(&packet).unwrap();
    // l L U u.
    let order = [(0.1, 0.29), (0.1, 0.1), (0.11, 0.1), (0.11, 0.29)].map(|(x, y)| layer_of(&packet, x, y).0);
    assert_eq!(order, [0, 1, 2, 3]);
    let (lo, hi) = extent(&layer_of(&packet, 0.1, 0.29).1);
    assert!(close(lo, DVec2::new(0.0, 0.095)) && close(hi, DVec2::new(0.202, 0.2)), "the tip lies at {lo} to {hi}");
    // The spine is reversed on the tip, and both new creases are mountain
    // folds: three mountains and a valley.
    let kind = |a: (f64, f64), b: (f64, f64)| crease_kind(&packet, DVec2::from(a), DVec2::from(b));
    assert_eq!(kind((V.x, 0.0), (V.x, V.y)), CreaseKind::Valley);
    assert_eq!(kind((V.x, V.y), (V.x, HEIGHT)), CreaseKind::Mountain);
    assert_eq!(kind((V.x, V.y), (0.0, 0.095)), CreaseKind::Mountain);
    assert_eq!(kind((V.x, V.y), (WIDTH, 0.095)), CreaseKind::Mountain);
}

#[test]
fn a_reverse_fold_turns_the_tip_by_twice_the_angle_of_its_line() {
    let cases = [(20.0, ReverseWay::Inside), (60.0, ReverseWay::Inside), (90.0, ReverseWay::Inside)]
        .into_iter()
        .chain([(90.0, ReverseWay::Outside), (120.0, ReverseWay::Outside), (160.0, ReverseWay::Outside)]);
    for (theta, way) in cases {
        let packet = fold_step(&in_half(), &reverse(theta, way)).unwrap();
        check_packet(&packet).unwrap_or_else(|why| panic!("at {theta}°, {way:?}: {why}"));
        let tip = packet.facets().iter().find(|facet| facet.outline.contains(DVec2::new(0.104, 0.296))).unwrap();
        let spine = tip.placement.apply_dir(DVec2::Y);
        let turned = spine.angle_to(DVec2::Y).abs().to_degrees();
        let expected = if 2.0 * theta <= 180.0 { 2.0 * theta } else { 360.0 - 2.0 * theta };
        assert!((turned - expected).abs() < 1e-6, "at {theta}°, {way:?} the tip turns by {turned}°");
    }
}

#[test]
fn a_reverse_fold_the_wrong_way_for_its_angle_passes_through_paper() {
    // Inside at an obtuse angle, the tip would reach out through the spine
    // of the body; outside at an acute one, the body would reach out
    // through the spine of the tip.
    for (theta, way) in [(135.0, ReverseWay::Inside), (45.0, ReverseWay::Outside)] {
        let result = fold_step(&in_half(), &reverse(theta, way));
        assert!(matches!(result, Err(FoldError::PassesThrough { .. })), "{way:?} at {theta}°: {result:?}");
    }
}

#[test]
fn an_inside_reverse_fold_folds_beside_paper_it_does_not_touch() {
    // Review of the tucks, finding 2. The bottom of each layer of the flap
    // is a facet of its own; the tip lies between the layers in both cases.
    let order = |packet: &Packet, points: [(f64, f64); 4]| points.map(|(x, y)| layer_of(packet, x, y).0);
    let between = |[lower, l, u, upper]: [usize; 4]| lower < l.min(u) && l.max(u) < upper;

    // The left edge folded in, 5 cm away from a flap of two layers at x =
    // 0.15 to 0.17, whose tip is reversed.
    let strip = folded(&[
        fold(free(0.05, 0.0, 90.0), Direction::Valley),
        fold(free(0.17, 0.0, 270.0), Direction::Valley),
        Step::Fold { line: free(0.15, 0.0, 90.0), direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) },
        Step::Reverse {
            line: free(0.15, 0.28, 45.0),
            way: ReverseWay::Inside,
            flaps: FlapChoice::Only(vec![0]),
            spine: None,
        },
    ]);
    let layers = order(&strip, [(0.18, 0.1), (0.188, 0.296), (0.192, 0.296), (0.2, 0.1)]);
    assert!(between(layers), "body, tip, tip, body: {layers:?}");

    // A crease folded and laid back flat at y = 0.1 under the tip of a sheet
    // folded in half.
    let unfolded = folded(&[
        fold(free(0.0, 0.1, 180.0), Direction::Valley),
        Step::Fold { line: free(0.0, 0.1, 0.0), direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) },
        fold(free(WIDTH / 2.0, 0.0, 270.0), Direction::Valley),
        reverse(45.0, ReverseWay::Inside),
    ]);
    let layers = order(&unfolded, [(0.1, 0.15), (0.1, 0.29), (0.11, 0.29), (0.11, 0.15)]);
    assert!(between(layers), "body, tip, tip, body: {layers:?}");
}

#[test]
fn a_flap_without_a_spine_cannot_be_reversed() {
    // One layer of paper.
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    assert!(matches!(fold_step(&sheet, &reverse(45.0, ReverseWay::Inside)), Err(FoldError::NoSpine { .. })));
    // Two layers, but the line runs beside the spine: the two strips on its
    // left are joined to each other nowhere.
    let strips =
        Step::Reverse { line: free(0.05, 0.0, 90.0), way: ReverseWay::Inside, flaps: FlapChoice::All, spine: None };
    assert!(matches!(fold_step(&in_half(), &strips), Err(FoldError::NoSpine { .. })));
}

/// A sheet folded in half twice, and a line that cuts off the corner where
/// both folds end. Two folds run to the line, but the corner opens at one
/// place only (D110): between the two halves of the outer fold. The inner
/// fold lies inside each of them. Real paper reverses this corner: to the
/// outside, or to the inside with the corner on the other side of the
/// line. To the inside as the line is written, the corner would turn by
/// more than the fold allows and pass through the paper (D44).
#[test]
fn the_corner_of_a_sheet_folded_in_half_twice_is_reversed() {
    let quarters = folded(&[
        fold(free(WIDTH / 2.0, 0.0, 270.0), Direction::Valley),
        fold(free(0.0, 0.15, 180.0), Direction::Valley),
    ]);
    let corner = |degrees: f64, way: ReverseWay| Step::Reverse {
        line: free(0.08, 0.15, degrees),
        way,
        flaps: FlapChoice::All,
        spine: None,
    };
    for step in [corner(45.0, ReverseWay::Outside), corner(225.0, ReverseWay::Inside)] {
        let packet = fold_step(&quarters, &step).unwrap_or_else(|error| panic!("{step:?} is refused: {error:?}"));
        check_packet(&packet).unwrap_or_else(|why| panic!("after {step:?}: {why}"));
    }
    let through = fold_step(&quarters, &corner(45.0, ReverseWay::Inside));
    assert!(matches!(through, Err(FoldError::PassesThrough { .. })), "{through:?}");
}

#[test]
fn a_reverse_fold_cannot_open_and_holds_its_spine_shut() {
    let program = FoldProgram {
        paper: Paper::A4_80,
        steps: vec![fold(free(WIDTH / 2.0, 0.0, 270.0), Direction::Valley), reverse(30.0, ReverseWay::Inside)],
        shape: Shape::default(),
        mirror: MirrorLine::default(),
    };
    let packet = crate::fold(&program).unwrap();
    let open =
        |step: usize| Shape { hinges: vec![HingeAngle { step, angle: Angle::from_degrees(90.0) }], ..Shape::default() };
    assert!(matches!(shape(&packet, &open(1)), Err(ShapeError::Locked { step: 1, by: None })));
    assert!(matches!(shape(&packet, &open(0)), Err(ShapeError::Locked { step: 0, by: Some(1) })));

    // Flat, the fin stands in the plane of the keel at 2θ = 60° to the line
    // of its spine.
    let plane = shape(&packet, &Shape::default()).unwrap();
    let point = |x: f64, y: f64| {
        let panels = plane.panels().iter();
        let mut found = panels.flat_map(|panel| panel.paper_points().iter().zip(panel.outline()));
        found.find(|(paper, _)| paper.distance(DVec2::new(x, y)) < 1e-9).map(|(_, &at)| at).unwrap()
    };
    let (bottom, meet, tip) = (point(V.x, 0.0), point(V.x, V.y), point(V.x, HEIGHT));
    let fin = (tip - meet).angle_between(meet - bottom).to_degrees();
    assert!((fin - 60.0).abs() < 0.01, "the fin stands at {fin}°");

    // A later fold that moves a part of the paper at the crease of the
    // reverse fold is named: here the top layer of the keel, folded along
    // a line that crosses the fin.
    let mut program = program;
    program.steps.push(Step::Fold {
        line: free(0.06, 0.0, 90.0),
        direction: Direction::Valley,
        flaps: FlapChoice::Only(vec![0]),
    });
    let packet = crate::fold(&program).unwrap();
    assert!(matches!(shape(&packet, &open(1)), Err(ShapeError::Locked { step: 1, by: Some(2) })));
}

#[test]
fn a_reverse_fold_whose_spine_is_the_mirror_line_is_its_own_mirror_image() {
    let half = fold(free(WIDTH / 2.0, 0.0, 270.0), Direction::Valley);
    let packet = folded(std::slice::from_ref(&half));
    for (theta, way) in [(30.0, ReverseWay::Inside), (135.0, ReverseWay::Outside)] {
        let tail = reverse(theta, way);
        assert_eq!(partner(&packet, &MirrorLine::default(), &tail), Err(NoPartner::OwnMirrorImage), "{way:?}");
        let steps = vec![half.clone(), tail];
        let program =
            FoldProgram { paper: Paper::A4_80, steps, shape: Shape::default(), mirror: MirrorLine::default() };
        let symmetry = symmetry(&program).unwrap();
        assert!(symmetry.is_symmetric() && symmetry.pairs.is_empty(), "{way:?}: {symmetry:?}");
    }
}

#[test]
fn a_tuck_on_paper_folded_along_the_mirror_line_pairs_with_one_the_other_way() {
    // Folded in half along the mirror line, then the top corner of the upper
    // layer tucked. Its mirror image is the same corner of the lower layer,
    // which lies face down: seen from the front of the packet, it turns the
    // other way.
    let half = fold(free(WIDTH / 2.0, 0.0, 270.0), Direction::Valley);
    let packet = folded(std::slice::from_ref(&half));
    let corner = through((0.0, 0.25), (0.05, HEIGHT));
    let upper = Step::Tuck { line: corner, direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) };
    let lower = match partner(&packet, &MirrorLine::default(), &upper) {
        Ok(lower @ Step::Tuck { direction: Direction::Mountain, .. }) => lower,
        other => panic!("the partner is {other:?}"),
    };
    let steps = vec![half, upper, lower];
    let program = FoldProgram { paper: Paper::A4_80, steps, shape: Shape::default(), mirror: MirrorLine::default() };
    let symmetry = symmetry(&program).unwrap();
    assert!(symmetry.is_symmetric(), "{symmetry:?}");
    assert_eq!(symmetry.partner_of(1), Some(2));
}

#[test]
fn the_partner_of_a_reverse_fold_is_a_reverse_fold_the_same_way() {
    // The waterbomb base: the top folded behind along the line through the
    // crossing of the diagonals of the top square, then each side reversed
    // inside along a diagonal.
    let behind = fold(free(0.0, HEIGHT - WIDTH / 2.0, 0.0), Direction::Mountain);
    let base = folded(std::slice::from_ref(&behind));
    let left = Step::Reverse {
        line: through((0.0, HEIGHT - WIDTH), (WIDTH / 2.0, HEIGHT - WIDTH / 2.0)),
        way: ReverseWay::Inside,
        flaps: FlapChoice::All,
        spine: None,
    };
    let right = match partner(&base, &MirrorLine::default(), &left) {
        Ok(right @ Step::Reverse { way: ReverseWay::Inside, .. }) => right,
        other => panic!("the partner is {other:?}"),
    };
    let packet = folded(&[behind, left, right]);
    // A triangle with its tip at the crossing of the diagonals.
    let corners = packet.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
    let (lo, hi) = corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), c| (lo.min(c), hi.max(c)));
    assert!(close(lo, DVec2::new(0.0, 0.0)) && close(hi, DVec2::new(WIDTH, HEIGHT - WIDTH / 2.0)), "{lo} to {hi}");
}

#[test]
fn new_steps_read_back_from_text_exactly() {
    let program = FoldProgram {
        paper: Paper::A4_80,
        steps: vec![
            Step::Tuck {
                line: free(0.0, 0.08, 180.0),
                direction: Direction::Mountain,
                flaps: FlapChoice::Only(vec![1]),
            },
            Step::Reverse {
                line: through((0.0, 0.087), (0.105, 0.192)),
                way: ReverseWay::Outside,
                flaps: FlapChoice::All,
                spine: None,
            },
        ],
        shape: Shape::default(),
        mirror: MirrorLine::default(),
    };
    let text = ron::to_string(&program).unwrap();
    assert_eq!(parse_program(&text).unwrap(), program);
    // The form a person writes.
    let written = "(paper: (size: (width: 0.21, height: 0.297), grammage: 80.0, thickness: 0.1), shape: (hinges: [], bends: []), steps: [\
        Tuck(line: Free(point: (0.0, 0.08), direction: 180.0), direction: Valley, flaps: All), \
        Reverse(line: Through(((0.0, 0.087)), ((0.105, 0.192))), way: Inside, flaps: Only([0]))])";
    let read = parse_program(written).unwrap();
    assert!(matches!(read.steps[1], Step::Reverse { way: ReverseWay::Inside, .. }));
}

#[test]
fn a_tucked_flap_opens_like_a_fold_but_not_flat_under_its_roof() {
    let program = |steps: Vec<Step>| FoldProgram {
        paper: Paper::A4_80,
        steps,
        shape: Shape::default(),
        mirror: MirrorLine::default(),
    };
    let tuck = Step::Tuck { line: free(0.0, 0.08, 180.0), direction: Direction::Valley, flaps: FlapChoice::All };
    let open = |step: usize, degrees: f64| Shape {
        hinges: vec![HingeAngle { step, angle: Angle::from_degrees(degrees) }],
        ..Shape::default()
    };
    // At 0° the flap is unfolded on the flat packet like a fold, which the
    // roof blocks. Opened by a hinge, the flap ends above the roof's edge:
    // the engine checks the shape, not the way to it, as for folds (D45).
    let pocket = crate::fold(&program(vec![fold(free(0.0, 0.2, 0.0), Direction::Valley), tuck.clone()])).unwrap();
    let result = shape(&pocket, &open(1, 0.0));
    assert!(matches!(result, Err(ShapeError::Collides { step: 1, .. })), "{result:?}");
    assert!(shape(&pocket, &open(1, 90.0)).is_ok());
    let alone = crate::fold(&program(vec![tuck])).unwrap();
    assert!(shape(&alone, &open(0, 170.0)).is_ok());
}
