//! The screen says what the flight report says: class, tip, events and
//! numbers, the speeds the plane takes, and its balance.

use egui::Pos2;
use paper_flight::structure::{Half, Member};
use paper_flight::{
    Ending, FlightClass, FlightEvent, FlightReport, FoldUp, Landing, Obstacle, Sideways, SpeedRange, Tip,
};
use paper_geom::Angle;

use super::{FRAME, Player, glide_states};
use crate::core::Core;
use crate::headless::Headless;
use crate::plane::{Origin, Plane};
use crate::state::App;
use crate::throw_stage::flight::Flown;
use crate::throw_stage::phase::{Aiming, Hand, Phase};
use crate::throw_stage::settings::{Charge, FASTEST, Paper, ReleaseAngles, SHORT_PRESS, Strength, ThrowMode, range};
use crate::throw_stage::text;
use crate::ui::widgets::Unit;

/// Suzanne in the Throw step: a preset with a band of speeds it glides at.
/// The classic dart has none: the flight model calls it nose-heavy.
fn with_a_band(phone: bool) -> Player {
    let core = Core::new(App::with_plane(Plane::new(Origin::Preset(paper_fold::Preset::Suzanne))));
    Player::at(match phone {
        false => Headless::with_core(core, 1280.0, 800.0),
        true => Headless::with_core(core, 390.0, 844.0).scale(2.0).touch(true),
    })
}

/// `preset` in the Throw step of a desktop window, its stiffness worked
/// out.
fn desktop_with(preset: paper_fold::Preset) -> Player {
    let core = Core::new(App::with_plane(Plane::new(Origin::Preset(preset))));
    let mut player = Player::at(Headless::with_core(core, 1280.0, 800.0));
    player.app.advance(FRAME);
    player
}

/// The replay on screen.
fn replay(player: &Player) -> &crate::throw_stage::phase::Replay {
    match player.phase() {
        Phase::Replay(replay) => replay,
        other => panic!("a replay shows, not {other:?}"),
    }
}

/// A flight made by hand with `change` made to its report.
fn reported(player: &mut Player, change: impl FnOnce(&mut FlightReport)) -> Flown {
    let flown = player.glide(3.0);
    let mut report = flown.report().clone();
    change(&mut report);
    flown.reported(report)
}

/// Every class with a tip that could come with it.
fn reports() -> Vec<(FlightClass, Option<Tip>)> {
    let member = Member::Half(Half::Right);
    vec![
        (FlightClass::Glide, None),
        (FlightClass::Dive, Some(Tip::ThrowFaster { above: 4.6 })),
        (FlightClass::StallAndRecovery, Some(Tip::ThrowSlower { below: Some(10.2) })),
        (FlightClass::StallAndDrop, Some(Tip::MoveWeightForward)),
        (FlightClass::RepeatedStalls { stalls: 3 }, Some(Tip::ThrowFlatter)),
        (FlightClass::Loop { loops: 2 }, Some(Tip::ThrowSlower { below: Some(13.1) })),
        (FlightClass::Tumble { turns: 4 }, Some(Tip::MoveWeightForward)),
        (FlightClass::RolledOver { direction: Sideways::Left }, Some(Tip::ThrowStraighter)),
        (
            FlightClass::TurnedAway { direction: Sideways::Right, turn: Angle::from_degrees(120.0) },
            Some(Tip::AddFinAtTail),
        ),
        (
            FlightClass::TurnedAway { direction: Sideways::Left, turn: Angle::from_degrees(500.0) },
            Some(Tip::EvenOutTheSides),
        ),
        (FlightClass::HitWall, Some(Tip::ThrowSlower { below: None })),
        (FlightClass::HitCeiling, Some(Tip::ThrowFlatter)),
        (FlightClass::FoldedUp { member }, Some(Tip::BendTrailingEdgeUp)),
    ]
}

/// The card has one sentence for what happened and one for what to try,
/// and both are the report's: no class is decided on the screen. A card of
/// a fold-up shows no tip: the report's names a speed of the stiff
/// handling (D77).
#[test]
fn the_card_words_the_class_and_the_tip_of_the_report() {
    for (mut player, small) in [(Player::desktop(), false), (Player::phone_sideways(), true)] {
        for (class, tip) in reports() {
            let flown = reported(&mut player, |report| {
                report.class = class;
                report.tip = tip;
            });
            player.show_landed(flown);
            let sentence = text::sentence(&class);
            assert!(player.app.shows_text(&sentence), "small {small}: the card says \"{sentence}\"");
            let others =
                reports().into_iter().map(|(other, _)| text::sentence(&other)).filter(|told| *told != sentence);
            for other in others {
                assert!(!player.tells(&other), "small {small}: and not \"{other}\" for {class:?}");
            }
            match tip.filter(|_| !matches!(class, FlightClass::FoldedUp { .. })) {
                Some(tip) => assert!(player.app.shows_text(&text::tip(&tip)), "small {small}: {}", text::tip(&tip)),
                None => {
                    let any =
                        reports().into_iter().filter_map(|(_, tip)| tip).any(|tip| player.tells(&text::tip(&tip)));
                    assert!(!any, "a flight without a tip shows none");
                }
            }
        }
    }
}

/// What a real flight shows is the report on that flight.
#[test]
fn a_flown_throw_shows_the_report_of_its_own_flight() {
    for strength in Strength::ALL {
        let mut player = Player::desktop();
        player.state().speed = strength.speed();
        player.throw_exact();
        player.land();
        let landed = player.landed();
        let report = landed.flown.report().clone();
        let trajectory = landed.flown.trajectory().clone();
        let again = FlightReport::new(&trajectory, &player.handling(), &paper_flight::AeroParams::default())
            .expect("the flight has its release");
        assert_eq!(again, report, "{strength:?}: the report is the flight model's on this flight");
        assert!(player.tells(&text::sentence(&report.class)), "{strength:?}: {:?} is on the card", report.class);
        if let Some(tip) = &report.tip {
            assert!(player.app.shows_text(&text::tip(tip)), "{strength:?}: so is the tip {tip:?}");
        }
        for (index, event) in report.events.iter().enumerate() {
            let row = format!("flight-event-{}", index + 1);
            assert!(player.app.is_visible(&row), "{strength:?}: {event:?} is listed");
            assert!(player.tells(&text::event_at(event)), "{strength:?}: {}", text::event_at(event));
        }
        assert!(!player.app.is_visible(&format!("flight-event-{}", report.events.len() + 1)));
    }
}

/// The card says what was thrown and what was measured, and every number
/// on it is one of the report's.
#[test]
fn the_card_states_the_throw_and_the_numbers_of_the_report() {
    let mut player = Player::desktop();
    // Aimed aside with the arrow (D118), then charged on the plane.
    player.aim_at(player.in_view(0.8, 0.6));
    let aim = player.plane_at();
    player.press(aim);
    player.app.advance(0.7);
    player.release(aim);
    let thrown = player.flying().flight.thrown();
    player.land();
    let landed = player.landed();
    let numbers = landed.flown.report().numbers;
    assert_eq!(landed.flown.thrown, thrown);
    assert!(player.tells(&text::thrown(&thrown)), "the card says what the arm threw: {}", text::thrown(&thrown));
    assert!(player.app.shows_text(&Unit::Seconds.format(numbers.time_aloft)), "the time aloft");
    let distance = Unit::Metres.format(numbers.distance);
    let shown = player.app.texts().iter().filter(|shown| shown.text == distance).count();
    assert_eq!(shown, 2, "the card and the flight panel show the same distance, {distance}");
    // A throw aside flies further than it comes down the hall.
    assert!(numbers.flown > numbers.distance + 0.1, "{numbers:?}");
    let measured = text::measured(&numbers).expect("the two differ");
    assert!(player.tells(&measured), "the card says how the distance is measured: {measured}");
}

/// The live value, the replay and the card measure a flight the same way.
/// The flight here ends 1.2 m behind the line by its landing, while its
/// last kept state is ahead of it.
#[test]
fn the_panel_the_replay_and_the_card_show_one_distance() {
    let mut player = Player::desktop();
    let point = paper_geom::DVec3::new(-1.2, 0.0, 0.3);
    let landing = Landing { time: 1.5, point, distance: point.x, obstacle: Obstacle::Floor };
    let flown = Flown::from_states(glide_states(1.5), Some(Ending::Landed(landing)), &player.handling());
    assert!(flown.last().position.x > 0.0, "the centre of mass is elsewhere than the contact");
    player.show_landed(flown);
    let distance = Unit::Metres.format(-1.2);
    let count = |player: &Player| player.app.texts().iter().filter(|shown| shown.text == distance).count();
    assert_eq!(count(&player), 2, "on the card and in the flight panel");
    player.app.click("replay").expect("the card offers it");
    player.settle();
    let end = player.app.control("replay-time").expect("the bar has its slider").rect.right_center();
    player.app.drag(end - egui::vec2(60.0, 0.0), end + egui::vec2(40.0, 0.0));
    assert!(replay(&player).at_the_end());
    assert_eq!(count(&player), 1, "the replay ends at the distance of the card");
}

#[test]
fn the_charge_gauge_marks_the_speeds_the_plane_takes() {
    let mut player = with_a_band(false);
    let SpeedRange { slowest, fastest, loops_above } =
        player.handling().throw_speeds().expect("Suzanne has speeds it glides at");
    assert!(
        Strength::Toss.speed() < slowest && fastest < loops_above,
        "the test needs a plane with a band on the gauge"
    );
    let gauge_of_the_plane = player.session().gauge();
    // A hold charges from the arrow's strength (D117): from the gentlest
    // toss, it passes the whole gauge.
    let gentlest = player.session().gauge().gentlest();
    player.state().speed = gentlest;
    let aim = player.plane_at();
    player.press(aim);
    player.app.advance(SHORT_PRESS);
    let (mut below, mut within, mut looping) = (0, 0, 0);
    for _ in 0..80 {
        player.app.advance(0.0);
        let Phase::Aiming(Aiming { hand: Hand::Charging(charging), .. }) = player.phase() else { panic!("charging") };
        let speed = gauge_of_the_plane.speed(charging.charge(Charge::EMPTY));
        let gauge = player.app.control("charge-gauge").expect("the gauge shows").rect;
        let band = player.app.control("charge-range").expect("the band of the plane's speeds shows").rect;
        let loops = player.app.control("charge-loops").expect("the mark of the loop shows").rect;
        let fill = player.app.control("charge-fill").expect("the fill shows").rect;
        assert!(gauge.contains_rect(band) && gauge.contains_rect(loops), "both are on the card");
        assert!(loops.center().y < band.top(), "faster is higher");
        // The top of the fill is the speed of the throw: it is in the band
        // exactly while the plane takes that speed.
        let level = fill.top() + 0.5;
        let in_band = (band.top() - 0.5..=band.bottom() + 0.5).contains(&level);
        if speed < slowest - 0.1 {
            below += 1;
            assert!(level > band.bottom(), "{speed} m/s is below the band");
        } else if (slowest + 0.1..fastest - 0.1).contains(&speed) {
            within += 1;
            assert!(in_band, "{speed} m/s is in the band: {level} in {band:?}");
        } else if speed > loops_above + 0.1 {
            looping += 1;
            assert!(level < loops.center().y, "{speed} m/s is above the mark of the loop");
        } else if speed > fastest + 0.1 && speed < loops_above - 0.1 {
            assert!(!in_band && level > loops.center().y, "{speed} m/s is between the band and the mark");
        }
    }
    assert!(below > 0 && within > 0 && looping > 0, "the charge passed all three: {below}, {within}, {looping}");
    assert!(player.app.shows_text(text::GLIDES) && player.app.shows_text(text::LOOPS), "both have their name");
    for strength in Strength::ALL {
        assert!(player.app.shows_text(text::strength(strength)), "the three marks stay");
    }
}

/// On the speed slider the same speeds show where the slider's handle
/// stands for them: a click on the slider at the band's end sets that speed.
#[test]
fn the_speed_slider_marks_the_speeds_the_plane_takes_and_one_line_explains_them() {
    for mut player in [with_a_band(false), with_a_band(true)] {
        if !player.app.is_visible("throw-exact") {
            player.app.core_mut().set_sheet_open(true);
            player.app.advance(0.5);
        }
        player.state().mode = ThrowMode::Exact;
        player.app.advance(FRAME);
        let handling = player.handling();
        let speeds = handling.throw_speeds().expect("Suzanne has speeds it glides at");
        let slider = player.app.control("throw-speed").expect("the speed has its slider").rect;
        let band = player.app.control("throw-speed-band").expect("the band shows on it").rect;
        let loops = player.app.control("throw-speed-mark-1").expect("the mark of the loop shows").rect;
        assert!(slider.contains_rect(band) && slider.contains_rect(loops), "on the slider: {band:?}, {loops:?}");
        assert!(player.app.shows_text(text::LOOPS), "the mark has its name");
        for (x, speed) in
            [(band.left(), speeds.slowest), (band.right(), speeds.fastest), (loops.center().x, speeds.loops_above)]
        {
            player.app.mouse_move(Pos2::new(x, slider.center().y));
            player.press(Pos2::new(x, slider.center().y));
            player.release(Pos2::new(x, slider.center().y));
            let set = player.state().speed;
            let step = (range::SPEED.end() - range::SPEED.start()) / f64::from(slider.width());
            assert!((set - speed).abs() < 2.0 * step + 0.05, "a click at the mark of {speed} m/s sets {set} m/s");
        }
        let line = text::speeds(&handling, Paper::Stiff);
        assert!(line.contains(&format!("{:.1}", speeds.slowest)) && line.contains(&format!("{:.1}", speeds.fastest)));
        assert!(player.app.shows_text(&line), "one line says what the marks mean: {line}");
    }
}

/// A plane that goes over the top only above the slider's top: the slider leaves
/// that mark off, and the line under it names no speed the slider cannot
/// set, but the top speed, up to which the plane does not loop.
#[test]
fn the_line_under_the_slider_names_no_speed_above_its_top() {
    let mut player = with_a_band(false);
    // Suzanne trimmed to glide fast.
    let suzanne = player.handling();
    let glide = paper_flight::Glide { speed: 10.0, descent: Angle::from_degrees(15.0) };
    let trim = suzanne.balance.trim.map(|trim| paper_flight::Trim { glide: Some(glide), ..trim });
    let fast = paper_flight::Handling { balance: paper_flight::Balance { trim, ..suzanne.balance }, ..suzanne };
    player.session().airframe.handles_as(fast);
    player.state().mode = ThrowMode::Exact;
    player.app.advance(FRAME);
    let speeds = fast.throw_speeds().expect("a plane that glides has a band");
    assert!(speeds.loops_above > FASTEST, "the test needs a plane that rears up only above the top: {speeds:?}");
    assert!(!player.app.is_visible("throw-speed-mark-1"), "the slider has no mark of the loop");
    let line = player
        .app
        .texts()
        .iter()
        .map(|shown| shown.text.clone())
        .find(|text| text.starts_with("Yellow:"))
        .expect("the line under the slider shows");
    let named = |speed: f64| line.contains(&Unit::MetresPerSecond.format(speed));
    assert!(!named(speeds.loops_above), "no speed above the top: {line}");
    assert!(
        named(FASTEST) && line.ends_with("does not loop.") && !line.contains("rear up"),
        "the top speed instead: {line}"
    );
}

/// A plane that glides at no speed has no band and no mark. The panel says
/// so in words, and the balance drawing says why.
#[test]
fn a_plane_without_speeds_says_so_in_words() {
    let mut player = Player::desktop();
    let dart = player.handling();
    let tail_heavy = paper_flight::Handling { balance: paper_flight::Balance { trim: None, ..dart.balance }, ..dart };
    assert_eq!(tail_heavy.throw_speeds(), None);
    player.session().airframe.handles_as(tail_heavy);
    player.app.advance(FRAME);
    let line = text::speeds(&tail_heavy, Paper::Stiff);
    assert!(player.app.shows_text(&line), "aim and hold: {line}");
    assert!(player.app.shows_text(text::verdict(paper_flight::BalanceVerdict::TailHeavy)));
    assert!(player.app.is_visible("balance-mass") && !player.app.is_visible("balance-glide-lift"));
    let aim = player.plane_at();
    player.press(aim);
    player.app.advance(0.4);
    assert!(player.app.is_visible("charge-gauge"), "the gauge is there");
    assert!(!player.app.is_visible("charge-range") && !player.app.is_visible("charge-loops"), "without the marks");
    assert!(!player.app.shows_text(text::GLIDES) && !player.app.shows_text(text::LOOPS));
    player.key_down(egui::Key::Escape);
    player.key_up(egui::Key::Escape);
    player.release(aim);
    player.state().mode = ThrowMode::Exact;
    player.app.advance(FRAME);
    assert!(player.app.is_visible("throw-speed") && !player.app.is_visible("throw-speed-band"));
    assert!(!player.app.shows_text(text::LOOPS), "no mark of a loop on the slider");
    assert!(player.app.shows_text(&line), "the exact values: {line}");
}

/// A hard throw folds The Basic up, with stiff paper, by the rule of the
/// bending model (D68). The gauge and the speed slider mark the slowest
/// speed at which a throw can do that once the screen's scan has found it,
/// and aim and hold says which throw the mark is for. The card says when
/// and how fast it folded up, and cites the mark, which stands below the
/// speed thrown (D77).
#[test]
fn a_throw_that_folds_the_plane_up_says_when_and_cites_the_mark() {
    let mut player = desktop_with(paper_fold::Preset::TheBasic);
    let angles = ReleaseAngles::default();
    assert_eq!(player.session().can_fold_from(angles, Paper::Stiff), None, "not before the scan");
    player.until_bent();
    player.until_marked(Paper::Stiff);
    let folds = player.session().can_fold_from(angles, Paper::Stiff).expect("the scan found the speed");
    assert!(folds < Strength::Hard.speed(), "{folds} m/s");
    assert!(player.tells(&text::fold_mark_for(angles.elevation)), "aim and hold says which throw the mark is for");

    // On the gauge, below the top.
    let aim = player.plane_at();
    player.press(aim);
    player.app.advance(SHORT_PRESS + 0.2);
    let mark = player.app.control("charge-folds").expect("the gauge marks where a throw can fold it").rect;
    let gauge = player.app.control("charge-gauge").expect("the gauge shows").rect;
    assert!(gauge.contains_rect(mark), "{mark:?} {gauge:?}");
    assert!(player.app.shows_text(text::MAY_FOLD), "the mark has its name");
    player.app.advance(1.2);
    let fill = player.app.control("charge-fill").expect("the fill shows").rect;
    assert!(fill.top() < mark.center().y, "a full charge is beyond the mark");
    player.release(aim);

    assert_eq!(player.flying().flight.thrown().speed, Strength::Hard.speed());
    player.land();
    let landed = player.landed().flown.clone();
    let class = landed.report().class;
    assert!(matches!(class, FlightClass::FoldedUp { member: Member::Part(_) }), "by the mesh's rule: {class:?}");
    let sentence = crate::throw_stage::panels::told(&landed);
    assert!(sentence.starts_with("Folded up") && !sentence.contains("too hard"), "what happened: {sentence}");
    assert!(player.app.shows_text(&sentence), "the card says it: {sentence}");
    assert!(player.tells(&text::can_fold_from(folds)), "with the mark, below the speed thrown");
    assert!(!player.tells("Throw it slower"), "and no tip of the stiff handling");
    assert!(player.app.is_visible("throw-again"));

    // The speed slider of the exact values marks it too, once scanned for
    // at the angles of the fields.
    player.state().mode = ThrowMode::Exact;
    player.until_marked(Paper::Stiff);
    assert!(player.app.shows_text(text::MAY_FOLD), "the slider names the mark");

    // While the scan of a plane runs, it states no mark: the dart's
    // scan takes long, as it holds at every speed.
    let mut dart = Player::desktop();
    dart.app.advance(3.0);
    assert_eq!(dart.session().can_fold_from(angles, Paper::Stiff), None);
    let aim = dart.plane_at();
    dart.press(aim);
    dart.app.advance(1.3);
    assert!(dart.app.is_visible("charge-gauge") && !dart.app.is_visible("charge-folds"));
    assert!(!dart.tells(&text::fold_mark_for(angles.elevation)), "and no line about it");
}

/// A plane that folds up as it leaves the hand never flew: its card states
/// no distance and no time, which would read "1.0 m in 0.0 s".
#[test]
fn a_plane_that_folds_up_in_the_hand_states_no_flight() {
    let mut player = desktop_with(paper_fold::Preset::TheBasic);
    let handling = player.handling();
    let states = glide_states(paper_flight::FOLD_TIME);
    let at = states.last().expect("a release").position;
    let fold = FoldUp { time: paper_flight::FOLD_TIME, position: at, member: Member::Part(2), load_factor: 30.0 };
    let landed = Flown::from_states(states, Some(Ending::FoldedUp(fold)), &handling);
    assert!(landed.ended_in_the_hand());
    let (distance, time) = (landed.report().numbers.distance, landed.duration());
    let sentence = crate::throw_stage::panels::told(&landed);
    assert_eq!(sentence, text::folded_up(true, paper_flight::FOLD_TIME, 0.0));
    player.show_landed(landed);
    let card = player.app.control("throw-result").expect("the card shows").rect;
    let on_card: Vec<&str> =
        player.app.texts().iter().filter(|shown| card.contains(shown.pos)).map(|shown| shown.text.as_str()).collect();
    assert!(on_card.contains(&sentence.as_str()), "the card's texts: {on_card:?}");
    assert!(!on_card.contains(&Unit::Seconds.format(time).as_str()), "no time of a flight that never was: {on_card:?}");
    assert!(!on_card.contains(&Unit::Metres.format(distance).as_str()), "and no distance: {on_card:?}");
    assert!(!on_card.contains(&text::DISTANCE) && !on_card.contains(&text::TIME), "{on_card:?}");
}

#[test]
fn the_throw_panel_draws_the_balance_of_the_plane() {
    // It shows without scrolling in both ways to throw: with the exact
    // values it stands after the speed and the angle. While the scan for
    // the mark runs, its line pushes the last row out of sight (D77).
    for mode in [ThrowMode::AimAndHold, ThrowMode::Exact] {
        let mut player = Player::desktop();
        player.state().mode = mode;
        player.app.advance(FRAME);
        player.until_marked(Paper::Stiff);
        let balance = player.handling().balance;
        let drawing = player.app.control("balance").expect("the drawing is in the throw panel").rect;
        // A control's rectangle is the part of it that shows.
        assert!(drawing.height() > 90.0 && drawing.width() > 200.0, "{mode:?}: it shows whole: {drawing:?}");
        let mass = player.app.control("balance-mass").expect("the centre of mass is marked").rect.center();
        assert!(drawing.contains(mass));
        // The nose is on the right, as the plane flies in the flight record.
        let across = |x: f64| (x - balance.tail) / balance.length();
        let neutral = balance.neutral_point.expect("the dart has lift");
        let lift = player.app.control("balance-lift").expect("the neutral point is marked").rect.center();
        assert_eq!(lift.x > mass.x, across(neutral) > across(balance.center_of_mass), "on the side the values say");
        let apart = f64::from(lift.x - mass.x) / f64::from(drawing.width());
        let wanted = across(neutral) - across(balance.center_of_mass);
        assert!(
            apart.signum() == wanted.signum() && apart.abs() <= wanted.abs() + 0.01,
            "to scale: {apart} for {wanted}"
        );
        assert!(player.app.shows_text(text::verdict(balance.verdict())), "the verdict is in words");
        assert!(player.app.shows_text(text::CENTRE_OF_MASS) && player.app.shows_text(text::LIFT_AT_SMALL_ANGLES));
        let trim = balance.trim.expect("the dart balances");
        assert!(player.app.shows_text(text::TRIM_ANGLE), "the trim angle is a readout");
        assert!(player.app.shows_text(&Unit::Degrees.format(trim.angle_of_attack.degrees())));
        let glide = trim.glide.expect("the dart glides");
        assert!(player.app.shows_text(&text::glide(glide.speed, glide.descent)), "and the glide");
        // The lift in the glide lies behind the centre of mass of a plane
        // that balances (the limits of validity of `Balance`).
        let in_glide = player.app.control("balance-glide-lift").expect("the lift in the glide is marked").rect.center();
        assert!(in_glide.x < mass.x, "behind the centre of mass: {in_glide:?}, {mass:?}");
    }
}

/// What happened in the flight stands on the flight record, in a list, and
/// on the replay's time slider; a press on either shows that moment.
#[test]
fn the_events_of_a_flight_mark_the_record_and_the_time_slider() {
    let events = vec![
        FlightEvent::Stalled { time: 0.9 },
        FlightEvent::Recovered { time: 1.5 },
        FlightEvent::Touched { time: 3.0, obstacle: Obstacle::Floor },
    ];
    for (mut player, phone) in [(Player::desktop(), false), (Player::phone(), true)] {
        let flown = reported(&mut player, |report| report.events = events.clone());
        player.show_landed(flown);
        if phone {
            // The flight panel is in the sheet; the replay has the marks.
            player.app.click("replay").expect("the card offers it");
        } else {
            let record = player.app.control("flight-record").expect("the record is drawn").rect;
            let marks: Vec<Pos2> = (1..=events.len())
                .map(|number| {
                    let mark = player.app.control(&format!("record-event-{number}")).expect("every event has its mark");
                    mark.rect.center()
                })
                .collect();
            assert!(marks.iter().all(|mark| record.contains(*mark)), "the marks are on the record: {marks:?}");
            assert!(marks.windows(2).all(|pair| pair[0].x < pair[1].x), "in the order of the flight: {marks:?}");
            for event in &events {
                assert!(player.tells(&text::event_at(event)), "the list names it: {}", text::event_at(event));
            }
            // A press on an event shows its moment in the replay.
            player.app.click("flight-event-2").expect("the list is in the flight panel");
            assert!((replay(&player).time - 1.5).abs() < 1e-9 && !replay(&player).playing, "paused at the event");
            assert!(player.app.shows_text(&text::event_at(&events[1])), "the hint line says what it shows");
        }

        // The marks on the time slider stand where the slider has their
        // moments: a click on the slider under a mark shows that moment.
        player.settle();
        let slider = player.app.control("replay-time").expect("the bar has its slider").rect;
        for (index, event) in events.iter().enumerate() {
            let mark = player.app.control(&format!("replay-event-{}", index + 1)).expect("every event has its mark");
            assert!(slider.x_range().contains(mark.rect.center().x), "on the slider");
            let at = Pos2::new(mark.rect.center().x, slider.center().y);
            player.press(at);
            player.release(at);
            let shown = replay(&player).time;
            assert!(
                (shown - event.time()).abs() < 0.03,
                "phone {phone}: a click at the mark of {event:?} shows {shown} s"
            );
        }
    }
}
