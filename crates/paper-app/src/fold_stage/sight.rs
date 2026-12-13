//! What the screen derives from the packet in the view.
//!
//! Finding the points, the creases and the layers of a packet asks the
//! engine, and a sheet with sixty creases has thousands of points. So the
//! screen derives them once and keeps them in a [`Sight`].
//!
//! **One owner, one rule.** `FoldState` owns the sight. It is derived anew
//! when what it is a sight of changes: the steps, paper or mirror line of
//! the program, the number of steps shown, the side the paper is seen from,
//! or whether the points every 5 mm are asked for. Nothing else writes it.
//!
//! A proposal, the answer of the engine to a fold line, is kept the same
//! way for as long as the line, the flaps, the kind of fold and "Mirror"
//! stay as they are: a line that waits for its button is asked about once.

use std::sync::Arc;

use paper_fold::{
    Asymmetry, Bend, Crease, CreaseKind, FoldProgram, MirrorLine, Packet, PaperPoint, Shape, ViewFrom, preview_step,
    symmetry,
};
use paper_geom::{ConvexPolygon, DVec2, Line2};

use super::panels::Emphasis;
use super::pick::{Picks, Ticks};
use super::propose::{Draft, FlapPick, Kind, Offered, Pick};
use super::settle::{self, Edit};
use super::steps::{Entry, Insight, entry_of};
use crate::plane::Plane;

/// Two points of the paper closer than this are one, in metres.
const SAME_POINT: f64 = 1e-6;

/// What a sight is a sight of.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    /// The version of the program's steps, see [`Insight::version`].
    program: u64,
    steps: usize,
    ticks: Ticks,
    side: ViewFrom,
}

/// A value kept for as long as its key stays the same.
#[derive(Debug, Clone)]
pub struct Memo<K, V>(Option<(K, V)>);

impl<K, V> Default for Memo<K, V> {
    fn default() -> Self {
        Memo(None)
    }
}

impl<K: PartialEq, V> Memo<K, V> {
    /// The value for `key`: the one kept, or a new one from `make`.
    pub fn get(&mut self, key: K, make: impl FnOnce() -> V) -> &V {
        if self.0.as_ref().is_none_or(|(kept, _)| *kept != key) {
            self.0 = Some((key, make()));
        }
        let (_, value) = self.0.as_ref().expect("just filled");
        value
    }

    /// The value kept, whatever its key.
    #[cfg(test)]
    pub fn value(&self) -> Option<&V> {
        self.0.as_ref().map(|(_, value)| value)
    }
}

/// A fold line as the engine is asked about it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Asked {
    pub draft: Draft,
    pub pick: Pick,
    pub kind: Kind,
    pub mirror: Option<MirrorLine>,
}

/// A bend line as the engine is asked about it: among these bends.
#[derive(Debug, Clone, PartialEq)]
pub struct AskedBend {
    pub draft: Draft,
    pub flaps: FlapPick,
    pub mirror: Option<MirrorLine>,
    pub among: Vec<Bend>,
}

/// What the screen shows of one packet, seen from one side.
#[derive(Debug, Clone, Default)]
pub struct Sight {
    of: Option<Shown>,
    /// What the pointer can take hold of.
    pub picks: Arc<Picks>,
    /// The guide lines that show on the side seen, on the packet.
    pub guides: Vec<(DVec2, DVec2)>,
    /// The mirror line where it shows on the side seen, on the packet.
    pub mirror: Vec<(DVec2, DVec2)>,
    /// The most layers that lie on each other at one place.
    pub layers: usize,
    /// The creases of the paper, those of the entry shown last marked.
    pub creases: Vec<(Crease, Emphasis)>,
    /// The line of the entry shown last on the unfolded sheet, if it is one
    /// line: what "Set as mirror line" takes.
    pub line_shown: Option<(PaperPoint, PaperPoint)>,
    /// True if the entry shown last can be made the other way: the engine
    /// folds the plane with it turned.
    pub turns: bool,
    pub proposal: Memo<Asked, super::propose::Proposal>,
    /// The answer for the choice of flaps under the pointer.
    pub hovered: Memo<Asked, super::propose::Proposal>,
    pub choices: Memo<Asked, Vec<super::propose::Choice>>,
    /// Which moves the line that waits can make, see [`super::propose::moves`].
    pub moves: Memo<Asked, Vec<Offered>>,
    /// The spines a reverse fold or a squash of the line that waits can
    /// open at, where the engine names several (D113), see
    /// [`super::folding::spines_of`].
    pub spines: Memo<Asked, Vec<(PaperPoint, DVec2)>>,
    pub bend: Memo<AskedBend, super::shaping::BendProposal>,
    /// The places a point carried onto a line can land (D121), see
    /// [`super::carry::landings`].
    pub landings: Memo<super::carry::Carry, super::carry::Landings>,
    /// The first fold of the paper shown that has no mirror image, see
    /// [`Sight::lone_fold`].
    lone_fold: Memo<(), Option<usize>>,
    /// The handles of the shaped plane (D128), for its shape and the pairs
    /// shaped apart: finding them shapes the plane once per slider.
    pub handles: Memo<(Shape, super::steps::Apart), Arc<Vec<super::handles::Handle>>>,
}

impl Sight {
    /// Brings the sight up to date with the paper after `steps` steps of
    /// the plane, seen from `side`. `insight` is up to date with the plane.
    pub fn refresh(&mut self, plane: &Plane, insight: &Insight, steps: usize, ticks: Ticks, side: ViewFrom) {
        let shown = Shown { program: insight.version(), steps, ticks, side };
        if self.of == Some(shown) {
            return;
        }
        let packet = plane.packet_after(steps);
        let mirror = plane.program().mirror.on_paper(packet.paper());
        let last =
            steps.checked_sub(1).and_then(|step| entry_of(&insight.entries, step)).map(|at| &insight.entries[at]);
        *self = Sight {
            of: Some(shown),
            picks: Arc::new(Picks::of(packet, ticks, side)),
            guides: on_the_side_seen(packet, side, guide_lines(packet)),
            mirror: on_the_side_seen(packet, side, mirror.map(|line| pieces_of(packet, &line)).unwrap_or_default()),
            layers: packet.thickest_place().layers,
            creases: creases_shown(plane, &insight.entries, steps),
            line_shown: last
                .filter(|entry| entry.steps.len() == 1)
                .and_then(|entry| line_on_paper(plane, entry.steps.start)),
            turns: last.is_some_and(|entry| settle::can_be_made(plane.program(), &Edit::Turn(entry.steps.clone()))),
            proposal: Memo::default(),
            hovered: Memo::default(),
            choices: Memo::default(),
            moves: Memo::default(),
            spines: Memo::default(),
            bend: Memo::default(),
            landings: Memo::default(),
            lone_fold: Memo::default(),
            handles: Memo::default(),
        };
    }

    /// The step of the first fold of the paper shown that has no mirror
    /// image and is not its own: the fold that keeps "Mirror" from finding
    /// the mirror image of a new fold, when the engine answers
    /// `NoPartner::PacketNotSymmetric`. Found the first time it is asked
    /// for, as it folds the steps shown again.
    pub fn lone_fold(&mut self, plane: &Plane) -> Option<usize> {
        let steps = self.of?.steps;
        *self.lone_fold.get((), || {
            let mut shown = FoldProgram { shape: Shape::default(), ..plane.program().clone() };
            shown.truncate_steps(steps);
            match symmetry(&shown).ok()?.broken? {
                Asymmetry::Step { step } => Some(step),
                Asymmetry::Hinges { .. } | Asymmetry::Bend { .. } => None,
            }
        })
    }
}

/// The guide lines of a packet, on the paper.
fn guide_lines(packet: &Packet) -> Vec<(DVec2, DVec2)> {
    let guides = packet.creases().into_iter().filter(|crease| crease.kind == CreaseKind::Guide);
    guides.map(|crease| (crease.from, crease.to)).collect()
}

/// The pieces of a line of the paper on the facets of a packet, on the
/// paper.
fn pieces_of(packet: &Packet, line: &Line2) -> Vec<(DVec2, DVec2)> {
    let facets = packet.facets().iter();
    facets
        .filter_map(|facet| facet.outline.line_interval(line))
        .map(|(enter, exit)| (line.at(enter), line.at(exit)))
        .collect()
}

/// The parts of stretches of the paper that the viewer sees: where the
/// paper of the stretch is the layer on that side. Each stretch lies on one
/// facet. On the packet.
fn on_the_side_seen(packet: &Packet, side: ViewFrom, stretches: Vec<(DVec2, DVec2)>) -> Vec<(DVec2, DVec2)> {
    let outlines: Vec<ConvexPolygon> = packet.facets().iter().map(paper_fold::Facet::packet_outline).collect();
    let mut seen = Vec::new();
    for (from, to) in stretches {
        let ends = packet.locate(PaperPoint(from)).zip(packet.locate(PaperPoint(to)));
        let Some((line, length)) = ends.and_then(|(a, b)| Some((Line2::through(a, b)?, a.distance(b)))) else {
            continue;
        };
        // Another layer covers the stretch from where it enters that
        // layer's outline to where it leaves it.
        let mut cuts = vec![0.0, length];
        for (enter, exit) in outlines.iter().filter_map(|outline| outline.line_interval(&line)) {
            cuts.extend([enter.clamp(0.0, length), exit.clamp(0.0, length)]);
        }
        cuts.sort_by(f64::total_cmp);
        for part in cuts.windows(2).filter(|part| part[1] - part[0] > SAME_POINT) {
            let middle = (part[0] + part[1]) / 2.0;
            let on_paper = from.lerp(to, middle / length);
            let first = packet.layers_at(line.at(middle), side).first().map(|layer| layer.point.0);
            if first.is_some_and(|first| first.distance(on_paper) < SAME_POINT) {
                seen.push((line.at(part[0]), line.at(part[1])));
            }
        }
    }
    seen
}

/// The creases of the paper after `shown` steps, those of the entry shown
/// last marked as the newest.
fn creases_shown(plane: &Plane, entries: &[Entry], shown: usize) -> Vec<(Crease, Emphasis)> {
    let before = shown.checked_sub(1).and_then(|step| entry_of(entries, step)).map(|at| entries[at].steps.start);
    let earlier = before.map_or_else(Vec::new, |before| plane.packet_after(before).creases());
    let creases = plane.packet_after(shown).creases();
    let emphasis = |crease: &Crease| {
        if before.is_some() && !lies_on_one_of(&earlier, crease) { Emphasis::Newest } else { Emphasis::Plain }
    };
    creases.into_iter().map(|crease| (crease, emphasis(&crease))).collect()
}

/// The creases the steps from `from` up to `to` made, on the sheet: what a
/// slider of the Shape step opens (row 102).
pub(super) fn creases_made(plane: &Plane, from: usize, to: usize) -> Vec<Crease> {
    let earlier = plane.packet_after(from).creases();
    plane.packet_after(to).creases().into_iter().filter(|crease| !lies_on_one_of(&earlier, crease)).collect()
}

/// Whether `crease` lies on a crease of the same kind among `earlier`: a
/// crease a step made lies on none from before it.
fn lies_on_one_of(earlier: &[Crease], crease: &Crease) -> bool {
    let middle = (crease.from + crease.to) / 2.0;
    earlier.iter().any(|old| old.kind == crease.kind && distance_to_segment(middle, old.from, old.to) < SAME_POINT)
}

fn distance_to_segment(point: DVec2, from: DVec2, to: DVec2) -> f64 {
    let along = to - from;
    let share = ((point - from).dot(along) / along.length_squared().max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    point.distance(from + along * share)
}

/// The line of the step at `step` on the unfolded sheet, as two points of
/// the paper. `None` if the step cannot be folded.
fn line_on_paper(plane: &Plane, step: usize) -> Option<(PaperPoint, PaperPoint)> {
    let packet = plane.packet_after(step);
    let line = preview_step(packet, plane.program().steps.get(step)?).ok()?.line.line;
    // The longest stretch of the line on one facet; a line across several
    // layers is straight on each, but not from one to the next.
    let stretches = packet.facets().iter().filter_map(|facet| {
        let (enter, exit) = facet.packet_outline().line_interval(&line)?;
        Some((facet, enter, exit))
    });
    let (facet, enter, exit) = stretches.max_by(|a, b| (a.2 - a.1).total_cmp(&(b.2 - b.1)))?;
    let on_paper = |along: f64| PaperPoint(facet.placement.inverse().apply(line.at(along)));
    Some((on_paper(enter), on_paper(exit)))
}

#[cfg(test)]
mod tests {
    use paper_fold::Preset;

    use super::*;
    use crate::plane::Origin;

    fn sight_of(plane: &Plane, steps: usize) -> Sight {
        let mut insight = Insight::default();
        insight.refresh(plane);
        let mut sight = Sight::default();
        sight.refresh(plane, &insight, steps, Ticks::Off, ViewFrom::Above);
        sight
    }

    #[test]
    fn the_creases_of_the_entry_shown_last_are_the_newest() {
        let plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        // After the first pair of corner folds: its two creases are new, the
        // guide line down the middle is not.
        let shown = sight_of(&plane, 3).creases;
        let newest: Vec<&Crease> =
            shown.iter().filter(|(_, emphasis)| *emphasis == Emphasis::Newest).map(|(crease, _)| crease).collect();
        assert_eq!(newest.len(), 2, "{shown:?}");
        assert!(newest.iter().all(|crease| crease.kind == CreaseKind::Valley));
        assert!(
            shown.iter().any(|(crease, emphasis)| crease.kind == CreaseKind::Guide && *emphasis == Emphasis::Plain)
        );
        assert!(sight_of(&plane, 0).creases.is_empty());
    }

    #[test]
    fn the_centre_fold_of_the_dart_gives_the_centre_line_as_a_mirror_line() {
        let plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        let (from, to) = line_on_paper(&plane, 5).expect("the centre fold folds");
        assert!((from.0.x - 0.105).abs() < 1e-9 && (to.0.x - 0.105).abs() < 1e-9, "{from:?} {to:?}");
        assert!((from.0.y - to.0.y).abs() > 0.1);
    }

    /// The mirror line shows on the paper where the viewer sees the layer
    /// it runs on: all along the sheet, and under a flap folded over it
    /// only from the other side.
    #[test]
    fn the_mirror_line_shows_where_the_viewer_sees_its_paper() {
        let plane = Plane::new(Origin::Preset(Preset::NakamuraLock));
        let length = |pieces: &[(DVec2, DVec2)]| pieces.iter().map(|(from, to)| from.distance(*to)).sum::<f64>();
        let on_the_sheet = sight_of(&plane, 0).mirror;
        assert!((length(&on_the_sheet) - 0.297).abs() < 1e-9, "{on_the_sheet:?}");
        assert!(on_the_sheet.iter().all(|(from, to)| (from.x - 0.105).abs() < 1e-9 && (to.x - 0.105).abs() < 1e-9));
        // After the roof is folded down over the walls, it covers the line
        // on the walls from above: the line shows on the roof, and below it.
        let mut insight = Insight::default();
        insight.refresh(&plane);
        let mut below = Sight::default();
        below.refresh(&plane, &insight, 4, Ticks::Off, ViewFrom::Below);
        let above = sight_of(&plane, 4).mirror;
        assert!((length(&above) - 0.192).abs() < 1e-6, "on the roof and on the wall below its tip: {above:?}");
        assert!((length(&below.mirror) - 0.192).abs() < 1e-6, "from below the walls show it: {:?}", below.mirror);
    }

    #[test]
    fn a_memo_makes_its_value_once_per_key() {
        let mut memo: Memo<u8, u32> = Memo::default();
        let mut made = 0;
        for key in [1, 1, 2, 2, 1] {
            let _ = memo.get(key, || {
                made += 1;
                made
            });
        }
        assert_eq!(made, 3);
    }
}
