//! Free buttons over the 3D view (D88): an icon with its label under it,
//! each on a small backing of its own, so that it reads on light paper and
//! on the dark floor alike, without a bar or a card around the row. And the
//! free note: a line of text on such a backing, such as what a tool does.
//!
//! The caller places them: a row of free buttons is laid out as a pure
//! function of the view before anything is drawn, from the sizes
//! [`free_button_size`] gives.

use egui::accesskit::Role;
use egui::{
    Color32, CornerRadius, CursorIcon, FontId, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo,
};

use super::base::{metrics, paint_focus};
use super::prose::Tone;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;

/// Whether free buttons show their labels under their icons. A setting
/// may turn them off one day; until then every caller shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Labels {
    Shown,
    Hidden,
}

/// What a free button looks like in this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeLook {
    /// It can be pressed.
    Plain,
    /// The tool or the choice that is on: ink, as a selected tool button.
    Chosen,
    /// It cannot be pressed now. Its tip says why.
    Off,
}

/// The side of the square an icon of a free button is painted in.
pub fn free_icon_side(ui: &Ui) -> f32 {
    metrics(ui).control_height - 2.0 * theme::SPACE_2
}

fn label_font() -> FontId {
    FontId::proportional(theme::TEXT_SMALL)
}

/// The size of a free button with `label`: as wide as its label and at
/// least a control square, as high as a control and a line of small text.
pub fn free_button_size(ui: &Ui, label: &str, labels: Labels, opens: bool) -> Vec2 {
    let control = metrics(ui).control_height;
    match labels {
        Labels::Hidden => Vec2::splat(control),
        Labels::Shown => {
            let galley = ui.painter().layout_no_wrap(label.to_owned(), label_font(), theme::INK);
            let chevron = if opens { theme::SPACE_3 } else { 0.0 };
            let width = (galley.size().x + chevron + 2.0 * theme::SPACE_1 + theme::SPACE_2).max(control);
            // In whole points: the label's height rounds to pixels, half a
            // point more at two pixels per point, and a row of several
            // lines of buttons would add that up and frame the paper
            // differently at each pixel ratio.
            Vec2::new(width.ceil(), (control + galley.size().y).floor())
        }
    }
}

/// A free button at `rect`, which [`free_button_size`] sized. `paint_icon`
/// paints the icon into a square in a colour. `opens` adds a small
/// triangle after the label: the button opens a list. `tip` says what the
/// button does, or why it is off. `key` is the name of the key that
/// presses it, shown small in its upper right corner. Records the test
/// name `id`. Returns whether the player pressed it in this frame; one
/// that is off is never pressed.
///
/// It lies over the 3D view, which takes clicks and drags. Egui gives a
/// press to the view behind a control that senses less than the view
/// (`hit_test.rs`, egui 0.38): a button that senses only hover lets the
/// press through, and one that senses only clicks lets a drag through. So
/// every free button, also one that is off, senses both, and a press on
/// it reaches nothing behind it.
#[allow(clippy::too_many_arguments)]
pub fn free_button(
    ui: &mut Ui,
    id: TestId,
    rect: Rect,
    label: &str,
    labels: Labels,
    look: FreeLook,
    opens: bool,
    tip: &str,
    key: Option<&str>,
    paint_icon: &dyn Fn(&Painter, Rect, Color32),
) -> bool {
    let enabled = look != FreeLook::Off;
    let response = ui.interact(rect, Id::unique(id.as_str()), Sense::CLICK | Sense::DRAG);
    let selected = look == FreeLook::Chosen;
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, selected, label));
    let response = response.on_hover_text(tip);
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    // A button pressed with the pointer gives the keys back: Enter and
    // Escape are the screen's (row 96), not a second press of the button.
    if response.clicked_by(egui::PointerButton::Primary) {
        response.surrender_focus();
    }
    if ui.is_rect_visible(rect) {
        let pressed = enabled && response.is_pointer_button_down_on();
        let hovered = enabled && response.hovered();
        let (fill, border, ink) = match look {
            FreeLook::Off => (theme::PAPER, theme::GRID, theme::PENCIL),
            FreeLook::Chosen => (theme::INK, theme::INK, theme::PAPER),
            FreeLook::Plain if pressed => (theme::INK_HOVER, theme::INK, theme::PAPER),
            FreeLook::Plain if hovered => (theme::GRID, theme::INK, theme::INK),
            FreeLook::Plain => (theme::PAPER, theme::INK, theme::INK),
        };
        let painter = ui.painter();
        // Its own backing and shadow: the row has no bar behind it.
        painter.add(theme::PANEL_SHADOW.as_shape(rect, CornerRadius::same(theme::CORNER)));
        painter.rect(
            rect,
            CornerRadius::same(theme::CORNER),
            fill,
            Stroke::new(theme::HAIRLINE, border),
            StrokeKind::Inside,
        );
        let side = free_icon_side(ui);
        let control = metrics(ui).control_height;
        let icon_box = Rect::from_min_size(rect.min, Vec2::new(rect.width(), control));
        paint_icon(painter, Rect::from_center_size(icon_box.center(), Vec2::splat(side)), ink);
        if let Some(key) = key {
            let corner = Pos2::new(rect.right() - theme::SPACE_1, rect.top() + theme::SPACE_1 / 2.0);
            painter.text(corner, egui::Align2::RIGHT_TOP, key, label_font(), ink);
        }
        if labels == Labels::Shown {
            let galley = painter.layout_no_wrap(label.to_owned(), label_font(), ink);
            let chevron = if opens { theme::SPACE_3 } else { 0.0 };
            let left = rect.center().x - (galley.size().x + chevron) / 2.0;
            let top = icon_box.bottom() - theme::SPACE_1;
            let label_rect = Rect::from_min_size(Pos2::new(left, top), galley.size());
            painter.galley(label_rect.min, galley, ink);
            if opens {
                paint_chevron(painter, Pos2::new(label_rect.right() + chevron / 2.0, label_rect.center().y), ink);
            }
        } else if opens {
            paint_chevron(painter, Pos2::new(rect.right() - theme::SPACE_2, rect.bottom() - theme::SPACE_2), ink);
        }
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, enabled);
    enabled && response.clicked()
}

/// A small triangle pointing down: "opens a list".
fn paint_chevron(painter: &Painter, centre: Pos2, colour: Color32) {
    let half = theme::SPACE_1;
    let points = vec![
        Pos2::new(centre.x - half, centre.y - half / 2.0),
        Pos2::new(centre.x + half, centre.y - half / 2.0),
        Pos2::new(centre.x, centre.y + half / 2.0),
    ];
    painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
}

/// How many lines of body text `height` points hold, at least one.
pub fn free_note_rows(ui: &Ui, height: f32) -> usize {
    let font = FontId::proportional(theme::TEXT_BODY);
    let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
    ((height - 2.0 * theme::SPACE_1) / row).floor().max(1.0) as usize
}

/// Whether [`free_note`] shows `text` whole in `rect`, with nothing cut.
pub fn free_note_fits(ui: &Ui, rect: Rect, text: &str) -> bool {
    let room = (rect.width() - 2.0 * theme::SPACE_2).max(0.0);
    let font = FontId::proportional(theme::TEXT_BODY);
    ui.painter().layout(text.to_owned(), font, theme::INK, room).rows.len() <= free_note_rows(ui, rect.height())
}

/// The height of a free note with `rows` lines of body text.
pub fn free_note_height(ui: &Ui, rows: usize) -> f32 {
    let font = FontId::proportional(theme::TEXT_BODY);
    let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
    rows as f32 * row + 2.0 * theme::SPACE_1
}

/// A free note: `text` on a backing of its own, centred at the top of
/// `rect`, wrapped into as many lines as `rect` holds and cut with an
/// ellipsis after them. The place is the caller's and stays the same
/// whatever the text, so nothing around it moves when the text changes.
pub fn free_note(ui: &Ui, rect: Rect, text: &str, tone: Tone) {
    if text.is_empty() || !rect.is_positive() {
        return;
    }
    let colour = match tone {
        Tone::Guide => theme::INK,
        Tone::Problem => theme::MOUNTAIN,
    };
    let room = rect.width() - 2.0 * theme::SPACE_2;
    let mut job =
        egui::text::LayoutJob::simple(text.to_owned(), FontId::proportional(theme::TEXT_BODY), colour, room.max(0.0));
    job.wrap.max_rows = free_note_rows(ui, rect.height());
    job.wrap.overflow_character = Some('…');
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let size = galley.size() + Vec2::new(2.0 * theme::SPACE_2, 2.0 * theme::SPACE_1);
    let backing = Rect::from_min_size(Pos2::new(rect.center().x - size.x / 2.0, rect.top()), size);
    let painter = ui.painter().with_clip_rect(rect.expand(theme::SPACE_2));
    painter.add(theme::PANEL_SHADOW.as_shape(backing, CornerRadius::same(theme::CORNER)));
    painter.rect_filled(backing, CornerRadius::same(theme::CORNER), theme::PAPER);
    // A centred galley is laid out around its own left edge.
    painter.galley(Pos2::new(backing.center().x, backing.top() + theme::SPACE_1), galley, colour);
}
