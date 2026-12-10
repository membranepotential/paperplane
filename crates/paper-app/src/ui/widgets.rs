//! The shared parts of every screen (D18). Screens build from these and do
//! not style egui widgets themselves. Every control records a test name in
//! the registry.
//!
//! | Kind | Widgets |
//! |---|---|
//! | Surfaces | [`panel`], [`panel_body`], [`bar`], [`row`], [`tool_row`], [`overlay`], [`overlay_of_width`] |
//! | Text | [`panel_title`], [`paragraph`], [`note`], [`verdict`], [`hint_line`], [`number_readout`], [`live_readout`], [`result_card`] |
//! | Buttons | [`primary_button`], [`secondary_button`], [`tool_button`], [`icon_button`], [`menu_button`], [`toggle`] |
//! | Values | [`labelled_slider`], [`inline_slider`], [`number_slider`], [`gauge`], [`scale_gauge`], [`time_slider`]; a [`Scale`] gives the last two a band and named marks |
//! | Lists | [`list_row`], [`menu_item`], [`choice_list`], [`choice_list_with`], [`segmented`], [`tabs`], [`tabs_with`], [`step_control`], [`plane_card`], [`plane_card_with`] |
//! | Pictures | [`picture`], and the picture of a [`plane_card`] |
//! | Menus | [`dropdown`] with [`menu_item`] |
//! | Dialogs | [`confirm_dialog`], [`info_dialog`], [`notice`], [`busy_note`] |
//! | Drawings | [`graph_paper`] with [`Canvas`], [`axis_labels`], [`paint_mark`], [`paint_ghost`], [`magnifier`] with [`Lens`], and the pens of `ui::pen` |

use std::ops::RangeInclusive;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Galley, Id, LayerId, Order, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, UiBuilder, Vec2, WidgetInfo,
};

use crate::pictures::PictureState;
use crate::screen::{GhostTone, MarkKind};
use crate::state::Step;
use crate::ui::number::{shown_number, typed_number};
use crate::ui::pen::Pen;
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
    registry::record_surface(ui.ctx(), rect);
    ui.interact(rect, Id::unique(name).with("background"), paper_sense());
    panel_body(ui, name, rect.shrink(theme::SPACE_3), contents)
}

/// Content inside a surface someone else drew, such as the body of the
/// sheet on a phone: scrolls like a panel's, without background or shadow.
/// The content fills `rect`. The scroll bar stands right of it, in a margin
/// of [`theme::SCROLL_BAR_GUTTER`] that the caller leaves free, as the
/// padding of every panel and of the sheet does: on the content it would
/// cover the last digits of a value that ends at the right edge.
pub fn panel_body<R>(ui: &mut Ui, name: &'static str, rect: Rect, contents: impl FnOnce(&mut Ui) -> R) -> R {
    // In a window smaller than the layout's margins the place is empty.
    let rect = rect.with_max_x(rect.right().max(rect.left())).with_max_y(rect.bottom().max(rect.top()));
    let with_bar = rect.with_max_x(rect.right() + theme::SCROLL_BAR_GUTTER);
    let mut child = ui.new_child(UiBuilder::new().id_salt(name).max_rect(with_bar));
    child.set_clip_rect(with_bar.intersect(ui.clip_rect()));
    child.spacing_mut().scroll.bar_width = theme::SCROLL_BAR_GUTTER;
    egui::ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.set_width(rect.width());
            ui.set_clip_rect(ui.clip_rect().intersect(Rect::everything_left_of(rect.right())));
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

/// A strip of paper along an edge of the window, such as the top bar. Like a
/// panel, but its content is laid out by the caller, without scrolling.
pub fn bar(ui: &mut Ui, name: &'static str, rect: Rect) {
    let painter = ui.painter();
    painter.add(theme::PANEL_SHADOW.as_shape(rect, CornerRadius::ZERO));
    painter.rect_filled(rect, CornerRadius::ZERO, theme::PAPER);
    registry::record_surface(ui.ctx(), rect);
    ui.interact(rect, Id::unique(name).with("background"), paper_sense());
}

/// What bare paper senses: clicks and drags, so that neither reaches the 3D
/// view behind it, but not the keyboard focus. The tab key stops only on
/// controls, which show the focus ring.
fn paper_sense() -> Sense {
    Sense::CLICK | Sense::DRAG
}

/// A child `Ui` that fills `rect`, laid out left to right and centred
/// vertically: the content of a bar, or of a screen's place in the top bar.
pub fn row<R>(ui: &mut Ui, name: &'static str, rect: Rect, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(
        UiBuilder::new().id_salt(name).max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.x = theme::SPACE_1;
    contents(&mut child)
}

/// A card of paper that floats over the 3D view, such as the result of a
/// flight: placed at `anchor` of `within`, as high as its content and
/// [`theme::CARD_WIDTH`] wide. It takes the pointer from the view behind it.
pub fn overlay<R>(
    ui: &mut Ui,
    name: &'static str,
    within: Rect,
    anchor: Align2,
    contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    overlay_of_width(ui, name, within, anchor, theme::CARD_WIDTH, contents)
}

/// [`overlay`] with a content `width` points wide, such as a narrow column
/// of gauges beside the view. Narrower where `within` has less room.
///
/// A card is never cut: it tells the shell how high it is, and the shell
/// makes the view that high in the next frame ([`take_card_height`]). A
/// card that first shows spends its first frame unseen while egui measures
/// it, so the view has its height by the frame the card shows in.
pub fn overlay_of_width<R>(
    ui: &mut Ui,
    name: &'static str,
    within: Rect,
    anchor: Align2,
    width: f32,
    contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let room = within.shrink(theme::SPACE_4);
    let width = width.min(room.width() - 2.0 * theme::SPACE_3).max(0.0);
    let shown = floating(name, Order::Middle)
        .pivot(anchor)
        .fixed_pos(anchor.pos_in_rect(&room))
        .constrain_to(within)
        .show(ui.ctx(), |ui| {
            paper_frame().show(ui, |ui| {
                ui.set_width(width);
                contents(ui)
            })
        });
    registry::record_surface(ui.ctx(), shown.response.rect);
    let height = shown.response.rect.height() + 2.0 * theme::SPACE_4;
    ui.ctx().data_mut(|data| {
        let tallest = data.get_temp_mut_or(card_height_storage(), 0.0_f32);
        *tallest = tallest.max(height);
    });
    shown.inner.inner
}

/// How high the view must be for the floating cards ([`overlay`],
/// [`overlay_of_width`]) drawn since the last call, with their margins: the
/// tallest of them; 0 if none was drawn. The shell takes it once per frame,
/// before the layout, and leaves the view that high.
pub fn take_card_height(ctx: &egui::Context) -> f32 {
    ctx.data_mut(|data| data.remove_temp::<f32>(card_height_storage())).unwrap_or(0.0)
}

fn card_height_storage() -> Id {
    Id::unique("paperplane card height")
}

/// A card in the middle of `within` that says what the program is busy
/// with, such as "One moment". It shows in the very frame it is asked for,
/// which an [`overlay`] does not the first time: egui measures a floating
/// area for one frame before it shows it, and the frame after a busy note
/// is the slow one. It takes no input.
pub fn busy_note(ui: &Ui, name: &'static str, within: Rect, text: &str) {
    let room = within.shrink(theme::SPACE_4);
    let width = theme::CARD_WIDTH.min(room.width() - 2.0 * theme::SPACE_3).max(0.0);
    let font = FontId::proportional(theme::TEXT_BODY);
    let galley = ui.ctx().fonts_mut(|fonts| fonts.layout(text.to_owned(), font, theme::INK, width));
    let content = egui::emath::GuiRounding::round_ui(Rect::from_center_size(room.center(), galley.size()));
    let painter = ui.ctx().layer_painter(LayerId::new(Order::Foreground, Id::unique(name)));
    let frame = paper_frame();
    painter.add(frame.paint(content));
    painter.galley(content.min, galley, theme::INK);
    registry::record_surface(ui.ctx(), frame.widget_rect(content));
}

/// An area that floats over the screen. It senses the pointer, so a drag on
/// it does not turn the view behind it, and it is there at once: D18 has
/// no fades.
fn floating(name: &'static str, order: Order) -> egui::Area {
    egui::Area::new(Id::unique(name)).order(order).sense(paper_sense()).fade_in(false)
}

/// The frame of everything that floats: paper with a soft shadow.
fn paper_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::PAPER)
        .shadow(theme::PANEL_SHADOW)
        .corner_radius(CornerRadius::same(theme::CORNER))
        .inner_margin(theme::SPACE_3)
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

/// A paragraph of body text.
pub fn paragraph(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(theme::INK)).wrap());
}

/// A line of secondary text.
pub fn note(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(theme::PENCIL)).wrap());
}

/// A one-sentence judgement in bold, such as "Nose-heavy: will dive" under
/// the balance drawing. A problem is written in `mountain` red.
pub fn verdict(ui: &mut Ui, text: &str, tone: Tone) {
    let text = egui::RichText::new(text).family(theme::bold()).color(tone.colour());
    ui.add(egui::Label::new(text).wrap());
}

/// The filled button of a screen's main action, such as "Throw".
pub fn primary_button(ui: &mut Ui, id: TestId, label: &str, enabled: bool) -> Response {
    let metrics = metrics(ui);
    let width = ui.available_width();
    button(ui, id, label, Look::Primary, enabled, Vec2::new(width, metrics.control_height))
}

/// An outlined button as wide as its panel, for the actions beside the main
/// one, such as "Replay".
pub fn secondary_button(ui: &mut Ui, id: TestId, label: &str, enabled: bool) -> Response {
    let metrics = metrics(ui);
    let width = ui.available_width();
    button(ui, id, label, Look::Tool { selected: false }, enabled, Vec2::new(width, metrics.control_height))
}

/// A button of the tool row. `selected` marks the active tool.
pub fn tool_button(ui: &mut Ui, id: TestId, label: &str, selected: bool, enabled: bool) -> Response {
    let height = metrics(ui).control_height;
    button(ui, id, label, Look::Tool { selected }, enabled, Vec2::new(0.0, height))
}

/// A square button that shows only an icon, such as undo in the top bar.
/// `name` is its tooltip and its accessible name.
pub fn icon_button(ui: &mut Ui, id: TestId, icon: Icon, name: &str, enabled: bool) -> Response {
    let side = metrics(ui).control_height;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    let response = response.on_hover_text(name);
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        // At rest the button is only its icon: a fill in the colour behind
        // it left faint arcs at its rounded corners.
        if enabled && (response.hovered() || response.is_pointer_button_down_on()) {
            painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::GRID);
        }
        let colour = if enabled { theme::INK } else { theme::PENCIL };
        paint_icon(painter, Rect::from_center_size(rect.center(), Vec2::splat(theme::ICON)), icon, colour);
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, enabled);
    response
}

/// A switch with its label, such as "Force arrows". A click flips `on`.
pub fn toggle(ui: &mut Ui, id: TestId, label: &str, on: &mut bool) -> Response {
    let height = metrics(ui).control_height;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(theme::TEXT_BODY), theme::INK);
    let size = Vec2::new(galley.size().x + theme::SPACE_2 + theme::SWITCH.x, height);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let state = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, true, state, label));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let top = rect.center().y - galley.size().y / 2.0;
        painter.galley(Pos2::new(rect.left(), top), galley, theme::INK);
        let rail =
            Rect::from_center_size(Pos2::new(rect.right() - theme::SWITCH.x / 2.0, rect.center().y), theme::SWITCH);
        let radius = rail.height() / 2.0;
        // The knob slides; where it stands says the state without colour.
        let travel = ui.ctx().animate_bool(response.id, state);
        let fill = if state { theme::VALLEY } else { theme::GRID };
        painter.rect(rail, radius, fill, Stroke::new(theme::HAIRLINE, theme::INK), StrokeKind::Inside);
        let knob = Pos2::new(egui::lerp((rail.left() + radius)..=(rail.right() - radius), travel), rail.center().y);
        painter.circle(knob, radius - 2.0 * theme::HAIRLINE, theme::PAPER, Stroke::new(theme::HAIRLINE, theme::INK));
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, true);
    response
}

/// One row of a list, such as a fold step, with its number on the left.
pub fn list_row(ui: &mut Ui, id: TestId, number: usize, label: &str, selected: bool) -> Response {
    let metrics = metrics(ui);
    let width = ui.available_width();
    let number = format!("{number}");
    let number_galley = ui.painter().layout_no_wrap(number, FontId::proportional(theme::TEXT_BODY), theme::PENCIL);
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
        FontId::proportional(theme::TEXT_BODY),
        theme::INK,
    );
    paint_focus(ui, &response);
    registry::record(ui, id, &response, true);
    ui.add_space(theme::SPACE_3);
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
/// under its tick where there is room, and a row lower where it would run
/// into the name before it.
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
        let mut row_ends: Vec<f32> = Vec::new();
        let names = marks
            .into_iter()
            .map(|(tick, name)| {
                let name_width = name.size().x;
                let left = (tick - name_width / 2.0).clamp(0.0, (width - name_width).max(0.0));
                let row = row_ends.iter().position(|end| end + theme::SPACE_1 <= left).unwrap_or(row_ends.len());
                row_ends.resize(row_ends.len().max(row + 1), 0.0);
                row_ends[row] = left + name_width;
                (tick, name, left, row)
            })
            .collect();
        MarkNames { names, row_height, rows: row_ends.len() }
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

/// A label on the left and a value with its unit on the right, for a value
/// that stands still, such as the mass of the sheet.
pub fn number_readout(ui: &mut Ui, label: &str, value: &str) {
    readout(ui, label, value, FontId::proportional(theme::TEXT_BODY));
}

/// [`number_readout`] for a number that changes while the player watches,
/// such as the distance during a flight: set in B612 Mono, so the digits do
/// not shift sideways (D18 "Type").
pub fn live_readout(ui: &mut Ui, label: &str, value: &str) {
    readout(ui, label, value, theme::live_number());
}

/// A label and a value in one row, the value at the right. Where both do
/// not fit side by side, the label wraps in the room the value leaves; where
/// a word of the label does not fit there either, the value goes on a line
/// of its own below the label. The value never covers the label.
fn readout(ui: &mut Ui, label: &str, value: &str, font: FontId) {
    let label_text = egui::RichText::new(label).color(theme::PENCIL);
    let value_text = egui::RichText::new(value).font(font.clone()).color(theme::INK);
    let row = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let label_font = TextStyle::Body.resolve(ui.style());
    let width_of = |text: &str, font: &FontId| {
        ui.ctx().fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), theme::INK).size().x)
    };
    let room = row - width_of(value, &font) - gap;
    let longest_word = label.split_whitespace().map(|word| width_of(word, &label_font)).fold(0.0, f32::max);
    if width_of(label, &label_font) <= room {
        ui.horizontal(|ui| {
            ui.label(label_text);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(value_text));
        });
    } else if longest_word <= room {
        ui.horizontal_top(|ui| {
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(egui::Label::new(label_text).wrap());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| ui.label(value_text));
        });
    } else {
        ui.add(egui::Label::new(label_text).wrap());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(value_text));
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
/// flight, and "2.4 s of 5.1 s". It fills `rect`, usually the tool row. In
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

/// The result of a flight (D18 "Landed"): each value in large type over its
/// label, one sentence that names what happened, and a tip if there is one.
/// Without values the card starts with the sentence. Put it into an
/// [`overlay`] or a panel and add the buttons below it.
pub fn result_card(ui: &mut Ui, values: &[(&str, &str)], sentence: &str, tip: Option<&str>) {
    if !values.is_empty() {
        values_row(ui, values);
    }
    paragraph(ui, sentence);
    if let Some(tip) = tip {
        note(ui, tip);
    }
}

/// The values of a result card side by side, each over its label.
fn values_row(ui: &mut Ui, values: &[(&str, &str)]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_6;
        for (label, value) in values {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(egui::RichText::new(*value).text_style(theme::result_style()).color(theme::INK));
                ui.label(egui::RichText::new(*label).text_style(TextStyle::Small).color(theme::PENCIL));
            });
        }
    });
}

/// Whether a text is ordinary guidance or explains a problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Guide,
    Problem,
}

impl Tone {
    fn colour(self) -> Color32 {
        match self {
            Tone::Guide => theme::INK,
            Tone::Problem => theme::MOUNTAIN,
        }
    }
}

/// The hint text above the tool row. It wraps into as many lines as `rect`
/// is high: one in the wide layout, two in the narrow one, where a line is
/// short. What still does not fit is cut with an ellipsis, because a
/// further line would run into the tools.
pub fn hint_line(ui: &mut Ui, rect: Rect, text: &str, tone: Tone) {
    let colour = tone.colour();
    let (font, rows) = hint_rows(ui, rect);
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, colour, rect.width());
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    let galley = ui.painter().layout_job(job);
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter().with_clip_rect(rect).galley(Pos2::new(rect.left(), top), galley, colour);
}

/// Whether [`hint_line`] shows `text` whole in `rect`, with nothing cut.
pub fn hint_fits(ui: &Ui, rect: Rect, text: &str) -> bool {
    let (font, rows) = hint_rows(ui, rect);
    ui.painter().layout(text.to_owned(), font, theme::INK, rect.width()).rows.len() <= rows
}

/// The font of the hint line, and how many of its lines `rect` holds.
fn hint_rows(ui: &Ui, rect: Rect) -> (FontId, usize) {
    let font = FontId::proportional(theme::TEXT_BODY);
    let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
    (font, ((rect.height() / row_height).floor() as usize).max(1))
}

/// A drawing surface of graph paper (D18): the crease pattern, the balance
/// drawing and the flight record are drawn on it, with the pens of
/// `ui::pen` and [`paint_mark`].
pub struct Canvas {
    pub rect: Rect,
    /// Clipped to `rect`.
    pub painter: Painter,
    /// Clicks and hover on the drawing, for example to select the step of
    /// the crease under the pointer.
    pub response: Response,
}

impl std::fmt::Debug for Canvas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Canvas").field("rect", &self.rect).finish_non_exhaustive()
    }
}

impl Canvas {
    /// A small label on the drawing, such as the name of a mark. `anchor`
    /// says which corner of the text sits at `at`.
    pub fn label(&self, at: Pos2, anchor: Align2, text: &str) {
        self.painter.text(at, anchor, text, FontId::proportional(theme::TEXT_SMALL), theme::PENCIL);
    }
}

pub fn graph_paper(ui: &mut Ui, height: f32) -> Canvas {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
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
    Canvas { rect, painter, response }
}

/// Names of the axes of a drawing: across along the bottom, up at the top left.
pub fn axis_labels(canvas: &Canvas, across: &str, up: &str) {
    let inset = Vec2::splat(theme::SPACE_1);
    canvas.label(canvas.rect.right_bottom() - inset, Align2::RIGHT_BOTTOM, across);
    canvas.label(canvas.rect.left_top() + inset, Align2::LEFT_TOP, up);
}

/// A dot on a point of a drawing or of the sheet in the 3D view: a small ink
/// dot on a landmark, a `marker` dot ringed in ink on the snap target (D18).
pub fn paint_mark(painter: &Painter, at: Pos2, kind: MarkKind) {
    match kind {
        MarkKind::Landmark => {
            painter.circle(at, theme::LANDMARK_RADIUS, theme::PAPER, Stroke::new(theme::ICON_STROKE, theme::INK));
        }
        MarkKind::SnapTarget => {
            painter.circle(at, theme::SNAP_MARK_RADIUS, theme::MARKER, Stroke::new(theme::ICON_STROKE, theme::INK));
            painter.circle_filled(at, theme::LANDMARK_RADIUS / 2.0, theme::INK);
        }
    }
}

/// One piece of a flap's ghost: a see-through sheet with an outline.
/// `outline` must be convex.
pub fn paint_ghost(painter: &Painter, outline: Vec<Pos2>, tone: GhostTone) {
    let (fill, pen) = match tone {
        GhostTone::Allowed => (theme::PAPER, Pen::INK),
        GhostTone::Refused => (theme::MOUNTAIN, Pen::PROBLEM),
    };
    painter.add(Shape::convex_polygon(outline, fill.gamma_multiply(theme::GHOST_OPACITY), pen.stroke()));
}

/// The round magnified view above a finger (D18): while a finger drags a
/// landmark, the finger hides the point, so the screen draws the sheet
/// around the point again, enlarged, in this lens.
///
/// `focus` is the point under the finger and `within` the rectangle the
/// lens must stay in, usually `frame.view.rect`. The lens is empty paper
/// with a cross on the focus; the screen draws into it with the methods of
/// [`Lens`], giving positions as they are in the view.
pub fn magnifier(ui: &Ui, name: &'static str, focus: Pos2, within: Rect) -> Lens {
    let radius = theme::MAGNIFIER_RADIUS;
    let centre = lens_centre(focus, within);
    let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique(name)));
    let bounds = Rect::from_center_size(centre, Vec2::splat(2.0 * radius));
    painter.add(theme::PANEL_SHADOW.as_shape(bounds, CornerRadius::same(radius as u8)));
    painter.circle_filled(centre, radius, theme::PAPER);
    let lens = Lens { painter, centre, focus };
    let arm = Vec2::splat(theme::LANDMARK_RADIUS * 2.0);
    for arm in [Vec2::new(arm.x, 0.0), Vec2::new(0.0, arm.y)] {
        lens.painter.line_segment([centre - arm, centre + arm], Pen::PENCIL.stroke());
    }
    lens.painter.circle_stroke(centre, radius, Stroke::new(theme::ICON_STROKE, theme::INK));
    lens
}

/// Where the lens stands: above the finger, or beside it where the view
/// leaves no room above.
fn lens_centre(focus: Pos2, within: Rect) -> Pos2 {
    let (radius, lift) = (theme::MAGNIFIER_RADIUS, theme::MAGNIFIER_LIFT);
    let room = within.shrink(radius);
    let above = focus - Vec2::new(0.0, lift);
    if above.y >= room.top() {
        return Pos2::new(above.x.clamp(room.left(), room.right().max(room.left())), above.y);
    }
    let side = if focus.x - lift >= room.left() { -lift } else { lift };
    Pos2::new(focus.x + side, focus.y.max(room.top()))
}

/// The inside of a [`magnifier`]. Positions are given as they are in the
/// view; the lens enlarges them around its focus and cuts everything at its
/// rim.
pub struct Lens {
    painter: Painter,
    centre: Pos2,
    focus: Pos2,
}

impl std::fmt::Debug for Lens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lens").field("centre", &self.centre).field("focus", &self.focus).finish_non_exhaustive()
    }
}

impl Lens {
    /// The middle of the lens on screen.
    pub fn centre(&self) -> Pos2 {
        self.centre
    }

    fn enlarge(&self, at: Pos2) -> Pos2 {
        self.centre + (at - self.focus) * theme::MAGNIFIER_ZOOM
    }

    /// A line of the sheet: an edge, a crease, the fold line being made.
    pub fn line(&self, from: Pos2, to: Pos2, pen: Pen) {
        let rim = theme::MAGNIFIER_RADIUS - theme::ICON_STROKE;
        if let Some((from, to)) = clip_to_circle(self.enlarge(from), self.enlarge(to), self.centre, rim) {
            pen.paint(&self.painter, &[from, to]);
        }
    }

    /// A landmark or the snap target.
    pub fn mark(&self, at: Pos2, kind: MarkKind) {
        let at = self.enlarge(at);
        if at.distance(self.centre) <= theme::MAGNIFIER_RADIUS - theme::SNAP_MARK_RADIUS {
            paint_mark(&self.painter, at, kind);
        }
    }

    /// A piece of a flap's ghost. `outline` must be convex.
    pub fn ghost(&self, outline: &[Pos2], tone: GhostTone) {
        let rim = theme::MAGNIFIER_RADIUS - theme::ICON_STROKE;
        let enlarged: Vec<Pos2> = outline.iter().map(|&at| self.enlarge(at)).collect();
        let cut = clip_polygon_to_circle(enlarged, self.centre, rim);
        if cut.len() >= 3 {
            paint_ghost(&self.painter, cut, tone);
        }
    }
}

/// The part of the segment from `from` to `to` inside the circle.
fn clip_to_circle(from: Pos2, to: Pos2, centre: Pos2, radius: f32) -> Option<(Pos2, Pos2)> {
    let (along, offset) = (to - from, from - centre);
    let a = along.length_sq();
    if a <= f32::EPSILON {
        return (offset.length() <= radius).then_some((from, to));
    }
    let b = 2.0 * offset.dot(along);
    let c = offset.length_sq() - radius * radius;
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        // The whole line passes beside the circle.
        return None;
    }
    let root = discriminant.sqrt();
    let (enter, leave) = (((-b - root) / (2.0 * a)).max(0.0), ((-b + root) / (2.0 * a)).min(1.0));
    (enter < leave).then(|| (from + along * enter, from + along * leave))
}

/// How many corners stand in for the rim when a polygon is cut at it.
const RIM_CORNERS: usize = 32;

/// The part of a polygon inside the circle, the rim taken as a polygon of
/// [`RIM_CORNERS`] corners (Sutherland–Hodgman clipping).
fn clip_polygon_to_circle(polygon: Vec<Pos2>, centre: Pos2, radius: f32) -> Vec<Pos2> {
    let corner = |i: usize| {
        let angle = std::f32::consts::TAU * i as f32 / RIM_CORNERS as f32;
        centre + radius * Vec2::angled(angle)
    };
    (0..RIM_CORNERS).fold(polygon, |polygon, i| {
        let (a, b) = (corner(i), corner(i + 1));
        // Positive on the inner side of the rim's edge from a to b.
        let side = |p: Pos2| (b - a).x * (p - a).y - (b - a).y * (p - a).x;
        let mut kept = Vec::with_capacity(polygon.len() + 1);
        for (index, &current) in polygon.iter().enumerate() {
            let previous = polygon[(index + polygon.len() - 1) % polygon.len()];
            let (inside, was_inside) = (side(current) >= 0.0, side(previous) >= 0.0);
            if inside != was_inside {
                let t = side(previous) / (side(previous) - side(current));
                kept.push(previous + (current - previous) * t);
            }
            if inside {
                kept.push(current);
            }
        }
        kept
    })
}

/// A tab of the sheet that holds the panels on a phone: something with a
/// label and a test name.
pub trait Tab: Copy + Eq + 'static {
    const ALL: &'static [Self];
    fn label(self) -> &'static str;
    fn test_id(self) -> TestId;
}

/// A row of tabs filling `rect`. Returns the tab that was clicked.
pub fn tabs<T: Tab>(ui: &mut Ui, rect: Rect, current: T) -> Option<T> {
    tabs_with(ui, rect, current, T::label)
}

/// [`tabs`] with labels the caller chooses, for a tab whose content has
/// another name in another view: the first tab of the fold screen holds
/// the steps in the Fold step and the sliders in the Shape step.
pub fn tabs_with<T: Tab>(ui: &mut Ui, rect: Rect, current: T, label: impl Fn(T) -> &'static str) -> Option<T> {
    let width = rect.width() / T::ALL.len() as f32;
    let mut clicked = None;
    for (i, &tab) in T::ALL.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + Vec2::new(i as f32 * width, 0.0), Vec2::new(width, rect.height()));
        let id = Id::unique("tab").with(tab.test_id().as_str());
        let response = ui.interact(cell, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let selected = tab == current;
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, selected, label(tab)));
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
        painter.text(cell.center(), Align2::CENTER_CENTER, label(tab), font, colour);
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

/// The three steps as one control (D18): Fold, Shape, Throw. `current` is
/// the open step, if one is open. `blocked` says why Throw cannot be
/// entered, if it cannot. Returns the step clicked.
pub fn step_control(ui: &mut Ui, rect: Rect, current: Option<Step>, blocked: Option<&str>) -> Option<Step> {
    let width = rect.width() / Step::ALL.len() as f32;
    let mut clicked = None;
    let painter = ui.painter().clone();
    painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::PAPER);
    // "1  Fold" where every cell has room for it in bold, "Fold" where the
    // screen's buttons leave the steps less of a phone's top bar.
    let label = |i: usize, step: Step, numbered: bool| match numbered {
        true => format!("{}  {}", i + 1, text::step_label(step)),
        false => text::step_label(step).to_owned(),
    };
    let numbered = Step::ALL.iter().enumerate().all(|(i, &step)| {
        let bold = FontId::new(theme::TEXT_BODY, theme::bold());
        painter.layout_no_wrap(label(i, step, true), bold, theme::INK).size().x + theme::SPACE_2 <= width
    });
    for (i, &step) in Step::ALL.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + Vec2::new(i as f32 * width, 0.0), Vec2::new(width, rect.height()));
        let enabled = step != Step::Throw || blocked.is_none();
        let selected = Some(step) == current;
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
        let galley = painter.layout_no_wrap(label(i, step, numbered), font, colour);
        paint_centred(&painter, cell, galley, colour);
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

/// A choice among a few options that exclude each other, as one control of
/// joined cells: the chosen one is filled with ink, as in the three-step
/// control. For up to about four short labels, such as valley, mountain
/// and crease; a longer list is a [`dropdown`]. The control is as wide as
/// its labels need and one control high. A click sets `current`; the
/// response says `changed()` then. Test names: `<id>-0`, `<id>-1` and so on.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, id: TestId, options: &[(T, &str)], current: &mut T) -> Response {
    let metrics = metrics(ui);
    let font = |selected: bool| match selected {
        true => FontId::new(theme::TEXT_BODY, theme::bold()),
        false => FontId::proportional(theme::TEXT_BODY),
    };
    // Every cell is as wide as its label in bold, so no cell moves when
    // the choice does.
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, label)| {
            let bold = ui.painter().layout_no_wrap((*label).to_owned(), font(true), theme::INK);
            bold.size().x + 2.0 * metrics.button_padding
        })
        .collect();
    let size = Vec2::new(widths.iter().sum(), metrics.control_height);
    let (rect, mut whole) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::PAPER);
    let mut left = rect.left();
    for (index, (&(option, label), width)) in options.iter().zip(&widths).enumerate() {
        let cell = Rect::from_min_size(Pos2::new(left, rect.top()), Vec2::new(*width, rect.height()));
        left = cell.right();
        let cell_id = id.part(&index.to_string());
        let selected = option == *current;
        let response = ui
            .interact(cell, Id::unique("segment").with(cell_id.as_str()), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, label));
        let (fill, colour) = match selected {
            true => (theme::INK, theme::PAPER),
            false if response.is_pointer_button_down_on() => (theme::INK_HOVER, theme::PAPER),
            false if response.hovered() => (theme::GRID, theme::INK),
            false => (theme::PAPER, theme::INK),
        };
        painter.rect_filled(cell, CornerRadius::same(theme::CORNER), fill);
        let galley = painter.layout_no_wrap(label.to_owned(), font(selected), colour);
        paint_centred(&painter, cell, galley, colour);
        if index > 0 {
            painter.vline(cell.left(), cell.y_range(), Stroke::new(theme::HAIRLINE, theme::INK));
        }
        paint_focus(ui, &response);
        registry::record(ui, cell_id, &response, true);
        if response.clicked() && !selected {
            *current = option;
            whole.mark_changed();
        }
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(theme::CORNER),
        Stroke::new(theme::HAIRLINE, theme::INK),
        StrokeKind::Inside,
    );
    whole
}

/// Painted icons. B612 has no glyphs for these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// Three lines.
    Menu,
    /// A small triangle pointing down: "opens a list".
    ChevronDown,
    /// An arrow that turns back to the left.
    Undo,
    /// An arrow that turns forward to the right.
    Redo,
    Play,
    Pause,
    /// Two strokes that cross: "close this".
    Close,
}

/// A button that opens something: a label if given, and an icon. The name
/// of an icon-only button is its tooltip and its accessible name.
pub fn menu_button(ui: &mut Ui, id: TestId, label: Option<&str>, icon: Icon, name: &str) -> Response {
    let metrics = metrics(ui);
    let room = ui.available_width() - theme::ICON - theme::SPACE_2 - 2.0 * metrics.button_padding;
    let galley = label.map(|label| {
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_owned(),
            FontId::proportional(theme::TEXT_BODY),
            theme::INK,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
        ui.painter().layout_job(job)
    });
    // Without a label it is square, as an icon button is: the narrow top
    // bar gives it a place exactly that wide.
    let width = galley.as_ref().map_or(metrics.control_height, |galley| {
        (galley.size().x + theme::SPACE_2 + theme::ICON + 2.0 * metrics.button_padding).max(metrics.control_height)
    });
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, metrics.control_height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let response = response.on_hover_text(name);
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    // At rest only the label and the icon, as for an icon button.
    if response.hovered() || response.is_pointer_button_down_on() {
        painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::GRID);
    }
    let mut x = rect.left() + metrics.button_padding;
    if let Some(galley) = galley {
        let top = rect.center().y - galley.size().y / 2.0;
        let advance = galley.size().x + theme::SPACE_2;
        painter.galley(Pos2::new(x, top), galley, theme::INK);
        x += advance;
    } else {
        x = rect.center().x - theme::ICON / 2.0;
    }
    let icon_rect = Rect::from_center_size(Pos2::new(x + theme::ICON / 2.0, rect.center().y), Vec2::splat(theme::ICON));
    paint_icon(painter, icon_rect, icon, theme::INK);
    paint_focus(ui, &response);
    registry::record(ui, id, &response, true);
    response
}

/// One entry of a menu. `checked` marks the current choice with a tick. An
/// entry that is not `enabled` shows in pencil and takes no click, as
/// "Save" for a plane without unsaved changes.
pub fn menu_item(ui: &mut Ui, id: TestId, label: &str, checked: bool, enabled: bool) -> Response {
    let metrics = metrics(ui);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), metrics.control_height), sense);
    response.widget_info(|| WidgetInfo::selected(Role::MenuItem, enabled, checked, label));
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    let painter = ui.painter();
    if enabled && response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::GRID);
    }
    let colour = if enabled { theme::INK } else { theme::PENCIL };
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
        colour,
    );
    paint_focus(ui, &response);
    registry::record(ui, id, &response, enabled);
    response
}

/// What the pointer does on a [`choice_list`] in this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Choice {
    /// The entry under the pointer: the preview follows it.
    pub hovered: Option<usize>,
    /// The entry that was clicked.
    pub chosen: Option<usize>,
}

/// A small list that floats at `at`, such as the flaps a fold can move when
/// more than one choice is legal (D18 "Which flaps move"). Test names:
/// `<name>-0`, `<name>-1` and so on.
pub fn choice_list(ui: &mut Ui, name: &'static str, at: Pos2, title: &str, labels: &[&str]) -> Choice {
    choice_list_with(ui, name, at, title, labels, None)
}

/// [`choice_list`] that ticks the entry at `selected`: the choice in force,
/// which the preview shows while the pointer is on no entry.
pub fn choice_list_with(
    ui: &mut Ui,
    name: &'static str,
    at: Pos2,
    title: &str,
    labels: &[&str],
    selected: Option<usize>,
) -> Choice {
    let shown = floating(name, Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
        paper_frame().inner_margin(theme::SPACE_1).show(ui, |ui| {
            ui.set_width(theme::MENU_WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(egui::RichText::new(title).text_style(TextStyle::Small).color(theme::PENCIL));
            let mut choice = Choice::default();
            for (index, label) in labels.iter().enumerate() {
                let response = menu_item(ui, TestId::indexed(name, index), label, selected == Some(index), true);
                if response.hovered() {
                    choice.hovered = Some(index);
                }
                if response.clicked() {
                    choice.chosen = Some(index);
                }
            }
            choice
        })
    });
    registry::record_surface(ui.ctx(), shown.response.rect);
    shown.inner.inner
}

/// A menu that drops down from `under`, the button that opened it, with its
/// right edges flush with the button's. Call it every frame while it is
/// open; `contents` draws the entries with [`menu_item`].
///
/// While the menu is open nothing behind it takes the pointer or the
/// keyboard focus, as behind a dialog; the view behind it is not dimmed.
/// Returns what `contents` returns, and whether the player dismissed the
/// menu: with a press beside it, also on the button that opened it, or with
/// Escape. The caller then closes it.
pub fn dropdown<R>(ui: &mut Ui, name: &'static str, under: Rect, contents: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    let id = Id::unique(name);
    let area = egui::Area::new(id)
        .kind(egui::UiKind::Modal)
        .order(Order::Foreground)
        .sense(Sense::hover())
        .interactable(true)
        .pivot(Align2::RIGHT_TOP)
        .fixed_pos(under.right_bottom())
        .fade_in(false);
    let frame = paper_frame().inner_margin(theme::SPACE_1);
    let modal = egui::Modal::new(id).area(area).backdrop_color(Color32::TRANSPARENT).frame(frame);
    let shown = modal.show(ui.ctx(), |ui| {
        ui.set_width(theme::MENU_WIDTH);
        ui.spacing_mut().item_spacing.y = 0.0;
        contents(ui)
    });
    let menu = shown.response.rect;
    registry::record_surface(ui.ctx(), menu);
    // A press closes the menu, not only a whole click: a drag that starts
    // beside the menu shall not leave it open. In the frame the menu opens,
    // the press that opened it is still in the input; the menu is the top
    // layer only from its second frame on.
    let pressed_beside = shown.is_top_modal
        && ui.input(|input| {
            input.pointer.any_pressed() && input.pointer.press_origin().is_some_and(|at| !menu.contains(at))
        });
    let dismissed = pressed_beside || shown.should_close();
    (shown.inner, dismissed)
}

/// A card in the middle of the window with a title, any content and one
/// button that closes it, such as the About panel. Everything behind it is
/// dimmed and takes no input. Escape and a click beside the card close it
/// too. Returns true in the frame the player closes it. Test name of the
/// button: `<name>-close`.
pub fn info_dialog(ui: &mut Ui, name: &'static str, title: &str, close: &str, contents: impl FnOnce(&mut Ui)) -> bool {
    let metrics = metrics(ui);
    let screen = ui.ctx().content_rect();
    let width = dialog_width(screen);
    let id = Id::unique(name);
    let area = egui::Modal::default_area(id).fade_in(false);
    let modal = egui::Modal::new(id).area(area).backdrop_color(theme::BACKDROP_DIM).frame(paper_frame());
    let shown = modal.show(ui.ctx(), |ui| {
        ui.set_width(width);
        // Leave room for the title, the button and the margins.
        let body = (screen.height() - 6.0 * theme::SPACE_6 - 2.0 * metrics.control_height).max(metrics.control_height);
        panel_title(ui, title);
        egui::ScrollArea::vertical().id_salt(name).max_height(body).auto_shrink([false, false]).show(ui, contents);
        ui.add_space(theme::SPACE_2);
        let size = Vec2::new(ui.available_width(), metrics.control_height);
        button(ui, TestId::prefixed(name, "close"), close, Look::Primary, true, size).clicked()
    });
    registry::record_surface(ui.ctx(), shown.response.rect);
    registry::record_dialog(ui.ctx());
    shown.inner || shown.should_close()
}

/// What a [`notice`] says and offers: its text, a button that does
/// something about it if any (such as "Show the folder"), and the button
/// that dismisses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoticeText<'a> {
    pub text: &'a str,
    pub action: Option<&'a str>,
    pub dismiss: &'a str,
}

/// The button of a [`notice`] the player pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeAnswer {
    Action,
    Dismiss,
}

/// A calm notice the player can dismiss, such as the warning that the
/// browser draws without the graphics card: its text with its buttons at
/// the right. It fills `bar`, a strip of the layout that is its own
/// ([`Layout::notice_bar`](crate::ui::layout::Layout)), with the text and
/// the buttons in `content`, which is [`notice_height`] high. Returns the
/// button the player pressed in this frame. Test names: `<name>` for the
/// strip, `<name>-action` and `<name>-dismiss` for its buttons.
pub fn notice(ui: &mut Ui, name: &'static str, bar: Rect, content: Rect, says: NoticeText<'_>) -> Option<NoticeAnswer> {
    let metrics = metrics(ui);
    let painter = ui.painter();
    painter.rect_filled(bar, CornerRadius::ZERO, theme::PAPER);
    painter.hline(bar.x_range(), bar.bottom() - theme::HAIRLINE / 2.0, Stroke::new(theme::HAIRLINE, theme::GRID));
    registry::record_surface(ui.ctx(), bar);
    ui.interact(bar, Id::unique(name).with("background"), paper_sense());
    let parts = notice_parts(ui.ctx(), metrics, content.width(), says);
    let text_top = content.center().y - parts.text.size().y / 2.0;
    painter.galley(Pos2::new(content.left(), text_top), parts.text, theme::PENCIL);
    let place =
        Rect::from_center_size(Pos2::new(content.right() - parts.buttons.x / 2.0, content.center().y), parts.buttons);
    let mut child = ui.new_child(
        UiBuilder::new().id_salt(name).max_rect(place).layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = theme::SPACE_2;
    let look = Look::Tool { selected: false };
    let height = Vec2::new(0.0, metrics.control_height);
    // Right to left: the button that dismisses stands at the right end.
    let dismissed = button(&mut child, TestId::prefixed(name, "dismiss"), says.dismiss, look, true, height).clicked();
    let acted = says.action.is_some_and(|action| {
        button(&mut child, TestId::prefixed(name, "action"), action, look, true, height).clicked()
    });
    registry::record_rect(ui, TestId::new(name), bar);
    match (acted, dismissed) {
        (true, _) => Some(NoticeAnswer::Action),
        (false, true) => Some(NoticeAnswer::Dismiss),
        (false, false) => None,
    }
}

/// How high the text and buttons of a [`notice`] are in a place `width`
/// points wide: the text wraps beside the buttons.
pub fn notice_height(ctx: &egui::Context, metrics: Metrics, width: f32, says: NoticeText<'_>) -> f32 {
    let parts = notice_parts(ctx, metrics, width, says);
    parts.text.size().y.max(parts.buttons.y).ceil()
}

/// The wrapped text of a [`notice`] and the size of its row of buttons.
struct NoticeParts {
    text: std::sync::Arc<egui::Galley>,
    buttons: Vec2,
}

fn notice_parts(ctx: &egui::Context, metrics: Metrics, width: f32, says: NoticeText<'_>) -> NoticeParts {
    let font = FontId::proportional(theme::TEXT_BODY);
    ctx.fonts_mut(|fonts| {
        let mut button = |label: &str| fonts.layout_no_wrap(label.to_owned(), font.clone(), theme::INK).size().x;
        let dismiss = button(says.dismiss) + 2.0 * metrics.button_padding;
        let action = says.action.map_or(0.0, |action| button(action) + 2.0 * metrics.button_padding + theme::SPACE_2);
        let buttons = Vec2::new(dismiss + action, metrics.control_height);
        let text_width = (width - buttons.x - theme::SPACE_3).max(0.0);
        NoticeParts { text: fonts.layout(says.text.to_owned(), font, theme::PENCIL, text_width), buttons }
    })
}

/// The width of a dialog's content in a window of `screen`: a card's, or
/// less in a narrow window, and never below nothing.
fn dialog_width(screen: Rect) -> f32 {
    theme::CARD_WIDTH.min(screen.width() - 4.0 * theme::SPACE_4).max(0.0)
}

/// The player's answer to a [`confirm_dialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Confirm,
    Cancel,
}

/// A question the player must answer before going on, such as whether to
/// discard the later steps (D18 "Undo"). Everything behind it is dimmed and
/// takes no input. Call it every frame while the question is open; it
/// returns the answer in the frame it is given, and call it before the
/// screen reads the keyboard: Enter confirms, and the dialog takes Enter
/// and Escape out of the frame's input, so that the screen behind it does
/// not act on them too. Escape and a click beside
/// the dialog cancel. Test names: `<name>-confirm` and `<name>-cancel`.
pub fn confirm_dialog(ui: &mut Ui, name: &'static str, question: &str, confirm: &str, cancel: &str) -> Option<Answer> {
    let metrics = metrics(ui);
    let width = dialog_width(ui.ctx().content_rect());
    let id = Id::unique(name);
    let area = egui::Modal::default_area(id).fade_in(false);
    let modal = egui::Modal::new(id).area(area).backdrop_color(theme::BACKDROP_DIM).frame(paper_frame());
    let shown = modal.show(ui.ctx(), |ui| {
        ui.set_width(width);
        paragraph(ui, question);
        ui.add_space(theme::SPACE_2);
        ui.horizontal(|ui| {
            let size = Vec2::new((ui.available_width() - ui.spacing().item_spacing.x) / 2.0, metrics.control_height);
            let look = Look::Tool { selected: false };
            let cancelled = button(ui, TestId::prefixed(name, "cancel"), cancel, look, true, size).clicked();
            let confirmed = button(ui, TestId::prefixed(name, "confirm"), confirm, Look::Primary, true, size).clicked();
            match (confirmed, cancelled) {
                (true, _) => Some(Answer::Confirm),
                (false, true) => Some(Answer::Cancel),
                (false, false) => None,
            }
        })
        .inner
    });
    registry::record_surface(ui.ctx(), shown.response.rect);
    registry::record_dialog(ui.ctx());
    // The question owns Enter and Escape: Enter confirms, Escape cancels,
    // and whatever reads the keys after this call in the frame does not
    // see them. A button that has the focus has taken its Enter already.
    let (enter, escape) = ui.input_mut(|input| {
        let none = egui::Modifiers::NONE;
        (input.consume_key(none, egui::Key::Enter), input.consume_key(none, egui::Key::Escape))
    });
    shown
        .inner
        .or_else(|| (shown.should_close() || escape).then_some(Answer::Cancel))
        .or_else(|| enter.then_some(Answer::Confirm))
}

/// What a [`name_dialog`] asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameQuestion<'a> {
    pub title: &'a str,
    /// What is wrong with the name in the field, shown under it.
    pub problem: Option<&'a str>,
    /// The most characters the field takes.
    pub max_chars: usize,
    pub confirm: &'a str,
    pub cancel: &'a str,
}

/// A question that asks for a name, such as "Rename the plane": a title, a
/// field with `value`, which has the keyboard focus while nothing else in
/// the dialog has it, the problem with the name if any, and two buttons.
/// Everything behind it is dimmed and takes no input. Call it every frame
/// while it is open, before the screen reads the keyboard: Enter confirms,
/// also in the field; Escape and a click beside the dialog cancel. Returns
/// the answer in the frame it is given; whether a confirmed name is good is
/// the caller's to decide. Test names: `<name>-field`, `<name>-confirm` and
/// `<name>-cancel`.
pub fn name_dialog(ui: &mut Ui, name: &'static str, value: &mut String, question: NameQuestion<'_>) -> Option<Answer> {
    let metrics = metrics(ui);
    let width = dialog_width(ui.ctx().content_rect());
    let id = Id::unique(name);
    let area = egui::Modal::default_area(id).fade_in(false);
    let modal = egui::Modal::new(id).area(area).backdrop_color(theme::BACKDROP_DIM).frame(paper_frame());
    let shown = modal.show(ui.ctx(), |ui| {
        ui.set_width(width);
        panel_title(ui, question.title);
        let field = egui::TextEdit::singleline(value)
            .id(id.with("field"))
            .font(FontId::proportional(theme::TEXT_BODY))
            .text_color(theme::INK)
            .char_limit(question.max_chars)
            .min_size(Vec2::new(0.0, metrics.control_height))
            .align(Align2::LEFT_CENTER)
            // A box with an ink line, as a tool button is. The blinking
            // cursor shows that it has the keyboard.
            .frame(
                egui::Frame::NONE
                    .stroke(Stroke::new(theme::HAIRLINE, theme::INK))
                    .corner_radius(CornerRadius::same(theme::CORNER))
                    .inner_margin(egui::Margin::symmetric(theme::SPACE_2 as i8, 0)),
            )
            .desired_width(f32::INFINITY);
        let response = ui.add(field);
        if ui.memory(|memory| memory.focused().is_none()) {
            response.request_focus();
        }
        registry::record(ui, TestId::prefixed(name, "field"), &response, true);
        if let Some(problem) = question.problem {
            verdict(ui, problem, Tone::Problem);
        }
        ui.add_space(theme::SPACE_2);
        ui.horizontal(|ui| {
            let size = Vec2::new((ui.available_width() - ui.spacing().item_spacing.x) / 2.0, metrics.control_height);
            let look = Look::Tool { selected: false };
            let cancelled = button(ui, TestId::prefixed(name, "cancel"), question.cancel, look, true, size).clicked();
            let confirmed =
                button(ui, TestId::prefixed(name, "confirm"), question.confirm, Look::Primary, true, size).clicked();
            match (confirmed, cancelled) {
                (true, _) => Some(Answer::Confirm),
                (false, true) => Some(Answer::Cancel),
                (false, false) => None,
            }
        })
        .inner
    });
    registry::record_surface(ui.ctx(), shown.response.rect);
    registry::record_dialog(ui.ctx());
    // As in `confirm_dialog`. The field leaves Enter in the input.
    let (enter, escape) = ui.input_mut(|input| {
        let none = egui::Modifiers::NONE;
        (input.consume_key(none, egui::Key::Enter), input.consume_key(none, egui::Key::Escape))
    });
    shown
        .inner
        .or_else(|| (shown.should_close() || escape).then_some(Answer::Cancel))
        .or_else(|| enter.then_some(Answer::Confirm))
}

/// A plane in the gallery: its picture, its name, and its kind and one line
/// of description where the plane has them. `current` marks the plane that
/// is open. The whole card is one button.
pub fn plane_card(
    ui: &mut Ui,
    id: TestId,
    picture: PictureState,
    name: &str,
    kind: Option<&str>,
    description: Option<&str>,
    current: bool,
) -> Response {
    plane_card_with(ui, id, picture, &PlaneCard { kind, description, current, ..PlaneCard::named(name) })
}

/// What a [`plane_card_with`] says below its picture. Build it from
/// [`PlaneCard::named`], so that a field added later breaks no caller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneCard<'a> {
    pub name: &'a str,
    pub kind: Option<&'a str>,
    pub description: Option<&'a str>,
    /// Whether the description is ordinary or names a problem, such as a
    /// plane that cannot be folded: a problem is written in `mountain` red.
    pub tone: Tone,
    /// Values in a row below the text, each over its label, such as the
    /// distance and the time of the plane's best flight: label, then value.
    pub readouts: &'a [(&'a str, &'a str)],
    /// Marks the plane that is open.
    pub current: bool,
}

impl<'a> PlaneCard<'a> {
    /// A card with the name only.
    pub fn named(name: &'a str) -> Self {
        PlaneCard { name, kind: None, description: None, tone: Tone::Guide, readouts: &[], current: false }
    }
}

/// [`plane_card`] with everything a card can say: also a row of readouts,
/// and a description that names a problem.
pub fn plane_card_with(ui: &mut Ui, id: TestId, picture: PictureState, card: &PlaneCard<'_>) -> Response {
    let PlaneCard { name, kind, description, tone, readouts, current } = *card;
    let width = theme::PLANE_CARD_WIDTH.min(ui.available_width());
    let inner = width - 2.0 * theme::SPACE_2;
    let painter = ui.painter().clone();
    let name_galley = painter.layout(name.to_owned(), FontId::new(theme::TEXT_BODY, theme::bold()), theme::INK, inner);
    let small = |text: &str, colour: Color32| {
        painter.layout(text.to_owned(), FontId::proportional(theme::TEXT_SMALL), colour, inner)
    };
    let description_colour = match tone {
        Tone::Guide => theme::PENCIL,
        Tone::Problem => theme::MOUNTAIN,
    };
    let lines: Vec<Arc<Galley>> = kind
        .map(|kind| small(kind, theme::PENCIL))
        .into_iter()
        .chain(description.map(|description| small(description, description_colour)))
        .collect();
    let text_height = name_galley.size().y + lines.iter().map(|line| line.size().y + theme::SPACE_1).sum::<f32>();
    // Each readout: its value in bold over its label, in a column of its own.
    let column = inner / readouts.len().max(1) as f32;
    let readouts: Vec<(Arc<Galley>, Arc<Galley>)> = readouts
        .iter()
        .map(|(label, value)| {
            let value =
                painter.layout((*value).to_owned(), FontId::new(theme::TEXT_BODY, theme::bold()), theme::INK, column);
            (value, small(label, theme::PENCIL))
        })
        .collect();
    let readouts_height =
        readouts.iter().map(|(value, label)| theme::SPACE_2 + value.size().y + label.size().y).fold(0.0, f32::max);
    let height = theme::PLANE_CARD_PICTURE + text_height + readouts_height + 3.0 * theme::SPACE_2;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, current, name));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let active = response.hovered() || response.is_pointer_button_down_on();
        let border = if active { theme::INK } else { theme::GRID };
        painter.rect(
            rect,
            CornerRadius::same(theme::CORNER),
            theme::PAPER,
            Stroke::new(theme::HAIRLINE, border),
            StrokeKind::Inside,
        );
        let frame = Rect::from_min_size(rect.min, Vec2::new(width, theme::PLANE_CARD_PICTURE)).shrink(theme::HAIRLINE);
        paint_picture(ui, frame, picture);
        let mut top = frame.bottom() + theme::SPACE_2;
        let left = rect.left() + theme::SPACE_2;
        if current {
            // Highlighter behind the name of the open plane.
            let behind = Rect::from_min_size(Pos2::new(left, top), name_galley.size()).expand(theme::SPACE_1 / 2.0);
            painter.rect_filled(behind, CornerRadius::same(theme::CORNER), theme::MARKER);
        }
        let advance = name_galley.size().y;
        painter.galley(Pos2::new(left, top), name_galley, theme::INK);
        top += advance;
        for line in lines {
            let advance = line.size().y;
            painter.galley(Pos2::new(left, top + theme::SPACE_1), line, theme::PENCIL);
            top += advance + theme::SPACE_1;
        }
        top += theme::SPACE_2;
        for (index, (value, label)) in readouts.into_iter().enumerate() {
            let at = Pos2::new(left + index as f32 * column, top);
            let advance = value.size().y;
            painter.galley(at, value, theme::INK);
            painter.galley(at + Vec2::new(0.0, advance), label, theme::PENCIL);
        }
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, true);
    response
}

/// A large rendered picture, `size` points, with one line of caption below
/// it if `caption` is given, such as the picture of a plane the player
/// turns. Plain paper until the picture is ready. The response is the
/// picture's: it senses clicks and drags, which the caller gives a meaning,
/// and can take the keyboard focus. `name` is its accessible name.
pub fn picture(
    ui: &mut Ui,
    id: TestId,
    picture: PictureState,
    size: Vec2,
    name: &str,
    caption: Option<&str>,
) -> Response {
    // A window smaller than the layout's margins leaves no room.
    let (rect, response) = ui.allocate_exact_size(size.max(Vec2::ZERO), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, name));
    if ui.is_rect_visible(rect) {
        paint_picture(ui, rect, picture);
        let border = if response.has_focus() { theme::INK } else { theme::GRID };
        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(theme::HAIRLINE, border), StrokeKind::Inside);
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, true);
    if let Some(caption) = caption {
        note(ui, caption);
    }
    response
}

/// A rendered picture in `rect`, or plain paper until it is ready.
fn paint_picture(ui: &Ui, rect: Rect, picture: PictureState) {
    match picture {
        PictureState::Ready(picture) => {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter().image(picture.texture, rect, uv, Color32::WHITE);
            registry::record_picture(ui.ctx(), rect.intersect(ui.clip_rect()));
        }
        PictureState::Pending => {
            ui.painter().rect_filled(rect, CornerRadius::ZERO, theme::GRID.gamma_multiply(theme::GRID_MINOR_OPACITY));
        }
    }
}

/// A grip that shows a sheet can be pulled: a short bar in the middle of
/// `strip`. The pointer takes it anywhere in `target`, which holds the
/// strip and is larger for a finger (D18: 44 points). Returns its response,
/// which senses clicks and drags.
pub fn grip(ui: &mut Ui, id: TestId, strip: Rect, target: Rect, name: &str) -> Response {
    let response = ui.interact(target, Id::unique(id.as_str()), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let response = response.on_hover_cursor(CursorIcon::ResizeVertical);
    let bar = Rect::from_center_size(strip.center(), theme::SHEET_GRIP);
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

fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, colour: Color32) {
    let stroke = Stroke::new(theme::ICON_STROKE, colour);
    let centre = rect.center();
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
            let points = vec![
                Pos2::new(centre.x - half, centre.y - half / 2.0),
                Pos2::new(centre.x, centre.y + half / 2.0),
                Pos2::new(centre.x + half, centre.y - half / 2.0),
            ];
            painter.add(Shape::line(points, stroke));
        }
        Icon::Undo | Icon::Redo => {
            // Three quarters of a circle with an arrow head at its upper
            // end: on the left for undo, mirrored for redo.
            let mirror = if icon == Icon::Undo { 1.0 } else { -1.0 };
            let radius = rect.width() * 0.4;
            let at = |degrees: f32| {
                let (sin, cos) = degrees.to_radians().sin_cos();
                centre + Vec2::new(mirror * radius * cos, -radius * sin)
            };
            let arc: Vec<Pos2> = (0..=22).map(|i| at(150.0 - 10.0 * i as f32)).collect();
            let tip = arc[0];
            painter.add(Shape::line(arc, stroke));
            let head = rect.width() * 0.32;
            for barb in [Vec2::new(mirror * head, -head * 0.15), Vec2::new(mirror * head * 0.1, -head)] {
                painter.line_segment([tip, tip + barb], stroke);
            }
        }
        Icon::Play => {
            let half = rect.width() * 0.38;
            let points = vec![
                Pos2::new(centre.x - half * 0.8, centre.y - half),
                Pos2::new(centre.x + half, centre.y),
                Pos2::new(centre.x - half * 0.8, centre.y + half),
            ];
            painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
        }
        Icon::Pause => {
            let bar = Vec2::new(rect.width() * 0.22, rect.height() * 0.76);
            for side in [-1.0, 1.0] {
                let middle = Pos2::new(centre.x + side * rect.width() * 0.2, centre.y);
                painter.rect_filled(Rect::from_center_size(middle, bar), CornerRadius::ZERO, colour);
            }
        }
        Icon::Close => {
            let arm = Vec2::splat(rect.height().min(rect.width()) * 0.32);
            painter.line_segment([centre - arm, centre + arm], stroke);
            let other = Vec2::new(arm.x, -arm.y);
            painter.line_segment([centre - other, centre + other], stroke);
        }
    }
}

#[cfg(test)]
mod tests;
