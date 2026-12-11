//! The list of what a fold line does (D56): a plain fold, a tuck, an inside
//! or an outside reverse fold. Each entry says in a few words what the move
//! does, or, greyed out, why the line cannot make it: the engine was asked
//! ([`super::propose::moves`]). The list opens from the tool row and stands
//! on the hint line, over the button that opened it.
//!
//! On a phone the row has no room for a button of the flaps beside the one
//! of the moves, so the list ends with an entry that opens the flaps.

use egui::accesskit::Role;
use egui::{Align2, CornerRadius, CursorIcon, FontId, Pos2, Rect, Response, Sense, Ui, Vec2, WidgetInfo};

use super::propose::{FlapPick, Offered, Pick};
use super::{Command, FoldState, FoldTab, Menu, Waiting, text};
use crate::screen::ScreenFrame;
use crate::ui::registry::{self, TestId};
use crate::ui::{text as shell_text, theme, widgets};

/// What the player does in the list in this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picked {
    pub command: Option<Command>,
    /// The move under the pointer: the ghost follows it.
    pub hovered: Option<Pick>,
}

/// The entry that opens the flaps, on a phone: the flaps the line moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlapsEntry<'a> {
    pub chosen: &'a str,
}

/// The list for the line that waits, `line`, with the answer of the engine
/// for each move. `opener` is the button that opened it. Test names:
/// `move-choice-N` in the order of [`super::propose::Move::ALL`], and `fold-flaps` for the
/// entry of the flaps.
pub fn show(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    line: Waiting,
    opener: Option<Rect>,
    moves: &[Offered],
    flaps: Option<FlapsEntry<'_>>,
) -> Picked {
    let card = theme::MENU_WIDTH + 2.0 * theme::SPACE_3;
    let row = frame.areas.tool_row;
    let button = opener.unwrap_or(row);
    let left = button.left().min(row.right() - card).max(row.left());
    // The overlay keeps `SPACE_4` free inside the frame it is given.
    let within = Rect::from_min_max(
        Pos2::new(left - theme::SPACE_4, frame.view.rect.top()),
        Pos2::new(left + card + theme::SPACE_4, frame.areas.hint.top() + theme::SPACE_4),
    );
    let (picked, list) =
        widgets::overlay_of_width(ui, "fold-moves", within, Align2::LEFT_BOTTOM, theme::MENU_WIDTH, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            widgets::note(ui, text::MOVES_TITLE);
            // A view lower than the list, as on a phone on its side, scrolls
            // the moves under the title; the entry of the flaps stays below
            // them, since a phone has no other way to the flaps. The overlay
            // keeps `SPACE_4` free in its frame, the card `SPACE_3` around
            // its content.
            let control = widgets::metrics(ui).control_height;
            let below = if flaps.is_some() { control + 2.0 * theme::SPACE_2 } else { 0.0 };
            let room = within.height() - 2.0 * (theme::SPACE_4 + theme::SPACE_3) - ui.min_rect().height() - below;
            let entries = egui::ScrollArea::vertical().id_salt("fold-moves").max_height(room.max(control));
            let shown = entries.show(ui, |ui| moves_of(ui, state, line, moves));
            registry::record_scroll(ui.ctx(), shown.inner_rect);
            let mut picked = shown.inner;
            if let Some(FlapsEntry { chosen }) = flaps {
                widgets::separator(ui);
                let response = entry(ui, TestId::new("fold-flaps"), chosen, text::FLAPS_NOTE, false, true);
                if response.clicked() {
                    picked.command = Some(Command::Menu(Some(Menu::Flaps(line))));
                }
            }
            (picked, ui.min_rect().expand(theme::SPACE_3))
        });
    let beside = ui.input(|input| {
        input.pointer.any_pressed()
            && input.pointer.press_origin().is_some_and(|at| !list.contains(at) && !button.contains(at))
    });
    match picked.command {
        Some(_) => picked,
        None => Picked { command: beside.then_some(Command::Menu(None)), ..picked },
    }
}

/// The entries of the moves.
fn moves_of(ui: &mut Ui, state: &FoldState, line: Waiting, moves: &[Offered]) -> Picked {
    let mut picked = Picked::default();
    for (index, (how, fits)) in moves.iter().enumerate() {
        let id = TestId::indexed("move-choice", index);
        let name = text::move_name(*how);
        let response = match fits {
            Ok(()) => entry(ui, id, name, text::move_note(*how, state.kind), line.pick.how == *how, true),
            Err(not) => entry(ui, id, name, text::not_here(not, *how, state.kind), false, false),
        };
        let pick = Pick { how: *how, flaps: FlapPick::Suggested };
        if response.clicked() {
            picked.command = Some(Command::Move(*how));
        }
        if response.hovered() && fits.is_ok() {
            picked.hovered = Some(pick);
        }
    }
    picked
}

/// An entry of the list: `name`, and under it `detail` in small text: what
/// the move does, or why it is greyed out. `checked` ticks the move the line
/// makes now. Like `widgets::menu_item`, with a second line and a state
/// in which it takes no press.
fn entry(ui: &mut Ui, id: TestId, name: &str, detail: &str, checked: bool, enabled: bool) -> Response {
    let ink = if enabled { theme::INK } else { theme::PENCIL };
    let room = ui.available_width() - theme::SPACE_2 - theme::SPACE_6 - theme::SPACE_1;
    let layout = |text: &str, size: f32, colour| {
        ui.ctx().fonts_mut(|fonts| fonts.layout(text.to_owned(), FontId::proportional(size), colour, room))
    };
    let (name_text, name) = (name, layout(name, theme::TEXT_BODY, ink));
    let detail = layout(detail, theme::TEXT_SMALL, theme::PENCIL);
    let lines = name.size().y + detail.size().y;
    let height = widgets::metrics(ui).control_height.max(lines + 2.0 * theme::SPACE_1);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), sense);
    response.widget_info(|| WidgetInfo::selected(Role::MenuItem, enabled, checked, name_text));
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    let painter = ui.painter();
    if enabled && response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::GRID);
    }
    let left = rect.left() + theme::SPACE_2;
    let top = rect.center().y - lines / 2.0;
    if checked {
        let font = FontId::proportional(theme::TEXT_BODY);
        painter.text(Pos2::new(left, top), Align2::LEFT_TOP, shell_text::TICK, font, ink);
    }
    let text_left = left + theme::SPACE_6;
    let name_height = name.size().y;
    painter.galley(Pos2::new(text_left, top), name, ink);
    painter.galley(Pos2::new(text_left, top + name_height), detail, theme::PENCIL);
    registry::record(ui, id, &response, enabled);
    response
}
