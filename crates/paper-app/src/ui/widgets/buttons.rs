//! Buttons: the painted button of D18 in its looks, icon buttons, the
//! switch, the button that opens a menu, and the painted icons.

use egui::accesskit::Role;
use egui::{
    Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo,
};

use super::base::{metrics, paint_centred, paint_focus};
use crate::ui::registry::{self, TestId};
use crate::ui::theme;

/// The filled button of a screen's main action, such as "Throw".
pub fn primary_button(ui: &mut Ui, id: TestId, label: &str, enabled: bool) -> Response {
    let metrics = metrics(ui);
    let width = ui.available_width();
    button(ui, id, label, Look::Primary, enabled, Vec2::new(width, metrics.control_height))
}

/// The one large filled button of a page whose main action stands above
/// everything else, such as "Open this plane" on a plane's page (D86): as
/// wide as its panel, as high as a bar, with its label in the title's size.
pub fn main_button(ui: &mut Ui, id: TestId, label: &str, enabled: bool) -> Response {
    let metrics = metrics(ui);
    let width = ui.available_width();
    button(ui, id, label, Look::Main, enabled, Vec2::new(width, metrics.bar_height()))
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

/// The width of a [`toggle`] with `label`.
pub fn toggle_width(ui: &Ui, label: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(theme::TEXT_BODY), theme::INK);
    galley.size().x + theme::SPACE_2 + theme::SWITCH.x
}

/// A switch with its label, such as "Force arrows". A click flips `on`.
pub fn toggle(ui: &mut Ui, id: TestId, label: &str, on: &mut bool) -> Response {
    let height = metrics(ui).control_height;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(theme::TEXT_BODY), theme::INK);
    let size = Vec2::new(toggle_width(ui, label), height);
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    Primary,
    /// A primary button with its label in the title's size and weight.
    Main,
    Tool {
        selected: bool,
    },
}

/// A painted button with the states of D18: hover, pressed, focus, disabled.
pub(super) fn button(ui: &mut Ui, id: TestId, label: &str, look: Look, enabled: bool, min_size: Vec2) -> Response {
    let metrics = metrics(ui);
    let font = match look {
        Look::Main => FontId::new(theme::TEXT_TITLE, theme::bold()),
        Look::Primary | Look::Tool { .. } => FontId::proportional(theme::TEXT_BODY),
    };
    // Laid out before the state is known: `paint_centred` fills in the colour.
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let size = Vec2::new((galley.size().x + 2.0 * metrics.button_padding).max(min_size.x), min_size.y);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    if ui.is_rect_visible(rect) {
        let pressed = enabled && response.is_pointer_button_down_on();
        let hovered = enabled && response.hovered();
        let (fill, border, colour) = match look {
            // A switched-on tool stays on while the tools wait (review
            // finding L4 of step A3): filled, in grey.
            Look::Tool { selected: true } if !enabled => (theme::PENCIL, theme::PENCIL, theme::PAPER),
            _ if !enabled => (theme::PAPER, theme::GRID, theme::PENCIL),
            Look::Primary | Look::Main if pressed => (theme::PENCIL, theme::PENCIL, theme::PAPER),
            Look::Primary | Look::Main if hovered => (theme::INK_HOVER, theme::INK_HOVER, theme::PAPER),
            Look::Primary | Look::Main => (theme::INK, theme::INK, theme::PAPER),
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
