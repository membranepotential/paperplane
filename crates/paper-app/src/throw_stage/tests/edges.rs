//! Errors and edges of the throw screen: each ends in a sentence or a
//! working screen, never in a panic.

use paper_flight::structure::{Half, Member};

use paper_flight::{
    AeroParams, Ending, Environment, FlightClass, FlightModel, FoldUp, Landing, ModelError, Obstacle, Quantity,
    Simulation, SimulationError, ThrowParams,
};
use paper_geom::{Angle, DVec3, HALL, Hall};

use super::{FRAME, Player, glide_states};
use crate::core::Core;
use crate::headless::{Headless, ScriptError};
use crate::plane::{Origin, Plane};
use crate::state::{App, ScreenMut, Step};
use crate::throw_stage::flight::{CUT_OFF, Flown};
use crate::throw_stage::phase::{Aiming, Phase};
use crate::throw_stage::settings::ThrowMode;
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
    player.state().mode = ThrowMode::Exact;
    player.app.advance(FRAME);
    let controls = |player: &Player| {
        let controls = player.app.core().controls().iter();
        // The hint takes the rows its sentence needs (F38) and takes no
        // press: it is not under the pointer's rule.
        let controls = controls.filter(|(id, _)| id.as_str() != "throw-hint");
        controls.map(|(id, control)| (id.as_str().to_owned(), control.rect)).collect::<Vec<_>>()
    };
    let before = controls(&player);
    player.throw_exact();
    assert!(matches!(refused(&player), Some(SimulationError::OutOfRange { quantity: Quantity::AirDensity, .. })));
    player.app.advance(FRAME);
    let sentence = text::cannot_start(refused(&player).expect("just refused"));
    assert!(player.app.shows_text(&sentence), "the hint line says why: {sentence}");
    assert_eq!(controls(&player), before, "and nothing moves under the pointer on Throw (D92)");
    assert!(player.app.scene().is_some_and(|scene| scene.paper.is_some()), "the plane is still drawn");
    assert_eq!(player.state().throws, 0);

    // A throw that can start clears the sentence.
    player.session().environment = Environment::default();
    player.app.click("throw").expect("the button stays");
    assert!(matches!(player.phase(), Phase::Flying(_)));
    player.land();

    // A hall too low for the hand: aim and hold, the exact values and the
    // series all say so.
    player.session().environment.hall = Hall { wall_height: 0.4, rise: 0.6, ..HALL };
    player.app.click("throw").expect("the button stays");
    assert!(matches!(refused(&player), Some(SimulationError::StartsOutsideHall { obstacle: Obstacle::Roof, .. })));
    player.app.advance(FRAME);
    assert!(player.app.scene().is_some_and(|scene| scene.paper.is_some()), "the plane is drawn level");
    player.settle();
    player.app.click("throw-series").expect("the tool row offers it");
    assert!(refused(&player).is_some(), "a series that cannot start says why too");
    player.app.click("throw-exact").expect("the switch is there");
    player.app.tap_lasting("throw-plane", 0.0).expect("the plane takes presses");
    assert!(refused(&player).is_some() && player.state().log.throws().len() == 1, "nothing more was thrown");
}

#[test]
fn a_flight_into_a_wall_or_the_roof_ends_there_and_says_so() {
    let cases = [
        (Hall { end: 4.0, ..HALL }, 0.0, 0.0, Obstacle::FarWall, FlightClass::HitWall),
        (Hall { half_width: 2.0, ..HALL }, 10.0, 30.0, Obstacle::SideWall, FlightClass::HitWall),
        (Hall { wall_height: 2.0, rise: 0.6, ..HALL }, 60.0, 0.0, Obstacle::Roof, FlightClass::HitCeiling),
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
        // Ahead of the throw line too, the card names the surface (R16).
        let sentence = text::what_happened(&class, Some(obstacle), false);
        assert!(!sentence.contains("ceiling"), "{sentence}");
        assert!(player.app.shows_text(&sentence), "the card names the {obstacle:?}: {sentence}");
        // It drops to the floor from there, and the camera shows it lying.
        player.app.advance(3.0);
        let lies = player.paper().translation;
        assert!(lies.y < 0.3 && player.sees(lies), "the camera shows the plane where it lies: {lies}");
        let fell = lies.with_y(0.0).distance(landing.point.with_y(0.0));
        assert!(fell < 0.8, "below the place it hit, {fell} m from it");
        let eye = player.app.camera().expect("a frame was drawn").eye;
        let inside = eye.x < hall.end && eye.y < hall.ridge_height() && eye.z.abs() < hall.half_width;
        assert!(inside, "from inside the hall: {eye}");
    }
}

/// Every kind of obstacle the hall has. The match below names each, so a
/// new kind does not compile until it is listed here, and then
/// [`the_flight_ends_on_the_hall_that_is_drawn`] asks for a throw that
/// meets it (review R16: a set of Debug names let a new kind pass unmet).
const EVERY_OBSTACLE: [Obstacle; 6] =
    [Obstacle::Floor, Obstacle::BackWall, Obstacle::FarWall, Obstacle::SideWall, Obstacle::Roof, Obstacle::RoofBeam];
const _: fn(Obstacle) = |obstacle| match obstacle {
    Obstacle::Floor
    | Obstacle::BackWall
    | Obstacle::FarWall
    | Obstacle::SideWall
    | Obstacle::Roof
    | Obstacle::RoofBeam => {}
};

/// D93: the flight ends where the picture shows the hall. Without air and
/// gravity the dart flies straight, and in every direction its first
/// contact lies on a triangle the renderer draws: the floor, an end wall, a
/// side wall, the roof, an arch or a purlin. The flight meets the roof's
/// ellipse and the inner face of an arch as curves; the picture draws them
/// with straight pieces, up to 1.2 and 2 cm away.
///
/// Each kind of beam has a throw aimed at a point of its face: under an
/// arch at the ridge, at the column of an arch along the side wall (below
/// the eaves it counts as the side wall), and at a purlin. Such a throw must
/// end at that point, on that obstacle. A flight that passed through the
/// drawn wood would end on the roof or the wall behind it, which is drawn
/// too, so only the place tells (review R16).
#[test]
fn the_flight_ends_on_the_hall_that_is_drawn() {
    let drawn = paper_render::hall_triangles();
    let model = FlightModel::new(&paper_fold::fixtures::dart()).expect("the dart flies");
    let floating = Environment { gravity: 0.0, air_density: 0.0, ..Environment::default() };
    let release = DVec3::new(0.0, 1.8, 0.0);
    // Aimed at a point, or along a heading and an elevation, in degrees.
    let toward = |target: DVec3| {
        let way = target - release;
        (way.z.atan2(way.x).to_degrees(), way.y.atan2(way.with_y(0.0).length()).to_degrees())
    };
    let purlin = {
        let angle = HALL.purlin_angles[2];
        let face = HALL.roof_point(angle) + HALL.roof_inward(angle) * HALL.purlin.depth;
        DVec3::new(0.0, face.y, face.x)
    };
    let arch = DVec3::new(3.0, HALL.ridge_height() - HALL.arch.depth, 0.0);
    let column = DVec3::new(3.0, 2.0, HALL.half_width - HALL.arch.depth);
    // The direction, what the flight ends on, and for a beam the point of
    // its face it was aimed at.
    let throws = [
        ((180.0, 0.0), Obstacle::BackWall, None),
        ((0.0, 3.0), Obstacle::FarWall, None),
        ((20.0, -30.0), Obstacle::Floor, None),
        ((90.0, 5.0), Obstacle::SideWall, None),
        ((-90.0, 30.0), Obstacle::Roof, None),
        ((0.0, 85.0), Obstacle::Roof, None),
        ((-60.0, 30.0), Obstacle::Roof, None),
        ((150.0, 20.0), Obstacle::BackWall, None),
        ((-100.0, 50.0), Obstacle::Roof, None),
        ((35.0, 45.0), Obstacle::Roof, None),
        (toward(purlin), Obstacle::RoofBeam, Some(purlin)),
        (toward(arch), Obstacle::RoofBeam, Some(arch)),
        (toward(column), Obstacle::SideWall, Some(column)),
    ];
    for ((heading, elevation), obstacle, aimed_at) in throws {
        let throw = ThrowParams {
            speed: 60.0,
            heading: Angle::from_degrees(heading),
            elevation: Angle::from_degrees(elevation),
            pitch_offset: Angle::ZERO,
            release_height: release.y,
            ..ThrowParams::default()
        };
        let mut flight = Simulation::new(model.clone(), throw, floating, AeroParams::default()).expect("inside");
        let landing = (0..10_000).find_map(|_| flight.step()).expect("a straight flight reaches the hall");
        let off =
            drawn.iter().map(|triangle| distance_to_triangle(landing.point, triangle)).fold(f64::INFINITY, f64::min);
        assert!(off < 0.02, "heading {heading:.1}°, {elevation:.1}° up: {landing:?} lies {off} m from the drawn hall");
        assert_eq!(landing.obstacle, obstacle, "heading {heading:.1}°, {elevation:.1}° up: {landing:?}");
        if let Some(face) = aimed_at {
            // The dart's corners reach a few centimetres ahead of its centre.
            let apart = landing.point.distance(face);
            assert!(apart < 0.25, "aimed at the beam at {face}, it ended {apart} m from it: {landing:?}");
        }
    }
    for kind in EVERY_OBSTACLE {
        assert!(throws.iter().any(|(_, obstacle, _)| *obstacle == kind), "a throw meets the {kind:?}");
    }
}

/// The distance from `p` to the triangle `[a, b, c]` (Ericson, *Real-Time
/// Collision Detection*, 5.1.5).
fn distance_to_triangle(p: DVec3, [a, b, c]: &[DVec3; 3]) -> f64 {
    let (ab, ac, ap) = (*b - *a, *c - *a, p - *a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return p.distance(*a);
    }
    let bp = p - *b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return p.distance(*b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return p.distance(*a + ab * (d1 / (d1 - d3)));
    }
    let cp = p - *c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return p.distance(*c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return p.distance(*a + ac * (d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return p.distance(*b + (*c - *b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let scale = 1.0 / (va + vb + vc);
    p.distance(*a + ab * (vb * scale) + ac * (vc * scale))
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
    let sentence = text::what_happened(&class, Some(Obstacle::Floor), true);
    assert!(sentence.contains("came down behind the throw line"), "{sentence}");
    assert!(player.app.shows_text(&sentence), "{sentence}");
    assert!(player.app.is_visible("throw-again"));
}

/// A plane that turns back and hits the wall behind the thrower did not
/// come down there: the card says that it hit the wall.
#[test]
fn a_hit_on_the_wall_behind_the_throw_line_says_so() {
    let mut player = Player::desktop();
    let point = paper_geom::DVec3::new(HALL.start, 1.4, 0.3);
    let landing = Landing { time: 1.5, point, distance: point.x, obstacle: Obstacle::BackWall };
    let back = Flown::from_states(glide_states(1.5), Some(Ending::Landed(landing)), &player.handling());
    let class = back.report().class;
    assert_eq!(class, FlightClass::HitWall, "the report names the wall");
    player.show_landed(back);
    let sentence = text::what_happened(&class, Some(Obstacle::BackWall), true);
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
    player.settle();
    player.app.click("replay-close").expect("the replay can be closed");
    player.settle();
    player.app.click("throw-again").expect("and thrown again");
}

#[test]
fn leaving_the_step_in_mid_flight_and_coming_back_finds_the_plane_in_the_hand() {
    let mut player = Player::desktop();
    player.throw_exact();
    player.land();
    player.app.click("throw-repeat").expect("the tool row offers it");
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
    player.app.click("throw-repeat").expect("the tool row offers it");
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
