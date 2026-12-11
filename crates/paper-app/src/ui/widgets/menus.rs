//! Menus that float over the screen: the entries, the small list of
//! choices beside the paper, and the menu that drops down from a button.

use egui::accesskit::Role;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Order, Pos2, Rect, Response, Sense, TextStyle, Ui, Vec2,
    WidgetInfo,
};

use super::base::{metrics, paint_focus};
use super::surfaces::{floating, paper_frame};
use crate::ui::registry::{self, TestId};
use crate::ui::text;
use crate::ui::theme;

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
/// Escape. The caller then closes it. Test name of the place beside the
/// menu: `<name>-beside`.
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
    registry::record_backdrop(ui.ctx(), name, &shown.response);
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
