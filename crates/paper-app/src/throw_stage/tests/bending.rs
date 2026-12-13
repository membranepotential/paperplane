//! The switch "Paper bends" (D73): off at the start, the bending worked
//! out beside the frames with a line that says so, a flight of bending
//! paper that bends, one rule of folding up for both papers (D68), the
//! same throw repeated the other way, and the journal that names the paper.

use paper_flight::flex::ReleaseShape;
use paper_flight::structure::Member;
use paper_flight::{AeroParams, Ending, Environment, FlightClass};
use paper_fold::Preset;

use super::{FRAME, Player};
use crate::core::Core;
use crate::headless::Headless;
use crate::journal::event::{Event, PaperName, ReleaseName, Screen};
use crate::journal::feed::{OpeningPlane, Start};
use crate::journal::time::Wall;
use crate::journal::{About, Journal, MemoryLog, MemorySink, Mode, Opening, Recorder};
use crate::plane::{Origin, Plane};
use crate::state::{App, Stage};
use crate::throw_stage::flight::{Airframe, Flight, Flown, Measure, Readiness};
use crate::throw_stage::phase::Phase;
use crate::throw_stage::settings::{Gauge, Paper, ReleaseAngles, Side, ThrowMode, ThrowSettings, usually_off};
use crate::throw_stage::{ThrowState, text};

/// The airframe of a plane of the gallery, stiffened and with its bending
/// model. A test may wait for the model; a frame never does (D77).
fn airframe(preset: Preset) -> Airframe {
    let plane = Plane::new(Origin::Preset(preset));
    let ready = plane.flight_ready().expect("a plane of the gallery flies");
    let mut airframe = Airframe::new(ready.geometry(), &Environment::default()).expect("a plane of the gallery flies");
    airframe.bend_now();
    airframe
}

/// Whether a flight turned a part beyond the fold limit: `paper-flight`
/// records a strain for it, also in a flight that then folds up.
fn reached_the_limit(flown: &Flown) -> bool {
    !flown.trajectory().strains.is_empty()
}

/// The whole flight of a throw at `speed` with the screen's other defaults.
fn fly(airframe: &mut Airframe, speed: f64, paper: Paper) -> Flown {
    let thrown = ThrowSettings { speed, angles: ReleaseAngles::default() };
    let mut flight = Flight::start(airframe, thrown, Environment::default(), paper, Measure::Bend)
        .expect("the bending model is worked out")
        .expect("inside the hall");
    loop {
        if let (_, Some(end)) = flight.run(10_000) {
            return flight.flown(end);
        }
    }
}

#[test]
fn the_switch_is_off_at_the_start_of_every_session() {
    assert_eq!(ThrowState::default().paper, Paper::Stiff);
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    assert!(player.app.is_visible("throw-simulation"), "the section of the switch is in the throw panel");
    assert!(!player.app.is_visible("throw-bends"), "closed at the start (request 186)");
    player.app.click("throw-simulation").expect("the section opens");
    player.app.advance(FRAME);
    assert!(player.app.is_visible("throw-bends"), "the switch is in the section");
    assert!(!player.tells(text::PAPER_BENDS_NOTE), "what it does is its tooltip, not a line (D92)");
    player.throw_exact();
    assert_eq!(player.flying().flight.paper(), Paper::Stiff);
    player.land();
    assert!(player.tells(&text::paper_of(None)), "the card names the paper");
}

/// On, the screen says that it works and keeps drawing while the bending is
/// worked out beside the frames; then the line goes, and the next
/// throw flies bending paper, bends, and draws the plane bent.
#[test]
fn on_the_bending_is_worked_out_and_the_next_throw_bends() {
    let mut player = Player::at_first_sight(Headless::new(1280.0, 800.0));
    player.app.advance(FRAME);
    player.flip_paper();
    assert_eq!(player.state().paper, Paper::Bending);
    assert_eq!(player.session().airframe.readiness(), Readiness::Waiting);
    assert!(player.tells(text::preparing(Paper::Bending)), "it says that it works");
    assert!(player.app.repaint_after().is_zero(), "and it keeps drawing until the bending is there");
    player.until_bent();
    assert_eq!(player.session().airframe.readiness(), Readiness::Ready);
    assert!(!player.tells(text::preparing(Paper::Bending)), "then the line goes");

    player.throw_exact();
    assert_eq!(player.flying().flight.paper(), Paper::Bending);
    player.app.advance(0.2);
    let plane = player.session().airframe.geometry().clone();
    let drawn = player.app.scene().and_then(|scene| scene.paper.as_ref()).expect("the plane is drawn");
    assert_ne!(*drawn.geometry, *plane, "bent in the air");
    player.land();
    let flown = &player.landed().flown;
    let bent = flown.bend().expect("bending paper bends").largest();
    assert!(bent.degrees() > 0.5, "{bent:?}");
    assert!(player.tells(&text::paper_of(flown.bend())), "the card says how far");
    let lies = player.app.scene().and_then(|scene| scene.paper.as_ref()).expect("drawn").geometry.clone();
    assert_eq!(Some(&*lies), flown.bent_at(flown.duration()).as_ref(), "it lies as the flight left it");
}

/// The dart's parts turn about 20° at 20 m/s (D60 to D62) and it does not
/// fold up; The Basic folds up at 15 m/s with bending paper. The mark "can
/// fold up" is the slowest speed of the scan at which a test throw of the
/// way that flies folded it up (D77).
#[test]
fn bending_paper_bends_the_dart_and_folds_the_basic_up() {
    let mut dart = airframe(Preset::ClassicDart);
    let hard = fly(&mut dart, 20.0, Paper::Bending);
    let bent = hard.bend().and_then(|bend| bend.at_fold()).expect("bending").degrees();
    assert!((14.0..=30.0).contains(&bent), "the dart bends about 20° at 20 m/s: {bent}°");
    assert!(!matches!(hard.ending(), Some(Ending::FoldedUp(_))), "{:?}", hard.ending());

    let mut basic = airframe(Preset::TheBasic);
    let folded = fly(&mut basic, 15.0, Paper::Bending);
    assert!(matches!(folded.report().class, FlightClass::FoldedUp { .. }), "{:?}", folded.report().class);
    assert_eq!(folded.paper(), Paper::Bending);
    let (angles, air) = (ReleaseAngles::default(), Environment::default());
    assert_eq!(basic.can_fold_from(angles, Paper::Bending), None, "not before it is scanned for");
    let frames = std::iter::from_fn(|| basic.search_folds(angles, Paper::Bending, &air).then_some(())).count();
    let bending = basic.can_fold_from(angles, Paper::Bending).expect("it can fold up");
    // A throw with the arm's usual error folds it up at 10 m/s, the exact
    // throw from 14.5 m/s (R13's sweep). Between the two some speeds hold:
    // the mark is where it can begin, not where it always does.
    assert_eq!(bending, 10.0, "found in {frames} frames");
    assert!(!reached_the_limit(&fly(&mut basic, 8.0, Paper::Bending)), "a gentle throw holds");

    // The dart holds at every speed of the slider.
    while dart.search_folds(angles, Paper::Bending, &air) {}
    assert_eq!(dart.can_fold_from(angles, Paper::Bending), None);
}

/// The same throw folds up by one rule with either paper (D68): a part of
/// the bending model beyond 45° for 40 ms. The Stable at 25 m/s folded up
/// at the release by the older stiffness check of D21 (30°, without the
/// relief of a turned wing), which the screen flew for stiff paper until
/// W5; the watched flight lets it fly, as bending paper does. The Basic at
/// 25 m/s folds up with either paper, at a part of the mesh.
#[test]
fn the_same_throw_folds_up_by_one_rule_with_either_paper() {
    let mut stable = airframe(Preset::TheStable);
    let thrown = ThrowSettings { speed: 25.0, angles: ReleaseAngles::default() };
    let params = paper_flight::structure::StiffnessParams::default();
    let structure = paper_flight::structure::Structure::new(stable.geometry(), stable.model(), params);
    let structure = std::sync::Arc::new(structure.expect("The Stable is stiff enough to work out"));
    let (air, params) = (Environment::default(), AeroParams::default());
    let checked = paper_flight::simulate_with_structure(structure, thrown.params(), air, params, 40.0).expect("in");
    assert!(matches!(checked.ending, Some(Ending::FoldedUp(_))), "the older check folds it: {:?}", checked.ending);
    for paper in [Paper::Stiff, Paper::Bending] {
        let flown = fly(&mut stable, 25.0, paper);
        assert!(matches!(flown.ending(), Some(Ending::Landed(_))), "{paper:?}: {:?}", flown.ending());
    }

    let mut basic = airframe(Preset::TheBasic);
    for paper in [Paper::Stiff, Paper::Bending] {
        let flown = fly(&mut basic, 25.0, paper);
        assert_eq!(flown.paper(), paper);
        let Some(Ending::FoldedUp(fold)) = flown.ending() else { panic!("{paper:?}: {:?}", flown.ending()) };
        assert!(matches!(fold.member, Member::Part(_)), "{paper:?}: a part of the mesh, {:?}", fold.member);
    }
}

/// The mark "can fold up" of stiff paper is what a throw of stiff paper
/// does: at the mark a throw with the arm's usual error folds it up, a
/// toss holds. It is found as the mark of bending paper is, so the two
/// differ only by the paper.
#[test]
fn the_mark_of_stiff_paper_is_what_a_throw_of_stiff_paper_does() {
    let mut basic = airframe(Preset::TheBasic);
    let (angles, air) = (ReleaseAngles::default(), Environment::default());
    assert_eq!(basic.can_fold_from(angles, Paper::Stiff), None, "not before it is scanned for");
    while basic.search_folds(angles, Paper::Stiff, &air) {}
    let stiff = basic.can_fold_from(angles, Paper::Stiff).expect("stiff paper can fold up too");
    let gauge = Gauge::for_plane(basic.handling().throw_speeds().as_ref());
    let off = |side| usually_off(ThrowSettings { speed: stiff, angles }, gauge, side);
    let folds = |thrown: ThrowSettings| {
        let mut flight =
            Flight::start(&basic, thrown, air, Paper::Stiff, Measure::Bend).expect("worked out").expect("inside");
        loop {
            if let (_, Some(end)) = flight.run(10_000) {
                return matches!(end.ending(), Some(Ending::FoldedUp(_)));
            }
        }
    };
    assert!(folds(off(Side::Right)) || folds(off(Side::Left)), "at the mark: {stiff} m/s");
    assert!(!reached_the_limit(&fly(&mut basic, stiff - 1.0, Paper::Stiff)), "a slower throw holds");
    while basic.search_folds(angles, Paper::Bending, &air) {}
    let bending = basic.can_fold_from(angles, Paper::Bending).expect("bending paper can fold up");
    assert_ne!(stiff, bending, "each paper has its own mark");
    assert_eq!(basic.can_fold_from(angles, Paper::Stiff), Some(stiff), "and both are kept");
}

/// A throw of bending paper whose bend at the release could not be worked
/// out (D61) left the hand unbent; the card says so, and the screen tells
/// the journal. Nakamura lock at 30 m/s is such a throw.
#[test]
fn a_throw_that_left_the_hand_unbent_says_so() {
    let mut nakamura = airframe(Preset::NakamuraLock);
    let flown = fly(&mut nakamura, 30.0, Paper::Bending);
    assert_eq!(flown.release_shape(), Some(ReleaseShape::Unsettled));
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    player.show_landed(flown);
    assert!(player.tells(text::LEFT_UNBENT), "the card says it");
    let Stage::Throw(stage) = player.app.core().app().stage() else { panic!("the Throw step is open") };
    let told = stage.told().expect("a plane that flies");
    assert_eq!(told.release, Some(ReleaseShape::Unsettled));

    // A throw that left the hand bent says nothing of it.
    let mut dart = airframe(Preset::ClassicDart);
    let balanced = fly(&mut dart, 10.0, Paper::Bending);
    assert_eq!(balanced.release_shape(), Some(ReleaseShape::Balanced));
    player.show_landed(balanced);
    assert!(!player.tells(text::LEFT_UNBENT));
}

/// "Repeat the throw" after the switch was flipped throws exactly the
/// values of the flight on the card, the error of the arm included, the
/// other way. The next repeat is an ordinary one, a little different.
#[test]
fn repeat_after_the_switch_repeats_the_throw_the_other_way() {
    let mut player = Player::desktop();
    let aim = player.plane_at();
    player.press(aim);
    player.app.advance(0.3);
    player.release(aim);
    player.land();
    let stiff = player.landed().flown.thrown;
    assert_eq!(player.landed().flown.paper(), Paper::Stiff);

    player.flip_paper();
    player.app.click("throw-repeat").expect("the tool row offers it");
    assert_eq!(player.flying().flight.thrown(), stiff, "the same values");
    assert_eq!(player.flying().flight.paper(), Paper::Bending);
    player.land();

    player.app.click("throw-repeat").expect("the tool row offers it");
    assert_ne!(player.flying().flight.thrown(), stiff, "a repeat is a little different");
    assert_eq!(player.flying().flight.paper(), Paper::Bending);
}

/// "Throw it 20 times" after the switch was flipped throws the same twenty
/// throws the other way, and its card says how many folded up.
#[test]
fn a_series_after_the_switch_repeats_its_throws_the_other_way() {
    let mut player = Player::desktop();
    player.state().mode = ThrowMode::Exact;
    player.state().speed = 16.0;
    player.app.advance(FRAME);
    let series = |player: &mut Player| {
        player.app.click("throw-series").expect("the tool row has it");
        player.until_done(120.0);
        let Stage::Throw(stage) = player.app.core().app().stage() else { panic!("the Throw step is open") };
        let told = stage.told().expect("the dart flies");
        (told.paper, told.series_throws)
    };
    let (paper, stiff) = series(&mut player);
    assert_eq!(paper, Some(Paper::Stiff));
    player.flip_paper();
    let (paper, bending) = series(&mut player);
    assert_eq!(paper, Some(Paper::Bending));
    let thrown =
        |throws: &[(paper_flight::ThrowParams, _)]| throws.iter().map(|(params, _)| *params).collect::<Vec<_>>();
    assert_eq!(thrown(&bending), thrown(&stiff), "the same twenty throws");
    assert!(bending.iter().all(|(_, flight)| flight.paper == Paper::Bending));
    let folded = bending.iter().filter(|(_, flight)| flight.sentence.starts_with("Folded up")).count();
    assert!(player.tells(&text::paper_of_series(Paper::Bending, folded, bending.len())), "the card counts them");
}

/// A player at a desktop window with the Classic dart in the Throw step,
/// journaled in full.
pub(super) fn journaled() -> (Player, MemoryLog) {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, About::now(Mode::Full, "test".into(), Wall::UTC));
    let plane = OpeningPlane::Gallery { id: "classic_dart".into() };
    let opening = Opening { start: Start::Plane { plane, step: Screen::Fold }, ..Opening::classic_dart() };
    let core = opening.core().expect("the dart opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&opening, &core);
    (Player::at(Headless::recorded(core, recorder, 1280.0, 800.0)), log)
}

/// The journal names the paper of a throw, the largest turn of its landing,
/// and the `paper-cli` call that flies it the same way.
#[test]
fn the_journal_names_the_paper_and_how_far_it_bent() {
    let (mut player, log) = journaled();
    player.app.advance(FRAME);
    player.flip_paper();
    player.throw_exact();
    player.land();
    let entries = log.entries();
    let thrown = entries.iter().find_map(|entry| match entry.event() {
        Event::Thrown { paper, release, file, .. } => Some((*paper, *release, file.clone())),
        _ => None,
    });
    let (paper, release, file) = thrown.expect("a throw is journaled");
    assert_eq!(paper, PaperName::Bending);
    assert_eq!(release, Some(ReleaseName::Balanced), "the dart leaves the hand bent in the balance (D61)");
    let kept = log.text(&file).expect("the kept plane is written");
    let call = kept.lines().find(|line| line.contains("paper-cli")).expect("with its call");
    assert!(call.ends_with(" --bending"), "{call}");
    let landed = entries.iter().find_map(|entry| match entry.event() {
        Event::Landed { landing, .. } => Some(landing.clone()),
        _ => None,
    });
    let landing = landed.expect("the throw landed");
    // Review finding H2: both numbers of the card, from `FlexModel::bend`.
    let bend = player.landed().flown.bend().expect("bending paper");
    assert_eq!(landing.bent, Some(bend.largest().degrees()), "as the flight panel says it");
    assert_eq!(landing.at_fold, bend.at_fold().map(|turn| turn.degrees()));
    assert_eq!(landing.between_folds, Some(bend.between_folds().degrees()));
    let summary = crate::journal::summary::summary(&entries);
    assert!(summary.contains("Bending paper") && summary.contains("bent up to"), "{summary}");
}

/// A plane whose bending cannot be worked out says so under the switch,
/// and flies stiff.
#[test]
fn a_plane_that_cannot_bend_says_so_and_flies_stiff() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    player.session().airframe.cannot_bend();
    player.flip_paper();
    player.app.advance(FRAME);
    let Readiness::Cannot(why) = player.session().airframe.readiness() else { panic!("it cannot bend") };
    assert!(player.tells(text::cannot_bend(why)));
    player.throw_exact();
    assert_eq!(player.flying().flight.paper(), Paper::Stiff);
    assert!(matches!(player.phase(), Phase::Flying(_)));
}

/// With the switch on, the speed slider marks where bending paper can fold
/// up: The Basic's mark is the speed the scan for bending paper finds, a
/// few seconds after the switch, without a frame that waits.
#[test]
fn the_mark_can_fold_up_follows_the_paper() {
    let core = Core::new(App::with_plane(Plane::new(Origin::Preset(Preset::TheBasic))));
    let mut player = Player::at(Headless::with_core(core, 1280.0, 800.0));
    player.state().mode = ThrowMode::Exact;
    player.app.advance(FRAME);
    let angles = player.state().angles;
    player.flip_paper();
    assert_eq!(player.session().can_fold_from(angles, Paper::Bending), None, "no mark while it is scanned for");
    player.app.advance(FRAME);
    assert!(player.app.shows_text(text::SEEKING_MARK), "and a line under the slider says so");
    player.until_bent();
    player.until_marked(Paper::Bending);
    assert!(!player.tells(text::SEEKING_MARK), "the line goes with the scan");
    // With the exact values too, the line then says which angle and paper
    // the mark is for, and that another angle can take it away (request 88).
    assert!(player.tells(&text::fold_mark_for(angles.elevation)), "the line names the mark's angle");
    let shown = player.session().can_fold_from(angles, Paper::Bending).expect("the screen scanned for it");
    let mut basic = airframe(Preset::TheBasic);
    while basic.search_folds(angles, Paper::Bending, &Environment::default()) {}
    let searched = basic.can_fold_from(angles, Paper::Bending);
    assert_eq!(Some(shown), searched, "the mark of bending paper");
    assert!(player.app.shows_text(text::MAY_FOLD), "the slider names the mark");
    player.app.advance(1.0);
    assert!(!player.app.repaint_after().is_zero(), "then the window sleeps again");
}

/// What drawing the bent plane costs the renderer per frame: the geometries
/// of a bending flight, one per frame of 60 Hz, against the same geometry
/// drawn again and again. Measures and checks nothing:
///
/// ```sh
/// cargo test --release -p paper-app --lib the_cost_of_drawing_a_bent_plane -- --ignored --nocapture
/// ```
#[test]
#[ignore = "measures; run by hand"]
fn the_cost_of_drawing_a_bent_plane() {
    use paper_geom::{Angle, DVec3};
    use paper_render::{Camera, Exaggeration, Gpu, PlacedPlane, Pose, Renderer, Scene};
    let gpu = pollster::block_on(Gpu::headless()).expect("a GPU adapter");
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    let at = DVec3::new(1.2, 0.7, 0.0);
    let camera = Camera { eye: DVec3::new(0.8, 1.0, -0.4), target: at, fov_y: Angle::from_degrees(40.0) };
    let draw = |renderer: &mut Renderer, geometry: &paper_fold::PlaneGeometry| {
        let plane = PlacedPlane { geometry, pose: Pose::at(at), exaggeration: Exaggeration::NONE };
        let start = std::time::Instant::now();
        renderer.render_to_image(&gpu, &Scene { camera, plane: Some(plane), overlay: &[] }, [64, 64]).expect("drawn");
        start.elapsed().as_secs_f64() * 1e3
    };
    for preset in [Preset::ClassicDart, Preset::TheChamp, Preset::TheBasic] {
        let airframe = airframe(preset);
        let thrown = ThrowSettings { speed: 12.0, angles: ReleaseAngles::default() };
        let mut flight = Flight::start(&airframe, thrown, Environment::default(), Paper::Bending, Measure::Bend)
            .expect("the bending model is worked out")
            .expect("thrown");
        let mut bent = Vec::new();
        let mut shaping = 0.0;
        while bent.len() < 120 {
            if let (_, Some(_)) = flight.run(33) {
                break;
            }
            let start = std::time::Instant::now();
            bent.extend(flight.bent_now());
            shaping += start.elapsed().as_secs_f64() * 1e3;
        }
        let mean = |times: &[f64]| times.iter().sum::<f64>() / times.len() as f64;
        let still: Vec<f64> = (0..bent.len()).map(|_| draw(&mut renderer, airframe.geometry())).collect();
        let before = renderer.paper_work();
        let moving: Vec<f64> = bent.iter().map(|geometry| draw(&mut renderer, geometry)).collect();
        let after = renderer.paper_work();
        println!(
            "{preset:?}: {} frames; bent() {:.3} ms per frame; drawn unchanged {:.2} ms, bent anew {:.2} ms (worst {:.2}); \
             analyses {}, meshes {}, allocations {}",
            bent.len(),
            shaping / bent.len() as f64,
            mean(&still[1..]),
            mean(&moving),
            moving.iter().copied().fold(0.0, f64::max),
            after.analyses - before.analyses,
            after.meshes - before.meshes,
            after.allocations - before.allocations,
        );
    }
}

/// A stiff plane that the air folds up (D68) is drawn in the shape its
/// watched bending model folded up in: when the flight ends, at rest, and
/// at the end of the replay. Before that it flies stiff and is drawn
/// unbent. The Basic thrown at 25 m/s folds up with stiff paper.
#[test]
fn a_stiff_plane_that_folds_up_is_drawn_folded_up() {
    let core = Core::new(App::with_plane(Plane::new(Origin::Preset(Preset::TheBasic))));
    let mut player = Player::at(Headless::with_core(core, 1280.0, 800.0));
    player.state().speed = 25.0;
    let unbent = player.session().airframe.geometry().clone();
    let drawn = |player: &Player| {
        let scene = player.app.scene().and_then(|scene| scene.paper.as_ref()).expect("the plane is drawn");
        paper_fold::PlaneGeometry::clone(&scene.geometry)
    };
    player.throw_exact();
    assert_eq!(player.flying().flight.paper(), Paper::Stiff);
    assert_eq!(drawn(&player), *unbent, "in the air stiff paper is drawn unbent");
    player.land();
    let flown = player.landed().flown.clone();
    assert!(matches!(flown.ending(), Some(Ending::FoldedUp(_))), "it folds up: {:?}", flown.ending());
    let folded = drawn(&player);
    assert_ne!(folded, *unbent, "the plane ends folded up, not whole");
    assert_eq!(Some(&folded), flown.bent_at(flown.duration()).as_ref(), "in the shape it folded up in");
    player.settle();
    assert_eq!(drawn(&player), folded, "and lies so");

    player.app.click("replay").expect("the card offers it");
    for (part, shape) in [(0.0, &*unbent), (0.99, &*unbent), (1.0, &folded)] {
        let Phase::Replay(replay) = &mut player.session().phase else { panic!("the replay runs") };
        replay.playing = false;
        replay.time = part * replay.landed.flown.duration();
        player.app.advance(FRAME);
        assert!(drawn(&player) == *shape, "in the replay, {part} of the way");
    }
}

/// "Bent up to" stands in the flight panel for every flight of bending
/// paper (D92): in the air, on the result, and at every moment of the
/// replay, its start too. So the list of events under it stays where it
/// is. A flight of stiff paper has no such row.
#[test]
fn bent_up_to_shows_for_every_flight_of_bending_paper() {
    let mut player = Player::desktop();
    player.flip_paper();
    player.throw_exact();
    assert_eq!(player.flying().flight.paper(), Paper::Bending);
    assert!(player.app.shows_text(text::BENT), "in the air");
    player.land();
    assert!(player.app.shows_text(text::BENT), "on the result");
    player.settle();
    player.app.click("replay").expect("the card offers it");
    for part in [0.0, 0.5, 1.0] {
        let Phase::Replay(replay) = &mut player.session().phase else { panic!("the replay runs") };
        replay.playing = false;
        replay.time = part * replay.landed.flown.duration();
        player.app.advance(FRAME);
        assert!(player.app.shows_text(text::BENT), "in the replay, {part} of the way");
    }

    player.settle();
    player.app.click("replay-close").expect("the replay can be closed");
    player.flip_paper();
    player.settle();
    player.app.click("throw").expect("the exact values have their button");
    assert_eq!(player.flying().flight.paper(), Paper::Stiff);
    assert!(!player.app.shows_text(text::BENT), "stiff paper in the air");
    player.land();
    assert!(!player.app.shows_text(text::BENT), "and on its result");
}
