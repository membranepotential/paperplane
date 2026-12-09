//! The flight record (D18 "The three drawings"): height against distance on
//! graph paper, drawn while the plane flies, with the earlier throws of the
//! same plane as thin grey lines.

use egui::{Pos2, Rect, Ui};
use paper_geom::DVec3;

use super::flight::Path;
use super::text;
use crate::plane::FlightReady;
use crate::screen::MarkKind;
use crate::ui::pen::Pen;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;
use crate::ui::widgets;

/// How many earlier throws the record keeps. A series of 20 fits with room
/// for the throws that led to it.
pub const EARLIER_THROWS: usize = 32;
/// The most points one line of the record has.
pub const LINE_POINTS: usize = 160;

/// The throws of one plane that the record shows: what survives leaving the
/// Throw step and coming back with the same plane.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Log {
    /// The plane the throws belong to.
    plane: Option<FlightReady>,
    /// Oldest first.
    throws: Vec<Path>,
}

impl Log {
    /// The log for throws of `plane`: empty unless it already is that plane's.
    pub fn open_for(&mut self, plane: &FlightReady) {
        if self.plane.as_ref() != Some(plane) {
            *self = Log { plane: Some(plane.clone()), throws: Vec::new() };
        }
    }

    pub fn add(&mut self, path: Path) {
        self.throws.push(path);
        let extra = self.throws.len().saturating_sub(EARLIER_THROWS);
        self.throws.drain(..extra);
    }

    pub fn throws(&self) -> &[Path] {
        &self.throws
    }
}

/// How far the drawing reaches: from `back` behind the throw line to
/// `ahead` of it, and up to `up`, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub back: f64,
    pub ahead: f64,
    pub up: f64,
}

/// Round lengths an axis ends at, in metres.
const AXIS_ENDS: [f64; 10] = [5.0, 10.0, 15.0, 20.0, 30.0, 40.0, 60.0, 80.0, 100.0, 120.0];

impl Extent {
    /// The smallest extent with round ends that holds every point: at
    /// least 10 m ahead and 5 m up, so a short hop does not fill the paper.
    pub fn holding<'a>(points: impl Iterator<Item = &'a DVec3>) -> Extent {
        let (mut back, mut ahead, mut up) = (0.0_f64, 10.0_f64, 5.0_f64);
        for point in points {
            back = back.max(-point.x);
            ahead = ahead.max(point.x);
            up = up.max(point.y);
        }
        let round = |length: f64| AXIS_ENDS.into_iter().find(|end| *end >= length).unwrap_or(length.ceil());
        Extent { back: if back > 0.0 { round(back) } else { 0.0 }, ahead: round(ahead), up: round(up) }
    }

    /// Where a point of the hall lies on a drawing that fills `rect`.
    pub fn place(&self, point: DVec3, rect: Rect) -> Pos2 {
        let across = (point.x + self.back) / (self.back + self.ahead);
        let up = point.y / self.up;
        Pos2::new(
            rect.left() + rect.width() * across.clamp(0.0, 1.0) as f32,
            rect.bottom() - rect.height() * up.clamp(0.0, 1.0) as f32,
        )
    }
}

/// Draws the flight record: `earlier` throws in pencil, the `current` one in
/// ink with a dot where it ended or where the replay stands (`marker`).
/// Test name of the drawing: `flight-record`.
pub fn show(ui: &mut Ui, earlier: &[Path], current: &[DVec3], marker: Option<DVec3>) {
    let canvas = widgets::graph_paper(ui, theme::DRAWING_HEIGHT);
    registry::record(ui, TestId::new("flight-record"), &canvas.response, true);
    let extent = Extent::holding(earlier.iter().flat_map(Path::points).chain(current));
    widgets::axis_labels(&canvas, &text::distance_axis(extent.ahead), &text::height_axis(extent.up));
    // Room for the axis names above and below the lines.
    let area = canvas.rect.shrink2(egui::vec2(theme::SPACE_2, theme::SPACE_4));
    let line = |points: &[DVec3]| -> Vec<Pos2> { points.iter().map(|point| extent.place(*point, area)).collect() };
    for throw in earlier {
        Pen::PENCIL.paint(&canvas.painter, &line(throw.points()));
    }
    Pen::INK.paint(&canvas.painter, &line(current));
    // The thrower's hand: where every line starts.
    if let Some(release) = current.first().or_else(|| earlier.last().and_then(|throw| throw.points().first())) {
        widgets::paint_mark(&canvas.painter, extent.place(*release, area), MarkKind::Landmark);
    }
    if let Some(marker) = marker {
        widgets::paint_mark(&canvas.painter, extent.place(marker, area), MarkKind::SnapTarget);
    }
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;
    use crate::plane::{Origin, Plane};

    fn path(to: f64) -> Path {
        Path::through([DVec3::new(0.0, 1.8, 0.0), DVec3::new(to, 0.0, 0.0)].into_iter(), 2, 10)
    }

    fn ready(origin: Origin) -> FlightReady {
        Plane::new(origin).flight_ready().expect("it can be thrown").clone()
    }

    #[test]
    fn the_log_keeps_the_throws_of_one_plane_and_forgets_them_for_another() {
        let dart = ready(Origin::Preset(paper_fold::Preset::ClassicDart));
        let mut log = Log::default();
        log.open_for(&dart);
        log.add(path(8.0));
        log.add(path(9.0));
        log.open_for(&dart);
        assert_eq!(log.throws().len(), 2, "the same plane keeps its throws");
        log.open_for(&ready(Origin::BlankSheet));
        assert!(log.throws().is_empty(), "another plane starts a new record");
    }

    #[test]
    fn the_log_drops_its_oldest_throws() {
        let mut log = Log::default();
        for throw in 0..EARLIER_THROWS + 5 {
            log.add(path(throw as f64));
        }
        assert_eq!(log.throws().len(), EARLIER_THROWS);
        assert_eq!(log.throws()[0], path(5.0));
    }

    #[test]
    fn the_drawing_reaches_to_round_lengths_that_hold_every_flight() {
        let short = Extent::holding([DVec3::new(3.0, 1.8, 0.0)].iter());
        assert_eq!(short, Extent { back: 0.0, ahead: 10.0, up: 5.0 });
        let long = Extent::holding([DVec3::new(23.4, 6.2, 1.0), DVec3::new(-1.2, 0.0, 0.0)].iter());
        assert_eq!(long, Extent { back: 5.0, ahead: 30.0, up: 10.0 });
        assert_eq!(Extent::holding([DVec3::new(500.0, 0.0, 0.0)].iter()).ahead, 500.0);
    }

    #[test]
    fn points_lie_on_the_drawing_by_distance_and_height() {
        let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(210.0, 120.0));
        let extent = Extent { back: 5.0, ahead: 15.0, up: 5.0 };
        assert_eq!(extent.place(DVec3::new(-5.0, 0.0, 9.0), rect), rect.left_bottom());
        assert_eq!(extent.place(DVec3::new(15.0, 5.0, 0.0), rect), rect.right_top());
        assert_eq!(extent.place(DVec3::new(5.0, 2.5, 0.0), rect), rect.center());
        assert_eq!(extent.place(DVec3::new(99.0, 99.0, 0.0), rect), rect.right_top(), "never off the paper");
    }
}
