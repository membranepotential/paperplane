//! The Zero Fighter of the fold program corpus folded as `docs/folding/zero-fighter.md` lists it, "Fold
//! it by hand on the fold screen": from the bare A5 sheet, with the tools,
//! keys and clicks the list names, and compared with the preset's program
//! after every item of the list. The screen makes items 3 to 18, through
//! the squash of book step 9.1; it refuses the tuck of step 9.2 (item 19),
//! and the test states that refusal.
//!
//! The list names points as a player sees them. The test finds each on the
//! paper by its place on the sheet, in millimetres, as the preset's file
//! gives them, and presses where it lies in the view.

use egui::{Key, Pos2};
use paper_fold::{FoldProgram, PaperPoint, parse_program, preview_step};
use paper_geom::DVec2;

use super::{Player, same_packet};
use crate::fold_stage::propose::{Draft, FlapRun, Move};
use crate::plane::Origin;

/// Two packets are folded alike if their facets lie this near, in metres.
const FOLDED_ALIKE: f64 = 2e-6;

/// Where the point of the sheet at `x`, `y` millimetres lies in the view.
fn place(player: &Player, x: f64, y: f64) -> Pos2 {
    let paper = PaperPoint(DVec2::new(x, y) / 1000.0);
    let on_packet = player.packet().locate(paper).unwrap_or_else(|| panic!("({x}, {y}) mm is on the paper"));
    player.at_place(on_packet)
}

/// A point on an edge, between two points of the sheet, given as shares.
fn between(player: &Player, from: (f64, f64), to: (f64, f64), share: f64) -> Pos2 {
    place(player, from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share)
}

impl Player {
    fn click_mm(&mut self, x: f64, y: f64) {
        let at = place(self, x, y);
        self.click_at(at);
    }

    /// Types `millimetres` into the measure of the end of the waiting line
    /// that lies nearest to the point of the sheet at `x`, `y`.
    fn type_measure(&mut self, x: f64, y: f64, millimetres: &str) {
        self.app.advance(0.0);
        let Some((draft, _)) = self.waiting() else { panic!("a line waits: {:?}", self.action()) };
        let wanted = self.packet().locate(PaperPoint(DVec2::new(x, y) / 1000.0)).expect("on the paper");
        let points = draft.points();
        let (end, anchor) = points
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.on_packet.distance(wanted).total_cmp(&b.1.on_packet.distance(wanted)))
            .expect("a line has two points");
        let name = format!("measure-{end}-number");
        if anchor.measure.is_none() || self.app.control(&name).is_none() {
            let shown: Vec<String> = points
                .iter()
                .map(|anchor| format!("{:.3} measured {}", anchor.point.0 * 1000.0, anchor.measure.is_some()))
                .collect();
            panic!("no measure at the end nearest to ({x}, {y}): the line's points are {shown:?}");
        }
        self.type_into(&name, millimetres);
    }

    fn enter(&mut self) {
        self.key(Key::Enter);
        self.settle();
    }

    /// "Other side" if the line that waits would move the other side than
    /// step `index` of `program` moves: the list's "if the wrong side
    /// moves, press Other side".
    fn side_of(&mut self, program: &FoldProgram, index: usize) {
        let step = &program.steps[index];
        let line = preview_step(self.packet(), step).expect("the step folds here").line.line;
        let Some((Draft::Through { from, to }, _)) = self.waiting() else { return };
        if (to.on_packet - from.on_packet).dot(line.dir()) < 0.0 {
            self.push("fold-flip");
        }
    }
}

/// The preset's program with its first `steps` steps.
fn first(program: &FoldProgram, steps: usize) -> FoldProgram {
    let mut part = program.clone();
    part.truncate_steps(steps);
    part
}

/// The paper on the screen is the preset's after `steps` steps.
fn folded_as_the_preset(player: &Player, program: &FoldProgram, steps: usize, item: &str) {
    assert_eq!(player.program().steps.len(), steps, "{item}: the steps made; the hint says {:?}", player.hint_line());
    let wanted = paper_fold::fold(&first(program, steps)).expect("the preset folds");
    same_packet(player.packet(), &wanted, FOLDED_ALIKE).unwrap_or_else(|why| panic!("{item}: {why}"));
}

#[test]
fn the_zero_fighter_folds_by_its_list_of_clicks() {
    let program = parse_program(include_str!("../../../../paper-fold/tests/corpus/zero_fighter.ron"))
        .expect("the Zero Fighter reads");
    let mut sheet = first(&program, 0);
    sheet.shape.bends.clear();
    let mut player = Player::desktop(Origin::BlankSheet);
    player.open(sheet);
    let done = |player: &Player, steps: usize, item: &str| folded_as_the_preset(player, &program, steps, item);
    // 2. "Mirror" off.
    player.mirror(false);
    // 3. Centre line.
    player.key(Key::Num3);
    player.key(Key::C);
    player.click_mm(74.0, 0.0);
    player.click_mm(74.0, 210.0);
    player.enter();
    done(&player, 1, "3, centre line");
    // 4, 5. Lines 1: the halves of the bottom edge onto the centre crease.
    player.key(Key::Num2);
    player.key(Key::V);
    for (half, steps) in [(37.0, 2), (111.0, 3)] {
        let (from, to) = (place(&player, half, 0.0), place(&player, 74.0, 150.0));
        player.drag(from, to);
        player.enter();
        done(&player, steps, "4, 5, lines 1");
    }
    // 6. The middle of the sheet: the middle of the top edge onto the nose.
    player.key(Key::Num1);
    player.key(Key::C);
    let (from, to) = (place(&player, 74.0, 210.0), place(&player, 74.0, 0.0));
    player.drag(from, to);
    player.enter();
    done(&player, 4, "6, middle of the sheet");
    // 7. The first halving mark.
    player.key(Key::Num3);
    player.click_mm(0.0, 89.5);
    player.click_mm(148.0, 89.5);
    player.enter();
    done(&player, 5, "7, halving mark");
    // 8. Line 2.
    player.key(Key::V);
    player.click_mm(0.0, 81.75);
    player.click_mm(148.0, 81.75);
    player.side_of(&program, 5);
    player.enter();
    done(&player, 6, "8, line 2");
    // 9, 10. Lines 3 and 4, creases.
    player.key(Key::Num2);
    player.key(Key::C);
    let bottom = |player: &Player, x: f64| place(player, x, 81.75);
    for (x, target, steps) in
        [(37.0, (74.0, 95.0), 7), (111.0, (74.0, 95.0), 8), (37.0, (37.0, 118.75), 9), (111.0, (111.0, 118.75), 10)]
    {
        let (from, to) = (bottom(&player, x), place(&player, target.0, target.1));
        player.drag(from, to);
        player.enter();
        done(&player, steps, "9, 10, lines 3 and 4");
    }
    // 11, 12. Lines 5 with "Align": the end of line 3 on the side edge on
    // the fold, the bottom corner dragged onto line 4.
    player.key(Key::Num4);
    player.key(Key::V);
    for (side, steps) in [(0.0, 11), (148.0, 12)] {
        player.click_mm(side, 155.75);
        let on_line_4 = (side + (74.0 - side) * 0.5, 81.75 + 30.652218 * 0.5);
        let (from, to) = (place(&player, side, 81.75), place(&player, on_line_4.0, on_line_4.1));
        player.drag(from, to);
        player.enter();
        done(&player, steps, "11, 12, lines 5");
    }
    // 13. Refold lines 3.
    player.key(Key::Num3);
    for (side, steps) in [(0.0, 13), (148.0, 14)] {
        player.click_mm(74.0, 81.75);
        player.click_mm(side, 155.75);
        player.side_of(&program, steps - 1);
        player.enter();
        done(&player, steps, "13, lines 3");
    }
    // 14. Line 6, the tip alone.
    player.click_mm(15.783756, 58.216244);
    player.click_mm(132.216244, 58.216244);
    player.side_of(&program, 14);
    player.choose_flaps(FlapRun { first: 1, count: 1 });
    player.enter();
    done(&player, 15, "14, line 6");
    // 15. In half, away from you.
    player.key(Key::M);
    player.click_mm(74.0, 210.0);
    player.click_mm(74.0, 81.75);
    player.side_of(&program, 15);
    player.enter();
    done(&player, 16, "15, in half");
    // 16. Line 7: two measured points.
    player.key(Key::C);
    let keel = between(&player, (74.0, 81.75), (74.0, 210.0), 0.1);
    player.click_at(keel);
    let nose_edge = between(&player, (74.0, 81.75), (37.0, 118.75), 0.3);
    player.click_at(nose_edge);
    player.type_measure(74.0, 93.75, "12");
    player.type_measure(62.0, 93.75, "16.971");
    player.enter();
    done(&player, 17, "16, line 7");
    // 17. Line 8: two measured points, on the nose edge halfway between the
    // nose and line 7, and on the tail edge 6 mm from the keel.
    player.key(Key::Num3);
    player.click_mm(68.0, 87.75);
    let tail_edge = between(&player, (74.0, 210.0), (0.0, 210.0), 0.15);
    player.click_at(tail_edge);
    player.type_measure(68.0, 87.75, "8.485");
    player.type_measure(68.0, 210.0, "6");
    player.enter();
    done(&player, 18, "17, line 8");
    // 18. The squash on line 7, opened at the keel.
    player.key(Key::Num3);
    player.key(Key::V);
    player.click_mm(74.0, 93.75);
    player.click_mm(57.25, 98.5);
    player.type_measure(62.0, 93.75, "10.96");
    player.choose_move(Move::Squash).expect("the squash is offered");
    if let Some(spines) = player.state().sight.spines.value().cloned() {
        let keel = spines
            .iter()
            .position(|spine| (spine.0.0.x - 0.074).abs() < 1e-9)
            .unwrap_or_else(|| panic!("a spine on the keel: {spines:?}; the line: {:?}", player.waiting()));
        let at = player.at_place(spines[keel].1);
        player.click_at(at);
    }
    player.enter();
    done(&player, 20, "18, the squash");
    // 19. Step 9.2: the tuck of the top flap along the diamond's diagonal.
    // The screen refuses it (finding of 2026-12-12): the list of moves
    // offers a tuck only for the flaps a plain fold can move, and a plain
    // valley fold on this line moves all flaps or none, so "Flaps" stays
    // off; a tuck of all flaps has no layers above it. The engine folds the
    // step (the preset's program). When the screen makes it, this part
    // fails: then go on with the list.
    player.click_mm(68.0, 87.75);
    player.click_mm(80.0, 87.75);
    player.side_of(&program, 20);
    let flaps = player.app.control("fold-flaps").expect("the button shows");
    assert!(!flaps.enabled, "\"Flaps\" can now be pressed: the tuck of step 9.2 may be made");
    let refused = player.choose_move(Move::Tuck).expect_err("the tuck of all flaps is refused");
    assert!(refused.contains("No layers lie above this flap here."), "{refused}");
}
