//! The spines of a reverse fold or a squash whose tip can open at several
//! folds (D113): the engine names them, the view marks them, and the
//! player selects one and folds it.
//!
//! The line that waits opens at one selected spine (`Pick::spine`), and
//! everything the player does with the spines changes that selection: the
//! mouse moving onto a dot, a press or tap on a dot, the arrow keys. The
//! view previews the selected spine, and "Fold" or Enter folds it. Spines
//! that lie at one place of the packet share a dot, which shows how many
//! it holds; a press on the dot that holds the selection selects the next
//! spine there.

use egui::{Align2, Id, Order, Pos2, Rect, Ui};
use paper_fold::{FoldError, Packet, PaperPoint, WhyNoSpine};
use paper_geom::DVec2;

use super::scene::Table;
use crate::fold_stage::propose::{Proposal, Why};
use crate::fold_stage::{Command, Way};
use crate::screen::{Mark, MarkKind, SceneContent};
use crate::ui::theme;

/// Two spines closer than this on the packet share one dot, in metres.
const ONE_DOT: f64 = 1e-4;

/// The spines the engine names for a line refused because its tip opens
/// at several, each with its place on `packet`. Empty for any other
/// answer.
pub fn spines_of(proposal: &Proposal, packet: &Packet) -> Vec<(PaperPoint, DVec2)> {
    match proposal {
        Err(refusal) => match &refusal.why {
            Why::Fold(FoldError::NoSpine { why: WhyNoSpine::Several, candidates, .. }) => {
                candidates.iter().filter_map(|&spine| Some((spine, packet.locate(spine)?))).collect()
            }
            _ => Vec::new(),
        },
        Ok(_) => Vec::new(),
    }
}

/// The spines that share a dot, in the engine's order, each dot once.
fn dots(spines: &[(PaperPoint, DVec2)]) -> Vec<Vec<(PaperPoint, DVec2)>> {
    let mut dots: Vec<Vec<(PaperPoint, DVec2)>> = Vec::new();
    for &spine in spines {
        match dots.iter_mut().find(|dot| dot[0].1.distance(spine.1) <= ONE_DOT) {
            Some(dot) => dot.push(spine),
            None => dots.push(vec![spine]),
        }
    }
    dots
}

/// The spines of the dot nearest `at` in the window, if it lies within
/// `within` points of it.
pub(super) fn at(
    spines: &[(PaperPoint, DVec2)],
    to_window: &dyn Fn(DVec2) -> Option<Pos2>,
    within: f32,
    at: Pos2,
) -> Option<Vec<PaperPoint>> {
    let distance = |dot: &Vec<(PaperPoint, DVec2)>| to_window(dot[0].1).map(|shown| shown.distance(at));
    let near = dots(spines).into_iter().filter_map(|dot| Some((distance(&dot)?, dot))).filter(|(d, _)| *d <= within);
    let (_, dot) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(dot.into_iter().map(|(spine, _)| spine).collect())
}

/// What the player does with the spines of the line that waits, whose
/// selected spine is `selected`:
/// - `pressed`, the spines of a dot pressed or tapped: on the dot that
///   holds the selection, the next spine there, or, where the dot holds the
///   selection alone, the fold of `folds` (the selection's steps, if the
///   engine makes them); on another dot, its first spine;
/// - `walk`, an arrow key: the next or previous spine of all;
/// - `hovered`, the spines of a dot the mouse moved onto: its first spine,
///   unless the selection lies there.
///
/// `keep` is the steps shown, which a fold keeps.
pub(super) fn command(
    spines: &[(PaperPoint, DVec2)],
    selected: Option<PaperPoint>,
    pressed: Option<&[PaperPoint]>,
    walk: Option<Way>,
    hovered: Option<&[PaperPoint]>,
    folds: Option<&[paper_fold::Step]>,
    keep: usize,
) -> Option<Command> {
    let holds = |dot: &[PaperPoint]| selected.and_then(|spine| dot.iter().position(|other| *other == spine));
    if let Some(dot) = pressed {
        return match (holds(dot), dot.len()) {
            (Some(_), 1) => folds.map(|steps| Command::Fold { steps: steps.to_vec(), keep }),
            (Some(at), count) => Some(Command::Spine(dot[(at + 1) % count])),
            (None, _) => dot.first().map(|spine| Command::Spine(*spine)),
        };
    }
    if let Some(way) = walk {
        let count = spines.len();
        let now = spines.iter().position(|(spine, _)| Some(*spine) == selected);
        let next = match (way, now) {
            (Way::Forward, Some(at)) => (at + 1) % count,
            (Way::Back, Some(at)) => (at + count - 1) % count,
            (Way::Forward, None) => 0,
            (Way::Back, None) => count.checked_sub(1)?,
        };
        return spines.get(next).map(|(spine, _)| Command::Spine(*spine));
    }
    let dot = hovered?;
    match holds(dot) {
        Some(_) => None,
        None => dot.first().map(|spine| Command::Spine(*spine)),
    }
}

/// A `marker` dot for each place that spines lie at.
pub(super) fn draw(scene: &mut SceneContent, table: &Table<'_>, spines: &[(PaperPoint, DVec2)]) {
    for dot in dots(spines) {
        scene.marks.push(Mark { at: table.bench.to_world(dot[0].1), kind: MarkKind::SnapTarget });
    }
}

/// Beside a dot that holds several spines, how many, in the window: in an
/// area of its own that takes no pointer, since the paper is painted over
/// the screen's own layer.
pub(super) fn label(ui: &Ui, view: Rect, to_window: &dyn Fn(DVec2) -> Option<Pos2>, spines: &[(PaperPoint, DVec2)]) {
    let counts: Vec<(Pos2, usize)> = dots(spines)
        .into_iter()
        .filter(|dot| dot.len() > 1)
        .filter_map(|dot| Some((to_window(dot[0].1)?, dot.len())))
        .collect();
    if counts.is_empty() {
        return;
    }
    let area = egui::Area::new(Id::unique("fold-spine-counts")).order(Order::Middle).fixed_pos(view.min);
    area.interactable(false).show(ui.ctx(), |ui| {
        let painter = ui.painter().with_clip_rect(view);
        for (at, count) in counts {
            // On a pill of paper, so that it reads on the board as on paper.
            let font = egui::FontId::proportional(theme::TEXT_SMALL);
            let galley = painter.layout_no_wrap(count.to_string(), font, theme::INK);
            let text = Align2::LEFT_BOTTOM.anchor_size(at + egui::vec2(9.0, -9.0), galley.size());
            let pill = text.expand2(egui::vec2(4.0, 1.0));
            painter.rect(
                pill,
                pill.height() / 2.0,
                theme::PAPER,
                egui::Stroke::new(1.0, theme::INK),
                egui::StrokeKind::Inside,
            );
            painter.galley(text.min, galley, theme::INK);
        }
    });
}

#[cfg(test)]
mod tests {
    use paper_fold::{
        Direction, FlapChoice, LineSpec, Packet, Paper, ReverseWay, SquashError, Step, WhyNoSpine, fold_step, squash,
    };

    use super::*;

    /// Dice as in `paper_fold`'s random programs.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, sides: usize) -> usize {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 33) as usize % sides
        }

        fn line(&mut self, packet: &Packet) -> LineSpec {
            let marks = packet.landmarks();
            let mut mark = || marks[self.below(marks.len())].point;
            let (a, b) = (mark(), mark());
            if self.below(3) == 0 { LineSpec::PointOnto { moving: a, target: b } } else { LineSpec::Through(a, b) }
        }

        fn direction(&mut self) -> Direction {
            if self.below(2) == 0 { Direction::Valley } else { Direction::Mountain }
        }

        fn flaps(&mut self) -> FlapChoice {
            if self.below(3) == 0 { FlapChoice::Only(vec![0]) } else { FlapChoice::All }
        }
    }

    /// The spines of every `Several` refusal of squashes and reverse folds
    /// in random programs built like `paper_fold`'s: about a third of them
    /// have two spines at one dot (R30). Each spine is reached by presses on
    /// its dot, a millimetre to the point, and no press folds on the way.
    #[test]
    fn every_spine_in_random_programs_is_reached_by_presses_on_its_dot() {
        let to_window = |at: DVec2| Some(Pos2::new((at.x * 1000.0) as f32, (at.y * 1000.0) as f32));
        let (mut refusals, mut shared) = (0, 0);
        let mut check = |packet: &Packet, candidates: &[PaperPoint]| {
            let spines: Vec<(PaperPoint, DVec2)> =
                candidates.iter().filter_map(|&spine| Some((spine, packet.locate(spine)?))).collect();
            refusals += 1;
            shared += usize::from(dots(&spines).len() < spines.len());
            for &(spine, place) in &spines {
                let mut selected = None;
                for _ in 0..spines.len() {
                    let dot = at(&spines, &to_window, 12.0, to_window(place).expect("shown")).expect("a dot");
                    match command(&spines, selected, Some(&dot), None, None, None, 0) {
                        Some(Command::Spine(next)) => selected = Some(next),
                        other => panic!("a press on a dot gave {other:?}"),
                    }
                    if selected == Some(spine) {
                        break;
                    }
                }
                assert_eq!(selected, Some(spine), "presses on its dot reach every spine of {spines:?}");
            }
        };
        let mut dice = Dice(7);
        for _ in 0..400 {
            let mut packet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
            for round in 0..9 {
                let hinge = dice.line(&packet);
                let (flaps, direction) = (dice.flaps(), dice.direction());
                if let Err(SquashError::Flap(FoldError::NoSpine { why: WhyNoSpine::Several, candidates, .. })) =
                    squash(&packet, &hinge, &flaps, direction, None)
                {
                    check(&packet, &candidates);
                }
                let line = dice.line(&packet);
                let (direction, flaps, kind) = (dice.direction(), dice.flaps(), dice.below(10));
                let way = if dice.below(2) == 0 { ReverseWay::Inside } else { ReverseWay::Outside };
                let step = if round < 2 || kind < 6 {
                    Step::Fold { line, direction, flaps }
                } else {
                    Step::Reverse { line, way, flaps, spine: None }
                };
                match fold_step(&packet, &step) {
                    Ok(next) => packet = next,
                    Err(FoldError::NoSpine { why: WhyNoSpine::Several, candidates, .. }) => check(&packet, &candidates),
                    Err(_) => {}
                }
                if packet.facets().len() > 120 {
                    break;
                }
            }
        }
        assert!(refusals > 100 && shared > 50, "{refusals} refusals, {shared} with spines at one dot");
    }
}
