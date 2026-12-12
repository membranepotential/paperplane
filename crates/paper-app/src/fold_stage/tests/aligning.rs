//! The tool "Align" and the advanced tools (D112), as a player meets them
//! with a mouse and with a finger: the four constructions of the engine
//! (O4 to O7), the lines of a pair taken by key and by click, each
//! refusal, and the keys of the tools.

use egui::Key;
use paper_fold::{
    Alignment, Alignments, FoldError, FoldFailure, LineSpec, PaperPoint, Segment, Step, Unaligned, ViewFrom,
};
use paper_geom::{DVec2, Line2};

use super::{Device, Player};
use crate::fold_stage::align::{self, Aligning};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::pick::{Picks, Ticks};
use crate::fold_stage::propose::Draft;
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
        let (pair, line) = waiting(&player);
        assert!(passes(&line, 0.0, h) && line.dir().dot(DVec2::new(w, h).normalize()).abs() < 1e-9, "{line:?}");
        assert!(matches!(pair.alignments(), (Alignment::OnFold(_), Alignment::LineOntoItself(_))));
        player.push("fold-commit");
        assert!(matches!(player.program().steps[1].line(), LineSpec::Aligned { .. }), "{:?}", player.program().steps);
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
        player.key(Key::Escape);
        player.click_sheet(w / 3.0, 0.0);
        assert!(player.hint_says("The fold crosses this line square."), "{:?}", player.hint_line());
        player.drag_sheet((w, h), (0.0, h / 3.0));
        let (pair, line) = waiting(&player);
        assert!(passes(&line, w / 2.0, 0.0) && passes(&line, w / 2.0, h), "O7 halves the sheet: {line:?}");
        assert!(matches!(pair.alignments().1, Alignment::PointOntoLine { .. } | Alignment::LineOntoItself(_)));
        player.push("fold-commit");
        assert_eq!(player.program().steps.len(), 1);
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
        let found = align::lines_of(player.packet(), &picks, pair.ok()?).ok()?;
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
