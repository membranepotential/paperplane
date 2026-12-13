//! Pictures of the throw screen for a person to look at: one throw from
//! aiming to the replay and twenty throws, on a desktop and on a phone; the
//! exact values with the balance drawing; and planes that loop, roll over
//! and stall, each with what the card says of it; and a throw too hard
//! for the plane.
//!
//! ```text
//! PAPERPLANE_THROW_PICTURES=/some/folder cargo test -p paper-app --lib throw_stage::tests::pictures -- --ignored
//! ```

use std::path::PathBuf;

use egui::Key;
use paper_geom::Angle;

use super::Player;
use crate::headless::Headless;
use crate::plane::Origin;
use crate::throw_stage::phase::Phase;

/// The folder the pictures go to.
const FOLDER: &str = "PAPERPLANE_THROW_PICTURES";

fn save(player: &mut Player, name: &str) {
    let folder = PathBuf::from(std::env::var_os(FOLDER).expect("the folder for the pictures is set"));
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let picture = player.app.snapshot().expect("a graphics adapter");
    picture.save_png(&folder.join(format!("{name}.png"))).expect("the folder is writable");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Device {
    Desktop,
    Phone,
    Sideways,
}

impl Device {
    fn name(self) -> &'static str {
        match self {
            Device::Desktop => "desktop",
            Device::Phone => "phone",
            Device::Sideways => "sideways",
        }
    }

    fn finger(self) -> bool {
        self != Device::Desktop
    }

    fn player(self) -> Player {
        match self {
            Device::Desktop => Player::desktop(),
            Device::Phone => Player::phone(),
            Device::Sideways => Player::phone_sideways(),
        }
    }
}

/// Lets the flight in the air go on until `done` says so or it ends.
fn fly_until(player: &mut Player, done: impl Fn(&crate::throw_stage::flight::Flight) -> bool) {
    while let Phase::Flying(flying) = player.phase() {
        if done(&flying.flight) {
            return;
        }
        player.app.advance(0.0);
    }
}

/// Drags the throw arrow's head of `player` a little longer (D118), by
/// mouse or finger; `halfway` is called with the pointer held in the middle
/// of the drag.
fn drag_the_head(player: &mut Player, finger: bool, halfway: impl FnOnce(&mut Player)) {
    let (head, plane) = (player.handle("throw-arrow-head"), player.plane_at());
    let to = head + (head - plane) * 0.5;
    let path = [head.lerp(to, 0.25), head.lerp(to, 0.5), head.lerp(to, 0.75), to];
    let move_to = |player: &mut Player, at: egui::Pos2| {
        if finger { player.finger_to(at) } else { player.send([egui::Event::PointerMoved(at)]) }
    };
    if finger {
        player.finger_down(head)
    } else {
        player.press(head)
    }
    for at in &path[..2] {
        move_to(player, *at);
    }
    halfway(player);
    for at in &path[2..] {
        move_to(player, *at);
    }
    if finger { player.finger_up(to) } else { player.release(to) }
}

/// One throw by aim and hold, set with the arrow and charged on the plane
/// (D117, D118), its replay, and a series.
fn one_session(device: Device) {
    let mut player = device.player();
    let name = |picture: &str| format!("{}-{picture}", device.name());
    player.app.advance(0.2);
    save(&mut player, &name("1-aiming"));
    drag_the_head(&mut player, device.finger(), |player| save(player, &name("2-dragging-the-arrow")));
    player.app.advance(0.2);

    let aim = player.plane_at();
    let down = |player: &mut Player| if device.finger() { player.finger_down(aim) } else { player.press(aim) };
    let up = |player: &mut Player| if device.finger() { player.finger_up(aim) } else { player.release(aim) };
    down(&mut player);
    player.app.advance(0.65);
    save(&mut player, &name("3-charging"));

    // How long this throw flies, from the same throw of another player.
    let duration = {
        let mut scout = device.player();
        scout.app.advance(0.2);
        drag_the_head(&mut scout, device.finger(), |_| ());
        scout.app.advance(0.2);
        let aim = scout.plane_at();
        if device.finger() {
            scout.finger_down(aim);
            scout.app.advance(0.65);
            scout.finger_up(aim);
        } else {
            scout.press(aim);
            scout.app.advance(0.65);
            scout.release(aim);
        }
        scout.land();
        scout.landed().flown.duration()
    };

    up(&mut player);
    fly_until(&mut player, |flight| flight.time() >= 0.2);
    save(&mut player, &name("4-flight-at-0.2-s"));
    fly_until(&mut player, |flight| flight.time() > 0.3 && flight.state().velocity.y < 0.0);
    save(&mut player, &name("5-flight-at-the-top"));
    fly_until(&mut player, |flight| flight.time() >= duration - 0.15);
    save(&mut player, &name("6-flight-before-landing"));
    player.until_done(60.0);
    save(&mut player, &name("7-landed-at-once"));
    player.app.advance(2.5);
    save(&mut player, &name("8-landed"));

    player.app.click("replay").expect("the result card offers the replay");
    player.app.advance(1.2);
    save(&mut player, &name("9-replay"));
    player.app.click("replay-close").expect("the replay can be closed");
    player.settle();

    player.app.click("throw-series").expect("the tool row offers the series");
    player.until_done(600.0);
    player.app.advance(2.0);
    save(&mut player, &name("10-twenty-throws"));
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_a_desktop() {
    one_session(Device::Desktop);
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_a_phone() {
    one_session(Device::Phone);
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_a_phone_on_its_side() {
    one_session(Device::Sideways);
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_the_exact_values_and_the_balance() {
    let mut player = Player::desktop();
    save(&mut player, "desktop-0-balance");
    player.app.click("throw-exact").expect("the throw panel has the switch");
    save(&mut player, "desktop-0-exact");
    let mut tall = Player::at(Headless::new(1280.0, 1000.0));
    tall.app.click("throw-exact").expect("the throw panel has the switch");
    save(&mut tall, "desktop-0-exact-tall-window");
    // Charged with the key: the gauge stands beside the plane.
    let mut keys = Player::desktop();
    keys.key_down(Key::Space);
    keys.app.advance(0.9);
    save(&mut keys, "desktop-0-charging-with-the-key");

    for (device, name) in [(Device::Phone, "phone"), (Device::Sideways, "sideways")] {
        let mut phone = device.player();
        phone.app.core_mut().set_sheet_open(true);
        phone.app.advance(0.5);
        save(&mut phone, &format!("{name}-0-balance-sheet"));
        phone.app.tap("throw-exact").expect("the sheet shows the throw panel");
        save(&mut phone, &format!("{name}-0-exact-sheet"));
        if device == Device::Phone {
            phone.app.tap("tab-flight").expect("the sheet has the flight tab");
            save(&mut phone, &format!("{name}-0-flight-sheet"));
        }
        phone.app.core_mut().set_sheet_open(false);
        phone.app.advance(0.5);
        save(&mut phone, &format!("{name}-0-exact"));
    }
}

/// A plane of the gallery thrown with exact values: pictures of it in the
/// air, landed with its card, and in the replay at the first thing that
/// happened.
fn a_flight_of(id: &str, speed: f64, elevation: f64, bank: f64, name: &str) {
    let mut player = Player::desktop();
    let origin = Origin::from_id(id).expect("a plane of the gallery");
    player.app.core_mut().app_mut().open_plane(origin);
    player.app.advance(0.1);
    player.app.click("step-throw").expect("the plane can be thrown");
    player.state().speed = speed;
    player.state().angles.elevation = Angle::from_degrees(elevation);
    player.state().angles.bank = Angle::from_degrees(bank);
    player.throw_exact();
    fly_until(&mut player, |flight| flight.time() >= 0.2);
    save(&mut player, &format!("{name}-1-at-0.2-s"));
    fly_until(&mut player, |flight| flight.time() >= 0.6);
    save(&mut player, &format!("{name}-2-at-0.6-s"));
    fly_until(&mut player, |flight| flight.time() >= 1.0);
    save(&mut player, &format!("{name}-3-at-1.0-s"));
    player.until_done(60.0);
    player.app.advance(2.5);
    save(&mut player, &format!("{name}-4-landed"));
    if player.app.is_visible("flight-event-1") {
        player.app.click("flight-event-1").expect("just seen");
        player.app.advance(0.5);
        save(&mut player, &format!("{name}-5-replay-at-the-first-event"));
    }
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_planes_that_loop_roll_over_and_stall() {
    let cases = std::env::var("PAPERPLANE_THROW_CASES").unwrap_or_default();
    // `id speed elevation bank name`, separated by semicolons.
    for case in cases.split(';').filter(|case| !case.trim().is_empty()) {
        let parts: Vec<&str> = case.split_whitespace().collect();
        let [id, speed, elevation, bank, name] = parts[..] else { panic!("five parts: {case}") };
        let number = |text: &str| text.parse::<f64>().expect("a number");
        a_flight_of(id, number(speed), number(elevation), number(bank), name);
    }
}

/// The Stable at a full charge by aim and hold: the gauge with the mark of
/// the speed above which a throw can fold it up, and the card after it
/// folded up in the hand.
#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_a_throw_too_hard_for_the_plane() {
    for device in [Device::Desktop, Device::Phone] {
        let mut player = device.player();
        player.app.core_mut().app_mut().open_plane(Origin::from_id("the_stable").expect("a plane of the gallery"));
        player.app.advance(0.1);
        player.app.click("step-throw").expect("the plane can be thrown");
        player.app.advance(0.1);
        let aim = player.in_view(0.5, 0.45);
        if device.finger() {
            player.finger_down(aim);
        } else {
            player.app.mouse_move(aim);
            player.press(aim);
        }
        player.app.advance(1.3);
        save(&mut player, &format!("too-hard-{}-1-full-charge", device.name()));
        if device.finger() {
            player.finger_up(aim)
        } else {
            player.release(aim)
        }
        player.until_done(10.0);
        player.app.advance(2.5);
        save(&mut player, &format!("too-hard-{}-2-card", device.name()));
    }
}
