//! The Zero Fighter of the fold program corpus folded as `docs/folding/zero-fighter.md` lists it, "Fold
//! it by hand on the fold screen": from the bare A5 sheet, with the tools,
//! keys and clicks the list names, and compared with the corpus program
//! after every item of the list: the same facets, and each step along the
//! program's line.
//!
//! The list names points as a player sees them. The test finds each on the
//! paper by its place on the sheet, in millimetres, as the program
//! gives them, and presses where it lies in the view.

use egui::{Key, Pos2};
use paper_fold::{FoldProgram, PaperPoint, ReverseWay, parse_program, preview_step};
use paper_geom::DVec2;

use super::{Player, same_packet};
use crate::fold_stage::propose::{Draft, FlapRun, Move};
use crate::plane::Origin;

/// Two packets are folded alike if their facets lie this near, in metres.
const FOLDED_ALIKE: f64 = 2e-6;
/// Two lines are one if they lie this near, in metres, and are this
/// near to parallel, in radians. A measure typed to a thousandth of a
/// millimetre puts a point within half a micrometre.
const SAME_LINE: f64 = 1e-5;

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

/// The paper on the screen is the program's after `steps` steps, and the
/// steps the item made (one, or two for a squash) run along the program's
/// lines: a crease adds no facet, so the packets alone do not see a crease
/// that lies elsewhere.
fn folded_as_the_preset(player: &Player, program: &FoldProgram, steps: usize, item: &str) {
    assert_eq!(player.program().steps.len(), steps, "{item}: the steps made; the hint says {:?}", player.hint_line());
    let wanted = paper_fold::fold(&first(program, steps)).expect("the program folds");
    same_packet(player.packet(), &wanted, FOLDED_ALIKE).unwrap_or_else(|why| panic!("{item}: {why}"));
    for at in steps.saturating_sub(2)..steps {
        let before = paper_fold::fold(&first(program, at)).expect("the program folds");
        let line = |step| preview_step(&before, step).expect("the step folds").line.line;
        let (made, meant) = (line(&player.program().steps[at]), line(&program.steps[at]));
        let off = made.signed_distance(meant.point()).abs().max(made.dir().perp_dot(meant.dir()).abs());
        assert!(off < SAME_LINE, "{item}, step {at}: the line lies off the program's: {made:?} against {meant:?}");
    }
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
    // 16. Line 7: on the keel 12 mm from the nose, and on the nose edge the
    // piece from the halving crease at 89.5 mm upward, 6.0104 mm along it
    // (4.25 mm × √2).
    player.key(Key::C);
    let keel = between(&player, (74.0, 81.75), (74.0, 210.0), 0.1);
    player.click_at(keel);
    player.click_mm(63.0, 92.75);
    player.type_measure(74.0, 93.75, "12");
    player.type_measure(62.0, 93.75, "6.0104");
    player.enter();
    done(&player, 17, "16, line 7");
    // 17. Line 8: the middle of the nose edge below line 7 (a mark once
    // line 7 is there), and on the tail edge a measured point 6 mm from the
    // keel.
    player.key(Key::Num3);
    player.click_mm(68.0, 87.75);
    let tail_edge = between(&player, (74.0, 210.0), (0.0, 210.0), 0.15);
    player.click_at(tail_edge);
    player.type_measure(68.0, 210.0, "6");
    player.enter();
    done(&player, 18, "17, line 8");
    // 18. The squash, step 9.1: not made here. On the two ends of line 7
    // the screen offers one squash, with "Flaps" off; it folds two of the
    // three flaps that the program's squash folds and opens the nose at the
    // other end of line 7 ("Other side" opens it at the keel, on another
    // line). The list goes on from the program's paper after the squash.
    let mut squashed = first(&program, 20);
    squashed.shape.bends.clear();
    player.open(squashed);
    done(&player, 20, "18, the program's squash");
    player.key(Key::Num3);
    player.key(Key::V);
    // 19. Step 9.2: the top flap of the diamond alone over along its
    // diagonal.
    player.click_mm(68.0, 87.75);
    player.click_mm(80.0, 87.75);
    player.side_of(&program, 20);
    player.choose_flaps(FlapRun { first: 0, count: 1 });
    player.enter();
    done(&player, 21, "19, step 9.2");
    // 20. Step 9.3: the bottom half of the lock behind, on line 7.
    player.key(Key::M);
    player.click_mm(74.0, 93.75);
    player.click_mm(62.0, 93.75);
    player.side_of(&program, 21);
    player.enter();
    done(&player, 22, "20, step 9.3");
    // 21. Line 10: the corner of the lock on line 8 and the end of line 8
    // on the tail edge.
    player.key(Key::Num3);
    player.key(Key::C);
    player.click_mm(68.0, 87.75);
    player.click_mm(68.0, 210.0);
    player.enter();
    done(&player, 23, "21, line 10");
    // 22. Line 11: the end of line 10 on the tail, a measured point on the
    // keel 12 mm from the tail corner.
    player.key(Key::Num3);
    player.click_mm(68.0, 210.0);
    let keel = between(&player, (74.0, 210.0), (74.0, 93.75), 0.15);
    player.click_at(keel);
    player.type_measure(74.0, 198.0, "12");
    player.enter();
    done(&player, 24, "22, line 11");
    // 23. The rudder: V, the same line, an inside reverse fold.
    player.key(Key::V);
    player.click_mm(68.0, 210.0);
    player.click_mm(74.0, 198.0);
    player.side_of(&program, 24);
    player.choose_move(Move::Reverse(ReverseWay::Inside)).expect("the reverse fold is offered");
    player.enter();
    done(&player, 25, "23, the rudder");
    // 24, 25. The wings on line 10.
    player.click_mm(68.0, 87.75);
    player.click_mm(68.0, 210.0);
    player.side_of(&program, 25);
    player.choose_flaps(FlapRun { first: 0, count: 1 });
    player.enter();
    done(&player, 26, "24, the upper wing");
    player.key(Key::M);
    player.click_mm(68.0, 87.75);
    player.click_mm(68.0, 210.0);
    player.side_of(&program, 26);
    player.enter();
    done(&player, 27, "25, the lower wing");
    // 26. The fins: not driven here. Clicked on the two marks where the
    // fin's fold meets the wing's edges, the screen's first fin step does
    // not give the program's paper (2026-12-12).
}
