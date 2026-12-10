//! What the pointer can take hold of on a packet: points and edges.
//!
//! - A **point** is a landmark of the engine (D7): a corner of the sheet, an
//!   end, crossing or middle of a crease, the middle of a stretch of the
//!   sheet's edge. For a bend, which is no logical crease, the points every
//!   5 mm along an edge count too.
//! - An **edge** is a stretch of the sheet's edge between two neighbouring
//!   corners and crease ends, or a piece of a crease or guide line.
//!
//! Several points of the paper lie in one place of a folded packet. The
//! pointer takes one of them; which one a fold means is settled when the
//! paper that moves is known (`propose`).

use std::collections::HashSet;

use egui::Pos2;
use paper_fold::{LandmarkKind, Packet, PaperPoint};
use paper_geom::{ConvexPolygon, DVec2};

/// Two points of a packet closer than this are one place, in metres. A
/// tenth of the engine's finest detail.
const SAME_PLACE: f64 = 1e-6;

/// The distance between the points along an edge that a bend line snaps to,
/// in metres.
pub const TICK: f64 = 0.005;

/// The share of the snap distance within which a landmark is taken even if
/// a tick lies nearer to the pointer.
const LANDMARK_FIRST: f32 = 0.25;

/// A point of the paper the pointer can snap to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    pub point: PaperPoint,
    pub on_packet: DVec2,
}

/// A stretch of a line of the paper the pointer can take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub ends: (PaperPoint, PaperPoint),
    pub on_packet: (DVec2, DVec2),
}

impl Edge {
    /// True if both edges cover the same stretch of the packet.
    pub fn same_place(&self, other: &Edge) -> bool {
        let near = |a: DVec2, b: DVec2| a.distance(b) < SAME_PLACE;
        let ((a, b), (c, d)) = (self.on_packet, other.on_packet);
        (near(a, c) && near(b, d)) || (near(a, d) && near(b, c))
    }
}

/// Whether the points every [`TICK`] along the edges can be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ticks {
    Off,
    On,
}

/// Everything the pointer can take on one packet.
#[derive(Debug, Clone, PartialEq)]
pub struct Picks {
    /// Every point, also those that share a place.
    every: Vec<Anchor>,
    /// One point per place: the landmarks first, then the ticks.
    anchors: Vec<Anchor>,
    /// How many of `anchors` are landmarks.
    landmarks: usize,
    /// Every edge, also those that share a place.
    every_edge: Vec<Edge>,
    /// One edge per place.
    edges: Vec<Edge>,
    /// The facets as they lie on the packet.
    outlines: Vec<ConvexPolygon>,
}

fn place_key(at: DVec2) -> (i64, i64) {
    ((at.x / SAME_PLACE).round() as i64, (at.y / SAME_PLACE).round() as i64)
}

impl Picks {
    pub fn of(packet: &Packet, ticks: Ticks) -> Picks {
        let landmarks = packet.landmarks();
        let mut every: Vec<Anchor> =
            landmarks.iter().map(|mark| Anchor { point: mark.point, on_packet: mark.on_packet }).collect();
        let size = packet.paper().size;

        // The stretches of the sheet's edge, between neighbouring corners
        // and crease ends.
        let on_edge: Vec<DVec2> = landmarks
            .iter()
            .filter(|mark| matches!(mark.kind, LandmarkKind::SheetCorner | LandmarkKind::CreaseEnd))
            .map(|mark| mark.point.0)
            .collect();
        let near = |value: f64, target: f64| (value - target).abs() < SAME_PLACE;
        let x: fn(DVec2) -> f64 = |p| p.x;
        let y: fn(DVec2) -> f64 = |p| p.y;
        // A side of the sheet: the coordinate that is the same all along
        // it, its value there, and the coordinate that runs along it.
        let sides = [(y, 0.0, x), (y, size.height, x), (x, 0.0, y), (x, size.width, y)];
        let mut stretches: Vec<(DVec2, DVec2)> = Vec::new();
        for (across, at, along) in sides {
            let mut points: Vec<DVec2> = on_edge.iter().copied().filter(|&p| near(across(p), at)).collect();
            points.sort_by(|a, b| along(*a).total_cmp(&along(*b)));
            points.dedup_by(|a, b| a.distance(*b) < SAME_PLACE);
            stretches.extend(points.windows(2).map(|pair| (pair[0], pair[1])));
        }
        stretches.extend(packet.creases().iter().map(|crease| (crease.from, crease.to)));

        let every_edge: Vec<Edge> = stretches
            .into_iter()
            .filter_map(|(from, to)| {
                let middle = (from + to) / 2.0;
                let facet = packet.facets().iter().find(|facet| facet.outline.contains(middle))?;
                let on_packet = (facet.placement.apply(from), facet.placement.apply(to));
                Some(Edge { ends: (PaperPoint(from), PaperPoint(to)), on_packet })
            })
            .collect();

        let mut edges: Vec<Edge> = Vec::with_capacity(every_edge.len());
        for edge in &every_edge {
            if !edges.iter().any(|kept| kept.same_place(edge)) {
                edges.push(*edge);
            }
        }

        let mut seen: HashSet<(i64, i64)> = HashSet::new();
        let mut anchors: Vec<Anchor> = Vec::new();
        for anchor in &every {
            if seen.insert(place_key(anchor.on_packet)) {
                anchors.push(*anchor);
            }
        }
        let landmarks = anchors.len();

        if ticks == Ticks::On {
            for edge in &every_edge {
                for tick in ticks_along(edge) {
                    if seen.insert(place_key(tick.on_packet)) {
                        anchors.push(tick);
                    }
                    every.push(tick);
                }
            }
        }

        let outlines = packet.facets().iter().map(paper_fold::Facet::packet_outline).collect();
        Picks { every, anchors, landmarks, every_edge, edges, outlines }
    }

    /// One point per place, the landmarks first.
    #[cfg(test)]
    pub fn anchors(&self) -> &[Anchor] {
        &self.anchors
    }

    /// The landmarks, one per place: what the view marks with a dot.
    pub fn landmarks(&self) -> &[Anchor] {
        &self.anchors[..self.landmarks]
    }

    #[cfg(test)]
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// The facets as they lie on the packet.
    pub fn outlines(&self) -> &[ConvexPolygon] {
        &self.outlines
    }

    /// True if there is paper at this point of the packet.
    pub fn on_paper(&self, at: DVec2) -> bool {
        self.outlines.iter().any(|outline| outline.contains(at))
    }

    /// The points of the paper that lie where `point` lies on the packet,
    /// `point` among them.
    pub fn sharing_the_place_of(&self, point: PaperPoint) -> Vec<PaperPoint> {
        let Some(place) = self.every.iter().find(|anchor| anchor.point == point).map(|anchor| anchor.on_packet) else {
            return vec![point];
        };
        self.every
            .iter()
            .filter(|anchor| anchor.on_packet.distance(place) < SAME_PLACE)
            .map(|anchor| anchor.point)
            .collect()
    }

    /// The edges that lie where `edge` lies on the packet, `edge` among them.
    pub fn edges_sharing_the_place_of(&self, edge: &Edge) -> Vec<Edge> {
        self.every_edge.iter().filter(|other| other.same_place(edge)).copied().collect()
    }

    /// The point nearest to the pointer, at most `within` points away on
    /// screen. A landmark right under the pointer wins over a tick that is
    /// nearer still; farther out the nearest point wins, so that a tick
    /// beside a landmark can be taken.
    pub fn anchor_at(&self, to_screen: &dyn Fn(DVec2) -> Option<Pos2>, pointer: Pos2, within: f32) -> Option<Anchor> {
        let nearest = |anchors: &[Anchor], within: f32| {
            anchors
                .iter()
                .filter_map(|anchor| Some((*anchor, to_screen(anchor.on_packet)?.distance(pointer))))
                .filter(|(_, distance)| *distance <= within)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(anchor, _)| anchor)
        };
        nearest(self.landmarks(), within * LANDMARK_FIRST).or_else(|| nearest(&self.anchors, within))
    }

    /// The edge nearest to the pointer, at most `within` points away on
    /// screen, other than `except`.
    pub fn edge_at(
        &self,
        to_screen: &dyn Fn(DVec2) -> Option<Pos2>,
        pointer: Pos2,
        within: f32,
        except: Option<&Edge>,
    ) -> Option<Edge> {
        self.edges
            .iter()
            .filter(|edge| except.is_none_or(|except| !except.same_place(edge)))
            .filter_map(|edge| {
                let (from, to) = (to_screen(edge.on_packet.0)?, to_screen(edge.on_packet.1)?);
                Some((*edge, distance_to_segment(pointer, from, to)))
            })
            .filter(|(_, distance)| *distance <= within)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(edge, _)| edge)
    }
}

/// The points every [`TICK`] along an edge, counted from each of its ends.
/// The ends themselves are landmarks and left out.
fn ticks_along(edge: &Edge) -> Vec<Anchor> {
    let (from, to) = (edge.ends.0.0, edge.ends.1.0);
    let length = from.distance(to);
    let count = (length / TICK).floor() as usize;
    let at = |distance: f64| {
        let share = distance / length;
        Anchor { point: PaperPoint(from.lerp(to, share)), on_packet: edge.on_packet.0.lerp(edge.on_packet.1, share) }
    };
    (1..=count)
        .flat_map(|index| [index as f64 * TICK, length - index as f64 * TICK])
        .filter(|distance| *distance > SAME_PLACE && *distance < length - SAME_PLACE)
        .map(at)
        .collect()
}

/// The distance of `point` from the segment between `from` and `to`.
pub fn distance_to_segment(point: Pos2, from: Pos2, to: Pos2) -> f32 {
    let along = to - from;
    let length = along.length_sq();
    if length <= f32::EPSILON {
        return point.distance(from);
    }
    let share = ((point - from).dot(along) / length).clamp(0.0, 1.0);
    point.distance(from + along * share)
}

#[cfg(test)]
mod tests {
    use paper_fold::{Paper, Preset, fold};

    use super::*;

    const W: f64 = 0.21;
    const H: f64 = 0.297;

    fn on_screen(at: DVec2) -> Option<Pos2> {
        Some(Pos2::new((at.x * 1000.0) as f32, (at.y * 1000.0) as f32))
    }

    #[test]
    fn a_blank_sheet_offers_its_corners_the_middles_of_its_edges_and_its_four_edges() {
        let sheet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let picks = Picks::of(&sheet, Ticks::Off);
        assert_eq!(picks.landmarks().len(), 8);
        assert_eq!(picks.anchors().len(), 8);
        assert_eq!(picks.edges().len(), 4);
        let corner = picks.anchor_at(&on_screen, Pos2::new(205.0, 290.0), 12.0).expect("near the top right corner");
        assert!(corner.point.0.distance(DVec2::new(W, H)) < 1e-12);
        assert!(picks.anchor_at(&on_screen, Pos2::new(60.0, 60.0), 12.0).is_none(), "far from every landmark");
        let bottom = picks.edge_at(&on_screen, Pos2::new(60.0, 4.0), 12.0, None).expect("near the bottom edge");
        assert!(bottom.ends.0.0.y.abs() < 1e-12 && bottom.ends.1.0.y.abs() < 1e-12);
        assert!(picks.edge_at(&on_screen, Pos2::new(60.0, 4.0), 12.0, Some(&bottom)).is_none());
        assert!(picks.on_paper(DVec2::new(0.1, 0.1)) && !picks.on_paper(DVec2::new(0.3, 0.1)));
    }

    /// A guide line down the middle splits the top edge in two stretches:
    /// the corner folds of a dart lay one of them on the guide.
    #[test]
    fn a_crease_splits_the_edges_it_meets_and_is_an_edge_itself() {
        let mut program = Preset::ClassicDart.program();
        program.truncate_steps(1);
        let picks = Picks::of(&fold(&program).expect("one crease"), Ticks::Off);
        assert_eq!(picks.edges().len(), 7, "six stretches of the sheet's edge and the guide line");
        let left_top = picks.edge_at(&on_screen, Pos2::new(50.0, 297.0), 12.0, None).expect("the top edge");
        let xs = [left_top.ends.0.0.x, left_top.ends.1.0.x];
        assert!(xs.contains(&0.0) && xs.iter().any(|x| (x - W / 2.0).abs() < 1e-12), "{xs:?}");
    }

    /// On the folded dart the two wings lie on each other, so their corners
    /// share places: the pointer sees one point, the fold can mean either.
    #[test]
    fn points_of_two_layers_in_one_place_are_one_anchor() {
        let dart = fold(&Preset::ClassicDart.program()).expect("the dart folds");
        let picks = Picks::of(&dart, Ticks::Off);
        let tip = PaperPoint(DVec2::new(0.0, 0.0));
        let sharing = picks.sharing_the_place_of(tip);
        assert!(sharing.contains(&tip) && sharing.contains(&PaperPoint(DVec2::new(W, 0.0))), "{sharing:?}");
        let place = dart.locate(tip).expect("on the sheet");
        let there = picks.anchors().iter().filter(|anchor| anchor.on_packet.distance(place) < 1e-9).count();
        assert_eq!(there, 1);
    }

    #[test]
    fn ticks_lie_every_five_millimetres_from_both_ends_of_an_edge() {
        let dart = fold(&Preset::ClassicDart.program()).expect("the dart folds");
        let picks = Picks::of(&dart, Ticks::On);
        assert!(picks.anchors().len() > picks.landmarks().len());
        // 40 mm along the rear edge of the wing, where the dart's bend begins.
        let wanted = dart.locate(PaperPoint(DVec2::new(0.04, 0.0))).expect("on the sheet");
        let found = picks.anchors().iter().find(|anchor| anchor.on_packet.distance(wanted) < 1e-9);
        let sharing = picks.sharing_the_place_of(found.expect("a tick lies there").point);
        assert!(sharing.iter().any(|point| point.0.distance(DVec2::new(0.04, 0.0)) < 1e-12), "{sharing:?}");
    }

    #[test]
    fn the_distance_to_a_segment_is_measured_to_its_nearest_point() {
        let (from, to) = (Pos2::new(0.0, 0.0), Pos2::new(10.0, 0.0));
        assert_eq!(distance_to_segment(Pos2::new(5.0, 3.0), from, to), 3.0);
        assert_eq!(distance_to_segment(Pos2::new(14.0, 3.0), from, to), 5.0);
        assert_eq!(distance_to_segment(Pos2::new(3.0, 4.0), from, from), 5.0);
    }
}
