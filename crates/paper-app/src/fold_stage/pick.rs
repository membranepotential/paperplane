//! What the pointer can take hold of on a packet: points and edges.
//!
//! - A **point** is a landmark of the engine (D7): a corner of the sheet, an
//!   end, crossing or middle of a crease, the middle of a stretch of the
//!   sheet's edge. For a bend, which is no logical crease, the points every
//!   5 mm along an edge count too.
//! - An **edge** is a stretch of the sheet's edge between two neighbouring
//!   corners and crease ends, or a piece of a crease or guide line.
//! - A **measured point** lies on an edge at a distance from one of its
//!   ends, for a fold line that no landmark lies on: "50 mm from the
//!   centre fold". See [`Measure`].
//!
//! Several points of the paper lie in one place of a folded packet, one per
//! layer. **A pick means the paper the player sees**: the point of the
//! layer on top, seen from the side the packet is looked at (D7). So a line
//! through two picked points is a line on the visible paper, and it stays
//! where it is when a step that only moved hidden paper is deleted. Where a
//! fold needs the point of another layer, `propose` takes it: the paper that
//! moves for the point that is laid somewhere, paper that stays for the
//! place it is laid on.
//!
//! Several edges can lie on each other too: the edge of a flap on the
//! crease it was folded to. **The pointer takes the shortest** of the edges
//! that lie under it: the piece of a crease between two crossings rather
//! than the long edge that covers it. A click on a chosen edge again takes
//! the next one that lies there.

use std::collections::{HashMap, HashSet};

use egui::Pos2;
use paper_fold::{LandmarkKind, Packet, PaperPoint, ViewFrom};
use paper_geom::{Angle, ConvexPolygon, DVec2, Isometry2};

/// Two points of a packet closer than this are one place, in metres. A
/// tenth of the engine's finest detail.
const SAME_PLACE: f64 = 1e-6;

/// The distance between the points along an edge that a bend line snaps to,
/// in metres.
pub const TICK: f64 = 0.005;

/// The share of the snap distance within which a landmark is taken even if
/// a tick lies nearer to the pointer.
const LANDMARK_FIRST: f32 = 0.25;

/// Edges whose distances from the pointer differ by less than this lie on
/// each other for the pointer, in points on screen.
const ON_EACH_OTHER: f32 = 1.5;

/// How far beside an edge the paper is looked at to tell whether the edge
/// shows, in metres: five times the engine's finest detail.
const BESIDE: f64 = 5e-5;

/// A measured point snaps to a round length within this many points on
/// screen: to a whole millimetre always, from this far to a step of
/// [`ROUND_STEP`] or a simple share of the edge. On a sheet that fills a
/// window, a millimetre is about two points.
const ROUND_WITHIN: f32 = 2.0;
/// The round step of a measure, in metres.
const ROUND_STEP: f64 = 0.005;
/// The finest step of a measure taken with the pointer, in metres.
const FINE_STEP: f64 = 0.001;
/// The shares of an edge that a measure snaps to. The middle is a landmark.
const SHARES: [f64; 4] = [1.0 / 4.0, 1.0 / 3.0, 2.0 / 3.0, 3.0 / 4.0];

/// A free line snaps to parallel or square to an edge or crease when it is
/// within this angle of it.
const SQUARE_WITHIN: Angle = Angle::from_degrees(4.0);
/// A line this near to parallel or square is exactly so, in radians.
const SQUARE_EXACT: f64 = 1e-9;

/// A point of the paper the pointer can snap to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// The point of the paper that shows at this place.
    pub point: PaperPoint,
    pub on_packet: DVec2,
    /// How the point was measured, if it is no landmark.
    pub measure: Option<Measure>,
}

/// Where a measured point lies: on `edge`, `length` metres from one end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    pub edge: Edge,
    /// The end it is measured from: the first of the edge, or the second.
    pub from_first: bool,
    pub length: f64,
}

impl Measure {
    /// The end of the edge that the length is counted from, on the packet.
    pub fn from(&self) -> DVec2 {
        if self.from_first { self.edge.on_packet.0 } else { self.edge.on_packet.1 }
    }

    /// The measured point, on the packet.
    pub fn on_packet(&self) -> DVec2 {
        let (from, to) = if self.from_first {
            (self.edge.on_packet.0, self.edge.on_packet.1)
        } else {
            (self.edge.on_packet.1, self.edge.on_packet.0)
        };
        from + (to - from).normalize_or_zero() * self.length
    }

    /// The same measure with another length, kept on the edge.
    pub fn with_length(self, length: f64) -> Measure {
        Measure { length: length.clamp(0.0, self.edge.length()), ..self }
    }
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

    pub fn length(&self) -> f64 {
        self.on_packet.0.distance(self.on_packet.1)
    }
}

/// Whether the points every [`TICK`] along the edges can be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ticks {
    Off,
    On,
}

/// A layer of the packet: a facet as it lies there, and the way back from
/// the packet to its paper.
#[derive(Debug, Clone, PartialEq)]
struct Sheet {
    outline: ConvexPolygon,
    to_paper: Isometry2,
}

/// Everything the pointer can take on one packet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picks {
    /// The landmark points of each place, also those under other layers.
    by_place: HashMap<(i64, i64), Vec<PaperPoint>>,
    /// One point per place: the landmarks first, then the ticks.
    anchors: Vec<Anchor>,
    /// How many of `anchors` are landmarks.
    landmarks: usize,
    /// Every edge, also those that share a place.
    every_edge: Vec<Edge>,
    /// One edge per place.
    edges: Vec<Edge>,
    /// The facets as they lie on the packet, the one the viewer sees first.
    layers: Vec<Sheet>,
    /// The facets as they lie on the packet.
    outlines: Vec<ConvexPolygon>,
    size: DVec2,
}

fn place_key(at: DVec2) -> (i64, i64) {
    ((at.x / SAME_PLACE).round() as i64, (at.y / SAME_PLACE).round() as i64)
}

impl Picks {
    /// The picks of a packet looked at from `side`.
    pub fn of(packet: &Packet, ticks: Ticks, side: ViewFrom) -> Picks {
        let landmarks = packet.landmarks();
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
        let mut seen_edges: HashSet<((i64, i64), (i64, i64))> = HashSet::new();
        let edges: Vec<Edge> = every_edge
            .iter()
            .filter(|edge| {
                let (a, b) = (place_key(edge.on_packet.0), place_key(edge.on_packet.1));
                seen_edges.insert((a.min(b), a.max(b)))
            })
            .copied()
            .collect();

        // Bottom to top in the packet; the viewer's side first here.
        let bottom_up = packet
            .facets()
            .iter()
            .map(|facet| Sheet { outline: facet.packet_outline(), to_paper: facet.placement.inverse() });
        let layers: Vec<Sheet> = match side {
            ViewFrom::Above => bottom_up.rev().collect(),
            ViewFrom::Below => bottom_up.collect(),
        };
        let outlines = packet.facets().iter().map(paper_fold::Facet::packet_outline).collect();
        let mut picks = Picks {
            by_place: HashMap::new(),
            anchors: Vec::new(),
            landmarks: 0,
            every_edge,
            edges,
            layers,
            outlines,
            size: DVec2::new(size.width, size.height),
        };

        let mut seen: HashSet<(i64, i64)> = HashSet::new();
        let mut places: Vec<DVec2> = Vec::new();
        for mark in &landmarks {
            let key = place_key(mark.on_packet);
            picks.by_place.entry(key).or_default().push(mark.point);
            if seen.insert(key) {
                places.push(mark.on_packet);
            }
        }
        picks.landmarks = places.len();
        if ticks == Ticks::On {
            for edge in &picks.every_edge {
                for (point, on_packet) in ticks_along(edge) {
                    let key = place_key(on_packet);
                    picks.by_place.entry(key).or_default().push(point);
                    if seen.insert(key) {
                        places.push(on_packet);
                    }
                }
            }
        }
        picks.anchors = places.into_iter().map(|place| picks.anchor(place, None)).collect();
        picks
    }

    /// The point that shows at a place of the packet: of the layer on top.
    /// A landmark of that layer keeps its own coordinates, to the last
    /// digit; any other point is kept on the sheet.
    fn anchor(&self, on_packet: DVec2, measure: Option<Measure>) -> Anchor {
        let known = self.by_place.get(&place_key(on_packet)).map_or(&[][..], Vec::as_slice);
        let on_top = self.layers.iter().find(|sheet| sheet.outline.contains(on_packet));
        let shown = on_top.map(|sheet| sheet.to_paper.apply(on_packet));
        let point = match shown {
            Some(shown) => known
                .iter()
                .copied()
                .find(|point| point.0.distance(shown) < SAME_PLACE)
                .unwrap_or(PaperPoint(shown.clamp(DVec2::ZERO, self.size))),
            None => known.first().copied().unwrap_or(PaperPoint(on_packet.clamp(DVec2::ZERO, self.size))),
        };
        Anchor { point, on_packet, measure }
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

    /// The points of the paper that lie at the place of `anchor`, one per
    /// layer and landmark: its own first, then from the viewer's side down.
    pub fn sharing_the_place_of(&self, anchor: &Anchor) -> Vec<PaperPoint> {
        let known = self.by_place.get(&place_key(anchor.on_packet)).map_or(&[][..], Vec::as_slice);
        let layers = self.layers.iter().filter(|sheet| sheet.outline.contains(anchor.on_packet));
        let layered =
            layers.map(|sheet| PaperPoint(sheet.to_paper.apply(anchor.on_packet).clamp(DVec2::ZERO, self.size)));
        let mut points = vec![anchor.point];
        for point in known.iter().copied().chain(layered) {
            if !points.iter().any(|kept| kept.0.distance(point.0) < SAME_PLACE) {
                points.push(point);
            }
        }
        points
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

    /// The edges under the pointer, at most `within` points away on screen,
    /// other than `except`: the nearest and those that lie on it, the
    /// shortest first.
    pub fn edges_at(
        &self,
        to_screen: &dyn Fn(DVec2) -> Option<Pos2>,
        pointer: Pos2,
        within: f32,
        except: Option<&Edge>,
    ) -> Vec<Edge> {
        let mut near: Vec<(Edge, f32)> = self
            .edges
            .iter()
            .filter(|edge| except.is_none_or(|except| !except.same_place(edge)))
            .filter_map(|edge| {
                let (from, to) = (to_screen(edge.on_packet.0)?, to_screen(edge.on_packet.1)?);
                Some((*edge, distance_to_segment(pointer, from, to)))
            })
            .filter(|(_, distance)| *distance <= within)
            .collect();
        let nearest = near.iter().map(|(_, distance)| *distance).fold(f32::INFINITY, f32::min);
        near.retain(|(_, distance)| *distance < nearest + ON_EACH_OTHER);
        near.sort_by(|a, b| a.0.length().total_cmp(&b.0.length()));
        near.into_iter().map(|(edge, _)| edge).collect()
    }

    /// The edge the pointer takes: the first of [`Picks::edges_at`].
    pub fn edge_at(
        &self,
        to_screen: &dyn Fn(DVec2) -> Option<Pos2>,
        pointer: Pos2,
        within: f32,
        except: Option<&Edge>,
    ) -> Option<Edge> {
        self.edges_at(to_screen, pointer, within, except).into_iter().next()
    }

    /// True if the viewer sees `edge` at the place `at` on it: the paper on
    /// top right beside the place is the paper beside the edge. An edge of
    /// a layer that lies under other paper there is not seen.
    fn shows_at(&self, edge: &Edge, at: DVec2) -> bool {
        let along = (edge.on_packet.1 - edge.on_packet.0).normalize_or_zero();
        let beside = along.perp() * BESIDE;
        [at + beside, at - beside].into_iter().any(|place| {
            let on_top = self.layers.iter().find(|sheet| sheet.outline.contains(place));
            on_top.is_some_and(|sheet| {
                let (from, to) = (edge.ends.0.0, edge.ends.1.0);
                let on_paper = sheet.to_paper.apply(place);
                let stretch = to - from;
                let share =
                    ((on_paper - from).dot(stretch) / stretch.length_squared().max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
                on_paper.distance(from + stretch * share) < 2.0 * BESIDE
            })
        })
    }

    /// The point on an edge under the pointer, at a round distance from the
    /// nearer end of the edge: a whole millimetre, and from a little farther
    /// a step of five millimetres or a quarter or third of the edge.
    /// `on_packet` is the point of the packet under the pointer. Only an
    /// edge the viewer sees there is taken.
    pub fn measured_at(
        &self,
        to_screen: &dyn Fn(DVec2) -> Option<Pos2>,
        pointer: Pos2,
        on_packet: DVec2,
        within: f32,
    ) -> Option<Anchor> {
        let foot = |edge: &Edge| {
            let length = edge.length();
            let along = (edge.on_packet.1 - edge.on_packet.0) / length;
            edge.on_packet.0 + along * (on_packet - edge.on_packet.0).dot(along).clamp(0.0, length)
        };
        // The nearest edge that shows; of edges that lie on each other for
        // the pointer, the shortest.
        let mut near: Vec<(&Edge, f32)> = self
            .every_edge
            .iter()
            .filter_map(|edge| {
                let (from, to) = (to_screen(edge.on_packet.0)?, to_screen(edge.on_packet.1)?);
                Some((edge, distance_to_segment(pointer, from, to)))
            })
            .filter(|(edge, distance)| *distance <= within && self.shows_at(edge, foot(edge)))
            .collect();
        let nearest = near.iter().map(|(_, distance)| *distance).fold(f32::INFINITY, f32::min);
        near.retain(|(_, distance)| *distance < nearest + ON_EACH_OTHER);
        let edge = *near.into_iter().map(|(edge, _)| edge).min_by(|a, b| a.length().total_cmp(&b.length()))?;
        self.measured_on(edge, to_screen, on_packet)
    }

    /// The point of `edge` nearest to `on_packet`, at a round distance from
    /// the nearer end, as [`Picks::measured_at`] rounds it.
    pub fn measured_on(
        &self,
        edge: Edge,
        to_screen: &dyn Fn(DVec2) -> Option<Pos2>,
        on_packet: DVec2,
    ) -> Option<Anchor> {
        let length = edge.length();
        let along = (edge.on_packet.1 - edge.on_packet.0) / length;
        let from_start = (on_packet - edge.on_packet.0).dot(along).clamp(0.0, length);
        let from_first = from_start <= length / 2.0;
        let pointed = if from_first { from_start } else { length - from_start };
        // How long a point on screen is on the paper, here.
        let (a, b) = (to_screen(edge.on_packet.0)?, to_screen(edge.on_packet.1)?);
        let per_point = length / f64::from(a.distance(b).max(1.0));
        let reach = f64::from(ROUND_WITHIN) * per_point;
        let round = (pointed / ROUND_STEP).round() * ROUND_STEP;
        let shares = SHARES.iter().map(|share| share * length).filter(|at| *at <= length / 2.0 + SAME_PLACE);
        let rounder = shares.chain([round]).min_by(|a, b| (a - pointed).abs().total_cmp(&(b - pointed).abs()));
        let measured = match rounder {
            Some(rounder) if (rounder - pointed).abs() <= reach && rounder > 0.0 => rounder,
            _ => (pointed / FINE_STEP).round() * FINE_STEP,
        };
        let measure = Measure { edge, from_first, length: measured.clamp(0.0, length) };
        (measure.length > SAME_PLACE).then(|| self.measured(measure))
    }

    /// True if `point` is a corner of the sheet.
    pub fn is_sheet_corner(&self, point: PaperPoint) -> bool {
        let at_end = |value: f64, length: f64| value.abs() < SAME_PLACE || (value - length).abs() < SAME_PLACE;
        at_end(point.0.x, self.size.x) && at_end(point.0.y, self.size.y)
    }

    /// True if `edge` lies on the sheet's edge, not on a crease or a fold.
    pub fn is_sheet_edge(&self, edge: &Edge) -> bool {
        let (a, b) = (edge.ends.0.0, edge.ends.1.0);
        let along = |value: fn(DVec2) -> f64, length: f64| {
            [0.0, length]
                .iter()
                .any(|side| (value(a) - side).abs() < SAME_PLACE && (value(b) - side).abs() < SAME_PLACE)
        };
        along(|point| point.x, self.size.x) || along(|point| point.y, self.size.y)
    }

    /// The point of a measure.
    pub fn measured(&self, measure: Measure) -> Anchor {
        self.anchor(measure.on_packet(), Some(measure))
    }

    /// How far a line from `from` to `to` is turned away from the nearest
    /// direction that is parallel or square to an edge or crease of the
    /// packet, in radians. `None` on a packet without edges.
    fn off_square(&self, from: DVec2, to: DVec2) -> Option<f64> {
        let quarter = std::f64::consts::FRAC_PI_2;
        let angle = |along: DVec2| along.y.atan2(along.x);
        let line = angle(to - from);
        let off = |edge: &Edge| {
            let turned = (line - angle(edge.on_packet.1 - edge.on_packet.0)).rem_euclid(quarter);
            if turned > quarter / 2.0 { turned - quarter } else { turned }
        };
        self.edges.iter().map(off).min_by(|a, b| a.abs().total_cmp(&b.abs()))
    }

    /// The end of a free line from `from` toward `to`, turned about `from`
    /// until the line is parallel or square to an edge or crease, if it is
    /// within [`SQUARE_WITHIN`] of that. `None` if it is not, or is so
    /// already.
    pub fn squared(&self, from: DVec2, to: DVec2) -> Option<DVec2> {
        let off = self.off_square(from, to)?;
        (off.abs() > SQUARE_EXACT && off.abs() <= SQUARE_WITHIN.radians())
            .then(|| from + DVec2::from_angle(-off).rotate(to - from))
    }

    /// True if the line is parallel or square to an edge or crease.
    pub fn is_square(&self, from: DVec2, to: DVec2) -> bool {
        self.off_square(from, to).is_some_and(|off| off.abs() <= SQUARE_EXACT)
    }
}

/// The points every [`TICK`] along an edge, counted from each of its ends:
/// on the paper and on the packet. The ends themselves are landmarks and
/// left out.
fn ticks_along(edge: &Edge) -> Vec<(PaperPoint, DVec2)> {
    let (from, to) = (edge.ends.0.0, edge.ends.1.0);
    let length = from.distance(to);
    let count = (length / TICK).floor() as usize;
    let at = |distance: f64| {
        let share = distance / length;
        (PaperPoint(from.lerp(to, share)), edge.on_packet.0.lerp(edge.on_packet.1, share))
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
    use paper_fold::{Direction, FlapChoice, LineSpec, Paper, Preset, Step, fold, fold_step};

    use super::*;

    const W: f64 = 0.21;
    const H: f64 = 0.297;

    fn on_screen(at: DVec2) -> Option<Pos2> {
        Some(Pos2::new((at.x * 1000.0) as f32, (at.y * 1000.0) as f32))
    }

    fn picks_of(packet: &Packet, ticks: Ticks) -> Picks {
        Picks::of(packet, ticks, ViewFrom::Above)
    }

    #[test]
    fn a_blank_sheet_offers_its_corners_the_middles_of_its_edges_and_its_four_edges() {
        let sheet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let picks = picks_of(&sheet, Ticks::Off);
        assert_eq!(picks.landmarks().len(), 8);
        assert_eq!(picks.anchors().len(), 8);
        assert_eq!(picks.edges().len(), 4);
        let corner = picks.anchor_at(&on_screen, Pos2::new(205.0, 290.0), 12.0).expect("near the top right corner");
        assert_eq!(corner.point.0, DVec2::new(W, H), "a landmark keeps its coordinates to the last digit");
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
        let picks = picks_of(&fold(&program).expect("one crease"), Ticks::Off);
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
        let picks = picks_of(&dart, Ticks::Off);
        let place = dart.locate(PaperPoint(DVec2::ZERO)).expect("on the sheet");
        let there: Vec<&Anchor> =
            picks.anchors().iter().filter(|anchor| anchor.on_packet.distance(place) < 1e-9).collect();
        assert_eq!(there.len(), 1);
        let sharing = picks.sharing_the_place_of(there[0]);
        let (left, right) = (PaperPoint(DVec2::ZERO), PaperPoint(DVec2::new(W, 0.0)));
        assert!(sharing.contains(&left) && sharing.contains(&right), "{sharing:?}");
    }

    /// The finding of the review: a point picked on a folded packet was the
    /// point of whichever layer the engine listed first. It is the point of
    /// the layer the player sees, from either side.
    #[test]
    fn a_pick_means_the_paper_on_top_seen_from_the_viewer() {
        // The left half folded over the right: the left half is on top.
        let sheet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let half = LineSpec::Free { point: DVec2::new(W / 2.0, 0.0), direction: Angle::from_degrees(90.0) };
        let halved =
            fold_step(&sheet, &Step::Fold { line: half, direction: Direction::Valley, flaps: FlapChoice::All })
                .expect("folds in half");
        let corner = Pos2::new(208.0, 2.0);
        let above = picks_of(&halved, Ticks::Off).anchor_at(&on_screen, corner, 12.0).expect("a corner lies there");
        assert_eq!(above.point.0, DVec2::ZERO, "the corner of the half folded over");
        let below = Picks::of(&halved, Ticks::Off, ViewFrom::Below);
        let below = below.anchor_at(&on_screen, corner, 12.0).expect("a corner lies there");
        assert_eq!(below.point.0, DVec2::new(W, 0.0), "from below: the corner of the half that stayed");
    }

    /// The finding of the review: where the edge of a flap lies on a crease,
    /// the pointer took the long edge, and the piece of the crease under it
    /// could not be reached.
    #[test]
    fn the_pointer_takes_the_shortest_of_the_edges_that_lie_on_each_other() {
        let mut suzanne = Preset::Suzanne.program();
        suzanne.truncate_steps(4);
        let packet = fold(&suzanne).expect("four steps of the Suzanne fold");
        let picks = picks_of(&packet, Ticks::Off);
        // On the right diagonal, above and below the crossing at (105, 192).
        let (above, below) = (Pos2::new(125.0, 212.0), Pos2::new(125.0, 172.0));
        let (upper, lower) =
            (picks.edges_at(&on_screen, above, 12.0, None), picks.edges_at(&on_screen, below, 12.0, None));
        assert!(upper.len() > 1, "the edge of the flap lies on the crease: {upper:?}");
        let crossing = DVec2::new(0.105, 0.192);
        let ends_at_the_crossing =
            |edge: &Edge| edge.on_packet.0.distance(crossing) < 1e-6 || edge.on_packet.1.distance(crossing) < 1e-6;
        assert!(ends_at_the_crossing(&upper[0]) && ends_at_the_crossing(&lower[0]), "the pieces of the crease first");
        assert!(!upper[0].same_place(&lower[0]), "two edges, so that one can be laid on the other");
        assert!(upper.windows(2).all(|pair| pair[0].length() <= pair[1].length()));
    }

    #[test]
    fn a_measured_point_lies_at_a_round_distance_from_the_nearer_end_of_its_edge() {
        let sheet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let picks = picks_of(&sheet, Ticks::Off);
        let measured = |x: f32, y: f32| {
            let pointer = Pos2::new(x, y);
            let on_packet = DVec2::new(f64::from(x), f64::from(y)) / 1000.0;
            picks.measured_at(&on_screen, pointer, on_packet, 12.0).expect("on an edge")
        };
        // 20.3 mm along the bottom edge: 20 mm, a step of five.
        let near_twenty = measured(20.3, 1.0);
        assert!(near_twenty.point.0.distance(DVec2::new(0.02, 0.0)) < 1e-12, "{near_twenty:?}");
        let measure = near_twenty.measure.expect("measured");
        assert!(measure.from_first == (measure.edge.on_packet.0.x < 0.1) && (measure.length - 0.02).abs() < 1e-12);
        // 68.5 mm: a third of the edge is 70 mm, within reach.
        assert!(measured(68.5, 1.0).point.0.distance(DVec2::new(0.07, 0.0)) < 1e-12);
        // 12.4 mm: no round length within two points, so a whole millimetre.
        assert!(measured(12.4, 0.0).point.0.distance(DVec2::new(0.012, 0.0)) < 1e-12);
        // Counted from the nearer end: 30 mm from the right corner.
        let from_the_right = measured(180.2, 0.0);
        assert!(from_the_right.point.0.distance(DVec2::new(0.18, 0.0)) < 1e-12);
        assert!((from_the_right.measure.expect("measured").length - 0.03).abs() < 1e-12);
        // A typed length moves the point along its edge.
        let typed = picks.measured(measure.with_length(0.0237));
        assert!(typed.point.0.distance(DVec2::new(0.0237, 0.0)) < 1e-12);
    }

    /// The finding of the review: a free line a few degrees off level had
    /// no mirror image and was refused. It snaps to level.
    #[test]
    fn a_free_line_nearly_square_to_an_edge_snaps_square() {
        let sheet = Packet::unfolded(Paper::A4_80).expect("A4 is valid");
        let picks = picks_of(&sheet, Ticks::Off);
        let from = DVec2::new(0.02, 0.2);
        let nearly_level = DVec2::new(0.19, 0.2 + 0.17 * 3.0_f64.to_radians().tan());
        let snapped = picks.squared(from, nearly_level).expect("three degrees off level");
        assert!((snapped.y - 0.2).abs() < 1e-12 && snapped.x > 0.18, "{snapped}");
        assert!(picks.is_square(from, snapped) && !picks.is_square(from, nearly_level));
        assert_eq!(picks.squared(from, snapped), None, "already level");
        assert_eq!(picks.squared(from, DVec2::new(0.19, 0.25)), None, "sixteen degrees off: meant");
    }

    #[test]
    fn ticks_lie_every_five_millimetres_from_both_ends_of_an_edge() {
        let dart = fold(&Preset::ClassicDart.program()).expect("the dart folds");
        let picks = picks_of(&dart, Ticks::On);
        assert!(picks.anchors().len() > picks.landmarks().len());
        // 40 mm along the rear edge of the wing, where the dart's bend begins.
        let wanted = dart.locate(PaperPoint(DVec2::new(0.04, 0.0))).expect("on the sheet");
        let found = picks.anchors().iter().find(|anchor| anchor.on_packet.distance(wanted) < 1e-9);
        let sharing = picks.sharing_the_place_of(found.expect("a tick lies there"));
        assert!(sharing.iter().any(|point| point.0.distance(DVec2::new(0.04, 0.0)) < 1e-9), "{sharing:?}");
    }

    #[test]
    fn the_distance_to_a_segment_is_measured_to_its_nearest_point() {
        let (from, to) = (Pos2::new(0.0, 0.0), Pos2::new(10.0, 0.0));
        assert_eq!(distance_to_segment(Pos2::new(5.0, 3.0), from, to), 3.0);
        assert_eq!(distance_to_segment(Pos2::new(14.0, 3.0), from, to), 5.0);
        assert_eq!(distance_to_segment(Pos2::new(3.0, 4.0), from, from), 5.0);
    }
}
