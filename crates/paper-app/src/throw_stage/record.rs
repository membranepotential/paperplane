//! The flight record (D18 "The three drawings"): height against distance on
//! graph paper, drawn while the plane flies, with the earlier throws of the
//! same plane as thin grey lines and a numbered mark where something
//! happened in the flight the view shows.

use egui::{Align2, FontId, Pos2, Rect, Stroke, Ui};
use paper_geom::DVec3;

use super::flight::{Airframe, Path};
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

/// What the screen keeps of one plane: the throws that the record shows,
/// and the plane as a flight needs it. Both survive leaving the Throw step
/// and coming back with the same plane.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Log {
    /// The plane the throws belong to.
    plane: Option<FlightReady>,
    /// Oldest first.
    throws: Vec<Path>,
    /// Worked out when the plane was first opened, so that coming back
    /// costs nothing.
    airframe: Option<Airframe>,
}

impl Log {
    /// The log for throws of `plane`: empty unless it already is that plane's.
    pub fn open_for(&mut self, plane: &FlightReady) {
        if self.plane.as_ref() != Some(plane) {
            *self = Log { plane: Some(plane.clone()), throws: Vec::new(), airframe: None };
        }
    }

    /// The plane of this log as a flight needs it, if it was kept.
    pub fn airframe(&self) -> Option<&Airframe> {
        self.airframe.as_ref()
    }

    pub fn keep(&mut self, airframe: Airframe) {
        self.airframe = Some(airframe);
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

/// The lines and marks of the flight record in one frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Record<'a> {
    /// Earlier throws, in pencil.
    pub earlier: &'a [Path],
    /// The throw the view shows, in ink.
    pub current: std::borrow::Cow<'a, [DVec3]>,
    /// Where the plane is on that line: where the flight ended, or where
    /// the replay stands.
    pub marker: Option<DVec3>,
    /// Where something happened in that throw, in the order of the list of
    /// events under the record: the first gets the number 1.
    pub events: Vec<DVec3>,
}

/// Draws the flight record. Test names: `flight-record` for the drawing and
/// `record-event-1`, `record-event-2`, ... for the marks of the events.
pub fn show(ui: &mut Ui, record: &Record<'_>) {
    let Record { earlier, current, marker, events } = record;
    let canvas = widgets::graph_paper(ui, theme::DRAWING_HEIGHT);
    registry::record(ui, TestId::new("flight-record"), &canvas.response, true);
    let extent = Extent::holding(earlier.iter().flat_map(Path::points).chain(current.iter()));
    widgets::axis_labels(&canvas, &text::distance_axis(extent.ahead), &text::height_axis(extent.up));
    let area = lines_area(canvas.rect);
    let line = |points: &[DVec3]| -> Vec<Pos2> { points.iter().map(|point| extent.place(*point, area)).collect() };
    for throw in *earlier {
        Pen::PENCIL.paint(&canvas.painter, &line(throw.points()));
    }
    Pen::INK.paint(&canvas.painter, &line(current));
    // The thrower's hand: where every line starts.
    if let Some(release) = current.first().or_else(|| earlier.last().and_then(|throw| throw.points().first())) {
        widgets::paint_mark(&canvas.painter, extent.place(*release, area), MarkKind::Landmark);
    }
    if let Some(marker) = marker {
        widgets::paint_mark(&canvas.painter, extent.place(*marker, area), MarkKind::SnapTarget);
    }
    for (index, event) in events.iter().enumerate() {
        let at = event_mark(extent.place(*event, area), canvas.rect);
        let stroke = Stroke::new(theme::HAIRLINE, theme::INK);
        canvas.painter.circle(at, EVENT_RADIUS, theme::PAPER, stroke);
        let number = format!("{}", index + 1);
        canvas.painter.text(at, Align2::CENTER_CENTER, number, FontId::proportional(theme::TEXT_SMALL), theme::INK);
        let mark = Rect::from_center_size(at, egui::Vec2::splat(2.0 * EVENT_RADIUS));
        registry::record_rect(ui, TestId::indexed("record-event", index + 1), mark);
    }
}

/// The floor of the drawing lies this far above the lower edge of the
/// paper: the name of the distance stands below it, and the mark of a
/// landed plane, which lies on the floor, does not cover that name.
const FLOOR_ABOVE_EDGE: f32 = theme::SPACE_6 + theme::SPACE_1;

/// The part of the drawing `paper` that the lines of the throws fill: it
/// leaves room for the name of the height above and of the distance below.
fn lines_area(paper: Rect) -> Rect {
    Rect::from_min_max(
        paper.min + egui::vec2(theme::SPACE_2, theme::SPACE_4),
        paper.max - egui::vec2(theme::SPACE_2, FLOOR_ABOVE_EDGE),
    )
}

/// The radius of the numbered mark of an event, in points.
const EVENT_RADIUS: f32 = 7.0;
/// The mark stands this far above the point of the line it names, so the
/// line shows below it.
const EVENT_LIFT: f32 = 11.0;

/// Where the mark of an event at `point` of the line stands: above it, and
/// wholly on the drawing `paper`.
fn event_mark(point: Pos2, paper: Rect) -> Pos2 {
    let room = paper.shrink(EVENT_RADIUS + 1.0);
    Pos2::new(point.x, point.y - EVENT_LIFT).clamp(room.min, room.max)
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

    /// The name of the distance is one line of small text along the lower
    /// edge (`widgets::axis_labels`). The mark of a plane on the floor ends
    /// above it.
    #[test]
    fn the_mark_of_a_landed_plane_leaves_the_name_of_the_distance_free() {
        let paper = Rect::from_min_max(pos2(20.0, 100.0), pos2(260.0, 268.0));
        let extent = Extent { back: 0.0, ahead: 15.0, up: 5.0 };
        let landed = extent.place(DVec3::new(14.6, 0.0, 0.0), lines_area(paper));
        let name_top = paper.bottom() - theme::SPACE_1 - 1.4 * theme::TEXT_SMALL;
        assert!(landed.y + theme::SNAP_MARK_RADIUS <= name_top, "{landed:?} above {name_top}");
        let top = extent.place(DVec3::new(3.0, 5.0, 0.0), lines_area(paper));
        assert!(paper.contains(top) && top.y >= paper.top() + theme::TEXT_SMALL, "{top:?}");
    }

    #[test]
    fn the_mark_of_an_event_stands_above_its_point_and_on_the_paper() {
        let paper = Rect::from_min_max(pos2(10.0, 20.0), pos2(210.0, 120.0));
        assert_eq!(event_mark(pos2(100.0, 80.0), paper), pos2(100.0, 80.0 - EVENT_LIFT));
        for corner in [paper.left_top(), paper.right_bottom()] {
            let mark = Rect::from_center_size(event_mark(corner, paper), egui::Vec2::splat(2.0 * EVENT_RADIUS));
            assert!(paper.contains_rect(mark), "{mark:?}");
        }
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
