//! The list of what a fold line does (D56, D113): a plain fold, a tuck, an
//! inside or an outside reverse fold, a squash. Each entry says in a few
//! words what the move does, or, greyed out, why the line cannot make it:
//! the engine was asked ([`super::propose::moves`]). The list opens from
//! "Other folds" in the top row (D89) and stands under it.
//!
//! Where the view is too low for the entries with their second lines, as
//! on a phone on its side, each entry is one line, its name, and the second
//! line of the entry under the pointer, or else of the move the line makes,
//! goes to the hint line. Where even that does not fit, the entries scroll
//! under the title, with a bar beside them.

use egui::accesskit::Role;
use std::sync::Arc;

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Galley, Pos2, Rect, Response, Sense, Ui, Vec2, WidgetInfo,
};

use super::propose::{Move, NotHere, Offered, Pick};
use super::{Command, FoldState, Waiting, text, tools};
use crate::ui::registry::{self, TestId};
use crate::ui::{text as shell_text, theme, widgets};

/// What the player does in the list in this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picked {
    pub command: Option<Command>,
    /// The move under the pointer: the ghost follows it.
    pub hovered: Option<Pick>,
    /// The second line of an entry, for the hint line, where the entries
    /// are one line each.
    pub detail: Option<&'static str>,
}

/// The list for the line that waits, `line`, with the answer of the engine
/// for each move, under the button `opener` and inside `within`. Test
/// names: `move-choice-N` in the order of [`super::propose::Move::ALL`].
pub fn show(ui: &mut Ui, within: Rect, state: &FoldState, line: Waiting, opener: Rect, moves: &[Offered]) -> Picked {
    let card = theme::MENU_WIDTH + 2.0 * theme::SPACE_3;
    let left = opener.left().min(within.right() - card).max(within.left());
    // The overlay keeps `SPACE_4` free inside the frame it is given.
    let frame = Rect::from_min_max(
        Pos2::new(left - theme::SPACE_4, opener.bottom() + theme::SPACE_1 - theme::SPACE_4),
        Pos2::new(left + card + theme::SPACE_4, within.bottom()),
    );
    let (picked, list) =
        widgets::overlay_of_width(ui, "fold-moves", frame, Align2::LEFT_TOP, theme::MENU_WIDTH, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            widgets::note(ui, text::MOVES_TITLE);
            // The overlay keeps `SPACE_4` free in its frame, the card
            // `SPACE_3` around its content. A view too low for the entries
            // with their second lines shows them as one line each; one too
            // low for that scrolls them under the title. The bar stands
            // beside the entries whenever they scroll: a floating bar shows
            // only under a pointer, and a finger has none.
            let control = widgets::metrics(ui).control_height;
            let room = frame.bottom() - theme::SPACE_4 - theme::SPACE_3 - ui.cursor().top();
            let whole: f32 =
                moves.iter().map(|&(how, ref fits)| entry_height(ui, Some(detail(state, how, fits)))).sum();
            let one_line = whole > room;
            ui.spacing_mut().scroll =
                egui::style::ScrollStyle { bar_width: theme::SCROLL_BAR_GUTTER, ..egui::style::ScrollStyle::solid() };
            let entries = egui::ScrollArea::vertical().id_salt("fold-moves").max_height(room.max(control));
            let shown = entries.show(ui, |ui| moves_of(ui, state, line, moves, one_line));
            if shown.content_size.y > shown.inner_rect.height() + 0.5 {
                registry::record_scroll(ui.ctx(), shown.inner_rect);
            }
            (shown.inner, ui.min_rect().expand(theme::SPACE_3))
        });
    let beside = tools::let_go_beside(ui, list, opener);
    match picked.command {
        Some(_) => picked,
        None => Picked { command: beside.then_some(Command::Menu(None)), ..picked },
    }
}

/// The second line of the entry of `how`: what the move does, or why the
/// line cannot make it.
fn detail(state: &FoldState, how: Move, fits: &Result<(), NotHere>) -> &'static str {
    match fits {
        Ok(()) => text::move_note(how, state.kind),
        Err(not) => text::not_here(not, how, state.kind),
    }
}

/// The entries of the moves, each with its second line, or one line each
/// where `one_line`: the second line of the entry under the pointer, or
/// else of the move the line makes, then goes to the hint line.
fn moves_of(ui: &mut Ui, state: &FoldState, line: Waiting, moves: &[Offered], one_line: bool) -> Picked {
    let mut picked = Picked::default();
    let mut under_pointer = None;
    for (index, (how, fits)) in moves.iter().enumerate() {
        let id = TestId::indexed("move-choice", index);
        let detail = detail(state, *how, fits);
        let checked = fits.is_ok() && line.pick.how == *how;
        let response = entry(ui, id, text::move_name(*how), (!one_line).then_some(detail), checked, fits.is_ok());
        if response.clicked() {
            picked.command = Some(Command::Move(*how));
        }
        if response.hovered() && fits.is_ok() {
            picked.hovered = Some(Pick::of(*how));
        }
        if response.hovered() {
            under_pointer = Some(detail);
        } else if checked && under_pointer.is_none() {
            picked.detail = Some(detail);
        }
    }
    if one_line {
        picked.detail = under_pointer.or(picked.detail);
    } else {
        picked.detail = None;
    }
    picked
}

/// The height of an entry with its second line `detail`, or without one.
fn entry_height(ui: &Ui, detail: Option<&str>) -> f32 {
    let (name, detail) = galleys(ui, "", detail, theme::INK);
    widgets::metrics(ui)
        .control_height
        .max(name.size().y + detail.map_or(0.0, |detail| detail.size().y) + 2.0 * theme::SPACE_1)
}

/// The name of an entry in `ink`, and its second line, laid out in the width
/// of the list.
fn galleys(ui: &Ui, name: &str, detail: Option<&str>, ink: Color32) -> (Arc<Galley>, Option<Arc<Galley>>) {
    let room = ui.available_width() - theme::SPACE_2 - theme::SPACE_6 - theme::SPACE_1;
    let layout = |text: &str, size: f32, colour| {
        ui.ctx().fonts_mut(|fonts| fonts.layout(text.to_owned(), FontId::proportional(size), colour, room))
    };
    (layout(name, theme::TEXT_BODY, ink), detail.map(|detail| layout(detail, theme::TEXT_SMALL, theme::PENCIL)))
}

/// An entry of the list: `name`, and under it `detail` in small text, if
/// given: what the move does, or why it is greyed out. `checked` ticks the
/// move the line makes now. Like `widgets::menu_item`, with a second line
/// and a state in which it takes no press.
fn entry(ui: &mut Ui, id: TestId, name: &str, detail: Option<&str>, checked: bool, enabled: bool) -> Response {
    let ink = if enabled { theme::INK } else { theme::PENCIL };
    let name_text = name;
    let (name, detail) = galleys(ui, name, detail, ink);
    let lines = name.size().y + detail.as_ref().map_or(0.0, |detail| detail.size().y);
    let height = entry_height(ui, None).max(lines + 2.0 * theme::SPACE_1);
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
    if let Some(detail) = detail {
        painter.galley(Pos2::new(text_left, top + name_height), detail, theme::PENCIL);
    }
    registry::record(ui, id, &response, enabled);
    response
}
