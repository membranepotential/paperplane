//! Mirrored folds through the public API (decision D19): the partner of a
//! fold, a pair of folds as one operation, and the symmetry of a program.

use std::path::Path;

use paper_fold::{
    Alignment, Alignments, Asymmetry, Bend, Direction, FlapChoice, FoldError, FoldProgram, LineSpec, MirrorLine,
    NoPartner, Packet, PairError, Paper, PaperPoint, Preset, ReverseWay, Segment, Shape, Step, candidate_lines, fold,
    fold_pair, fold_step, parse_program, partner, partner_bend, symmetry,
};
use paper_geom::DVec2;

const W: f64 = 0.210;
const H: f64 = 0.297;

fn at(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

fn corpus_program(name: &str) -> FoldProgram {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus").join(name);
    parse_program(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// True if two packets hold the same facets in the same places and order.
fn same_packet(a: &Packet, b: &Packet) -> bool {
    let close = |p: DVec2, q: DVec2| p.distance(q) < 1e-9;
    a.facets().len() == b.facets().len()
        && a.facets().iter().zip(b.facets()).all(|(a, b)| {
            let (on_sheet, on_packet) = (a.outline.vertices(), a.packet_outline());
            let same_corners =
                |p: &[DVec2], q: &[DVec2]| p.len() == q.len() && p.iter().all(|&p| q.iter().any(|&q| close(p, q)));
            same_corners(on_sheet, b.outline.vertices())
                && same_corners(on_packet.vertices(), b.packet_outline().vertices())
                && a.moved_by == b.moved_by
        })
}

/// The presets whose folds are not mirror images of each other, with the
/// first step that has no partner. The Zero Fighter's nose lock lays the
/// diamond of its squash fold to one side (step 19, book step 9.1) and
/// tucks one flap over the other, as the book does; its plane is symmetric
/// in shape (the corpus checks that), not in the order of its layers.
const ONE_SIDED: [(Preset, usize); 1] = [(Preset::ZeroFighter, 19)];

#[test]
fn every_preset_is_symmetric() {
    for preset in Preset::ALL {
        let program = preset.program();
        let found = symmetry(&program).unwrap();
        if let Some(&(_, step)) = ONE_SIDED.iter().find(|(one_sided, _)| *one_sided == preset) {
            assert_eq!(found.broken, Some(Asymmetry::Step { step }), "{}", preset.id());
            continue;
        }
        assert_eq!(found.broken, None, "{}: pairs {:?}", preset.id(), found.pairs);
        // Every hinge of the shape belongs to a pair, and the pair has one angle.
        for hinge in &program.shape.hinges {
            let other = found.partner_of(hinge.step).unwrap_or_else(|| panic!("{}: step {}", preset.id(), hinge.step));
            let angle = program.shape.hinges.iter().find(|hinge| hinge.step == other).map(|hinge| hinge.angle);
            assert_eq!(angle, Some(hinge.angle), "{}", preset.id());
        }
    }
}

#[test]
fn the_bends_of_the_dart_are_a_pair() {
    let program = Preset::ClassicDart.program();
    assert_eq!(symmetry(&program).unwrap().bend_pairs, [(0, 1)]);
    // The second bend is the partner of the first: the same crease, the
    // same paper bent.
    let packet = fold(&program).unwrap();
    let [first, second] = program.shape.bends.as_slice() else { panic!("the dart has two bends") };
    let found = partner_bend(&packet, &program.mirror, &[], first).unwrap();
    assert_eq!((found.direction, found.angle), (second.direction, second.angle));
    let with = |second| FoldProgram {
        shape: Shape { bends: vec![first.clone(), second], ..program.shape.clone() },
        ..program.clone()
    };
    let (ours, theirs) = (paper_fold::build(&with(found)).unwrap(), paper_fold::build(&program).unwrap());
    let corners = |plane: &paper_fold::PlaneGeometry| {
        plane.panels().iter().flat_map(|p| p.outline().to_vec()).collect::<Vec<_>>()
    };
    assert!(corners(&ours).iter().zip(corners(&theirs)).all(|(a, b)| a.distance(b) < 1e-9));
}

#[test]
fn a_program_with_a_lone_fold_names_it() {
    // The wing folds lie 25 mm and 45 mm from the centre line.
    let larger = corpus_program("dart_one_wing_larger.ron");
    let wing = larger.shape.hinges[0].step;
    assert_eq!(symmetry(&larger).unwrap().broken, Some(Asymmetry::Step { step: wing }));
    // The nose is folded over to one side.
    let nose = corpus_program("dart_nose_to_one_side.ron");
    let Some(Asymmetry::Step { step }) = symmetry(&nose).unwrap().broken else { panic!("the nose fold is lone") };
    let pairs = symmetry(&nose).unwrap().pairs;
    assert!(pairs.iter().all(|&(a, b)| a != step && b != step));
    println!("nose to one side: step {step} is lone, pairs {pairs:?}");

    // Two wings opened to different angles.
    let mut uneven = Preset::ClassicDart.program();
    let (step, other) = (uneven.shape.hinges[0].step, uneven.shape.hinges[1].step);
    uneven.shape.hinges[1].angle = paper_geom::Angle::from_degrees(70.0);
    let broken = symmetry(&uneven).unwrap().broken;
    assert_eq!(broken, Some(Asymmetry::Hinges { step: step.min(other), partner: step.max(other) }));
    // One bend alone.
    let mut one_bend = Preset::ClassicDart.program();
    one_bend.shape.bends.truncate(1);
    assert_eq!(symmetry(&one_bend).unwrap().broken, Some(Asymmetry::Bend { bend: 0 }));
}

#[test]
fn the_presets_fold_one_side_at_a_time() {
    // The fold screen with "Mirror" on: the player makes the first fold of
    // each pair, the engine adds its partner. That gives the packet of the
    // preset, whose file lists both folds of every pair one after the other.
    for preset in Preset::ALL.into_iter().filter(|preset| ONE_SIDED.iter().all(|(one_sided, _)| one_sided != preset)) {
        let program = preset.program();
        let pairs = symmetry(&program).unwrap().pairs;
        if pairs.iter().any(|&(first, second)| second != first + 1) {
            println!("{}: partners do not follow each other, pairs {pairs:?}", preset.id());
            continue;
        }
        let mut packet = Packet::unfolded(program.paper).unwrap();
        let mut next = 0;
        while next < program.steps.len() {
            let step = &program.steps[next];
            // Guide lines are not judged for symmetry: the file lists each.
            if matches!(step, Step::Crease(_)) {
                packet = fold_step(&packet, step).unwrap();
                next += 1;
                continue;
            }
            let pair = fold_pair(&packet, &program.mirror, step)
                .unwrap_or_else(|error| panic!("{} step {next}: {error}", preset.id()));
            let in_a_pair = pairs.iter().any(|&(first, _)| first == next);
            assert_eq!(pair.partner.is_some(), in_a_pair, "{} step {next}", preset.id());
            next += if in_a_pair { 2 } else { 1 };
            packet = pair.after;
        }
        assert!(same_packet(&packet, &fold(&program).unwrap()), "{}", preset.id());
    }
    // The classic dart is one of them.
    let dart = symmetry(&Preset::ClassicDart.program()).unwrap();
    assert!(dart.pairs.len() >= 3 && dart.pairs.iter().all(|&(first, second)| second == first + 1));
}

#[test]
fn the_partner_of_a_fold_depends_on_how_the_paper_lies() {
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let mirror = MirrorLine::default();
    let valley = |line: LineSpec, flaps: FlapChoice| Step::Fold { line, direction: Direction::Valley, flaps };

    // Open sheet: the partner of a corner fold is the mirrored corner fold,
    // in the same direction.
    let corner = valley(LineSpec::PointOnto { moving: at(0.0, H), target: at(W / 2.0, H - W / 2.0) }, FlapChoice::All);
    let Step::Fold { line, direction, .. } = partner(&sheet, &mirror, &corner).unwrap() else { panic!("a fold") };
    assert_eq!(direction, Direction::Valley);
    let LineSpec::PointOnto { moving, target } = line else { panic!("the same construction") };
    assert!(moving.0.distance(DVec2::new(W, H)) < 1e-12 && target.0.distance(DVec2::new(W / 2.0, H - W / 2.0)) < 1e-12);

    // A fold along the mirror line has no partner; a fold across it at a
    // right angle is its own mirror image. Both are folded alone.
    let half = valley(LineSpec::Through(at(W / 2.0, 0.0), at(W / 2.0, H)), FlapChoice::All);
    assert_eq!(partner(&sheet, &mirror, &half), Err(NoPartner::OnMirrorLine));
    let across = valley(LineSpec::Through(at(W, 0.2), at(0.0, 0.2)), FlapChoice::All);
    assert_eq!(partner(&sheet, &mirror, &across), Err(NoPartner::OwnMirrorImage));
    assert_eq!(fold_pair(&sheet, &mirror, &half).unwrap().partner, None);

    // Folded in half: the partner of a wing fold goes along the same line
    // through the other half, the other way.
    let folded = fold_step(&sheet, &half).unwrap();
    let wing = valley(LineSpec::Through(at(0.08, H), at(0.08, 0.0)), FlapChoice::Only(vec![0]));
    let pair = fold_pair(&folded, &mirror, &wing).unwrap();
    let Some(Step::Fold { line: LineSpec::Through(from, to), direction, .. }) = pair.partner else { panic!("a fold") };
    assert_eq!(direction, Direction::Mountain);
    assert!(from.0.distance(DVec2::new(W - 0.08, H)) < 1e-12 && to.0.distance(DVec2::new(W - 0.08, 0.0)) < 1e-12);
    assert_eq!(pair.after.facets().len(), 4);

    // A corner folded far over the centre line takes along the point that
    // the construction of its partner stands on.
    let far = valley(LineSpec::PointOnto { moving: at(0.0, H), target: at(W, H / 2.0) }, FlapChoice::All);
    assert_eq!(partner(&sheet, &mirror, &far), Err(NoPartner::NotAMirrorImage));
    assert!(matches!(fold_pair(&sheet, &mirror, &far), Err(PairError::NoPartner(NoPartner::NotAMirrorImage))));

    // A packet with a fold on one side only has no mirror images.
    let lopsided = fold_step(&sheet, &corner).unwrap();
    assert!(matches!(partner(&lopsided, &mirror, &across), Err(NoPartner::PacketNotSymmetric { .. })));
}

#[test]
fn a_pair_is_refused_as_a_whole_and_says_which_fold_failed() {
    let mirror = MirrorLine::default();
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let valley = |line: LineSpec| Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All };
    // The first fold itself is refused.
    let off_the_sheet =
        valley(LineSpec::Free { point: DVec2::new(-1.0, 0.0), direction: paper_geom::Angle::from_degrees(90.0) });
    assert!(matches!(fold_pair(&sheet, &mirror, &off_the_sheet), Err(PairError::First(_))));
    // A strip of 10 cm folded in from the left reaches over the centre
    // line. It lies on the strip that its partner would lift.
    let strip = valley(LineSpec::Through(at(0.1, 0.0), at(0.1, H)));
    assert!(fold_step(&sheet, &strip).is_ok());
    let Err(PairError::Partner { partner, error }) = fold_pair(&sheet, &mirror, &strip) else {
        panic!("the partner should be refused")
    };
    assert!(matches!(*partner, Step::Fold { direction: Direction::Valley, .. }));
    assert!(matches!(error, FoldError::Blocked { .. }));
}

/// Two points onto two lines (O6, three lines here; R25). The two
/// incidences are kept in a fixed order, and the mirror reverses it: the
/// partner's landing then lies on its other segment. Each of the three
/// creases must find its partner.
#[test]
fn the_partner_of_a_line_of_two_incidences_folds() {
    let onto = |point, a, b| Alignment::PointOntoLine { point, line: Segment::new(a, b).unwrap() };
    let pair = Alignments::new(
        onto(at(0.047591, 0.224994), at(0.006565, 0.106559), at(0.145871, 0.059904)),
        onto(at(0.087993, 0.169367), at(0.028524, 0.052135), at(0.143132, 0.237503)),
    )
    .unwrap();
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let candidates = candidate_lines(&sheet, &pair).unwrap();
    assert_eq!(candidates.len(), 3);
    for candidate in candidates {
        let crease = Step::Crease(LineSpec::Aligned { pair, lands: candidate.lands });
        match fold_pair(&sheet, &MirrorLine::default(), &crease) {
            Ok(folded) => assert!(folded.partner.is_some(), "{candidate:?}"),
            Err(error) => panic!("{candidate:?}: {error:?}"),
        }
    }
}

/// A program on A4 with the default mirror line and no shape.
fn a4_program(steps: Vec<Step>) -> FoldProgram {
    FoldProgram { paper: Paper::A4_80, steps, shape: Shape::default(), mirror: MirrorLine::default() }
}

/// Both top corners of A4 folded down past the centre line, so that their
/// tips overlap there. Returns the two steps and the packet after them.
fn corners_past_the_centre() -> (Vec<Step>, Packet) {
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let corner = Step::Fold {
        line: LineSpec::Through(at(W / 2.0, H), at(W, H / 2.0)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let pair = fold_pair(&sheet, &MirrorLine::default(), &corner).unwrap();
    (vec![corner, pair.partner.unwrap()], pair.after)
}

/// The line along the centre line of A4 that lays the middle of the right
/// corner's crease onto the middle of the left one. On the packet of
/// [`corners_past_the_centre`] it is the mirror line.
fn tip_line() -> LineSpec {
    LineSpec::PointOnto { moving: at(0.75 * W, 0.75 * H), target: at(0.25 * W, 0.75 * H) }
}

#[test]
fn a_fold_along_the_mirror_line_of_the_packet_is_judged_on_the_sheet() {
    // The tip of the upper corner flap, which reaches over the centre line,
    // folds back along that line. On the packet the line is the mirror line;
    // on the sheet the crease lies on one corner flap, away from the mirror
    // line. So the fold is not symmetric alone.
    let (steps, packet) = corners_past_the_centre();
    let mirror = MirrorLine::default();
    let tip = Step::Fold { line: tip_line(), direction: Direction::Valley, flaps: FlapChoice::Only(vec![0]) };
    let found = partner(&packet, &mirror, &tip);
    assert!(!found.as_ref().is_err_and(NoPartner::needs_none), "{found:?}");
    // The tip of the other flap lies under the first flap and cannot fold
    // back: the pair is refused, with the partner and why it fails.
    let pair = fold_pair(&packet, &mirror, &tip);
    let Err(PairError::Partner { partner, error }) = pair else { panic!("the pair should be refused: {pair:?}") };
    assert!(matches!(*partner, Step::Fold { direction: Direction::Valley, .. }), "{partner:?}");
    assert!(matches!(error, FoldError::Blocked { .. }), "{error:?}");
    // `symmetry` judges the lone fold the same way.
    let program = a4_program([steps, vec![tip]].concat());
    assert_eq!(symmetry(&program).unwrap().broken, Some(Asymmetry::Step { step: 2 }));
}

#[test]
fn a_free_line_is_judged_where_it_crosses_the_sheet() {
    // The point of the line lies 10 km down the mirror line, and the line
    // crosses the sheet 5 cm right of it. It points down, so the strip on
    // its right side folds over.
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let along = -DVec2::new(0.05 / (9999.0 + 0.15), 1.0);
    let line = LineSpec::Free {
        point: DVec2::new(W / 2.0, -9999.0),
        direction: paper_geom::Angle::from_radians(along.to_angle()),
    };
    let step = Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All };
    let pair = fold_pair(&sheet, &MirrorLine::default(), &step).unwrap();
    let partner = pair.partner.expect("the fold is not symmetric alone");
    assert_eq!(symmetry(&a4_program(vec![step, partner])).unwrap().broken, None);
}

#[test]
fn a_bend_along_the_mirror_line_of_the_packet_is_judged_on_the_sheet() {
    // The tip of the upper corner flap bends along the centre line, as the
    // fold above. On the sheet the bend lies on one flap, so it needs a
    // partner.
    let (steps, packet) = corners_past_the_centre();
    let mirror = MirrorLine::default();
    let bend = Bend {
        line: tip_line(),
        direction: Direction::Valley,
        angle: paper_geom::Angle::from_degrees(20.0),
        flaps: FlapChoice::Only(vec![0]),
    };
    // The partner bends the tip of the other flap, the second from the top.
    let partner = partner_bend(&packet, &mirror, &[], &bend).unwrap();
    assert_eq!((partner.flaps.clone(), partner.direction), (FlapChoice::Only(vec![1]), Direction::Valley));
    // `symmetry` agrees: the bend alone breaks the symmetry, the two are a pair.
    let alone = FoldProgram { shape: Shape { bends: vec![bend.clone()], ..Shape::default() }, ..a4_program(steps) };
    assert_eq!(symmetry(&alone).unwrap().broken, Some(Asymmetry::Bend { bend: 0 }));
    let both = FoldProgram { shape: Shape { bends: vec![bend, partner], ..Shape::default() }, ..alone };
    assert_eq!(symmetry(&both).unwrap().broken, None);
}

#[test]
fn a_pair_whose_partner_snaps_onto_the_first_crease_leaves_mirroring_on() {
    // A4 folded in half across, two guide lines, and a corner fold whose
    // crease ends 3 µm beside the centre line. Its partner's line passes
    // 7 µm beside the end of that crease and is moved onto it, so the two
    // creases meet. On the packet the second flap then lies 0.011 mm away
    // from the mirror image of the first; on the sheet the creases are
    // mirror images within 0.01 mm. (The fuzz test found it, seed 149.)
    let text = "(paper: (size: (width: 0.21, height: 0.297), grammage: 80.0, thickness: 0.1), steps: [
        Fold(line: PointOnto(moving: ((0.0, 0.297)), target: ((0.0, 0.0))), direction: Valley, flaps: All),
        Crease(EdgeOnto(moving: (((0.0, 0.297)), ((0.0, 0.1485))), target: (((0.21, 0.1485)), ((0.0, 0.1485))))),
        Crease(EdgeOnto(moving: (((0.21, 0.297)), ((0.21, 0.1485))), target: (((0.0, 0.1485)), ((0.21, 0.1485))))),
        Fold(line: PointOnto(moving: ((0.21, 0.07425)), target: ((0.12675, 0.02175))), direction: Valley, flaps: All),
    ], shape: (hinges: [], bends: []))";
    let program = parse_program(text).unwrap();
    let mirror = program.mirror;
    let (corner, before) = program.steps.split_last().unwrap();
    let packet = fold(&FoldProgram { steps: before.to_vec(), ..program.clone() }).unwrap();
    // With "Mirror" on the pair is made, and the program is symmetric.
    let pair = fold_pair(&packet, &mirror, corner).unwrap();
    let steps = [program.steps.clone(), pair.partner.into_iter().collect()].concat();
    assert_eq!(symmetry(&FoldProgram { steps, ..program.clone() }).unwrap().broken, None);
    // So the next mirrored fold is not refused as if one side had a fold
    // more: here a strip along the bottom edge, its own mirror image.
    let strip = Step::Fold {
        line: LineSpec::Through(at(W, 0.02), at(0.0, 0.02)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let next = partner(&pair.after, &mirror, &strip);
    assert!(!matches!(next, Err(NoPartner::PacketNotSymmetric { .. })), "{next:?}");
}

/// Fuzz seed 8 (after review R32): the mirrored construction of an outside
/// reverse fold names another line than the mirror image of its crease,
/// and its tip opens at several spines there, so the search cannot read its
/// crease before folding. It is no partner: the pair is not refused with
/// that construction's own refusal. On the line through the image the tip
/// opens at several spines too, so the search finds no partner, and says
/// only that (one fold by hand makes it).
#[test]
fn a_reverse_fold_whose_mirrored_construction_misses_the_image_is_refused_as_none_found() {
    let mirror = MirrorLine::default();
    let all = |line: LineSpec, direction: Direction| Step::Fold { line, direction, flaps: FlapChoice::All };
    let before = [
        Step::Tuck {
            line: LineSpec::PointOnto { moving: at(0.0, 0.0), target: at(0.0, H) },
            direction: Direction::Valley,
            flaps: FlapChoice::All,
        },
        all(LineSpec::PointOnto { moving: at(0.0, H), target: at(0.0, H / 2.0) }, Direction::Valley),
        all(LineSpec::Through(at(0.105, 0.0), at(0.0, 0.25987499999999997)), Direction::Mountain),
        all(LineSpec::Through(at(W, 0.25987499999999997), at(0.105, 0.0)), Direction::Mountain),
    ];
    let packet =
        before.iter().fold(Packet::unfolded(Paper::A4_80).unwrap(), |packet, step| fold_step(&packet, step).unwrap());
    let step = Step::Reverse {
        line: LineSpec::EdgeOnto {
            moving: (at(0.0, H), at(0.0, 0.25987499999999997)),
            target: (at(W, H / 2.0), at(0.10500000000000008, H / 2.0)),
        },
        way: ReverseWay::Outside,
        flaps: FlapChoice::All,
        spine: None,
    };
    assert_eq!(fold_pair(&packet, &mirror, &step), Err(PairError::NoPartner(NoPartner::NoneFound)));
}
