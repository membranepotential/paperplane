//! The grid: every plane as a card, grouped by kind.

use egui::{Key, Rect, Ui, Vec2};
use paper_fold::{BuildError, PlaneKind};

use super::text::{self, Problem};
use super::{Entry, Look, Viewpoint, look_scene};
use crate::pictures::Slot;
use crate::plane::Origin;
use crate::screen::GalleryFrame;
use crate::ui::registry::TestId;
use crate::ui::{text as shell_text, theme, widgets};

/// The space between two cards.
const GAP: f32 = theme::SPACE_3;

/// The groups of the grid, in order: darts, gliders, then the blank sheet.
/// A group without planes is left out.
fn groups(planes: &[Entry]) -> Vec<(&'static str, Vec<&Entry>)> {
    let of_kind = |kind: PlaneKind| match kind {
        PlaneKind::Dart => 0,
        PlaneKind::Glider => 1,
    };
    let group = |entry: &Entry| match entry.origin {
        Origin::Preset(preset) => of_kind(preset.kind()),
        Origin::BlankSheet => 2,
    };
    let headings = [text::kind_heading(PlaneKind::Dart), text::kind_heading(PlaneKind::Glider), text::START_FRESH];
    headings
        .into_iter()
        .enumerate()
        .map(|(index, heading)| (heading, planes.iter().filter(|entry| group(entry) == index).collect::<Vec<_>>()))
        .filter(|(_, planes)| !planes.is_empty())
        .collect()
}

/// The rows of the grid: each card with the heading above it, if it is the
/// first card of its group. A group starts a new row unless it fits whole
/// beside the group before it, so short groups share a row.
fn rows<'a>(groups: &[(&'static str, Vec<&'a Entry>)], columns: usize) -> Vec<Vec<(Option<&'static str>, &'a Entry)>> {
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

/// Draws the grid. Returns the plane the player opened.
pub(super) fn show(
    ui: &mut Ui,
    frame: &GalleryFrame<'_>,
    planes: &[Entry],
    focus: &mut Option<Origin>,
    current: Option<Origin>,
) -> Option<Origin> {
    let area = frame.area.shrink(theme::SPACE_3);
    let mut opened = None;
    let mut cards: Vec<(Origin, Rect)> = Vec::new();
    widgets::panel_body(ui, "gallery", area, |ui| {
        widgets::panel_title(ui, text::TITLE);
        widgets::note(ui, text::INVITE);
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
                        let (clicked, rect) = card(ui, frame, entry, card_width, current, *focus);
                        cards.push((entry.origin, rect));
                        if clicked {
                            *focus = Some(entry.origin);
                            opened = Some(entry.origin);
                        }
                    });
                }
            });
        }
    });
    let keys = ui.input(|input| Keys {
        left: input.key_pressed(Key::ArrowLeft),
        right: input.key_pressed(Key::ArrowRight),
        up: input.key_pressed(Key::ArrowUp),
        down: input.key_pressed(Key::ArrowDown),
        enter: input.key_pressed(Key::Enter),
    });
    if let Some(moved) = keys.moved(&cards, *focus) {
        *focus = Some(moved);
    }
    if keys.enter {
        opened = opened.or(*focus);
    }
    opened
}

/// The card of one plane. Returns whether it was clicked, and where it is.
fn card(
    ui: &mut Ui,
    frame: &GalleryFrame<'_>,
    entry: &Entry,
    width: f32,
    current: Option<Origin>,
    focus: Option<Origin>,
) -> (bool, Rect) {
    let size = Vec2::new(width, theme::PLANE_CARD_PICTURE);
    let scene = look_scene(entry, Look::Shaped(Viewpoint::ThreeQuarter), f64::from(width / size.y));
    let picture = frame.pictures.get(Slot::Card(entry.origin), size, scene);
    let kind = shell_text::origin_kind(entry.origin);
    let (facts, description) = match entry.plane.flight_ready() {
        Ok(_) => {
            let (folds, _) = entry.step_counts();
            let facts = text::card_facts(kind, folds, entry.plane.program().paper.mass());
            (facts, shell_text::origin_description(entry.origin).to_owned())
        }
        Err(error) => {
            let problem = match error {
                BuildError::Fold(_) => Problem::Fold,
                BuildError::Shape(_) => Problem::Shape,
            };
            (text::card_problem(kind, problem), shell_text::throw_blocked(error))
        }
    };
    let id = TestId::prefixed("plane", entry.origin.id());
    let name = shell_text::origin_name(entry.origin);
    let response = ui
        .allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_max_width(width);
            widgets::plane_card(ui, id, picture, name, Some(&facts), Some(&description), current == Some(entry.origin))
        })
        .inner;
    if focus == Some(entry.origin) {
        // The focus ring of D18 shows where the arrow keys stand.
        if !response.has_focus() {
            response.request_focus();
            response.scroll_to_me(None);
        }
    }
    (response.clicked(), response.rect)
}

/// The keys of the grid pressed in a frame.
#[derive(Debug, Clone, Copy, Default)]
struct Keys {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    enter: bool,
}

impl Keys {
    /// Where an arrow key moves the focus among `cards`, in the order they
    /// are drawn: left and right to the card before or after, up and down
    /// to the nearest card of the row above or below. The first arrow key
    /// puts the focus on the first card.
    fn moved(self, cards: &[(Origin, Rect)], focus: Option<Origin>) -> Option<Origin> {
        if !(self.left || self.right || self.up || self.down) {
            return None;
        }
        let Some(at) = focus.and_then(|focus| cards.iter().position(|(origin, _)| *origin == focus)) else {
            return cards.first().map(|(origin, _)| *origin);
        };
        let here = cards[at].1;
        let target = if self.right {
            cards.get(at + 1)
        } else if self.left {
            at.checked_sub(1).and_then(|before| cards.get(before))
        } else {
            let row_below = |rect: &Rect| rect.top() > here.bottom() - 1.0;
            let row_above = |rect: &Rect| rect.bottom() < here.top() + 1.0;
            let candidates = cards.iter().filter(|(_, rect)| if self.down { row_below(rect) } else { row_above(rect) });
            // The nearest row first, then the card nearest across.
            candidates.min_by(|(_, a), (_, b)| {
                // Cards of a row share their top, give or take a rounding;
                // their heights differ.
                let distance =
                    |rect: &Rect| ((rect.top() - here.top()).abs().round(), (rect.center().x - here.center().x).abs());
                distance(a).partial_cmp(&distance(b)).unwrap_or(std::cmp::Ordering::Equal)
            })
        };
        target.map(|(origin, _)| *origin)
    }
}
