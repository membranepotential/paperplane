//! Snapshots of the throw screen. The flights in them are made by hand
//! ([`glide`]), so that a change of the flight model changes no reference.
//!
//! Rewrite the references with `PAPERPLANE_UPDATE_SNAPSHOTS=1`.

use super::{Player, glide};
use crate::golden;
use crate::throw_stage::classify::FlightClass;
use crate::throw_stage::settings::ThrowMode;
use crate::throw_stage::{
    Landed, Phase, Replay, SERIES_LINE_POINTS, SERIES_THROWS, SeriesDone, SeriesThrow, ThrowOrigin,
};

const FOLDER: &str = "src/throw_stage/snapshots";

/// A press in the middle of the view, held for 0.6 s.
fn charged(mut player: Player, by: fn(&mut Player, egui::Pos2)) -> Player {
    let aim = player.in_view(0.55, 0.5);
    by(&mut player, aim);
    player.app.advance(0.6);
    player
}

fn landed(mut player: Player) -> Player {
    player.show_landed(glide(3.0), FlightClass::CleanGlide);
    player
}

#[test]
fn aiming_on_a_desktop() {
    let mut player = Player::desktop();
    let aim = player.in_view(0.6, 0.6);
    player.app.mouse_move(aim);
    player.app.advance(0.2);
    golden::check(FOLDER, "aim-desktop", &mut player.app);
}

#[test]
fn charging_on_a_desktop() {
    golden::check(FOLDER, "charge-desktop", &mut charged(Player::desktop(), Player::press).app);
}

#[test]
fn charging_on_a_phone() {
    golden::check(FOLDER, "charge-phone", &mut charged(Player::phone(), Player::finger_down).app);
}

#[test]
fn the_exact_values_on_a_desktop() {
    let mut player = Player::desktop();
    player.app.click("throw-exact").expect("the throw panel has the switch");
    player.app.advance(0.2);
    assert_eq!(player.state().mode, ThrowMode::Exact);
    golden::check(FOLDER, "exact-desktop", &mut player.app);
}

#[test]
fn landed_on_a_desktop() {
    golden::check(FOLDER, "landed-desktop", &mut landed(Player::desktop()).app);
}

#[test]
fn landed_on_a_phone() {
    golden::check(FOLDER, "landed-phone", &mut landed(Player::phone()).app);
}

#[test]
fn landed_on_a_phone_on_its_side() {
    golden::check(FOLDER, "landed-phone-sideways", &mut landed(Player::phone_sideways()).app);
}

#[test]
fn the_flight_panel_on_a_phone() {
    let mut player = landed(Player::phone());
    player.app.core_mut().set_sheet_open(true);
    player.app.advance(0.5);
    player.app.tap("tab-flight").expect("the sheet has the flight tab");
    player.app.advance(0.5);
    golden::check(FOLDER, "flight-tab-phone", &mut player.app);
}

#[test]
fn the_replay_on_a_desktop() {
    let mut player = Player::desktop();
    let landed =
        Landed { flown: glide(3.0), class: FlightClass::CleanGlide, origin: ThrowOrigin::Exact, shown_for: 1.0 };
    let session = player.session();
    session.phase = Phase::Replay(Replay { landed, time: 1.4, playing: false, slow: true });
    session.cut = true;
    player.app.advance(2.5);
    golden::check(FOLDER, "replay-desktop", &mut player.app);
}

#[test]
fn twenty_throws_on_a_desktop() {
    let mut player = Player::desktop();
    let throws: Vec<SeriesThrow> = (0..SERIES_THROWS)
        .map(|index| {
            let flown = glide(2.0 + 0.07 * index as f64);
            let class = if index % 4 == 0 { FlightClass::NoseDive } else { FlightClass::CleanGlide };
            SeriesThrow { path: flown.path(SERIES_LINE_POINTS), end: flown.end, class }
        })
        .collect();
    for throw in &throws {
        player.state().log.add(throw.path.clone());
    }
    player.session().phase = Phase::SeriesDone(SeriesDone { throws });
    player.app.advance(2.5);
    golden::check(FOLDER, "series-desktop", &mut player.app);
}
