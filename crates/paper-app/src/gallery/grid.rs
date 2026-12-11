//! The grid: every plane as a card, grouped by kind, and the shelf of the
//! player's saved planes.

use egui::{EventFilter, Id, Key, Rect, Ui, Vec2};
use paper_fold::{BuildError, PlaneKind};

use super::text::{self, Problem};
use super::{Entry, Focus, Item, Look, Viewpoint, look_scene};
use crate::plane::Origin;
use crate::screen::GalleryFrame;
use crate::ui::registry::TestId;
use crate::ui::{text as shell_text, theme, widgets};

/// The space between two cards.
const GAP: f32 = theme::SPACE_3;

/// What the player did in the grid in this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Stay,
    /// Opened the page of a plane.
    Page(Item),
    OpenFile,
    Quit,
}

/// The groups of the grid, in order: the blank sheet, the saved planes,
/// darts, gliders. The blank sheet is where a player's own plane starts and
/// the saved planes are the player's own, so they come first and are in
/// view however many planes the other groups hold. A group without planes
/// is left out.
pub(super) fn groups<'a>(planes: &[&'a Entry]) -> Vec<(&'static str, Vec<&'a Entry>)> {
    let group = |entry: &Entry| match entry.item {
        Item::Gallery(Origin::BlankSheet) => 0,
        Item::Shelf(_) => 1,
        Item::Gallery(Origin::Preset(preset)) => match preset.kind() {
            PlaneKind::Dart => 2,
            PlaneKind::Glider => 3,
        },
    };
    let headings = [
        text::START_FRESH,
        text::MY_PLANES,
        text::kind_heading(PlaneKind::Dart),
        text::kind_heading(PlaneKind::Glider),
    ];
    headings
        .into_iter()
        .enumerate()
        .map(|(index, heading)| {
            (heading, planes.iter().copied().filter(|entry| group(entry) == index).collect::<Vec<_>>())
        })
        .filter(|(_, planes)| !planes.is_empty())
        .collect()
}

/// The rows of the grid: each card with the heading above it, if it is the
/// first card of its group. A group starts a new row unless it fits whole
/// beside the group before it, so short groups share a row. A group with
/// more cards than a row holds goes on in the next row, as often as needed.
pub(super) fn rows<'a>(
    groups: &[(&'static str, Vec<&'a Entry>)],
    columns: usize,
) -> Vec<Vec<(Option<&'static str>, &'a Entry)>> {
    let mut rows: Vec<Vec<(Option<&'static str>, &'a Entry)>> = Vec::new();
    for (heading, group) in groups {
        let room = rows.last().map_or(0, |row| columns - row.len());
        if room < group.len() {
            rows.push(Vec::new());
        }
        for (index, &entry) in group.iter().enumerate() {
            if rows.last().is_none_or(|row| row.len() == columns) {
                rows.push(Vec::new());
            }
            let heading = (index == 0).then_some(*heading);
            rows.last_mut().expect("pushed above").push((heading, entry));
        }
    }
    rows
}

/// Draws the grid. The saved planes among `planes` have a group of their
/// own, and "Open a file" adds one from a file. "Quit Paperplane" stands
/// beside it where the program can end itself.
pub(super) fn show(
    ui: &mut Ui,
    frame: &GalleryFrame<'_>,
    planes: &[&Entry],
    focus: &mut Focus,
    current: Option<Item>,
) -> Action {
    let area = frame.area.shrink(theme::SPACE_3);
    let mut action = Action::Stay;
    let mut cards: Vec<Card> = Vec::new();
    widgets::panel_body(ui, "gallery", area, |ui| {
        widgets::panel_title(ui, text::TITLE);
        widgets::note(ui, text::INVITE);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_3;
            let open_file = TestId::new("gallery-open-file");
            if widgets::tool_button(ui, open_file, text::OPEN_FILE, false, true).clicked() {
                action = Action::OpenFile;
            }
            if frame.quit && widgets::tool_button(ui, TestId::new("gallery-quit"), text::QUIT, false, true).clicked() {
                action = Action::Quit;
            }
            if !planes.iter().any(|entry| matches!(entry.item, Item::Shelf(_))) {
                widgets::note(ui, text::SHELF_EMPTY);
            }
        });
        let width = ui.available_width();
        // As many columns as cards of full width need, each card a little
        // narrower to fill the row: two on a phone, six on a desktop.
        let columns = ((width + GAP) / (theme::PLANE_CARD_WIDTH + GAP)).ceil().max(1.0);
        let card_width = ((width - (columns - 1.0) * GAP) / columns).floor();
        let heading_height = ui.text_style_height(&egui::TextStyle::Body);
        for row in rows(&groups(planes), columns as usize) {
            let headed = row.iter().any(|(heading, _)| heading.is_some());
            ui.add_space(if headed { theme::SPACE_3 } else { theme::SPACE_1 });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (heading, entry) in row {
                    ui.vertical(|ui| {
                        ui.set_width(card_width);
                        if headed {
                            // Every card of the row keeps the room of a
                            // heading, so the cards stand level.
                            let size = Vec2::new(card_width, heading_height);
                            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                            if let Some(heading) = heading {
                                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                                    widgets::note(ui, heading)
                                });
                            }
                        }
                        let response = card(ui, frame, entry, card_width, current, focus);
                        cards.push(Card { item: entry.item, rect: response.rect, id: response.id });
                        // Enter and Space click the card that has the focus.
                        if response.clicked() {
                            *focus = Focus::At(entry.item);
                            action = Action::Page(entry.item);
                        }
                    });
                }
            });
        }
    });
    // The arrow keys are the cards' while one of them has the keyboard
    // focus, or nothing has it. With the focus on another control, such as
    // the step control, they are that control's.
    let focused = ui.memory(|memory| memory.focused());
    let keys_are_the_cards = focused.is_none_or(|focused| cards.iter().any(|card| card.id == focused));
    let keys = ui.input(|input| Keys {
        left: input.key_pressed(Key::ArrowLeft),
        right: input.key_pressed(Key::ArrowRight),
        up: input.key_pressed(Key::ArrowUp),
        down: input.key_pressed(Key::ArrowDown),
    });
    if let Some(moved) = keys.moved(&cards, focus.card()).filter(|_| keys_are_the_cards) {
        *focus = Focus::MoveTo(moved);
    }
    action
}

/// A card as drawn in this frame.
#[derive(Debug, Clone, Copy)]
struct Card {
    item: Item,
    rect: Rect,
    /// The id of its widget: what egui's keyboard focus names.
    id: Id,
}

/// The card of one plane.
fn card(
    ui: &mut Ui,
    frame: &GalleryFrame<'_>,
    entry: &Entry,
    width: f32,
    current: Option<Item>,
    focus: &mut Focus,
) -> egui::Response {
    let size = Vec2::new(width, theme::PLANE_CARD_PICTURE);
    let scene = look_scene(entry, Look::Shaped(Viewpoint::ThreeQuarter), f64::from(width / size.y));
    let picture = entry.card_picture(frame, size, scene);
    let kind = entry.kind();
    let (facts, description) = match entry.plane.flight_ready() {
        Ok(_) => {
            let (folds, _) = entry.step_counts();
            let facts = text::card_facts(kind, folds, entry.plane.program().paper.mass());
            (facts, entry.description().to_owned())
        }
        Err(error) => {
            let problem = match error {
                BuildError::Fold(_) => Problem::Fold,
                BuildError::Shape(_) => Problem::Shape,
            };
            (text::card_problem(kind, problem), shell_text::throw_blocked(error, shell_text::position_number))
        }
    };
    let current = current == Some(entry.item);
    let response = ui
        .allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_max_width(width);
            widgets::plane_card(
                ui,
                entry.item.test_id(),
                picture,
                &entry.name,
                Some(&facts),
                Some(&description),
                current,
            )
        })
        .inner;
    match *focus {
        // The focus ring of D18 shows where the arrow keys stand. The card
        // asks for the focus once; holding it every frame would take it
        // back from the tab key.
        Focus::MoveTo(target) if target == entry.item => {
            response.request_focus();
            response.scroll_to_me(None);
            *focus = Focus::At(target);
        }
        Focus::MoveTo(_) => {}
        // The tab key moved the focus here: the arrow keys go on from it.
        Focus::Nowhere | Focus::At(_) if response.has_focus() => *focus = Focus::At(entry.item),
        Focus::Nowhere | Focus::At(_) => {}
    }
    if response.has_focus() {
        // Egui moves the focus to the nearest control on an arrow key; in
        // the grid the arrow keys follow the order of the cards instead.
        let arrows = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..EventFilter::default() };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, arrows));
    }
    response
}

/// The keys of the grid pressed in a frame.
#[derive(Debug, Clone, Copy, Default)]
struct Keys {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
}

impl Keys {
    /// Where an arrow key moves the focus among `cards`, in the order they
    /// are drawn: left and right to the card before or after, up and down
    /// to the nearest card of the row above or below. The first arrow key
    /// puts the focus on the first card.
    fn moved(self, cards: &[Card], focus: Option<Item>) -> Option<Item> {
        if !(self.left || self.right || self.up || self.down) {
            return None;
        }
        let Some(at) = focus.and_then(|focus| cards.iter().position(|card| card.item == focus)) else {
            return cards.first().map(|card| card.item);
        };
        let here = cards[at].rect;
        let target = if self.right {
            cards.get(at + 1)
        } else if self.left {
            at.checked_sub(1).and_then(|before| cards.get(before))
        } else {
            let row_below = |rect: &Rect| rect.top() > here.bottom() - 1.0;
            let row_above = |rect: &Rect| rect.bottom() < here.top() + 1.0;
            let candidates =
                cards.iter().filter(|card| if self.down { row_below(&card.rect) } else { row_above(&card.rect) });
            // The nearest row first, then the card nearest across.
            candidates.min_by(|a, b| {
                // Cards of a row share their top, give or take a rounding;
                // their heights differ.
                let distance =
                    |rect: &Rect| ((rect.top() - here.top()).abs().round(), (rect.center().x - here.center().x).abs());
                distance(&a.rect).partial_cmp(&distance(&b.rect)).unwrap_or(std::cmp::Ordering::Equal)
            })
        };
        target.map(|card| card.item)
    }
}
