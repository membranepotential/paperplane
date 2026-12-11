//! Errors and edges of the throw screen: each ends in a sentence or a
//! working screen, never in a panic.

use paper_flight::structure::{Half, Member};
use paper_flight::{
    Ending, Environment, FlightClass, FoldUp, Hall, Landing, ModelError, Obstacle, Quantity, SimulationError,
};
use paper_geom::Angle;

use super::{FRAME, Player, glide_states};
use crate::core::Core;
use crate::headless::{Headless, ScriptError};
use crate::plane::{Origin, Plane};
use crate::state::{App, ScreenMut, Step};
use crate::throw_stage::flight::{CUT_OFF, Flown};
use crate::throw_stage::phase::{Aiming, Phase};
use crate::throw_stage::{ThrowStage, text};
use crate::ui::widgets::Unit;

fn refused(player: &Player) -> Option<&SimulationError> {
    match player.phase() {
        Phase::Aiming(Aiming { refused, .. }) => refused.as_ref(),
        _ => None,
    }
}

/// A plane whose folding fails has no shape to throw: the shell keeps the
/// Throw step shut, so the throw screen never sees it.
#[test]
fn a_plane_that_cannot_be_built_does_not_reach_the_throw_step() {
    let mut plane = Plane::new(Origin::Preset(paper_fold::Preset::ClassicDart));
    plane.set_program(crate::plane::tests::broken_program());
    let mut app = Headless::with_core(Core::new(App::with_plane(plane)), 1280.0, 800.0);
    assert!(matches!(app.click("step-throw"), Err(ScriptError::Disabled(_))), "the step is shut");
    assert!(matches!(app.core_mut().app_mut().go_to(Step::Throw), Err(paper_fold::BuildError::Fold(_))));
    assert_eq!(app.step(), Some(Step::Fold));
}

#[test]
fn a_plane_that_cannot_fly_says_why_and_leads_back_to_the_fold_step() {
    for mut player in [Player::desktop(), Player::phone()] {
        match player.app.core_mut().app_mut().screen_mut() {
            ScreenMut::Throw { stage, .. } => {
                *stage = ThrowStage { plane: stage.plane.clone(), session: Err(ModelError::Empty) };
            }
            _ => panic!("the Throw step is open"),
        }
        player.app.advance(0.1);
        let sentence = text::cannot_fly(&ModelError::Empty);
        let told = player.app.texts().iter().any(|shown| sentence.starts_with(shown.text.trim_end_matches('…')));
        assert!(told, "the screen says why: {:?}", player.app.texts());
        assert!(!player.app.is_visible("throw-series") && !player.app.is_visible("throw-exact"), "nothing to throw");
        // A press on the hall does nothing.
        player.app.tap_lasting("view", 0.3).expect("the view is there");
        player.app.click("change-plane").expect("the way back is offered");
        assert_eq!(player.app.step(), Some(Step::Fold));
    }
}

#[test]
fn a_throw_that_cannot_start_says_why_and_the_plane_stays_in_the_hand() {
    let mut player = Player::desktop();
    // The sliders keep every value of a throw in its range, so the hall
    // stands in for a throw the flight model refuses.
    player.session().environment.air_density = -1.0;
    player.throw_exact();
    assert!(matches!(refused(&player), Some(SimulationError::OutOfRange { quantity: Quantity::AirDensity, .. })));
    player.app.advance(FRAME);
    let sentence = text::cannot_start(refused(&player).expect("just refused"));
    assert!(player.app.shows_text(&sentence), "the throw panel says why: {sentence}");
    assert!(player.app.scene().is_some_and(|scene| scene.paper.is_some()), "the plane is still drawn");
    assert_eq!(player.state().throws, 0);

    // A throw that can start clears the sentence.
    player.session().environment = Environment::default();
    player.app.click("throw").expect("the button stays");
    assert!(matches!(player.phase(), Phase::Flying(_)));
    player.land();

    // A hall too low for the hand: aim and hold, the exact values and the
    // series all say so.
    player.session().environment.hall = Hall { height: 1.0, ..Hall::default() };
    player.app.click("throw").expect("the button stays");
    assert!(matches!(refused(&player), Some(SimulationError::StartsOutsideHall { obstacle: Obstacle::Ceiling, .. })));
    player.app.advance(FRAME);
    assert!(player.app.scene().is_some_and(|scene| scene.paper.is_some()), "the plane is drawn level");
    player.app.click("throw-series").expect("the tool row offers it");
    assert!(refused(&player).is_some(), "a series that cannot start says why too");
    player.app.click("throw-exact").expect("the switch is there");
    player.app.tap_lasting("view", 0.3).expect("the view is there");
    assert!(refused(&player).is_some() && player.state().log.throws().len() == 1, "nothing more was thrown");
}

#[test]
fn a_flight_into_a_wall_or_the_ceiling_ends_there_and_says_so() {
    let cases = [
        (Hall { length: 6.0, ..Hall::default() }, 0.0, 0.0, Obstacle::Wall, FlightClass::HitWall),
        (Hall { width: 4.0, ..Hall::default() }, 10.0, 30.0, Obstacle::Wall, FlightClass::HitWall),
        (Hall { height: 2.6, ..Hall::default() }, 60.0, 0.0, Obstacle::Ceiling, FlightClass::HitCeiling),
    ];
    for (hall, elevation, heading, obstacle, class) in cases {
        let mut player = Player::desktop();
        player.session().environment = Environment { hall, ..Environment::default() };
        player.state().speed = 12.0;
        player.state().angles.elevation = Angle::from_degrees(elevation);
        player.state().angles.heading = Angle::from_degrees(heading);
        player.throw_exact();
        player.land();
        let landed = player.landed();
        let Some(Ending::Landed(landing)) = landed.flown.ending() else {
            panic!("the flight ends at the {obstacle:?}, not as {:?}", landed.flown.ending())
        };
        assert_eq!((landing.obstacle, &landed.flown.report().class), (obstacle, &class));
        assert!(player.app.shows_text(&text::sentence(&class)), "the card names the {obstacle:?}");
        // It drops to the floor from there, and the camera shows it lying.
        player.app.advance(3.0);
        let lies = player.paper().translation;
        assert!(lies.y < 0.3 && player.sees(lies), "the camera shows the plane where it lies: {lies}");
        let fell = lies.with_y(0.0).distance(landing.point.with_y(0.0));
        assert!(fell < 0.8, "below the place it hit, {fell} m from it");
        let eye = player.app.camera().expect("a frame was drawn").eye;
        let inside = eye.x < hall.length - hall.throw_line && eye.y < hall.height && eye.z.abs() < hall.width / 2.0;
        assert!(inside, "from inside the hall: {eye}");
    }
}

#[test]
fn a_landing_behind_the_throw_line_is_named_with_its_distance() {
    let mut player = Player::desktop();
    let point = paper_geom::DVec3::new(-1.2, 0.0, 0.3);
    let landing = Landing { time: 1.5, point, distance: point.x, obstacle: Obstacle::Floor };
    let back = Flown::from_states(glide_states(1.5), Some(Ending::Landed(landing)), &player.handling());
    let class = back.report().class;
    player.show_landed(back);
    assert!(player.app.shows_text(&Unit::Metres.format(-1.2)), "the distance is negative");
    let sentence = text::what_happened(&class, Some(Obstacle::Floor));
    assert!(sentence.contains("came down behind the throw line"), "{sentence}");
    assert!(player.app.shows_text(&sentence), "{sentence}");
    assert!(player.app.is_visible("throw-again"));
}

/// A plane that turns back and hits the wall behind the thrower did not
/// come down there: the card says that it hit the wall.
#[test]
fn a_hit_on_the_wall_behind_the_throw_line_says_so() {
    let mut player = Player::desktop();
    let point = paper_geom::DVec3::new(-2.0, 1.4, 0.3);
    let landing = Landing { time: 1.5, point, distance: point.x, obstacle: Obstacle::Wall };
    let back = Flown::from_states(glide_states(1.5), Some(Ending::Landed(landing)), &player.handling());
    let class = back.report().class;
    assert_eq!(class, FlightClass::HitWall, "the report names the wall");
    player.show_landed(back);
    let sentence = text::what_happened(&class, Some(Obstacle::Wall));
    assert!(player.app.shows_text(&sentence), "{sentence}");
    assert!(sentence.contains("wall behind the throw line") && !sentence.contains("came down"), "{sentence}");
    assert!(!player.tells("came down"), "nothing on the screen says it came down");
}

#[test]
fn wings_that_fold_in_the_air_end_the_flight_with_that_sentence() {
    let mut player = Player::desktop();
    let states = glide_states(1.0);
    let at = states[states.len() - 1].position;
    let member = Member::Half(Half::Left);
    let fold_up = FoldUp { time: 1.0, position: at, member, load_factor: 7.0 };
    let folded = Flown::from_states(states, Some(Ending::FoldedUp(fold_up)), &player.handling());
    assert_eq!(folded.report().class, FlightClass::FoldedUp { member }, "the report names the end");
    let sentence = crate::throw_stage::panels::told(&folded);
    let speed = folded.state_at(1.0).velocity.length();
    assert_eq!(sentence, text::folded_up(false, 1.0, speed), "when and how fast");
    player.show_landed(folded);
    assert!(player.app.shows_text(&sentence), "the card says what happened: {sentence}");
    assert!(player.app.shows_text(&Unit::Metres.format(at.x)), "and how far the plane had come");
    assert!(player.app.is_visible("throw-again"));
    // It does not hang in the air: it falls to the floor, and the camera
    // shows it there.
    player.app.advance(2.0);
    let lies = player.paper().translation;
    assert!(lies.y < 0.2 && player.sees(lies), "the folded paper lies on the floor: {lies}");
}

#[test]
fn a_flight_that_never_lands_is_stopped_at_the_cut_off() {
    let mut player = Player::desktop();
    // Nothing pulls the plane down and no air slows it.
    player.session().environment = Environment { gravity: 0.0, air_density: 0.0, ..Environment::default() };
    player.state().speed = 2.0;
    player.state().angles.elevation = Angle::ZERO;
    player.throw_exact();
    player.land();
    let landed = player.landed();
    assert_eq!(landed.flown.ending(), None);
    assert!((landed.flown.duration() - CUT_OFF).abs() < 1e-6);
    assert!(player.app.shows_text(&text::cut_off(CUT_OFF)), "the card says that the flight was stopped");
    let distance = landed.flown.report().numbers.distance;
    assert!(player.app.shows_text(&Unit::Metres.format(distance)), "and how far it had come");
    player.app.click("replay").expect("a stopped flight can be replayed");
    player.app.advance(0.2);
    player.app.click("replay-close").expect("the replay can be closed");
    player.app.click("throw-again").expect("and thrown again");
}

#[test]
fn leaving_the_step_in_mid_flight_and_coming_back_finds_the_plane_in_the_hand() {
    let mut player = Player::desktop();
    player.throw_exact();
    player.land();
    player.app.click("throw-again").expect("the card offers it");
    player.app.advance(0.2);
    assert!(matches!(player.phase(), Phase::Flying(_)));

    player.app.click("step-shape").expect("the steps are in the top bar");
    player.app.advance(0.3);
    player.app.click("step-throw").expect("the dart can be thrown");
    assert!(matches!(player.phase(), Phase::Aiming(_)), "the plane is back in the hand");
    assert_eq!(player.state().log.throws().len(), 1, "the record keeps the flight that landed, not the one left");
    assert_eq!(player.state().mode, crate::throw_stage::settings::ThrowMode::Exact, "and the settings stay");
    player.app.click("throw").expect("and it throws");
    assert!(matches!(player.phase(), Phase::Flying(_)));
}

#[test]
fn another_plane_in_mid_flight_ends_the_flight_and_starts_a_new_record() {
    let mut player = Player::desktop();
    player.throw_exact();
    player.land();
    player.app.click("throw-again").expect("the card offers it");
    player.app.advance(0.2);
    let dart = player.app.core().app().thrown_plane().cloned().expect("the dart is thrown");

    player.app.core_mut().app_mut().open_plane(Origin::BlankSheet);
    player.app.advance(0.1);
    assert_eq!(player.app.step(), Some(Step::Fold), "a new plane opens in the Fold step");
    player.app.click("step-throw").expect("a sheet can be thrown");
    assert!(matches!(player.phase(), Phase::Aiming(_)));
    assert_ne!(player.app.core().app().thrown_plane(), Some(&dart));
    assert!(player.state().log.throws().is_empty(), "the record of the dart does not show for the sheet");
    player.bend_now();
    player.app.click("throw").expect("the settings stayed exact");
    player.land();
    assert_eq!(player.state().log.throws().len(), 1);
}

#[test]
fn resizing_the_window_in_mid_flight_keeps_the_flight_and_the_plane_in_view() {
    let mut player = Player::desktop();
    player.state().speed = 9.0;
    player.throw_exact();
    player.app.advance(0.2);
    let before = player.flying().flight.time();
    for (width, height) in [(900.0, 520.0), (390.0, 844.0), (1280.0, 800.0)] {
        player.app.resize(width, height);
        player.app.advance(FRAME);
        let Phase::Flying(flying) = player.phase() else { break };
        assert!(flying.flight.time() > before, "the flight went on");
        assert!(player.sees(flying.flight.state().position), "{width}x{height}: the plane is in the picture");
    }
    player.until_done(60.0);
    assert!(player.app.is_visible("throw-again"), "and it lands as in any window");
}

#[test]
fn a_phone_with_the_sheet_open_throws_and_shows_its_result() {
    for (mut player, sideways) in [(Player::phone(), false), (Player::phone_sideways(), true)] {
        player.app.core_mut().set_sheet_open(true);
        player.app.advance(0.5);
        let view = player.view();
        assert!(view.width() > 150.0 && view.height() > 150.0, "the hall keeps room beside the sheet: {view:?}");
        assert!(player.app.is_visible("throw-exact"), "the throw panel is in reach");

        let aim = player.in_view(0.5, 0.5);
        player.finger_down(aim);
        player.app.advance(0.4);
        for name in ["charge-gauge", "throw-cancel"] {
            let rect = player.app.control(name).unwrap_or_else(|| panic!("{name} shows")).rect;
            assert!(view.contains_rect(rect), "{name} stands on the hall, not under the sheet: {rect:?}");
        }
        player.finger_up(aim);
        assert!(matches!(player.phase(), Phase::Flying(_)), "sideways {sideways}");
        player.land();
        player.app.advance(0.5);
        let view = player.view();
        for control in ["throw-again", "replay"] {
            let rect = player.app.control(control).unwrap_or_else(|| panic!("{control} is on the card")).rect;
            assert!(view.contains_rect(rect), "sideways {sideways}: {control} at {rect:?} in {view:?}");
            assert!(rect.height() >= 44.0, "a full touch target");
        }
        let distance = Unit::Metres.format(player.landed().flown.report().numbers.distance);
        assert!(player.tells(&distance), "the card shows the distance");
    }
}
