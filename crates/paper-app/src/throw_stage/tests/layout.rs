//! Small windows: the main action is in sight, the cards leave the plane
//! in sight, the hints fit, and entering the step does not hold up a frame.

use egui::{Key, Rect};
use paper_fold::Preset;

use super::{FRAME, Player};
use crate::core::Core;
use crate::graphics::{Api, Graphics};
use crate::headless::Headless;
use crate::plane::{Origin, Plane};
use crate::state::{App, Step};
use crate::throw_stage::phase::{Aiming, Hand, Phase};
use crate::throw_stage::settings::{Paper, SHORT_PRESS, ThrowMode};
use crate::throw_stage::{release_point, text};
use crate::ui::layout::Form;
use crate::ui::room::{FOR_A_FINGER, FOR_A_MOUSE};
use crate::ui::theme;

/// The windows the screen must work in: a desktop, a small laptop, a phone
/// upright and on its side, the least window with side panels, and each
/// smallest size of D111 with its pointer.
fn windows() -> Vec<(String, Player)> {
    let fixed = [
        ("desktop".to_owned(), Player::desktop()),
        ("small laptop".to_owned(), Player::at(Headless::new(900.0, 520.0))),
        ("the least window with side panels".to_owned(), Player::at(Headless::new(720.0, 540.0))),
        ("phone".to_owned(), Player::phone()),
        ("phone on its side".to_owned(), Player::phone_sideways()),
    ];
    let finger = FOR_A_FINGER.sizes.iter().map(|size| {
        (format!("{size:?} for a finger"), Player::at(Headless::new(size.x, size.y).scale(2.0).touch(true)))
    });
    let mouse = FOR_A_MOUSE
        .sizes
        .iter()
        .map(|size| (format!("{size:?} for a mouse"), Player::at(Headless::new(size.x, size.y))));
    fixed.into_iter().chain(finger).chain(mouse).collect()
}

fn window(player: &Player) -> Rect {
    let [width, height] = player.app.pixel_size().map(|pixels| pixels as f32 / player.app.pixels_per_point());
    Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))
}

/// With the exact values, "Throw" is the main action. It is in sight in
/// every window, with the sheet of a phone open or closed, and it throws.
#[test]
fn throw_is_in_sight_with_the_exact_values_in_every_window() {
    for (name, player) in windows() {
        throw_is_in_sight(&name, player);
    }
}

fn throw_is_in_sight(name: &str, mut player: Player) {
    player.state().mode = ThrowMode::Exact;
    let has_sheet = player.app.core().layout().expect("a frame ran").form == Form::Narrow;
    for sheet_open in [false, true] {
        if has_sheet {
            player.app.core_mut().set_sheet_open(sheet_open);
        }
        player.app.advance(0.5);
        let button = player.app.control("throw").unwrap_or_else(|| panic!("{name}: Throw is on the screen"));
        let least = if player.app.core().layout().expect("a frame ran").metrics.touch { 44.0 } else { 28.0 };
        assert!(button.enabled && window(&player).contains_rect(button.rect), "{name}: {:?}", button.rect);
        assert!(button.rect.height() >= least && button.rect.width() >= 60.0, "{name}: whole, {:?}", button.rect);
        if sheet_open && has_sheet {
            assert!(player.app.is_visible("throw-speed"), "{name}: beside the fields it throws");
        }
    }
    player.app.click("throw").unwrap_or_else(|error| panic!("{name}: {error:?}"));
    assert!(matches!(player.phase(), Phase::Flying(_)), "{name}: it throws");
    player.land();
    assert!(player.app.is_visible("throw"), "{name}: and is there again for the next throw");
}

/// The result leaves the landed plane in sight, and on a small view the
/// card can be taken away and brought back.
#[test]
fn the_result_card_leaves_the_plane_in_sight_and_can_be_hidden_on_a_small_view() {
    for (name, player) in windows() {
        result_card_shows(&name, player);
    }
}

fn result_card_shows(name: &str, mut player: Player) {
    let flown = player.glide(3.0);
    player.show_landed(flown);
    player.app.advance(1.0);
    let view = player.view();
    let card = player.app.control("throw-result").unwrap_or_else(|| panic!("{name}: the card shows")).rect;
    assert!(view.expand(1.0).contains_rect(card), "{name}: the card is on the view: {card:?} in {view:?}");
    let plane = player.on_screen(player.paper().translation).expect("in front of the camera");
    assert!(view.contains(plane) && !card.contains(plane), "{name}: the plane at {plane:?} is beside {card:?}");
    let free = 1.0 - card.area() / view.area();
    assert!(free > 0.4, "{name}: the card leaves {:.0} % of the hall", free * 100.0);
    for control in ["throw-again", "replay"] {
        let rect = player.app.control(control).unwrap_or_else(|| panic!("{name}: {control} is on the card")).rect;
        assert!(card.contains_rect(rect), "{name}: {control} at {rect:?} in {card:?}");
    }
    if !player.app.is_visible("card-hide") {
        assert!(view.height() >= 420.0, "{name}: a small view has the short card");
        return;
    }
    player.app.click("card-hide").expect("just seen");
    player.settle();
    assert!(!player.app.is_visible("throw-result") && !player.app.is_visible("throw-again"), "{name}: hidden");
    assert!(matches!(player.phase(), Phase::Landed(_)), "{name}: the result is still there");
    // The whole hall is free, and a drag still turns the view.
    let (from, to) = (player.in_view(0.3, 0.5), player.in_view(0.6, 0.6));
    // With the pointer of the window: a finger on a desktop would give
    // it a finger's controls from then on.
    if player.app.core().layout().expect("a frame ran").metrics.touch {
        player.app.touch_drag(from, to);
    } else {
        player.app.drag(from, to);
    }
    assert!(matches!(player.phase(), Phase::Landed(_)));
    player.app.click("card-show").unwrap_or_else(|error| panic!("{name}: the tool row brings it back: {error:?}"));
    let show = player.app.control("card-show").expect("it keeps its place");
    assert!(player.app.is_visible("throw-again") && !show.enabled, "{name}: back, and the tool is off");
}

/// The card of a replay stands at the bottom of the view, on the timeline. The top belongs
/// to the shell's notices, such as the warning of a software renderer.
#[test]
fn the_replay_card_stands_clear_of_the_warning_line() {
    for (name, mut player) in windows() {
        let software = Graphics { api: Api::OpenGl, adapter: "llvmpipe".to_owned(), software: true };
        player.app.core_mut().set_graphics(software);
        let flown = player.glide(3.0);
        player.show_landed(flown);
        player.app.click("replay").expect("the card offers it");
        player.app.advance(0.3);
        let warning =
            player.app.control("software-warning").unwrap_or_else(|| panic!("{name}: the warning shows")).rect;
        let card = player.app.control("throw-replay").unwrap_or_else(|| panic!("{name}: the replay has its card")).rect;
        assert!(!card.intersects(warning), "{name}: {card:?} and {warning:?} overlap");
        // It stands on the timeline at the bottom of the view (D116).
        let timeline = player.app.control("throw-timeline").expect("the replay has its timeline").whole;
        assert!(
            card.bottom() <= timeline.top() && timeline.top() - card.bottom() <= 2.0 * theme::SPACE_4,
            "{name}: {card:?} on {timeline:?}"
        );
        for control in ["replay-slow", "replay-close"] {
            let rect = player.app.control(control).unwrap_or_else(|| panic!("{name}: {control} shows")).rect;
            assert!(!rect.intersects(warning) && player.view().contains_rect(rect), "{name}: {control} at {rect:?}");
        }
    }
}

/// The hint of the exact values says where they are: at the left beside a
/// wide view, and in the Throw tab where the panels are one sheet, also in
/// a narrow or low window with a mouse.
#[test]
fn the_hint_of_the_exact_values_says_where_they_are() {
    for (name, width, height, sheet) in
        [("desktop", 1280.0, 800.0, false), ("narrow window", 600.0, 800.0, true), ("low window", 900.0, 440.0, true)]
    {
        let mut player = Player::at(Headless::new(width, height));
        let form = player.app.core().layout().expect("a frame ran").form;
        assert_eq!(form == Form::Narrow, sheet, "{name}: the panels are a sheet");
        let hint = if sheet { text::HINT_EXACT_SHEET } else { text::HINT_EXACT };
        player.state().mode = ThrowMode::Exact;
        player.app.advance(FRAME);
        assert!(player.app.shows_text(hint), "{name}: {hint}");
        assert_eq!(player.tells("at the left"), !sheet, "{name}: only side panels stand at the left");
    }
}

#[test]
fn the_hints_fit_the_narrowest_phone() {
    for (width, height) in [(FOR_A_FINGER.narrowest().x, FOR_A_FINGER.narrowest().y), (390.0, 844.0)] {
        let mut player = Player::at(Headless::new(width, height).scale(2.0).touch(true));
        let shows = |player: &Player, hint: &str| {
            assert!(player.app.shows_text(hint), "{width} pt: \"{hint}\" shows whole, not {:?}", cut(player));
        };
        shows(&player, text::HINT_AIM_TOUCH);
        let aim = player.plane_at();
        player.finger_down(aim);
        player.app.advance(0.3);
        shows(&player, text::HINT_CHARGING_TOUCH);
        player.finger_up(aim);
        player.app.advance(FRAME);
        shows(&player, text::HINT_FLYING_TOUCH);
        player.land();
        // Where the plane lies covered, the hint names "Throw again".
        let landed = [text::HINT_LANDED_TOUCH, text::HINT_LANDED_HIDDEN_TOUCH];
        let hint = landed.into_iter().find(|hint| player.app.shows_text(hint)).unwrap_or(landed[0]);
        shows(&player, hint);
        assert!(!player.app.is_visible("throw-scrub-hint"), "{width} pt: no Shift on a touch screen (D119)");
        player.settle();
        player.app.click("replay").expect("the card offers it");
        shows(&player, text::HINT_REPLAY_TOUCH);
        player.settle();
        player.app.click("replay-close").expect("the replay can be closed");
        player.settle();
        player.app.click("throw-series").expect("the tool row offers it");
        shows(&player, text::HINT_SERIES_TOUCH);
        player.until_done(600.0);
        shows(&player, text::HINT_SERIES_DONE_TOUCH);
        player.state().mode = ThrowMode::Exact;
        player.settle();
        player.app.click("throw").expect("the tool row offers it");
        player.land();
        player.app.advance(0.5);
        // Not a tap on the middle of the view, as before D116: there the
        // result's card lies now. The card stands on the timeline at the
        // bottom of a view that reaches down to the window's foot, and on an
        // upright phone it reaches up over the view's middle (D116 "Limits").
        player.app.click("throw-again").expect("the card offers it");
        player.app.advance(FRAME);
        shows(&player, text::HINT_EXACT_TOUCH);
    }
}

/// Beside the side panels the view is narrow too: at the least window
/// with side panels it is under 300 points wide. Each hint for a mouse
/// takes the lines it needs there and shows whole (D116).
#[test]
fn the_hints_fit_beside_the_side_panels() {
    for (width, height) in [(1280.0, 800.0), (1024.0, 768.0), (theme::NARROW_BELOW, theme::SHORT_BELOW)] {
        let mut player = Player::at(Headless::new(width, height));
        let form = player.app.core().layout().expect("a frame ran").form;
        assert_eq!(form, Form::Wide, "{width} by {height} has side panels");
        let shows = |player: &Player, hint: &str| {
            assert!(player.app.shows_text(hint), "{width} pt: \"{hint}\" shows whole, not {:?}", cut(player));
        };
        shows(&player, text::HINT_AIM);
        let aim = player.plane_at();
        player.press(aim);
        player.app.advance(0.3);
        shows(&player, text::HINT_CHARGING);
        player.release(aim);
        player.app.advance(FRAME);
        shows(&player, text::HINT_FLYING);
        player.land();
        shows(&player, text::HINT_LANDED);
        player.settle();
        player.app.click("replay").expect("the card offers it");
        shows(&player, text::HINT_REPLAY);
        player.settle();
        player.app.click("replay-close").expect("the replay can be closed");
        player.settle();
        player.app.click("throw-series").expect("the tool row offers it");
        shows(&player, text::HINT_SERIES);
        player.until_done(600.0);
        shows(&player, text::HINT_SERIES_DONE);
        player.state().mode = ThrowMode::Exact;
        player.settle();
        player.app.click("throw").expect("the throw panel offers it");
        player.land();
        player.app.advance(0.5);
        player.app.click("throw-again").expect("the card offers it");
        player.app.advance(FRAME);
        shows(&player, text::HINT_EXACT);
    }
}

/// The texts of the last frame that were cut to fit.
fn cut(player: &Player) -> Vec<&str> {
    player.app.texts().iter().filter(|shown| shown.text.ends_with('…')).map(|shown| shown.text.as_str()).collect()
}

/// The gauge stands beside what the player aims with: it covers neither
/// the plane in the hand nor the place of the finger.
#[test]
fn the_charge_gauge_covers_neither_the_plane_nor_the_finger() {
    for (name, mut player) in windows() {
        let touch = player.app.core().layout().expect("a frame ran").metrics.touch;
        let hand = player.on_screen(release_point()).expect("the hand is in the picture");
        // With the key, and with a press right at the plane.
        player.key_down(Key::Space);
        player.app.advance(SHORT_PRESS + 0.2);
        let view = player.view();
        let gauge = player.app.control("charge-gauge").unwrap_or_else(|| panic!("{name}: the gauge shows")).rect;
        assert!(view.contains_rect(gauge), "{name}: the gauge is on the hall: {gauge:?} in {view:?}");
        assert!(!gauge.contains(hand), "{name}: charged with the key, the gauge at {gauge:?} covers the plane");
        player.key_down(Key::Escape);
        player.key_up(Key::Escape);
        player.key_up(Key::Space);

        // On the plane, where a press takes it (D117).
        let near = player.plane_at();
        if touch {
            player.finger_down(near)
        } else {
            player.press(near)
        };
        player.app.advance(SHORT_PRESS + 0.2);
        let gauge = player.app.control("charge-gauge").unwrap_or_else(|| panic!("{name}: the gauge shows")).rect;
        assert!(view.contains_rect(gauge), "{name}: {gauge:?} in {view:?}");
        assert!(!gauge.contains(hand), "{name}: pressed near the plane, the gauge at {gauge:?} covers it");
        assert!(!gauge.contains(near), "{name}: the gauge is not under the pointer");
    }
}

/// How stiff the plane is takes the longest to work out. The first frame
/// of the step is drawn without it, the second works it out, and coming
/// back with the same plane costs nothing.
#[test]
fn entering_the_step_leaves_the_stiffness_for_the_second_frame_and_keeps_it_for_the_plane() {
    let mut player = Player::desktop();
    player.app.click("step-shape").expect("the steps are in the top bar");
    player.state().airframes = Default::default();
    player.app.core_mut().app_mut().go_to(Step::Throw).expect("the dart can be thrown");
    assert!(!player.session().airframe.is_stiffened(), "entering works out the model and the handling only");
    player.app.pause(0.0);
    assert!(!player.session().airframe.is_stiffened(), "the first frame is drawn without the stiffness");
    assert!(player.app.repaint_after().is_zero(), "and asks for the second");
    assert!(player.app.is_visible("balance") && player.app.scene().is_some_and(|scene| scene.paper.is_some()));
    player.app.pause(0.0);
    assert!(player.session().airframe.is_stiffened(), "the second frame works it out");
    let plane = player.app.core().app().thrown_plane().expect("the Throw step is open").clone();
    assert_eq!(player.state().missing_for(&plane), None, "and the screen keeps it");
    // The Classic dart holds at the top of the slider: three test throws
    // of up to 2.5 s each, then the scan ends (D77).
    player.until_marked(Paper::Stiff);
    player.app.advance(2.0);
    assert!(!player.app.repaint_after().is_zero(), "then the window sleeps");

    player.app.click("step-shape").expect("the steps are in the top bar");
    player.app.core_mut().app_mut().go_to(Step::Throw).expect("the dart can be thrown");
    assert!(player.session().airframe.is_stiffened(), "coming back finds the plane as it was left");

    // A throw in the very first frame waits in the hand: the second frame
    // works out the stiffness, and the screen takes the bending model after
    // a second of frames (D77).
    let mut player = Player::desktop();
    player.app.click("step-shape").expect("the steps are in the top bar");
    player.state().airframes = Default::default();
    player.state().mode = ThrowMode::Exact;
    player.app.core_mut().app_mut().go_to(Step::Throw).expect("the dart can be thrown");
    player.key_down(Key::Space);
    let waits = matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Waiting(_), .. }));
    assert!(waits, "the throw waits for the bending model: {:?}", player.phase());
    player.app.advance(FRAME);
    assert!(player.session().airframe.is_stiffened(), "the next frame works out the stiffness it needs");
    player.until_bent();
    assert!(matches!(player.phase(), Phase::Flying(_)), "then it flies");
}

/// With the exact values, a window 800 points high shows what a player
/// looks at after a throw without scrolling: the speed and the angle with
/// their fields, and the balance of the plane whole. The three finer values
/// follow below.
#[test]
fn the_exact_values_show_speed_angle_and_balance_without_scrolling() {
    let mut player = Player::desktop();
    player.state().mode = ThrowMode::Exact;
    player.app.advance(FRAME);
    let whole = |player: &Player, name: &str| {
        let control = player.app.control(name).unwrap_or_else(|| panic!("{name} shows"));
        assert!(!control.is_cut(), "{name} shows whole: {:?} of {:?}", control.rect, control.whole);
        control.rect
    };
    let speed = whole(&player, "throw-speed");
    let angle = whole(&player, "throw-angle");
    let balance = whole(&player, "balance");
    assert!(speed.bottom() <= angle.top() && angle.bottom() <= balance.top(), "in this order");
    for words in [text::TRIM_ANGLE, text::verdict(player.handling().balance.verdict())] {
        assert!(player.app.shows_text(words), "what the drawing means shows too: {words}");
    }
    // The finer values are in the same panel, a scroll further down.
    let panel = player.app.control("throw-speed").expect("just seen").rect.center();
    player.app.scroll(panel, -600.0);
    for name in ["throw-direction", "throw-tilt", "throw-bank"] {
        assert!(!player.app.control(name).unwrap_or_else(|| panic!("{name} shows after scrolling")).is_cut());
        assert!(player.app.is_visible(&format!("{name}-number")), "{name} has its field");
    }
}

/// Every control and every piece of text on screen with its place, but
/// those that the end of the scan for the mark "can fold up" may change:
/// the ticks of the speed slider and `changing`.
fn places(player: &Player, changing: &[&str]) -> Vec<String> {
    let controls = player.app.core().controls().iter().filter(|(id, _)| !id.as_str().starts_with("throw-speed-mark-"));
    let controls = controls.map(|(id, control)| format!("control {} at {:?}", id.as_str(), control.rect));
    let texts = player.app.texts().iter().filter(|shown| !changing.contains(&shown.text.as_str()));
    controls.chain(texts.map(|shown| format!("text {:?} at {:?}", shown.text, shown.pos))).collect()
}

/// While the scan for the mark "can fold up" runs, a line under the speeds
/// says so. Its place keeps its height when the line goes, so no control
/// and no text moves or leaves the visible part of the panel, in either way
/// to throw (D80). The Classic dart holds at every speed, so the speed
/// slider keeps its marks; by aim and hold the place then says so.
#[test]
fn the_line_of_the_scan_for_the_mark_moves_nothing() {
    let windows = [
        ("desktop", Headless::new(1280.0, 800.0)),
        ("phone on its side", Headless::new(844.0, 390.0).scale(2.0).touch(true)),
    ];
    let modes = [ThrowMode::Exact, ThrowMode::AimAndHold];
    for (name, app) in windows {
        // The sheet of the phone opens before the scan, which is short.
        let mut player = Player::at_first_sight(app);
        player.app.core_mut().set_sheet_open(true);
        player.app.advance(0.5);
        player.bend_now();
        let release = text::release_error(player.handling().yaw_stability(), Paper::Stiff);
        let elevation = player.state().mark_angles().elevation;
        let (mark, no_mark) = (text::fold_mark_for(elevation), text::no_fold_for(elevation));
        let changing = [text::SEEKING_MARK, &release, &mark, &no_mark];
        let shown = |player: &mut Player, mode: ThrowMode| {
            player.state().mode = mode;
            player.app.advance(FRAME);
            player.app.advance(FRAME);
            places(player, &changing)
        };
        let during = modes.map(|mode| shown(&mut player, mode));
        let angles = player.state().mark_angles();
        assert!(player.session().airframe.seeks_mark(angles, Paper::Stiff), "{name}: the scan runs");
        if name == "desktop" {
            player.state().mode = ThrowMode::Exact;
            player.app.advance(FRAME);
            let glides = text::steady_flight(player.handling().balance.verdict());
            for words in [text::SEEKING_MARK, glides] {
                assert!(player.app.shows_text(words), "{name}: the panel shows {words:?} during the scan");
            }
        }
        player.until_marked(Paper::Stiff);
        assert_eq!(player.session().can_fold_from(angles, Paper::Stiff), None, "{name}: no mark");
        let after = modes.map(|mode| shown(&mut player, mode));
        assert!(player.app.shows_text(&no_mark) || name != "desktop", "{name}: by aim and hold the place says so");
        for (mode, (during, after)) in modes.iter().zip(during.iter().zip(&after)) {
            assert_eq!(during, after, "{name}, {mode:?}: nothing moves when the scan ends");
        }
    }
}

/// The scan finds the stiff Basic's mark "can fold up" while the player
/// looks at the speed slider. The row of the marks' names is there from the
/// start, so the new name moves nothing (D80).
#[test]
fn the_mark_the_scan_finds_moves_nothing() {
    let core = Core::new(App::with_plane(Plane::new(Origin::Preset(Preset::TheBasic))));
    let mut player = Player::at_first_sight(Headless::with_core(core, 1280.0, 800.0));
    player.state().mode = ThrowMode::Exact;
    player.app.advance(FRAME);
    player.bend_now();
    let release = text::release_error(player.handling().yaw_stability(), Paper::Stiff);
    let mark = text::fold_mark_for(player.state().mark_angles().elevation);
    let changing = [text::SEEKING_MARK, &release, text::MAY_FOLD, &mark];
    player.app.advance(FRAME);
    let during = places(&player, &changing);
    let angles = player.state().mark_angles();
    assert!(player.session().airframe.seeks_mark(angles, Paper::Stiff), "the scan runs");
    assert!(!player.app.shows_text(text::MAY_FOLD), "no mark yet");
    player.until_marked(Paper::Stiff);
    assert!(player.session().can_fold_from(angles, Paper::Stiff).is_some(), "the Basic has a mark");
    assert!(player.app.shows_text(text::MAY_FOLD), "the slider names it");
    assert_eq!(during, places(&player, &changing), "nothing moves when the mark comes");
}

/// Turns the view with a drag that starts on a free place of the hall: the
/// first point of a grid over the view that nothing over the view covers
/// and from which a drag turns the view.
///
/// Before D116 the drag started at the left of the view, halfway between
/// what stands at its top and the result's card, and the test asserted a
/// band of hall there. That band is gone in a window of D116 "Limits": at
/// 828 by 388 points for a finger the card stands on the timeline and
/// reaches under the tools' second line. The hall shows beside the card
/// there, which the grid finds.
fn turn_the_view(player: &mut Player, finger: bool) {
    let view = player.view();
    let over_the_view =
        ["software-warning", "card-show", "camera-follow", "throw-result", "throw-timeline", "throw-hint"];
    let covered: Vec<Rect> = over_the_view
        .into_iter()
        // A press on the plane or its arrow is theirs (D117, D118).
        .chain(["throw", "throw-series", "throw-repeat", "throw-plane", "throw-arrow-head", "throw-arrow-shaft"])
        .filter_map(|name| player.app.control(name).map(|control| control.whole.expand(4.0)))
        .collect();
    let grid = (1..20).flat_map(|down| (1..20).map(move |across| (across as f32 / 20.0, down as f32 / 20.0)));
    let free: Vec<egui::Pos2> = grid
        .map(|(across, down)| egui::pos2(view.left() + across * view.width(), view.top() + down * view.height()))
        .filter(|at| covered.iter().all(|rect| !rect.contains(*at)))
        .collect();
    let turned = |player: &Player| player.app.control("camera-follow").is_some_and(|control| control.enabled);
    for from in free {
        // Toward the middle of the view, so that the drag stays on it.
        let toward = (view.center() - from).normalized();
        let to = from + toward * 0.25 * view.width() + egui::vec2(0.0, -4.0);
        if finger {
            player.app.touch_drag(from, to)
        } else {
            player.app.drag(from, to)
        }
        player.app.advance(0.3);
        if turned(player) {
            return;
        }
    }
    panic!("no drag over the hall turns the view: {view:?}, covered {covered:?}");
}

/// Every tool of the tool row has its place in every phase (D92): the place
/// that "Throw it 20 times", "Skip to the end" and "Stop" share, "Repeat
/// the throw", "Show the result" where the card can be taken away, and the
/// way back to the screen's camera. So no tool moves when another turns on
/// or the phase changes. The tool at the shared place does change with the
/// phase: that a press is not taken by the wrong one is the test of
/// `presses`. "Repeat the throw" is there before the first throw, off
/// (D90). The timeline of a finished flight floats at the bottom of the
/// view in every window, the same in the result and in the replay (D116).
#[test]
fn the_tools_and_the_timeline_stand_at_the_same_places_in_every_phase() {
    for (name, mut player) in windows() {
        player.state().mode = ThrowMode::Exact;
        // With the exact values "Throw" joins a phone's row, and where the
        // row has no more room the tools of the view go onto the view: a new
        // egui area, which shows from its second frame.
        player.settle();
        let rect = |player: &Player, id: &str| player.app.control(id).map(|control| control.rect);
        let on = |player: &Player, id: &str| player.app.control(id).is_some_and(|control| control.enabled);
        let places = |player: &Player| {
            let first = ["throw-series", "throw-skip", "throw-series-stop"].iter().find_map(|id| rect(player, id));
            // Each of them starts where the others do; the place keeps the
            // width of the widest.
            let first = first.map(|rect| rect.left_top());
            // The way back is named by the phase; its place starts where it did.
            let back = rect(player, "camera-follow").map(|rect| rect.left_top());
            (first, rect(player, "throw-repeat"), rect(player, "card-show"), back)
        };
        let before = places(&player);
        assert!(before.0.is_some() && before.1.is_some() && before.3.is_some(), "{name}: the tools: {before:?}");
        assert!(!on(&player, "throw-repeat"), "{name}: no throw to repeat yet");
        assert!(!on(&player, "camera-follow"), "{name}: the view is the screen's");

        player.throw_exact();
        assert_eq!(places(&player), before, "{name}: in the air");
        player.land();
        player.settle();
        assert_eq!(places(&player), before, "{name}: landed");
        assert!(on(&player, "throw-repeat"), "{name}: a throw to repeat");
        // The player turns the view, and takes the card away where it goes.
        turn_the_view(&mut player, name.contains("phone"));
        assert_eq!(places(&player), before, "{name}: with the player's own view");
        assert!(on(&player, "camera-follow"), "{name}: the way back is on");
        assert_eq!(before.2.is_some(), player.app.is_visible("card-hide"), "{name}: a card that goes has its tool");
        if player.app.is_visible("card-hide") {
            assert!(!on(&player, "card-show"), "{name}: off while the card shows");
            player.app.click("card-hide").expect("just seen");
            player.settle();
            assert_eq!(places(&player), before, "{name}: with the card taken away");
            player.app.click("card-show").expect("the tool is on now");
            player.settle();
            assert_eq!(places(&player), before, "{name}: with the card back");
        }
        if let Some(timeline) = rect(&player, "replay-time") {
            // Its play button starts the replay (request 83).
            player.app.click("replay-time-play").expect("the timeline has it");
            assert!(matches!(player.phase(), Phase::Replay(_)), "{name}: the replay runs");
            assert_eq!(places(&player), before, "{name}: in the replay");
            assert_eq!(rect(&player, "replay-time"), Some(timeline), "the replay's timeline is the result's");
            player.settle();
            player.app.click("replay-close").expect("the replay card offers it");
            player.settle();
        }
        player.app.click("throw-again").expect("the card offers it");
        player.settle();
        assert_eq!(places(&player), before, "{name}: back in the hand");
        assert!(on(&player, "throw-repeat"), "{name}: the last throw can be repeated from the hand");
        player.app.click("throw-series").expect("the tool row offers it");
        player.app.advance(FRAME);
        assert_eq!(places(&player), before, "{name}: during twenty throws");
    }
}

/// Every control with its place, but the marks of the speed slider, which
/// depend on the paper.
fn control_places(player: &Player) -> Vec<(String, Rect)> {
    let controls = player.app.core().controls().iter().filter(|(id, _)| !id.as_str().starts_with("throw-speed-mark-"));
    controls.map(|(id, control)| (id.as_str().to_owned(), control.rect)).collect()
}

/// The switch "Paper bends" moves no control, in either way to throw, on
/// a desktop and in the sheet of a phone (D92, request 87): the line under
/// it and the lines that read "with stiff paper" with bending paper keep
/// the place of their longest reading. So does the bending model when it
/// comes while the player looks at the panel.
///
/// The narrow phone is the window that tells for the line of the speeds:
/// in a sheet 320 points wide the Classic dart's line takes a row more
/// with bending paper than with stiff paper, so a line without a kept
/// place moves the angle under it by 16 points. In the other two windows
/// both readings take the same rows.
#[test]
fn the_switch_paper_bends_moves_no_control() {
    let phone = |width: f32| Headless::new(width, 844.0).scale(2.0).touch(true);
    let windows = [("desktop", Headless::new(1280.0, 800.0)), ("phone", phone(390.0)), ("narrow phone", phone(320.0))];
    for (name, app) in windows {
        let mut player = Player::at_first_sight(app);
        player.app.core_mut().set_sheet_open(true);
        // The sheet of the phone opens before the bending model comes.
        player.app.advance(0.5);
        // The switch stands in the section "Simulation" (request 186):
        // opening the section moves the controls under it, the switch not.
        player.app.click("throw-simulation").expect("the throw panel has the section");
        player.app.advance(FRAME);
        for mode in [ThrowMode::Exact, ThrowMode::AimAndHold] {
            player.state().mode = mode;
            player.state().paper = Paper::Stiff;
            player.app.advance(FRAME);
            player.app.advance(FRAME);
            let waiting = control_places(&player);
            player.bend_now();
            player.app.advance(FRAME);
            let stiff = control_places(&player);
            assert_eq!(stiff, waiting, "{name}, {mode:?}: the bending model came");
            player.flip_paper();
            player.app.advance(FRAME);
            assert_eq!(player.state().paper, Paper::Bending);
            assert_eq!(control_places(&player), stiff, "{name}, {mode:?}: the switch went on");
        }
    }
}

/// On every phone, upright, on its side and the smallest, every tool is in
/// sight whole, with the exact values, a result whose card is taken away
/// and the player's own view: "Throw", the tools of the throw in the tool
/// row, and the tools of the view, in the row or, where it is too narrow
/// for them, on the view. None is scrolled out of sight (review R21: on
/// 320 by 568 "Result" was cut and "Follow" stood outside the window),
/// none covers another, the card or the warning of a software renderer, and
/// a tap on "Result" leaves "Follow" where it is.
///
/// The sheet is closed. With the sheet open the view is as high as the
/// card, and tools that stand on the view cover the card's corner: a limit
/// of D92.
#[test]
fn every_tool_of_a_phone_is_in_sight() {
    let phones = windows().into_iter().filter(|(name, _)| name.contains("phone") || name.ends_with("for a finger"));
    for (name, mut player) in phones {
        let software = Graphics { api: Api::OpenGl, adapter: "llvmpipe".to_owned(), software: true };
        player.app.core_mut().set_graphics(software);
        player.state().mode = ThrowMode::Exact;
        player.app.advance(FRAME);
        player.throw_exact();
        player.land();
        player.settle();
        turn_the_view(&mut player, true);
        let back = player.app.control("camera-follow").expect("it has its place in every phase");
        assert!(back.enabled, "{name}: the view is the player's own");
        let hides = player.app.is_visible("card-hide");
        let short = name != "phone";
        assert_eq!(hides, short, "{name}: the short card can be taken away");
        let tools: Vec<&str> = ["throw", "throw-series", "throw-repeat", "card-show", "camera-follow"]
            .into_iter()
            .filter(|tool| hides || *tool != "card-show")
            .collect();
        let rects = |player: &Player| -> Vec<Rect> {
            let rect = |tool: &&str| {
                let control = player.app.control(tool).unwrap_or_else(|| panic!("{name}: {tool} is on the screen"));
                assert!(!control.is_cut(), "{name}: {tool} shows whole: {:?} of {:?}", control.rect, control.whole);
                assert!(window(player).contains_rect(control.rect), "{name}: {tool} at {:?}", control.rect);
                assert!(control.rect.width() >= 44.0 && control.rect.height() >= 44.0, "{name}: {tool} for a finger");
                control.rect
            };
            tools.iter().map(rect).collect()
        };
        let with_card = rects(&player);
        for (index, rect) in with_card.iter().enumerate() {
            for (other, earlier) in with_card[..index].iter().enumerate() {
                assert!(!rect.intersects(*earlier), "{name}: {} covers {}", tools[index], tools[other]);
            }
            let warning = player.app.control("software-warning").expect("the warning shows").rect;
            assert!(!rect.intersects(warning), "{name}: {} at {rect:?} covers {warning:?}", tools[index]);
            // The card stands below the tools where the view has room for
            // both; where it has none, it stands as low as it can, on the
            // timeline, and reaches under the tools (D116 "Limits").
            let card = player.app.control("throw-result").expect("the card shows").rect;
            let timeline = player.app.control("throw-timeline").expect("the result has its timeline").whole;
            let lowest = timeline.top() - card.bottom() <= 2.0 * theme::SPACE_4;
            assert!(!rect.intersects(card) || lowest, "{name}: {} at {rect:?} covers {card:?}", tools[index]);
        }
        if hides {
            player.app.tap("card-hide").expect("just seen");
            player.settle();
            assert_eq!(rects(&player), with_card, "{name}: the card went and no tool moved");
            let show = player.app.control("card-show").expect("just seen");
            assert!(show.enabled, "{name}: the way back to the card is on");
            player.app.tap("card-show").expect("it is on");
            player.settle();
            assert!(player.app.is_visible("throw-result"), "{name}: the card is back");
            assert_eq!(rects(&player), with_card, "{name}: and no tool moved under the finger");
        }
    }
}
