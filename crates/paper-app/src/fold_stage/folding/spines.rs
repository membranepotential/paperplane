//! The spines of a reverse fold or a squash whose tip can open at several
//! folds (D113): the engine names them, the view marks them, and the
//! player previews and takes one.

use egui::Pos2;
use paper_fold::{FoldError, Packet, PaperPoint, WhyNoSpine};
use paper_geom::DVec2;

use super::scene::Table;
use crate::fold_stage::propose::{Pick, Proposal, Why};
use crate::fold_stage::{Command, Way};
use crate::screen::{Mark, MarkKind, SceneContent};

/// Two spines closer than this on the packet are one dot, in metres.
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

/// The spine whose dot lies within `within` points of `at` in the window.
/// Of two at one place, the first.
pub(super) fn at(
    spines: &[(PaperPoint, DVec2)],
    to_window: &dyn Fn(DVec2) -> Option<Pos2>,
    within: f32,
    at: Pos2,
) -> Option<PaperPoint> {
    let near = |on_packet: DVec2| to_window(on_packet).is_some_and(|shown| shown.distance(at) <= within);
    spines.iter().find(|(_, on_packet)| near(*on_packet)).map(|(spine, _)| *spine)
}

/// What the player does with the spines of the line that waits with
/// `pick`: a click on a dot folds at it if its preview, `preview`, shows
/// a fold, else makes it the spine the line opens at; the arrow keys make
/// the next one so. `keep` is the steps shown, which the fold keeps.
pub(super) fn command<'a>(
    spines: &[(PaperPoint, DVec2)],
    pick: Pick,
    clicked: Option<PaperPoint>,
    walk: Option<Way>,
    preview: impl Fn(PaperPoint) -> Option<&'a Proposal>,
    keep: usize,
) -> Option<Command> {
    if let Some(spine) = clicked {
        return Some(match preview(spine) {
            Some(Ok(offer)) => Command::Fold { steps: offer.steps.clone(), keep },
            _ => Command::Spine(spine),
        });
    }
    let count = spines.len();
    let now = spines.iter().position(|(spine, _)| Some(*spine) == pick.spine());
    let next = match (walk?, now) {
        (Way::Forward, Some(at)) => (at + 1) % count,
        (Way::Back, Some(at)) => (at + count - 1) % count,
        (Way::Forward, None) => 0,
        (Way::Back, None) => count.checked_sub(1)?,
    };
    spines.get(next).map(|(spine, _)| Command::Spine(*spine))
}

/// A `marker` dot on each spine; two at one place are one dot.
pub(super) fn draw(scene: &mut SceneContent, table: &Table<'_>, spines: &[(PaperPoint, DVec2)]) {
    let mut drawn: Vec<DVec2> = Vec::new();
    for &(_, on_packet) in spines {
        if drawn.iter().all(|done| done.distance(on_packet) > ONE_DOT) {
            drawn.push(on_packet);
            scene.marks.push(Mark { at: table.bench.to_world(on_packet), kind: MarkKind::SnapTarget });
        }
    }
}
