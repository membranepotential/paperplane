//! Pictures of the throw screen for a person to look at: one throw from
//! aiming to the replay, and twenty throws, on a desktop and on a phone.
//!
//! ```text
//! PAPERPLANE_THROW_PICTURES=/some/folder cargo test -p paper-app --lib throw_stage::tests::pictures -- --ignored
//! ```

use std::path::PathBuf;

use egui::Key;

use super::Player;

/// The folder the pictures go to.
const FOLDER: &str = "PAPERPLANE_THROW_PICTURES";

fn save(player: &mut Player, name: &str) {
    let folder = PathBuf::from(std::env::var_os(FOLDER).expect("the folder for the pictures is set"));
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let picture = player.app.snapshot().expect("a graphics adapter");
    picture.save_png(&folder.join(format!("{name}.png"))).expect("the folder is writable");
}

/// One throw by aim and hold, and a series. `finger` says whether a finger
/// or the mouse throws.
fn one_session(mut player: Player, device: &str, finger: bool) {
    let aim = player.in_view(0.62, 0.5);
    if finger {
        player.app.advance(0.2);
    } else {
        player.app.mouse_move(aim);
    }
    save(&mut player, &format!("{device}-1-aiming"));

    let down = |player: &mut Player| if finger { player.finger_down(aim) } else { player.press(aim) };
    let up = |player: &mut Player| if finger { player.finger_up(aim) } else { player.release(aim) };
    down(&mut player);
    player.app.advance(0.6);
    save(&mut player, &format!("{device}-2-charging-half"));
    player.app.advance(0.9);
    save(&mut player, &format!("{device}-3-charging-full"));
    player.key_down(Key::Escape);
    player.key_up(Key::Escape);
    up(&mut player);

    down(&mut player);
    player.app.advance(0.6);
    up(&mut player);
    player.app.advance(0.6);
    save(&mut player, &format!("{device}-4-flying"));
    player.until_done(60.0);
    player.app.advance(2.0);
    save(&mut player, &format!("{device}-5-landed"));

    player.app.click("replay").expect("the result card offers the replay");
    player.app.advance(0.5);
    save(&mut player, &format!("{device}-6-replay"));
    player.app.click("replay-close").expect("the replay can be closed");

    player.app.click("throw-series").expect("the tool row offers the series");
    player.until_done(600.0);
    player.app.advance(2.0);
    save(&mut player, &format!("{device}-7-twenty-throws"));
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_a_desktop() {
    one_session(Player::desktop(), "desktop", false);
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_a_phone() {
    one_session(Player::phone(), "phone", true);
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_a_phone_on_its_side() {
    let mut player = Player::phone_sideways();
    let aim = player.in_view(0.62, 0.5);
    player.finger_down(aim);
    player.app.advance(0.6);
    save(&mut player, "sideways-2-charging-half");
    player.finger_up(aim);
    player.until_done(60.0);
    player.app.advance(2.0);
    save(&mut player, "sideways-5-landed");
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_the_exact_values() {
    let mut player = Player::desktop();
    player.app.click("throw-exact").expect("the throw panel has the switch");
    save(&mut player, "desktop-0-exact");
    let mut phone = Player::phone();
    phone.app.core_mut().set_sheet_open(true);
    phone.app.advance(0.5);
    phone.app.tap("throw-exact").expect("the sheet shows the throw panel");
    save(&mut phone, "phone-0-exact-sheet");
    phone.app.tap("tab-flight").expect("the sheet has the flight tab");
    save(&mut phone, "phone-0-flight-sheet");
}
