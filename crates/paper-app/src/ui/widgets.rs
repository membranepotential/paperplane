//! The shared parts of every screen (D18): panel, panel title, buttons,
//! labelled slider, number readout, hint line, graph-paper canvas, tabs, the
//! three-step control. Screens build from these and do not style egui widgets
//! themselves. Every control records a test name in the registry.

use std::ops::RangeInclusive;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Galley, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, TextStyle, Ui, UiBuilder, Vec2, WidgetInfo,
};

use crate::state::Step;
use crate::ui::registry::{self, TestId};
use crate::ui::text;
use crate::ui::theme::{self, Metrics};

/// A panel of graph paper at `rect` with a soft shadow onto the scene. Its
/// content scrolls when it does not fit. Pointer input on the panel never
/// reaches the 3D view behind it.
pub fn panel<R>(ui: &mut Ui, name: &'static str, rect: Rect, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let painter = ui.painter();
    painter.add(theme::PANEL_SHADOW.as_shape(rect, CornerRadius::same(theme::CORNER)));
    painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::PAPER);
    ui.interact(rect, Id::unique(name).with("background"), Sense::click_and_drag());
    let inner = rect.shrink(theme::SPACE_3);
    let mut child = ui.new_child(UiBuilder::new().id_salt(name).max_rect(inner));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.set_width(ui.available_width());
            contents(ui)
        })
        .inner
}

/// Content inside a surface someone else drew, such as the body of the
/// pull-up sheet: scrolls like a panel's, without background or shadow.
pub fn panel_body<R>(ui: &mut Ui, name: &'static str, rect: Rect, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().id_salt(name).max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.set_width(ui.available_width());
            contents(ui)
        })
        .inner
}

/// The tool row: controls side by side, scrolling sideways when the window
/// is too narrow for all of them.
pub fn tool_row<R>(ui: &mut Ui, name: &'static str, rect: Rect, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().id_salt(name).max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    egui::ScrollArea::horizontal()
        .id_salt(name)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(&mut child, |ui| {
            ui.set_height(rect.height());
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), contents).inner
        })
        .inner
}

/// A wider gap between groups of tools.
pub fn tool_gap(ui: &mut Ui) {
    ui.add_space(theme::SPACE_4);
}

/// A slider for the tool row: label, slider and value in one line.
pub fn inline_slider(
    ui: &mut Ui,
    id: TestId,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    unit: Unit,
) -> Response {
    let height = metrics(ui).control_height;
    ui.label(egui::RichText::new(label).color(theme::PENCIL));
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = theme::INLINE_SLIDER_WIDTH;
            ui.spacing_mut().interact_size.y = height;
            ui.add(egui::Slider::new(value, range).show_value(false))
        })
        .inner;
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let readout = unit.format(*value);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(theme::READOUT_WIDTH, height), Sense::hover());
    ui.painter().text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        readout,
        FontId::monospace(theme::TEXT_BODY),
        theme::INK,
    );
    paint_focus(ui, &response);
    registry::record(ui, id, &response, true);
    ui.add_space(theme::SPACE_3);
    response
}

/// A crease in a drawing, in the line convention of origami diagrams:
/// valley dashed blue, mountain dash-dot red, guide thin pencil (D18).
pub fn crease_line(painter: &Painter, from: Pos2, to: Pos2, kind: paper_fold::CreaseKind) {
    use paper_fold::CreaseKind;
    let path = [from, to];
    match kind {
        CreaseKind::Valley => {
            let stroke = Stroke::new(theme::CREASE_WIDTH, theme::VALLEY);
            painter.extend(Shape::dashed_line(&path, stroke, theme::VALLEY_DASH.0, theme::VALLEY_DASH.1));
        }
        CreaseKind::Mountain => {
            let stroke = Stroke::new(theme::CREASE_WIDTH, theme::MOUNTAIN);
            painter.extend(Shape::dashed_line_with_offset(
                &path,
                stroke,
                &theme::MOUNTAIN_DASHES,
                &theme::MOUNTAIN_GAPS,
                0.0,
            ));
        }
        CreaseKind::Guide => {
            painter.line_segment(path, Stroke::new(theme::GUIDE_WIDTH, theme::PENCIL));
        }
    }
}

/// A strip of paper along an edge of the window, such as the top bar. Like a
/// panel, but its content is laid out by the caller, without scrolling.
pub fn bar(ui: &mut Ui, name: &'static str, rect: Rect) {
    let painter = ui.painter();
    painter.add(theme::PANEL_SHADOW.as_shape(rect, CornerRadius::ZERO));
    painter.rect_filled(rect, CornerRadius::ZERO, theme::PAPER);
    ui.interact(rect, Id::unique(name).with("background"), Sense::click_and_drag());
}

/// A child `Ui` that fills `rect`, laid out left to right and centred
/// vertically: the content of a bar.
pub fn row<R>(ui: &mut Ui, name: &'static str, rect: Rect, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(
        UiBuilder::new().id_salt(name).max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    contents(&mut child)
}

/// The title of a panel or of a section in it.
pub fn panel_title(ui: &mut Ui, title: &str) {
    ui.label(egui::RichText::new(title).text_style(TextStyle::Heading));
}

/// A `GRID` line across the panel: separates sections, which have no border
/// or shadow of their own (D18).
pub fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::SPACE_2), Sense::hover());
    let y = ui.painter().round_to_pixel_center(rect.center().y);
    ui.painter().hline(rect.x_range(), y, Stroke::new(theme::HAIRLINE, theme::GRID));
}

/// A line of secondary text.
pub fn note(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(theme::PENCIL)).wrap());
}

/// The filled button of a screen's main action, such as "Throw".
pub fn primary_button(ui: &mut Ui, id: TestId, label: &str, enabled: bool) -> Response {
    let metrics = metrics(ui);
    let width = ui.available_width();
    button(ui, id, label, Look::Primary, enabled, Vec2::new(width, metrics.control_height))
}

/// A button of the tool row. `selected` marks the active tool.
pub fn tool_button(ui: &mut Ui, id: TestId, label: &str, selected: bool, enabled: bool) -> Response {
    let height = metrics(ui).control_height;
    button(ui, id, label, Look::Tool { selected }, enabled, Vec2::new(0.0, height))
}

/// One row of a list, such as a fold step. `number` is shown in mono on the left.
pub fn list_row(ui: &mut Ui, id: TestId, number: usize, label: &str, selected: bool) -> Response {
    let metrics = metrics(ui);
    let width = ui.available_width();
    let number = format!("{number}");
    let number_galley = ui.painter().layout_no_wrap(number, FontId::monospace(theme::TEXT_BODY), theme::PENCIL);
    let indent = theme::SPACE_6;
    let label_galley = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(theme::TEXT_BODY),
        theme::INK,
        width - indent - theme::SPACE_2,
    );
    let height = metrics.control_height.max(label_galley.size().y + theme::SPACE_2);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::ListItem, true, selected, label));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if selected {
            theme::MARKER
        } else if response.hovered() {
            theme::GRID
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(rect, CornerRadius::same(theme::CORNER), fill);
        let text_top = rect.center().y - label_galley.size().y / 2.0;
        painter.galley(Pos2::new(rect.left() + theme::SPACE_1, text_top), number_galley, theme::PENCIL);
        painter.galley(Pos2::new(rect.left() + indent, text_top), label_galley, theme::INK);
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, true);
    response
}

/// A label, the value with its unit in mono, and the slider below.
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

/// A label on the left and a number with its unit on the right, in mono so
/// that changing digits do not shift (D18).
pub fn number_readout(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(theme::PENCIL));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).monospace().color(theme::INK));
        });
    });
}

/// Whether a hint is ordinary guidance or explains a problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Guide,
    Problem,
}

/// The one line of hint text above or beside the tool row. Long text wraps
/// to a second line rather than being cut off.
pub fn hint_line(ui: &mut Ui, rect: Rect, text: &str, tone: Tone) {
    let colour = match tone {
        Tone::Guide => theme::INK,
        Tone::Problem => theme::MOUNTAIN,
    };
    // One line, cut with an ellipsis: a second line would run into the tools.
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), FontId::proportional(theme::TEXT_BODY), colour);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let galley = ui.painter().layout_job(job);
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter().with_clip_rect(rect).galley(Pos2::new(rect.left(), top), galley, colour);
}

/// A drawing surface of graph paper (D18): the crease pattern and the flight
/// record are drawn on it.
pub struct Canvas {
    pub rect: Rect,
    /// Clipped to `rect`.
    pub painter: Painter,
}

impl std::fmt::Debug for Canvas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Canvas").field("rect", &self.rect).finish_non_exhaustive()
    }
}

pub fn graph_paper(ui: &mut Ui, height: f32) -> Canvas {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, CornerRadius::ZERO, theme::PAPER);
    let minor = Stroke::new(theme::HAIRLINE, theme::GRID.gamma_multiply(theme::GRID_MINOR_OPACITY));
    let major = Stroke::new(theme::HAIRLINE, theme::GRID);
    let columns = (rect.width() / theme::GRID_CELL).ceil() as usize;
    let rows = (rect.height() / theme::GRID_CELL).ceil() as usize;
    for i in 0..=columns {
        let x = painter.round_to_pixel_center(rect.left() + i as f32 * theme::GRID_CELL);
        let stroke = if i % theme::GRID_MAJOR_EVERY == 0 { major } else { minor };
        painter.vline(x, rect.y_range(), stroke);
    }
    for i in 0..=rows {
        let y = painter.round_to_pixel_center(rect.top() + i as f32 * theme::GRID_CELL);
        let stroke = if i % theme::GRID_MAJOR_EVERY == 0 { major } else { minor };
        painter.hline(rect.x_range(), y, stroke);
    }
    painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(theme::HAIRLINE, theme::GRID), StrokeKind::Inside);
    Canvas { rect, painter }
}

/// Names of the axes of a drawing: across along the bottom, up at the top left.
pub fn axis_labels(canvas: &Canvas, across: &str, up: &str) {
    let font = FontId::proportional(theme::TEXT_SMALL);
    let inset = Vec2::splat(theme::SPACE_1);
    canvas.painter.text(canvas.rect.right_bottom() - inset, Align2::RIGHT_BOTTOM, across, font.clone(), theme::PENCIL);
    canvas.painter.text(canvas.rect.left_top() + inset, Align2::LEFT_TOP, up, font, theme::PENCIL);
}

/// A tab of a pull-up sheet: something with a label and a test name.
pub trait Tab: Copy + Eq + 'static {
    const ALL: &'static [Self];
    fn label(self) -> &'static str;
    fn test_id(self) -> TestId;
}

/// A row of tabs filling `rect`. Returns the tab that was clicked.
pub fn tabs<T: Tab>(ui: &mut Ui, rect: Rect, current: T) -> Option<T> {
    let width = rect.width() / T::ALL.len() as f32;
    let mut clicked = None;
    for (i, &tab) in T::ALL.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + Vec2::new(i as f32 * width, 0.0), Vec2::new(width, rect.height()));
        let id = Id::unique("tab").with(tab.test_id().as_str());
        let response = ui.interact(cell, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let selected = tab == current;
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, selected, tab.label()));
        let painter = ui.painter();
        if response.hovered() && !selected {
            painter.rect_filled(cell, CornerRadius::same(theme::CORNER), theme::GRID);
        }
        let font = if selected {
            FontId::new(theme::TEXT_BODY, theme::bold())
        } else {
            FontId::proportional(theme::TEXT_BODY)
        };
        let colour = if selected { theme::INK } else { theme::PENCIL };
        painter.text(cell.center(), Align2::CENTER_CENTER, tab.label(), font, colour);
        if selected {
            let underline = Rect::from_min_max(
                Pos2::new(cell.left() + theme::SPACE_3, cell.bottom() - theme::SPACE_1 / 2.0 - theme::HAIRLINE * 2.0),
                Pos2::new(cell.right() - theme::SPACE_3, cell.bottom() - theme::SPACE_1 / 2.0),
            );
            painter.rect_filled(underline, CornerRadius::ZERO, theme::INK);
        }
        paint_focus(ui, &response);
        registry::record(ui, tab.test_id(), &response, true);
        if response.clicked() {
            clicked = Some(tab);
        }
    }
    clicked
}

/// The three steps as one control (D18): Fold, Shape, Throw. `blocked` says
/// why Throw cannot be entered, if it cannot. Returns the step clicked.
pub fn step_control(ui: &mut Ui, rect: Rect, current: Step, blocked: Option<&str>) -> Option<Step> {
    let width = rect.width() / Step::ALL.len() as f32;
    let mut clicked = None;
    let painter = ui.painter().clone();
    painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::PAPER);
    for (i, &step) in Step::ALL.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + Vec2::new(i as f32 * width, 0.0), Vec2::new(width, rect.height()));
        let enabled = step != Step::Throw || blocked.is_none();
        let selected = step == current;
        let id = Id::unique("step").with(step.test_id().as_str());
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let response = ui.interact(cell, id, sense);
        response.widget_info(|| WidgetInfo::selected(Role::Tab, enabled, selected, text::step_label(step)));
        let response = match (enabled, blocked) {
            (true, _) => response.on_hover_cursor(CursorIcon::PointingHand),
            (false, Some(reason)) => response.on_hover_text(reason),
            (false, None) => response,
        };
        let (fill, colour) = match (selected, enabled) {
            (true, _) => (theme::INK, theme::PAPER),
            (false, false) => (theme::PAPER, theme::PENCIL),
            (false, true) if response.is_pointer_button_down_on() => (theme::INK_HOVER, theme::PAPER),
            (false, true) if response.hovered() => (theme::GRID, theme::INK),
            (false, true) => (theme::PAPER, theme::INK),
        };
        painter.rect_filled(cell, CornerRadius::same(theme::CORNER), fill);
        let font = if selected {
            FontId::new(theme::TEXT_BODY, theme::bold())
        } else {
            FontId::proportional(theme::TEXT_BODY)
        };
        let label = format!("{}  {}", i + 1, text::step_label(step));
        painter.text(cell.center(), Align2::CENTER_CENTER, label, font, colour);
        if i > 0 {
            painter.vline(cell.left(), cell.y_range(), Stroke::new(theme::HAIRLINE, theme::INK));
        }
        paint_focus(ui, &response);
        registry::record(ui, step.test_id(), &response, enabled);
        if response.clicked() && enabled {
            clicked = Some(step);
        }
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(theme::CORNER),
        Stroke::new(theme::HAIRLINE, theme::INK),
        StrokeKind::Inside,
    );
    clicked
}

/// Painted icons. B612 has no glyphs for these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// Three lines.
    Menu,
    /// A small triangle pointing down: "opens a list".
    ChevronDown,
}

/// A button that opens a menu: an icon, and a label if given. The label of
/// an icon-only button is its tooltip and its accessible name.
pub fn menu_button(ui: &mut Ui, id: TestId, label: Option<&str>, icon: Icon, name: &str) -> Response {
    let metrics = metrics(ui);
    let galley = label
        .map(|label| ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(theme::TEXT_BODY), theme::INK));
    let text_width = galley.as_ref().map_or(0.0, |g| g.size().x + theme::SPACE_2);
    let width = (text_width + theme::ICON + 2.0 * metrics.button_padding).max(metrics.control_height);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, metrics.control_height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let response = if label.is_none() { response.on_hover_text(name) } else { response };
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    let fill = if response.hovered() || response.is_pointer_button_down_on() { theme::GRID } else { theme::PAPER };
    painter.rect_filled(rect, CornerRadius::same(theme::CORNER), fill);
    let mut x = rect.left() + metrics.button_padding;
    if let Some(galley) = galley {
        let top = rect.center().y - galley.size().y / 2.0;
        let advance = galley.size().x + theme::SPACE_2;
        painter.galley(Pos2::new(x, top), galley, theme::INK);
        x += advance;
    }
    let icon_rect = Rect::from_center_size(Pos2::new(x + theme::ICON / 2.0, rect.center().y), Vec2::splat(theme::ICON));
    paint_icon(painter, icon_rect, icon);
    paint_focus(ui, &response);
    registry::record(ui, id, &response, true);
    response
}

/// One entry of a menu. `checked` marks the current choice with a tick.
pub fn menu_item(ui: &mut Ui, id: TestId, label: &str, checked: bool) -> Response {
    let metrics = metrics(ui);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), metrics.control_height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::MenuItem, true, checked, label));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::GRID);
    }
    let left = rect.left() + theme::SPACE_2;
    if checked {
        painter.text(
            Pos2::new(left, rect.center().y),
            Align2::LEFT_CENTER,
            text::TICK,
            FontId::proportional(theme::TEXT_BODY),
            theme::INK,
        );
    }
    painter.text(
        Pos2::new(left + theme::SPACE_6, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(theme::TEXT_BODY),
        theme::INK,
    );
    paint_focus(ui, &response);
    registry::record(ui, id, &response, true);
    response
}

/// A grip that shows a sheet can be pulled. Returns its response, which
/// senses clicks and drags.
pub fn grip(ui: &mut Ui, id: TestId, rect: Rect, name: &str) -> Response {
    let response = ui.interact(rect, Id::unique(id.as_str()), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let response = response.on_hover_cursor(CursorIcon::ResizeVertical);
    let bar = Rect::from_center_size(rect.center(), theme::SHEET_GRIP);
    let colour = if response.hovered() || response.dragged() { theme::INK } else { theme::PENCIL };
    ui.painter().rect_filled(bar, CornerRadius::same(theme::CORNER), colour);
    paint_focus(ui, &response);
    registry::record(ui, id, &response, true);
    response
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
    pub fn format(self, value: f64) -> String {
        match self {
            Unit::Metres => format!("{value:.1} m"),
            Unit::Seconds => format!("{value:.1} s"),
            Unit::Degrees => format!("{value:.0}°"),
            Unit::MetresPerSecond => format!("{value:.1} m/s"),
            Unit::Grams => format!("{value:.1} g"),
            Unit::Millimetres => format!("{value:.0} mm"),
            Unit::GramsPerSquareMetre => format!("{value:.0} g/m²"),
        }
    }
}

/// The sizes for the current pointer, set by the shell each frame.
pub fn metrics(ui: &Ui) -> Metrics {
    ui.ctx().data(|data| data.get_temp::<Metrics>(metrics_storage())).unwrap_or_else(|| Metrics::new(false))
}

/// Stores the sizes the widgets of this frame use.
pub fn set_metrics(ctx: &egui::Context, metrics: Metrics) {
    ctx.data_mut(|data| data.insert_temp(metrics_storage(), metrics));
}

fn metrics_storage() -> Id {
    Id::unique("paperplane metrics")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Primary,
    Tool { selected: bool },
}

/// A painted button with the states of D18: hover, pressed, focus, disabled.
fn button(ui: &mut Ui, id: TestId, label: &str, look: Look, enabled: bool, min_size: Vec2) -> Response {
    let metrics = metrics(ui);
    // Laid out before the state is known: `paint_centred` fills in the colour.
    let galley =
        ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(theme::TEXT_BODY), Color32::PLACEHOLDER);
    let size = Vec2::new((galley.size().x + 2.0 * metrics.button_padding).max(min_size.x), min_size.y);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    if ui.is_rect_visible(rect) {
        let pressed = enabled && response.is_pointer_button_down_on();
        let hovered = enabled && response.hovered();
        let (fill, border, colour) = match look {
            _ if !enabled => (theme::PAPER, theme::GRID, theme::PENCIL),
            Look::Primary if pressed => (theme::PENCIL, theme::PENCIL, theme::PAPER),
            Look::Primary if hovered => (theme::INK_HOVER, theme::INK_HOVER, theme::PAPER),
            Look::Primary => (theme::INK, theme::INK, theme::PAPER),
            Look::Tool { selected: true } => (theme::INK, theme::INK, theme::PAPER),
            Look::Tool { selected: false } if pressed => (theme::INK_HOVER, theme::INK, theme::PAPER),
            Look::Tool { selected: false } if hovered => (theme::GRID, theme::INK, theme::INK),
            Look::Tool { selected: false } => (theme::PAPER, theme::INK, theme::INK),
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(theme::CORNER),
            fill,
            Stroke::new(theme::HAIRLINE, border),
            StrokeKind::Inside,
        );
        paint_centred(painter, rect, galley, colour);
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, enabled);
    response
}

fn paint_centred(painter: &Painter, rect: Rect, galley: Arc<Galley>, colour: Color32) {
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, colour);
}

/// Keyboard focus: a `MARKER` ring with an ink outline, so it shows on
/// paper and on ink alike.
fn paint_focus(ui: &Ui, response: &Response) {
    if response.has_focus() {
        let ring = response.rect.expand(theme::FOCUS_RING / 2.0);
        let painter = ui.painter();
        painter.rect_stroke(
            ring,
            CornerRadius::same(theme::CORNER),
            Stroke::new(theme::FOCUS_RING, theme::MARKER),
            StrokeKind::Middle,
        );
        painter.rect_stroke(
            ring.expand(theme::FOCUS_RING / 2.0),
            CornerRadius::same(theme::CORNER),
            Stroke::new(theme::HAIRLINE, theme::INK),
            StrokeKind::Outside,
        );
    }
}

fn paint_icon(painter: &Painter, rect: Rect, icon: Icon) {
    let stroke = Stroke::new(theme::ICON_STROKE, theme::INK);
    match icon {
        Icon::Menu => {
            let step = rect.height() / 3.0;
            for i in 0..3 {
                let y = painter.round_to_pixel_center(rect.top() + step * (i as f32 + 0.5));
                painter.hline(rect.x_range(), y, stroke);
            }
        }
        Icon::ChevronDown => {
            let half = rect.width() / 4.0;
            let centre = rect.center();
            let points = vec![
                Pos2::new(centre.x - half, centre.y - half / 2.0),
                Pos2::new(centre.x, centre.y + half / 2.0),
                Pos2::new(centre.x + half, centre.y - half / 2.0),
            ];
            painter.add(Shape::line(points, stroke));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_carry_units_with_the_decimals_of_d18() {
        assert_eq!(Unit::Metres.format(23.44), "23.4 m");
        assert_eq!(Unit::Seconds.format(3.06), "3.1 s");
        assert_eq!(Unit::Degrees.format(12.3), "12°");
        assert_eq!(Unit::GramsPerSquareMetre.format(80.0), "80 g/m²");
    }
}
