//! The narrow layout with a finger: everything the desktop does, with the
//! tools in lists, the panels in the sheet and undo in the top bar.

use egui::{Key, Modifiers, Rect};
use paper_fold::{FoldError, Preset, build};
use paper_geom::{DVec2, DVec3};

use super::folding::{H, HALF, W, aim_the_corner_fold, crease_the_centre, fold_the_dart, shape_the_dart};
use super::{Device, Player, frame_shift, same_panels};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::{Draft, Pick};
use crate::fold_stage::{Action, FoldTool, Kind, text};
use crate::plane::Origin;
use crate::ui::room::FOR_A_FINGER;
use crate::ui::text::fold_error;
use crate::ui::theme;

/// The smallest target a finger hits (D18 "Touch"), in points.
const FINGER: f32 = 44.0;

/// The dart, folded and shaped on a phone with one finger: the tools from
/// their lists, the folds by dragging on the paper, the sliders in the
/// sheet. It is the preset's dart.
#[test]
fn a_finger_folds_and_shapes_the_classic_dart_on_a_phone() {
    let preset = super::dart_with_bent_corners();
    let mut player = Player::phone(Origin::BlankSheet);
    assert!(player.app.control("tool-menu").is_some(), "the tools are a list on a phone");
    assert!(player.app.control("tool-edge-to-edge").is_none());
    fold_the_dart(&mut player);
    assert_eq!(player.program().steps.len(), 8);
    let theirs = crate::plane::Plane::new(Origin::Preset(Preset::ClassicDart));
    same_panels(player.plane().flat().expect("lies flat"), theirs.flat().expect("lies flat"), DVec3::ZERO, 1e-9)
        .expect("the same packet");

    shape_the_dart(&mut player);
    let (mine, theirs) = (build(player.program()).expect("shapes"), build(&preset).expect("shapes"));
    same_panels(&mine, &theirs, frame_shift(&mine, &theirs), 4e-6).expect("the same plane");

    // Undo is in the top bar, and takes the bend pair away as one.
    let bar = player.app.core().layout().expect("a frame ran").top_bar;
    let undo = player.app.control("undo").expect("undo shows on a phone").rect;
    assert!(bar.contains_rect(undo), "undo is in the top bar: {undo:?} in {bar:?}");
    player.push("undo");
    player.push("undo");
    assert!(player.program().shape.bends.is_empty());
}

/// Weakness row 115: a finger does not rest on a button, so the tip of an
/// off button never shows on a phone. A tap on one says its reason in the
/// hint line instead, in the Fold and the Shape step, until the next press.
#[test]
fn a_tap_on_an_off_button_says_why_it_is_off() {
    let mut player = Player::phone(Origin::BlankSheet);
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    assert!(!player.can_press("fold-nearest"), "the line folds as it is");
    tap(&mut player, "fold-nearest");
    assert!(player.hint_says(text::NEAREST_NOT_NEEDED), "{:?}", player.hint_line());
    player.click_at(player.view().center());
    assert!(!player.hint_says(text::NEAREST_NOT_NEEDED), "the next press takes it away");

    let mut player = Player::phone(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    player.push("bend-add");
    player.app.advance(0.5);
    player.click_at(player.at(0.04, 0.0));
    player.click_at(player.at(0.0, 0.015));
    assert!(!player.can_press("fold-flaps"), "one choice of flaps: {:?}", player.hint_line());
    tap(&mut player, "fold-flaps");
    assert!(player.hint_line().iter().any(|line| line == text::ONE_FLAP), "{:?}", player.hint_line());
}

/// A tap on the button `name`, also while it is off, and the frame after
/// it that the tap asks for: the reason of an off button shows from then.
fn tap(player: &mut Player, name: &str) {
    player.click_at(player.app.control(name).expect("the button shows").rect.center());
    player.app.advance(0.0);
}

/// Review R34: a tap on the grey button of a refused line leaves the
/// refusal's reason in the hint line, in the Fold and the Shape step.
#[test]
fn a_tap_on_the_grey_button_of_a_refused_line_keeps_the_reason() {
    let mut player = Player::phone(Origin::BlankSheet);
    player.tool(FoldTool::TwoPoints);
    player.click_at(player.at(0.0, 0.0));
    player.click_at(player.at(W, 0.0));
    let reason = fold_error(&FoldError::LineMissesPaper);
    let shows_reason = |player: &Player| player.app.texts().iter().any(|text| text.text.starts_with(reason));
    assert!(shows_reason(&player), "{:?}", player.hint_line());
    assert!(!player.can_press("fold-commit"));
    tap(&mut player, "fold-commit");
    assert!(shows_reason(&player), "the reason stays: {:?}", player.hint_line());

    let mut player = Player::phone(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    player.push("bend-add");
    player.app.advance(0.5);
    player.click_at(player.at(0.0, 0.0));
    player.click_at(player.at(0.04, 0.0));
    let refused = player.hint_line();
    assert!(!player.can_press("bend-commit"), "a line along an edge does not bend: {refused:?}");
    tap(&mut player, "bend-commit");
    assert_eq!(player.hint_line(), refused, "the reason stays");
    assert!(!player.hint_line().iter().any(|line| line == text::BEND_NEEDS_A_LINE));
}

/// Review R34: the reason of a grey button shows only while the button is
/// still off for it, and a key or a step change ends it.
#[test]
fn the_reason_of_a_grey_button_ends_when_it_is_no_longer_true() {
    // While a list is open, the other buttons are off with the reason
    // that the list is open; a press on one closes the list, and with it
    // the reason.
    let mut player = Player::phone(Origin::BlankSheet);
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    player.push("fold-move");
    assert!(matches!(player.action(), Action::Choosing(_)), "the list is open: {:?}", player.action());
    tap(&mut player, "fold-mirror");
    assert!(!matches!(player.action(), Action::Choosing(_)), "the list is closed");
    assert!(!player.hint_line().iter().any(|line| line == text::LIST_OPEN), "{:?}", player.hint_line());

    let says = |player: &Player| player.hint_says(text::NEAREST_NOT_NEEDED);
    for end in ["Escape", "undo", "a step change"] {
        let mut player = Player::phone(Origin::BlankSheet);
        crease_the_centre(&mut player);
        aim_the_corner_fold(&mut player);
        tap(&mut player, "fold-nearest");
        assert!(says(&player), "{end}: {:?}", player.hint_line());
        match end {
            "Escape" => player.key(Key::Escape),
            "undo" => player.key_with(Modifiers::COMMAND, Key::Z),
            _ => {
                player.push("step-shape");
                player.push("step-fold");
            }
        }
        assert!(!says(&player), "{end} ends the reason: {:?}", player.hint_line());
    }
}

/// What a finger presses is at least 44 points high and wide.
#[test]
fn the_controls_of_a_phone_are_large_enough_for_a_finger() {
    let mut player = Player::phone(Origin::BlankSheet);
    let large = |player: &Player, name: &str| {
        let rect = player.app.control(name).unwrap_or_else(|| panic!("{name} shows")).rect;
        assert!(rect.width() >= FINGER - 0.5 && rect.height() >= FINGER - 0.5, "{name} is {:?}", rect.size());
    };
    for name in ["tool-menu", "kind-menu", "fold-mirror", "undo", "redo"] {
        large(&player, name);
    }
    player.push("tool-menu");
    for choice in 0..4 {
        large(&player, &format!("tool-choice-{choice}"));
    }
    player.push("tool-choice-0");
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    for name in ["fold-commit", "fold-cancel", "fold-flip"] {
        large(&player, name);
    }
    player.push("fold-commit");
    player.settle();
    player.push("tab-steps");
    player.app.advance(0.5);
    for name in ["fold-previous", "fold-next", "fold-step-0", "fold-step-3", "step-delete", "step-turn"] {
        large(&player, name);
    }
}

/// A finger takes a point within 20 points, a mouse within 12 (D18).
#[test]
fn a_finger_snaps_to_a_point_from_farther_away_than_a_mouse() {
    let beside = egui::vec2(16.0, 0.0);
    for (mut player, takes) in [(Player::phone(Origin::BlankSheet), true), (Player::desktop(Origin::BlankSheet), false)]
    {
        let metrics = player.app.core().layout().expect("a frame ran").metrics;
        assert_eq!(metrics.touch, player.device == Device::Finger);
        player.tool(FoldTool::PointToPoint);
        let corner = player.at(0.0, H) - beside;
        player.down(corner);
        let dragging = matches!(player.action(), Action::Line(Gesture::Dragging { .. }));
        assert_eq!(dragging, takes, "16 points beside a corner, with a {:?}", player.device);
        player.up(corner);
    }
}

/// While a finger drags a point, the view belongs to the fold: the camera
/// does not turn. Beside the paper, a drag turns the camera.
#[test]
fn a_drag_on_a_point_folds_and_a_drag_beside_the_paper_turns_the_view() {
    let mut player = Player::phone(Origin::BlankSheet);
    player.tool(FoldTool::PointToPoint);
    player.kind(Kind::Valley);
    let before = player.app.camera().expect("a frame ran");
    player.drag(player.at(0.0, H), player.at(HALF, H));
    assert_eq!(player.app.camera().expect("a frame ran"), before, "the camera stays while a point is dragged");
    assert!(matches!(player.action(), Action::Line(Gesture::Proposed { .. })), "{:?}", player.action());

    let view = player.view();
    let empty = view.left_top() + egui::vec2(20.0, 20.0);
    player.drag(empty, empty + egui::vec2(60.0, 0.0));
    assert_ne!(player.app.camera().expect("a frame ran"), before, "a drag beside the paper turns the view");
    assert!(matches!(player.action(), Action::Line(Gesture::Proposed { .. })), "and the line still waits");
}

/// The button that makes the thing shown is in sight without scrolling, on
/// a phone held upright, on the smallest screen (D111), and on a phone on
/// its side.
#[test]
fn the_main_button_of_each_state_shows_without_scrolling() {
    for (width, height) in PHONES {
        let mut player = Player::phone_of(Origin::BlankSheet, width, height);
        let window = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
        let in_sight = |player: &Player, name: &str| {
            let control = player.app.control(name).unwrap_or_else(|| panic!("{name} shows at {width}×{height}"));
            let view = player.app.core().layout().expect("a frame ran").view;
            assert!(window.contains_rect(control.rect), "{name} at {width}×{height}: {:?}", control.rect);
            assert!(view.contains_rect(control.rect), "{name} lies whole in the view at {width}×{height}");
        };
        crease_the_centre(&mut player);
        aim_the_corner_fold(&mut player);
        in_sight(&player, "fold-commit");
        player.push("fold-commit");
        player.settle();
        assert_eq!(player.program().steps.len(), 3, "at {width}×{height}");

        player.push("step-shape");
        in_sight(&player, "bend-add");
        player.push("bend-add");
        player.app.advance(0.5);
        player.click_at(player.at(0.04, 0.0));
        player.click_at(player.at(0.0, 0.015));
        in_sight(&player, "bend-commit");
    }
}

/// The card with the reason of a refusal lies beside the paper where the
/// view has room. Where it has none, the hint line says the whole reason
/// and no card shows; and where the hint line is too short as well, the
/// card lies at the edge of the view and leaves the middle of the paper in
/// sight.
#[test]
fn the_reason_of_a_refusal_hides_as_little_paper_as_the_view_allows() {
    // The share of the paper the card may hide. A phone on its side has a
    // view of 280 by 210 points and a hint line too short for this reason:
    // the card of 240 by 104 points cannot lie beside the paper there.
    let [phone, smallest, on_its_side] = PHONES;
    // Without the bar the narrowest phone gives the paper more room, and the
    // card finds no side beside it: a limit of D116, 0.15 before.
    for ((width, height), allowed) in [(phone, 0.0), (smallest, 0.55), (on_its_side, 0.45)] {
        let mut player = Player::phone_of(Origin::BlankSheet, width, height);
        player.tool(FoldTool::TwoPoints);
        player.kind(Kind::Valley);
        player.click_at(player.at(0.0, 0.0));
        player.click_at(player.at(HALF, H));
        assert!(player.draws_a_problem(), "the refused line is red at {width}×{height}");
        let view = player.view();
        let whole = "Switch Mirror off to fold one side only.";
        let reasons: Vec<_> =
            player.app.texts().iter().filter(|text| text.text.starts_with("The mirror image")).cloned().collect();
        let hint = player.hint_place();
        let in_hint = reasons.iter().any(|text| hint.contains(text.pos) && text.text.ends_with(whole));
        let Some(reason) = reasons.iter().find(|text| view.contains(text.pos) && !hint.contains(text.pos)) else {
            assert!(in_hint, "with no card, the hint line says it all at {width}×{height}: {reasons:?}");
            continue;
        };
        let surfaces = player.app.core().controls().surfaces().to_vec();
        let card = surfaces.into_iter().find(|surface| surface.contains(reason.pos)).expect("the reason is in a card");
        assert!(view.contains_rect(card), "the card lies in the view at {width}×{height}: {card:?} in {view:?}");
        let paper = Rect::from_points(&[player.at(0.0, 0.0), player.at(W, 0.0), player.at(W, H), player.at(0.0, H)]);
        let hidden = card.intersect(paper);
        let share = if hidden.is_positive() { hidden.area() / paper.area() } else { 0.0 };
        assert!(
            share <= allowed,
            "the card hides {share:.2} of the paper at {width}×{height}: {card:?} over {paper:?}"
        );
        // On the narrowest phone the card covers the middle too (D116 "Limits").
        let middle_shows = !card.contains(paper.center()) || (width, height) == smallest;
        assert!(middle_shows, "the middle of the paper shows at {width}×{height}: {card:?} over {paper:?}");
    }
}

/// The sizes of the phones the screen is laid out for: upright, the
/// smallest screen with the sheet pulled up (D111), and on its side.
const PHONES: [(f32, f32); 3] =
    [(390.0, 844.0), (FOR_A_FINGER.narrowest().x, FOR_A_FINGER.narrowest().y), (844.0, 390.0)];

/// Every control drawn in the last frame lies in the window and is large
/// enough for a finger. A control that its panel cuts while the panel
/// scrolls is drawn in part: it counts if the part is at an edge of a
/// paper surface, where the player scrolls it into sight.
fn every_control_fits_a_finger(player: &Player, state: &str, (width, height): (f32, f32)) -> Vec<String> {
    let window = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let registry = player.app.core().controls();
    let cut_by_its_panel = |rect: Rect| {
        registry.surfaces().iter().any(|surface| {
            // A panel scrolls inside its padding.
            let at_edge = |a: f32, b: f32| (a - b).abs() <= theme::SPACE_4 + 1.0;
            surface.intersects(rect)
                && (at_edge(rect.bottom(), surface.bottom())
                    || at_edge(rect.top(), surface.top())
                    || at_edge(rect.right(), surface.right())
                    || at_edge(rect.left(), surface.left()))
        })
    };
    let mut wrong = Vec::new();
    // A place with a name only, such as the hint's, is no target.
    for (id, control) in registry.iter().filter(|(_, control)| control.pressed) {
        let rect = control.rect;
        let size = format!("{:.0}x{:.0} at {:.0},{:.0}", rect.width(), rect.height(), rect.left(), rect.top());
        if !window.expand(0.5).contains_rect(rect) {
            wrong.push(format!("{width}x{height} {state}: {id} leaves the window ({size})"));
        } else if (rect.width() < FINGER - 0.5 || rect.height() < FINGER - 0.5) && !cut_by_its_panel(rect) {
            wrong.push(format!("{width}x{height} {state}: {id} is too small ({size})"));
        }
    }
    wrong
}

/// Brings the panels into sight: on a narrow phone they are in the sheet,
/// on a phone on its side they lie beside the view.
fn open_the_panels(player: &mut Player) {
    if player.app.control("tab-steps").is_some() && !player.app.core().sheet_open() {
        player.push("tab-steps");
        player.app.advance(0.5);
    }
}

/// Part 4 of the review: every control of the Fold and Shape steps, in
/// every state they have, lies inside the window of a phone and is at
/// least 44 points high and wide.
#[test]
fn every_control_of_every_state_fits_a_finger_on_three_phones() {
    let mut wrong = Vec::new();
    for size in PHONES {
        let mut check = |player: &Player, state: &str| wrong.extend(every_control_fits_a_finger(player, state, size));
        let mut player = Player::phone_of(Origin::BlankSheet, size.0, size.1);
        check(&player, "a blank sheet");
        // A phone on its side has room for the tools in a row.
        if player.app.control("tool-menu").is_some() {
            player.push("tool-menu");
            check(&player, "the list of tools");
            player.push("tool-choice-0");
            player.push("kind-menu");
            check(&player, "the list of kinds");
            player.push("kind-choice-0");
        }

        // A line that is refused, and its reason.
        player.tool(FoldTool::TwoPoints);
        player.kind(Kind::Valley);
        player.click_at(player.at(0.0, 0.0));
        player.click_at(player.at(HALF, H));
        check(&player, "a refused line");
        player.push("fold-cancel");

        // A line that waits, and the question about later steps.
        crease_the_centre(&mut player);
        aim_the_corner_fold(&mut player);
        check(&player, "a line that waits");
        // What the line needs shows whole, not scrolled out of the row.
        for name in ["fold-commit", "fold-cancel", "fold-flip", "fold-move"] {
            assert!(player.app.control(name).is_some(), "{name} shows at {size:?}");
        }
        player.push("fold-move");
        check(&player, "the list of moves");
        player.push("fold-move");
        player.push("fold-commit");
        player.settle();
        open_the_panels(&mut player);
        check(&player, "the steps, one chosen");
        player.push("fold-step-1");
        player.close_the_sheet();
        aim_the_corner_fold(&mut player);
        player.push("fold-commit");
        assert!(matches!(player.action(), Action::Confirming { .. }), "{:?}", player.action());
        check(&player, "the question about later steps");
        player.push("fold-discard-confirm");
        player.settle();

        // A point at a measure, with the card to type it.
        player.tool(FoldTool::TwoPoints);
        player.kind(Kind::Crease);
        player.click_at(player.at(0.0, 0.05));
        player.click_at(player.at(W, 0.05));
        player.app.advance(0.0);
        // Every phone the program shows its screens on has room for the
        // card below the rows (D111): no card lies over the rows (D88,
        // finding 1 of the review R19).
        assert!(player.app.is_visible("measure-0-number"), "{size:?}: {:?}", player.action());
        check(&player, "a line through measured points");
        player.push("fold-cancel");

        // Several flaps under the line: the list of flaps.
        // The lock of the Nakamura lock. A finger has no key that keeps a
        // free line from the points near it, so the line is laid here.
        let mut lock = Preset::NakamuraLock.program();
        lock.truncate_steps(7);
        let mut player = Player::phone_of(Origin::BlankSheet, size.0, size.1);
        player.open(lock);
        if player.state().mirror {
            player.push("fold-mirror");
        }
        player.kind(Kind::Valley);
        let draft = Draft::Free { from: DVec2::new(0.15, 0.1093), to: DVec2::new(0.06, 0.1093) };
        player.app.core_mut().app_mut().fold.action = Action::Line(Gesture::Proposed { draft, pick: Pick::default() });
        player.app.advance(0.0);
        check(&player, "a line under several flaps");
        for name in ["fold-commit", "fold-cancel", "fold-flip", "fold-move"] {
            assert!(player.app.control(name).is_some(), "{name} shows at {size:?}");
        }
        player.push("fold-move");
        check(&player, "the list of moves");
        player.push("fold-move");
        assert!(player.can_press("fold-flaps"), "{size:?}: {:?}", player.action());
        player.push("fold-flaps");
        check(&player, "the list of flaps");
        player.push("flap-choice-0");
        player.push("fold-cancel");

        // The Shape step: the sliders, a bend line, a bend.
        let mut player = Player::phone_of(Origin::Preset(Preset::ClassicDart), size.0, size.1);
        player.push("step-shape");
        player.app.advance(0.5);
        check(&player, "the Shape step");
        open_the_panels(&mut player);
        check(&player, "the sliders of the Shape step");
        player.close_the_sheet();
        player.push("bend-add");
        player.app.advance(0.5);
        check(&player, "the bend view");
        player.click_at(player.at(0.08, 0.0));
        player.click_at(player.at(0.0, 0.03));
        check(&player, "a bend line that waits or is refused");
    }
    assert!(wrong.is_empty(), "{} controls:\n{}", wrong.len(), wrong.join("\n"));
}
