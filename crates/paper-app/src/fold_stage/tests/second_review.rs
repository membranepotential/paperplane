//! The findings of the second review of the fold screen, each as a player
//! meets it.

use std::time::Instant;

use egui::Key;
use paper_fold::{Direction, Preset, Step, ViewFrom};
use paper_geom::DVec2;

use super::Player;
use super::folding::{H, W, aim_the_corner_fold, crease_the_centre};
use crate::fold_stage::shaping::angle_of;
use crate::fold_stage::{FoldTool, text};
use crate::plane::Origin;

const WHOLE: std::ops::RangeInclusive<f64> = 0.0..=180.0;

fn angles(player: &Player) -> Vec<(usize, f64)> {
    player.program().shape.hinges.iter().map(|hinge| (hinge.step, hinge.angle.degrees().round())).collect()
}

/// Finding 1: the Front Four with its wings at 60°, and the fold that
/// folds it in half made the other way. The wings came back level, and
/// the hint said "Removed 4 angles".
#[test]
fn turning_the_fold_in_half_keeps_the_wing_angle_and_says_nothing() {
    let mut player = Player::desktop(Origin::Preset(Preset::FrontFour));
    player.push("step-shape");
    player.slide("hinge-5", 60.0, WHOLE);
    assert_eq!(angles(&player), [(5, 60.0), (6, 60.0), (7, 90.0), (8, 90.0)]);
    player.push("step-fold");
    player.push("fold-step-5");
    player.push("step-turn");
    player.settle();
    assert_eq!(angles(&player), [(5, 60.0), (6, 60.0), (7, 90.0), (8, 90.0)]);
    assert_eq!(player.state().dropped, None);
    assert!(player.plane().flight_ready().is_ok());
}

/// Finding 2: with a line waiting, the right arrow at the last step
/// dropped the line, and the left arrow walked away from it. A walk that
/// goes nowhere does nothing, and no walk takes a waiting line elsewhere.
#[test]
fn the_arrow_keys_leave_a_waiting_line_where_it_is() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    let waiting = player.waiting().expect("the line waits");
    player.key(Key::ArrowRight);
    assert_eq!(player.waiting(), Some(waiting), "a walk to nowhere");
    player.key(Key::ArrowLeft);
    assert_eq!(player.waiting(), Some(waiting), "the line keeps its paper");
    assert_eq!(player.shown(), 1);
    let previous = player.app.control("fold-previous").expect("the walk buttons show");
    assert!(!previous.enabled, "Previous waits for the line too");

    player.push("fold-cancel");
    player.key(Key::ArrowLeft);
    assert_eq!(player.shown(), 0, "without a line the arrows walk");
}

/// The measure of a waiting line, in metres along its edge.
fn measure(player: &Player, end: usize) -> Option<f64> {
    let (draft, _) = player.waiting()?;
    draft.points().get(end)?.measure.map(|measure| measure.length)
}

/// A line at a measure, on step 4 of the Nakamura lock: the card shows.
fn a_measured_line() -> Player {
    let mut player = Player::preset_after(Preset::NakamuraLock, 4);
    player.tool(FoldTool::TwoPoints);
    player.click_at(player.at_place(DVec2::new(0.0, 0.13)));
    player.click_at(player.at_place(DVec2::new(W, 0.13)));
    player.app.advance(0.0);
    assert!(measure(&player, 0).is_some(), "{:?}", player.action());
    player
}

/// Finding 2, the card: a press on the slider of a measure did not give it
/// the arrow keys, which walked through the steps instead.
#[test]
fn a_pressed_measure_slider_keeps_the_arrow_keys() {
    let mut player = a_measured_line();
    let before = measure(&player, 0).expect("measured");
    let shown = player.shown();
    let rail = player.app.control("measure-0").expect("the card has room for the slider").rect;
    player.click_at(rail.center());
    let pressed = measure(&player, 0).expect("still measured");
    assert!((pressed - before).abs() > 1e-4, "the press moves the point");
    player.key(Key::ArrowRight);
    assert_eq!(player.shown(), shown, "no walk");
    let moved = measure(&player, 0).expect("the line still waits");
    assert!(moved != pressed, "the arrow moves the point along its edge");
    // Escape takes the keys from the slider; the next one cancels the line.
    player.key(Key::Escape);
    player.key(Key::Escape);
    assert_eq!(player.waiting(), None);
}

/// Finding 3: with no steps and the paper turned over, "Turn over" was
/// gone, and the paper stayed turned over.
#[test]
fn a_blank_sheet_turns_back_over() {
    // The dart's centre crease, its only step.
    let mut player = Player::preset_after(Preset::ClassicDart, 1);
    player.push("fold-turn-over");
    player.settle();
    player.push("fold-step-1");
    player.push("step-delete");
    player.settle();
    assert!(player.program().steps.is_empty());
    assert_eq!(player.state().side, ViewFrom::Below);
    player.push("fold-turn-over");
    player.settle();
    assert_eq!(player.state().side, ViewFrom::Above);
}

/// Finding 4: from below, the step list named the folds as seen from
/// above, and offered to make a fold the way it already looked.
#[test]
fn the_step_list_names_the_folds_as_seen_from_the_side_turned_up() {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    assert!(player.app.shows_text("Valley folds, both sides"));
    player.push("fold-turn-over");
    player.settle();
    assert!(player.app.shows_text(text::LIST_TURNED_OVER), "{:?}", player.app.texts());
    assert!(player.app.shows_text("Mountain folds, both sides"));
    assert!(!player.app.shows_text("Valley folds, both sides"));
    // The corner folds, which come up toward a player above, go away from
    // one below: the button makes them valley folds as this player sees.
    player.push("fold-step-3");
    assert!(player.app.shows_text("Make it a valley fold"), "{:?}", player.app.texts());
    player.push("step-turn");
    player.settle();
    let stored = |at: usize| match &player.program().steps[at] {
        Step::Fold { direction, .. } | Step::Tuck { direction, .. } => Some(*direction),
        Step::Crease(_) | Step::Reverse { .. } => None,
    };
    assert_eq!([stored(1), stored(2)], [Some(Direction::Mountain); 2], "stored as seen from above");
}

/// Finding 5: "Both sides alike" off was kept under the step number of the
/// wings. A step deleted before them gave the switch to other folds.
#[test]
fn both_sides_apart_go_with_their_folds() {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    player.push("link-6");
    assert!(player.app.control("hinge-7").is_some(), "the wings apart, both at 90°");
    player.push("step-fold");
    player.push("fold-step-1");
    player.push("step-delete");
    player.settle();
    player.push("step-shape");
    assert_eq!(angles(&player), [(5, 90.0), (6, 90.0)], "the wings, one step earlier");
    assert!(player.app.control("hinge-6").is_some(), "still apart: {:?}", player.app.texts());
    player.push("undo");
    player.app.advance(0.0);
    assert!(player.app.control("hinge-7").is_some(), "apart again at their old steps");
    player.push("redo");
    player.app.advance(0.0);
    assert!(player.app.control("hinge-6").is_some());
}

/// Finding 6: "Removed …" stayed in the hint line after the player set a
/// new mirror line, or added or removed a bend.
#[test]
fn the_message_about_a_removed_angle_ends_with_a_new_mirror_line() {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("fold-step-8");
    player.push("step-delete");
    player.settle();
    let dropped = player.state().dropped.expect("the wings and their bends went");
    assert!(player.app.shows_text(&text::dropped(dropped)));
    // The fold in half is shown last now: its line can be the mirror line.
    player.push("mirror-set");
    assert_eq!(player.state().dropped, None);
    assert!(!player.app.shows_text(&text::dropped(dropped)));
}

/// The same for a change of the shape.
#[test]
fn the_message_about_a_removed_angle_ends_with_the_next_change() {
    let mut player = Player::desktop(Origin::Preset(Preset::HeavyNosed));
    player.push("fold-step-6");
    player.push("step-turn");
    player.settle();
    let dropped = player.state().dropped.expect("the wings lost their angle");
    assert!(player.app.shows_text(&text::dropped(dropped)));
    player.push("step-shape");
    player.slide("hinge-9", 60.0, WHOLE);
    assert_eq!(angle_of(player.program(), 9).round(), 60.0);
    assert_eq!(player.state().dropped, None);
    player.push("step-fold");
    assert!(!player.app.shows_text(&text::dropped(dropped)));
}

/// Finding 7: the field of a measure took "50" but not "50 mm" or "50,5",
/// and said nothing.
#[test]
fn a_measure_reads_a_unit_and_a_decimal_comma() {
    let mut player = a_measured_line();
    player.type_into("measure-0-number", "50,5");
    assert!((measure(&player, 0).expect("measured") - 0.0505).abs() < 1e-9);
    player.type_into("measure-0-number", "60 mm");
    assert!((measure(&player, 0).expect("measured") - 0.060).abs() < 1e-9);
    player.type_into("measure-0-number", "abc");
    assert!((measure(&player, 0).expect("measured") - 0.060).abs() < 1e-9, "the distance stays");
    assert!(player.app.shows_text(&text::not_a_number("abc")), "{:?}", player.app.texts());
    player.type_into("measure-0-number", "70");
    assert!(!player.app.shows_text(&text::not_a_number("abc")), "the note goes with the next number");
}

/// Finding 10: with "Mirror" on, a fold on a packet that is not symmetric
/// was refused for "the marked place", a stretch of a crease. The screen
/// names the fold that has no mirror image, in the hint and in the list.
#[test]
fn a_fold_without_a_mirror_image_names_the_step_that_broke_symmetry() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(false);
    player.tool(FoldTool::PointToPoint);
    player.click_at(player.at(0.0, H));
    player.click_at(player.at(W / 2.0, H));
    player.push("fold-commit");
    player.settle();
    player.mirror(true);
    player.click_at(player.at(W, 0.0));
    player.click_at(player.at(W, H / 2.0));
    let hint = "Step 1 has no mirror image, so the paper is not symmetric. Fold its mirror image first, or switch \
                Mirror off to fold one side only.";
    assert!(player.app.shows_text(hint), "{:?}", player.app.texts());
    assert!(player.app.shows_text(&format!("Valley fold {}", text::NO_MIRROR_IMAGE)));
}

/// The time of a frame in which a slider of the Shape step moves, for the
/// record: The Champ and the classic dart, at rest and while the first
/// slider is dragged, with the questions each frame asks the engine
/// (`paper_fold::probe::calls`), which do not depend on the load of the
/// machine. Run with
/// `cargo test -p paper-app --lib -- --ignored --nocapture frame_times_of_a_slider`,
/// in a debug and a release build.
#[test]
#[ignore = "prints frame times; run alone, the numbers mean nothing under load"]
fn frame_times_of_a_slider() {
    use paper_fold::probe;

    for (name, preset) in [("The Champ", Preset::TheChamp), ("The dart", Preset::ClassicDart)] {
        let mut player = Player::desktop(Origin::Preset(preset));
        player.push("step-shape");
        player.app.advance(0.5);
        let first = player.state().insight.openings[0].steps[0];
        let rail = player.app.control(&format!("hinge-{first}")).expect("the slider shows").rect;
        let frames = 40;
        let (start, asked) = (Instant::now(), probe::calls());
        for _ in 0..frames {
            player.app.advance(0.016);
        }
        let at_rest = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
        let asked_at_rest = (probe::calls() - asked) as f64 / f64::from(frames);
        player.down(rail.center());
        let (start, asked) = (Instant::now(), probe::calls());
        for frame in 0..frames {
            // Back and forth over a fifth of the rail, a step of some degrees.
            let share = (frame % 10) as f32 / 10.0 - 0.5;
            player.to(rail.center() + egui::vec2(share * rail.width() / 5.0, 0.0));
        }
        let moving = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
        let asked_moving = (probe::calls() - asked) as f64 / f64::from(frames);
        player.up(rail.center());
        println!(
            "{name}: {at_rest:.2} ms and {asked_at_rest:.1} questions per frame at rest, \
             {moving:.2} ms and {asked_moving:.1} questions per frame while a slider moves"
        );
    }
}

/// Pictures of what the second review changed, for a person to look at:
/// the dart turned over, a fold refused for a fold without a mirror image,
/// and a measure that could not read what was typed. Run with
/// `PAPERPLANE_FOLD_PICTURES=/some/folder cargo test -p paper-app --lib second_review::pictures -- --ignored`.
#[test]
#[ignore = "writes pictures for a person to look at"]
fn pictures() {
    use super::pictures::save;

    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("fold-turn-over");
    player.settle();
    player.push("fold-step-3");
    player.app.advance(0.5);
    save(&mut player, "second-review-1-turned-over");

    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(false);
    player.tool(FoldTool::PointToPoint);
    player.click_at(player.at(0.0, H));
    player.click_at(player.at(W / 2.0, H));
    player.push("fold-commit");
    player.settle();
    player.mirror(true);
    player.click_at(player.at(W, 0.0));
    player.click_at(player.at(W, H / 2.0));
    player.app.advance(0.5);
    save(&mut player, "second-review-2-no-mirror-image");

    let mut player = a_measured_line();
    player.type_into("measure-0-number", "abc");
    player.app.advance(0.5);
    save(&mut player, "second-review-3-no-number");
}
