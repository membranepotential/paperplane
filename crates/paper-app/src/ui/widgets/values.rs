//! Values: sliders with a field for the exact number, gauges of a live
//! value on a scale, the replay bar, and how a quantity is written.

use std::ops::RangeInclusive;
use std::sync::Arc;

use egui::{
    Align2, CornerRadius, CursorIcon, FontId, Galley, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2,
    WidgetInfo,
};

use super::base::{metrics, paint_focus};
use super::buttons::{Icon, icon_button};
use super::prose::{live_readout, number_readout};
use super::surfaces::row;
use crate::ui::number::{shown_number, typed_number};
use crate::ui::registry::{self, TestId};
use crate::ui::text;
use crate::ui::theme;

/// A label, the value with its unit, and the slider below.
pub fn labelled_slider(
    ui: &mut Ui,
    id: TestId,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    unit: Unit,
) -> Response {
    number_readout(ui, label, &unit.format(*value));
    let height = metrics(ui).control_height;
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = height;
            ui.add(egui::Slider::new(value, range).show_value(false).text(""))
        })
        .inner;
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    paint_focus(ui, &response);
    registry::record(ui, id, &response, true);
    response
}

/// What a scale shows besides its value: a band of values that are fine,
/// and values with a name. Used by [`scale_gauge`] and [`number_slider`].
/// `Scale::default()` shows neither.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scale<'a> {
    /// The values that are fine, such as the speeds a plane flies at: a
    /// band of highlighter behind the rail. A gauge whose value lies
    /// outside it turns `mountain` red.
    pub band: Option<RangeInclusive<f64>>,
    /// Values with a name, such as the stall angle: each a tick across the
    /// rail with its name beside it.
    pub marks: &'a [(f64, &'a str)],
    /// How the names stand below a rail that lies across.
    pub names: Names,
}

/// How the names of a scale's marks stand below a rail that lies across.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Names {
    /// Each under its tick, and a row lower where it would run into the
    /// name before it: as many rows as that takes, none without a mark.
    #[default]
    Stacked,
    /// In one row, which is there also without a mark; a name that would run
    /// into another moves aside. A mark that comes or goes, such as one the
    /// program finds while the player looks, then moves nothing below the
    /// scale (D80).
    OneRowKept,
}

impl Scale<'_> {
    /// Whether `value` lies outside the band. Never without a band.
    fn out_of_band(&self, value: f64) -> bool {
        self.band.as_ref().is_some_and(|band| !band.contains(&value))
    }
}

/// How far along `range` a value lies, from 0 to 1.
fn share(range: &RangeInclusive<f64>, value: f64) -> f32 {
    let span = (range.end() - range.start()).max(f64::EPSILON);
    ((value - range.start()) / span).clamp(0.0, 1.0) as f32
}

/// The names of a scale's marks below a rail that lies across: each stands
/// under its tick where there is room, and otherwise as [`Names`] says.
struct MarkNames {
    /// Per mark: its tick, counted from the rail's left end; its name; the
    /// name's left edge, counted the same way; its row.
    names: Vec<(f32, Arc<Galley>, f32, usize)>,
    row_height: f32,
    rows: usize,
}

impl MarkNames {
    /// The names for a rail `width` wide on which `x_of` places a value.
    fn new(ui: &Ui, scale: &Scale<'_>, width: f32, x_of: impl Fn(f64) -> f32) -> Self {
        let font = FontId::proportional(theme::TEXT_SMALL);
        let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let mut marks: Vec<(f32, Arc<Galley>)> = scale
            .marks
            .iter()
            .map(|(at, name)| (x_of(*at), ui.painter().layout_no_wrap((*name).to_owned(), font.clone(), theme::PENCIL)))
            .collect();
        marks.sort_by(|a, b| a.0.total_cmp(&b.0));
        let under_tick =
            |tick: f32, name: &Galley| (tick - name.size().x / 2.0).clamp(0.0, (width - name.size().x).max(0.0));
        match scale.names {
            Names::Stacked => {
                let mut row_ends: Vec<f32> = Vec::new();
                let names = marks
                    .into_iter()
                    .map(|(tick, name)| {
                        let left = under_tick(tick, &name);
                        let row =
                            row_ends.iter().position(|end| end + theme::SPACE_1 <= left).unwrap_or(row_ends.len());
                        row_ends.resize(row_ends.len().max(row + 1), 0.0);
                        row_ends[row] = left + name.size().x;
                        (tick, name, left, row)
                    })
                    .collect();
                MarkNames { names, row_height, rows: row_ends.len() }
            }
            Names::OneRowKept => {
                let mut lefts: Vec<f32> = marks.iter().map(|(tick, name)| under_tick(*tick, name)).collect();
                // Each right of the one before, then each left of the one
                // after and inside the rail.
                let mut end = f32::NEG_INFINITY;
                for (left, (_, name)) in lefts.iter_mut().zip(&marks) {
                    *left = left.max(end + theme::SPACE_1);
                    end = *left + name.size().x;
                }
                let mut next = width + theme::SPACE_1;
                for (left, (_, name)) in lefts.iter_mut().zip(&marks).rev() {
                    *left = left.min(next - theme::SPACE_1 - name.size().x).max(0.0);
                    next = *left;
                }
                let names = marks.into_iter().zip(lefts).map(|((tick, name), left)| (tick, name, left, 0)).collect();
                MarkNames { names, row_height, rows: 1 }
            }
        }
    }

    fn height(&self) -> f32 {
        self.rows as f32 * (self.row_height + theme::SPACE_1 / 2.0)
    }

    /// The ticks, for a rail that begins at `left` and is crossed over `across`.
    fn ticks(&self, painter: &Painter, left: f32, across: egui::Rangef) -> Vec<Shape> {
        let stroke = Stroke::new(theme::ICON_STROKE, theme::INK);
        self.names
            .iter()
            .map(|(tick, ..)| {
                let x = painter.round_to_pixel_center(left + tick);
                Shape::line_segment([Pos2::new(x, across.min), Pos2::new(x, across.max)], stroke)
            })
            .collect()
    }

    /// Paints the names, with the first row at `top`.
    fn paint(self, painter: &Painter, left: f32, top: f32) {
        let row = self.row_height + theme::SPACE_1 / 2.0;
        for (_, name, name_left, in_row) in self.names {
            let at = Pos2::new(left + name_left, top + theme::SPACE_1 / 2.0 + in_row as f32 * row);
            painter.galley(at, name, theme::PENCIL);
        }
    }
}

/// A slider with a field for the exact number: the label, the field with
/// the value and its unit, and the slider below. The player drags the
/// slider, or clicks the field and types. `scale` adds a band and named
/// marks to the slider, such as the speeds a plane flies at;
/// `Scale::default()` adds nothing. The response is the slider's and the
/// field's together: `changed()` is true when either changed the value.
/// Test names: `<id>` for the slider, `<id>-number` for the field,
/// `<id>-band` for the band and `<id>-mark-1`, `<id>-mark-2`, ... for the
/// ticks of the marks, counted along the slider.
pub fn number_slider(
    ui: &mut Ui,
    id: TestId,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    unit: Unit,
    scale: &Scale<'_>,
) -> Response {
    let height = metrics(ui).control_height;
    let span = (range.end() - range.start()).abs();
    let field = ui
        .horizontal(|ui| {
            ui.label(egui::RichText::new(label).color(theme::PENCIL));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().interact_size = Vec2::new(theme::NUMBER_FIELD_WIDTH, height);
                let field = egui::DragValue::new(value)
                    .range(range.clone())
                    .speed(span / 200.0)
                    .fixed_decimals(unit.decimals())
                    .custom_formatter(|value, _| shown_number(value, unit.decimals()))
                    .suffix(unit.suffix())
                    .custom_parser(typed_number)
                    // A long typed text scrolls inside the field, which
                    // otherwise grows out of its panel or card.
                    .clip_text(true);
                ui.add(field)
            })
            .inner
        })
        .inner;
    paint_focus(ui, &field);
    registry::record(ui, id.part("number"), &field, true);

    // The band and the ticks lie behind the slider's handle.
    let behind = ui.painter().add(Shape::Noop);
    let slider = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = height;
            ui.add(egui::Slider::new(value, range.clone()).show_value(false).text(""))
        })
        .inner;
    let slider = slider.on_hover_cursor(CursorIcon::PointingHand);
    let rect = slider.rect;
    // Where egui's slider puts the middle of its handle for a value.
    let reach = slider_handle_inset(ui, rect);
    let x_of = |value: f64| reach + (rect.width() - 2.0 * reach) * share(&range, value);
    let across =
        egui::Rangef::new(rect.center().y - theme::GAUGE_TICK / 2.0, rect.center().y + theme::GAUGE_TICK / 2.0);
    let names = MarkNames::new(ui, scale, rect.width(), x_of);
    let mut shapes = Vec::new();
    if let Some(band) = &scale.band {
        let along = (rect.left() + x_of(*band.start()))..=(rect.left() + x_of(*band.end()));
        let band = Rect::from_x_y_ranges(along, across);
        shapes.push(Shape::rect_filled(band, CornerRadius::same(theme::CORNER), theme::MARKER));
        registry::record_rect(ui, id.part("band"), band);
    }
    shapes.extend(names.ticks(ui.painter(), rect.left(), across));
    ui.painter().set(behind, Shape::Vec(shapes));
    for (index, (tick, ..)) in names.names.iter().enumerate() {
        let x = rect.left() + tick;
        let mark = Rect::from_x_y_ranges((x - 0.5)..=(x + 0.5), across);
        registry::record_rect(ui, id.part(&format!("mark-{}", index + 1)), mark);
    }
    if names.rows > 0 {
        let (below, _) = ui.allocate_exact_size(Vec2::new(rect.width(), names.height()), Sense::hover());
        names.paint(ui.painter(), rect.left(), below.top());
    }
    paint_focus(ui, &slider);
    registry::record(ui, id, &slider, true);
    slider.union(field)
}

/// Which way a [`scale_gauge`] lies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GaugeShape {
    /// The rail lies across the panel, with the names of the marks below.
    Across,
    /// The rail stands `height` points high, such as a height or a speed
    /// beside the view, with the names of the marks at its right.
    Upright { height: f32 },
}

/// A live value on a scale with a band and any number of named marks, such
/// as the speed of a flight with the speeds the plane flies at as the band
/// and its stall speed as a mark. Outside the band the bar turns `mountain`
/// red. [`gauge`] is the simple case of one limit.
pub fn scale_gauge(
    ui: &mut Ui,
    label: &str,
    value: f64,
    range: RangeInclusive<f64>,
    unit: Unit,
    scale: &Scale<'_>,
    shape: GaugeShape,
) {
    live_readout(ui, label, &unit.format(value));
    let colour = if scale.out_of_band(value) { theme::MOUNTAIN } else { theme::VALLEY };
    let corner = CornerRadius::same(theme::CORNER);
    let inset = (theme::GAUGE_TICK - theme::GAUGE_RAIL) / 2.0;
    match shape {
        GaugeShape::Across => {
            let width = ui.available_width();
            let names = MarkNames::new(ui, scale, width, |value| width * share(&range, value));
            let size = Vec2::new(width, theme::GAUGE_TICK + names.height());
            let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
            response.widget_info(|| WidgetInfo::slider(false, value, label));
            if !ui.is_rect_visible(rect) {
                return;
            }
            let painter = ui.painter();
            let x_of = |value: f64| rect.left() + rect.width() * share(&range, value);
            let across = egui::Rangef::new(rect.top(), rect.top() + theme::GAUGE_TICK);
            if let Some(band) = &scale.band {
                let band = Rect::from_x_y_ranges(x_of(*band.start())..=x_of(*band.end()), across);
                painter.rect_filled(band, corner, theme::MARKER);
            }
            let rail = Rect::from_x_y_ranges(rect.x_range(), across.shrink(inset));
            painter.rect_filled(rail, corner, theme::GRID);
            painter.rect_filled(rail.with_max_x(x_of(value)), corner, colour);
            painter.extend(names.ticks(painter, rect.left(), across));
            names.paint(painter, rect.left(), across.max);
        }
        GaugeShape::Upright { height } => {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
            response.widget_info(|| WidgetInfo::slider(false, value, label));
            if !ui.is_rect_visible(rect) {
                return;
            }
            let painter = ui.painter();
            let font = FontId::proportional(theme::TEXT_SMALL);
            let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
            // Half a line is left free at both ends, for the name of a mark there.
            let (top, bottom) = (rect.top() + row_height / 2.0, rect.bottom() - row_height / 2.0);
            let y_of = |value: f64| bottom - (bottom - top) * share(&range, value);
            let across = egui::Rangef::new(rect.left(), rect.left() + theme::GAUGE_TICK);
            if let Some(band) = &scale.band {
                let band = Rect::from_x_y_ranges(across, y_of(*band.end())..=y_of(*band.start()));
                painter.rect_filled(band, corner, theme::MARKER);
            }
            let rail = Rect::from_x_y_ranges(across.shrink(inset), top..=bottom);
            painter.rect_filled(rail, corner, theme::GRID);
            painter.rect_filled(rail.with_min_y(y_of(value)), corner, colour);
            // From the top down; a name moves down where it would run into
            // the one above it.
            let mut marks: Vec<(f32, &str)> = scale.marks.iter().map(|(at, name)| (y_of(*at), *name)).collect();
            marks.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut free_from = f32::NEG_INFINITY;
            for (y, name) in marks {
                let y = painter.round_to_pixel_center(y);
                painter.hline(across, y, Stroke::new(theme::ICON_STROKE, theme::INK));
                let name_top = (y - row_height / 2.0).max(free_from);
                let at = Pos2::new(across.max + theme::SPACE_1, name_top);
                painter.text(at, Align2::LEFT_TOP, name, font.clone(), theme::PENCIL);
                free_from = name_top + row_height;
            }
        }
    }
}

/// A live value on a scale, such as the angle of attack during a flight,
/// with a `limit` marked on the scale and named, such as the stall angle.
/// Beyond the limit the bar turns `mountain` red.
pub fn gauge(ui: &mut Ui, label: &str, value: f64, range: RangeInclusive<f64>, unit: Unit, limit: Option<(f64, &str)>) {
    live_readout(ui, label, &unit.format(value));
    let height = theme::GAUGE_TICK + theme::TEXT_SMALL + theme::SPACE_1;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    response.widget_info(|| WidgetInfo::slider(false, value, label));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let span = (range.end() - range.start()).max(f64::EPSILON);
    let x_of = |v: f64| rect.left() + rect.width() * ((v - range.start()) / span).clamp(0.0, 1.0) as f32;
    let rail = Rect::from_min_size(
        Pos2::new(rect.left(), rect.top() + (theme::GAUGE_TICK - theme::GAUGE_RAIL) / 2.0),
        Vec2::new(rect.width(), theme::GAUGE_RAIL),
    );
    let corner = CornerRadius::same(theme::CORNER);
    painter.rect_filled(rail, corner, theme::GRID);
    let beyond = limit.is_some_and(|(limit, _)| value > limit);
    let filled = Rect::from_min_max(rail.min, Pos2::new(x_of(value), rail.bottom()));
    painter.rect_filled(filled, corner, if beyond { theme::MOUNTAIN } else { theme::VALLEY });
    if let Some((limit, name)) = limit {
        let x = painter.round_to_pixel_center(x_of(limit));
        painter.vline(x, rect.top()..=(rect.top() + theme::GAUGE_TICK), Stroke::new(theme::ICON_STROKE, theme::INK));
        let anchor = if x > rect.center().x { Align2::RIGHT_TOP } else { Align2::LEFT_TOP };
        let at = Pos2::new(x, rect.top() + theme::GAUGE_TICK + theme::SPACE_1 / 2.0);
        painter.text(at, anchor, name, FontId::proportional(theme::TEXT_SMALL), theme::PENCIL);
    }
}

/// What the player did with a [`time_slider`] in this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeSlider {
    /// Play or pause was pressed: the screen flips its `playing`.
    pub toggled: bool,
    /// The player moved the slider; `time` holds the new moment.
    pub scrubbed: bool,
    /// Where the slider is, for a screen that draws marks on it. The
    /// handle's centre runs from one end to the other less
    /// [`slider_handle_inset`] at each.
    pub slider: Rect,
}

/// How far the centre of a slider's handle stays from the ends of the
/// slider's rectangle: half the handle's width.
pub fn slider_handle_inset(ui: &Ui, slider: Rect) -> f32 {
    let aspect = match ui.style().visuals.handle_shape {
        egui::style::HandleShape::Circle => 1.0,
        egui::style::HandleShape::Rect { aspect_ratio } => aspect_ratio,
    };
    slider.height() / 2.5 * aspect
}

/// The replay bar (D18 "Replay"): play or pause, a slider over the time of a
/// flight, and "2.4 s of 5.1 s". It fills `rect`, usually a `bottom_strip`. In
/// a row narrower than `theme::TIME_ROW_NARROW`, such as a phone's, the
/// readout is the moment alone, "2.4 s", and the slider has the room: its
/// right end is the end of the flight.
/// Test names: `<name>` for the slider and `<name>-play` for the button.
pub fn time_slider(
    ui: &mut Ui,
    name: &'static str,
    rect: Rect,
    playing: bool,
    time: &mut f64,
    duration: f64,
) -> TimeSlider {
    let metrics = metrics(ui);
    row(ui, name, rect, |ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_2;
        let (icon, label) = if playing { (Icon::Pause, text::PAUSE) } else { (Icon::Play, text::PLAY) };
        let toggled = icon_button(ui, TestId::prefixed(name, "play"), icon, label, duration > 0.0).clicked();
        let (readout_width, readout) = if rect.width() < theme::TIME_ROW_NARROW {
            (theme::TIME_NOW_WIDTH, Unit::Seconds.format(*time))
        } else {
            (theme::TIME_READOUT_WIDTH, text::time_of(*time, duration))
        };
        let slider_width = (ui.available_width() - readout_width - theme::SPACE_2).max(theme::SPACE_6);
        let response = ui
            .scope(|ui| {
                ui.spacing_mut().slider_width = slider_width;
                ui.spacing_mut().interact_size.y = metrics.control_height;
                ui.add(egui::Slider::new(time, 0.0..=duration.max(0.0)).show_value(false))
            })
            .inner;
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        paint_focus(ui, &response);
        registry::record(ui, TestId::new(name), &response, true);
        let (place, _) = ui.allocate_exact_size(Vec2::new(readout_width, metrics.control_height), Sense::hover());
        ui.painter().text(place.right_center(), Align2::RIGHT_CENTER, readout, theme::live_number(), theme::INK);
        TimeSlider { toggled, scrubbed: response.changed(), slider: response.rect }
    })
}

/// How a quantity is written: unit and decimals (D18 "Words").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Metres,
    Seconds,
    Degrees,
    MetresPerSecond,
    Grams,
    Millimetres,
    GramsPerSquareMetre,
}

impl Unit {
    /// The value with its unit, such as "12.4 m" (`shown_number`).
    pub fn format(self, value: f64) -> String {
        format!("{}{}", shown_number(value, self.decimals()), self.suffix())
    }

    /// How many digits are written after the point.
    pub fn decimals(self) -> usize {
        match self {
            Unit::Metres | Unit::Seconds | Unit::MetresPerSecond | Unit::Grams => 1,
            Unit::Degrees | Unit::Millimetres | Unit::GramsPerSquareMetre => 0,
        }
    }

    /// What follows the number, with the space where the unit takes one.
    pub fn suffix(self) -> &'static str {
        match self {
            Unit::Metres => " m",
            Unit::Seconds => " s",
            Unit::Degrees => "°",
            Unit::MetresPerSecond => " m/s",
            Unit::Grams => " g",
            Unit::Millimetres => " mm",
            Unit::GramsPerSquareMetre => " g/m²",
        }
    }
}
