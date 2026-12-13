//! Snapshots of the throw screen. The flights in them are made by hand
//! ([`glide`]) and the plane handles by fixed values ([`pinned`]), so that
//! a change of the flight model or of the plane's trim changes no words
//! and no mark of a reference.
//!
//! Rewrite the references with `PAPERPLANE_UPDATE_SNAPSHOTS=1`.

use paper_flight::{Balance, BalanceVerdict, Glide, Handling, Trim};
use paper_geom::Angle;

use super::{FRAME, Player};
use crate::core::Core;
use crate::golden;
use crate::headless::Headless;
use crate::plane::{Origin, Plane};
use crate::state::App;
use crate::throw_stage::flight::Readiness;
use crate::throw_stage::phase::{Landed, Phase, Replay, SeriesDone, SeriesThrow, SetThrow, ThrowOrigin};
use crate::throw_stage::settings::{Paper, ReleaseAngles, ThrowMode};
use crate::throw_stage::{SERIES_LINE_POINTS, SERIES_THROWS};

const FOLDER: &str = "src/throw_stage/snapshots";

/// Lets the plane of `player` handle by fixed values: it balances, glides
/// at 8 m/s and stalls at 12°. Only the places of its nose and its tail are
/// the plane's own. The scan for the mark "can fold up" is done.
fn pinned(player: Player) -> Player {
    let mut player = pinned_in_scan(player);
    // A reference shows the panel after the scan for the mark "can fold
    // up", not at the moment of it that its frames reached.
    let paper = player.state().paper;
    player.until_marked(paper);
    player
}

/// [`pinned`] while the scan for the mark runs.
fn pinned_in_scan(mut player: Player) -> Player {
    let real = player.handling();
    let Balance { nose, tail, .. } = real.balance;
    let at = |share: f64| tail + (nose - tail) * share;
    let degrees = Angle::from_degrees;
    let glide = Glide { speed: 8.0, descent: degrees(15.0) };
    let trim = Trim { angle_of_attack: degrees(4.0), glide: Some(glide), neutral_point: Some(at(0.5)) };
    let balance = Balance {
        nose,
        tail,
        center_of_mass: at(0.56),
        neutral_point: Some(at(0.48)),
        stall_angle: Some(degrees(12.0)),
        trim: Some(trim),
    };
    let handling = Handling { balance, stall_speed: Some(4.0), ..real };
    assert_eq!(handling.balance.verdict(), BalanceVerdict::Balanced);
    assert!(handling.throw_speeds().is_some(), "the gauge has its band");
    player.session().airframe.handles_as(handling);
    player.app.advance(FRAME);
    player
}

fn desktop() -> Player {
    pinned(Player::desktop())
}

fn phone() -> Player {
    pinned(Player::phone())
}

/// A press on the plane (D117), held for 0.6 s.
fn charged(mut player: Player, by: fn(&mut Player, egui::Pos2)) -> Player {
    let aim = player.plane_at();
    by(&mut player, aim);
    player.app.advance(0.6);
    player
}

fn landed(mut player: Player) -> Player {
    let flown = player.glide(3.0);
    player.show_landed(flown);
    player
}

#[test]
fn aiming_on_a_desktop() {
    let mut player = desktop();
    let aim = player.in_view(0.6, 0.6);
    player.aim_at(aim);
    player.app.advance(0.2);
    golden::check(FOLDER, "aim-desktop", &mut player.app);
}

#[test]
fn charging_on_a_desktop() {
    golden::check(FOLDER, "charge-desktop", &mut charged(desktop(), Player::press).app);
}

#[test]
fn charging_on_a_phone() {
    golden::check(FOLDER, "charge-phone", &mut charged(phone(), Player::finger_down).app);
}

#[test]
fn the_exact_values_on_a_desktop() {
    let mut player = desktop();
    player.app.click("throw-exact").expect("the throw panel has the switch");
    player.app.advance(0.2);
    assert_eq!(player.state().mode, ThrowMode::Exact);
    golden::check(FOLDER, "exact-desktop", &mut player.app);
}

/// The exact values while the scan for the mark "can fold up" runs: its
/// line stands in the place of the line about the error of the release,
/// and the balance shows whole (D80).
#[test]
fn the_exact_values_during_the_scan_on_a_desktop() {
    let mut player = pinned_in_scan(Player::desktop());
    player.app.click("throw-exact").expect("the throw panel has the switch");
    let angles = player.state().mark_angles();
    assert!(player.session().airframe.seeks_mark(angles, Paper::Stiff), "the scan runs");
    golden::check(FOLDER, "scan-desktop", &mut player.app);
}

#[test]
fn landed_on_a_desktop() {
    golden::check(FOLDER, "landed-desktop", &mut landed(desktop()).app);
}

#[test]
fn landed_on_a_phone() {
    golden::check(FOLDER, "landed-phone", &mut landed(phone()).app);
}

#[test]
fn landed_on_a_phone_on_its_side() {
    golden::check(FOLDER, "landed-phone-sideways", &mut landed(pinned(Player::phone_sideways())).app);
}

#[test]
fn the_flight_panel_on_a_phone() {
    let mut player = landed(phone());
    player.app.core_mut().set_sheet_open(true);
    player.app.advance(0.5);
    player.app.tap("tab-flight").expect("the sheet has the flight tab");
    player.app.advance(0.5);
    golden::check(FOLDER, "flight-tab-phone", &mut player.app);
}

#[test]
fn the_replay_on_a_desktop() {
    let mut player = desktop();
    let flown = player.glide(3.0);
    let session = player.session();
    let origin = ThrowOrigin::Player(SetThrow::Exact(flown.thrown));
    let landed = Landed::new(flown, origin, &session.airframe);
    session.phase = Phase::Replay(Replay { landed, time: 1.4, playing: false, slow: true, ended_for: 0.0 });
    session.cut = true;
    player.app.advance(2.5);
    golden::check(FOLDER, "replay-desktop", &mut player.app);
}

/// The switch "Paper bends" on, once the bending is worked out (D73), in
/// the open section "Simulation" (request 186).
fn bending(mut player: Player) -> Player {
    player.state().paper = Paper::Bending;
    player.app.advance(FRAME);
    open_simulation(&mut player);
    player.app.advance(1.0);
    assert_eq!(player.session().airframe.readiness(), Readiness::Ready);
    player
}

/// Opens the section "Simulation" where the throw panel is in sight.
fn open_simulation(player: &mut Player) {
    if player.app.is_visible("throw-simulation") && !player.app.is_visible("throw-bends") {
        player.app.click("throw-simulation").expect("the button is in sight");
    }
}

#[test]
fn paper_that_bends_on_a_desktop() {
    let mut player = bending(desktop());
    let aim = player.in_view(0.6, 0.6);
    player.aim_at(aim);
    player.app.advance(0.2);
    golden::check(FOLDER, "bending-desktop", &mut player.app);
}

#[test]
fn paper_that_bends_on_a_phone() {
    let mut player = bending(phone());
    player.app.core_mut().set_sheet_open(true);
    player.app.advance(0.5);
    open_simulation(&mut player);
    player.app.advance(0.5);
    golden::check(FOLDER, "bending-phone", &mut player.app);
}

/// The dart thrown hard with bending paper, 0.9 s of frames after the
/// release, with the camera beside it: its wings bent, as the flight bends
/// them. Unlike the other
/// pictures this is a real flight of `paper-flight`, since the bending can
/// only come from there.
#[test]
fn a_bent_plane_in_flight_on_a_desktop() {
    let mut player = bending(desktop());
    player.state().mode = ThrowMode::Exact;
    player.state().speed = 20.0;
    player.app.advance(FRAME);
    player.app.click("throw").expect("the exact values have their button");
    player.app.advance(0.9);
    assert!(player.flying().flight.bend().is_some_and(|bent| bent.largest().degrees() > 5.0), "it bends");
    golden::check(FOLDER, "bent-in-flight-desktop", &mut player.app);
}

/// The force arrows on the dart in flight (D115), `seconds` of frames
/// after a throw at `speed` and `elevation` degrees. A real flight of
/// `paper-flight`: the forces come from there.
fn forces_in_flight(mut player: Player, speed: f64, elevation: f64, seconds: f64) -> Player {
    player.app.click("throw-forces").expect("among the tools");
    player.state().speed = speed;
    player.state().angles.elevation = Angle::from_degrees(elevation);
    player.state().mode = ThrowMode::Exact;
    player.app.advance(FRAME);
    player.app.click("throw").expect("the exact values have their button");
    player.app.advance(seconds);
    for label in ["forces-weight", "forces-lift", "forces-drag"] {
        assert!(player.app.is_visible(label), "{label}");
    }
    player
}

#[test]
fn the_force_arrows_in_flight_on_a_desktop() {
    let elevation = ReleaseAngles::default().elevation.degrees();
    let mut player = forces_in_flight(desktop(), 9.0, elevation, 0.5);
    golden::check(FOLDER, "forces-desktop", &mut player.app);
}

#[test]
fn the_force_arrows_in_flight_on_a_phone() {
    let elevation = ReleaseAngles::default().elevation.degrees();
    let mut player = forces_in_flight(phone(), 9.0, elevation, 0.5);
    golden::check(FOLDER, "forces-phone", &mut player.app);
}

/// Review finding H1 of step A3: the dart thrown hard, at 20 m/s and 5°,
/// 0.3 s after the release. The lift runs off the top of the view (on a
/// phone under the tools), and its label stands where it leaves the view.
#[test]
fn the_force_arrows_of_a_hard_throw_on_a_desktop() {
    let mut player = forces_in_flight(desktop(), 20.0, 5.0, 0.3);
    golden::check(FOLDER, "forces-hard-desktop", &mut player.app);
}

#[test]
fn the_force_arrows_of_a_hard_throw_on_a_phone() {
    let mut player = forces_in_flight(phone(), 20.0, 5.0, 0.3);
    golden::check(FOLDER, "forces-hard-phone", &mut player.app);
}

/// The Basic thrown at 25 m/s with stiff paper folds up (D68): it ends,
/// and lies, in the shape it folded up in (D73), not whole.
#[test]
fn a_stiff_plane_that_folded_up_on_a_desktop() {
    let basic = Plane::new(Origin::Preset(paper_fold::Preset::TheBasic));
    let core = Core::new(App::with_plane(basic));
    let mut player = pinned(Player::at(Headless::with_core(core, 1280.0, 800.0)));
    player.state().mode = ThrowMode::Exact;
    player.state().speed = 25.0;
    player.app.advance(FRAME);
    player.app.click("throw").expect("the exact values have their button");
    player.land();
    let ending = player.landed().flown.ending();
    assert!(matches!(ending, Some(paper_flight::Ending::FoldedUp(_))), "{ending:?}");
    // The camera goes to the plane, and the plane comes to rest.
    player.app.advance(2.5);
    golden::check(FOLDER, "folded-up-desktop", &mut player.app);
}

#[test]
fn twenty_throws_on_a_desktop() {
    let mut player = desktop();
    let throws: Vec<SeriesThrow> = (0..SERIES_THROWS)
        .map(|index| {
            let flown = player.glide(2.0 + 0.07 * index as f64);
            SeriesThrow::of(&flown, flown.path(SERIES_LINE_POINTS))
        })
        .collect();
    for throw in &throws {
        player.state().log.add(throw.path.clone());
    }
    let set = SetThrow::Exact(player.state().settings());
    player.session().phase = Phase::SeriesDone(SeriesDone { set, seed: 0, paper: Paper::Stiff, throws });
    player.app.advance(2.5);
    golden::check(FOLDER, "series-desktop", &mut player.app);
}

/// The hint after a landing names what can be seen (review of step A1,
/// finding 2): on a phone on its side the landed plane lies under the tools
/// and the hint, so the hint names "Throw again" instead of the plane.
#[test]
fn the_hint_after_a_landing_asks_for_no_plane_that_is_covered() {
    let player = landed(pinned(Player::phone_sideways()));
    assert!(player.app.shows_text(crate::throw_stage::text::HINT_LANDED_HIDDEN_TOUCH), "it names Throw again");
    let texts: Vec<&str> = player.app.texts().iter().map(|text| text.text.as_str()).collect();
    assert!(!player.app.shows_text(crate::throw_stage::text::HINT_LANDED_TOUCH), "and not the plane: {texts:?}");
    // The floating timeline covers the view too (review of the screens fix
    // rounds, finding 6): a plane under it is out of sight, one above it
    // in sight.
    let strip = player.app.control("throw-timeline").expect("the timeline floats over the view").rect;
    let view = player.app.control("view").map_or(egui::Rect::EVERYTHING, |view| view.rect);
    let plane = |centre: egui::Pos2| egui::Rect::from_center_size(centre, egui::vec2(40.0, 40.0));
    let in_sight = |centre| {
        crate::throw_stage::panels::in_sight(plane(centre), view, 0.0, egui::Rect::NOTHING, &[None, Some(strip)])
    };
    assert!(!in_sight(strip.center()), "a plane under the timeline {strip:?} is covered");
    assert!(in_sight(strip.center_top() - egui::vec2(0.0, 60.0)), "one above it is in sight");
}

/// The throw panel fits a desktop of 800 points height (review of step A1,
/// finding 8): the balance's last line, "Glides at", stands whole above the
/// tools at the panel's foot in both ways to throw.
#[test]
fn the_throw_panel_shows_the_glide_above_its_tools_on_a_desktop() {
    for mode in [crate::throw_stage::settings::ThrowMode::AimAndHold, crate::throw_stage::settings::ThrowMode::Exact] {
        let mut player = pinned(Player::desktop());
        player.state().mode = mode;
        player.settle();
        let tools = player.app.control("throw-series").expect("the tools stand at the panel's foot").rect;
        let glides =
            player.app.texts().iter().find(|shown| shown.text == "Glides at").map(|shown| (shown.pos, shown.size));
        let left: Vec<(String, f32)> = player
            .app
            .texts()
            .iter()
            .filter(|shown| shown.pos.x < 280.0)
            .map(|shown| (shown.text.chars().take(24).collect(), shown.pos.y))
            .collect();
        let (at, size) = glides.unwrap_or_else(|| panic!("{mode:?}: the balance names its glide: {left:?}"));
        // The panel's body ends a space above its foot (`widgets::panel_with_foot`).
        let (bottom, end) = (at.y + 1.4 * size, tools.top() - crate::ui::theme::SPACE_3);
        assert!(bottom <= end, "{mode:?}: \"Glides at\" ends at {bottom}, past the panel's body at {end}: {left:?}");
    }
}
