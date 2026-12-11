//! The paper the widgets stand on: panels, bars, rows, floating cards, and
//! the grip of the sheet on a phone.

use egui::accesskit::Role;
use egui::{
    Align2, CornerRadius, CursorIcon, FontId, Id, LayerId, Order, Rect, Response, Sense, Ui, UiBuilder, WidgetInfo,
};

use super::base::paint_focus;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;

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
pub(super) fn paper_sense() -> Sense {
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
pub(super) fn floating(name: &'static str, order: Order) -> egui::Area {
    egui::Area::new(Id::unique(name)).order(order).sense(paper_sense()).fade_in(false)
}

/// The frame of everything that floats: paper with a soft shadow.
pub(super) fn paper_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::PAPER)
        .shadow(theme::PANEL_SHADOW)
        .corner_radius(CornerRadius::same(theme::CORNER))
        .inner_margin(theme::SPACE_3)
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
