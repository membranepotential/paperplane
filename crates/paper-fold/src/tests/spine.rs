//! The rule of the reverse fold (D110, `crate::motion::Tip`): the tip opens
//! at one place between its layers, the paper below goes one way and the
//! paper above the other, and the two sides are joined only by folds on
//! one line that runs to the fold line. See
//! `docs/folding/tucks-and-reverse-folds.md`.
//!
//! These are the tests that would break the rule. Every packet passes the
//! checks of the fuzz test ([`check_packet`]), whose layer order check
//! shares no code with the engine.

use std::collections::BTreeMap;

use paper_geom::{Angle, ConvexPolygon, DVec2, Line2, Side};

use super::fuzz::check_packet;
use super::squash::{folded, free_mm, sky_king_before_its_squash, suzy_lock_before_its_squash};
use crate::joined::{Joined, components, lies_on};
use crate::motion::{Half, Landing, MOST_LOOSE_LAYERS, NoSpineAt, Ways, halves, hangs_on, same_line};
use crate::overlap::{edge_lines, overlap};
use crate::program::Motion;
use crate::squash::FoldCut;
use crate::step::CutPacket;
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
pub(super) fn as_it_lies(packet: &Packet) -> Vec<String> {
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

/// For every place at which the rule of the spine lets the tip of a
/// reverse fold open: the number of ways in which it opens there, and of
/// those that the rules of a step fold. One place with one way where the
/// rule leaves no choice; empty where the rule refuses.
fn ways_that_fold(packet: &Packet, step: &Step) -> Vec<(usize, usize)> {
    let Step::Reverse { line, way, flaps, spine } = step else { panic!("{step:?} is no reverse fold") };
    let cut = FoldCut::of(packet, line, flaps).unwrap();
    let (pieces, _) = cut.pieces();
    let outlines: Vec<ConvexPolygon> = cut.parts.iter().map(|part| part.facet.packet_outline()).collect();
    let cut_packet = CutPacket { packet, parts: &cut.parts, outlines: &outlines, joined: &cut.joined, line: &cut.line };
    let lands = |halves: &Vec<Half>| cut_packet.land(Motion::Reverse(*way), halves.clone()).is_ok();
    match halves(&pieces, &cut.joined, &cut.line, Motion::Reverse(*way), spine.map(|PaperPoint(point)| point)) {
        Ok(Ways::One(halves)) => vec![(1, usize::from(lands(&halves)))],
        Ok(Ways::OneOf(places, _)) => {
            places.iter().map(|ways| (ways.len(), ways.iter().filter(|way| lands(way)).count())).collect()
        }
        Err(_) => Vec::new(),
    }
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

/// The same paper as a mirror image: the left half folded onto the right
/// one, the free corner at x = 0.21. The refusal names the corner of the
/// lower layer here too, the piece that lies on the wrong side, though
/// every other piece of the tip comes before it on the sheet.
#[test]
fn the_paper_that_holds_a_tip_shut_is_named_wherever_it_lies_on_the_sheet() {
    let left_onto_right = fold(free(WIDTH / 2.0, 0.0, 90.0), Direction::Valley);
    let corner = fold(through((0.183, HEIGHT), (WIDTH, 0.27)), Direction::Valley);
    let held = a4(&[left_onto_right, corner]);
    let tip = reverse(through((WIDTH / 2.0, 0.15), (WIDTH, 0.25)), ReverseWay::Inside, None);
    let (spines, place) = refused_for_its_spine(&held, &tip, WhyNoSpine::HeldShut);
    assert_eq!(spines, [], "the tip opens nowhere");
    let flap = &held.facets()[place.facet];
    assert!(flap.outline.contains(DVec2::new(0.205, 0.292)), "the corner of the lower layer holds it: {place:?}");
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

/// A sheet folded in quarters, and the corner where its two folded edges
/// meet. The tip opens at one place, between the two layers of the second
/// fold. Two folds of the sheet join its sides there: the keel below the
/// first fold and the keel above it. The place is named by the one that
/// comes first on the sheet, whichever half of the sheet the pile lists
/// first. Either fold names the place.
#[test]
fn a_place_is_named_by_the_first_of_its_folds_on_the_sheet() {
    let middle = DVec2::new(WIDTH / 2.0, HEIGHT / 2.0);
    for first in [Direction::Valley, Direction::Mountain] {
        let quarters = a4(&[fold(free(0.0, HEIGHT / 2.0, 180.0), first), in_half()]);
        let line = || through((WIDTH / 2.0, HEIGHT / 2.0 + 0.06), (0.085, HEIGHT / 2.0));
        let corner = |spine| reverse(line(), ReverseWay::Inside, spine);
        let unnamed = folded_on(&quarters, &corner(None));
        let (spines, _) = refused_for_its_spine(&quarters, &corner(Some(at(0.09, 0.16))), WhyNoSpine::NoFold);
        let [spine] = spines.as_slice() else { panic!("one place can be named: {spines:?}") };
        assert!(spine.0.distance(middle - 0.03 * DVec2::Y) < 1e-9, "{spine:?} with the first fold a {first:?}");
        for either in [spine.0, middle + 0.03 * DVec2::Y] {
            assert_eq!(folded_on(&quarters, &corner(Some(PaperPoint(either)))), unnamed, "{either:?} names the place");
        }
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

// A layer in the opening, and a tip that opens at several places.

/// A sheet with a strip folded over, then folded in half: the strip lies
/// between the two halves and is joined to the upper one.
fn with_a_strip_between_the_halves() -> Packet {
    a4(&[fold(free(0.16, 0.0, 270.0), Direction::Valley), in_half()])
}

/// The breaking test for a loose layer that the rule refuses though the
/// paper decides (finding 1 of the review R26). The strip reaches into the
/// tip, where it is joined to neither half: it lies in the opening. With
/// the lower side it would pass through the fold that joins it to the upper
/// half behind the fold line. With the upper side it folds. So the paper
/// decides, and the step needs no name: the strip goes with the upper side
/// and lies above both tips. Around the layers neither side folds, and the
/// step is refused at the strip.
#[test]
fn a_layer_in_the_opening_goes_with_the_only_side_that_folds() {
    let with_strip = with_a_strip_between_the_halves();
    let tip = |way, spine| reverse(across_the_keel(20.0), way, spine);
    assert_eq!(ways_that_fold(&with_strip, &tip(ReverseWay::Inside, None)), [(2, 1)]);
    let packet = folded_on(&with_strip, &tip(ReverseWay::Inside, None));
    let layer = |x: f64| layer_of(&packet, x, 0.29);
    let (lower_tip, upper_tip, strip) = (layer(0.09), layer(0.12), layer(0.2));
    assert!(
        lower_tip < upper_tip && upper_tip < strip,
        "the strip lies at {strip}, the tips at {lower_tip}, {upper_tip}"
    );
    assert_eq!(folded_on(&with_strip, &tip(ReverseWay::Inside, Some(at(0.105, 0.25)))), packet);

    assert_eq!(ways_that_fold(&with_strip, &tip(ReverseWay::Outside, None)), [(2, 0)]);
    let (spines, place) = refused_for_its_spine(&with_strip, &tip(ReverseWay::Outside, None), WhyNoSpine::LooseLayer);
    assert_eq!(spines.len(), 1, "the keel is the place: {spines:?}");
    let strip = &with_strip.facets()[place.facet];
    assert!(strip.outline.contains(DVec2::new(0.19, 0.25)), "the refusal names {place:?}");
}

/// The same strip under a tip so short that its mirror image does not
/// reach the fold of the strip. Now the strip folds with either side, to
/// two different papers. The paper does not decide and no step can say the
/// side, so the fold is refused at the strip, with or without the name of
/// the place.
#[test]
fn a_layer_that_folds_on_either_side_of_the_opening_is_refused() {
    let with_strip = with_a_strip_between_the_halves();
    let tip = |spine| reverse(free(WIDTH / 2.0, 0.247, 290.0), ReverseWay::Inside, spine);
    assert_eq!(ways_that_fold(&with_strip, &tip(None)), [(2, 2)]);
    let (spines, place) = refused_for_its_spine(&with_strip, &tip(None), WhyNoSpine::LooseLayer);
    let [keel] = spines.as_slice() else { panic!("the keel is the place: {spines:?}") };
    assert!(with_strip.facets()[place.facet].outline.contains(DVec2::new(0.19, 0.25)), "the refusal names {place:?}");
    assert_eq!(refused_for_its_spine(&with_strip, &tip(Some(*keel)), WhyNoSpine::LooseLayer).0, spines);
}

/// Two strips between the halves, the lower one joined to the lower half
/// and the upper one to the upper half. Of the four choices of sides, the
/// one that puts the lower strip above the opening and the upper strip
/// below it is no way to open the tip: the strips would pass through each
/// other. Of the three ways left, one folds: each strip with its half.
#[test]
fn two_layers_in_the_opening_each_go_with_their_side() {
    let strips = [fold(free(0.05, 0.0, 90.0), Direction::Valley), fold(free(0.16, 0.0, 270.0), Direction::Valley)];
    let before = a4(&[strips[0].clone(), strips[1].clone(), in_half()]);
    let tip = reverse(across_the_keel(20.0), ReverseWay::Inside, None);
    assert_eq!(ways_that_fold(&before, &tip), [(3, 1)]);
    let packet = folded_on(&before, &tip);
    let layer = |x: f64| layer_of(&packet, x, 0.29);
    let (lower_strip, lower_tip, upper_tip, upper_strip) = (layer(0.01), layer(0.09), layer(0.12), layer(0.2));
    assert!(lower_strip < lower_tip && lower_tip < upper_tip && upper_tip < upper_strip);
}

/// The search for the sides of loose layers is bounded: with more than
/// [`MOST_LOOSE_LAYERS`] of them at a place, no choice is tried and the
/// place is refused. Here the sheet is folded in half the short way first,
/// so both strips are two layers thick, and the four layers are joined
/// only below the tip.
#[test]
fn more_layers_in_the_opening_than_are_tried_are_refused() {
    let before = a4(&[
        fold(free(0.0, HEIGHT / 2.0, 180.0), Direction::Valley),
        fold(free(0.05, 0.0, 90.0), Direction::Valley),
        fold(free(0.16, 0.0, 270.0), Direction::Valley),
        in_half(),
    ]);
    const { assert!(MOST_LOOSE_LAYERS < 4) };
    let tip = reverse(free(WIDTH / 2.0, 0.25, 290.0), ReverseWay::Inside, None);
    assert_eq!(ways_that_fold(&before, &tip), []);
    let (spines, _) = refused_for_its_spine(&before, &tip, WhyNoSpine::LooseLayer);
    assert_eq!(spines, [], "no place is tried");
}

/// The breaking test for a tip that is refused though it folds at one
/// place only (finding 2 of the review R26). Both layers of a sheet folded
/// in half are hemmed. The tip can open at two places: between the upper
/// layer and its hem, and at the hem of the lower layer, where the hem of
/// the upper layer lies in the opening and folds with either side. Only
/// the first place folds in one way. The step folds there without a name,
/// to the same paper as with the name. Around the layers no place folds,
/// and the step is refused with both.
///
/// The second place is real paper too: a folder can open the tip between
/// the two hems. No step can name that way.
#[test]
fn a_tip_that_folds_at_one_of_its_places_needs_no_name() {
    let hemmed = a4(&[in_half(), fold(free(0.02, 0.0, 90.0), Direction::Valley)]);
    let tip = |way, spine| reverse(across_the_keel(120.0), way, spine);
    assert_eq!(ways_that_fold(&hemmed, &tip(ReverseWay::Inside, None)), [(2, 2), (1, 1)]);
    let packet = folded_on(&hemmed, &tip(ReverseWay::Inside, None));
    assert_eq!(folded_on(&hemmed, &tip(ReverseWay::Inside, Some(at(0.19, 0.224)))), packet);
    refused_for_its_spine(&hemmed, &tip(ReverseWay::Inside, Some(at(0.02, 0.224))), WhyNoSpine::LooseLayer);

    let (spines, _) = refused_for_its_spine(&hemmed, &tip(ReverseWay::Outside, None), WhyNoSpine::Several);
    assert_eq!(spines.len(), 2, "{spines:?}");
    assert!(spines[0].0.x < spines[1].0.x, "the places come in the order of the sheet: {spines:?}");
}

/// The decision between several ways, without paper. A place folds if
/// exactly one of its ways folds. The step folds if the places that fold
/// give one result. A single way folds or fails as the fold says.
#[test]
fn the_paper_decides_where_the_places_that_fold_give_one_result() {
    let reason =
        NoSpineAt { why: WhyNoSpine::Several, piece: 0, on_sheet: Mark::Point(DVec2::ZERO), candidates: vec![] };
    let decide = |places: Vec<Vec<Result<u8, &'static str>>>| {
        Ways::OneOf(places, reason.clone()).fold(|way| way, |refused| if refused == reason { "refused" } else { "?" })
    };
    assert_eq!(decide(vec![vec![Ok(1)], vec![Err("blocked")]]), Ok(1));
    assert_eq!(decide(vec![vec![Err("blocked"), Ok(1)]]), Ok(1), "a layer that folds on one side");
    assert_eq!(decide(vec![vec![Ok(1), Ok(2)]]), Err("refused"), "a layer that folds on either side");
    assert_eq!(decide(vec![vec![Ok(1), Ok(2)], vec![Ok(3)]]), Ok(3), "beside a place that folds");
    assert_eq!(decide(vec![vec![Ok(1)], vec![Ok(1)]]), Ok(1), "two places, one paper");
    assert_eq!(decide(vec![vec![Ok(1)], vec![Ok(2)]]), Err("refused"), "two places, two papers");
    assert_eq!(decide(vec![vec![Ok(1)], vec![Ok(1)], vec![Ok(2)]]), Err("refused"));
    assert_eq!(decide(vec![vec![Err("blocked")], vec![Err("too thick")]]), Err("refused"));
    assert_eq!(Ways::One(Err::<u8, _>("blocked")).fold(|way| way, |_| "refused"), Err("blocked"));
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
    let now = halves(&pieces, &cut.joined, &cut.line, Motion::Reverse(way), None).map(|ways| match ways {
        Ways::One(halves) => halves.into_iter().map(|half| half.members).collect::<Vec<_>>(),
        Ways::OneOf(ways, _) => panic!("D110 leaves {} ways where the old rule parts the tip", ways.len()),
    });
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

/// True if the old rule folds the reverse fold: it finds its two halves,
/// the other rules of a step accept them, and the packet passes the checks
/// of the fuzz test.
fn folds_by_the_old_rule(packet: &Packet, cut: &FoldCut, way: ReverseWay) -> bool {
    let (pieces, moving) = cut.pieces();
    let Some([lower, upper]) = halves_by_the_old_rule(&pieces, &cut.joined, &cut.line, &moving) else { return false };
    let (lower_turns, upper_turns) = match way {
        ReverseWay::Inside => (Direction::Valley, Direction::Mountain),
        ReverseWay::Outside => (Direction::Mountain, Direction::Valley),
    };
    let half = |members: Vec<usize>, direction| {
        let hangs_on = hangs_on(&pieces, &cut.joined, &cut.line, &members);
        Half { members, direction, landing: Landing::Against { hangs_on } }
    };
    let outlines: Vec<ConvexPolygon> = cut.parts.iter().map(|part| part.facet.packet_outline()).collect();
    let cut_packet = CutPacket { packet, parts: &cut.parts, outlines: &outlines, joined: &cut.joined, line: &cut.line };
    let folded = cut_packet.land(Motion::Reverse(way), vec![half(lower, lower_turns), half(upper, upper_turns)]);
    folded.is_ok_and(|next| check_packet(&next).is_ok())
}

/// What the random programs met.
#[derive(Debug, Default)]
struct Met {
    /// Reverse folds for which the old rule finds its two halves, by how
    /// D110 answers; those of each kind that the old rule folds, to paper
    /// that passes the checks; and those of each kind that fold now.
    against_the_old_rule: BTreeMap<Against, usize>,
    of_them_folded_before: BTreeMap<Against, usize>,
    of_them_fold: BTreeMap<Against, usize>,
    /// Reverse folds without a name that fold.
    reversed: usize,
    /// Those of them that the old rule refuses.
    reversed_only_now: usize,
    /// Those of them with a second place whose opening holds a layer that
    /// folds on either side. A folder could open the tip there too, in a
    /// way that no step can name.
    reversed_beside_a_loose_layer: usize,
    /// Reverse folds without a name that are refused for the spine, by
    /// the reason.
    refused: BTreeMap<String, usize>,
    /// The places of these refusals, each tried by its name, and those of
    /// them that fold.
    tried_by_name: usize,
    reversed_by_name: usize,
    /// Squash folds that fold, and those of them that need a name.
    squashed: usize,
    squashed_by_name: usize,
    /// Squash folds whose second step states the hinge as a free line.
    squashed_on_a_free_hinge: usize,
    /// Squash folds that are refused after the flap was read, by the step
    /// that is refused and the reason.
    squash_refused: BTreeMap<String, usize>,
    /// The shortest program that met each kind of difference.
    shortest: BTreeMap<Against, Vec<Step>>,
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
    let cut = FoldCut::of(packet, &line, &flaps).ok();
    let against = cut.as_ref().and_then(|cut| against_the_old_rule(cut, way));
    let unnamed = fold_step(packet, &step(None));
    if let (Some(against), Some(cut)) = (against, &cut) {
        *met.against_the_old_rule.entry(against).or_default() += 1;
        let folded_before = folds_by_the_old_rule(packet, cut, way);
        *met.of_them_folded_before.entry(against).or_default() += usize::from(folded_before);
        *met.of_them_fold.entry(against).or_default() += usize::from(unnamed.is_ok());
        let program: Vec<Step> = so_far.iter().cloned().chain([step(None)]).collect();
        let shortest = met.shortest.entry(against).or_insert_with(|| program.clone());
        if program.len() < shortest.len() {
            *shortest = program;
        }
    }
    match unnamed {
        Ok(next) => {
            check_packet(&next).unwrap_or_else(|why| panic!("after {:?}: {why}", step(None)));
            met.reversed += 1;
            met.reversed_only_now += usize::from(against.is_none());
            let either_side = ways_that_fold(packet, &step(None)).iter().any(|&(_, fold)| fold > 1);
            met.reversed_beside_a_loose_layer += usize::from(either_side);
            Some((step(None), next))
        }
        Err(FoldError::NoSpine { why, candidates, .. }) => {
            *met.refused.entry(format!("{why:?}")).or_default() += 1;
            let mut made = None;
            for spine in candidates {
                met.tried_by_name += 1;
                match fold_step(packet, &step(Some(spine))) {
                    Ok(next) => {
                        check_packet(&next).unwrap_or_else(|why| panic!("after {:?}: {why}", step(Some(spine))));
                        met.reversed_by_name += 1;
                        made = made.or(Some((step(Some(spine)), next)));
                    }
                    // The place is one, but the name does not say the side
                    // of a layer in its opening.
                    Err(FoldError::NoSpine { why: WhyNoSpine::LooseLayer, .. }) => {}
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
        usize::from(made.steps[1].line() != hinge)
    };
    let mut refused = |error: &SquashError| {
        let step = |refused: &StepRefused| match refused {
            StepRefused::NoSuchFlaps => "no such flaps".to_owned(),
            StepRefused::Refused { error, .. } => format!("{error:?}").split([' ', '{']).next().unwrap().to_owned(),
        };
        let kind = match error {
            SquashError::Flap(_) => return,
            SquashError::Open(refused) => format!("open: {}", step(refused)),
            SquashError::Flatten { refused, .. } => format!("flatten: {}", step(refused)),
        };
        *met.squash_refused.entry(kind).or_default() += 1;
    };
    match squash(packet, hinge, flaps, direction, None) {
        Ok(made) => {
            met.squashed_on_a_free_hinge += check(&made);
            met.squashed += 1;
            Some(made)
        }
        Err(error @ (SquashError::Open(_) | SquashError::Flatten { .. })) => {
            refused(&error);
            None
        }
        Err(SquashError::Flap(FoldError::NoSpine { candidates, .. })) => {
            let mut first = None;
            for spine in candidates {
                match squash(packet, hinge, flaps, direction, Some(spine)) {
                    Ok(made) => {
                        met.squashed_on_a_free_hinge += check(&made);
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

fn counted<Kind: Ord, const N: usize>(counts: [(Kind, usize); N]) -> BTreeMap<Kind, usize> {
    counts.into_iter().collect()
}

fn named<const N: usize>(counts: [(&str, usize); N]) -> BTreeMap<String, usize> {
    counts.into_iter().map(|(kind, count)| (kind.to_owned(), count)).collect()
}

/// The breaking test for a changed answer and for torn paper, on 150
/// random programs.
///
/// Where the rule before D110 finds its two halves, D110 parts the tip
/// into the same two sides and turns them the same way, but for the three
/// kinds of [`Against`]. A fourth kind panics in [`against_the_old_rule`].
/// Every reverse fold that folds, without a name or by a name from its
/// refusal, and every squash fold, gives whole paper with a legal layer
/// order. The counts say what this run met; the run on 1500 programs
/// meets every kind.
#[test]
fn random_reverse_folds_and_squashes_keep_the_paper_whole_and_fold_as_before() {
    use Against::{AsBefore, SidesLieInEachOther};
    let met = random_programs(150, 0x9E37_79B9_7F4A_7C15);
    assert_eq!(met.against_the_old_rule, counted([(AsBefore, 59), (SidesLieInEachOther, 8)]));
    let folds = (met.reversed, met.reversed_by_name, met.squashed, met.squashed_by_name);
    assert_eq!(folds, (76, 14, 529, 106), "the reverse folds and squashes that fold");
}

/// The same on 1500 programs, with every count pinned. It is part of the
/// long run of the crate (`README.md`, "Tests"): `cargo test --release -p
/// paper-fold --lib random_reverse -- --ignored`, 11 s; a test build takes
/// more than a minute.
///
/// Where the rule before D110 finds its two halves, D110 answers as
/// [`Against`] says. `of_them_folded_before` counts the steps that the
/// rule before folded, and `of_them_fold` those that fold now: the three
/// kinds that differ are all refused now, the "other side below" kind
/// because the way that the step names would put the tip through paper.
///
/// A reverse fold without a name folds where the paper decides. Where it
/// is refused for the spine, the reasons are counted, and each place of
/// the refusal is tried by name. The squash folds whose flap opens at a
/// spine and whose two steps do not both fold are counted by the step and
/// its refusal.
#[test]
#[ignore = "takes more than a minute in a test build"]
fn random_reverse_folds_and_squashes_in_1500_programs() {
    use Against::{AsBefore, NotJoined, OtherSideBelow, SidesLieInEachOther};
    let met = random_programs(1500, 0x9E37_79B9_7F4A_7C15);
    let against = [(AsBefore, 589), (OtherSideBelow, 2), (SidesLieInEachOther, 51), (NotJoined, 2)];
    assert_eq!(met.against_the_old_rule, counted(against));
    let folded_before = [(AsBefore, 234), (OtherSideBelow, 0), (SidesLieInEachOther, 6), (NotJoined, 0)];
    assert_eq!(met.of_them_folded_before, counted(folded_before));
    let fold = [(AsBefore, 234), (OtherSideBelow, 0), (SidesLieInEachOther, 0), (NotJoined, 0)];
    assert_eq!(met.of_them_fold, counted(fold));
    let reversed = (met.reversed, met.reversed_only_now, met.reversed_beside_a_loose_layer);
    assert_eq!(reversed, (799, 565, 237), "the reverse folds that fold without a name");
    assert_eq!(
        (met.tried_by_name, met.reversed_by_name),
        (2129, 128),
        "the names that were tried, and those that fold"
    );
    let refused = [("HeldShut", 323), ("LooseLayer", 83), ("NoFold", 861), ("Several", 760), ("SideNotHeld", 40)];
    assert_eq!(met.refused, named(refused), "the reverse folds without a name that are refused for the spine");
    let squashed = (met.squashed, met.squashed_by_name, met.squashed_on_a_free_hinge);
    assert_eq!(squashed, (4942, 902, 1336), "the squash folds that fold");
    let squash_refused = [
        ("flatten: Blocked", 183),
        ("flatten: Sliver", 8),
        ("flatten: TooThick", 20),
        ("flatten: no such flaps", 4),
        ("open: Blocked", 149),
        ("open: LineMissesPaper", 2),
        ("open: NoSpine", 190),
        ("open: PassesThrough", 1033),
        ("open: Sliver", 5),
        ("open: TooThick", 77),
        ("open: WouldTear", 1),
        ("open: no such flaps", 296),
    ];
    assert_eq!(met.squash_refused, named(squash_refused));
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

// The same pile in another order of its list.

/// The paper as it lies, with every pair of facets that share area, the
/// lower one first. Two packets with the same list are the same pile,
/// however their facets are listed.
fn every_pair_as_it_lies(packet: &Packet) -> Vec<String> {
    let name = |point: DVec2| format!("({:.7}, {:.7})", point.x, point.y);
    let facets = packet.facets();
    let outlines: Vec<ConvexPolygon> = facets.iter().map(Facet::packet_outline).collect();
    let mut all: Vec<String> = Vec::new();
    for low in 0..facets.len() {
        all.push(format!("{} at {}", name(facets[low].outline.centroid()), name(outlines[low].centroid())));
        for high in low + 1..facets.len() {
            if overlap((&outlines[low], &edge_lines(&outlines[low])), (&outlines[high], &edge_lines(&outlines[high]))) {
                all.push(format!(
                    "{} under {}",
                    name(facets[low].outline.centroid()),
                    name(facets[high].outline.centroid())
                ));
            }
        }
    }
    all.sort();
    all
}

/// The same pile listed in another order: neighbours in the list that
/// share no area change places.
fn listed_in_another_order(packet: &Packet, dice: &mut Dice) -> Packet {
    let mut facets = packet.facets().to_vec();
    if facets.len() < 2 {
        return packet.clone();
    }
    for _ in 0..facets.len() * 12 {
        let at = dice.below(facets.len() - 1);
        let (one, next) = (facets[at].packet_outline(), facets[at + 1].packet_outline());
        if !overlap((&one, &edge_lines(&one)), (&next, &edge_lines(&next))) {
            facets.swap(at, at + 1);
        }
    }
    packet.with_facets(facets)
}

/// What a step answers, without the positions of facets in the list: the
/// pile it folds, or the refusal. A refusal for the spine with its reason,
/// its places in their order, and its place on the sheet.
fn answer(packet: &Packet, step: &Step) -> Result<Vec<String>, String> {
    match fold_step(packet, step) {
        Ok(next) => Ok(every_pair_as_it_lies(&next)),
        Err(FoldError::NoSpine { at, why, candidates }) => {
            let facet = packet.facets()[at.facet].outline.centroid();
            Err(format!("NoSpine {why:?} with {candidates:?} at {:?} on the facet at {facet:?}", at.on_sheet))
        }
        Err(error) => Err(format!("{error:?}").split([' ', '{', '(']).next().unwrap_or_default().to_owned()),
    }
}

/// What the random piles met.
#[derive(Debug, Default, PartialEq, Eq)]
struct Listed {
    /// Reverse folds tried on a pile and on the same pile listed in
    /// another order, and those of them where the two lists differ.
    tried: usize,
    listed_differently: usize,
    /// Both fold, both are refused for the spine, and the names that were
    /// tried on both.
    fold: usize,
    refused_for_the_spine: usize,
    named: usize,
}

/// Tries a reverse fold on every packet of `programs` random programs and
/// on the same pile listed in another order. Panics if the two answer
/// differently, without a name or by the name of a place of the refusal.
fn random_piles(programs: usize, seed: u64) -> Listed {
    let mut dice = Dice(seed);
    let mut met = Listed::default();
    for _ in 0..programs {
        let mut packet = Packet::unfolded(Paper::A4_80).unwrap();
        for round in 0..9 {
            let line = dice.line(&packet);
            let (direction, kind) = (dice.direction(), dice.below(10));
            let way = if dice.below(2) == 0 { ReverseWay::Inside } else { ReverseWay::Outside };
            let other = listed_in_another_order(&packet, &mut dice);
            assert_eq!(every_pair_as_it_lies(&packet), every_pair_as_it_lies(&other));
            let step = |spine| reverse(line, way, spine);
            let unnamed = answer(&packet, &step(None));
            assert_eq!(unnamed, answer(&other, &step(None)), "{:?}", step(None));
            met.tried += 1;
            met.listed_differently += usize::from(packet.facets() != other.facets());
            met.fold += usize::from(unnamed.is_ok());
            if let Err(FoldError::NoSpine { candidates, .. }) = fold_step(&packet, &step(None)) {
                met.refused_for_the_spine += 1;
                for spine in candidates {
                    let named = step(Some(spine));
                    assert_eq!(answer(&packet, &named), answer(&other, &named), "{named:?}");
                    met.named += 1;
                }
            }
            let made = if round < 2 || kind < 5 {
                fold_step(&packet, &fold(line, direction)).ok()
            } else if kind == 5 {
                fold_step(&packet, &Step::Tuck { line, direction, flaps: FlapChoice::All }).ok()
            } else {
                fold_step(&packet, &step(None)).ok()
            };
            packet = made.unwrap_or(packet);
            if packet.facets().len() > 120 {
                break;
            }
        }
    }
    met
}

/// The breaking test for a rule that reads the order of the list (finding
/// 5 of the review R26). A pile lists its facets bottom to top, and two
/// facets that share no area can stand in either order: both lists are the
/// same paper. The rule must answer the same for both: the same pile after
/// the fold, or the same refusal with the same reason, the same places in
/// the same order and the same place on the sheet; and the same again for
/// each place by name.
#[test]
fn the_same_pile_listed_in_another_order_reverses_the_same_way() {
    let met = random_piles(100, 0x1234_5678_9ABC_DEF1);
    let expected = Listed { tried: 898, listed_differently: 106, fold: 172, refused_for_the_spine: 450, named: 410 };
    assert_eq!(met, expected);
}

/// The same on 1500 programs: `cargo test --release -p paper-fold --lib
/// listed_in_another_order -- --ignored`.
#[test]
#[ignore = "takes a minute in a test build"]
fn the_same_pile_listed_in_another_order_reverses_the_same_way_in_1500_programs() {
    let met = random_piles(1500, 0x1234_5678_9ABC_DEF1);
    let expected =
        Listed { tried: 13489, listed_differently: 1867, fold: 2560, refused_for_the_spine: 6797, named: 6320 };
    assert_eq!(met, expected);
}
