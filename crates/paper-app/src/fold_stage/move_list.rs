//! The list of what a fold line does (D56, D113): a plain fold, a tuck, an
//! inside or an outside reverse fold, a squash. Each entry says in a few
//! words what the move does, or, greyed out, why the line cannot make it:
//! the engine was asked ([`super::propose::moves`]). The list opens from
//! "Other folds" in the top row (D89) and stands under it.
//!
//! Where the view is too low for the entries with their second lines, as
//! on a phone on its side, each entry is one line, its name, and the second
//! line of the entry under the pointer, or else of the move the line makes,
//! goes to the hint line. Where the view is too low for the names in one
//! column too, they stand in columns, as many rows as the view holds, read
//! down the first column and then the next. The list then may cover the
//! line's row while it is open: the player's next act is to take an entry
//! or to leave the list, and "Fold" and "Cancel" show again once it closes.
//! The arrow keys go through the entries in reading order; left and right
//! go to the next column.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Galley, Key, Pos2, Rect, Response, Sense, TextStyle, Ui, Vec2,
    WidgetInfo,
};

use super::propose::{Kind, Move, NotHere, Offered, Pick};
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

/// How the entries stand in the list.
#[derive(Debug, Clone, PartialEq)]
enum Layout {
    /// One column, each entry with its second line.
    TwoLines,
    /// One line each, `rows` to a column, the columns `widths` wide.
    Columns { rows: usize, widths: Vec<f32> },
}

impl Layout {
    /// The layout for the entries of `moves` where `room` points of height
    /// are free under the title.
    fn of(ui: &Ui, state: &FoldState, moves: &[Offered], room: f32) -> Layout {
        let control = widgets::metrics(ui).control_height;
        let text_width = theme::MENU_WIDTH - TEXT_INDENT - theme::SPACE_1;
        let two_lines: f32 = moves
            .iter()
            .map(|&(how, ref fits)| {
                let (name, detail) = galleys(ui, text_width, "", Some(detail(state, how, fits)), theme::INK);
                entry_height(control, &name, detail.as_ref())
            })
            .sum();
        if two_lines <= room {
            return Layout::TwoLines;
        }
        let rows = ((room / control).floor() as usize).clamp(1, moves.len().max(1));
        let widths = if rows >= moves.len() {
            vec![theme::MENU_WIDTH]
        } else {
            let name_width =
                |&(how, _): &Offered| galleys(ui, f32::INFINITY, text::move_name(how), None, theme::INK).0.size().x;
            moves
                .chunks(rows)
                .map(|column| TEXT_INDENT + column.iter().map(name_width).fold(0.0, f32::max) + theme::SPACE_2)
                .collect()
        };
        Layout::Columns { rows, widths }
    }

    /// The width of the entries.
    fn width(&self) -> f32 {
        match self {
            Layout::TwoLines => theme::MENU_WIDTH,
            Layout::Columns { widths, .. } => {
                widths.iter().sum::<f32>() + theme::SPACE_1 * widths.len().saturating_sub(1) as f32
            }
        }
    }

    /// The entries to a column.
    fn rows(&self, entries: usize) -> usize {
        match self {
            Layout::TwoLines => entries,
            Layout::Columns { rows, .. } => *rows,
        }
    }
}

/// Where the name of an entry starts, after the place of the tick.
const TEXT_INDENT: f32 = theme::SPACE_2 + theme::SPACE_6;

/// The list for the line that waits, `line`, with the answer of the engine
/// for each move, under the button `opener` and inside `within`; `arrow`
/// is the arrow key pressed in this frame. Without a line, `moves` says what
/// each move needs, and the title says that the list is about a line to come
/// (request 160). Test names: `move-choice-N` in
/// the order of [`super::propose::Move::ALL`].
pub fn show(
    ui: &mut Ui,
    within: Rect,
    state: &FoldState,
    line: Option<Waiting>,
    opener: Rect,
    moves: &[Offered],
    arrow: Option<Key>,
) -> Picked {
    let title =
        if line.is_some() && state.kind != Kind::Crease { text::MOVES_TITLE } else { text::MOVES_TITLE_NO_LINE };
    // The card stands `SPACE_1` under its button and keeps `SPACE_3` around
    // its content; the overlay keeps `SPACE_4` free in the frame it is
    // given, whose foot is the foot of the view.
    let title_height = ui.ctx().fonts_mut(|fonts| {
        let font = TextStyle::Body.resolve(ui.style());
        fonts.layout(title.to_owned(), font, theme::PENCIL, theme::MENU_WIDTH).size().y
    });
    let entries_top = opener.bottom() + theme::SPACE_1 + theme::SPACE_3 + title_height;
    let room = within.bottom() - theme::SPACE_4 - theme::SPACE_3 - entries_top;
    let layout = Layout::of(ui, state, moves, room);
    let card = layout.width() + 2.0 * theme::SPACE_3;
    // The columns open to the right of the button, and to the left only as
    // far as the view needs.
    let left = opener.left().min(within.right() - card).max(within.left());
    let frame = Rect::from_min_max(
        Pos2::new(left - theme::SPACE_4, opener.bottom() + theme::SPACE_1 - theme::SPACE_4),
        Pos2::new(left + card + theme::SPACE_4, within.bottom()),
    );
    let (mut picked, list) =
        widgets::overlay_of_width(ui, "fold-moves", frame, Align2::LEFT_TOP, layout.width(), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            widgets::note(ui, title);
            (moves_of(ui, state, line, moves, &layout), ui.min_rect().expand(theme::SPACE_3))
        });
    if let (Some(arrow), None, Some(line)) = (arrow, &picked.command, line) {
        picked.command = next_move(moves, line.pick.how, layout.rows(moves.len()), arrow).map(Command::Choose);
    }
    let beside = tools::let_go_beside(ui, list, opener);
    match picked.command {
        Some(_) => picked,
        None => Picked { command: beside.then_some(Command::Menu(None)), ..picked },
    }
}

/// The move that the arrow key `arrow` goes to from `now`, in reading
/// order: up and down to the entry before and after, left and right to the
/// entry in the column before and after. A greyed entry is passed over to
/// the next one in the same direction. `None` where the key leads out of
/// the list.
fn next_move(moves: &[Offered], now: Move, rows: usize, arrow: Key) -> Option<Move> {
    let from = moves.iter().position(|(how, _)| *how == now)? as isize;
    let (jump, then) = match arrow {
        Key::ArrowUp => (-1, -1),
        Key::ArrowDown => (1, 1),
        Key::ArrowLeft => (-(rows as isize), -1),
        _ => (rows as isize, 1),
    };
    let mut at = from + jump;
    while let Some((how, fits)) = usize::try_from(at).ok().and_then(|at| moves.get(at)) {
        if fits.is_ok() {
            return Some(*how);
        }
        at += then;
    }
    None
}

/// The second line of the entry of `how`: what the move does, or why the
/// line cannot make it.
fn detail(state: &FoldState, how: Move, fits: &Result<(), NotHere>) -> &'static str {
    match fits {
        Ok(()) => text::move_note(how, state.kind),
        Err(not) => text::not_here(not, how, state.kind),
    }
}

/// The entries of the moves as `layout` places them. Where they are one
/// line each, the second line of the entry under the pointer, or else of
/// the move the line makes, goes to the hint line.
fn moves_of(ui: &mut Ui, state: &FoldState, line: Option<Waiting>, moves: &[Offered], layout: &Layout) -> Picked {
    let mut picked = Picked::default();
    let mut under_pointer = None;
    let mut selected = None;
    let one_line = *layout != Layout::TwoLines;
    let mut entries = |ui: &mut Ui, first: usize, column: &[Offered]| {
        for (offset, (how, fits)) in column.iter().enumerate() {
            let id = TestId::indexed("move-choice", first + offset);
            let detail = detail(state, *how, fits);
            let checked = fits.is_ok() && line.is_some_and(|line| line.pick.how == *how);
            let response = entry(ui, id, text::move_name(*how), (!one_line).then_some(detail), checked, fits.is_ok());
            if response.clicked() {
                picked.command = Some(Command::Move(*how));
            }
            if response.hovered() && fits.is_ok() {
                picked.hovered = Some(Pick::of(*how));
            }
            if response.hovered() {
                under_pointer = Some(detail);
            }
            if checked {
                selected = Some(detail);
            }
        }
    };
    match layout {
        Layout::TwoLines => entries(ui, 0, moves),
        Layout::Columns { rows, widths } => {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_1;
                for ((index, column), width) in moves.chunks(*rows).enumerate().zip(widths) {
                    ui.vertical(|ui| {
                        ui.set_width(*width);
                        entries(ui, index * rows, column);
                    });
                }
            });
        }
    }
    picked.detail = under_pointer.or(selected).filter(|_| one_line);
    picked
}

/// The height of an entry with its name and second line laid out: at
/// least `control`, the height of a control.
fn entry_height(control: f32, name: &Galley, detail: Option<&Arc<Galley>>) -> f32 {
    control.max(name.size().y + detail.map_or(0.0, |detail| detail.size().y) + 2.0 * theme::SPACE_1)
}

/// The name of an entry in `ink`, and its second line, laid out `width`
/// points wide.
fn galleys(ui: &Ui, width: f32, name: &str, detail: Option<&str>, ink: Color32) -> (Arc<Galley>, Option<Arc<Galley>>) {
    let layout = |text: &str, size: f32, colour| {
        ui.ctx().fonts_mut(|fonts| fonts.layout(text.to_owned(), FontId::proportional(size), colour, width))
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
    let width = ui.available_width() - TEXT_INDENT - theme::SPACE_1;
    let (name, detail) = galleys(ui, width, name, detail, ink);
    let lines = name.size().y + detail.as_ref().map_or(0.0, |detail| detail.size().y);
    let height = entry_height(widgets::metrics(ui).control_height, &name, detail.as_ref());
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
    let text_left = rect.left() + TEXT_INDENT;
    let name_height = name.size().y;
    painter.galley(Pos2::new(text_left, top), name, ink);
    if let Some(detail) = detail {
        painter.galley(Pos2::new(text_left, top + name_height), detail, theme::PENCIL);
    }
    registry::record(ui, id, &response, enabled);
    response
}
