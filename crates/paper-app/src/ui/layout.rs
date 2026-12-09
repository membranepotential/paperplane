//! Where everything goes on the screen (D18 "Layout"). A pure function of the
//! window, so it is tested without drawing anything.
//!
//! - Wide (720 points and more): top bar, a panel on each side, the 3D view
//!   between them, the tool row and hint line at the bottom.
//! - Narrow, upright (a phone held upright): the 3D view fills the window,
//!   the tool row sits at the bottom with the hint line above it, and the
//!   side panels become one sheet pulled up from the bottom.
//! - Narrow, on its side (a small phone held sideways): the same sheet hangs
//!   from the top bar at the right edge and opens downward, so the 3D view
//!   keeps the full height beside it.
//!
//! The hint line keeps its own row in every layout: beside the tools it
//! would cut off the last tool in a phone held sideways.
//!
//! All rectangles are in points of the whole window, the same coordinates
//! egui and the renderer use. The safe-area insets (notches, rounded
//! corners, browser bars) come from egui's input, their one source: bars
//! reach the window's edges and keep their content inside the insets.

use egui::epaint::MarginF32;
use egui::{Pos2, Rect, Vec2};

use crate::ui::theme::{self, Metrics};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Wide,
    Narrow,
}

/// The places a screen fills with panels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Panels {
    Sides { left: Rect, right: Rect },
    Sheet(Sheet),
}

/// Which way the sheet of the narrow layout opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pull {
    /// It stands on the bottom bar and is pulled up.
    Up,
    /// It hangs from the top bar and is pulled down.
    Down,
}

/// The sheet of the narrow layout that holds the panels as tabs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    /// The whole sheet: grip, tabs and body.
    pub rect: Rect,
    /// The strip with the grip bar.
    pub grip: Rect,
    pub tabs: Rect,
    /// The content of the open tab. `None` while the sheet is closed.
    pub body: Option<Rect>,
    pub pull: Pull,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub form: Form,
    pub metrics: Metrics,
    /// The whole window.
    pub screen: Rect,
    pub top_bar: Rect,
    /// The three-step control inside the top bar.
    pub steps: Rect,
    /// The plane button in the top bar.
    pub menu: Rect,
    /// The open screen's own controls in the top bar, such as undo and redo.
    /// Empty if the screen asked for none.
    pub slot: Rect,
    /// Everything below the top bar, inside the safe area: what the plane
    /// gallery fills.
    pub content: Rect,
    /// The free part of the screen the camera frames its object in: no
    /// panel, bar or safe-area inset covers it.
    pub view: Rect,
    pub panels: Panels,
    /// The strip at the bottom that holds tool row and hint line.
    pub bottom_bar: Rect,
    pub tool_row: Rect,
    pub hint: Rect,
}

impl Layout {
    /// The layout of a window of `screen` points with `safe` insets.
    /// `sheet_open` runs from 0 (closed) to 1 (open) while the sheet moves.
    /// `slot_buttons` is how many buttons the open screen puts into the top
    /// bar.
    pub fn new(screen: Rect, safe: MarginF32, metrics: Metrics, sheet_open: f32, slot_buttons: usize) -> Layout {
        let inner = Rect::from_min_max(
            screen.min + Vec2::new(safe.left, safe.top),
            screen.max - Vec2::new(safe.right, safe.bottom),
        );
        let form = if screen.width() < theme::NARROW_BELOW { Form::Narrow } else { Form::Wide };
        let bar = metrics.bar_height();
        let gap = theme::SPACE_2;

        // The bars reach the window's edges; their content stays in the safe area.
        let top_bar = Rect::from_min_max(screen.min, Pos2::new(screen.max.x, inner.top() + bar));
        let top_content = Rect::from_min_max(
            Pos2::new(inner.left() + theme::SPACE_3, inner.top()),
            Pos2::new(inner.right() - theme::SPACE_3, inner.top() + bar),
        )
        .shrink2(Vec2::new(0.0, theme::SPACE_2));
        let content = Rect::from_min_max(Pos2::new(inner.left(), top_bar.bottom()), inner.max);

        let bottom_height = bar + theme::HINT_HEIGHT;
        let bottom_bar = Rect::from_min_max(Pos2::new(screen.min.x, inner.bottom() - bottom_height), screen.max);
        let bottom_content = Rect::from_min_max(
            Pos2::new(inner.left() + theme::SPACE_3, bottom_bar.top()),
            Pos2::new(inner.right() - theme::SPACE_3, inner.bottom()),
        );
        let hint_bottom = bottom_content.top() + theme::HINT_HEIGHT + theme::SPACE_1;
        let tool_row = Rect::from_min_max(Pos2::new(bottom_content.left(), hint_bottom), bottom_content.max)
            .shrink2(Vec2::new(0.0, theme::SPACE_1));
        let hint = Rect::from_min_max(
            Pos2::new(bottom_content.left(), bottom_content.top() + theme::SPACE_1),
            Pos2::new(bottom_content.right(), hint_bottom),
        );

        let slot_width = match slot_buttons {
            0 => 0.0,
            n => n as f32 * metrics.control_height + (n - 1) as f32 * theme::SPACE_1,
        };
        let slot_gap = if slot_buttons == 0 { 0.0 } else { gap };
        let (steps, menu, slot) = match form {
            // Title, steps in the middle, then the plane button and the slot
            // at the right end, as D18 draws them.
            Form::Wide => {
                let width = theme::STEPS_WIDTH.min(top_content.width() / 2.0);
                let steps = Rect::from_center_size(top_content.center(), Vec2::new(width, metrics.control_height));
                let slot =
                    Rect::from_min_max(Pos2::new(top_content.right() - slot_width, top_content.top()), top_content.max);
                let menu = Rect::from_min_max(
                    Pos2::new(steps.right() + gap, top_content.top()),
                    Pos2::new(slot.left() - slot_gap, top_content.bottom()),
                );
                (steps, menu, slot)
            }
            // Steps, then the slot, then the plane button in the corner,
            // where it stays whatever the screen puts into the slot.
            Form::Narrow => {
                let menu_width = metrics.control_height;
                let menu =
                    Rect::from_min_max(Pos2::new(top_content.right() - menu_width, top_content.top()), top_content.max);
                let slot = Rect::from_min_max(
                    Pos2::new(menu.left() - slot_gap - slot_width, top_content.top()),
                    Pos2::new(menu.left() - slot_gap, top_content.bottom()),
                );
                let steps = Rect::from_min_max(top_content.min, Pos2::new(slot.left() - gap, top_content.bottom()));
                (steps, menu, slot)
            }
        };

        let (panels, view) = match form {
            Form::Wide => {
                let free = inner.width() - theme::VIEW_MIN_WIDTH;
                let width = (free / 2.0).clamp(theme::SIDE_PANEL_MIN_WIDTH, theme::SIDE_PANEL_WIDTH);
                let top = top_bar.bottom() + gap;
                let bottom = bottom_bar.top() - gap;
                let left = Rect::from_min_max(
                    Pos2::new(inner.left() + gap, top),
                    Pos2::new(inner.left() + gap + width, bottom),
                );
                let right = Rect::from_min_max(
                    Pos2::new(inner.right() - gap - width, top),
                    Pos2::new(inner.right() - gap, bottom),
                );
                let view = Rect::from_min_max(
                    Pos2::new(left.right(), top_bar.bottom()),
                    Pos2::new(right.left(), bottom_bar.top()),
                );
                (Panels::Sides { left, right }, view)
            }
            Form::Narrow => {
                let closed = theme::SHEET_GRIP_STRIP + metrics.control_height;
                let room = (bottom_bar.top() - top_bar.bottom()).max(closed);
                let on_its_side = screen.width() > screen.height();
                let open = if on_its_side { room } else { (screen.height() * theme::SHEET_OPEN_FRACTION).min(room) };
                let height = closed + (open.max(closed) - closed) * sheet_open.clamp(0.0, 1.0);
                let (rect, view, pull) = if on_its_side {
                    let width = (screen.width() * theme::SIDE_SHEET_FRACTION)
                        .clamp(theme::SIDE_PANEL_MIN_WIDTH, theme::SIDE_SHEET_MAX_WIDTH)
                        + safe.right;
                    let left = screen.max.x - width;
                    let rect = Rect::from_min_size(Pos2::new(left, top_bar.bottom()), Vec2::new(width, height));
                    // The view never changes with the sheet, so the picture
                    // does not jump when the sheet opens.
                    let view = Rect::from_min_max(
                        Pos2::new(inner.left(), top_bar.bottom()),
                        Pos2::new(left, bottom_bar.top()),
                    );
                    (rect, view, Pull::Down)
                } else {
                    let rect = Rect::from_min_max(
                        Pos2::new(screen.min.x, bottom_bar.top() - height),
                        Pos2::new(screen.max.x, bottom_bar.top()),
                    );
                    let view = Rect::from_min_max(
                        Pos2::new(inner.left(), top_bar.bottom()),
                        Pos2::new(inner.right(), rect.top()),
                    );
                    (rect, view, Pull::Up)
                };
                let content_x = (rect.left().max(inner.left()) + theme::SPACE_3)
                    ..=(rect.right().min(inner.right()) - theme::SPACE_3);
                // The grip is at the edge the sheet is pulled by: on top of
                // a sheet that opens upward, below one that opens downward.
                let (grip_top, tabs_top) = match pull {
                    Pull::Up => (rect.top(), rect.top() + theme::SHEET_GRIP_STRIP),
                    Pull::Down => (rect.bottom() - theme::SHEET_GRIP_STRIP, rect.top()),
                };
                let grip = Rect::from_min_max(
                    Pos2::new(*content_x.start(), grip_top),
                    Pos2::new(*content_x.end(), grip_top + theme::SHEET_GRIP_STRIP),
                );
                let tabs = Rect::from_min_max(
                    Pos2::new(*content_x.start(), tabs_top),
                    Pos2::new(*content_x.end(), tabs_top + metrics.control_height),
                );
                let (body_top, body_bottom) = match pull {
                    Pull::Up => (tabs.bottom() + theme::SPACE_1, rect.bottom()),
                    Pull::Down => (tabs.bottom() + theme::SPACE_1, grip.top()),
                };
                let body = (sheet_open > 0.0 && body_bottom - body_top > theme::SPACE_2).then(|| {
                    Rect::from_min_max(
                        Pos2::new(*content_x.start(), body_top),
                        Pos2::new(*content_x.end(), body_bottom),
                    )
                });
                (Panels::Sheet(Sheet { rect, grip, tabs, body, pull }), view)
            }
        };

        Layout { form, metrics, screen, top_bar, steps, menu, slot, content, view, panels, bottom_bar, tool_row, hint }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(width: f32, height: f32, touch: bool, sheet_open: f32) -> Layout {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
        Layout::new(screen, MarginF32::ZERO, Metrics::new(touch), sheet_open, 0)
    }

    fn sheet(layout: &Layout) -> Sheet {
        let Panels::Sheet(sheet) = layout.panels else { panic!("narrow layouts have a sheet") };
        sheet
    }

    #[test]
    fn the_layout_switches_to_narrow_below_720_points() {
        assert_eq!(layout(719.0, 900.0, false, 0.0).form, Form::Narrow);
        assert_eq!(layout(720.0, 900.0, false, 0.0).form, Form::Wide);
    }

    #[test]
    fn side_panels_never_cover_the_view() {
        for (width, height) in [(1280.0, 800.0), (1920.0, 1080.0), (800.0, 600.0), (844.0, 390.0), (720.0, 480.0)] {
            let layout = layout(width, height, false, 0.0);
            let Panels::Sides { left, right } = layout.panels else { panic!("wide at {width}") };
            assert!(!left.intersects(layout.view) || left.right() <= layout.view.left(), "{width}x{height}");
            assert!(right.left() >= layout.view.right(), "{width}x{height}");
            assert!(layout.view.width() > 0.0 && layout.view.height() > 0.0, "{width}x{height}");
            assert!(layout.top_bar.bottom() <= layout.view.top() && layout.view.bottom() <= layout.bottom_bar.top());
        }
    }

    #[test]
    fn the_sheet_opens_upward_and_shrinks_the_view() {
        let closed = layout(390.0, 844.0, true, 0.0);
        let open = layout(390.0, 844.0, true, 1.0);
        let (closed_sheet, open_sheet) = (sheet(&closed), sheet(&open));
        assert_eq!(open_sheet.pull, Pull::Up);
        assert!(closed_sheet.body.is_none());
        let body = open_sheet.body.expect("an open sheet shows its body");
        assert!(body.height() > 300.0);
        assert_eq!(open_sheet.rect.bottom(), closed_sheet.rect.bottom(), "the sheet stands on the bottom bar");
        assert!(open.view.height() < closed.view.height());
        assert!(open_sheet.rect.top() >= open.top_bar.bottom());
    }

    #[test]
    fn touch_layouts_give_controls_44_points() {
        let layout = layout(390.0, 844.0, true, 0.0);
        assert!(layout.steps.height() >= 44.0 && layout.menu.height() >= 44.0 && layout.tool_row.height() >= 44.0);
    }

    #[test]
    fn safe_insets_move_content_but_not_the_bars() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(390.0, 844.0));
        let safe = MarginF32 { left: 0.0, right: 0.0, top: 47.0, bottom: 34.0 };
        let layout = Layout::new(screen, safe, Metrics::new(true), 0.0, 0);
        assert_eq!(layout.screen, screen, "the layout speaks of the whole window");
        assert_eq!(layout.top_bar.top(), 0.0);
        assert!(layout.steps.top() >= 47.0);
        assert_eq!(layout.bottom_bar.bottom(), 844.0);
        assert!(layout.tool_row.bottom() <= 844.0 - 34.0);
        assert!(layout.content.top() >= layout.top_bar.bottom() && layout.content.bottom() <= 844.0 - 34.0);
    }

    #[test]
    fn a_phone_on_its_side_keeps_a_usable_view() {
        let layout = layout(844.0, 390.0, true, 0.0);
        assert_eq!(layout.form, Form::Wide);
        assert!(layout.hint.bottom() <= layout.tool_row.top(), "the hint has its own row");
        assert!(layout.view.height() > 200.0);
    }

    /// A small phone held sideways is narrower than 720 points. Its sheet
    /// opens beside the view, not over it.
    #[test]
    fn a_small_phone_on_its_side_opens_the_sheet_beside_the_view() {
        for (width, height) in [(667.0, 375.0), (568.0, 320.0)] {
            let closed = layout(width, height, true, 0.0);
            let open = layout(width, height, true, 1.0);
            assert_eq!(open.form, Form::Narrow);
            let (closed_sheet, open_sheet) = (sheet(&closed), sheet(&open));
            assert_eq!(open_sheet.pull, Pull::Down);
            assert_eq!(open.view, closed.view, "opening the sheet does not move the picture");
            assert!(open.view.width() >= width * 0.5 && open.view.height() >= 170.0, "{width}: {:?}", open.view);
            assert!(open_sheet.rect.left() >= open.view.right(), "the sheet stands beside the view");
            let body = open_sheet.body.expect("an open sheet shows its body");
            assert!(body.height() >= 80.0 && body.width() >= 180.0, "{width}: {body:?}");
            assert!(closed_sheet.body.is_none());
            assert_eq!(closed_sheet.rect.top(), closed.top_bar.bottom(), "the sheet hangs from the top bar");
            assert!(open_sheet.rect.bottom() <= open.bottom_bar.top());
        }
    }

    #[test]
    fn the_top_bar_makes_room_for_a_screens_buttons() {
        for (width, touch) in [(1280.0, false), (390.0, true), (320.0, true)] {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 700.0));
            let metrics = Metrics::new(touch);
            let none = Layout::new(screen, MarginF32::ZERO, metrics, 0.0, 0);
            let two = Layout::new(screen, MarginF32::ZERO, metrics, 0.0, 2);
            assert_eq!(none.slot.width(), 0.0);
            assert!(two.slot.width() >= 2.0 * metrics.control_height, "{width}");
            for other in [two.steps, two.menu] {
                assert!(!other.intersects(two.slot.shrink(0.5)), "{width}: {other:?} and {:?}", two.slot);
            }
            assert!(two.steps.width() >= 120.0 && two.menu.width() >= metrics.control_height, "{width}");
            assert!(two.slot.right() <= two.top_bar.right());
        }
    }
}
