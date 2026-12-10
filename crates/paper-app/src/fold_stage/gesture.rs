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
use paper_geom::DVec2;

use super::FoldTool;
use super::pick::{Anchor, Edge, Picks};
use super::propose::{Draft, FlapPick};

/// A free line shorter than this is no line, in metres.
const SHORTEST_FREE_LINE: f64 = 0.005;

/// Two places of the packet closer than this are one, in metres.
const SAME_PLACE: f64 = 1e-6;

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

/// How far the player is with a fold line.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Gesture {
    #[default]
    Idle,
    /// The first thing is chosen by a click; the second is awaited.
    Chosen(Grip),
    /// The pointer is down on the first thing and drags it. `pointer` is
    /// where it is now, in the window.
    Dragging { grip: Grip, pointer: Pos2 },
    /// The line is chosen and shown; it waits for "Fold".
    Proposed { draft: Draft, flaps: FlapPick },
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
            FoldTool::PointToPoint | FoldTool::TwoPoints => {
                Grip::Point(self.picks.anchor_at(self.to_screen, pointer, self.within)?)
            }
            FoldTool::EdgeToEdge => {
                let taken = match first {
                    Some(Grip::Edge(edge)) => Some(edge),
                    _ => None,
                };
                Grip::Edge(self.picks.edge_at(self.to_screen, pointer, self.within, taken)?)
            }
            FoldTool::Free => {
                // An end of a free line snaps to a point nearby, but need not.
                let snapped = self.picks.anchor_at(self.to_screen, pointer, self.within).map(|anchor| anchor.on_packet);
                let spot = snapped.or_else(|| (self.on_packet)(pointer))?;
                // The line starts on the paper; beside it the pointer turns the view.
                if first.is_none() && !self.picks.on_paper(spot) {
                    return None;
                }
                Grip::Spot(spot)
            }
        };
        first.is_none_or(|first| !first.same_place(&grip)).then_some(grip)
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

impl Gesture {
    /// The gesture after one frame of pointer input.
    pub fn after(self, tool: FoldTool, input: &PointerInput, reach: &Reach<'_>) -> Gesture {
        let mut gesture = self;
        if input.cancelled {
            // A drag that is taken away chooses nothing. What was chosen
            // before it stays.
            return if self.holds_the_pointer() { Gesture::Idle } else { self };
        }
        if let Some(at) = input.pressed {
            gesture = gesture.pressed(tool, at, reach);
        }
        if let (Gesture::Dragging { grip, .. }, Some(at)) = (gesture, input.held) {
            gesture = Gesture::Dragging { grip, pointer: at };
        }
        if input.released {
            gesture = gesture.released(tool, reach);
        }
        gesture
    }

    fn pressed(self, tool: FoldTool, at: Pos2, reach: &Reach<'_>) -> Gesture {
        match self {
            Gesture::Chosen(first) => match reach.grip_at(tool, at, Some(&first)) {
                Some(second) => proposed(reach.draft(tool, &first, &second)),
                // A press on the first thing again keeps it; one beside
                // everything lets go of it.
                None if reach.grip_at(tool, at, None).is_some() => self,
                None => Gesture::Idle,
            },
            // A press beside everything leaves a shown line as it is: it
            // turns the view.
            Gesture::Idle | Gesture::Proposed { .. } | Gesture::Dragging { .. } => {
                reach.grip_at(tool, at, None).map_or(self, |grip| Gesture::Dragging { grip, pointer: at })
            }
        }
    }

    fn released(self, tool: FoldTool, reach: &Reach<'_>) -> Gesture {
        let Gesture::Dragging { grip, pointer } = self else { return self };
        match reach.grip_at(tool, pointer, Some(&grip)) {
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
        matches!(self, Gesture::Dragging { .. })
    }

    /// The line the gesture shows: the one being dragged to where the
    /// pointer is, or the one that waits.
    pub fn draft(&self, tool: FoldTool, reach: &Reach<'_>) -> Option<(Draft, FlapPick)> {
        match self {
            Gesture::Idle | Gesture::Chosen(_) => None,
            Gesture::Dragging { grip, pointer } => {
                let second = reach.grip_at(tool, *pointer, Some(grip))?;
                Some((reach.draft(tool, grip, &second)?, FlapPick::Suggested))
            }
            Gesture::Proposed { draft, flaps } => Some((*draft, *flaps)),
        }
    }

    /// The thing the pointer holds or has chosen first.
    pub fn first(&self) -> Option<Grip> {
        match self {
            Gesture::Chosen(grip) | Gesture::Dragging { grip, .. } => Some(*grip),
            Gesture::Idle | Gesture::Proposed { .. } => None,
        }
    }
}

fn proposed(draft: Option<Draft>) -> Gesture {
    draft.map_or(Gesture::Idle, |draft| Gesture::Proposed { draft, flaps: FlapPick::Suggested })
}

#[cfg(test)]
mod tests {
    use paper_fold::{Packet, Paper};

    use super::super::pick::Ticks;
    use super::*;

    /// The sheet seen from above, a millimetre to the point.
    fn to_screen(at: DVec2) -> Option<Pos2> {
        Some(Pos2::new((at.x * 1000.0) as f32, (at.y * 1000.0) as f32))
    }

    fn on_packet(at: Pos2) -> Option<DVec2> {
        Some(DVec2::new(f64::from(at.x), f64::from(at.y)) / 1000.0)
    }

    fn sheet() -> Picks {
        Picks::of(&Packet::unfolded(Paper::A4_80).expect("A4 is valid"), Ticks::Off)
    }

    fn press(at: Pos2) -> PointerInput {
        PointerInput { pressed: Some(at), held: Some(at), ..PointerInput::default() }
    }

    fn hold(at: Pos2) -> PointerInput {
        PointerInput { held: Some(at), ..PointerInput::default() }
    }

    const LET_GO: PointerInput = PointerInput { pressed: None, held: None, released: true, cancelled: false };
    const TOP_LEFT: Pos2 = Pos2::new(2.0, 295.0);
    const TOP_MIDDLE: Pos2 = Pos2::new(104.0, 296.0);
    const NOWHERE: Pos2 = Pos2::new(60.0, 60.0);

    #[test]
    fn a_corner_dragged_onto_a_point_proposes_the_fold_that_lays_it_there() {
        let picks = sheet();
        let reach = Reach { picks: &picks, to_screen: &to_screen, on_packet: &on_packet, within: 12.0 };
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
        let reach = Reach { picks: &picks, to_screen: &to_screen, on_packet: &on_packet, within: 12.0 };
        let tool = FoldTool::TwoPoints;
        let clicked = Gesture::Idle.after(tool, &press(TOP_LEFT), &reach).after(tool, &LET_GO, &reach);
        assert!(matches!(clicked, Gesture::Chosen(Grip::Point(_))), "{clicked:?}");
        assert_eq!(clicked.after(tool, &press(TOP_LEFT), &reach).after(tool, &LET_GO, &reach), clicked);
        let second = clicked.after(tool, &press(TOP_MIDDLE), &reach);
        assert!(matches!(second, Gesture::Proposed { draft: Draft::Through { .. }, .. }), "{second:?}");
        assert_eq!(clicked.after(tool, &press(NOWHERE), &reach), Gesture::Idle, "a press beside lets go");
        // A finger that comes down and goes up within one frame is a click too.
        let tap = PointerInput { pressed: Some(TOP_LEFT), held: None, released: true, cancelled: false };
        assert_eq!(Gesture::Idle.after(tool, &tap, &reach), clicked);
    }

    #[test]
    fn a_drag_that_ends_beside_everything_folds_nothing() {
        let picks = sheet();
        let reach = Reach { picks: &picks, to_screen: &to_screen, on_packet: &on_packet, within: 12.0 };
        for tool in [FoldTool::PointToPoint, FoldTool::TwoPoints] {
            let dropped = Gesture::Idle
                .after(tool, &press(TOP_LEFT), &reach)
                .after(tool, &hold(NOWHERE), &reach)
                .after(tool, &LET_GO, &reach);
            assert_eq!(dropped, Gesture::Idle);
        }
        assert_eq!(Gesture::Idle.after(FoldTool::PointToPoint, &press(NOWHERE), &reach), Gesture::Idle);
    }

    /// A pointer that leaves the window over a point chooses no line there.
    #[test]
    fn a_drag_that_is_taken_away_chooses_nothing_and_keeps_a_line_that_waits() {
        let picks = sheet();
        let reach = Reach { picks: &picks, to_screen: &to_screen, on_packet: &on_packet, within: 12.0 };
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

    #[test]
    fn edges_and_free_lines_are_chosen_the_same_way() {
        let picks = sheet();
        let reach = Reach { picks: &picks, to_screen: &to_screen, on_packet: &on_packet, within: 12.0 };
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
