//! The findings of the review of the fold screen, each as a player meets
//! it: wrong results, keys and presses that went astray, and work that was
//! repeated in every frame.

use std::time::Instant;

use egui::{Key, Modifiers};
use paper_fold::{Direction, FlapChoice, LineSpec, PaperPoint, Preset, Step, fold_step, preview_step, probe};
use paper_geom::DVec2;

use super::folding::{H, HALF, W, aim_the_corner_fold, crease_the_centre, fold_the_corners};
use super::{Player, same_packet};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::{FlapPick, FlapRun, Move};
use crate::fold_stage::steps::Held;
use crate::fold_stage::{Action, FoldTool, Kind, Menu, text};
use crate::plane::Origin;

fn valley(line: LineSpec) -> Step {
    Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All }
}

fn through(from: (f64, f64), to: (f64, f64)) -> LineSpec {
    LineSpec::Through(PaperPoint(DVec2::new(from.0, from.1)), PaperPoint(DVec2::new(to.0, to.1)))
}

impl Player {
    /// A preset folded as far as its first `steps` steps, in the Fold step.
    pub(super) fn preset_after(preset: Preset, steps: usize) -> Player {
        let mut program = preset.program();
        program.truncate_steps(steps);
        let mut player = Player::desktop(Origin::BlankSheet);
        player.open(program);
        player
    }

    pub(super) fn mirror(&mut self, on: bool) {
        if self.state().mirror != on {
            self.push("fold-mirror");
        }
        assert_eq!(self.state().mirror, on);
    }

    /// The line that waits for its button.
    pub(super) fn waiting(&self) -> Option<(crate::fold_stage::propose::Draft, FlapPick)> {
        match self.action() {
            Action::Line(Gesture::Proposed { draft, pick }) => Some((*draft, pick.flaps)),
            _ => None,
        }
    }

    /// Chooses what the line that waits does, in the list of moves.
    /// Refused if the list greys the move out, with what it says.
    pub(super) fn choose_move(&mut self, how: Move) -> Result<(), String> {
        if self.app.control("move-choice-0").is_none() {
            self.push("fold-move");
        }
        let index = Move::ALL.iter().position(|&this| this == how).expect("every move is listed");
        let name = format!("move-choice-{index}");
        match self.app.control(&name) {
            Some(control) if control.enabled => self.push(&name),
            _ => {
                let shown: Vec<String> = self.app.texts().iter().map(|text| text.text.clone()).collect();
                return Err(format!("the list does not offer {how:?}: {shown:?}"));
            }
        }
        match self.action() {
            Action::Line(Gesture::Proposed { pick, .. }) if pick.how == how => Ok(()),
            other => Err(format!("the line does not make {how:?}: {other:?}")),
        }
    }

    /// Chooses the flaps the line that waits moves. On a phone the button of
    /// the flaps lies in the list of moves.
    pub(super) fn choose_flaps(&mut self, run: FlapRun) {
        for row in 0.. {
            if self.app.control("fold-flaps").is_none() {
                self.push("fold-move");
            }
            self.push("fold-flaps");
            assert!(matches!(self.action(), Action::Choosing(Menu::Flaps(_))), "the list is open");
            let name = format!("flap-choice-{row}");
            assert!(self.app.control(&name).is_some(), "the list offers {run:?}");
            self.push(&name);
            if self.waiting().is_some_and(|(_, flaps)| flaps == FlapPick::Run(run)) {
                return;
            }
        }
    }
}

/// Finding 2: a fold made at an earlier step, or a step deleted, left bends
/// on paper that was gone, and the plane could not be shaped. The shape
/// keeps what still means the same paper, and the player is told what went.
#[test]
fn a_fold_at_an_earlier_step_leaves_a_plane_that_shapes_and_says_what_went() {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    assert_eq!(player.program().shape.bends.len(), 2);
    // Back to the paper after the first corner folds, and fold the second
    // pair of edges again: the later steps go.
    player.push("fold-step-3");
    player.tool(FoldTool::EdgeToEdge);
    player.drag(player.between((HALF, H), (0.0, 0.192)), player.between((HALF, 0.0), (HALF, 0.1)));
    player.push("fold-commit");
    player.push("fold-discard-confirm");
    player.settle();
    assert_eq!(player.program().steps.len(), 5);
    assert!(player.plane().flight_ready().is_ok(), "the plane shapes: {:?}", player.plane().flight_ready().err());
    // The keel and the wings are gone, and their angles with them. One of
    // the two bends chose the lower wing of the plane folded in half, which
    // is no more: the pair goes together. The player reads it as the Shape
    // step showed it: one slider of the wings, one pair of bends.
    let dropped = player.state().dropped.expect("the player is told");
    assert_eq!((dropped.angles, dropped.bends), (1, 1));
    assert!(player.program().shape.bends.is_empty());
    assert!(player.app.shows_text(&text::dropped(dropped)), "in the hint line: {:?}", player.app.texts());

    // The same after a step is deleted.
    for row in [1, 3, 5, 6, 8] {
        let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
        player.push(&format!("fold-step-{row}"));
        player.push("step-delete");
        let folds = player.plane().fold_failure().is_none();
        assert!(
            !folds || player.plane().flight_ready().is_ok(),
            "row {row}: {:?}",
            player.plane().flight_ready().err()
        );
    }
}

/// Finding 3: "Make it a mountain fold" on a mirrored pair turned both
/// folds and left a plane that no longer folded. The pair is made again
/// through the engine, and the button shows only where that works.
#[test]
fn a_fold_is_turned_only_where_the_plane_still_folds() {
    for preset in [Preset::ClassicDart, Preset::TheBasic, Preset::NakamuraLock] {
        let mut player = Player::desktop(Origin::Preset(preset));
        let rows: Vec<usize> = player.state().insight.entries.iter().map(|entry| entry.steps.end).collect();
        let mut turned = 0;
        for row in rows {
            player.push(&format!("fold-step-{row}"));
            if player.app.control("step-turn").is_none() {
                continue;
            }
            let before = player.program().clone();
            player.push("step-turn");
            player.settle();
            assert_ne!(*player.program(), before, "{preset:?} row {row}: the fold is turned");
            assert!(
                player.plane().fold_failure().is_none(),
                "{preset:?} row {row}: {:?}",
                player.plane().fold_failure()
            );
            turned += 1;
            player.push("undo");
            assert_eq!(*player.program(), before);
        }
        assert!(turned > 0, "{preset:?}: some fold can be turned");
    }
}

/// Finding 4: the lock of the Nakamura lock folds the small tip that lies
/// under the two corner flaps. The list of flaps offers it, and the fold
/// made with it is the preset's.
#[test]
fn one_flap_inside_the_stack_is_chosen_from_the_list() {
    let preset = Preset::NakamuraLock.program();
    let mut player = Player::preset_after(Preset::NakamuraLock, 7);
    player.mirror(false);
    player.tool(FoldTool::Free);
    player.kind(Kind::Valley);
    let before = player.packet().clone();
    // The lock line lies level, 109.3 mm above the bottom edge.
    player.drag(player.at_place(DVec2::new(0.15, 0.1093)), player.at_place(DVec2::new(0.06, 0.1093)));
    assert!(player.app.control("fold-flaps").is_some(), "several flaps lie there: {:?}", player.action());
    player.choose_flaps(FlapRun { first: 1, count: 1 });
    player.push("fold-commit");
    player.settle();
    let Some(Step::Fold { flaps, .. }) = player.program().steps.get(7) else { panic!("a fold is made") };
    assert_eq!(*flaps, FlapChoice::Only(vec![1]));
    let wanted = fold_step(&before, &preset.steps[7]).expect("the preset's lock");
    same_packet(player.packet(), &wanted, 2e-4).expect("the lock of the preset");
}

/// Finding 5: where the edge of a flap lies on a crease, "Edge to edge"
/// took the long edge and never the piece of the crease under it. Step 4 of
/// Suzanne folds the top down through the crossing of the two creases: the
/// piece of a crease above the crossing is laid on the piece below it.
#[test]
fn an_edge_under_another_is_reached_and_folds_the_step_of_the_preset() {
    let preset = Preset::Suzanne.program();
    let mut player = Player::preset_after(Preset::Suzanne, 4);
    player.tool(FoldTool::EdgeToEdge);
    player.kind(Kind::Valley);
    let before = player.packet().clone();
    let place = |x: f64, y: f64| player.at_place(DVec2::new(x, y));
    // On the right crease, 30 mm above and 50 mm below the crossing at
    // (105, 192): the edge of the folded flap lies on the piece above.
    let (above, below) = (place(0.105 + 0.0212, 0.192 + 0.0212), place(0.105 + 0.0354, 0.192 - 0.0354));
    player.drag(above, below);
    assert!(player.app.control("fold-commit").is_some(), "{:?} {:?}", player.action(), player.app.texts());
    player.push("fold-commit");
    player.settle();
    let wanted = fold_step(&before, &preset.steps[4]).expect("it folds");
    same_packet(player.packet(), &wanted, 1e-6).expect("step 4 of the preset");
}

/// Finding 6: the readout counted the longest chain of facets that overlap
/// in pairs, which is more than lie on each other at any one place. And in
/// the Fold step the size is that of the paper shown.
#[test]
fn the_readouts_describe_the_paper_shown() {
    let mut player = Player::desktop(Origin::Preset(Preset::NakamuraLock));
    let thickest = player.packet().thickest_place().layers;
    assert_eq!(thickest, 24, "not the 28 of the longest chain");
    assert_eq!(player.state().sight.layers, thickest);
    assert!(player.app.shows_text("24") && player.app.shows_text("2.4 mm"), "{:?}", player.app.texts());
    player.push("fold-step-0");
    assert!(player.app.shows_text("297 mm") && player.app.shows_text("210 mm"), "the sheet: {:?}", player.app.texts());
    assert_eq!(player.state().sight.layers, 1);
    // After the roof is folded down the paper is 192 mm long.
    player.push("fold-step-4");
    assert!(player.app.shows_text("192 mm"), "{:?}", player.app.texts());
}

/// Finding 7: a point picked on a folded packet is the point of the layer
/// the player sees. So the line of the step stays where it was drawn when
/// an earlier step that moved only hidden paper is deleted.
#[test]
fn a_line_through_picked_points_stays_when_hidden_paper_is_unfolded() {
    // The bottom strip is folded up, then the top half down over it: the
    // corners of the strip lie under the top half.
    let strip = valley(through((W, 0.03), (0.0, 0.03)));
    let half = valley(through((0.0, H / 2.0), (W, H / 2.0)));
    let mut program = Preset::ClassicDart.program();
    program.truncate_steps(0);
    let mut player = Player::desktop(Origin::BlankSheet);
    for step in [strip, half] {
        let mut longer = player.program().clone();
        longer.steps.push(step);
        longer.shape = program.shape.clone();
        player.open(longer);
    }
    assert!(player.plane().fold_failure().is_none(), "{:?}", player.plane().fold_failure());
    player.mirror(false);
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Valley);
    // A corner of the hidden strip, and the end of the fold across.
    let hidden_corner = player.packet().locate(PaperPoint(DVec2::ZERO)).expect("on the sheet");
    let top_there = player.packet().layers_at(hidden_corner, paper_fold::ViewFrom::Above)[0].point;
    assert!(top_there.0.distance(DVec2::ZERO) > 0.1, "the top half covers the corner: {top_there:?}");
    player.click_at(player.at_place(hidden_corner));
    player.click_at(player.at(W, H / 2.0));
    player.push("fold-commit");
    player.settle();
    let Some(Step::Fold { line: LineSpec::Through(from, _), .. }) = player.program().steps.get(2).cloned() else {
        panic!("a fold through two points: {:?}", player.program().steps)
    };
    assert!(from.0.distance(top_there.0) < 1e-9, "the point of the paper on top: {from:?}");

    let line_of = |player: &Player, step: usize| {
        let packet = player.plane().packet_after(step);
        preview_step(packet, &player.program().steps[step]).expect("it folds").line.line
    };
    let drawn = line_of(&player, 2);
    player.push("fold-step-1");
    player.push("step-delete");
    assert_eq!(player.program().steps.len(), 2);
    let after = line_of(&player, 1);
    let apart = (0..=1).map(|at| after.signed_distance(drawn.at(0.1 * f64::from(at))).abs()).fold(0.0, f64::max);
    assert!(apart < 1e-9, "the line lies where it was drawn: {apart} m off");
}

/// Finding 8: behind the question about later steps the keys walked
/// through the steps and undid edits. They answer the question and do
/// nothing else.
#[test]
fn the_keys_answer_the_question_and_do_nothing_behind_it() {
    let ask = || {
        let mut player = Player::desktop(Origin::BlankSheet);
        crease_the_centre(&mut player);
        fold_the_corners(&mut player);
        player.push("fold-step-1");
        aim_the_corner_fold(&mut player);
        player.push("fold-commit");
        assert!(matches!(player.action(), Action::Confirming { .. }));
        player
    };
    let mut player = ask();
    let before = (player.program().clone(), player.shown());
    player.key(Key::ArrowLeft);
    player.key(Key::ArrowRight);
    player.key_with(Modifiers::COMMAND, Key::Z);
    assert_eq!((player.program().clone(), player.shown()), before, "no key acts behind the question");
    assert!(matches!(player.action(), Action::Confirming { .. }), "{:?}", player.action());
    player.key(Key::Escape);
    assert!(player.waiting().is_some(), "Escape keeps the steps, and the line waits again: {:?}", player.action());
    assert_eq!(player.program().steps.len(), 3);

    let mut player = ask();
    player.key(Key::Enter);
    player.settle();
    assert_eq!(*player.action(), Action::default(), "Enter folds");
    assert_eq!((player.program().steps.len(), player.shown()), (3, 3));
}

/// Finding 9: for the 0.4 s after "Fold" a second click landed on the tool
/// that took the button's place, and a drag begun on a point turned the
/// view. The tools take no press while the paper turns, and show it; a
/// press on the paper is taken at once.
#[test]
fn a_second_click_after_fold_hits_nothing_and_a_drag_on_the_paper_is_taken() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    let commit = player.app.control("fold-commit").expect("the line waits").rect.center();
    player.click_at(commit);
    player.app.advance(0.05);
    assert_eq!(player.program().steps.len(), 3);
    assert!(player.state().turning.is_some(), "the paper turns");
    let tools = [FoldTool::PointToPoint, FoldTool::EdgeToEdge, FoldTool::TwoPoints, FoldTool::Free];
    for tool in tools {
        let control = player.app.control(tool.test_id().as_str()).expect("the tools show");
        assert!(!control.enabled, "{tool:?} takes no press while the paper turns");
    }
    player.click_at(commit);
    assert_eq!(player.state().tool, FoldTool::EdgeToEdge, "the second click chose no tool");

    // A press on a point of the paper while it turns takes the point.
    player.tool_after_turning(FoldTool::PointToPoint);
    aim_the_corner_fold_again(&mut player);
    assert!(player.state().turning.is_some());
    let (corner, tip) = (player.at(0.0, 0.0), player.at(HALF, H));
    player.down(corner);
    assert!(matches!(player.action(), Action::Line(Gesture::Dragging { .. })), "{:?}", player.action());
    assert!(player.state().turning.is_none(), "the paper lies still under the pointer");
    player.to(tip);
    player.up(tip);
    assert!(player.waiting().is_some());
}

impl Player {
    fn tool_after_turning(&mut self, tool: FoldTool) {
        self.settle();
        self.tool(tool);
    }
}

/// Makes the paper turn once more: one step back in the list.
fn aim_the_corner_fold_again(player: &mut Player) {
    player.key(Key::ArrowLeft);
}

/// Finding 10: the points, creases and proposals were worked out anew in
/// every frame. A frame in which nothing changed asks the engine nothing:
/// at rest, with a line that waits, and in the Shape step.
#[test]
fn a_frame_in_which_nothing_changed_asks_the_engine_nothing() {
    let mut player = Player::desktop(Origin::Preset(Preset::TheChamp));
    let at_rest = |player: &mut Player, what: &str| {
        player.app.advance(0.1);
        let before = probe::calls();
        for _ in 0..5 {
            player.app.advance(0.016);
        }
        assert_eq!(probe::calls() - before, 0, "{what}");
    };
    player.settle();
    at_rest(&mut player, "the finished plane in the Fold step");
    player.push("fold-step-0");
    player.settle();
    at_rest(&mut player, "the unfolded sheet");
    player.tool(FoldTool::PointToPoint);
    let size = player.program().paper.size;
    player.drag(player.at(0.0, size.height), player.at(size.width, 0.0));
    assert!(player.waiting().is_some(), "{:?}", player.action());
    at_rest(&mut player, "a line that waits");
    player.key(Key::Escape);
    player.push("step-shape");
    at_rest(&mut player, "the Shape step");
}

/// The time of a frame of the Fold step, for the record: a sheet with
/// sixty creases and The Champ, at rest and with a line that waits. Run
/// with `cargo test -p paper-app --release -- --ignored frame_times`.
#[test]
#[ignore = "prints frame times; needs a release build to mean anything"]
fn frame_times_of_a_sheet_with_sixty_creases_and_of_the_champ() {
    let mut creased = Preset::ClassicDart.program();
    creased.truncate_steps(0);
    for at in 1..=30 {
        let share = f64::from(at) / 31.0;
        creased.steps.push(Step::Crease(through((0.0, H * share), (W, H * share))));
        creased.steps.push(Step::Crease(through((W * share, 0.0), (W * share, H))));
    }
    let mut sheet = Player::desktop(Origin::BlankSheet);
    sheet.open(creased);
    let champ = Player::desktop(Origin::Preset(Preset::TheChamp));
    for (name, mut player) in [("60 creases", sheet), ("The Champ", champ)] {
        let landmarks = player.packet().landmarks().len();
        let time = |player: &mut Player, what: &str| {
            player.app.advance(0.5);
            let start = Instant::now();
            let frames = 30;
            for _ in 0..frames {
                player.app.advance(0.016);
            }
            let each = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
            println!("{name} ({landmarks} landmarks), {what}: {each:.2} ms per frame");
        };
        time(&mut player, "at rest");
        player.push("fold-step-0");
        player.tool(FoldTool::PointToPoint);
        let size = player.program().paper.size;
        let (from, to) = (player.at(0.0, size.height), player.at(size.width, 0.0));
        player.drag(from, to);
        time(&mut player, "a line waits");
        // Each frame of a drag moves the pointer: the line is asked about
        // only when it changes.
        player.key(Key::Escape);
        player.down(from);
        let start = Instant::now();
        for frame in 0..30 {
            player.to(from + (to - from) * (frame as f32 / 30.0));
        }
        println!("{name}, dragging: {:.2} ms per frame", start.elapsed().as_secs_f64() * 1000.0 / 30.0);
        player.up(to);
        player.key(Key::Escape);
        // A change of the step shown: the press on a row, with the frames
        // that take it, and what it asks of the engine. Each step is new
        // to the screen once.
        // Only the rows that show in the list can be pressed.
        let rows: Vec<String> =
            player.state().insight.entries.iter().map(|entry| format!("fold-step-{}", entry.steps.end)).collect();
        for row in rows.iter().filter(|row| player.app.control(row).is_some()).take(4).cloned().collect::<Vec<_>>() {
            let (start, asked) = (Instant::now(), probe::calls());
            player.push(&row);
            let (took, asked) = (start.elapsed().as_secs_f64() * 1000.0, probe::calls() - asked);
            println!("{name}, to the step of row {row}: {took:.2} ms, {asked} questions to the engine");
        }
    }
}

/// Finding 11: a free line a few degrees off level had no mirror image and
/// was refused. It snaps to square with the edges, and says so; with Alt
/// held it is as the hand drew it.
#[test]
fn a_free_line_snaps_square_to_the_edges_unless_alt_is_held() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(true);
    player.tool(FoldTool::Free);
    player.kind(Kind::Valley);
    let (from, to) = (DVec2::new(0.03, 0.2), DVec2::new(0.18, 0.2 + 0.15 * 3.0_f64.to_radians().tan()));
    player.down(player.at_place(from));
    player.to(player.at_place(to));
    assert!(player.app.shows_text(text::LET_GO_SQUARE), "{:?}", player.app.texts());
    player.up(player.at_place(to));
    let Some((crate::fold_stage::propose::Draft::Free { from: start, to: end }, _)) = player.waiting() else {
        panic!("a free line waits: {:?}", player.action())
    };
    assert!((start.y - end.y).abs() < 1e-9, "level: {start} {end}");
    assert!(player.app.control("fold-commit").is_some(), "a level line is its own mirror image");
}

/// Finding 12: a press on a row marked "(not folded)" chose the row before
/// it, and "Delete this step" showed under a row that was not pressed. The
/// paper after such a step cannot be shown, so the press does nothing.
#[test]
fn a_row_that_is_not_folded_takes_no_press() {
    // The top half is folded down. The second step folds along a line above
    // the paper that is left, so it fails, and the third waits.
    let down = valley(through((0.0, H / 2.0), (W, H / 2.0)));
    let beside = valley(LineSpec::Free { point: DVec2::new(0.0, 0.25), direction: paper_geom::Angle::ZERO });
    let across = valley(through((HALF, 0.0), (HALF, 0.1)));
    let mut program = Preset::ClassicDart.program();
    program.truncate_steps(0);
    program.shape.bends.clear();
    program.steps = vec![down, beside, across];
    let mut player = Player::desktop(Origin::BlankSheet);
    player.open(program);
    assert_eq!(player.plane().folded_steps(), 1, "{:?}", player.plane().fold_failure());
    assert!(player.app.shows_text(&format!("Valley fold {}", text::WAITS)), "{:?}", player.app.texts());
    player.push("fold-step-1");
    let before = (player.shown(), player.app.control("step-delete").map(|control| control.rect));
    player.push("fold-step-3");
    let after = (player.shown(), player.app.control("step-delete").map(|control| control.rect));
    assert_eq!(after, before, "the press on the row that waits changes nothing");
}

/// Finding 12: the end of a slider of the Shape step lay under the scroll
/// bar of its panel, so a click on its last ten points did nothing.
#[test]
fn a_click_on_the_end_of_a_slider_sets_the_end_of_its_range() {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    player.app.advance(0.5);
    let wing =
        |player: &Player| player.program().shape.hinges.iter().find(|hinge| hinge.step == 6).map(|hinge| hinge.angle);
    assert!(wing(&player).is_some_and(|angle| (angle.degrees() - 90.0).abs() < 1.0), "{:?}", wing(&player));
    let slider = player.app.control("hinge-6").expect("the wing slider shows").rect;
    player.click_at(egui::pos2(slider.right() - 3.0, slider.center().y));
    // 180° is pressed flat: the fold is shut and its angle is not stored.
    assert_eq!(wing(&player), None, "the click on the end shuts the wings: {:?}", player.program().shape.hinges);
}

/// Finding 12: a line along an edge of the sheet with "Mirror" on was
/// refused for its mirror image. The true reason: it folds nothing.
#[test]
fn a_line_along_the_edge_of_the_sheet_says_that_it_is_not_on_the_paper() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(true);
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Valley);
    player.click_at(player.at(0.0, 0.0));
    player.click_at(player.at(0.0, H));
    assert!(player.app.control("fold-commit").is_none());
    let shown: Vec<String> = player.app.texts().iter().map(|shown| shown.text.clone()).collect();
    assert!(!shown.iter().any(|text| text.contains("mirror image")), "{shown:?}");
    assert!(shown.iter().any(|text| text.contains("does not cross the paper")), "{shown:?}");
}

/// Finding 12: the folds that cannot open have no slider, and the Shape
/// step says why. And the balance is drawn from the flight model.
#[test]
fn folds_that_stay_shut_say_so_and_the_balance_is_drawn() {
    // The second corner folds of the dart fold onto the centre line. Without
    // the first corner folds their line is not on the paper.
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    assert!(
        player.app.shows_text(&text::stay_shut(&[(2, Held::Later), (3, Held::Later)], |step| step)[0]),
        "{:?}",
        player.app.texts()
    );
    assert!(!player.app.texts().iter().any(|shown| shown.text.contains("once the flight model")));
    // The verdict is the flight model's, in the words of the Throw step.
    let balance = player.state().insight.balance.expect("the dart flies");
    let verdict = crate::throw_stage::text::verdict(balance.verdict());
    assert!(player.app.shows_text(verdict), "{verdict}: {:?}", player.app.texts());
}

/// The narrow tool row keeps no list open in a window made wide.
#[test]
fn the_list_of_the_narrow_row_closes_when_the_window_widens() {
    let mut player = Player::phone(Origin::BlankSheet);
    player.push("tool-menu");
    assert!(matches!(player.action(), Action::Choosing(Menu::Tool)));
    player.app.resize(1280.0, 800.0);
    player.app.advance(0.0);
    player.app.advance(0.0);
    assert_eq!(*player.action(), Action::default());
    assert!(player.app.control("tool-choice-0").is_none());
}

/// A point at a measure along an edge: the pointer takes it where no
/// landmark is near, and the number can be typed.
#[test]
fn a_point_at_a_typed_measure_along_an_edge_gives_the_line_of_the_preset() {
    // Step 4 of the Nakamura lock: a crease across the packet, 75 mm below
    // its top corners.
    let preset = Preset::NakamuraLock.program();
    let mut player = Player::preset_after(Preset::NakamuraLock, 4);
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    let before = player.packet().clone();
    player.click_at(player.at_place(DVec2::new(0.0, 0.13)));
    player.click_at(player.at_place(DVec2::new(W, 0.13)));
    // The card with the measures shows in the frame after it is laid out.
    player.app.advance(0.0);
    assert!(player.app.control("measure-0-number").is_some(), "{:?} {:?}", player.action(), player.app.texts());
    player.type_into("measure-0-number", "75");
    player.type_into("measure-1-number", "75");
    player.push("fold-commit");
    player.settle();
    let wanted = fold_step(&before, &preset.steps[4]).expect("the preset's crease");
    same_packet(player.packet(), &wanted, 1e-6).expect("the same paper");
    let creases = |packet: &paper_fold::Packet| packet.creases().len();
    assert_eq!(creases(player.packet()), creases(&wanted));
}

/// An edge or crease of a layer under other paper is not seen, so the
/// pointer does not take it: a drag that starts there turns the view. With
/// the paper turned over the crease shows and is taken.
#[test]
fn a_crease_under_other_paper_takes_no_press_until_the_paper_is_turned_over() {
    // A guide line across the lower part of the sheet, then the top half
    // folded down over it.
    let guide = Step::Crease(through((0.0, 0.05), (W, 0.05)));
    let down = valley(through((0.0, H / 2.0), (W, H / 2.0)));
    let mut program = Preset::ClassicDart.program();
    program.truncate_steps(0);
    program.shape.bends.clear();
    program.steps = vec![guide, down];
    let mut player = Player::desktop(Origin::BlankSheet);
    player.open(program);
    assert_eq!(player.plane().folded_steps(), 2, "{:?}", player.plane().fold_failure());
    player.tool(FoldTool::TwoPoints);
    let on_the_guide = DVec2::new(0.07, 0.05);
    let before = player.app.camera().expect("a frame ran");
    let press = player.at_place(on_the_guide);
    player.drag(press, press + egui::vec2(40.0, 0.0));
    assert_eq!(*player.action(), Action::default(), "the press takes nothing");
    assert_ne!(player.app.camera().expect("a frame ran"), before, "the drag turns the view");

    player.push("fold-turn-over");
    player.settle();
    player.click_at(player.at_place(on_the_guide));
    let Action::Line(Gesture::Chosen(grip)) = player.action() else {
        panic!("a point is taken: {:?}", player.action())
    };
    assert!(format!("{grip:?}").contains("measure: Some"), "a point at a measure along the guide line: {grip:?}");
}
