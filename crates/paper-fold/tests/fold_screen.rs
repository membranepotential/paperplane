//! What the fold screen asks the engine, through the public API: where a
//! dragged line can snap, what a click hits, what a fold would move, where
//! a refused fold fails, and how a program is edited.

use paper_fold::{
    Direction, FlapChoice, FoldError, FoldProgram, HingeAngle, LandmarkKind, LineSpec, Location, Mark, MirrorLine,
    NoSuchStep, Packet, Paper, PaperPoint, PaperSide, Preset, Shape, ShapeError, SheetSize, Step, ViewFrom, fold,
    fold_step, preview_step, resolve_line, shape,
};
use paper_geom::{Angle, DVec2, Grammage, Thickness};

const W: f64 = 0.210;
const H: f64 = 0.297;

fn at(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

/// A line in packet coordinates through `point`, at `degrees` from the x axis.
fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

fn valley(line: LineSpec, flaps: FlapChoice) -> Step {
    Step::Fold { line, direction: Direction::Valley, flaps }
}

fn sheet() -> Packet {
    Packet::unfolded(Paper::A4_80).unwrap()
}

/// The sheet folded in half: the left half lies face down on the right half.
fn folded_in_half() -> Packet {
    fold_step(&sheet(), &valley(free(W / 2.0, 0.0, 90.0), FlapChoice::All)).unwrap()
}

/// The place of a refusal on the packet.
fn on_packet(place: &Location, packet: &Packet) -> Mark {
    place.on_packet(packet).expect("the place names a facet of the packet")
}

#[test]
fn landmarks_say_what_they_are_and_where_they_lie_on_the_packet() {
    let packet = folded_in_half();
    let landmarks = packet.landmarks();
    let find = |x: f64, y: f64| {
        let found = landmarks.iter().find(|mark| mark.point.0.distance(DVec2::new(x, y)) < 1e-12);
        found.unwrap_or_else(|| panic!("no landmark at ({x}, {y})"))
    };
    // The top left corner of the sheet lies on the top right corner of the packet.
    let corner = find(0.0, H);
    assert_eq!(corner.kind, LandmarkKind::SheetCorner);
    assert!(corner.on_packet.distance(DVec2::new(W, H)) < 1e-12);
    // The crease of the fold: its ends and its middle.
    assert_eq!(find(W / 2.0, 0.0).kind, LandmarkKind::CreaseEnd);
    assert_eq!(find(W / 2.0, H / 2.0).kind, LandmarkKind::CreaseMidpoint);
    // The middle of the left edge of the sheet lies on the right edge of the packet.
    let middle = find(0.0, H / 2.0);
    assert_eq!(middle.kind, LandmarkKind::EdgeMidpoint);
    assert!(middle.on_packet.distance(DVec2::new(W, H / 2.0)) < 1e-12);
    // A second crease across the first: they cross inside the sheet.
    let crossed = fold_step(&packet, &Step::Crease(free(0.0, 0.1, 0.0))).unwrap();
    let crossing = crossed.landmarks().into_iter().find(|mark| mark.kind == LandmarkKind::CreaseCrossing).unwrap();
    assert!(crossing.point.0.distance(DVec2::new(W / 2.0, 0.1)) < 1e-12);

    // A landmark is a point for a line construction: fold the corner onto
    // the middle of the crease.
    let onto = LineSpec::PointOnto { moving: corner.point, target: find(W / 2.0, H / 2.0).point };
    assert!(fold_step(&packet, &valley(onto, FlapChoice::All)).is_ok());
}

#[test]
fn a_click_hits_the_layer_on_top() {
    let packet = folded_in_half();
    let click = DVec2::new(0.15, 0.1);
    // From above: the left half, turned over, then the right half.
    let above = packet.layers_at(click, ViewFrom::Above);
    let [top, bottom] = above.as_slice() else { panic!("two layers expected") };
    assert_eq!((top.facet, top.showing), (1, PaperSide::Back));
    assert!(top.point.0.distance(DVec2::new(W - 0.15, 0.1)) < 1e-12);
    assert_eq!((bottom.facet, bottom.showing), (0, PaperSide::Front));
    assert!(bottom.point.0.distance(click) < 1e-12);
    // From below the order and the sides are the other way round.
    let below = packet.layers_at(click, ViewFrom::Below);
    assert_eq!(
        below.iter().map(|layer| (layer.facet, layer.showing)).collect::<Vec<_>>(),
        [(0, PaperSide::Back), (1, PaperSide::Front)]
    );
    // Beside the packet there is nothing.
    assert!(packet.layers_at(DVec2::new(0.05, 0.1), ViewFrom::Above).is_empty());
}

#[test]
fn a_line_dragged_close_to_a_corner_snaps_onto_it() {
    let packet = sheet();
    // A diagonal that passes the bottom left corner at 3 µm.
    let dragged = free(0.000_004, 0.0, 45.0);
    let resolved = resolve_line(&packet, &dragged).unwrap();
    assert!(resolved.is_snapped());
    assert!(resolved.constructed.signed_distance(DVec2::ZERO).abs() > 2e-6);
    assert!(resolved.line.signed_distance(DVec2::ZERO).abs() < 1e-12);
    let [corner] = resolved.snapped_to.as_slice() else { panic!("one corner expected") };
    assert_eq!((corner.facet, corner.on_sheet), (0, Mark::Point(DVec2::ZERO)));
    // A line well away from any corner is used as it is.
    let clear = resolve_line(&packet, &free(0.05, 0.0, 45.0)).unwrap();
    assert!(!clear.is_snapped() && clear.line == clear.constructed);
}

#[test]
fn a_fold_is_previewed_before_it_is_made() {
    let packet = folded_in_half();
    // A corner fold through the upper layer only.
    let corner = valley(LineSpec::Through(at(0.06, H), at(0.0, 0.2)), FlapChoice::Only(vec![0]));
    let preview = preview_step(&packet, &corner).unwrap();
    // The line offers one flap per layer, and the step takes the upper one.
    assert_eq!(preview.flaps.len(), 2);
    let [piece] = preview.moving.as_slice() else { panic!("one piece moves") };
    assert_eq!(piece.facet, 1);
    assert_eq!(piece.outline.vertices().len(), 3);
    // The piece lies on the left of the line and lands on its right.
    let line = preview.line.line;
    let before = piece.outline.transformed(&piece.from);
    let after = piece.outline.transformed(&piece.to);
    assert!(before.vertices().iter().all(|&corner| line.signed_distance(corner) > -1e-12));
    assert!(
        before
            .vertices()
            .iter()
            .zip(after.vertices().iter().rev())
            .all(|(&from, _)| { after.vertices().iter().any(|&to| to.distance(line.reflect(from)) < 1e-12) })
    );
    // The packet after the step is what `fold_step` gives.
    assert_eq!(preview.after, fold_step(&packet, &corner).unwrap());
    // Only the layer that folds is cut.
    assert_eq!(preview.after.facets().len(), 3);
}

#[test]
fn a_refused_fold_says_where_it_fails() {
    // Blocked: the lower layer cannot come up through the upper one.
    let packet = folded_in_half();
    let lower_up = valley(free(0.15, 0.0, 270.0), FlapChoice::Only(vec![1]));
    let Err(FoldError::Blocked { by, at: place }) = fold_step(&packet, &lower_up) else { panic!("blocked") };
    assert_eq!((by, place.facet), (1, 0));
    let Mark::Point(under) = on_packet(&place, &packet) else { panic!("a point") };
    assert!(packet.facets()[by].packet_outline().contains(under) && under.x > 0.15);

    // Too thick: a strip of 5 mm of board 2 mm thick, along the whole line.
    let board = Paper { size: SheetSize::A4, grammage: Grammage::from_gsm(400.0), thickness: Thickness::from_mm(2.0) };
    let packet = Packet::unfolded(board).unwrap();
    let strip = valley(free(0.0, 0.005, 180.0), FlapChoice::All);
    let Err(FoldError::TooThick { layers: 1, at: place }) = fold_step(&packet, &strip) else { panic!("too thick") };
    let Mark::Segment(from, to) = on_packet(&place, &packet) else { panic!("a stretch of the line") };
    assert!((from.y - 0.005).abs() < 1e-12 && (to.y - 0.005).abs() < 1e-12 && (from.x - to.x).abs() > W - 1e-9);

    // A sliver: the bottom right corner folded up along a steep line. The
    // flap ends in a point of 4° at (W, 0.15). A line across it 0.1 mm
    // below the point would cut off a tip 7 µm wide.
    let corner = valley(LineSpec::Through(at(W, 0.15), at(W - 0.01, 0.0)), FlapChoice::All);
    let packet = fold_step(&sheet(), &corner).unwrap();
    let across = |height: f64| valley(free(0.0, height, 0.0), FlapChoice::All);
    let Err(FoldError::Sliver { at: place, instead }) = fold_step(&packet, &across(0.1499)) else { panic!("a sliver") };
    // The place is the longest edge of the tip, which ends in the point.
    let Mark::Segment(from, to) = on_packet(&place, &packet) else { panic!("an edge of the tip") };
    let tip = DVec2::new(W, 0.15);
    assert!(from.distance(tip).min(to.distance(tip)) < 1e-9 && from.distance(to) < 0.000_2);
    // The engine offers the nearest line that works: the same line moved
    // onto the point.
    let instead = instead.expect("the line through the point can be folded");
    assert!(instead.signed_distance(tip).abs() < 1e-12 && instead.dir().distance(DVec2::X) < 1e-12);
    let through_the_point =
        LineSpec::Free { point: instead.point(), direction: Angle::from_radians(instead.dir().to_angle()) };
    assert!(fold_step(&packet, &valley(through_the_point, FlapChoice::All)).is_ok());
    // A line that passes the point at less than 0.01 mm is moved onto it
    // without asking.
    assert!(fold_step(&packet, &across(0.149_995)).is_ok());
}

#[test]
fn a_refused_shape_says_what_is_in_the_way() {
    let program = |steps: Vec<Step>| FoldProgram {
        paper: Paper::A4_80,
        steps,
        shape: Shape::default(),
        mirror: MirrorLine::default(),
    };
    let open = |step: usize, degrees: f64| Shape {
        hinges: vec![HingeAngle { step, angle: Angle::from_degrees(degrees) }],
        ..Shape::default()
    };
    // A corner folded through both layers of the sheet folded in half locks
    // the fold in half: the error names the corner fold.
    let half = valley(free(W / 2.0, 0.0, 90.0), FlapChoice::All);
    let corner = valley(free(0.18, H, 45.0), FlapChoice::All);
    let packet = fold(&program(vec![half, corner])).unwrap();
    assert_eq!(shape(&packet, &open(0, 90.0)), Err(ShapeError::Locked { step: 0, by: Some(1) }));

    // Two strips of 70 mm folded in from the left and from the right. The
    // right one lies on the left one, which therefore cannot unfold: the
    // error names a place on the left strip under the right one.
    let strips = vec![valley(free(0.07, 0.0, 90.0), FlapChoice::All), valley(free(0.14, 0.0, 270.0), FlapChoice::All)];
    let packet = fold(&program(strips)).unwrap();
    let Err(ShapeError::Collides { step: 0, at }) = shape(&packet, &open(0, 0.0)) else { panic!("collides") };
    let Mark::Point(place) = on_packet(&at, &packet) else { panic!("a point") };
    assert!(packet.facets()[at.facet].moved_by.contains(&0));
    assert!((0.07..=0.14).contains(&place.x));
}

#[test]
fn editing_the_steps_keeps_the_hinges_on_their_folds() {
    let mut program = Preset::ClassicDart.program();
    let before = program.clone();
    let [first, second] = program.shape.hinges.clone().try_into().expect("the dart opens its two wing folds");
    let guide = Step::Crease(LineSpec::Through(at(0.0, 0.1), at(W, 0.1)));

    // A step put in before the wing folds moves them on by one.
    program.insert_step(2, guide.clone()).unwrap();
    assert_eq!(program.steps.len(), before.steps.len() + 1);
    assert_eq!(program.steps[first.step + 1], before.steps[first.step]);
    let steps = |program: &FoldProgram| program.shape.hinges.iter().map(|hinge| hinge.step).collect::<Vec<_>>();
    assert_eq!(steps(&program), [first.step + 1, second.step + 1]);
    // Taking it out again gives the program as it was.
    assert_eq!(program.remove_step(2), Ok(Vec::new()));
    assert_eq!(program, before);

    // A wing fold taken out takes its hinge along; the other hinge follows its fold.
    assert_eq!(program.remove_step(first.step), Ok(vec![first]));
    assert_eq!(program.shape.hinges, [HingeAngle { step: second.step - 1, ..second }]);

    // A fold replaced by a fold keeps its hinge, replaced by a crease it loses it.
    let mut program = before.clone();
    let moved = valley(LineSpec::Through(at(0.07, 0.2), at(0.07, 0.0)), FlapChoice::All);
    assert_eq!(program.replace_step(first.step, moved), Ok(Vec::new()));
    assert_eq!(program.shape.hinges, before.shape.hinges);
    assert_eq!(program.replace_step(first.step, guide.clone()), Ok(vec![first]));

    // Undo back to the first two steps: both hinges go.
    let mut program = before.clone();
    assert_eq!(program.truncate_steps(2), [first, second]);
    assert!(program.steps.len() == 2 && program.shape.hinges.is_empty());

    // A position that does not exist changes nothing.
    assert_eq!(program.insert_step(4, guide.clone()), Err(NoSuchStep { step: 4, steps: 2 }));
    assert_eq!(program.remove_step(2), Err(NoSuchStep { step: 2, steps: 2 }));
    assert_eq!(program.replace_step(2, guide), Err(NoSuchStep { step: 2, steps: 2 }));
    assert_eq!(program.steps, before.steps[..2]);
}

#[test]
fn a_program_file_keeps_its_mirror_line() {
    // A file without a mirror line has the long centre line of the sheet.
    let dart = Preset::ClassicDart.program();
    assert_eq!(dart.mirror, MirrorLine::LongCentreLine);
    let line = dart.mirror.on_paper(&dart.paper).unwrap();
    assert!(line.signed_distance(DVec2::new(W / 2.0, 0.0)).abs() < 1e-12 && line.dir().x.abs() < 1e-12);
    let landscape = Paper { size: SheetSize { width: H, height: W }, ..Paper::A4_80 };
    assert!(MirrorLine::LongCentreLine.on_paper(&landscape).unwrap().dir().y.abs() < 1e-12);
    // Written without the default, so old readers and presets stay as they are.
    let text = ron::to_string(&dart).unwrap();
    assert!(!text.contains("mirror"));
    // A line that the player set is written and read back.
    let diagonal = FoldProgram { mirror: MirrorLine::Through(at(0.0, 0.0), at(W, W)), ..dart.clone() };
    let text = ron::to_string(&diagonal).unwrap();
    // Only the line is compared: an angle of 6° comes back from its text one
    // rounding step off (`Angle` keeps radians and writes degrees).
    assert_eq!(paper_fold::parse_program(&text).unwrap().mirror, diagonal.mirror);
    // Two points in one place are no line.
    let none = FoldProgram { mirror: MirrorLine::Through(at(0.1, 0.1), at(0.1, 0.1)), ..dart };
    assert_eq!(none.validate(), Err(paper_fold::ProgramError::NoMirrorLine));
}

/// The thickest place of a packet is a place: as many layers as a click
/// there hits, and no place of a fine grid over the packet has more. The
/// longest chain of overlapping facets, which sets the layer heights, is
/// longer on some planes.
#[test]
fn the_thickest_place_counts_the_layers_at_one_place() {
    let mut chains_are_longer = false;
    for preset in Preset::ALL {
        let packet = fold(&preset.program()).unwrap();
        let thickest = packet.thickest_place();
        assert_eq!(packet.layers_at(thickest.at, ViewFrom::Above).len(), thickest.layers, "{preset:?}");

        let corners = || packet.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
        let min = corners().fold(DVec2::splat(f64::INFINITY), DVec2::min);
        let max = corners().fold(DVec2::splat(f64::NEG_INFINITY), DVec2::max);
        // Off the lines of a round grid, so that no place lies on a crease.
        let sampled = (0..200 * 200)
            .map(|at| min + (max - min) * (DVec2::new(f64::from(at % 200), f64::from(at / 200)) + 0.37) / 200.0)
            .map(|place| packet.layers_at(place, ViewFrom::Above).len())
            .max()
            .unwrap();
        assert!(thickest.layers >= sampled, "{preset:?}: {} against {sampled} sampled", thickest.layers);
        assert!(thickest.layers <= sampled + 2, "{preset:?}: {} against {sampled} sampled", thickest.layers);

        let flat = shape(&packet, &Shape::default()).unwrap();
        let chain = flat.panels().iter().map(|panel| panel.stack_rank() as usize + 1).max().unwrap();
        assert!(chain >= thickest.layers, "{preset:?}");
        chains_are_longer |= chain > thickest.layers;
    }
    assert!(chains_are_longer, "on some preset the two numbers differ");
    assert_eq!(sheet().thickest_place().layers, 1);
    let halved = fold_step(&sheet(), &valley(free(W / 2.0, 0.0, 90.0), FlapChoice::All)).unwrap();
    let thickest = halved.thickest_place();
    assert_eq!(thickest.layers, 2);
    assert!((thickest.at - DVec2::new(0.75 * W, H / 2.0)).length() < 1e-9, "the middle of the half: {}", thickest.at);
}
