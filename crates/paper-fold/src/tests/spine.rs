//! The rule of the reverse fold (D110, `crate::motion::Tip`): the tip opens
//! at one place between its layers, the paper below goes one way and the
//! paper above the other, and the two sides are joined only by folds on
//! one line that runs to the fold line. See
//! `docs/folding/tucks-and-reverse-folds.md`.
//!
//! These are the tests that would break the rule. Every packet passes the
//! checks of the fuzz test ([`check_packet`]), whose layer order check
//! shares no code with the engine.

use paper_geom::{Angle, DVec2, Line2, Side};

use super::fuzz::check_packet;
use super::squash::{folded, free_mm, sky_king_before_its_squash, suzy_lock_before_its_squash};
use crate::joined::{Joined, components, lies_on};
use crate::motion::{halves, same_line};
use crate::overlap::{edge_lines, overlap};
use crate::program::Motion;
use crate::squash::FoldCut;
use crate::{
    Direction, Facet, FlapChoice, FoldError, FoldProgram, LineError, LineSpec, Mark, MirrorLine, Packet, Paper,
    PaperPoint, ProgramError, ReverseWay, Shape, SquashError, SquashFold, Step, StepRefused, ViewFrom, WhyNoSpine,
    fold_step, parse_program, partner, squash,
};

const WIDTH: f64 = 0.21;
const HEIGHT: f64 = 0.297;

fn at(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

fn through(a: (f64, f64), b: (f64, f64)) -> LineSpec {
    LineSpec::Through(at(a.0, a.1), at(b.0, b.1))
}

fn fold(line: LineSpec, direction: Direction) -> Step {
    Step::Fold { line, direction, flaps: FlapChoice::All }
}

fn reverse(line: LineSpec, way: ReverseWay, spine: Option<PaperPoint>) -> Step {
    Step::Reverse { line, way, flaps: FlapChoice::All, spine }
}

fn a4(steps: &[Step]) -> Packet {
    folded(Paper::A4_80, steps)
}

/// The fold along the long centre line: the right half onto the left one,
/// the keel at x = 0.105.
fn in_half() -> Step {
    fold(free(WIDTH / 2.0, 0.0, 270.0), Direction::Valley)
}

/// The line of a reverse fold through the point of the keel at y = 0.2,
/// whose tip makes `theta` degrees with the keel above that point.
fn across_the_keel(theta: f64) -> LineSpec {
    free(WIDTH / 2.0, 0.2, 270.0 + theta)
}

fn folded_on(packet: &Packet, step: &Step) -> Packet {
    let next = fold_step(packet, step).unwrap_or_else(|error| panic!("{step:?} is refused: {error:?}"));
    check_packet(&next).unwrap_or_else(|why| panic!("after {step:?}: {why}"));
    next
}

/// The places to choose from that a reverse fold is refused with for the
/// reason `why`, and the place on the paper that the refusal names.
fn refused_for_its_spine(packet: &Packet, step: &Step, why: WhyNoSpine) -> (Vec<PaperPoint>, crate::Location) {
    match fold_step(packet, step) {
        Err(FoldError::NoSpine { at, why: found, candidates }) if found == why => (candidates, at),
        other => panic!("{step:?} is not refused for its spine as {why:?}: {other:?}"),
    }
}

/// The position in the pile of the facet that holds the point of the
/// sheet.
fn layer_of(packet: &Packet, x: f64, y: f64) -> usize {
    let holds = |facet: &Facet| facet.outline.contains(DVec2::new(x, y));
    packet.facets().iter().position(holds).unwrap_or_else(|| panic!("no facet holds ({x}, {y})"))
}

/// The paper as it lies, without the history of its steps: for every facet
/// where it lies, and the pile of facets at its middle from the bottom up.
/// Two packets with the same list are the same folded paper.
fn as_it_lies(packet: &Packet) -> Vec<String> {
    let name = |point: DVec2| format!("({:.7}, {:.7})", point.x, point.y);
    let mut facets: Vec<String> = packet
        .facets()
        .iter()
        .map(|facet| {
            let place = facet.packet_outline().centroid();
            let pile = packet.layers_at(place, ViewFrom::Below);
            let pile: Vec<String> =
                pile.iter().map(|layer| name(packet.facets()[layer.facet].outline.centroid())).collect();
            format!("{} at {} in {pile:?}", name(facet.outline.centroid()), name(place))
        })
        .collect();
    facets.sort();
    facets
}

// The same paper gives the same result.

/// A sheet folded in half with both wings folded down, the upper one
/// first or the lower one first.
fn with_wings(upper_first: bool) -> Packet {
    let line = || free(0.085, 0.0, 90.0);
    let (first, direction, then) = if upper_first {
        (0, Direction::Valley, Direction::Mountain)
    } else {
        (1, Direction::Mountain, Direction::Valley)
    };
    a4(&[in_half(), Step::Fold { line: line(), direction, flaps: FlapChoice::Only(vec![first]) }, fold(line(), then)])
}

/// The breaking test for a rule that reads the history of the paper
/// (finding 4 of the review of the first design, which let the newest fold
/// be the spine). The two wings folded in either order are the same paper.
/// A reverse fold of the corner at the keel answers the same for both: the
/// same refusal with the same places to choose from, and for each place
/// the same paper or the same refusal.
#[test]
fn the_same_paper_reverses_the_same_way_whatever_the_order_of_its_folds() {
    let (upper_first, lower_first) = (with_wings(true), with_wings(false));
    assert_eq!(as_it_lies(&upper_first), as_it_lies(&lower_first), "the two orders give the same paper");
    assert_ne!(upper_first, lower_first, "the two packets differ in their history");

    let corner = |spine| reverse(free(0.105, 0.06, 225.0), ReverseWay::Outside, spine);
    let (spines, _) = refused_for_its_spine(&upper_first, &corner(None), WhyNoSpine::Several);
    assert_eq!(refused_for_its_spine(&lower_first, &corner(None), WhyNoSpine::Several).0, spines);
    assert!(spines.len() > 1, "the corner opens at several places: {spines:?}");
    let mut folded = 0;
    for spine in spines {
        match (fold_step(&upper_first, &corner(Some(spine))), fold_step(&lower_first, &corner(Some(spine)))) {
            (Ok(one), Ok(other)) => {
                check_packet(&one).unwrap();
                assert_eq!(as_it_lies(&one), as_it_lies(&other), "named {spine:?}");
                folded += 1;
            }
            (Err(one), Err(other)) => {
                assert_eq!(std::mem::discriminant(&one), std::mem::discriminant(&other), "named {spine:?}")
            }
            (one, other) => panic!("named {spine:?} the two orders differ: {one:?} and {other:?}"),
        }
    }
    assert!(folded > 0, "no place folds");
}

// A tip that opens at several places.

/// The line of the reverse fold in the squash of the Sky King: through the
/// point of the keel at the hinge, at 45° to both.
fn sky_king_tip() -> (Packet, LineSpec) {
    (sky_king_before_its_squash(166.55), free_mm(166.55, 105.0, 135.0))
}

/// The same for the Suzy Lock.
fn suzy_lock_tip() -> (Packet, LineSpec) {
    (suzy_lock_before_its_squash(), free_mm(107.95, 150.0, 45.0))
}

/// The nose of the Sky King and of the Suzy Lock is folded on the keel
/// and on two slanted lines that all run to the fold line. Each of them is
/// a place where the nose can open, so the paper does not decide. Without
/// a name the fold is refused, and the refusal carries a point on each of
/// the three folds: one on the keel, two beside it. Named, each of the
/// three folds, and each gives other paper.
///
/// This is what the need for a name rests on: real paper can open at the
/// slanted folds too. The packets pass the layer order check.
#[test]
fn a_nose_that_opens_at_three_places_is_refused_with_them_and_folds_at_each_by_name() {
    let keels = [
        Line2::new(DVec2::new(0.0, 0.105), DVec2::X).unwrap(),
        Line2::new(DVec2::new(0.10795, 0.0), DVec2::Y).unwrap(),
    ];
    for ((before, line), keel) in [sky_king_tip(), suzy_lock_tip()].into_iter().zip(keels) {
        let tip = |spine| reverse(line, ReverseWay::Inside, spine);
        let (spines, place) = refused_for_its_spine(&before, &tip(None), WhyNoSpine::Several);
        assert_eq!(spines.len(), 3, "{spines:?}");
        assert!(matches!(place.on_sheet, Mark::Segment(..)), "the refusal names the second spine: {place:?}");
        let on_keel = |spine: &&PaperPoint| keel.signed_distance(before.locate(**spine).unwrap()).abs() < 1e-9;
        assert_eq!(spines.iter().filter(on_keel).count(), 1, "one of {spines:?} lies on the keel");
        let folded: Vec<Packet> = spines.iter().map(|&spine| folded_on(&before, &tip(Some(spine)))).collect();
        let lies: Vec<Vec<String>> = folded.iter().map(as_it_lies).collect();
        assert!(lies[0] != lies[1] && lies[1] != lies[2] && lies[0] != lies[2], "three places, three papers");
    }
}

/// The places of a refusal are told apart on the sheet, not on the folded
/// paper. A sheet folded in quarters has two folded edges on one line, one
/// in the lower two layers and one in the upper two. Its corner at the end
/// of that line opens at either. The two places are two points of the
/// sheet, more than 0.15 m apart, and one point of the folded paper, in
/// different layers. Each folds by name, to two different papers.
#[test]
fn two_places_to_open_can_lie_at_one_point_of_the_folded_paper() {
    let quarters = a4(&[fold(free(0.0, HEIGHT / 2.0, 180.0), Direction::Valley), in_half()]);
    let corner = |spine| reverse(through((0.03, HEIGHT / 2.0), (0.0, 0.12)), ReverseWay::Inside, spine);
    let (spines, _) = refused_for_its_spine(&quarters, &corner(None), WhyNoSpine::Several);
    let [one, other] = spines.as_slice() else { panic!("the corner opens at two places: {spines:?}") };
    assert!(one.0.distance(other.0) > 0.15, "{one:?} and {other:?} are two places of the sheet");
    let on_packet = |spine: &PaperPoint| quarters.locate(*spine).unwrap();
    assert!(on_packet(one).distance(on_packet(other)) < 1e-9, "and one place of the folded paper");
    let (at_one, at_other) = (folded_on(&quarters, &corner(Some(*one))), folded_on(&quarters, &corner(Some(*other))));
    assert_ne!(as_it_lies(&at_one), as_it_lies(&at_other));
}

// Where the rule differs from the rule before it (D44 on `main`).

/// A sheet folded in half, and the same with the free corner of both
/// layers folded over. The corner of the lower layer then lies on the
/// upper layer: it would have to go with both sides of the tip. It holds
/// the tip shut, as on real paper, and the refusal names it. The rule
/// before folded this.
#[test]
fn a_corner_folded_over_both_layers_holds_the_tip_shut() {
    let tip = |spine| reverse(through((0.0, 0.25), (WIDTH / 2.0, 0.15)), ReverseWay::Inside, spine);
    folded_on(&a4(&[in_half()]), &tip(None));

    let corner = fold(through((0.0, 0.27), (0.027, HEIGHT)), Direction::Valley);
    let held = a4(&[in_half(), corner]);
    for spine in [None, Some(at(WIDTH / 2.0, 0.25))] {
        let (spines, place) = refused_for_its_spine(&held, &tip(spine), WhyNoSpine::HeldShut);
        assert_eq!(spines, [], "the tip opens nowhere");
        let flap = &held.facets()[place.facet];
        assert!(flap.outline.contains(DVec2::new(0.005, 0.292)), "the corner of the lower layer holds it: {place:?}");
    }
    let cut = FoldCut::of(&held, &through((0.0, 0.25), (WIDTH / 2.0, 0.15)), &FlapChoice::All).unwrap();
    assert_eq!(against_the_old_rule(&cut, ReverseWay::Inside), Some(Against::SidesLieInEachOther));
}

/// A sheet folded so that the upper layer covers half of the lower one,
/// and the same with a far corner of the lower layer folded over, where
/// the upper layer does not reach. The corner touches nothing of the
/// upper layer, so the tip opens at the keel as before, and `Inside` puts
/// both tips between the two layers.
///
/// The rule before called the side with the topmost piece of the tip the
/// upper one. The corner is that piece, and it belongs to the lower
/// layer: with the corner folded, its `Inside` put the tip around the
/// layers.
#[test]
fn a_far_corner_folded_over_does_not_turn_inside_into_outside() {
    let keel = fold(free(0.14, 0.0, 270.0), Direction::Valley);
    let corner = fold(through((0.0, 0.26), (0.037, HEIGHT)), Direction::Valley);
    let line = || through((0.0, 0.22), (0.14, 0.16));
    let papers = [(a4(std::slice::from_ref(&keel)), Against::AsBefore), (a4(&[keel, corner]), Against::OtherSideBelow)];
    for (before, against) in papers {
        let cut = FoldCut::of(&before, &line(), &FlapChoice::All).unwrap();
        assert_eq!(against_the_old_rule(&cut, ReverseWay::Inside), Some(against));
        let after = folded_on(&before, &reverse(line(), ReverseWay::Inside, None));
        let layer = |x: f64, y: f64| layer_of(&after, x, y);
        let (lower_body, upper_body) = (layer(0.12, 0.05), layer(0.16, 0.05));
        for (x, y) in [(0.12, 0.28), (0.16, 0.28)] {
            assert!(lower_body < layer(x, y) && layer(x, y) < upper_body, "the tip at ({x}, {y}) lies outside");
        }
    }
}

/// The shortest random program of the third kind. The moved paper is two
/// flaps that no fold joins; each has a fold of its own on one line. The
/// rule before took them for the two halves of a flap. There is no spine
/// between them.
#[test]
fn two_flaps_that_no_fold_joins_are_no_tip() {
    let only_first =
        |line: LineSpec| Step::Fold { line, direction: Direction::Mountain, flaps: FlapChoice::Only(vec![0]) };
    let onto = |moving: (f64, f64), target: (f64, f64)| LineSpec::PointOnto {
        moving: at(moving.0, moving.1),
        target: at(target.0, target.1),
    };
    let before = a4(&[
        only_first(through((0.105, 0.297), (0.0, 0.1485))),
        only_first(onto((0.0, 0.22275), (0.0525, 0.297))),
        fold(onto((0.0, 0.278435606060606), (0.21, 0.06497537878787871)), Direction::Mountain),
    ]);
    let line = || through((0.1575, 0.297), (0.0, 0.28771780303030303));
    let (spines, _) = refused_for_its_spine(&before, &reverse(line(), ReverseWay::Outside, None), WhyNoSpine::NoFold);
    assert_eq!(spines, []);
    let cut = FoldCut::of(&before, &line(), &FlapChoice::All).unwrap();
    assert_eq!(against_the_old_rule(&cut, ReverseWay::Outside), Some(Against::NotJoined));
}

// What a name is.

/// A name is needed only where the tip opens at several places. Where it
/// opens at one, the name of that place folds the same paper as no name.
/// A point that lies on no fold of the tip names nothing: a point beside
/// the keel, and a point of the keel in the paper that stays. The refusal
/// then carries the place that can be named.
#[test]
fn a_name_must_lie_on_a_fold_of_the_tip_that_opens() {
    let before = a4(&[in_half()]);
    let tip =
        |spine: Option<(f64, f64)>| reverse(across_the_keel(45.0), ReverseWay::Inside, spine.map(|(x, y)| at(x, y)));
    let unnamed = folded_on(&before, &tip(None));
    assert_eq!(folded_on(&before, &tip(Some((0.105, 0.25)))), unnamed);
    for nothing in [(0.05, 0.29), (0.105, 0.1)] {
        let (spines, _) = refused_for_its_spine(&before, &tip(Some(nothing)), WhyNoSpine::NoFold);
        let [spine] = spines.as_slice() else { panic!("one place can be named: {spines:?}") };
        assert!((spine.0.x - 0.105).abs() < 1e-9 && spine.0.y > 0.2, "{spine:?} lies on the keel in the tip");
        assert_eq!(folded_on(&before, &reverse(across_the_keel(45.0), ReverseWay::Inside, Some(*spine))), unnamed);
    }
}

/// A crease that was folded and laid back flat crosses the tip at
/// y = 0.25. It cuts the keel in two folds on one line, and it runs to the
/// fold line itself. The keel is still one spine: both of its folds part,
/// and either of them names it. The flat crease is no place to open.
#[test]
fn a_keel_cut_in_two_by_a_flat_crease_is_one_spine() {
    let before = a4(&[
        fold(free(0.0, 0.25, 180.0), Direction::Valley),
        Step::Fold { line: free(0.0, 0.25, 0.0), direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) },
        in_half(),
    ]);
    let tip = |spine| reverse(across_the_keel(45.0), ReverseWay::Inside, spine);
    let packet = folded_on(&before, &tip(None));
    // The tips lie between the bodies, on both sides of the flat crease.
    let layer = |x: f64, y: f64| layer_of(&packet, x, y);
    let (lower_body, upper_body) = (layer(0.1, 0.1), layer(0.11, 0.1));
    for (x, y) in [(0.1, 0.22), (0.1, 0.29), (0.11, 0.22), (0.11, 0.29)] {
        assert!(lower_body < layer(x, y) && layer(x, y) < upper_body, "the tip at ({x}, {y}) lies outside");
    }
    for part_of_the_keel in [at(0.105, 0.22), at(0.105, 0.28)] {
        assert_eq!(folded_on(&before, &tip(Some(part_of_the_keel))), packet, "named {part_of_the_keel:?}");
    }
    // A point of the flat crease names no spine.
    let (spines, _) = refused_for_its_spine(&before, &tip(Some(at(0.09, 0.25))), WhyNoSpine::NoFold);
    assert_eq!(spines.len(), 1, "{spines:?}");
    // A squash reads the spine at the part of the keel that runs to the
    // hinge, whichever part names it.
    let squashed = |spine| squash(&before, &across_the_keel(45.0), &FlapChoice::All, Direction::Valley, spine).unwrap();
    assert_eq!(squashed(Some(at(0.105, 0.28))).after, squashed(None).after);
}

/// A strip folded over before the sheet is folded in half lies between
/// the two halves. It reaches into the tip, where it is joined to neither
/// half: it lies in the opening and could go with either side. The paper
/// does not decide, and the step cannot say, so the fold is refused at the
/// strip.
#[test]
fn a_layer_in_the_opening_that_is_joined_to_neither_side_is_refused() {
    let plain = a4(&[in_half()]);
    let tip = |spine| reverse(across_the_keel(20.0), ReverseWay::Inside, spine);
    folded_on(&plain, &tip(None));

    let with_strip = a4(&[fold(free(0.16, 0.0, 270.0), Direction::Valley), in_half()]);
    for spine in [None, Some(at(0.105, 0.25))] {
        let (spines, place) = refused_for_its_spine(&with_strip, &tip(spine), WhyNoSpine::LooseLayer);
        assert_eq!(spines, [], "the tip opens nowhere");
        let strip = &with_strip.facets()[place.facet];
        assert!(strip.outline.contains(DVec2::new(0.19, 0.25)), "the refusal names {place:?}");
    }
}

/// A corner folded over is joined to the sheet along its fold, which runs
/// to the fold line. But the corner lies wholly in the tip and hangs on no
/// paper that stays, so nothing turns it the other way: it is no side of a
/// reverse fold.
#[test]
fn a_side_that_hangs_on_no_paper_that_stays_is_refused() {
    let before = a4(&[fold(through((0.0, 0.2), (0.097, 0.297)), Direction::Valley)]);
    let tip = reverse(through((0.0, 0.2), (0.21, 0.15)), ReverseWay::Inside, None);
    let (spines, place) = refused_for_its_spine(&before, &tip, WhyNoSpine::SideNotHeld);
    assert_eq!(spines, []);
    assert!(before.facets()[place.facet].outline.contains(DVec2::new(0.02, 0.28)), "the refusal names {place:?}");
}

// The step and its file.

/// A program that names no spine means what it meant before the step
/// could name one: a file without the field reads as a step without a
/// name, and a step without a name is written without the field. A name
/// is read back exactly. A name off the sheet is no valid program.
#[test]
fn the_name_of_the_spine_is_optional_in_a_file() {
    let step = |spine| reverse(across_the_keel(45.0), ReverseWay::Inside, spine);
    let program = |spine| FoldProgram {
        paper: Paper::A4_80,
        steps: vec![in_half(), step(spine)],
        shape: Shape::default(),
        mirror: MirrorLine::default(),
    };
    let unnamed = ron::to_string(&program(None)).unwrap();
    assert!(!unnamed.contains("spine"), "{unnamed}");
    assert_eq!(parse_program(&unnamed).unwrap(), program(None));

    let named = ron::to_string(&program(Some(at(0.105, 0.25)))).unwrap();
    assert!(named.contains("spine:Some(((0.105,0.25)))"), "{named}");
    assert_eq!(parse_program(&named).unwrap(), program(Some(at(0.105, 0.25))));

    let off_sheet = program(Some(at(0.3, 0.25))).validate();
    assert_eq!(off_sheet, Err(ProgramError::Step { step: 1, error: LineError::PointOffSheet { x: 0.3, y: 0.25 } }));
}

/// The partner of a reverse fold that names its spine names the mirror
/// image of that point.
#[test]
fn the_partner_of_a_named_reverse_fold_names_the_mirrored_spine() {
    // The waterbomb base, as in the tests of the reverse fold.
    let behind = fold(free(0.0, HEIGHT - WIDTH / 2.0, 0.0), Direction::Mountain);
    let base = a4(std::slice::from_ref(&behind));
    let left = |spine| Step::Reverse {
        line: through((0.0, HEIGHT - WIDTH), (WIDTH / 2.0, HEIGHT - WIDTH / 2.0)),
        way: ReverseWay::Inside,
        flaps: FlapChoice::All,
        spine,
    };
    let unnamed = partner(&base, &MirrorLine::default(), &left(None)).unwrap();
    assert_eq!(unnamed.spine(), None);
    let spine = at(0.05, HEIGHT - WIDTH / 2.0);
    let named = partner(&base, &MirrorLine::default(), &left(Some(spine))).unwrap();
    let mirrored = named.spine().expect("the partner names its spine");
    assert!(mirrored.0.distance(DVec2::new(WIDTH - 0.05, HEIGHT - WIDTH / 2.0)) < 1e-12, "{mirrored:?}");
    assert_eq!(a4(&[behind.clone(), left(Some(spine)), named]), a4(&[behind, left(None), unnamed]));
}

// Random programs.

/// The rule that D110 replaced, as `main` had it (D44), kept as a
/// reference: exactly one line of folds in the tip runs to the fold line,
/// cut along it the tip falls into two parts, the lower one is the part
/// without the topmost piece, and each part hangs on paper that stays.
/// `None` where that rule refuses.
///
/// D110 answers the same wherever this rule answers, but for the three
/// kinds of [`Against`].
fn halves_by_the_old_rule(
    pieces: &[(&Facet, bool)],
    joined: &[Joined],
    line: &Line2,
    moving: &[usize],
) -> Option<[Vec<usize>; 2]> {
    let top = *moving.last()?;
    let on_packet = |joined: &Joined| {
        let placement = &pieces[joined.lower].0.placement;
        [joined.edge.0, joined.edge.1].map(|end| placement.apply(end))
    };
    let folded = |joined: &Joined| {
        let [from, to] = on_packet(joined);
        let side =
            |piece: usize, crease: &Line2| crease.signed_distance(pieces[piece].0.packet_outline().centroid()) > 0.0;
        Line2::through(from, to).filter(|crease| side(joined.lower, crease) == side(joined.upper, crease))
    };
    let inside: Vec<&Joined> =
        joined.iter().filter(|joined| pieces[joined.lower].1 && pieces[joined.upper].1).collect();
    let mut spines: Vec<Line2> = Vec::new();
    for joined in &inside {
        let Some(crease) = folded(joined) else { continue };
        let [a, b] = on_packet(joined).map(|end| line.side(end) == Side::On);
        if a != b && !spines.iter().any(|spine| same_line(spine, &crease)) {
            spines.push(crease);
        }
    }
    let [spine] = spines.as_slice() else { return None };
    let position = |piece: usize| moving.binary_search(&piece).unwrap_or_default();
    let on_spine = |joined: &Joined| on_packet(joined).iter().all(|&end| spine.side(end) == Side::On);
    let links = inside
        .iter()
        .filter(|joined| !(folded(joined).is_some() && on_spine(joined)))
        .map(|joined| (position(joined.lower), position(joined.upper)));
    let parts: Vec<Vec<usize>> = components(moving.len(), links)
        .into_iter()
        .map(|group| group.into_iter().map(|at| moving[at]).collect())
        .collect();
    let [lower, upper] = match <[Vec<usize>; 2]>::try_from(parts).ok()? {
        [first, second] if first.contains(&top) => [second, first],
        halves => halves,
    };
    let hangs = |members: &Vec<usize>| {
        joined.iter().any(|joined| {
            let (member, other) = if members.contains(&joined.lower) {
                (joined.lower, joined.upper)
            } else if members.contains(&joined.upper) {
                (joined.upper, joined.lower)
            } else {
                return false;
            };
            !pieces[other].1 && lies_on(pieces[member].0, joined.edge, line)
        })
    };
    (hangs(&lower) && hangs(&upper)).then_some([lower, upper])
}

/// How D110 answers where the old rule finds its two halves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Against {
    /// The same two sides, the same one below.
    AsBefore,
    /// The same two sides, the other one below. The old rule called the
    /// side with the topmost piece of the tip the upper one. That piece
    /// can belong to the side that lies under the other at the spine.
    OtherSideBelow,
    /// Refused: a piece of each side lies on a piece of the other, so the
    /// tip opens at no one place between its layers. One side holds a flap
    /// that is folded over the other side, or wraps it on both faces.
    SidesLieInEachOther,
    /// Refused: no fold joins the two parts in the tip. Each has a fold of
    /// its own on the same line.
    NotJoined,
}

/// True if a piece of `under` lies under a piece of `on` and shares area
/// with it.
fn lies_under(cut: &FoldCut, under: &[usize], on: &[usize]) -> bool {
    let outline = |part: usize| cut.parts[part].facet.packet_outline();
    under.iter().any(|&low| {
        let (low_outline, low_edges) = (outline(low), edge_lines(&outline(low)));
        on.iter().filter(|&&high| high > low).any(|&high| {
            let high_outline = outline(high);
            overlap((&low_outline, &low_edges), (&high_outline, &edge_lines(&high_outline)))
        })
    })
}

/// Compares D110 with the old rule on the moved paper of one reverse
/// fold. `None` if the old rule refuses. Panics if D110 differs in any
/// other way than those of [`Against`].
fn against_the_old_rule(cut: &FoldCut, way: ReverseWay) -> Option<Against> {
    let (pieces, moving) = cut.pieces();
    let [lower, upper] = halves_by_the_old_rule(&pieces, &cut.joined, &cut.line, &moving)?;
    let now = halves(&pieces, &cut.joined, &cut.line, Motion::Reverse(way), None)
        .map(|halves| halves.into_iter().map(|half| half.members).collect::<Vec<_>>());
    Some(match now {
        Ok(now) if now == [lower.clone(), upper.clone()] => Against::AsBefore,
        Ok(now) if now == [upper.clone(), lower.clone()] => Against::OtherSideBelow,
        Ok(now) => panic!("D110 parts the tip into {now:?}, the old rule into {:?}", [lower, upper]),
        Err(refused) => {
            let joined = cut.joined.iter().any(|joined| {
                moving.contains(&joined.lower)
                    && moving.contains(&joined.upper)
                    && lower.contains(&joined.lower) != lower.contains(&joined.upper)
            });
            let in_each_other = lies_under(cut, &lower, &upper) && lies_under(cut, &upper, &lower);
            match refused.why {
                WhyNoSpine::NoFold if !joined => Against::NotJoined,
                WhyNoSpine::HeldShut if joined && in_each_other => Against::SidesLieInEachOther,
                _ => panic!("D110 refuses a tip that the old rule parts into {:?}: {refused:?}", [lower, upper]),
            }
        }
    })
}

/// What the random programs met.
#[derive(Debug, Default)]
struct Met {
    /// Reverse folds for which the old rule finds its two halves, by how
    /// D110 answers.
    against_the_old_rule: std::collections::BTreeMap<Against, usize>,
    /// Reverse folds without a name that fold.
    reversed: usize,
    /// Those of them that the old rule refuses.
    reversed_only_now: usize,
    /// Reverse folds that fold by the name of one of the places that the
    /// refusal without a name carries.
    reversed_by_name: usize,
    /// Squash folds that fold, and those of them that need a name.
    squashed: usize,
    squashed_by_name: usize,
    /// Squash folds that are refused after the flap was read, by the step
    /// that is refused and the reason.
    squash_refused: std::collections::BTreeMap<String, usize>,
    /// The shortest program that met each kind of difference.
    shortest: std::collections::BTreeMap<Against, Vec<Step>>,
}

/// Numbers that depend on the seed alone.
struct Dice(u64);

impl Dice {
    fn below(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % sides
    }

    fn line(&mut self, packet: &Packet) -> LineSpec {
        let marks = packet.landmarks();
        let mut mark = || marks[self.below(marks.len())].point;
        let (a, b) = (mark(), mark());
        if self.below(3) == 0 { LineSpec::PointOnto { moving: a, target: b } } else { LineSpec::Through(a, b) }
    }

    fn direction(&mut self) -> Direction {
        if self.below(2) == 0 { Direction::Valley } else { Direction::Mountain }
    }

    fn flaps(&mut self) -> FlapChoice {
        if self.below(3) == 0 { FlapChoice::Only(vec![0]) } else { FlapChoice::All }
    }
}

/// Tries a reverse fold. Where the old rule answers, D110 must answer the
/// same, but for the three kinds of [`Against`]. Whatever folds, without a
/// name or by the name of a place that the refusal carries, must be whole
/// paper. Returns the step and the packet if the fold was made.
fn try_reverse(
    packet: &Packet,
    so_far: &[Step],
    line: LineSpec,
    way: ReverseWay,
    flaps: FlapChoice,
    met: &mut Met,
) -> Option<(Step, Packet)> {
    let step = |spine| Step::Reverse { line, way, flaps: flaps.clone(), spine };
    let against = FoldCut::of(packet, &line, &flaps).ok().and_then(|cut| against_the_old_rule(&cut, way));
    if let Some(against) = against {
        *met.against_the_old_rule.entry(against).or_default() += 1;
        let program: Vec<Step> = so_far.iter().cloned().chain([step(None)]).collect();
        let shortest = met.shortest.entry(against).or_insert_with(|| program.clone());
        if program.len() < shortest.len() {
            *shortest = program;
        }
    }
    match fold_step(packet, &step(None)) {
        Ok(next) => {
            check_packet(&next).unwrap_or_else(|why| panic!("after {:?}: {why}", step(None)));
            met.reversed += 1;
            met.reversed_only_now += usize::from(against.is_none());
            Some((step(None), next))
        }
        Err(FoldError::NoSpine { candidates, .. }) => {
            let mut made = None;
            for spine in candidates {
                match fold_step(packet, &step(Some(spine))) {
                    Ok(next) => {
                        check_packet(&next).unwrap_or_else(|why| panic!("after {:?}: {why}", step(Some(spine))));
                        met.reversed_by_name += 1;
                        made = made.or(Some((step(Some(spine)), next)));
                    }
                    Err(FoldError::NoSpine { .. }) => panic!("{:?} names a place of the refusal", step(Some(spine))),
                    Err(_) => {}
                }
            }
            made
        }
        Err(_) => None,
    }
}

/// Tries a squash fold. Whatever folds must be whole paper after each of
/// its two steps.
fn try_squash(
    packet: &Packet,
    hinge: &LineSpec,
    flaps: &FlapChoice,
    direction: Direction,
    met: &mut Met,
) -> Option<SquashFold> {
    let check = |made: &SquashFold| {
        let opened = fold_step(packet, &made.steps[0]).unwrap();
        check_packet(&opened).unwrap_or_else(|why| panic!("after {:?}: {why}", made.steps[0]));
        check_packet(&made.after).unwrap_or_else(|why| panic!("after {:?}: {why}", made.steps));
    };
    let mut refused = |error: &SquashError| {
        let step = |refused: &StepRefused| match refused {
            StepRefused::NoSuchFlaps => "no such flaps".to_owned(),
            StepRefused::Refused { error, .. } => format!("{error:?}").split([' ', '{']).next().unwrap().to_owned(),
        };
        let kind = match error {
            SquashError::Flap(_) => return,
            SquashError::Open(refused) => format!("open: {}", step(refused)),
            SquashError::HingeMoved { .. } => "the hinge moved".to_owned(),
            SquashError::Flatten { refused, .. } => format!("flatten: {}", step(refused)),
        };
        *met.squash_refused.entry(kind).or_default() += 1;
    };
    match squash(packet, hinge, flaps, direction, None) {
        Ok(made) => {
            check(&made);
            met.squashed += 1;
            Some(made)
        }
        Err(error @ (SquashError::Open(_) | SquashError::HingeMoved { .. } | SquashError::Flatten { .. })) => {
            refused(&error);
            None
        }
        Err(SquashError::Flap(FoldError::NoSpine { candidates, .. })) => {
            let mut first = None;
            for spine in candidates {
                match squash(packet, hinge, flaps, direction, Some(spine)) {
                    Ok(made) => {
                        check(&made);
                        met.squashed += 1;
                        met.squashed_by_name += 1;
                        first = first.or(Some(made));
                    }
                    Err(error) => refused(&error),
                }
            }
            first
        }
        Err(_) => None,
    }
}

/// Folds `programs` random programs of nine tried steps on the landmarks
/// of the packet, as a player builds them, with many reverse folds, and a
/// squash fold tried on every packet.
fn random_programs(programs: usize, seed: u64) -> Met {
    let mut dice = Dice(seed);
    let mut met = Met::default();
    for _ in 0..programs {
        let mut packet = Packet::unfolded(Paper::A4_80).unwrap();
        let mut steps: Vec<Step> = Vec::new();
        for round in 0..9 {
            let hinge = dice.line(&packet);
            let (flaps, direction) = (dice.flaps(), dice.direction());
            let squashed = try_squash(&packet, &hinge, &flaps, direction, &mut met);
            let line = dice.line(&packet);
            let (direction, flaps, kind) = (dice.direction(), dice.flaps(), dice.below(10));
            let way = if dice.below(2) == 0 { ReverseWay::Inside } else { ReverseWay::Outside };
            let folded = |step: Step| fold_step(&packet, &step).ok().map(|next| (vec![step], next));
            let made = if round < 2 || kind < 4 {
                folded(Step::Fold { line, direction, flaps })
            } else if kind == 4 {
                folded(Step::Tuck { line, direction, flaps })
            } else if kind == 5 {
                squashed.map(|made| (made.steps.to_vec(), made.after))
            } else {
                try_reverse(&packet, &steps, line, way, flaps, &mut met).map(|(step, next)| (vec![step], next))
            };
            if let Some((made, next)) = made {
                steps.extend(made);
                packet = next;
            }
            if packet.facets().len() > 120 {
                break;
            }
        }
    }
    met
}

/// The breaking test for a changed answer and for torn paper: 1500 random
/// programs.
///
/// Where the rule before D110 found its two halves, 652 times, D110 parts
/// the tip into the same two sides and turns them the same way, but for
/// the three kinds of [`Against`]. A fourth kind panics in
/// [`against_the_old_rule`], and a change of the counts fails here.
///
/// Every reverse fold that folds, without a name or by a name from its
/// refusal, and every squash fold, gives whole paper with a legal layer
/// order: 460 reverse folds without a name, 206 of them refused by the
/// old rule, 494 more by name, and 3353 squash folds. The squash folds
/// whose flap opens at a spine and whose two steps do not both fold are
/// counted by the step and its refusal.
#[test]
fn random_reverse_folds_and_squashes_keep_the_paper_whole_and_fold_as_before() {
    use Against::{AsBefore, NotJoined, OtherSideBelow, SidesLieInEachOther};
    let met = random_programs(1500, 0x9E37_79B9_7F4A_7C15);
    let expected = [(AsBefore, 586), (OtherSideBelow, 3), (SidesLieInEachOther, 61), (NotJoined, 2)];
    assert_eq!(met.against_the_old_rule, expected.into_iter().collect());
    let folds = (met.reversed, met.reversed_only_now, met.reversed_by_name, met.squashed, met.squashed_by_name);
    assert_eq!(folds, (460, 206, 494, 3353, 1664), "the reverse folds and squashes that fold");
    let refused = [
        ("flatten: Blocked", 150),
        ("flatten: TooThick", 14),
        ("flatten: no such flaps", 5),
        ("open: Blocked", 187),
        ("open: LineMissesPaper", 2),
        ("open: NoSpine", 400),
        ("open: PassesThrough", 1393),
        ("open: Sliver", 5),
        ("open: TooThick", 75),
        ("open: no such flaps", 405),
        ("the hinge moved", 1372),
    ];
    assert_eq!(met.squash_refused, refused.into_iter().map(|(kind, count)| (kind.to_owned(), count)).collect());
}

/// The same with other seeds, and the shortest program of each kind of
/// difference: `cargo test --release -p paper-fold --lib
/// more_random_reverse -- --ignored --nocapture`.
#[test]
#[ignore = "takes a minute"]
fn more_random_reverse_folds_and_squashes_keep_the_paper_whole_and_fold_as_before() {
    for seed in [1, 2, 3] {
        let met = random_programs(1500, seed);
        for (against, program) in &met.shortest {
            println!("{against:?}: {}", ron::to_string(program).unwrap());
        }
        println!("seed {seed}: {:?}", Met { shortest: Default::default(), ..met });
    }
}
