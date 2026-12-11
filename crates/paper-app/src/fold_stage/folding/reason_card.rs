//! The card beside the paper that says why a line is refused, and where
//! it goes.

use egui::{Pos2, Ui};
use paper_geom::DVec2;

use super::scene::{Table, across};
use crate::fold_stage::bench;
use crate::fold_stage::propose::Refusal;
use crate::screen::ViewInput;
use crate::ui::theme;
use crate::ui::widgets::{self, Tone};

/// The width of the card that says why a line is refused, in points, the
/// height its longest reason needs, and its distance from the paper.
const REASON_WIDTH: f32 = 240.0;
const REASON_HEIGHT: f32 = 120.0;
const REASON_GAP: f32 = 20.0;

/// Why a line is refused, in a card beside the paper, near the place the
/// engine names: the hint line holds one line, and a phone shows only the
/// start of it.
pub(super) fn reason_card(
    ui: &mut Ui,
    view: &ViewInput,
    table: &Table<'_>,
    reason: &str,
    refusal: &Refusal,
    room: Room,
) {
    let middle = |from: DVec2, to: DVec2| (from + to) / 2.0;
    let on_line = refusal.line.as_ref().and_then(|line| across(table, line)).map(|(from, to)| middle(from, to));
    let place = match refusal.at {
        Some(paper_fold::Mark::Point(at)) => Some(at),
        Some(paper_fold::Mark::Segment(from, to)) => Some(middle(from, to)),
        None => on_line,
    };
    let place = place.and_then(|place| table.to_window(view, place)).unwrap_or(view.rect.center());
    let (min, max) = bench::extent(table.packet);
    let corners = [min, DVec2::new(max.x, min.y), max, DVec2::new(min.x, max.y)];
    let corners: Vec<Pos2> = corners.into_iter().filter_map(|corner| table.to_window(view, corner)).collect();
    let paper = if corners.is_empty() {
        egui::Rect::from_center_size(place, egui::Vec2::ZERO)
    } else {
        egui::Rect::from_points(&corners)
    };
    if let Some((within, anchor)) = reason_place(view.rect, paper, place, room) {
        widgets::overlay_of_width(ui, "fold-refusal", within, anchor, REASON_WIDTH, |ui| {
            widgets::verdict(ui, reason, Tone::Problem);
        });
    }
}

/// A side of the paper, as seen in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Above,
    Below,
    Left,
    Right,
}

/// What the card with a reason does in a view with no room beside the
/// paper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Room {
    /// It stays away: the hint line says the whole reason.
    Needed,
    /// It lies on the paper, at the edge of the view: the hint line is too
    /// short for the reason, and it must be readable somewhere.
    Taken,
}

/// Where the card with the reason of a refusal goes: the frame and the
/// anchor `widgets::overlay` asks for. The card lies beside the `paper`,
/// against the side that has room for it and is nearest to the `place` the
/// reason speaks of. Where no side has room, `room` decides: no card, or a
/// card at the edge of the view on the side that lacks the least.
fn reason_place(view: egui::Rect, paper: egui::Rect, place: Pos2, room: Room) -> Option<(egui::Rect, egui::Align2)> {
    use egui::{Align2, Rangef, Rect};
    let width = (REASON_WIDTH + 2.0 * theme::SPACE_4).min(view.width());
    // The overlay keeps `SPACE_4` free inside its frame.
    let gap = REASON_GAP - theme::SPACE_4;
    // How much a side has beyond what the card needs.
    let spare = |side: Side| match side {
        Side::Above => paper.top() - view.top() - REASON_HEIGHT - REASON_GAP,
        Side::Below => view.bottom() - paper.bottom() - REASON_HEIGHT - REASON_GAP,
        Side::Left => paper.left() - view.left() - REASON_WIDTH - REASON_GAP,
        Side::Right => view.right() - paper.right() - REASON_WIDTH - REASON_GAP,
    };
    let away = |side: Side| match side {
        Side::Above => place.y - paper.top(),
        Side::Below => paper.bottom() - place.y,
        Side::Left => place.x - paper.left(),
        Side::Right => paper.right() - place.x,
    };
    let sides = [Side::Above, Side::Below, Side::Left, Side::Right];
    let left = (place.x - width / 2.0).clamp(view.left(), view.right() - width);
    let columns = Rangef::new(left, left + width);
    let beside = sides.into_iter().filter(|&side| spare(side) >= 0.0).min_by(|&a, &b| away(a).total_cmp(&away(b)));
    if let Some(side) = beside {
        return Some(match side {
            Side::Above => (Rect::from_x_y_ranges(columns, view.top()..=paper.top() - gap), Align2::CENTER_BOTTOM),
            Side::Below => (Rect::from_x_y_ranges(columns, paper.bottom() + gap..=view.bottom()), Align2::CENTER_TOP),
            Side::Left => {
                let columns = paper.left() - gap - width..=paper.left() - gap;
                (Rect::from_x_y_ranges(columns, view.y_range()), Align2::RIGHT_CENTER)
            }
            Side::Right => {
                let columns = paper.right() + gap..=paper.right() + gap + width;
                (Rect::from_x_y_ranges(columns, view.y_range()), Align2::LEFT_CENTER)
            }
        });
    }
    if room == Room::Needed {
        return None;
    }
    // No side has room: the card lies at the edge of the view where it
    // hides the least of the paper.
    let at_edge = |side: Side| match side {
        Side::Above => (Rect::from_x_y_ranges(columns, view.y_range()), Align2::CENTER_TOP),
        Side::Below => (Rect::from_x_y_ranges(columns, view.y_range()), Align2::CENTER_BOTTOM),
        Side::Left => (Rect::from_x_y_ranges(view.left()..=view.left() + width, view.y_range()), Align2::LEFT_CENTER),
        Side::Right => {
            (Rect::from_x_y_ranges(view.right() - width..=view.right(), view.y_range()), Align2::RIGHT_CENTER)
        }
    };
    let hidden = |side: Side| {
        let (within, anchor) = at_edge(side);
        let size = egui::vec2(width - 2.0 * theme::SPACE_4, REASON_HEIGHT);
        let card = anchor.align_size_within_rect(size, within.shrink(theme::SPACE_4)).intersect(paper);
        if card.is_positive() { card.area() } else { 0.0 }
    };
    let least = sides.into_iter().min_by(|&a, &b| hidden(a).total_cmp(&hidden(b)))?;
    Some(at_edge(least))
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2};

    use super::*;

    /// The card goes to the side of the paper nearest to the place where
    /// it has room. A view with no room has a card only if the reason must
    /// show there, and then at the edge of the view.
    #[test]
    fn the_reason_lies_beside_the_paper_where_the_view_has_room() {
        let view = Rect::from_min_max(pos2(0.0, 0.0), pos2(600.0, 700.0));
        let paper = Rect::from_min_max(pos2(200.0, 200.0), pos2(400.0, 500.0));
        let (above, anchor) = reason_place(view, paper, pos2(300.0, 210.0), Room::Needed).expect("room above");
        assert_eq!(anchor, egui::Align2::CENTER_BOTTOM);
        assert!(above.bottom() < paper.top() && above.center().x == 300.0, "{above:?}");
        let (below, anchor) = reason_place(view, paper, pos2(390.0, 490.0), Room::Needed).expect("room below");
        assert_eq!(anchor, egui::Align2::CENTER_TOP);
        assert!(below.top() > paper.bottom() && view.contains_rect(below), "{below:?}");

        let tall = Rect::from_min_max(pos2(200.0, 20.0), pos2(400.0, 680.0));
        let wide = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 700.0));
        let (right, anchor) = reason_place(wide, tall, pos2(390.0, 300.0), Room::Needed).expect("room on the right");
        assert_eq!(anchor, egui::Align2::LEFT_CENTER);
        assert!(right.left() > tall.right(), "{right:?}");

        assert_eq!(reason_place(view, tall, pos2(300.0, 300.0), Room::Needed), None, "no side has room");
        let (taken, _) = reason_place(view, tall, pos2(300.0, 300.0), Room::Taken).expect("it must show");
        assert!(view.contains_rect(taken), "{taken:?}");
    }
}
