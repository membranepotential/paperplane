//! Fold steps through the public API: line constructions, flaps, and one test
//! per fold rule.

use paper_fold::{
    CreaseKind, Direction, FlapChoice, FoldError, FoldFailure, FoldProgram, HingeAngle, LandmarkKind, LineSpec,
    MirrorLine, Packet, Paper, PaperError, PaperPoint, ParseError, ProgramError, Shape, ShapeError, SheetSize, Step,
    flaps, fold_step, parse_program, resolve_line, shape,
};
use paper_geom::{Angle, DVec2, Grammage, Line2, Side, Thickness};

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
    fold_step(&Packet::unfolded(Paper::A4_80).unwrap(), &half).unwrap()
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
    let packet = fold_step(&Packet::unfolded(Paper::A4_80).unwrap(), &half).unwrap();
    assert_eq!(packet.facets()[0].moved_by, [0]);
    assert_eq!(packet.creases()[0].kind, CreaseKind::Mountain);
}

#[test]
fn a_line_parallel_to_a_fold_has_one_flap_per_layer() {
    let packet = folded_in_half();
    let found = flaps(&packet, &free(0.15, 0.0, 270.0)).unwrap();
    assert_eq!(found.len(), 2);
    // Top first: the half that was folded over.
    assert_eq!(found[0].facets, [1]);
    assert_eq!(found[1].facets, [0]);
}

#[test]
fn point_onto_moves_the_point_onto_the_target() {
    let packet = Packet::unfolded(Paper::A4_80).unwrap();
    let line = resolve_line(&packet, &LineSpec::PointOnto { moving: at(0.0, H), target: at(W, 0.0) }).unwrap().line;
    assert_eq!(line.side(DVec2::new(0.0, H)), Side::Left);
    assert!(line.reflect(DVec2::new(0.0, H)).distance(DVec2::new(W, 0.0)) < 1e-12);
}

#[test]
fn edge_onto_lays_the_top_edge_on_the_centre_line() {
    let packet = Packet::unfolded(Paper::A4_80).unwrap();
    let nose = at(W / 2.0, H);
    let spec = LineSpec::EdgeOnto { moving: (nose, at(0.0, H)), target: (nose, at(W / 2.0, 0.0)) };
    let line = resolve_line(&packet, &spec).unwrap().line;
    // The corner lands on the centre line, half a width below the top.
    assert_eq!(line.side(DVec2::new(0.0, H)), Side::Left);
    assert!(line.reflect(DVec2::new(0.0, H)).distance(DVec2::new(W / 2.0, H - W / 2.0)) < 1e-12);
}

#[test]
fn edge_onto_does_not_depend_on_the_order_of_the_points() {
    let packet = Packet::unfolded(Paper::A4_80).unwrap();
    let (nose, corner, tail) = (at(W / 2.0, H), at(0.0, H), at(W / 2.0, 0.0));
    let expected =
        resolve_line(&packet, &LineSpec::EdgeOnto { moving: (nose, corner), target: (nose, tail) }).unwrap().line;
    for (moving, target) in
        [((corner, nose), (nose, tail)), ((nose, corner), (tail, nose)), ((corner, nose), (tail, nose))]
    {
        let line = resolve_line(&packet, &LineSpec::EdgeOnto { moving, target }).unwrap().line;
        assert!(line.point().distance(expected.point()) < 1e-12 && line.dir().distance(expected.dir()) < 1e-12);
    }
    // The edges need not touch: the left half of the top edge onto the
    // lower part of the right side. The lines cross in the top right corner.
    let spec = LineSpec::EdgeOnto { moving: (at(0.0, H), at(0.05, H)), target: (at(W, 0.0), at(W, 0.1)) };
    let line = resolve_line(&packet, &spec).unwrap().line;
    // The fold runs through the corner at 45°, and the top edge lands on
    // the right side below the corner, where the target edge lies.
    assert!(line.signed_distance(DVec2::new(W, H)).abs() < 1e-12);
    assert!(line.reflect(DVec2::new(0.0, H)).distance(DVec2::new(W, H - W)) < 1e-12);
    assert_eq!(line.side(DVec2::new(0.0, H)), Side::Left);
    // An edge with its middle on the crossing could be laid either way.
    let across = LineSpec::EdgeOnto { moving: (at(0.0, 0.1), at(W, 0.1)), target: (at(W / 2.0, 0.0), at(W / 2.0, H)) };
    assert_eq!(resolve_line(&packet, &across), Err(FoldError::LineUndefined));
}

#[test]
fn edge_onto_a_parallel_edge_folds_halfway() {
    let packet = Packet::unfolded(Paper::A4_80).unwrap();
    let spec = LineSpec::EdgeOnto { moving: (at(0.0, 0.0), at(W, 0.0)), target: (at(0.0, H), at(W, H)) };
    let line = resolve_line(&packet, &spec).unwrap().line;
    assert!((line.point().y - H / 2.0).abs() < 1e-12);
    assert_eq!(line.side(DVec2::new(0.1, 0.0)), Side::Left);
}

#[test]
fn a_crease_leaves_a_guide_and_nothing_else() {
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let packet = fold_step(&sheet, &Step::Crease(LineSpec::Through(at(W / 2.0, 0.0), at(W / 2.0, H)))).unwrap();
    assert_eq!(packet.facets(), sheet.facets());
    let creases = packet.creases();
    assert_eq!(creases.len(), 1);
    assert_eq!(creases[0].kind, CreaseKind::Guide);
    // The ends of the guide become landmarks.
    let landmarks = packet.landmarks();
    let count = |kind: LandmarkKind| landmarks.iter().filter(|mark| mark.kind == kind).count();
    let end = landmarks.iter().find(|mark| mark.point.0.distance(DVec2::new(W / 2.0, H)) < 1e-12).unwrap();
    assert_eq!(end.kind, LandmarkKind::CreaseEnd);
    assert_eq!((count(LandmarkKind::SheetCorner), count(LandmarkKind::CreaseEnd)), (4, 2));
    // The middles: of the six stretches of the sheet's edge and of the guide.
    assert_eq!((count(LandmarkKind::EdgeMidpoint), count(LandmarkKind::CreaseMidpoint)), (6, 1));
    assert_eq!(count(LandmarkKind::CreaseCrossing), 0);
}

// One test per rule.

#[test]
fn rule_the_line_must_be_defined() {
    let packet = Packet::unfolded(Paper::A4_80).unwrap();
    let same_point = fold(LineSpec::Through(at(0.1, 0.1), at(0.1, 0.1)), Direction::Valley, FlapChoice::All);
    assert_eq!(fold_step(&packet, &same_point), Err(FoldError::LineUndefined));
    let off_sheet = fold(LineSpec::Through(at(0.1, 0.1), at(0.5, 0.1)), Direction::Valley, FlapChoice::All);
    assert_eq!(fold_step(&packet, &off_sheet), Err(FoldError::LineUndefined));
}

#[test]
fn rule_the_line_must_cross_the_paper() {
    let packet = Packet::unfolded(Paper::A4_80).unwrap();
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
    assert!(matches!(fold_step(&packet, &lower_up), Err(FoldError::Blocked { by: 1, .. })));
    let upper_down = fold(line, Direction::Mountain, FlapChoice::Only(vec![0]));
    assert!(matches!(fold_step(&packet, &upper_down), Err(FoldError::Blocked { by: 0, .. })));
    // The other way round both are free.
    assert!(fold_step(&packet, &fold(line, Direction::Valley, FlapChoice::Only(vec![0]))).is_ok());
    assert!(fold_step(&packet, &fold(line, Direction::Mountain, FlapChoice::Only(vec![1]))).is_ok());
}

#[test]
fn rule_the_fold_must_not_be_too_thick() {
    let cardboard =
        Paper { size: SheetSize::A4, grammage: Grammage::from_gsm(400.0), thickness: Thickness::from_mm(2.0) };
    let packet = Packet::unfolded(cardboard).unwrap();
    // Folding up a strip along the bottom edge; the strip is on the left of
    // a line that points in -x.
    let strip = |width: f64| fold(free(0.0, width, 180.0), Direction::Valley, FlapChoice::All);
    assert!(matches!(fold_step(&packet, &strip(0.005)), Err(FoldError::TooThick { layers: 1, .. })));
    assert!(fold_step(&packet, &strip(0.007)).is_ok());
    // Thin paper folds the narrow strip.
    assert!(fold_step(&Packet::unfolded(Paper::A4_80).unwrap(), &strip(0.005)).is_ok());
}

/// The tear rule cannot be broken by whole flaps; its test is in the crate,
/// see `a_partial_flap_would_tear`.
#[test]
fn whole_flaps_never_tear() {
    let packet = folded_in_half();
    let across = fold(free(0.0, 0.1, 0.0), Direction::Valley, FlapChoice::All);
    assert!(fold_step(&packet, &across).is_ok());
}

/// The numbers of corners of the facets, smallest first.
fn corner_counts(packet: &Packet) -> Vec<usize> {
    let mut counts: Vec<usize> = packet.facets().iter().map(|facet| facet.outline.vertices().len()).collect();
    counts.sort_unstable();
    counts
}

#[test]
fn a_line_right_beside_a_corner_goes_through_it() {
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    // The diagonal from the bottom left corner, aimed beside the top right corner.
    let aimed = |beside: f64| {
        let direction = Angle::from_radians(H.atan2(W - beside));
        fold(LineSpec::Free { point: DVec2::ZERO, direction }, Direction::Valley, FlapChoice::All)
    };
    assert_eq!(corner_counts(&fold_step(&sheet, &aimed(0.0)).unwrap()), [3, 3]);
    // A tenth of a micrometre beside the corner, the fold goes through the
    // corner all the same: two triangles, and no sliver.
    assert_eq!(corner_counts(&fold_step(&sheet, &aimed(1e-7)).unwrap()), [3, 3]);
    // A tenth of a millimetre beside it, the fold cuts the corner off.
    assert_eq!(corner_counts(&fold_step(&sheet, &aimed(1e-4)).unwrap()), [3, 4]);
    // A crease a tenth of a micrometre above the bottom edge is the edge.
    assert_eq!(fold_step(&sheet, &Step::Crease(free(0.0, 1e-7, 0.0))), Err(FoldError::LineMissesPaper));
}

/// The strip folded up from the bottom, and the top right corner of the
/// sheet folded onto a point `beside` (metres) left of the strip's corner at
/// (W, 0.1): two corners of different layers that lie this far apart.
fn two_close_corners(beside: f64) -> Packet {
    let strip = fold(LineSpec::Through(at(W, 0.05), at(0.0, 0.05)), Direction::Valley, FlapChoice::All);
    let corner = LineSpec::PointOnto { moving: at(W, H), target: at(W - beside, 0.1) };
    let packet = fold_step(&Packet::unfolded(Paper::A4_80).unwrap(), &strip).unwrap();
    fold_step(&packet, &fold(corner, Direction::Valley, FlapChoice::All)).unwrap()
}

#[test]
fn a_line_is_moved_onto_corners_only_if_it_stays_where_it_was_asked_for() {
    // The two corners lie 20 µm apart. A line through the strip's corner in
    // one of these directions crosses the folded corner and passes its tip
    // at less than a hundredth of a millimetre. The line through both
    // corners runs along the x axis, up to 30° away.
    let packet = two_close_corners(2e-5);
    for degrees in [152.0, 160.0, 170.0] {
        let line = free(W, 0.1, degrees);
        assert!(matches!(resolve_line(&packet, &line), Err(FoldError::Sliver { .. })), "{degrees}°");
        let step = fold(line, Direction::Valley, FlapChoice::All);
        assert!(matches!(fold_step(&packet, &step), Err(FoldError::Sliver { .. })), "{degrees}°");
    }
    // At 120° the line passes the other corner at 17 µm: far enough to
    // leave it alone.
    let clear = resolve_line(&packet, &free(W, 0.1, 120.0)).unwrap().line;
    assert!(clear.dir().distance(DVec2::from_angle(120.0_f64.to_radians())) < 1e-12);

    // Corners that lie far apart pull a line that passes both closely onto
    // them: the line turns by a few micrometres over the packet. The corners
    // of the strip lie at (0, 0.1) and (W, 0.1).
    let packet = two_close_corners(0.05);
    let beside = Line2::through(DVec2::new(0.0, 0.100004), DVec2::new(W, 0.099996)).unwrap();
    let asked = LineSpec::Free { point: beside.point(), direction: Angle::from_radians(beside.dir().to_angle()) };
    let moved = resolve_line(&packet, &asked).unwrap().line;
    assert!(moved.signed_distance(DVec2::new(0.0, 0.1)).abs() < 1e-12);
    assert!(moved.signed_distance(DVec2::new(W, 0.1)).abs() < 1e-12);
}

#[test]
fn point_onto_lands_within_two_hundredths_of_a_millimetre() {
    // The fold that puts (0.15, 0.06) on (0.18975, 0.169208) runs through
    // the strip's corner at 160° and 7 µm beside the other corner. The line
    // through both corners would put the point 49 mm beside its target.
    let packet = two_close_corners(2e-5);
    let onto = LineSpec::PointOnto { moving: at(0.15, 0.06), target: at(0.18975, 0.169208) };
    assert!(matches!(
        fold_step(&packet, &fold(onto, Direction::Valley, FlapChoice::All)),
        Err(FoldError::Sliver { .. })
    ));

    // On the Heavy-Nosed Plane the fold of the point to the bottom edge is
    // moved onto the corners of two flaps, 7.6 µm away. The point still
    // lands on its target within twice the finest detail.
    let program = paper_fold::Preset::HeavyNosed.program();
    let mut packet = Packet::unfolded(program.paper).unwrap();
    let mut moved_lines = 0;
    for step in &program.steps {
        let next = fold_step(&packet, step).unwrap();
        if let Step::Fold { line: LineSpec::PointOnto { moving, target }, .. } = *step {
            let (from, to) = (packet.locate(moving).unwrap(), packet.locate(target).unwrap());
            let exact = Line2::bisector(from, to).unwrap();
            let folded = resolve_line(&packet, &LineSpec::PointOnto { moving, target }).unwrap().line;
            moved_lines += usize::from(folded != exact);
            assert!(next.locate(moving).unwrap().distance(to) < 2e-5);
        }
        packet = next;
    }
    assert!(moved_lines > 0, "no fold of the preset is moved onto corners any more");
}

#[test]
fn rule_the_fold_must_not_cut_off_a_sliver() {
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    // A wedge of 1° folded over from the left edge. It ends in a point at
    // the bottom left corner.
    let wedge = fold(free(0.0, 0.0, 89.0), Direction::Valley, FlapChoice::All);
    let packet = fold_step(&sheet, &wedge).unwrap();
    // A line across the wedge at a height where it is 3 µm wide.
    let across = |height: f64| fold(free(0.0, height, 0.0), Direction::Valley, FlapChoice::All);
    assert!(matches!(fold_step(&packet, &across(0.0002)), Err(FoldError::Sliver { .. })));
    assert!(matches!(fold_step(&packet, &Step::Crease(free(0.0, 0.0002, 0.0))), Err(FoldError::Sliver { .. })));
    assert!(fold_step(&packet, &across(0.02)).is_ok());
    // A line through the corner, along the left edge at a very small angle,
    // is the edge.
    let along_the_edge = fold(free(0.0, 0.0, 89.9994), Direction::Valley, FlapChoice::All);
    assert_eq!(fold_step(&sheet, &along_the_edge), Err(FoldError::LineMissesPaper));
}

/// The position of the flap on `line` that holds `facet`.
fn flap_with(packet: &Packet, line: &LineSpec, facet: usize) -> usize {
    let found = flaps(packet, line).unwrap();
    found.iter().position(|flap| flap.facets.contains(&facet)).expect("the facet has paper on the left of the line")
}

#[test]
fn a_layer_that_stays_does_not_count_for_the_sliver_rule() {
    // The sheet folded in half, then a wedge of 0.3° of the upper layer
    // folded over along its free edge. The wedge ends in a point at (W, 0).
    let wedge = fold(free(W, 0.0, 270.3), Direction::Valley, FlapChoice::Only(vec![0]));
    let packet = fold_step(&folded_in_half(), &wedge).unwrap();
    // A line that cuts the corner at (W, 0) off, a millimetre above it. It
    // crosses the wedge where the wedge is 5 µm wide.
    let line =
        LineSpec::Free { point: DVec2::new(W, 0.001), direction: Angle::from_radians((-0.001_f64).atan2(-0.05)) };
    // Every layer folded: the wedge would get a crease across its tip.
    assert!(matches!(
        fold_step(&packet, &fold(line, Direction::Valley, FlapChoice::All)),
        Err(FoldError::Sliver { .. })
    ));
    assert!(matches!(fold_step(&packet, &Step::Crease(line)), Err(FoldError::Sliver { .. })));
    // The corner of the lower layer alone, folded underneath: the wedge
    // stays as it is, so it does not matter how the line crosses it.
    let lower = flap_with(&packet, &line, 0);
    let under = fold_step(&packet, &fold(line, Direction::Mountain, FlapChoice::Only(vec![lower]))).unwrap();
    assert_eq!(under.facets().len(), packet.facets().len() + 1);
}

#[test]
fn a_layer_that_stays_does_not_move_the_fold_line() {
    // Two corners of different layers lie 20 µm apart. No line through the
    // strip's corner at 160° passes the folded corner's tip well, so a
    // fold of all layers is refused.
    let packet = two_close_corners(2e-5);
    let line = free(W, 0.1, 160.0);
    assert!(matches!(
        fold_step(&packet, &fold(line, Direction::Valley, FlapChoice::All)),
        Err(FoldError::Sliver { .. })
    ));
    // The sheet and the strip alone fold underneath along the line as it was
    // asked for: the folded corner stays where it is.
    let sheet = flap_with(&packet, &line, 0);
    let under = fold_step(&packet, &fold(line, Direction::Mountain, FlapChoice::Only(vec![sheet]))).unwrap();
    // A point of the strip lands where the mirror across the 160° line puts it.
    let asked = Line2::new(DVec2::new(W, 0.1), DVec2::from_angle(160.0_f64.to_radians())).unwrap();
    let before = packet.locate(at(0.1, 0.01)).unwrap();
    assert!(under.locate(at(0.1, 0.01)).unwrap().distance(asked.reflect(before)) < 1e-12);
}

#[test]
fn a_point_right_beside_a_corner_means_the_corner() {
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let diagonal = |corner: PaperPoint| resolve_line(&sheet, &LineSpec::Through(at(0.0, 0.0), corner)).unwrap().line;
    // A coordinate rounded to five decimals.
    assert_eq!(diagonal(at(W - 4e-6, H)), diagonal(at(W, H)));
    assert_ne!(diagonal(at(W - 4e-5, H)), diagonal(at(W, H)));
    // So the fold through it makes two triangles, and no sliver.
    let step = fold(LineSpec::Through(at(0.0, 0.0), at(W - 4e-6, H)), Direction::Valley, FlapChoice::All);
    assert_eq!(corner_counts(&fold_step(&sheet, &step).unwrap()), [3, 3]);
}

#[test]
fn numbers_out_of_range_are_refused() {
    // A free line through a point too far away to compute with, after a
    // slanted fold that turned the facets.
    let slanted = fold_step(
        &Packet::unfolded(Paper::A4_80).unwrap(),
        &fold(free(0.1, 0.1, 30.0), Direction::Valley, FlapChoice::All),
    )
    .unwrap();
    for point in [DVec2::new(1.5e308, 0.0), DVec2::NAN, DVec2::new(f64::INFINITY, 0.0), DVec2::new(1e5, 0.0)] {
        let line = LineSpec::Free { point, direction: Angle::from_degrees(90.0) };
        assert_eq!(resolve_line(&slanted, &line), Err(FoldError::LineUndefined), "{point}");
        let step = fold(line, Direction::Valley, FlapChoice::All);
        assert_eq!(fold_step(&slanted, &step), Err(FoldError::LineUndefined), "{point}");
    }
    let no_direction = LineSpec::Free { point: DVec2::ZERO, direction: Angle::from_radians(f64::NAN) };
    assert_eq!(resolve_line(&slanted, &no_direction), Err(FoldError::LineUndefined));
    let beside = LineSpec::Through(at(0.0, 0.1), at(0.5, 0.1));
    assert_eq!(resolve_line(&slanted, &beside), Err(FoldError::LineUndefined));

    // A sheet without a size.
    for width in [0.0, -1.0, 1e-30, f64::NAN, f64::INFINITY] {
        let paper = Paper { size: SheetSize { width, height: H }, ..Paper::A4_80 };
        assert!(matches!(Packet::unfolded(paper), Err(PaperError::Size { .. })), "{width}");
        let program = FoldProgram { paper, steps: Vec::new(), shape: Shape::default(), mirror: MirrorLine::default() };
        assert!(matches!(paper_fold::fold(&program), Err(FoldFailure::Paper(PaperError::Size { .. }))), "{width}");
        assert!(matches!(program.validate(), Err(ProgramError::Paper(PaperError::Size { .. }))), "{width}");
    }

    // An angle that is not a number.
    let nan = HingeAngle { step: 0, angle: Angle::from_radians(f64::NAN) };
    let opened = Shape { hinges: vec![nan], ..Shape::default() };
    assert_eq!(shape(&folded_in_half(), &opened), Err(ShapeError::HingeAngleOutOfRange { step: 0 }));
}

#[test]
fn a_text_that_is_no_fold_program_is_refused() {
    assert!(matches!(parse_program(""), Err(ParseError::Syntax(_))));
    assert!(matches!(parse_program("(paper: 3)"), Err(ParseError::Syntax(_))));
    let sheet = |size: &str| {
        format!("(paper: (size: {size}, grammage: 80.0, thickness: 0.1), steps: [], shape: (hinges: [], bends: []))")
    };
    assert!(parse_program(&sheet("(width: 0.21, height: 0.297)")).is_ok());
    for size in ["(width: 0.0, height: 0.297)", "(width: 0.21, height: NaN)", "(width: inf, height: 0.297)"] {
        let error = parse_program(&sheet(size)).unwrap_err();
        assert!(matches!(error, ParseError::Invalid(ProgramError::Paper(PaperError::Size { .. }))), "{size}: {error}");
    }
    // The message says what is allowed.
    let message = parse_program(&sheet("(width: 0.0, height: 0.297)")).unwrap_err().to_string();
    assert_eq!(message, "the paper: a sheet of 0 m by 0.297 m: each side must be between 0.02 m and 2 m");
}
