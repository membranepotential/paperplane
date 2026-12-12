//! The squash fold as two steps of the engine (D109,
//! `docs/folding/fold-moves.md`): an inside reverse fold on the line halfway
//! between the spine and the hinge, then a fold of one side over the hinge.
//! Every packet passes the checks of the fuzz test ([`check_packet`]): the
//! area, no torn crease, Maekawa and Kawasaki at every vertex, the recorded
//! crease, and the layer order by sample points, which shares no code with
//! the engine.

use paper_geom::{Angle, DVec2, Line2};

use super::fuzz::check_packet;
use crate::{
    Direction, FlapChoice, FoldError, FoldProgram, LineSpec, MirrorLine, Packet, Paper, PaperPoint, ReverseWay, Shape,
    SheetSize, SquashError, SquashFold, Step, WhyNoSpine, fold_step, parse_program, squash,
};

fn at(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

fn through(a: (f64, f64), b: (f64, f64)) -> LineSpec {
    LineSpec::Through(at(a.0, a.1), at(b.0, b.1))
}

fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

fn fold(line: LineSpec, direction: Direction) -> Step {
    Step::Fold { line, direction, flaps: FlapChoice::All }
}

fn crease(line: LineSpec) -> Step {
    Step::Crease(line)
}

/// A free line through a point given in millimetres.
pub(super) fn free_mm(x: f64, y: f64, degrees: f64) -> LineSpec {
    free(x / 1000.0, y / 1000.0, degrees)
}

fn through_mm(a: (f64, f64), b: (f64, f64)) -> LineSpec {
    through((a.0 / 1000.0, a.1 / 1000.0), (b.0 / 1000.0, b.1 / 1000.0))
}

/// Folds the steps one after the other and checks every packet.
pub(super) fn folded(paper: Paper, steps: &[Step]) -> Packet {
    steps.iter().fold(Packet::unfolded(paper).unwrap(), |packet, step| {
        let next = fold_step(&packet, step).unwrap_or_else(|error| panic!("{step:?} is refused: {error}"));
        check_packet(&next).unwrap_or_else(|why| panic!("after {step:?}: {why}"));
        next
    })
}

/// Squashes, and folds the two steps again one by one: they are steps of
/// the engine, each gives whole paper, and together the packet of the squash.
fn squashed(
    packet: &Packet,
    hinge: &LineSpec,
    flaps: FlapChoice,
    direction: Direction,
    spine: Option<PaperPoint>,
) -> SquashFold {
    let made = squash(packet, hinge, &flaps, direction, spine)
        .unwrap_or_else(|error| panic!("the squash is refused: {error:?}"));
    let [open, flatten] = &made.steps;
    assert!(matches!(open, Step::Reverse { way: ReverseWay::Inside, .. }), "{open:?}");
    assert!(matches!(flatten, Step::Fold { line, direction: over, .. } if line == hinge && *over == direction));
    let after = folded_on(&folded_on(packet, open), flatten);
    assert_eq!(after, made.after, "the two steps give the packet of the squash");
    made
}

fn folded_on(packet: &Packet, step: &Step) -> Packet {
    let next = fold_step(packet, step).unwrap_or_else(|error| panic!("{step:?} is refused: {error}"));
    check_packet(&next).unwrap_or_else(|why| panic!("after {step:?}: {why}"));
    next
}

/// The spines that a squash without a name is refused with, and why it
/// is refused.
fn spines_to_choose(packet: &Packet, hinge: &LineSpec, flaps: &FlapChoice) -> (WhyNoSpine, Vec<PaperPoint>) {
    match squash(packet, hinge, flaps, Direction::Valley, None) {
        Err(SquashError::Flap(FoldError::NoSpine { why, candidates, .. })) => (why, candidates),
        other => panic!("the squash without a spine is not refused for its spine: {other:?}"),
    }
}

/// Where a point of the paper lies on the packet, in every facet that holds it.
fn places(packet: &Packet, point: DVec2) -> Vec<DVec2> {
    let holds = |facet: &&crate::Facet| facet.outline.contains(point);
    packet.facets().iter().filter(holds).map(|facet| facet.placement.apply(point)).collect()
}

/// The smallest rectangle around the whole packet.
fn extent(packet: &Packet) -> (DVec2, DVec2) {
    let corners = packet.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
    corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), corner| (lo.min(corner), hi.max(corner)))
}

const SQUARE: Paper = Paper { size: SheetSize { width: 0.2, height: 0.2 }, ..Paper::A4_80 };

/// The square base: a square folded along its diagonal, then each of the
/// two flaps squashed on the line from the middle of the fold to the right
/// angle, one onto the packet and one under it. The four corners of the
/// sheet meet in one point and the packet is a square of half the side.
#[test]
fn two_squashes_make_the_square_base_of_a_triangle() {
    let triangle = folded(SQUARE, &[fold(through((0.0, 0.2), (0.2, 0.0)), Direction::Valley)]);
    let first = squashed(&triangle, &through((0.1, 0.1), (0.0, 0.0)), FlapChoice::All, Direction::Valley, None);
    // The reverse fold lies halfway between the spine and the hinge.
    let LineSpec::Free { point, direction } = *first.steps[0].line() else { panic!("{:?}", first.steps[0]) };
    assert!(point.distance(DVec2::new(0.1, 0.1)) < 1e-9 && (direction.degrees() - 270.0).abs() < 1e-9);
    // The far end of the spine, the corner (0.2, 0), lands on the hinge at (0, 0).
    assert!(places(&first.after, DVec2::new(0.2, 0.0)).iter().all(|place| place.length() < 1e-9));

    // The other flap lies under the squashed one. It goes under the packet.
    let hinge = through((0.0, 0.0), (0.1, 0.1));
    let other = crate::flaps(&first.after, &hinge).unwrap().len() - 1;
    let base = squashed(&first.after, &hinge, FlapChoice::Only(vec![other]), Direction::Mountain, None).after;
    let (lo, hi) = extent(&base);
    assert!(lo.length() < 1e-9 && hi.distance(DVec2::new(0.1, 0.1)) < 1e-9, "the base lies at {lo} to {hi}");
    for corner in [(0.0, 0.0), (0.2, 0.0), (0.0, 0.2), (0.2, 0.2)] {
        let places = places(&base, DVec2::new(corner.0, corner.1));
        assert!(places.iter().all(|place| place.length() < 1e-9), "the corner {corner:?} lies at {places:?}");
    }
    // Two flaps on each side of the hinge, four layers everywhere.
    for point in [DVec2::new(0.07, 0.03), DVec2::new(0.03, 0.07)] {
        assert_eq!(base.layers_at(point, crate::ViewFrom::Above).len(), 4, "at {point}");
    }
}

/// A flap whose spine meets the hinge at 70°: the tip of a sheet folded in
/// half, squashed on a slanted line.
#[test]
fn a_tip_squashes_on_a_slanted_hinge_with_its_spine_on_the_hinge() {
    let v = DVec2::new(0.105, 0.2);
    let in_half = folded(Paper::A4_80, &[fold(free(0.105, 0.0, 270.0), Direction::Valley)]);
    let made = squashed(&in_half, &free(v.x, v.y, 20.0), FlapChoice::All, Direction::Valley, None);
    let hinge = Line2::new(v, DVec2::from_angle(20f64.to_radians())).unwrap();
    for place in places(&made.after, DVec2::new(0.105, 0.297)) {
        assert!(hinge.signed_distance(place).abs() < 1e-9, "the tip of the spine lies at {place}");
    }
}

/// Paper with no fold that runs to the hinge is no flap to squash: one
/// layer of paper, and a sheet folded in half with the hinge along its fold.
#[test]
fn paper_without_a_spine_at_the_hinge_is_refused() {
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let one_layer = squash(&sheet, &free(0.105, 0.2, 20.0), &FlapChoice::All, Direction::Valley, None);
    assert!(
        matches!(&one_layer, Err(SquashError::Flap(FoldError::NoSpine { candidates, .. })) if candidates.is_empty()),
        "{one_layer:?}"
    );
    let in_half = folded(Paper::A4_80, &[fold(free(0.105, 0.0, 270.0), Direction::Valley)]);
    let beside = squash(&in_half, &free(0.05, 0.0, 90.0), &FlapChoice::All, Direction::Valley, None);
    assert!(matches!(beside, Err(SquashError::Flap(FoldError::NoSpine { .. }))), "{beside:?}");
    let no_line = squash(&in_half, &through((0.1, 0.1), (0.1, 0.1)), &FlapChoice::All, Direction::Valley, None);
    assert_eq!(no_line, Err(SquashError::Flap(FoldError::LineUndefined)));
}

/// Toda's Sky King up to its squash fold (step 10), on A4 landscape with
/// the nose on the left, as the reader of the step photos of source 41 of
/// `docs/research/08-planes-and-throws.md` gives it in millimetres
/// (derived numbers; see `docs/folding/fold-moves.md`). The hinge of the
/// squash stands at `kx` millimetres from the left edge.
fn sky_king_steps(kx: f64) -> Vec<Step> {
    vec![
        crease(free_mm(0.0, 105.0, 0.0)),
        fold(through_mm((0.0, 105.0), (105.0, 210.0)), Direction::Valley),
        fold(through_mm((105.0, 0.0), (0.0, 105.0)), Direction::Valley),
        fold(free_mm(135.8, 0.0, 90.0), Direction::Valley),
        crease(free_mm(135.8, 105.0, 45.0)),
        crease(free_mm(135.8, 105.0, 315.0)),
        fold(free_mm(135.8, 166.5, 22.5), Direction::Valley),
        fold(free_mm(240.8, 0.0, 180.0 - 22.5), Direction::Valley),
        fold(free_mm(135.8, 105.0, 45.0), Direction::Valley),
        fold(free_mm(135.8, 105.0, 135.0), Direction::Valley),
        crease(free_mm(kx, 0.0, 90.0)),
        fold(free_mm(0.0, 105.0, 180.0), Direction::Mountain),
    ]
}

const LANDSCAPE: Paper = Paper { size: SheetSize { width: 0.297, height: 0.21 }, ..Paper::A4_80 };

pub(super) fn sky_king_before_its_squash(kx: f64) -> Packet {
    folded(LANDSCAPE, &sky_king_steps(kx))
}

/// The spine among `spines` that lies on the keel of the packet, the line
/// through `on_keel` along `along`.
fn on_the_keel(packet: &Packet, spines: &[PaperPoint], on_keel: DVec2, along: DVec2) -> PaperPoint {
    let keel = Line2::new(on_keel, along).unwrap();
    let on_keel = |spine: &&PaperPoint| keel.signed_distance(packet.locate(**spine).unwrap()).abs() < 1e-9;
    let found: Vec<&PaperPoint> = spines.iter().filter(on_keel).collect();
    assert_eq!(found.len(), 1, "one of the spines {spines:?} lies on the keel");
    *found[0]
}

/// The Sky King folds through its squash fold, and does so with the hinge
/// 4 mm to either side: the source's numbers are read off photos and good
/// to about that.
///
/// The nose is folded on the keel and on two slanted lines, so it can open
/// at three places, and up to 166.6 mm each of them squashes: the paper
/// does not decide, and the squash names the keel.
///
/// Beyond 166.6 mm the corner flaps of the first two folds reach into the
/// tip, joined to it only through the body. They lie in the opening at the
/// slanted lines, and the keel is the one place that squashes. The paper
/// decides, and the squash needs no name (finding 2 of the review R26):
/// it gives the paper that the name of the keel gives.
#[test]
fn the_sky_king_squashes_with_its_hinge_four_millimetres_to_either_side() {
    let keel_of =
        |before: &Packet, spines: &[PaperPoint]| on_the_keel(before, spines, DVec2::new(0.0, 0.105), DVec2::X);
    // The nose, the far end of the spine, lands on the hinge.
    let nose_lies_on_the_hinge = |made: &SquashFold, kx: f64| {
        let nose = places(&made.after, DVec2::new(0.1358, 0.105));
        assert!(nose.iter().all(|place| (place.x - kx / 1000.0).abs() < 1e-9), "at {kx} mm the nose lies at {nose:?}");
    };
    for kx in [162.55, 166.55] {
        let before = sky_king_before_its_squash(kx);
        let hinge = free_mm(kx, 105.0, 90.0);
        let (refused, spines) = spines_to_choose(&before, &hinge, &FlapChoice::All);
        assert_eq!((refused, spines.len()), (WhyNoSpine::Several, 3), "at {kx} mm the nose can open at {spines:?}");
        let keel = keel_of(&before, &spines);
        nose_lies_on_the_hinge(&squashed(&before, &hinge, FlapChoice::All, Direction::Valley, Some(keel)), kx);
    }
    let before = sky_king_before_its_squash(170.55);
    let hinge = free_mm(170.55, 105.0, 90.0);
    let made = squashed(&before, &hinge, FlapChoice::All, Direction::Valley, None);
    let named = made.steps[0].spine().expect("the reverse fold of a squash names its spine");
    assert_eq!(keel_of(&before, &[named]), named);
    assert_eq!(squashed(&before, &hinge, FlapChoice::All, Direction::Valley, Some(named)), made);
    nose_lies_on_the_hinge(&made, 170.55);
}

/// The breaking test for a hinge that the reverse fold moves (finding 3 of
/// the review R26). The hinge is built by laying a point of the flap onto
/// a point of the body. The reverse fold that opens the flap moves the
/// first point, so the construction gives another line on the opened
/// packet. The fold over the hinge then states the hinge as a free line
/// where it lay, and the squash is the squash on that line.
#[test]
fn a_hinge_built_on_paper_that_the_reverse_fold_moves_is_stated_as_a_free_line() {
    let v = DVec2::new(0.105, 0.2);
    let in_half = folded(Paper::A4_80, &[fold(free(0.105, 0.0, 270.0), Direction::Valley)]);
    // Two points of the lower layer that are mirror images in the line
    // through `v` at 20 degrees, the first of them between that line and the keel.
    let from_v = |degrees: f64| PaperPoint(v + 0.05 * DVec2::from_angle(degrees.to_radians()));
    let hinge = LineSpec::PointOnto { moving: from_v(140.0), target: from_v(-100.0) };
    let made = squash(&in_half, &hinge, &FlapChoice::All, Direction::Valley, None).unwrap();
    let [open, flatten] = &made.steps;
    let opened = folded_on(&in_half, open);
    assert_eq!(folded_on(&opened, flatten), made.after, "the two steps give the packet of the squash");

    // On the opened packet the construction turns the line about `v`, by 5 degrees.
    let lay = Line2::new(v, DVec2::from_angle(20f64.to_radians())).unwrap();
    let now = crate::resolve_line(&opened, &hinge).unwrap().constructed;
    assert!(now.dir().perp_dot(lay.dir()).abs() > 0.05, "the construction still gives {now:?}");
    let Step::Fold { line: LineSpec::Free { point, direction }, .. } = flatten else { panic!("{flatten:?}") };
    assert!(point.distance(v) < 1e-9 && (direction.degrees() - 20.0).abs() < 1e-9, "through the corner: {flatten:?}");
    let on_the_free_line = squashed(&in_half, &free(v.x, v.y, 20.0), FlapChoice::All, Direction::Valley, None);
    assert_eq!(made.after.facets().len(), on_the_free_line.after.facets().len());
    for place in places(&made.after, DVec2::new(0.105, 0.297)) {
        assert!(lay.signed_distance(place).abs() < 1e-9, "the tip of the spine lies at {place}");
    }
}

/// Collins' Boomerang up to its squash fold (steps 6A and 6B): US Letter
/// folded in half to 215.9 by 139.7 mm, the corner at the fold squashed
/// on a slanted hinge from the fold to the far corner of the edge, with
/// one layer in each side and 68.9° between spine and hinge. Millimetres
/// as the reader of the step photos gives them (derived; see
/// `docs/folding/fold-moves.md`).
#[test]
fn the_boomerang_folds_up_to_and_including_its_squash_fold() {
    let letter = Paper { size: SheetSize { width: 0.2159, height: 0.2794 }, ..Paper::A4_80 };
    let (v, far) = ((53.98, 139.7), (0.0, 279.4));
    let in_half = folded(letter, &[fold(free_mm(0.0, 139.7, 180.0), Direction::Valley)]);
    let made = squashed(&in_half, &through_mm(v, far), FlapChoice::All, Direction::Valley, None);
    // The reverse fold moves all the paper on its line and says so; the
    // fold moves one of the two flaps that lie on the hinge after it.
    assert!(matches!(&made.steps[0], Step::Reverse { flaps: FlapChoice::All, .. }), "{:?}", made.steps[0]);
    assert!(matches!(&made.steps[1], Step::Fold { flaps: FlapChoice::Only(one), .. } if one.len() == 1));
    // The end of the spine, the corner at the fold, lands on the hinge.
    let hinge = DVec2::new(far.0 - v.0, far.1 - v.1).normalize();
    for place in places(&made.after, DVec2::new(0.0, 0.1397)) {
        let from_v = place - DVec2::new(v.0, v.1) / 1000.0;
        assert!(from_v.perp_dot(hinge).abs() < 1e-9, "the corner lies at {place}");
        assert!((from_v.length() - 0.05398).abs() < 1e-9, "the corner lies at {place}");
    }
}

/// Collins' Suzy Lock up to its squash fold (step 8A), on US Letter
/// portrait with the nose up, in millimetres as the reader of the step
/// photos gives them (derived). The keel is at x = 107.95 mm, the hinge of
/// the squash at y = 150 mm.
pub(super) fn suzy_lock_before_its_squash() -> Packet {
    let letter = Paper { size: SheetSize { width: 0.2159, height: 0.2794 }, ..Paper::A4_80 };
    let kx = 107.95;
    folded(
        letter,
        &[
            crease(through_mm((0.0, 279.4), (215.9, 63.5))),
            crease(through_mm((215.9, 279.4), (0.0, 63.5))),
            fold(through_mm((0.0, 63.5), (89.4, 279.4)), Direction::Valley),
            fold(through_mm((126.5, 279.4), (215.9, 63.5)), Direction::Valley),
            fold(free_mm(0.0, 171.45, 0.0), Direction::Valley),
            fold(through_mm((0.0, 63.5), (kx, 171.45)), Direction::Valley),
            fold(through_mm((kx, 171.45), (215.9, 63.5)), Direction::Valley),
            crease(free_mm(0.0, 150.0, 0.0)),
            fold(free_mm(kx, 0.0, 90.0), Direction::Mountain),
        ],
    )
}

/// The breaking test of D110 for flaps that are joined to their side only
/// through the body: the corner layers of steps 2 to 4 of the Suzy Lock
/// lie between the layers of the nose. They go with the side they lie in.
#[test]
fn the_suzy_lock_squashes_with_the_corner_flaps_inside_its_sides() {
    let before = suzy_lock_before_its_squash();
    let hinge = free_mm(107.95, 150.0, 0.0);
    let (_, spines) = spines_to_choose(&before, &hinge, &FlapChoice::All);
    let keel = on_the_keel(&before, &spines, DVec2::new(0.10795, 0.0), DVec2::Y);
    let made = squashed(&before, &hinge, FlapChoice::All, Direction::Valley, Some(keel));
    // The nose, the far end of the spine, lands on the hinge.
    let nose = places(&made.after, DVec2::new(0.10795, 0.2794 - 0.10795));
    assert!(!nose.is_empty() && nose.iter().all(|place| (place.y - 0.15).abs() < 1e-9), "the nose lies at {nose:?}");
    // The reverse fold moved more flaps than the layers of the nose that
    // are joined at the keel: the corner flaps came along.
    let Step::Reverse { line, .. } = &made.steps[0] else { unreachable!() };
    let moved = crate::preview_step(&before, &made.steps[0]).unwrap().moving.len();
    assert!(crate::flaps(&before, line).unwrap().len() > 1 && moved > 2, "{moved} pieces moved");
}

/// The nose of a dart: both top corners folded to the centre line, the
/// sheet folded in half, the tip squashed. The squashed flap holds the
/// corner flaps inside it. Only the keel runs to the hinge, so the squash
/// needs no name for its spine.
#[test]
fn the_nose_of_a_dart_squashes_with_its_corner_flaps_inside() {
    let corner = |moving: (f64, f64)| Step::Fold {
        line: LineSpec::EdgeOnto {
            moving: (at(moving.0, moving.1), at(0.105, 0.297)),
            target: (at(0.105, 0.0), at(0.105, 0.297)),
        },
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let dart = folded(
        Paper::A4_80,
        &[corner((0.0, 0.297)), corner((0.21, 0.297)), fold(free(0.105, 0.0, 270.0), Direction::Valley)],
    );
    let made = squashed(&dart, &free(0.105, 0.2, 0.0), FlapChoice::All, Direction::Valley, None);
    for place in places(&made.after, DVec2::new(0.105, 0.297)) {
        assert!((place.y - 0.2).abs() < 1e-9, "the tip of the spine lies at {place}");
    }
}

/// The breaking test for torn paper (finding 2 of the review of the first
/// design): a sheet folded along its diagonal, an edge laid onto the
/// diagonal, and the corner squashed on a hinge that an older crease
/// crosses. The first design tore the paper at that crease. The two steps
/// are steps of the engine, so its rules hold for them: with all layers
/// the hinge has no paper to turn, and the top layer alone is held shut by
/// the layer folded over it.
#[test]
fn a_squash_across_an_older_crease_does_not_tear_the_paper() {
    let before = folded(
        Paper::A4_80,
        &[
            fold(through((0.0, 0.0), (0.21, 0.297)), Direction::Mountain),
            Step::Fold {
                line: LineSpec::EdgeOnto {
                    moving: (at(0.21, 0.0), at(0.21, 0.297)),
                    target: (at(0.0, 0.0), at(0.21, 0.297)),
                },
                direction: Direction::Valley,
                flaps: FlapChoice::All,
            },
            fold(LineSpec::PointOnto { moving: at(0.11560627034450872, 0.0), target: at(0.0, 0.0) }, Direction::Valley),
        ],
    );
    let hinge = through((0.05780313517225436, 0.0), (0.05780313517225435, 0.08175014831504544));
    for direction in [Direction::Valley, Direction::Mountain] {
        let all = squash(&before, &hinge, &FlapChoice::All, direction, None);
        assert_eq!(all, Err(SquashError::Flap(FoldError::LineMissesPaper)));
        let top = squash(&before, &hinge, &FlapChoice::Only(vec![0]), direction, None);
        let held_shut = |refused: &SquashError| {
            matches!(refused, SquashError::Flap(FoldError::NoSpine { why: WhyNoSpine::HeldShut, candidates, .. })
                if candidates.is_empty())
        };
        assert!(top.as_ref().is_err_and(held_shut), "{top:?}");
    }
}

/// The two steps of a squash go into a program as they are: it is valid,
/// reads back from its text with the name of the spine, and folds to the
/// packet of the squash.
#[test]
fn the_steps_of_a_squash_are_a_program() {
    let before = sky_king_before_its_squash(166.55);
    let hinge = free_mm(166.55, 105.0, 90.0);
    let (_, spines) = spines_to_choose(&before, &hinge, &FlapChoice::All);
    let keel = on_the_keel(&before, &spines, DVec2::new(0.0, 0.105), DVec2::X);
    let made = squashed(&before, &hinge, FlapChoice::All, Direction::Valley, Some(keel));
    assert!(matches!(&made.steps[0], Step::Reverse { spine: Some(spine), .. } if *spine == keel));
    let steps = sky_king_steps(166.55).into_iter().chain(made.steps.clone()).collect();
    let program = FoldProgram { paper: LANDSCAPE, steps, shape: Shape::default(), mirror: MirrorLine::default() };
    program.validate().unwrap();
    let text = ron::to_string(&program).unwrap();
    assert!(text.contains("spine:"), "{text}");
    let read = parse_program(&text).unwrap();
    assert_eq!(read, program);
    assert_eq!(crate::fold(&read).unwrap(), made.after);
}

/// Toda's Zero Fighter up to its squash fold (steps 1 to 8 of the book),
/// on A5 portrait with the nose at the bottom, in millimetres. Lines 1 to
/// 5 follow from the book's words. Lines 6 and 7 are constructions read
/// off its pictures, which give no numbers (see
/// `docs/folding/fold-moves.md`). Returns the packet and the height of the
/// hinge of the squash, line 7.
fn zero_fighter_before_its_squash() -> (Packet, f64) {
    let a5 = Paper { size: SheetSize { width: 0.148, height: 0.21 }, ..Paper::A4_80 };
    // The centre line, the fold of line 2, and the height at which line 3
    // meets the side edges.
    let (half, bottom, side) = (74.0, 81.75, 155.75);
    // Line 5 runs from the end of line 3 on the side edge to the bottom
    // edge, so that the corner lands on line 4, the line at 22.5°.
    let tan = 2f64.sqrt() - 1.0;
    let q = half * ((2.0 * tan).sqrt() - tan) / (2.0 - tan);
    // Line 6 runs through the points where the folded edges of line 5
    // cross the edges of the loose tip, whose point lies at 163.5 mm.
    let line_6 = 89.5 + (side - 89.5) / (1.0 + q / half);
    // Line 7 begins on the keel half as far from the nose as the folded
    // tip is long.
    let line_7 = bottom + (163.5 - line_6) / 2.0;
    let before = folded(
        a5,
        &[
            fold(through_mm((half, 0.0), (0.0, half)), Direction::Valley),
            fold(through_mm((148.0, half), (half, 0.0)), Direction::Valley),
            fold(free_mm(0.0, bottom, 180.0), Direction::Valley),
            crease(through_mm((half, bottom), (0.0, side))),
            crease(through_mm((148.0, side), (half, bottom))),
            fold(through_mm((q, bottom), (0.0, side)), Direction::Valley),
            fold(through_mm((148.0, side), (148.0 - q, bottom)), Direction::Valley),
            fold(through_mm((half, bottom), (0.0, side)), Direction::Valley),
            fold(through_mm((148.0, side), (half, bottom)), Direction::Valley),
            // The loose tip is the second flap from the top: the corner
            // flaps of line 3 lie higher in the pile, beside it.
            Step::Fold {
                line: free_mm(0.0, line_6, 0.0),
                direction: Direction::Valley,
                flaps: FlapChoice::Only(vec![1]),
            },
            fold(free_mm(half, 0.0, 270.0), Direction::Mountain),
            crease(free_mm(0.0, line_7, 180.0)),
        ],
    );
    (before, line_7)
}

/// The Zero Fighter folds through the squash fold of its nose lock (step
/// 9.1). Its nose is folded on the keel and on the two slanted folds of
/// line 3, as the nose of the Sky King: it opens at three places, and the
/// squash names the keel.
#[test]
fn the_zero_fighter_folds_up_to_and_including_its_squash_fold() {
    let (before, line_7) = zero_fighter_before_its_squash();
    let hinge = free_mm(0.0, line_7, 180.0);
    let (why, spines) = spines_to_choose(&before, &hinge, &FlapChoice::All);
    assert_eq!((why, spines.len()), (WhyNoSpine::Several, 3), "the nose can open at {spines:?}");
    let keel = on_the_keel(&before, &spines, DVec2::new(0.074, 0.0), DVec2::Y);
    let made = squashed(&before, &hinge, FlapChoice::All, Direction::Valley, Some(keel));
    // The nose, the far end of the spine, lands on the hinge.
    let nose = places(&made.after, DVec2::new(0.074, 0.08175));
    assert!(!nose.is_empty(), "no facet holds the nose");
    assert!(nose.iter().all(|place| (place.y - line_7 / 1000.0).abs() < 1e-9), "the nose lies at {nose:?}");
}
