//! The tool "Align" and the advanced tools (D112), as a player meets them
//! with a mouse and with a finger: the four constructions of the engine
//! (O4 to O7), the lines of a pair taken by key and by click, each
//! refusal, and the keys of the tools.

use egui::Key;
use paper_fold::{
    Alignment, Alignments, Direction, FlapChoice, FoldError, FoldFailure, LineSpec, Packet, PaperPoint, Segment, Step,
    Unaligned, ViewFrom, candidate_lines, resolve_line,
};
use paper_geom::{DVec2, Line2};

use super::{Device, Player};
use crate::fold_stage::align::{self, Aligning};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::pick::{Picks, Ticks};
use crate::fold_stage::propose::{Draft, Move};
use crate::fold_stage::{Action, FoldTool};
use crate::plane::Origin;
use crate::ui::text as shell_text;

/// A desktop and a phone with the blank sheet, "Mirror" off: a line of
/// "Align" is built on the paper of one side.
fn players() -> [Player; 2] {
    [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet)].map(|mut player| {
        player.mirror(false);
        player
    })
}

/// The width and height of the sheet.
fn size(player: &Player) -> (f64, f64) {
    let size = player.packet().paper().size;
    (size.width, size.height)
}

fn aligning(player: &Player) -> &Aligning {
    match player.action() {
        Action::Aligning(aligning) => aligning,
        other => panic!("no line of \"Align\" is under way: {other:?}"),
    }
}

/// The aligned line that waits for its button.
fn waiting(player: &Player) -> (Alignments, Line2) {
    match player.action() {
        Action::Line(Gesture::Proposed { draft: Draft::Aligned { pair, line, .. }, .. }) => (*pair, *line),
        other => panic!("no aligned line waits: {other:?}; the hint says {:?}", player.hint_line()),
    }
}

fn passes(line: &Line2, x: f64, y: f64) -> bool {
    line.signed_distance(DVec2::new(x, y)).abs() < 1e-9
}

fn p(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

fn segment(a: (f64, f64), b: (f64, f64)) -> Segment {
    Segment::new(p(a.0, a.1), p(b.0, b.1)).expect("a segment")
}

/// Two lines that lie on each other and run the same way.
fn same_line(a: &Line2, b: &Line2) -> bool {
    a.dir().dot(b.dir()) > 1.0 - 1e-9 && a.signed_distance(b.point()).abs() < 1e-9
}

/// The same alignment, whichever way round its segment is written.
fn alike(a: Alignment, b: Alignment) -> bool {
    let near = |a: PaperPoint, b: PaperPoint| a.0.distance(b.0) < 1e-9;
    let lines = |a: Segment, b: Segment| {
        let ((a0, a1), (b0, b1)) = (a.ends(), b.ends());
        (near(a0, b0) && near(a1, b1)) || (near(a0, b1) && near(a1, b0))
    };
    match (a, b) {
        (Alignment::OnFold(a), Alignment::OnFold(b)) => near(a, b),
        (Alignment::LineOntoItself(a), Alignment::LineOntoItself(b)) => lines(a, b),
        (Alignment::PointOntoLine { point: a, line: l }, Alignment::PointOntoLine { point: b, line: m })
        | (Alignment::LineOntoPoint { point: a, line: l }, Alignment::LineOntoPoint { point: b, line: m }) => {
            near(a, b) && lines(l, m)
        }
        _ => false,
    }
}

/// The step at `at` stores the pair the gestures said, `said`, and folds
/// along a line of that pair as the engine gives it on `before`, landing
/// where the engine lands it.
fn stored_as_the_engine_says(player: &Player, before: &Packet, at: usize, said: (Alignment, Alignment)) {
    let step = player.program().steps.get(at).cloned().unwrap_or_else(|| panic!("no step {at}"));
    let LineSpec::Aligned { pair, lands } = *step.line() else { panic!("not aligned: {step:?}") };
    let (a, b) = pair.alignments();
    assert!(
        (alike(a, said.0) && alike(b, said.1)) || (alike(a, said.1) && alike(b, said.0)),
        "{:?}: the gestures said {said:?}, the step stores {:?}",
        player.device,
        pair.alignments()
    );
    let folded = resolve_line(before, step.line()).expect("the step resolves").line;
    let engine = candidate_lines(before, &pair).expect("the engine finds lines");
    assert!(
        engine.iter().any(|candidate| same_line(&candidate.line, &folded) && candidate.lands == lands),
        "{:?}: the step folds {folded:?} landing at {lands:?}; the engine gives {engine:?}",
        player.device
    );
}

impl Player {
    pub(super) fn click_sheet(&mut self, x: f64, y: f64) {
        let at = self.at(x, y);
        self.click_at(at);
    }

    pub(super) fn drag_sheet(&mut self, from: (f64, f64), to: (f64, f64)) {
        let (from, to) = (self.at(from.0, from.1), self.at(to.0, to.1));
        self.drag(from, to);
    }

    fn hint_says(&self, words: &str) -> bool {
        self.hint_line().iter().any(|shown| shown.contains(words))
    }
}

/// O4: a corner clicked, then a crease clicked. One line waits at once,
/// through the corner and square to the crease, and folds as an aligned
/// step.
#[test]
fn a_point_and_a_crease_clicked_fold_through_the_point_square_to_the_crease() {
    for mut player in players() {
        let (w, h) = size(&player);
        let diagonal = LineSpec::Through(PaperPoint(DVec2::ZERO), PaperPoint(DVec2::new(w, h)));
        let mut program = player.program().clone();
        program.steps = vec![Step::Crease(diagonal)];
        player.open(program);
        player.tool(FoldTool::Align);
        player.click_sheet(0.0, h);
        assert!(player.hint_says("The fold goes through this point."), "{:?}", player.hint_line());
        player.click_sheet(w * 0.4, h * 0.4);
        let (_, line) = waiting(&player);
        assert!(passes(&line, 0.0, h) && line.dir().dot(DVec2::new(w, h).normalize()).abs() < 1e-9, "{line:?}");
        let before = player.packet().clone();
        player.push("fold-commit");
        let said = (Alignment::OnFold(p(0.0, h)), Alignment::LineOntoItself(segment((0.0, 0.0), (w, h))));
        stored_as_the_engine_says(&player, &before, 1, said);
    }
}

/// O5: a corner clicked, another dragged onto an edge. O7: an edge
/// clicked, a corner dragged onto another edge. One line each.
#[test]
fn a_point_dragged_onto_an_edge_with_a_point_or_an_edge_clicked_gives_one_line() {
    for mut player in players() {
        let (w, h) = size(&player);
        player.tool(FoldTool::Align);
        player.click_sheet(0.0, 0.0);
        player.drag_sheet((w, 0.0), (0.0, h / 3.0));
        let (_, line) = waiting(&player);
        assert!(passes(&line, 0.0, 0.0) && passes(&line, w / 2.0, w / 2.0), "O5 folds on the diagonal: {line:?}");
        let before = player.packet().clone();
        player.push("fold-commit");
        let left = segment((0.0, 0.0), (0.0, h));
        let said = (Alignment::OnFold(p(0.0, 0.0)), Alignment::PointOntoLine { point: p(w, 0.0), line: left });
        stored_as_the_engine_says(&player, &before, 0, said);
        player.key_with(egui::Modifiers::COMMAND, Key::Z);
        player.click_sheet(w / 3.0, 0.0);
        assert!(player.hint_says("The fold crosses this line square."), "{:?}", player.hint_line());
        player.drag_sheet((w, h), (0.0, h / 3.0));
        let (_, line) = waiting(&player);
        assert!(passes(&line, w / 2.0, 0.0) && passes(&line, w / 2.0, h), "O7 halves the sheet: {line:?}");
        player.push("fold-commit");
        assert_eq!(player.program().steps.len(), 1);
        let bottom = segment((0.0, 0.0), (w, 0.0));
        let said = (Alignment::LineOntoItself(bottom), Alignment::PointOntoLine { point: p(w, h), line: left });
        stored_as_the_engine_says(&player, &before, 0, said);
    }
}

/// One action of "Align" on the sheet, in sheet coordinates.
#[derive(Debug, Clone, Copy)]
pub(super) enum Act {
    Click(DVec2),
    Drag(DVec2, DVec2),
}

impl Player {
    pub(super) fn act(&mut self, act: Act) {
        match act {
            Act::Click(at) => self.click_sheet(at.x, at.y),
            Act::Drag(from, to) => self.drag_sheet((from.x, from.y), (to.x, to.y)),
        }
    }
}

/// The blank sheet with its diagonal creased, and two actions of "Align"
/// on its landmarks and lines that give more than one line: a point on
/// the fold and a point onto a line (O5), or two points onto lines (O6),
/// the first such pair the engine gives several lines for.
pub(super) fn several_lines(player: &mut Player) -> ([Act; 2], Vec<Draft>) {
    let (w, h) = size(player);
    let corners = [DVec2::ZERO, DVec2::new(w, 0.0), DVec2::new(w, h), DVec2::new(0.0, h)];
    let mut program = player.program().clone();
    program.steps = vec![Step::Crease(LineSpec::Through(PaperPoint(corners[0]), PaperPoint(corners[2])))];
    player.open(program);
    let mut lines: Vec<(DVec2, DVec2)> = (0..4).map(|at| (corners[at], corners[(at + 1) % 4])).collect();
    lines.push((corners[0], corners[2]));
    let picks = Picks::of(player.packet(), Ticks::Off, ViewFrom::Above);
    let points: Vec<DVec2> = picks.landmarks().iter().map(|anchor| anchor.on_packet).collect();
    let onto = |point: DVec2, (a, b): (DVec2, DVec2)| Alignment::PointOntoLine {
        point: PaperPoint(point),
        line: Segment::new(PaperPoint(a), PaperPoint(b)).expect("a line"),
    };
    let on =
        |point: DVec2, (a, b): (DVec2, DVec2)| Line2::through(a, b).is_some_and(|line| passes(&line, point.x, point.y));
    // Let go a third along a line, away from its middle, a landmark.
    let third = |(a, b): (DVec2, DVec2)| a + (b - a) / 3.0;
    let several = |pair: Result<Alignments, _>| {
        let found = align::lines_of(player.packet(), pair.ok()?, align::Side::Smaller(&picks)).ok()?;
        (found.len() > 1).then_some(found)
    };
    for &p in &points {
        for &q in &points {
            for &l in &lines {
                if p == q || on(q, l) {
                    continue;
                }
                if let Some(found) = several(Alignments::new(Alignment::OnFold(PaperPoint(p)), onto(q, l))) {
                    return ([Act::Click(p), Act::Drag(q, third(l))], found);
                }
                for &m in &lines {
                    if l == m || on(p, l) || on(q, m) {
                        continue;
                    }
                    if let Some(found) = several(Alignments::new(onto(p, l), onto(q, m))) {
                        return ([Act::Drag(p, third(l)), Act::Drag(q, third(m))], found);
                    }
                }
            }
        }
    }
    panic!("no two actions on the creased sheet give several lines");
}

/// The point of the sheet on `lines[at]` farthest from the other lines:
/// where a click means that line.
fn on_the_sheet(player: &Player, lines: &[Draft], at: usize) -> (f64, f64) {
    let (w, h) = size(player);
    let line = lines[at].rough_line().expect("an aligned line has a line");
    let inside = |p: DVec2| p.x > 0.01 && p.x < w - 0.01 && p.y > 0.01 && p.y < h - 0.01;
    let apart = |p: DVec2| {
        let others = lines.iter().enumerate().filter(|(index, _)| *index != at);
        others
            .filter_map(|(_, other)| other.rough_line())
            .map(|other| other.signed_distance(p).abs())
            .fold(f64::INFINITY, f64::min)
    };
    let along = (-400..=400).map(|step| line.at(f64::from(step) / 1000.0)).filter(|p| inside(*p));
    let best = along.max_by(|a, b| apart(*a).total_cmp(&apart(*b))).expect("the line crosses the sheet");
    (best.x, best.y)
}

/// A pair with several lines: they show, the key 4 makes the next strong,
/// Enter takes it, and a click (a tap, then a tap again) takes the one
/// under the pointer.
#[test]
fn the_lines_of_a_pair_are_taken_by_key_and_by_click() {
    for mut player in players() {
        player.tool(FoldTool::Align);
        let (acts, lines) = several_lines(&mut player);
        let pair_up = |player: &mut Player| acts.into_iter().for_each(|act| player.act(act));
        pair_up(&mut player);
        let Aligning::Choosing(choice) = aligning(&player).clone() else { panic!("{:?}", player.action()) };
        assert_eq!(choice.lines, lines, "the screen shows the engine's lines");
        player.key(Key::Num4);
        let Aligning::Choosing(next) = aligning(&player).clone() else { panic!("{:?}", player.action()) };
        assert_eq!(next.strong, (choice.strong + 1) % lines.len(), "4 makes the next line strong");
        assert_eq!(player.state().tool, FoldTool::Align);
        player.key(Key::Enter);
        assert_eq!(
            player.action(),
            &Action::Line(Gesture::Proposed { draft: next.strong(), pick: Default::default() })
        );
        assert_eq!(player.program().steps.len(), 1, "Enter took the line and folded nothing");

        player.key(Key::Escape);
        pair_up(&mut player);
        let other = lines.iter().position(|line| *line != aligning_strong(&player)).expect("two lines");
        let (x, y) = on_the_sheet(&player, &lines, other);
        player.click_sheet(x, y);
        if player.device == Device::Finger {
            let Aligning::Choosing(tapped) = aligning(&player).clone() else { panic!("a tap only shows it") };
            assert_eq!(tapped.strong, other);
            player.click_sheet(x, y);
        }
        assert_eq!(waiting(&player).1, lines[other].rough_line().expect("a line"));
    }
}

fn aligning_strong(player: &Player) -> Draft {
    match aligning(player) {
        Aligning::Choosing(choice) => choice.strong(),
        other => panic!("{other:?}"),
    }
}

/// Two parallel lines, and a point too far from a line to land on it:
/// refused with marks and one sentence, and the next action starts over.
#[test]
fn a_pair_without_a_line_is_refused_and_the_next_action_starts_over() {
    for mut player in players() {
        let (w, h) = size(&player);
        player.tool(FoldTool::Align);
        player.click_sheet(0.0, h / 3.0);
        player.drag_sheet((w / 2.0, 0.0), (w, h / 3.0));
        let Aligning::Refused { unfixed, .. } = aligning(&player).clone() else { panic!("{:?}", player.action()) };
        assert_eq!(unfixed.why, FoldError::Unaligned(Unaligned::Parallel));
        assert!(player.hint_says(shell_text::unaligned(Unaligned::Parallel)), "{:?}", player.hint_line());
        player.click_sheet(0.0, 0.0);
        assert!(matches!(aligning(&player), Aligning::Half { .. }), "{:?}", player.action());
        player.drag_sheet((w, 0.0), (w / 3.0, h));
        let Aligning::Refused { unfixed, .. } = aligning(&player).clone() else { panic!("{:?}", player.action()) };
        assert_eq!(unfixed.why, FoldError::Unaligned(Unaligned::NoLine));
        assert!(player.hint_says(shell_text::unaligned(Unaligned::NoLine)), "{:?}", player.hint_line());
    }
}

/// An aligned step whose landing no longer lies where its pair lands:
/// the step list says so and offers the line again; the line taken
/// replaces the landing alone, and the later step stays.
#[test]
fn a_step_that_no_longer_lands_where_it_did_is_chosen_again() {
    for mut player in players() {
        let (w, h) = size(&player);
        let left = Segment::new(PaperPoint(DVec2::ZERO), PaperPoint(DVec2::new(0.0, h))).expect("an edge");
        let pair = Alignments::new(
            Alignment::OnFold(PaperPoint(DVec2::ZERO)),
            Alignment::PointOntoLine { point: PaperPoint(DVec2::new(w, 0.0)), line: left },
        )
        .expect("a pair");
        let stale = LineSpec::Aligned { pair, lands: PaperPoint(DVec2::new(0.0, w - 0.05)) };
        let mut program = player.program().clone();
        let crease =
            Step::Crease(LineSpec::Through(PaperPoint(DVec2::new(0.0, h / 2.0)), PaperPoint(DVec2::new(w, h / 2.0))));
        program.steps = vec![
            Step::Fold { line: stale, direction: paper_fold::Direction::Valley, flaps: paper_fold::FlapChoice::All },
            crease,
        ];
        player.open(program);
        assert!(matches!(
            player.plane().fold_failure(),
            Some(FoldFailure::Step { step: 0, error: FoldError::Unaligned(Unaligned::NoneNear { .. }) })
        ));
        assert!(player.hint_says("no longer lands where it did"), "{:?}", player.hint_line());
        if player.device == Device::Finger {
            player.push("tab-steps");
            player.app.advance(0.5);
        }
        player.push("step-choose-again");
        let Aligning::Choosing(choice) = aligning(&player).clone() else { panic!("{:?}", player.action()) };
        assert_eq!(choice.again.map(|again| again.step), Some(0));
        if player.device == Device::Finger {
            player.close_the_sheet();
        }
        player.key(Key::Enter);
        assert!(player.plane().fold_failure().is_none(), "{:?}", player.plane().fold_failure());
        let steps = &player.program().steps;
        assert_eq!(steps.len(), 2, "the later step stays");
        let LineSpec::Aligned { lands, .. } = steps[0].line() else { panic!("{steps:?}") };
        assert!(lands.0.distance(DVec2::new(0.0, w)) < 1e-9, "the corner lands at {lands:?}");
    }
}

/// The keys 1 to 5 choose the tools, and T opens the moves of a line
/// that waits; "Advanced" opens its list and closes it, and shows the
/// advanced tool in force. A phone lists all five.
#[test]
fn the_keys_choose_the_tools_and_advanced_opens_and_closes() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(false);
    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
    for (key, tool) in keys.into_iter().zip(FoldTool::ALL) {
        player.key(key);
        assert_eq!(player.state().tool, tool);
    }
    assert!(player.app.shows_text("Free"), "the button shows the advanced tool in force");
    player.key(Key::Num1);
    player.push("tool-advanced");
    assert!(player.app.control("advanced-choice-0").is_some(), "the list opens");
    player.push("tool-advanced");
    assert!(player.app.control("advanced-choice-0").is_none(), "and closes");
    player.push("tool-advanced");
    player.push("advanced-choice-0");
    assert_eq!(player.state().tool, FoldTool::Align);
    assert!(player.app.control("advanced-choice-0").is_none(), "a choice closes the list");

    let (w, h) = size(&player);
    player.click_sheet(w / 3.0, 0.0);
    player.drag_sheet((w, h), (0.0, h / 3.0));
    waiting(&player);
    player.key(Key::T);
    // The list shows from the frame after the one that opened it.
    player.app.advance(0.0);
    assert!(player.app.control("move-choice-0").is_some(), "T opens the moves of the line");

    let mut phone = Player::phone(Origin::BlankSheet);
    phone.push("tool-menu");
    assert!(phone.app.control("tool-choice-4").is_some(), "the phone lists all five tools");
}

/// The line that waits, as a draft.
fn waiting_draft(player: &Player) -> Draft {
    match player.action() {
        Action::Line(Gesture::Proposed { draft, .. }) => *draft,
        other => panic!("no line waits: {other:?}; the hint says {:?}", player.hint_line()),
    }
}

/// D112: the drag says which feature moves. A crease dragged onto the
/// middle of the bottom edge, the left edge clicked (O7): the crease moves,
/// though it lies on the larger part of the sheet. Then the pair as the
/// engine gives it.
#[test]
fn a_line_dragged_onto_a_point_moves_the_line() {
    for mut player in players() {
        let (w, h) = size(&player);
        let mut program = player.program().clone();
        program.steps = vec![Step::Crease(LineSpec::Through(p(0.0, h / 4.0), p(w, h / 4.0)))];
        player.open(program);
        player.tool(FoldTool::Align);
        player.click_sheet(0.0, h * 0.8);
        player.drag_sheet((w / 3.0, h / 4.0), (w / 2.0, h));
        let Draft::Aligned { pair, .. } = waiting_draft(&player) else { panic!("an aligned line") };
        let (a, b) = pair.alignments();
        assert!(
            [a, b].iter().any(|alignment| matches!(alignment, Alignment::LineOntoPoint { .. })),
            "{:?}: the crease was dragged, yet the screen stores {:?}",
            player.device,
            pair.alignments()
        );
        let before = player.packet().clone();
        player.push("fold-commit");
        let crease = segment((0.0, h / 4.0), (w, h / 4.0));
        let said = (
            Alignment::LineOntoItself(segment((0.0, h / 4.0), (0.0, h))),
            Alignment::LineOntoPoint { line: crease, point: p(w / 2.0, h) },
        );
        stored_as_the_engine_says(&player, &before, 1, said);
    }
}

/// The same with a point dragged onto a line, where the point lies on the
/// larger part of the sheet: creases at 0.6 h and 0.9 h, the left edge
/// clicked, the end of the upper crease on the right edge dragged onto the
/// lower crease (O7): the point moves.
#[test]
fn a_point_dragged_onto_a_line_moves_the_point() {
    for mut player in players() {
        let (w, h) = size(&player);
        let mut program = player.program().clone();
        program.steps = vec![
            Step::Crease(LineSpec::Through(p(0.0, 0.6 * h), p(w, 0.6 * h))),
            Step::Crease(LineSpec::Through(p(0.0, 0.9 * h), p(w, 0.9 * h))),
        ];
        player.open(program);
        player.tool(FoldTool::Align);
        player.click_sheet(0.0, 0.67 * h);
        player.drag_sheet((w, 0.6 * h), (w / 3.0, 0.9 * h));
        let Draft::Aligned { pair, .. } = waiting_draft(&player) else { panic!("an aligned line") };
        let (a, b) = pair.alignments();
        assert!(
            [a, b].iter().any(|alignment| matches!(alignment, Alignment::PointOntoLine { .. })),
            "{:?}: the point was dragged, yet the screen stores {:?}",
            player.device,
            pair.alignments()
        );
        let before = player.packet().clone();
        player.push("fold-commit");
        let said = (
            Alignment::LineOntoItself(segment((0.0, 0.6 * h), (0.0, 0.9 * h))),
            Alignment::PointOntoLine { point: p(w, 0.6 * h), line: segment((0.0, 0.9 * h), (w, 0.9 * h)) },
        );
        stored_as_the_engine_says(&player, &before, 2, said);
    }
}

/// "Choose the line again" replaces only the landing (D112), also for a
/// step whose moving feature lies on the larger part of the sheet: the left
/// edge laid onto the far corner.
#[test]
fn choosing_again_keeps_the_pair_of_the_step() {
    for mut player in players() {
        let (w, h) = size(&player);
        let left = segment((0.0, 0.0), (0.0, h));
        let pair =
            Alignments::new(Alignment::OnFold(p(0.0, 0.0)), Alignment::LineOntoPoint { line: left, point: p(w, 0.0) })
                .expect("a pair");
        let stale = LineSpec::Aligned { pair, lands: p(0.0, w - 0.05) };
        let mut program = player.program().clone();
        let crease = Step::Crease(LineSpec::Through(p(0.0, h / 2.0), p(w, h / 2.0)));
        program.steps = vec![Step::Fold { line: stale, direction: Direction::Valley, flaps: FlapChoice::All }, crease];
        player.open(program);
        assert!(matches!(
            player.plane().fold_failure(),
            Some(FoldFailure::Step { step: 0, error: FoldError::Unaligned(Unaligned::NoneNear { .. }) })
        ));
        choose_again(&mut player);
        player.key(Key::Enter);
        let LineSpec::Aligned { pair: now, lands } = *player.program().steps[0].line() else { panic!() };
        assert_eq!(now, pair, "{:?}: choosing again changed which feature moves", player.device);
        assert!(lands.0.distance(DVec2::new(0.0, w)) < 1e-9, "the edge lands on the corner at {lands:?}");
        assert!(player.plane().fold_failure().is_none());
    }
}

/// Presses "Choose the line again" in the step list, on a phone in its
/// sheet, which then closes.
fn choose_again(player: &mut Player) {
    if player.device == Device::Finger {
        player.push("tab-steps");
        player.app.advance(0.5);
    }
    player.push("step-choose-again");
    if player.device == Device::Finger {
        player.close_the_sheet();
    }
}

/// A stale aligned step and its mirror image, made with "Mirror" on, are
/// chosen again together: the line taken for the first gives the second
/// its partner, as "Mirror" made it. The fold lays the left edge onto a
/// point, through a point of the bottom edge: a corner, which leaves room
/// for its image, and whose features the fold does not move.
#[test]
fn a_stale_step_and_its_mirror_image_are_chosen_again_together() {
    for mut player in [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet)] {
        let (_, h) = size(&player);
        let left = segment((0.0, 0.0), (0.0, h));
        let pair = Alignments::new(
            Alignment::OnFold(p(0.05, 0.0)),
            Alignment::LineOntoPoint { line: left, point: p(0.02, 0.05) },
        )
        .expect("a pair");
        let fold = |lands| Step::Fold {
            line: LineSpec::Aligned { pair, lands },
            direction: Direction::Valley,
            flaps: FlapChoice::All,
        };
        let program = player.program().clone();
        let sheet = player.packet().clone();
        let lands = candidate_lines(&sheet, &pair)
            .expect("lines")
            .into_iter()
            .map(|candidate| candidate.lands)
            .find(|lands| lands.0.distance(DVec2::new(0.0, 0.03)) < 1e-9)
            .expect("the corner fold");
        let partner = paper_fold::partner(&sheet, &program.mirror, &fold(lands)).expect("a mirror image");
        let Step::Fold { line: LineSpec::Aligned { pair: image, lands: image_lands }, direction, flaps } =
            partner.clone()
        else {
            panic!("{partner:?}")
        };
        let aside = |at: PaperPoint| p(at.0.x, at.0.y + 0.005);
        let stale_partner =
            Step::Fold { line: LineSpec::Aligned { pair: image, lands: aside(image_lands) }, direction, flaps };
        let mut stale = program.clone();
        stale.steps = vec![fold(aside(lands)), stale_partner];
        player.open(stale);
        assert!(matches!(player.plane().fold_failure(), Some(FoldFailure::Step { step: 0, .. })));
        choose_again(&mut player);
        player.key(Key::Enter);
        assert!(player.plane().fold_failure().is_none(), "{:?}: {:?}", player.device, player.plane().fold_failure());
        assert_eq!(player.program().steps, vec![fold(lands), partner.clone()], "{:?}", player.device);
    }
}

/// A stale aligned step whose mirror image cannot be made with the line
/// chosen again says so while it is chosen, with why and what follows; the
/// next step, its old mirror image, then keeps its own line. Here an
/// earlier fold of one corner leaves the paper not symmetric.
#[test]
fn a_line_chosen_again_without_its_mirror_image_says_why() {
    for mut player in [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet)] {
        let (w, h) = size(&player);
        let left = segment((0.0, 0.0), (0.0, h));
        let pair = Alignments::new(
            Alignment::OnFold(p(0.05, 0.0)),
            Alignment::LineOntoPoint { line: left, point: p(0.02, 0.05) },
        )
        .expect("a pair");
        let mut program = player.program().clone();
        let across = program.mirror.on_paper(&program.paper).expect("a mirror line");
        let image = pair.mapped(|at| PaperPoint(across.reflect(at.0))).expect("its mirror image");
        let corner = Step::Fold {
            line: LineSpec::Through(p(w - 0.03, h), p(w, h - 0.03)),
            direction: Direction::Valley,
            flaps: FlapChoice::All,
        };
        let fold = |pair, lands| Step::Fold {
            line: LineSpec::Aligned { pair, lands },
            direction: Direction::Valley,
            flaps: FlapChoice::All,
        };
        let kept = fold(image, p(w, 0.035));
        program.steps = vec![corner, fold(pair, p(0.0, 0.035)), kept.clone()];
        player.open(program);
        assert!(matches!(player.plane().fold_failure(), Some(FoldFailure::Step { step: 1, .. })));
        choose_again(&mut player);
        let said = "Its mirror image is not made with it: the paper is not symmetric here. The next step keeps its \
                    own line; if it no longer fits, choose it again by itself.";
        assert!(player.hint_line().join(" ").contains(said), "{:?}: {:?}", player.device, player.hint_line());
        player.key(Key::Enter);
        assert_eq!(player.program().steps[2], kept, "{:?}: the next step keeps its line", player.device);
    }
}

/// O6 through the screen: two points dragged onto two lines, a pair with
/// several lines; the second taken by key, folded, and compared with the
/// engine's line for the pair the drags said.
#[test]
fn two_points_dragged_onto_two_lines_fold_as_the_engine_says() {
    for mut player in players() {
        player.tool(FoldTool::Align);
        let (acts, lines) = several_lines(&mut player);
        let [Act::Drag(a, onto_a), Act::Drag(b, onto_b)] = acts else { panic!("an O6 pair: {acts:?}") };
        let before = player.packet().clone();
        acts.into_iter().for_each(|act| player.act(act));
        let Aligning::Choosing(choice) = aligning(&player).clone() else { panic!("{:?}", player.action()) };
        assert_eq!(choice.lines.len(), lines.len(), "every line of the engine shows");
        player.key(Key::Num4);
        player.key(Key::Enter);
        player.push("fold-commit");
        player.settle();
        // The edge or the diagonal crease a point was let go on.
        let (w, h) = size(&player);
        let corners = [DVec2::ZERO, DVec2::new(w, 0.0), DVec2::new(w, h), DVec2::new(0.0, h)];
        let lines: Vec<(DVec2, DVec2)> =
            (0..4).map(|at| (corners[at], corners[(at + 1) % 4])).chain([(corners[0], corners[2])]).collect();
        let line_through = |at: DVec2| {
            let (a, b) = *lines
                .iter()
                .find(|(a, b)| Line2::through(*a, *b).is_some_and(|line| passes(&line, at.x, at.y)))
                .expect("let go on a line");
            Segment::new(PaperPoint(a), PaperPoint(b)).expect("a segment")
        };
        let said = (
            Alignment::PointOntoLine { point: PaperPoint(a), line: line_through(onto_a) },
            Alignment::PointOntoLine { point: PaperPoint(b), line: line_through(onto_b) },
        );
        stored_as_the_engine_says(&player, &before, 1, said);
    }
}

/// Two lines that land at one place after an edit (`TwoNear`): the step
/// list offers the line again, and the hint says what the screen shows.
#[test]
fn two_lines_that_land_at_one_place_are_chosen_again() {
    for mut player in players() {
        let short = Alignments::new(
            Alignment::OnFold(p(0.10075, 0.15)),
            Alignment::LineOntoItself(segment((0.1, 0.0), (0.1015, 0.0))),
        )
        .expect("a pair");
        let spec = LineSpec::Aligned { pair: short, lands: p(0.10075, 0.0) };
        let mut program = player.program().clone();
        program.steps = vec![Step::Fold { line: spec, direction: Direction::Valley, flaps: FlapChoice::All }];
        player.open(program);
        assert!(matches!(
            player.plane().fold_failure(),
            Some(FoldFailure::Step { error: FoldError::Unaligned(Unaligned::TwoNear), .. })
        ));
        if player.device == Device::Finger {
            player.push("tab-steps");
            player.app.advance(0.5);
        }
        player.push("step-choose-again");
        let Aligning::Choosing(choice) = aligning(&player).clone() else { panic!("{:?}", player.action()) };
        if choice.lines.len() < 2 {
            assert!(
                !player.hint_says("Two lines"),
                "{:?}: one line shows, the hint says {:?}",
                player.device,
                player.hint_line()
            );
        }
        if player.device == Device::Finger {
            player.close_the_sheet();
        }
        player.key(Key::Enter);
        assert!(player.plane().fold_failure().is_none(), "{:?}", player.plane().fold_failure());
    }
}

/// A tool key or Escape in the middle of the second action of "Align"
/// drops the action: the press does nothing when it ends.
#[test]
fn a_tool_key_or_escape_in_the_middle_of_a_drag_drops_it() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(false);
    let (w, h) = size(&player);
    player.tool(FoldTool::Align);
    player.click_sheet(0.0, 0.0);
    let (from, to) = (player.at(w, 0.0), player.at(0.0, h / 3.0));
    player.down(from);
    player.to(from + (to - from) * 0.5);
    player.key(Key::Num1);
    player.to(to);
    player.up(to);
    assert_eq!(player.state().tool, FoldTool::PointToPoint);
    assert_eq!(player.action(), &Action::Line(Gesture::Idle), "the drag of \"Align\" makes no line of the next tool");
    player.key(Key::Num4);
    player.click_sheet(0.0, 0.0);
    player.down(from);
    player.to(from + (to - from) * 0.5);
    player.key(Key::Escape);
    player.to(to);
    player.up(to);
    assert_eq!(player.action(), &Action::Aligning(Aligning::default()), "Escape drops both actions");
}

/// D111: the second action of "Align" let go behind the message that the
/// window is too small; when it is large again, the first action is kept
/// and the next drag makes the line.
#[test]
fn a_drag_let_go_behind_the_too_small_message_is_dropped() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(false);
    let (w, h) = size(&player);
    player.tool(FoldTool::Align);
    player.click_sheet(0.0, 0.0);
    let (from, to) = (player.at(w, 0.0), player.at(0.0, h / 3.0 + 0.01));
    player.down(from);
    player.to(from + (to - from) / 2.0);
    player.to(to);
    player.app.resize(700.0, 360.0);
    player.up(to);
    player.app.resize(1280.0, 800.0);
    player.app.advance(0.0);
    assert!(
        matches!(player.action(), Action::Aligning(Aligning::Half { hand: align::Hand::Up, .. })),
        "{:?}",
        player.action()
    );
    player.drag_sheet((w, 0.0), (0.0, h / 3.0 + 0.01));
    waiting(&player);
}

/// While the lines of a pair show, the player can leave the choice on a
/// phone as with a mouse: "Cancel" shows in the line's row, Escape works,
/// and a press on a point away from the lines starts a new line.
#[test]
fn the_lines_of_a_pair_can_be_left_with_cancel_escape_or_a_new_press() {
    for mut player in players() {
        player.tool(FoldTool::Align);
        let (acts, lines) = several_lines(&mut player);
        let pair_up = |player: &mut Player| {
            acts.into_iter().for_each(|act| player.act(act));
            assert!(matches!(aligning(player), Aligning::Choosing(_)), "{:?}", player.action());
        };
        pair_up(&mut player);
        player.app.advance(0.0);
        let cancel = player.app.control("fold-cancel");
        assert!(cancel.is_some_and(|cancel| cancel.enabled && !cancel.is_cut()), "{:?}: Cancel shows", player.device);
        player.push("fold-cancel");
        assert!(!matches!(player.action(), Action::Aligning(Aligning::Choosing(_))), "{:?}", player.action());

        pair_up(&mut player);
        player.key(Key::Escape);
        assert!(!matches!(player.action(), Action::Aligning(Aligning::Choosing(_))), "{:?}", player.action());

        pair_up(&mut player);
        let (w, h) = size(&player);
        let corners = [DVec2::ZERO, DVec2::new(w, 0.0), DVec2::new(w, h), DVec2::new(0.0, h)];
        let apart = |at: &DVec2| {
            let distances = lines.iter().filter_map(Draft::rough_line).map(|line| line.signed_distance(*at).abs());
            distances.fold(f64::INFINITY, f64::min)
        };
        let corner = corners.into_iter().max_by(|a, b| apart(a).total_cmp(&apart(b))).expect("four corners");
        player.click_sheet(corner.x, corner.y);
        let Aligning::Half { first, .. } = aligning(&player) else { panic!("a new line: {:?}", player.action()) };
        assert!(matches!(first, align::Said::Through(_)), "{:?}: the corner is the first action", player.device);
    }
}

/// The steps of "Align and squash" in `docs/TRY-IT.md` (item 7.4), done
/// as written from a fresh blank sheet with a mouse, "Mirror" as it
/// starts. A player who leaves "Mirror" on reads what to do.
#[test]
fn the_try_it_steps_of_align_and_squash_work_as_written() {
    use super::squash::{SKY_KING_HINGE, sky_king};
    let mut player = Player::desktop(Origin::BlankSheet);
    let (w, h) = size(&player);
    let steps = |player: &Player| player.program().steps.len();
    let undo = |player: &mut Player| player.key_with(egui::Modifiers::COMMAND, Key::Z);
    let a_line_waits = |player: &Player| {
        let waits = matches!(player.action(), Action::Line(Gesture::Proposed { .. }));
        assert!(waits, "a line waits: {:?}; the hint says {:?}", player.action(), player.hint_line());
    };
    assert!(player.state().mirror, "a blank sheet starts with Mirror on");
    // Step 3 with Mirror on: refused, and the hint says what to do.
    player.key(Key::Num4);
    assert_eq!(player.state().tool, FoldTool::Align, "first key; hint {:?}", player.hint_line());
    player.click_sheet(0.0, 0.0);
    player.drag_sheet((w, 0.0), (0.0, h / 3.0));
    assert!(player.hint_says("Switch Mirror off"), "{:?}", player.hint_line());
    player.key(Key::Escape);

    // 1. Switch "Mirror" off.
    player.push("fold-mirror");
    assert!(!player.state().mirror);
    // 2. Press 4.
    player.key(Key::Num4);
    assert_eq!(player.state().tool, FoldTool::Align);
    assert!(player.app.shows_text("4"), "the key shows on the button");
    // 3. Click the lower left corner, drag the lower right corner onto the
    // left edge, press Enter.
    player.click_sheet(0.0, 0.0);
    assert!(player.hint_says("The fold goes through this point."), "{:?}", player.hint_line());
    player.drag_sheet((w, 0.0), (0.0, h / 3.0));
    waiting(&player);
    player.key(Key::Enter);
    player.settle();
    assert_eq!(steps(&player), 1, "Enter folds");
    // 4. Undo; crease the diagonal with "Two points"; back to Valley and Align.
    undo(&mut player);
    player.settle();
    assert_eq!(steps(&player), 0);
    player.key(Key::Num3);
    player.key(Key::C);
    player.click_sheet(0.0, 0.0);
    player.click_sheet(w, h);
    player.key(Key::Enter);
    player.settle();
    assert!(matches!(player.program().steps.as_slice(), [Step::Crease(_)]), "{:?}", player.program().steps);
    player.key(Key::V);
    player.key(Key::Num4);
    // 5. The middle of the left edge onto the crease, the upper left corner
    // onto the right edge: two lines; 4 for the next, Enter takes it, Enter
    // folds.
    player.drag_sheet((0.0, h / 2.0), (w / 3.0, h / 3.0));
    player.drag_sheet((0.0, h), (w, h / 3.0));
    let Aligning::Choosing(choice) = aligning(&player).clone() else { panic!("{:?}", player.action()) };
    assert!(choice.lines.len() >= 2, "{} lines", choice.lines.len());
    assert!(player.hint_says("2 lines fit both picks."), "{:?}", player.hint_line());
    player.key(Key::Num4);
    player.key(Key::Enter);
    waiting(&player);
    player.key(Key::Enter);
    player.settle();
    assert_eq!(steps(&player), 2, "the line folds");
    // 6. Undo both; fold in half with "Point to point"; the hinge with "Two
    // points"; T, "Squash", Enter; one undo takes both steps back.
    undo(&mut player);
    undo(&mut player);
    player.settle();
    assert_eq!(steps(&player), 0);
    player.key(Key::Num1);
    player.drag_sheet((0.0, 0.0), (0.0, h));
    player.key(Key::Enter);
    player.settle();
    assert_eq!(steps(&player), 1, "folded in half");
    player.key(Key::Num3);
    player.click_sheet(w / 2.0, h / 2.0);
    player.click_sheet(0.0, h);
    a_line_waits(&player);
    player.key(Key::T);
    player.app.advance(0.0);
    player.push(&format!("move-choice-{}", Move::ALL.iter().position(|how| *how == Move::Squash).expect("listed")));
    player.key(Key::Enter);
    player.settle();
    assert_eq!(steps(&player), 3, "the squash makes two steps: {:?}", player.hint_line());
    undo(&mut player);
    assert_eq!(steps(&player), 1, "one undo takes both back");
    // 7. The Sky King's file, its hinge along the last crease: the dots.
    player.open(sky_king());
    if player.state().mirror {
        player.push("fold-mirror");
    }
    player.key(Key::Num3);
    let ends = [0.105, 0.13175].map(|y| player.at_place(DVec2::new(SKY_KING_HINGE, y)));
    ends.into_iter().for_each(|at| player.click_at(at));
    a_line_waits(&player);
    player.key(Key::T);
    player.app.advance(0.0);
    player.push(&format!("move-choice-{}", Move::ALL.iter().position(|how| *how == Move::Squash).expect("listed")));
    assert!(player.hint_says("The yellow dots mark them"), "{:?}", player.hint_line());
    player.key(Key::ArrowRight);
    player.app.advance(0.0);
    player.key(Key::Enter);
    assert_eq!(steps(&player), 14, "the squash folds at the spine chosen: {:?}", player.hint_line());
}

/// Request 161: the list of a button of the top row opens right under its
/// button and stays inside the window: "Advanced" where the tools stand side
/// by side, as in the owner's window of 1920 by 1080 points, else the lists
/// of the tools and of the kinds. Before, a list kept below the place of the
/// line's row, about 130 points under its button.
#[test]
fn a_list_opens_at_its_button() {
    use crate::core::Core;
    use crate::headless::Headless;
    use crate::state::App;
    let windows = [
        ([1280.0, 800.0], Device::Mouse),
        ([1920.0, 1080.0], Device::Mouse),
        ([958.0, 1078.0], Device::Mouse),
        ([390.0, 844.0], Device::Finger),
        ([320.0, 684.0], Device::Finger),
    ];
    let lists = [("tool-advanced", "advanced-choice"), ("tool-menu", "tool-choice"), ("kind-menu", "kind-choice")];
    let mut advanced = false;
    for ([width, height], device) in windows {
        for (button, entries) in lists {
            let app = Headless::with_core(Core::new(App::new(Origin::BlankSheet)), width, height);
            let app = if device == Device::Finger { app.scale(2.0).touch(true) } else { app };
            let mut player = Player::with(app, device);
            player.app.advance(0.0);
            let Some(opener) = player.app.control(button).map(|control| control.rect) else { continue };
            advanced |= button == "tool-advanced";
            player.push(button);
            let first = player.app.control(&format!("{entries}-0")).expect("the list opens").rect;
            let gap = first.top() - opener.bottom();
            let size = format!("{width} by {height}, {button}");
            assert!((0.0..=40.0).contains(&gap), "{size}: the first entry is {gap} points under its button");
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            for index in 0.. {
                let Some(entry) = player.app.control(&format!("{entries}-{index}")) else { break };
                assert!(window.contains_rect(entry.rect), "{size}: entry {index} at {:?}", entry.rect);
            }
        }
    }
    assert!(advanced, "a window shows the advanced tools behind their button");
}
