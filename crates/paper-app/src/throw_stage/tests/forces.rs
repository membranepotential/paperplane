//! The force arrows (D115) through the screen: the switch "Forces", the
//! phases that show the arrows, and the journal line.

use paper_geom::DVec3;

use super::bending::journaled;
use super::{FRAME, Player};
use crate::journal::event::Event;
use crate::throw_stage::phase::Phase;

const LABELS: [&str; 3] = ["forces-weight", "forces-lift", "forces-drag"];

fn labelled(player: &Player) -> bool {
    LABELS.iter().all(|label| player.app.is_visible(label))
}

/// The switch is off at the start and has its place among the tools; on,
/// the arrows show in flight and in the replay, and in no other phase.
#[test]
fn the_arrows_show_a_moment_of_a_flight_and_nothing_else() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    assert!(!player.state().forces, "off at the start");
    assert!(player.app.is_visible("throw-forces"), "among the tools");
    player.app.click("throw-forces").expect("the switch can be flipped in the hand");
    player.app.advance(FRAME);
    assert!(player.state().forces);
    assert!(!labelled(&player), "no flight is computed in the hand");

    player.throw_exact();
    player.app.advance(0.3);
    assert!(matches!(player.phase(), Phase::Flying(_)));
    assert!(labelled(&player), "in flight");
    // The weight's arrow starts at the centre of mass of the plane in
    // flight and is as long as the plane, straight down.
    let (centre, length) = {
        let session = player.session();
        let Phase::Flying(flying) = &session.phase else { unreachable!() };
        (flying.flight.state().position, session.airframe.handling().balance.length())
    };
    let scene = player.app.scene().expect("a frame was drawn");
    let down = DVec3::new(0.0, -length, 0.0);
    assert!(
        scene
            .lines
            .iter()
            .any(|line| (line.from - centre).length() < 1e-9 && (line.to - line.from - down).length() < 1e-9),
        "the weight's arrow"
    );

    player.land();
    player.app.advance(1.0);
    assert!(!labelled(&player), "none after the landing");
    player.app.click("replay").expect("the card offers the replay");
    player.app.advance(1.0);
    assert!(labelled(&player), "in the replay");

    player.app.click("throw-forces").expect("the switch has its place in the replay");
    player.app.advance(FRAME);
    assert!(!labelled(&player), "off again");
}

/// The journal writes the switch, so a session replays to the same picture.
#[test]
fn the_journal_writes_the_switch() {
    let (mut player, log) = journaled();
    player.app.advance(FRAME);
    player.app.click("throw-forces").expect("among the tools");
    player.app.advance(FRAME);
    player.app.click("throw-forces").expect("among the tools");
    player.app.advance(FRAME);
    let switched: Vec<bool> = log
        .entries()
        .iter()
        .filter_map(|entry| match entry.event() {
            Event::Forces { on } => Some(*on),
            _ => None,
        })
        .collect();
    assert_eq!(switched, [true, false]);
}

/// On a phone the switch stands with the tools over the view.
#[test]
fn a_phone_has_the_switch_over_the_view() {
    let mut player = Player::phone();
    player.app.advance(FRAME);
    assert!(player.app.is_visible("throw-forces"));
}
