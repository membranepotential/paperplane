//! Choosing a fold line with the pointer.
//!
//! Every tool takes two things: two points, two edges, or the two ends of a
//! free line. The player gives them in one of two ways, with a mouse or a
//! finger alike:
//!
//! - press on the first, drag, and let go on the second; or
//! - click the first, then press on the second.
//!
//! The result is a [`Draft`] that stays on screen until the player folds it,
//! picks another line, or cancels.

use egui::Pos2;
use paper_fold::PaperPoint;
use paper_geom::{DVec2, Line2};

use super::FoldTool;
use super::carry::Carry;
use super::pick::{Anchor, Edge, Picks};
use super::propose::Draft;

/// A free line shorter than this is no line, in metres.
const SHORTEST_FREE_LINE: f64 = 0.005;

/// Two places of the packet closer than this are one, in metres.
const SAME_PLACE: f64 = 1e-6;

/// The share of the snap distance within which a landmark is right under
/// the pointer.
const NEAR: f32 = 0.5;

/// The share of the snap distance within which an edge is right under the
/// pointer: 4 points with a mouse, 7 with a finger.
const ON_EDGE: f32 = 0.35;

/// The share of the snap distance a pointer may move between going down
/// and coming up and still have clicked: 6 points with a mouse, 10 with a
/// finger.
const CLICK_SLACK: f32 = 0.5;

/// What the pointer holds: one of the two things a tool takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grip {
    Point(Anchor),
    Edge(Edge),
    /// An end of a free line, on the packet.
    Spot(DVec2),
}

impl Grip {
    fn same_place(&self, other: &Grip) -> bool {
        match (self, other) {
            (Grip::Point(a), Grip::Point(b)) => a.on_packet.distance(b.on_packet) < SAME_PLACE,
            (Grip::Edge(a), Grip::Edge(b)) => a.same_place(b),
            (Grip::Spot(a), Grip::Spot(b)) => a.distance(*b) < SHORTEST_FREE_LINE,
            _ => false,
        }
    }
}

/// How far the player is with a fold line. `P` is what the player chose
/// for the line besides where it runs: a [`super::propose::Pick`] for a
/// fold line, the flaps alone for a bend line.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Gesture<P> {
    #[default]
    Idle,
    /// The first thing is chosen by a click; the second is awaited.
    Chosen(Grip),
    /// The pointer is down on the first thing and drags it. `pointer` is
    /// where it is now, in the window.
    Dragging { grip: Grip, pointer: Pos2 },
    /// The line is chosen and shown; it waits for "Fold".
    Proposed { draft: Draft, pick: P },
    /// A drag was taken away while the pointer was still down, as when the
    /// window lost the keyboard. The rest of the press does nothing: it
    /// folds nothing and does not turn the view.
    Lost,
    /// The pointer went down at `at`, on a point at a measure along an
    /// edge. If it comes up where it went down, that was a click, which
    /// chooses the point. If it moves away, the press is a drag on the
    /// paper and turns the view: a folded packet has edges all over, and a
    /// turn of the view must not catch on them. So the gesture does not
    /// hold the pointer. `kept` is the line that waited before the press.
    Touched { grip: Grip, at: Pos2, kept: Option<(Draft, P)> },
}

/// What the pointer did on the 3D view in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointerInput {
    /// The main button or a finger went down on the view in this frame, here.
    pub pressed: Option<Pos2>,
    /// Where the pointer is while it is held down, having gone down on the view.
    pub held: Option<Pos2>,
    /// The main button or the finger came up in this frame.
    pub released: bool,
    /// The drag ended without the player letting go: the pointer left the
    /// window, a second finger came down, or the window lost the keyboard.
    pub cancelled: bool,
    /// The player clicked or tapped the view in this frame, here, on
    /// nothing the pointer takes hold of: the press went to the camera.
    pub clicked: Option<Pos2>,
}

/// What the pointer can reach: the things to take hold of, and how the
/// packet appears in the window.
pub struct Reach<'a> {
    pub picks: &'a Picks,
    /// Where a point of the packet appears in the window.
    pub to_screen: &'a dyn Fn(DVec2) -> Option<Pos2>,
    /// The point of the packet's plane under a window position.
    pub on_packet: &'a dyn Fn(Pos2) -> Option<DVec2>,
    /// The pointer snaps to a point or an edge within this distance, in points.
    pub within: f32,
    /// The player holds the key for a free hand: the ends of a free line
    /// snap to nothing.
    pub free_hand: bool,
    /// Where the screen shows the layers of a place apart (the shaped
    /// plane, D114): the point of the sheet of the layer the pointer took
    /// at a place of the packet. Without it a point is the top layer's.
    pub layer: Option<&'a dyn Fn(DVec2, Pos2) -> Option<PaperPoint>>,
}

impl std::fmt::Debug for Reach<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reach").field("within", &self.within).finish_non_exhaustive()
    }
}

impl Reach<'_> {
    /// What `tool` takes hold of at `pointer`: the first thing of a line if
    /// `first` is `None`, else the second, which lies elsewhere.
    pub fn grip_at(&self, tool: FoldTool, pointer: Pos2, first: Option<&Grip>) -> Option<Grip> {
        let grip = match tool {
            // A landmark near the pointer first. Else a point at a measure
            // along the edge or crease right under the pointer; else a
            // landmark farther away. So a landmark keeps its priority, and
            // between two landmarks that lie close together an edge can
            // still be taken. An edge is taken only right under the
            // pointer: a folded packet has edges all over, and a drag
            // that starts on the paper beside them turns the view.
            FoldTool::PointToPoint | FoldTool::TwoPoints => {
                let near = self.within * NEAR;
                let landmark = |within: f32| self.picks.anchor_at(self.to_screen, pointer, within);
                let measured = |within: f32| {
                    let on_packet = (self.on_packet)(pointer)?;
                    self.picks.measured_at(self.to_screen, pointer, on_packet, within)
                };
                let point =
                    landmark(near).or_else(|| measured(self.within * ON_EDGE)).or_else(|| landmark(self.within));
                let point = point?;
                let layer = self.layer.and_then(|layer| layer(point.on_packet, pointer));
                Grip::Point(layer.map_or(point, |layer| Anchor { point: layer, ..point }))
            }
            // "Align" takes a landmark right under the pointer, else an
            // edge or a crease, else a landmark farther away (D112). It
            // takes no point at a measure: there a click means the edge.
            FoldTool::Align => {
                let landmark = |within: f32| self.picks.anchor_at(self.to_screen, pointer, within).map(Grip::Point);
                let edge = || self.picks.edge_at(self.to_screen, pointer, self.within, None).map(Grip::Edge);
                landmark(self.within * NEAR).or_else(edge).or_else(|| landmark(self.within))?
            }
            FoldTool::EdgeToEdge => {
                let taken = match first {
                    Some(Grip::Edge(edge)) => Some(edge),
                    _ => None,
                };
                Grip::Edge(self.picks.edge_at(self.to_screen, pointer, self.within, taken)?)
            }
            FoldTool::Free => {
                // An end of a free line snaps to a point nearby, and the
                // line to parallel or square to an edge, unless the player
                // asks for a free hand.
                let raw = (self.on_packet)(pointer);
                let on_a_point = || Some(self.picks.anchor_at(self.to_screen, pointer, self.within)?.on_packet);
                let square = || match first {
                    Some(Grip::Spot(from)) => self.picks.squared(*from, raw?),
                    _ => None,
                };
                let snapped = if self.free_hand { None } else { on_a_point().or_else(square) };
                let spot = snapped.or(raw)?;
                // The line starts on the paper; beside it the pointer turns the view.
                if first.is_none() && !self.picks.on_paper(spot) {
                    return None;
                }
                Grip::Spot(spot)
            }
        };
        first.is_none_or(|first| !first.same_place(&grip)).then_some(grip)
    }

    /// The edge after `current` among those that lie under the pointer:
    /// the next longer one, and after the longest the shortest again.
    fn next_edge_at(&self, pointer: Pos2, current: &Edge) -> Edge {
        let there = self.picks.edges_at(self.to_screen, pointer, self.within, None);
        let at = there.iter().position(|edge| edge.same_place(current));
        at.and_then(|at| there.get((at + 1) % there.len())).copied().unwrap_or(*current)
    }

    /// The second thing of a line whose first is `first`, at `pointer`.
    /// `None` while the pointer is still on the first thing: where edges
    /// lie on each other, the pointer has not left the first for the next.
    fn second_at(&self, tool: FoldTool, pointer: Pos2, first: &Grip) -> Option<Grip> {
        let still_there = self.grip_at(tool, pointer, None).is_some_and(|here| here.same_place(first));
        if still_there { None } else { self.grip_at(tool, pointer, Some(first)) }
    }

    /// The point that a drag of "Point to point" holding `grip` carries at
    /// `pointer` onto an edge or a crease (D121): where the pointer has left
    /// the point, takes no marked point, and lies over a line of the paper
    /// that does not run through the point already.
    pub fn carried(&self, tool: FoldTool, grip: &Grip, pointer: Pos2) -> Option<Carry> {
        let (FoldTool::PointToPoint, Grip::Point(moving)) = (tool, grip) else { return None };
        // Still on the point, or on a marked point, which it is laid onto.
        let still = self.grip_at(tool, pointer, None).is_some_and(|here| here.same_place(grip));
        let marked = matches!(self.grip_at(tool, pointer, Some(grip)), Some(Grip::Point(Anchor { measure: None, .. })));
        if still || marked {
            return None;
        }
        let onto = self.picks.edge_at(self.to_screen, pointer, self.within, None)?;
        let line = Line2::through(onto.on_packet.0, onto.on_packet.1)?;
        (line.signed_distance(moving.on_packet).abs() > SAME_PLACE).then_some(Carry { moving: *moving, onto })
    }

    /// The line that `tool` makes of two things.
    pub fn draft(&self, tool: FoldTool, first: &Grip, second: &Grip) -> Option<Draft> {
        match (tool, *first, *second) {
            (FoldTool::PointToPoint, Grip::Point(moving), Grip::Point(target)) => {
                Some(Draft::PointOnto { moving, target })
            }
            (FoldTool::TwoPoints, Grip::Point(from), Grip::Point(to)) => {
                Some(Draft::Through { from, to }.with_the_smaller_side_moving(self.picks))
            }
            (FoldTool::EdgeToEdge, Grip::Edge(moving), Grip::Edge(target)) => Some(Draft::EdgeOnto { moving, target }),
            (FoldTool::Free, Grip::Spot(from), Grip::Spot(to)) => {
                Some(Draft::Free { from, to }.with_the_smaller_side_moving(self.picks))
            }
            _ => None,
        }
    }
}

impl<P: Copy + Default + PartialEq> Gesture<P> {
    /// The gesture after one frame of pointer input.
    pub fn after(self, tool: FoldTool, input: &PointerInput, reach: &Reach<'_>) -> Gesture<P> {
        let mut gesture = self;
        if input.cancelled {
            // A drag that is taken away chooses nothing. What was chosen
            // before it stays.
            return match self {
                Gesture::Dragging { .. } | Gesture::Lost if input.held.is_some() && !input.released => Gesture::Lost,
                Gesture::Dragging { .. } | Gesture::Lost => Gesture::Idle,
                Gesture::Touched { kept, .. } => waiting_again(kept),
                kept => kept,
            };
        }
        if gesture == Gesture::Lost {
            return if input.released || input.held.is_none() { Gesture::Idle } else { Gesture::Lost };
        }
        if let Some(at) = input.pressed {
            gesture = gesture.pressed(tool, at, reach);
        }
        if let (Gesture::Dragging { grip, .. }, Some(at)) = (gesture, input.held) {
            gesture = Gesture::Dragging { grip, pointer: at };
        }
        if let Gesture::Touched { grip, at, kept } = gesture {
            // In the frame in which the pointer comes up it is no longer
            // held: how far it moved was seen in the frames before.
            let moved_away = input.held.is_some_and(|held| held.distance(at) > reach.within * CLICK_SLACK);
            gesture = match (moved_away, input.released, input.held) {
                (true, ..) | (false, false, None) => waiting_again(kept),
                (false, true, _) => Gesture::Chosen(grip),
                (false, false, Some(_)) => gesture,
            };
        }
        if input.released {
            gesture = gesture.released(tool, reach);
        }
        gesture
    }

    fn pressed(self, tool: FoldTool, at: Pos2, reach: &Reach<'_>) -> Gesture<P> {
        match self {
            Gesture::Chosen(first) => match reach.second_at(tool, at, &first) {
                Some(second) => proposed(reach.draft(tool, &first, &second)),
                // A press on the first thing again keeps a point and takes
                // the next of the edges that lie there; one beside
                // everything lets go of it.
                None => match (reach.grip_at(tool, at, None), first) {
                    (Some(_), Grip::Edge(edge)) => Gesture::Chosen(Grip::Edge(reach.next_edge_at(at, &edge))),
                    (Some(_), _) => self,
                    (None, _) => Gesture::Idle,
                },
            },
            // A press beside everything leaves a shown line as it is: it
            // turns the view. So does a press on an edge, until it turns
            // out to be a click.
            Gesture::Idle
            | Gesture::Proposed { .. }
            | Gesture::Dragging { .. }
            | Gesture::Lost
            | Gesture::Touched { .. } => match reach.grip_at(tool, at, None) {
                Some(grip @ Grip::Point(Anchor { measure: Some(_), .. })) => {
                    let kept = match self {
                        Gesture::Proposed { draft, pick } => Some((draft, pick)),
                        _ => None,
                    };
                    Gesture::Touched { grip, at, kept }
                }
                Some(grip) => Gesture::Dragging { grip, pointer: at },
                None => self,
            },
        }
    }

    fn released(self, tool: FoldTool, reach: &Reach<'_>) -> Gesture<P> {
        let Gesture::Dragging { grip, pointer } = self else { return self };
        match reach.second_at(tool, pointer, &grip) {
            Some(second) => proposed(reach.draft(tool, &grip, &second)),
            // Let go where it was taken: a click, which chooses the first thing.
            None if reach.grip_at(tool, pointer, None).is_some_and(|here| here.same_place(&grip)) => {
                Gesture::Chosen(grip)
            }
            None => Gesture::Idle,
        }
    }

    /// True while the pointer belongs to the gesture and not to the camera.
    pub fn holds_the_pointer(&self) -> bool {
        matches!(self, Gesture::Dragging { .. } | Gesture::Lost)
    }

    /// The line the gesture shows: the one being dragged to where the
    /// pointer is, or the one that waits.
    pub fn draft(&self, tool: FoldTool, reach: &Reach<'_>) -> Option<(Draft, P)> {
        match self {
            Gesture::Idle | Gesture::Chosen(_) | Gesture::Lost => None,
            Gesture::Touched { kept, .. } => *kept,
            Gesture::Dragging { grip, pointer } => {
                let second = reach.second_at(tool, *pointer, grip)?;
                Some((reach.draft(tool, grip, &second)?, P::default()))
            }
            Gesture::Proposed { draft, pick } => Some((*draft, *pick)),
        }
    }

    /// The thing the pointer holds or has chosen first.
    pub fn first(&self) -> Option<Grip> {
        match self {
            Gesture::Chosen(grip) | Gesture::Dragging { grip, .. } => Some(*grip),
            Gesture::Idle | Gesture::Proposed { .. } | Gesture::Lost | Gesture::Touched { .. } => None,
        }
    }

    /// The line that waits for its button, also behind a press that may
    /// yet be a click.
    pub fn waiting(&self) -> Option<(Draft, P)> {
        match self {
            Gesture::Proposed { draft, pick } => Some((*draft, *pick)),
            Gesture::Touched { kept, .. } => *kept,
            _ => None,
        }
    }
}

/// The gesture with the line that waited before a press, if one did.
fn waiting_again<P>(kept: Option<(Draft, P)>) -> Gesture<P> {
    kept.map_or(Gesture::Idle, |(draft, pick)| Gesture::Proposed { draft, pick })
}

/// A new line waits, with what the screen suggests for it.
fn proposed<P: Default>(draft: Option<Draft>) -> Gesture<P> {
    draft.map_or(Gesture::Idle, |draft| Gesture::Proposed { draft, pick: P::default() })
}

#[cfg(test)]
mod tests {
    use paper_fold::{Packet, Paper, Preset, ViewFrom, fold};

    use super::super::pick::Ticks;
    use super::super::propose::Pick;
    use super::*;

    type Gesture = super::Gesture<Pick>;

    /// The sheet seen from above, a millimetre to the point.
    fn to_screen(at: DVec2) -> Option<Pos2> {
        Some(Pos2::new((at.x * 1000.0) as f32, (at.y * 1000.0) as f32))
    }

    fn on_packet(at: Pos2) -> Option<DVec2> {
        Some(DVec2::new(f64::from(at.x), f64::from(at.y)) / 1000.0)
    }

    fn sheet() -> Picks {
        Picks::of(&Packet::unfolded(Paper::A4_80).expect("A4 is valid"), Ticks::Off, ViewFrom::Above)
    }

    fn reach_of(picks: &Picks) -> Reach<'_> {
        Reach { picks, to_screen: &to_screen, on_packet: &on_packet, within: 12.0, free_hand: false, layer: None }
    }

    fn press(at: Pos2) -> PointerInput {
        PointerInput { pressed: Some(at), held: Some(at), ..PointerInput::default() }
    }

    fn hold(at: Pos2) -> PointerInput {
        PointerInput { held: Some(at), ..PointerInput::default() }
    }

    const LET_GO: PointerInput =
        PointerInput { pressed: None, held: None, released: true, cancelled: false, clicked: None };
    const TOP_LEFT: Pos2 = Pos2::new(2.0, 295.0);
    const TOP_MIDDLE: Pos2 = Pos2::new(104.0, 296.0);
    const NOWHERE: Pos2 = Pos2::new(60.0, 60.0);

    #[test]
    fn a_corner_dragged_onto_a_point_proposes_the_fold_that_lays_it_there() {
        let picks = sheet();
        let reach = reach_of(&picks);
        let tool = FoldTool::PointToPoint;
        let mut gesture = Gesture::Idle.after(tool, &press(TOP_LEFT), &reach);
        assert!(gesture.holds_the_pointer());
        assert!(gesture.draft(tool, &reach).is_none(), "nothing to fold while the corner is still at its place");
        gesture = gesture.after(tool, &hold(NOWHERE), &reach);
        assert!(gesture.draft(tool, &reach).is_none(), "no point lies there");
        gesture = gesture.after(tool, &hold(TOP_MIDDLE), &reach);
        assert!(matches!(gesture.draft(tool, &reach), Some((Draft::PointOnto { .. }, _))), "shown while dragging");
        gesture = gesture.after(tool, &LET_GO, &reach);
        let Gesture::Proposed { draft: Draft::PointOnto { moving, target }, .. } = gesture else {
            panic!("letting go on a point proposes the fold: {gesture:?}")
        };
        assert!(moving.point.0.distance(DVec2::new(0.0, 0.297)) < 1e-12);
        assert!(target.point.0.distance(DVec2::new(0.105, 0.297)) < 1e-12);
        // A press beside everything turns the view and keeps the line.
        assert_eq!(gesture.after(tool, &press(NOWHERE), &reach), gesture);
    }

    #[test]
    fn a_click_chooses_the_first_point_and_a_press_the_second() {
        let picks = sheet();
        let reach = reach_of(&picks);
        let tool = FoldTool::TwoPoints;
        let clicked = Gesture::Idle.after(tool, &press(TOP_LEFT), &reach).after(tool, &LET_GO, &reach);
        assert!(matches!(clicked, Gesture::Chosen(Grip::Point(_))), "{clicked:?}");
        assert_eq!(clicked.after(tool, &press(TOP_LEFT), &reach).after(tool, &LET_GO, &reach), clicked);
        let second = clicked.after(tool, &press(TOP_MIDDLE), &reach);
        assert!(matches!(second, Gesture::Proposed { draft: Draft::Through { .. }, .. }), "{second:?}");
        assert_eq!(clicked.after(tool, &press(NOWHERE), &reach), Gesture::Idle, "a press beside lets go");
        // A finger that comes down and goes up within one frame is a click too.
        let tap = PointerInput { pressed: Some(TOP_LEFT), held: None, released: true, cancelled: false, clicked: None };
        assert_eq!(Gesture::Idle.after(tool, &tap, &reach), clicked);
    }

    #[test]
    fn a_drag_that_ends_beside_everything_folds_nothing() {
        let picks = sheet();
        let reach = reach_of(&picks);
        for tool in [FoldTool::PointToPoint, FoldTool::TwoPoints] {
            let dropped = Gesture::Idle
                .after(tool, &press(TOP_LEFT), &reach)
                .after(tool, &hold(NOWHERE), &reach)
                .after(tool, &LET_GO, &reach);
            assert_eq!(dropped, Gesture::Idle);
        }
        assert_eq!(Gesture::Idle.after(FoldTool::PointToPoint, &press(NOWHERE), &reach), Gesture::Idle);
    }

    /// A folded packet has edges all over. A drag that starts on one turns
    /// the view; only a click there chooses the point on the edge.
    #[test]
    fn a_point_on_an_edge_is_chosen_by_a_click_and_a_drag_from_it_is_left_to_the_view() {
        let picks = sheet();
        let reach = reach_of(&picks);
        let tool = FoldTool::TwoPoints;
        let on_the_edge = Pos2::new(50.4, 1.0);
        let touched = Gesture::Idle.after(tool, &press(on_the_edge), &reach);
        assert!(matches!(touched, Gesture::Touched { .. }), "{touched:?}");
        assert!(!touched.holds_the_pointer(), "the view may turn");
        assert_eq!(touched.after(tool, &hold(on_the_edge + egui::vec2(30.0, 20.0)), &reach), Gesture::Idle);
        let clicked =
            touched.after(tool, &hold(on_the_edge + egui::vec2(1.0, 0.0)), &reach).after(tool, &LET_GO, &reach);
        let Gesture::Chosen(Grip::Point(anchor)) = clicked else { panic!("a click chooses the point: {clicked:?}") };
        assert!(anchor.measure.is_some());
        // A line that waits stays while the view is turned from an edge.
        let waiting = Gesture::Idle
            .after(tool, &press(TOP_LEFT), &reach)
            .after(tool, &hold(TOP_MIDDLE), &reach)
            .after(tool, &LET_GO, &reach);
        assert!(matches!(waiting, Gesture::Proposed { .. }), "{waiting:?}");
        let turning = waiting.after(tool, &press(on_the_edge), &reach);
        assert_eq!(turning.waiting(), waiting.waiting(), "the line shows during the press");
        assert_eq!(turning.after(tool, &hold(NOWHERE), &reach), waiting);
    }

    /// A pointer that leaves the window over a point chooses no line there.
    #[test]
    fn a_drag_that_is_taken_away_chooses_nothing_and_keeps_a_line_that_waits() {
        let picks = sheet();
        let reach = reach_of(&picks);
        let tool = FoldTool::PointToPoint;
        let lost = PointerInput { cancelled: true, ..PointerInput::default() };
        let dragging = Gesture::Idle.after(tool, &press(TOP_LEFT), &reach).after(tool, &hold(TOP_MIDDLE), &reach);
        assert!(dragging.draft(tool, &reach).is_some());
        assert_eq!(dragging.after(tool, &lost, &reach), Gesture::Idle);
        assert_eq!(dragging.after(tool, &PointerInput { released: true, ..lost }, &reach), Gesture::Idle);
        let waiting = dragging.after(tool, &LET_GO, &reach);
        assert!(matches!(waiting, Gesture::Proposed { .. }));
        assert_eq!(waiting.after(tool, &lost, &reach), waiting);
    }

    /// The finding of the review: a window that lost the keyboard in the
    /// middle of a drag left the rest of the drag to the camera.
    #[test]
    fn the_rest_of_a_drag_that_was_taken_away_does_nothing() {
        let picks = sheet();
        let reach = reach_of(&picks);
        let tool = FoldTool::PointToPoint;
        let dragging = Gesture::Idle.after(tool, &press(TOP_LEFT), &reach).after(tool, &hold(TOP_MIDDLE), &reach);
        let taken = PointerInput { held: Some(TOP_MIDDLE), cancelled: true, ..PointerInput::default() };
        let lost = dragging.after(tool, &taken, &reach);
        assert_eq!(lost, Gesture::Lost);
        assert!(lost.holds_the_pointer(), "the view does not turn");
        assert!(lost.draft(tool, &reach).is_none());
        assert_eq!(lost.after(tool, &hold(NOWHERE), &reach), Gesture::Lost);
        assert_eq!(lost.after(tool, &LET_GO, &reach), Gesture::Idle, "letting go folds nothing");
    }

    /// Where no landmark is near, a point tool takes a point at a measure
    /// along the edge under the pointer.
    #[test]
    fn a_point_tool_takes_a_measured_point_on_an_edge_where_no_landmark_is() {
        let picks = sheet();
        let reach = reach_of(&picks);
        let tool = FoldTool::TwoPoints;
        // 50 mm from the bottom left corner on the bottom edge, and the
        // corner itself: the landmark wins near it.
        let Some(Grip::Point(measured)) = reach.grip_at(tool, Pos2::new(50.4, 1.0), None) else { panic!("an edge") };
        assert!(measured.point.0.distance(DVec2::new(0.05, 0.0)) < 1e-12 && measured.measure.is_some());
        let Some(Grip::Point(corner)) = reach.grip_at(tool, Pos2::new(3.0, 1.0), None) else { panic!("a corner") };
        assert!(corner.measure.is_none() && corner.point.0 == DVec2::ZERO);
    }

    /// A click on a chosen edge takes the next of the edges that lie there.
    #[test]
    fn a_second_click_on_an_edge_takes_the_next_edge_that_lies_there() {
        let mut suzanne = Preset::Suzanne.program();
        suzanne.truncate_steps(4);
        let picks = Picks::of(&fold(&suzanne).expect("it folds"), Ticks::Off, ViewFrom::Above);
        let reach = reach_of(&picks);
        let tool = FoldTool::EdgeToEdge;
        let on_the_diagonal = Pos2::new(125.0, 212.0);
        let click =
            |gesture: Gesture| gesture.after(tool, &press(on_the_diagonal), &reach).after(tool, &LET_GO, &reach);
        let Gesture::Chosen(Grip::Edge(first)) = click(Gesture::Idle) else { panic!("an edge is chosen") };
        let Gesture::Chosen(Grip::Edge(second)) = click(Gesture::Chosen(Grip::Edge(first))) else {
            panic!("the next edge is chosen")
        };
        assert!(!first.same_place(&second) && first.length() < second.length(), "{first:?} {second:?}");
    }

    #[test]
    fn edges_and_free_lines_are_chosen_the_same_way() {
        let picks = sheet();
        let reach = reach_of(&picks);
        let (left, bottom) = (Pos2::new(1.0, 150.0), Pos2::new(60.0, 2.0));
        let edges = Gesture::Idle
            .after(FoldTool::EdgeToEdge, &press(left), &reach)
            .after(FoldTool::EdgeToEdge, &hold(bottom), &reach)
            .after(FoldTool::EdgeToEdge, &LET_GO, &reach);
        assert!(matches!(edges, Gesture::Proposed { draft: Draft::EdgeOnto { .. }, .. }), "{edges:?}");

        let (from, to) = (Pos2::new(40.0, 200.0), Pos2::new(160.0, 240.0));
        let free = Gesture::Idle
            .after(FoldTool::Free, &press(from), &reach)
            .after(FoldTool::Free, &hold(to), &reach)
            .after(FoldTool::Free, &LET_GO, &reach);
        assert!(matches!(free, Gesture::Proposed { draft: Draft::Free { .. }, .. }), "{free:?}");
        let beside = Pos2::new(260.0, 100.0);
        assert_eq!(Gesture::Idle.after(FoldTool::Free, &press(beside), &reach), Gesture::Idle, "beside the paper");
    }
}
