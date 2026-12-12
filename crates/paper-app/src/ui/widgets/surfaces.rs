//! The paper the widgets stand on: panels, bars, rows, floating cards, and
//! the grip of the sheet on a phone.

use egui::accesskit::Role;
use egui::{
    Align2, CornerRadius, CursorIcon, FontId, Id, LayerId, Order, Rect, Response, Sense, Ui, UiBuilder, WidgetInfo,
};

use super::base::paint_focus;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;

/// A strip of paper that floats over the bottom of the 3D view `view`, such
/// as the timeline of a flight (D116): as wide as the view less a margin of
/// `SPACE_4`, with `height` points of content. Returns where its content
/// goes. Pointer input on the strip never reaches the view. It asks the
/// shell for a view high enough for it ([`need_view_height`]), as a card
/// does.
pub fn bottom_strip(ui: &mut Ui, name: &'static str, view: Rect, height: f32) -> Rect {
    let room = view.shrink(theme::SPACE_4);
    let outer = height + 2.0 * theme::SPACE_2;
    let rect = Rect::from_min_max(egui::Pos2::new(room.left(), room.bottom() - outer), room.max);
    let painter = ui.painter();
    painter.add(theme::PANEL_SHADOW.as_shape(rect, CornerRadius::same(theme::CORNER)));
    painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::PAPER);
    registry::record_surface(ui.ctx(), rect);
    ui.interact(rect, Id::unique(name).with("background"), paper_sense());
    need_view_height(ui.ctx(), outer + 2.0 * theme::SPACE_4);
    rect.shrink2(egui::Vec2::new(theme::SPACE_3, theme::SPACE_2))
}

/// A panel of graph paper at `rect` with a soft shadow onto the scene. Its
/// content scrolls when it does not fit. Pointer input on the panel never
/// reaches the 3D view behind it.
pub fn panel<R>(ui: &mut Ui, name: &'static str, rect: Rect, contents: impl FnOnce(&mut Ui) -> R) -> R {
    panel_paper(ui, name, rect);
    panel_body(ui, name, rect.shrink(theme::SPACE_3), contents)
}

/// A [`panel`] with a foot `foot_height` points high that does not scroll,
/// such as the tools of the throw screen (D116): they keep their place
/// whatever the panel shows above them.
pub fn panel_with_foot<R, F>(
    ui: &mut Ui,
    name: &'static str,
    rect: Rect,
    foot_height: f32,
    contents: impl FnOnce(&mut Ui) -> R,
    foot: impl FnOnce(&mut Ui) -> F,
) -> (R, F) {
    panel_paper(ui, name, rect);
    let inner = rect.shrink(theme::SPACE_3);
    let body = inner.with_max_y((inner.bottom() - foot_height - theme::SPACE_3).max(inner.top()));
    let from_body = panel_body(ui, name, body, contents);
    let place = inner.with_min_y(inner.bottom() - foot_height);
    let mut child = ui.new_child(UiBuilder::new().id_salt((name, "foot")).max_rect(place));
    child.set_clip_rect(place.intersect(ui.clip_rect()));
    (from_body, foot(&mut child))
}

/// The paper of a panel at `rect`, with its shadow, which takes the pointer.
fn panel_paper(ui: &Ui, name: &'static str, rect: Rect) {
    let painter = ui.painter();
    painter.add(theme::PANEL_SHADOW.as_shape(rect, CornerRadius::same(theme::CORNER)));
    painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::PAPER);
    registry::record_surface(ui.ctx(), rect);
    ui.interact(rect, Id::unique(name).with("background"), paper_sense());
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
    need_view_height(ui.ctx(), shown.response.rect.height() + 2.0 * theme::SPACE_4);
    shown.inner.inner
}

/// Asks the shell for a view at least `height` points high in the next
/// frame, for something that floats over it and must show whole: a card,
/// or the free rows of the fold screen with the card under them (D37). A
/// sheet pulled up from the bottom then opens only so far.
pub fn need_view_height(ctx: &egui::Context, height: f32) {
    ctx.data_mut(|data| {
        let tallest = data.get_temp_mut_or(card_height_storage(), 0.0_f32);
        *tallest = tallest.max(height);
    });
}

/// How high the view must be for what floats over it, as asked since the
/// last call with [`need_view_height`]: the floating cards ([`overlay`],
/// [`overlay_of_width`]) with their margins, and the free rows of the fold
/// screen. The highest of them; 0 if nothing asked. The shell takes it once
/// per frame, before the layout, and leaves the view that high.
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

/// The whole window `screen` as one sheet of paper, with `text` in the
/// middle of `inside`, each line centred: what the shell shows in place of
/// its screens on a screen too small for them (D111). The text wraps at
/// the narrowest width that needs no more lines than the card's width or
/// the room does, so its lines come out about as long as each other and no
/// word stands alone on the last. It reads whole down to a window of 200
/// by 150 points; in a lower one its first lines show. It takes the
/// pointer and has no control.
pub fn message_page(ui: &mut Ui, name: &'static str, screen: Rect, inside: Rect, text: &str) {
    bar(ui, name, screen);
    let room = inside.shrink(theme::SPACE_3);
    let widest = theme::CARD_WIDTH.min(room.width()).max(0.0);
    let galley = ui.ctx().fonts_mut(|fonts| {
        let mut wrapped = |width: f32| {
            let font = FontId::proportional(theme::TEXT_BODY);
            let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, theme::INK, width);
            job.halign = egui::Align::Center;
            fonts.layout_job(job)
        };
        let lines = wrapped(widest).rows.len();
        // Halves the span between a width that needs more lines and one
        // that does not, to within a point.
        let (mut more, mut enough) = (0.0, widest);
        while enough - more > 1.0 {
            let width = (more + enough) / 2.0;
            if wrapped(width).rows.len() > lines { more = width } else { enough = width }
        }
        wrapped(enough)
    });
    let centred = room.center() - galley.rect.center().to_vec2();
    let top = if galley.rect.height() > room.height() { room.top() - galley.rect.top() } else { centred.y };
    let at = egui::pos2(centred.x, top);
    ui.painter().galley(egui::emath::GuiRounding::round_ui(at), galley, theme::INK);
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
