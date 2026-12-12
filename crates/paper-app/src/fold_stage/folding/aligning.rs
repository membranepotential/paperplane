//! The tool "Align" in the Fold step (D112): what a frame of pointer input
//! and keys does to the line under way, what the view draws of it, and
//! what the hint line says.

use egui::Pos2;
use paper_fold::{Packet, PaperPoint};
use paper_geom::DVec2;

use super::scene::{Table, draw_grips, draw_line};
use crate::fold_stage::align::{self, Aligning, Hand, Image, Next, Said};
use crate::fold_stage::gesture::{Gesture, Grip, PointerInput, Reach};
use crate::fold_stage::hint::Said as Saying;
use crate::fold_stage::propose::{Draft, Pick, Proposal};
use crate::fold_stage::{Action, Command, FoldTool, text};
use crate::screen::{Mark, MarkKind, SceneContent};
use crate::ui::pen::Pen;
use crate::ui::widgets::Tone;

/// Half the length of the cross on a refused point, in metres.
const CROSS: f64 = 0.006;

/// What a frame of input does to `action` while "Align" is in force: the
/// action after it, and a command to give. `hover` is where a mouse
/// points over the view after moving in this frame; a finger has none.
/// `commit` is Enter, `touch` a touch screen.
pub(super) fn after(
    action: Action,
    input: &PointerInput,
    reach: &Reach<'_>,
    packet: &Packet,
    hover: Option<Pos2>,
    commit: bool,
    touch: bool,
) -> (Action, Option<Command>) {
    let action = match action {
        // A press on something to take hold of starts a new line; the one
        // that waited goes.
        Action::Line(Gesture::Proposed { .. }) | Action::Line(Gesture::Idle)
            if input.pressed.is_some_and(|at| reach.grip_at(FoldTool::Align, at, None).is_some()) =>
        {
            Action::Aligning(Aligning::default())
        }
        Action::Line(Gesture::Idle) => Action::Aligning(Aligning::default()),
        // So does a press on something to take hold of while the lines of a
        // pair show, away from them: a finger has no other way out.
        Action::Aligning(Aligning::Choosing(choice))
            if input.pressed.is_some_and(|at| {
                reach.grip_at(FoldTool::Align, at, None).is_some() && near_line(&choice, reach, at).is_none()
            }) =>
        {
            Action::Aligning(Aligning::default())
        }
        other => other,
    };
    let Action::Aligning(aligning) = action else { return (action, None) };
    let lines = |pair| align::lines_of(packet, pair, align::Side::Smaller(reach.picks));
    match aligning.after(input, reach, &lines) {
        Next::Waits(draft) => (Action::Line(Gesture::Proposed { draft, pick: Pick::default() }), None),
        Next::Aligning(Aligning::Choosing(mut choice)) => {
            // The line nearest the mouse is the strong one, and a click
            // takes the line it is near, Enter the strong one. A finger has no hover: a tap
            // makes the line nearest it strong, and a tap on the strong
            // one takes it.
            if let Some(index) = hover.and_then(|at| near_line(&choice, reach, at)) {
                choice.strong = index;
            }
            let tapped = input.clicked.and_then(|at| near_line(&choice, reach, at));
            let takes = commit || tapped.is_some_and(|index| !touch || index == choice.strong);
            if let Some(index) = tapped {
                choice.strong = index;
            }
            match (takes, choice.again.as_ref().map(|again| again.step)) {
                (true, Some(step)) => {
                    let line = choice.strong();
                    (Action::Aligning(Aligning::Choosing(choice)), Some(Command::Reland { step, line }))
                }
                (true, None) => {
                    (Action::Line(Gesture::Proposed { draft: choice.strong(), pick: Pick::default() }), None)
                }
                (false, _) => (Action::Aligning(Aligning::Choosing(choice)), None),
            }
        }
        Next::Aligning(aligning) => (Action::Aligning(aligning), None),
    }
}

/// The line of `choice` nearest `at`, if one runs within reach of it in
/// the window.
fn near_line(choice: &align::Choice, reach: &Reach<'_>, at: Pos2) -> Option<usize> {
    let on_packet = (reach.on_packet)(at)?;
    let index = choice.nearest(on_packet);
    let line = choice.lines.get(index)?.rough_line()?;
    let foot = line.at(line.param(on_packet));
    let shown = (reach.to_screen)(foot)?;
    (shown.distance(at) <= reach.within * 2.0).then_some(index)
}

/// What the pointer would take hold of, or let go on, at `hover`, or
/// where it drags.
pub(super) fn aimed(aligning: &Aligning, reach: &Reach<'_>, hover: Option<Pos2>) -> Option<Grip> {
    match aligning.hand() {
        Some(Hand::Down { grip, pointer }) => {
            let here = reach.grip_at(FoldTool::Align, pointer, None);
            if here == Some(grip) {
                return Some(grip);
            }
            match grip {
                Grip::Point(_) => reach.picks.edge_at(reach.to_screen, pointer, reach.within, None).map(Grip::Edge),
                Grip::Edge(_) => reach.picks.anchor_at(reach.to_screen, pointer, reach.within).map(Grip::Point),
                Grip::Spot(_) => None,
            }
        }
        Some(Hand::Up) => hover.and_then(|at| reach.grip_at(FoldTool::Align, at, None)),
        Some(Hand::Lost) | None => None,
    }
}

/// Draws the line under way: what can be taken, what the first action
/// fixed in marker, the lines of a pair in pencil, a refused pair in red.
pub(super) fn draw(scene: &mut SceneContent, table: &Table<'_>, aligning: &Aligning, aimed: Option<Grip>) {
    let held = aligning.hand().and_then(Hand::grip);
    match aligning {
        Aligning::Start(_) => draw_grips(scene, table, FoldTool::Align, held, aimed),
        Aligning::Half { first, .. } => {
            draw_said(scene, table, first, Pen::MARKER);
            draw_grips(scene, table, FoldTool::Align, held, aimed);
        }
        Aligning::Refused { unfixed, .. } => {
            for said in &unfixed.said {
                draw_said(scene, table, said, Pen::PROBLEM);
            }
            draw_grips(scene, table, FoldTool::Align, held, aimed);
        }
        Aligning::Choosing(choice) => {
            for (index, draft) in choice.lines.iter().enumerate() {
                if let (false, Some(line)) = (index == choice.strong, draft.rough_line()) {
                    draw_line(scene, table, &line, Pen::PENCIL);
                }
            }
            // The landing the step stored and the nearest one now (D112).
            let landings = choice.again.iter().flat_map(|again| [Some(again.stored), again.nearest]);
            for landing in landings.flatten() {
                mark_landing(scene, table, landing);
            }
        }
    }
}

fn mark_landing(scene: &mut SceneContent, table: &Table<'_>, at: PaperPoint) {
    if let Some(on_packet) = table.packet.locate(at) {
        scene.marks.push(Mark { at: table.bench.to_world(on_packet), kind: MarkKind::SnapTarget });
    }
}

/// Draws the points and lines one action took, with `pen`: a point in
/// marker as a dot, in red as a cross.
fn draw_said(scene: &mut SceneContent, table: &Table<'_>, said: &Said, pen: Pen) {
    for (from, to) in said.lines() {
        scene.polyline(&[table.bench.to_world(from), table.bench.to_world(to)], pen);
    }
    for at in said.points() {
        if pen == Pen::MARKER {
            scene.marks.push(Mark { at: table.bench.to_world(at), kind: MarkKind::SnapTarget });
        } else {
            for arm in [DVec2::new(CROSS, CROSS), DVec2::new(CROSS, -CROSS)] {
                scene.polyline(&[table.bench.to_world(at - arm), table.bench.to_world(at + arm)], pen);
            }
        }
    }
}

/// What the hint line says while a line of "Align" is under way. `None`
/// where the words at rest apply, or the reason a strong line is refused.
pub(super) fn doing(aligning: &Aligning, proposal: Option<&Proposal>, touch: bool) -> Option<Saying> {
    // A line chosen again without its mirror image says why itself: with
    // "Mirror" on, the pair's refusal would tell the player to switch it
    // off, which choosing again does not need.
    let kept = matches!(aligning, Aligning::Choosing(choice)
        if choice.again.as_ref().is_some_and(|again| matches!(again.images[choice.strong], Image::Kept(_))));
    if matches!(proposal, Some(Err(_))) && !kept {
        return None;
    }
    let guide = |said: String| Some((said, Tone::Guide));
    match aligning {
        Aligning::Start(Hand::Down { .. }) | Aligning::Half { hand: Hand::Down { .. }, .. } => {
            guide(text::ALIGN_DRAG.to_owned())
        }
        Aligning::Refused { hand: Hand::Down { .. }, .. } => guide(text::ALIGN_DRAG.to_owned()),
        Aligning::Start(_) => None,
        Aligning::Half { first, .. } => guide(text::align_half(first, touch)),
        Aligning::Refused { unfixed, .. } => Some((text::align_refused(&unfixed.why).to_owned(), Tone::Problem)),
        Aligning::Choosing(choice) => match &choice.again {
            Some(again) => guide(text::align_again(choice.lines.len(), touch, &again.images[choice.strong])),
            None => guide(text::align_choose(choice.lines.len(), touch)),
        },
    }
}

/// The line the strong one of the lines of a pair would make, to preview.
pub(super) fn strong(action: &Action) -> Option<(Draft, Pick)> {
    match action {
        Action::Aligning(Aligning::Choosing(choice)) => Some((choice.strong(), Pick::default())),
        _ => None,
    }
}
