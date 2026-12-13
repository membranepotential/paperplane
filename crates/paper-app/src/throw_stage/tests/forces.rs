//! The force arrows (D115) through the screen: the switch "Forces", the
//! phases that show the arrows, and the journal line.

use egui::Rect;
use paper_geom::{Angle, DVec3};

use super::bending::journaled;
use super::{FRAME, Player};
use crate::journal::event::Event;
use crate::throw_stage::phase::Phase;
use crate::throw_stage::settings::{Paper, ThrowMode};
use crate::ui::theme;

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

/// The labels as drawn, after checking that each lies in the view and
/// under no control drawn over it (review finding H1).
fn clear_labels(player: &Player, when: &str) -> Vec<Rect> {
    let view = player.view();
    let controls = player.app.core().controls();
    LABELS
        .iter()
        .map(|name| {
            let label = player.app.control(name).unwrap_or_else(|| panic!("{when}: {name} is in sight")).rect;
            assert!(view.contains_rect(label), "{when}: {name} at {label:?} lies in the view {view:?}");
            let over = controls.iter().find(|(id, control)| {
                !id.as_str().starts_with("forces-")
                    && !control.rect.contains_rect(view)
                    && control.rect.intersects(label)
            });
            assert!(over.is_none(), "{when}: {name} at {label:?} lies under {over:?}");
            label
        })
        .collect()
}

/// The plane's outline on the screen: the rectangle around its corners.
fn plane_outline(player: &Player) -> Rect {
    let placed = player.app.scene().and_then(|scene| scene.paper.as_ref()).expect("the plane is drawn");
    let corners = placed.geometry.panels().iter().flat_map(|panel| panel.outline().iter());
    let points: Vec<_> = corners.filter_map(|corner| player.on_screen(placed.pose.transform_point(*corner))).collect();
    Rect::from_points(&points)
}

/// The labels stand off the plane and off each other (review finding M3).
fn apart(player: &Player, labels: &[Rect], when: &str) {
    let plane = plane_outline(player);
    for (index, label) in labels.iter().enumerate() {
        assert!(!label.intersects(plane), "{when}: {} at {label:?} lies on the plane {plane:?}", LABELS[index]);
        for other in &labels[index + 1..] {
            assert!(!label.intersects(*other), "{when}: {label:?} and {other:?} overlap");
        }
    }
}

/// A throw with the exact values and the arrows on.
fn thrown(mut player: Player, speed: f64, elevation: f64, paper: Paper) -> Player {
    player.app.advance(FRAME);
    player.state().forces = true;
    player.state().paper = paper;
    player.state().mode = ThrowMode::Exact;
    player.state().speed = speed;
    player.state().angles.elevation = Angle::from_degrees(elevation);
    player.bend_now();
    player.app.advance(FRAME);
    player.app.click("throw").expect("the exact values have their button");
    player
}

/// Review finding H1: a hard throw's lift runs off the top of the view,
/// and on a phone its head lies under the tools; its label stands where
/// the arrow leaves the free view, with its true value. The dart at
/// 20 m/s and 5° on a desktop and a phone, and the blank sheet of bending
/// paper at 14 m/s.
#[test]
fn every_arrow_of_a_hard_throw_has_its_label_in_the_free_view() {
    for (name, player) in [("desktop", Player::desktop as fn() -> Player), ("phone", Player::phone)] {
        let mut player = thrown(player(), 20.0, 5.0, Paper::Stiff);
        player.app.advance(0.05);
        clear_labels(&player, &format!("{name} at 0.05 s"));
        player.app.advance(0.25);
        let labels = clear_labels(&player, &format!("{name} at 0.3 s"));
        apart(&player, &labels, &format!("{name} at 0.3 s"));
    }
    let mut sheet = Player::desktop();
    sheet.app.core_mut().app_mut().open_plane(crate::plane::Origin::BlankSheet);
    sheet.app.advance(0.1);
    sheet.app.click("step-throw").expect("a sheet can be thrown");
    let mut sheet = thrown(sheet, 14.0, 3.0, Paper::Bending);
    sheet.app.advance(0.2);
    clear_labels(&sheet, "the sheet at 0.2 s");
}

/// Review finding M3: in a glide "Drag" lay on the plane's tail, and at
/// the top of a stall "Lift" under "Drag". The dart's glide at 9 m/s, and
/// the top of a throw at 60° and 8 m/s.
#[test]
fn the_labels_stand_off_the_plane_and_off_each_other() {
    let mut glide = thrown(Player::desktop(), 9.0, 10.0, Paper::Stiff);
    glide.app.advance(0.3);
    let labels = clear_labels(&glide, "the glide");
    apart(&glide, &labels, "the glide");
    let mut stall = thrown(Player::desktop(), 8.0, 60.0, Paper::Stiff);
    while stall.flying().flight.state().velocity.y > 0.0 {
        stall.app.advance(FRAME);
    }
    let labels = clear_labels(&stall, "the top of the stall");
    apart(&stall, &labels, "the top of the stall");
}

/// Review finding L4: right after a throw the tools wait, drawn off; the
/// switch "Forces" still looks on.
#[test]
fn a_switched_on_tool_looks_on_while_the_tools_wait() {
    let mut player = thrown(Player::desktop(), 9.0, 10.0, Paper::Stiff);
    let tool = player.app.control("throw-forces").expect("among the tools");
    assert!(!tool.enabled, "the tools wait for a moment after a throw");
    let words = player.app.texts().iter().find(|text| text.text == crate::throw_stage::text::FORCES);
    assert_eq!(words.expect("its label").colour, theme::PAPER, "white on its grey fill, as on");
    player.app.advance(1.0);
}
