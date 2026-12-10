//! Where everything goes on the screen (D18 "Layout"). A pure function of the
//! window, so it is tested without drawing anything.
//!
//! - Wide (720 points and more wide, 480 and more high): top bar, a panel on
//!   each side, the 3D view between them, the tool row and hint line at the
//!   bottom.
//! - Narrow, upright (a phone held upright): the 3D view fills the window,
//!   the tool row sits at the bottom with the hint line above it, and the
//!   side panels become one sheet pulled up from the bottom.
//! - Narrow, on its side (a phone held sideways, of any width): the same
//!   sheet hangs from the top bar at the right edge and opens downward, so
//!   the 3D view keeps the full height beside it. Closed, it is its row of
//!   tabs, and the picture shows where its body would be.
//!
//! The hint line keeps its own row in every layout: beside the tools it
//! would cut off the last tool in a phone held sideways.
//!
//! A card that floats over the view, such as the result of a flight, is
//! never cut. While one shows, the sheet pulled up from the bottom opens
//! only so far that the view keeps the card's height
//! (`widgets::take_card_height`), and its body scrolls in the rest. On an
//! upright phone of 320 by 480 points with the sheet open the view is
//! otherwise 51 points high, too low for any card with a button.
//!
//! A notice of the shell, such as the warning about a software renderer,
//! has its own strip below the top bar. Everything a screen fills starts
//! below it, so no card of a screen lies under it or over it.
//!
//! All rectangles are in points of the whole window, the same coordinates
//! egui and the renderer use. The safe-area insets (notches, rounded
//! corners, browser bars) come from egui's input, their one source: bars
//! reach the window's edges and keep their content inside the insets.

use egui::epaint::MarginF32;
use egui::{Pos2, Rect, Vec2};

use crate::ui::theme::{self, Metrics};

/// Whether a window has room for a panel on each side of the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// It has: the panels stand beside the view.
    Wide,
    /// It is too narrow or too low: the panels are tabs of one sheet that
    /// the player opens and closes.
    Narrow,
}

impl Form {
    /// The form for a window of `size` points.
    pub fn of(size: Vec2) -> Form {
        if size.x < theme::NARROW_BELOW || size.y < theme::SHORT_BELOW { Form::Narrow } else { Form::Wide }
    }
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
    /// Where the pointer pulls the sheet. With a mouse it is the strip. For
    /// a finger it is as high as a control (D18: 44 points): it reaches out
    /// of the sheet, over the edge the sheet is pulled by, and never into
    /// the tabs, the body or the tool row.
    pub grip_target: Rect,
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
    /// The strip below the top bar for a notice of the shell, from edge to
    /// edge of the window. No height if there is no notice.
    pub notice_bar: Rect,
    /// The notice's text and button inside that strip.
    pub notice: Rect,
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
    /// bar. `notice_height` is how high the notice below the top bar is in a
    /// place [`Layout::notice_width`] wide; 0 without a notice. `card_height`
    /// is how high the view must be for the screen's floating cards, with
    /// their margins; 0 without a card. A sheet pulled up leaves the view
    /// that high where the window has room for it above the closed sheet.
    pub fn new(
        screen: Rect,
        safe: MarginF32,
        metrics: Metrics,
        sheet_open: f32,
        slot_buttons: usize,
        notice_height: f32,
        card_height: f32,
    ) -> Layout {
        let inner = Rect::from_min_max(
            screen.min + Vec2::new(safe.left, safe.top),
            screen.max - Vec2::new(safe.right, safe.bottom),
        );
        let form = Form::of(screen.size());
        let bar = metrics.bar_height();
        let gap = theme::SPACE_2;

        // The bars reach the window's edges; their content stays in the safe area.
        let top_bar = Rect::from_min_max(screen.min, Pos2::new(screen.max.x, inner.top() + bar));
        let top_content = Rect::from_min_max(
            Pos2::new(inner.left() + theme::SPACE_3, inner.top()),
            Pos2::new(inner.right() - theme::SPACE_3, inner.top() + bar),
        )
        .shrink2(Vec2::new(0.0, theme::SPACE_2));
        let notice_strip = if notice_height > 0.0 { notice_height + 2.0 * theme::SPACE_2 } else { 0.0 };
        let notice_bar = Rect::from_min_size(top_bar.left_bottom(), Vec2::new(screen.width(), notice_strip));
        let notice = Rect::from_min_size(
            Pos2::new(inner.left() + theme::SPACE_3, notice_bar.top() + theme::SPACE_2),
            Vec2::new(Layout::notice_width(screen, safe), notice_height),
        );
        // Where the screen begins: below the top bar and the notice.
        let top = notice_bar.bottom();
        let content = Rect::from_min_max(Pos2::new(inner.left(), top), inner.max);

        // Two lines of hint where a line is short and the window is high:
        // on an upright phone. On its side a phone has long lines and
        // little height.
        let on_its_side = screen.width() > screen.height();
        let hint_height =
            if form == Form::Narrow && !on_its_side { theme::HINT_HEIGHT_NARROW } else { theme::HINT_HEIGHT };
        let bottom_height = bar + hint_height;
        let bottom_bar = Rect::from_min_max(Pos2::new(screen.min.x, inner.bottom() - bottom_height), screen.max);
        let bottom_content = Rect::from_min_max(
            Pos2::new(inner.left() + theme::SPACE_3, bottom_bar.top()),
            Pos2::new(inner.right() - theme::SPACE_3, inner.bottom()),
        );
        let hint_bottom = bottom_content.top() + hint_height + theme::SPACE_1;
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
            // at the right end, as D18 draws them. Where the middle leaves
            // the plane button too little room for the plane's name, the
            // steps move to the left for it, up to the title.
            Form::Wide => {
                let width = theme::STEPS_WIDTH.min(top_content.width() / 2.0);
                let centred = Rect::from_center_size(top_content.center(), Vec2::new(width, metrics.control_height));
                let room = top_content.right() - gap - centred.right();
                let most = (centred.left() - top_content.left() - theme::TITLE_WIDTH).max(0.0);
                let steps = centred.translate(Vec2::new(-(theme::NAME_ROOM - room).clamp(0.0, most), 0.0));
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
                let bottom = bottom_bar.top() - gap;
                let left = Rect::from_min_max(
                    Pos2::new(inner.left() + gap, top + gap),
                    Pos2::new(inner.left() + gap + width, bottom),
                );
                let right = Rect::from_min_max(
                    Pos2::new(inner.right() - gap - width, top + gap),
                    Pos2::new(inner.right() - gap, bottom),
                );
                let view = Rect::from_min_max(Pos2::new(left.right(), top), Pos2::new(right.left(), bottom_bar.top()));
                (Panels::Sides { left, right }, view)
            }
            Form::Narrow => {
                let closed = theme::SHEET_GRIP_STRIP + metrics.control_height;
                let room = (bottom_bar.top() - top).max(closed);
                // A sheet on its side leaves the view as it is; one pulled
                // up leaves room for the cards above it, and at least a
                // control's height of view, also under a notice of several
                // lines: room for the grip's target and a look at the plane.
                let open = if on_its_side {
                    room
                } else {
                    let view = card_height.max(metrics.control_height);
                    (screen.height() * theme::SHEET_OPEN_FRACTION).min(room).min(room - view)
                };
                let height = closed + (open.max(closed) - closed) * sheet_open.clamp(0.0, 1.0);
                let (rect, view, pull) = if on_its_side {
                    let width = (screen.width() * theme::SIDE_SHEET_FRACTION)
                        .clamp(theme::SIDE_PANEL_MIN_WIDTH, theme::SIDE_SHEET_MAX_WIDTH)
                        + safe.right;
                    let left = screen.max.x - width;
                    let rect = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, height));
                    // The view never changes with the sheet, so the picture
                    // does not jump when the sheet opens.
                    let view = Rect::from_min_max(Pos2::new(inner.left(), top), Pos2::new(left, bottom_bar.top()));
                    (rect, view, Pull::Down)
                } else {
                    let rect = Rect::from_min_max(
                        Pos2::new(screen.min.x, bottom_bar.top() - height),
                        Pos2::new(screen.max.x, bottom_bar.top()),
                    );
                    let view = Rect::from_min_max(Pos2::new(inner.left(), top), Pos2::new(inner.right(), rect.top()));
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
                let reach = if metrics.touch { (metrics.control_height - grip.height()).max(0.0) } else { 0.0 };
                let grip_target = match pull {
                    Pull::Up => grip.with_min_y((grip.top() - reach).max(top)),
                    Pull::Down => grip.with_max_y((grip.bottom() + reach).min(tool_row.top())),
                };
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
                (Panels::Sheet(Sheet { rect, grip, grip_target, tabs, body, pull }), view)
            }
        };

        Layout {
            form,
            metrics,
            screen,
            top_bar,
            steps,
            menu,
            slot,
            notice_bar,
            notice,
            content,
            view,
            panels,
            bottom_bar,
            tool_row,
            hint,
        }
    }

    /// How wide the text and button of a notice may be in a window of
    /// `screen` points with `safe` insets. Its height depends on this width,
    /// and the layout on its height.
    pub fn notice_width(screen: Rect, safe: MarginF32) -> f32 {
        (screen.width() - safe.left - safe.right - 2.0 * theme::SPACE_3).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(width: f32, height: f32, touch: bool, sheet_open: f32) -> Layout {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
        Layout::new(screen, MarginF32::ZERO, Metrics::new(touch), sheet_open, 0, 0.0, 0.0)
    }

    fn sheet(layout: &Layout) -> Sheet {
        let Panels::Sheet(sheet) = layout.panels else { panic!("narrow layouts have a sheet") };
        sheet
    }

    /// On the smallest upright phone the open sheet leaves a view 51 points
    /// high. With a card of 172 points the sheet opens only so far that the
    /// view keeps them; a card taller than the room leaves the sheet
    /// closed. A sheet on its side leaves the view as it is.
    #[test]
    fn a_sheet_pulled_up_leaves_the_view_as_high_as_its_cards() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 480.0));
        let with_card = |card: f32| Layout::new(screen, MarginF32::ZERO, Metrics::new(true), 1.0, 0, 0.0, card);
        assert!(with_card(0.0).view.height() < 60.0, "{:?}", with_card(0.0).view);
        let card = with_card(172.0);
        assert!((card.view.height() - 172.0).abs() < 0.01, "{:?}", card.view);
        assert!(sheet(&card).body.is_some(), "the sheet stays open");
        let closed = layout(320.0, 480.0, true, 0.0);
        assert_eq!(with_card(1000.0).view, closed.view, "the sheet is no lower than closed");

        let sideways = Rect::from_min_size(Pos2::ZERO, Vec2::new(568.0, 320.0));
        let at_side = |card: f32| Layout::new(sideways, MarginF32::ZERO, Metrics::new(true), 1.0, 0, 0.0, card);
        assert_eq!(at_side(1000.0).view, at_side(0.0).view);
    }

    #[test]
    fn the_layout_switches_to_narrow_below_720_points_of_width_or_480_of_height() {
        assert_eq!(layout(719.0, 900.0, false, 0.0).form, Form::Narrow);
        assert_eq!(layout(720.0, 900.0, false, 0.0).form, Form::Wide);
        assert_eq!(layout(1280.0, 479.0, false, 0.0).form, Form::Narrow);
        assert_eq!(layout(1280.0, 480.0, false, 0.0).form, Form::Wide);
    }

    #[test]
    fn side_panels_never_cover_the_view() {
        for (width, height) in [(1280.0, 800.0), (1920.0, 1080.0), (800.0, 600.0), (900.0, 520.0), (720.0, 480.0)] {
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
        let layout = Layout::new(screen, safe, Metrics::new(true), 0.0, 0, 0.0, 0.0);
        assert_eq!(layout.screen, screen, "the layout speaks of the whole window");
        assert_eq!(layout.top_bar.top(), 0.0);
        assert!(layout.steps.top() >= 47.0);
        assert_eq!(layout.bottom_bar.bottom(), 844.0);
        assert!(layout.tool_row.bottom() <= 844.0 - 34.0);
        assert!(layout.content.top() >= layout.top_bar.bottom() && layout.content.bottom() <= 844.0 - 34.0);
    }

    #[test]
    fn the_hint_has_its_own_row_and_two_lines_on_an_upright_phone() {
        let sideways = layout(844.0, 390.0, true, 0.0);
        assert!(sideways.hint.bottom() <= sideways.tool_row.top(), "the hint has its own row");
        let phone = layout(390.0, 844.0, true, 0.0);
        assert!(phone.hint.height() >= 2.0 * theme::TEXT_BODY + theme::SPACE_2, "two lines of hint on a phone");
        assert!(phone.hint.bottom() <= phone.tool_row.top());
    }

    /// A phone held sideways has no room for two panels, whatever its
    /// width. Its sheet opens beside the view, not over it, and the view has
    /// more than half of the window.
    #[test]
    fn a_phone_on_its_side_opens_the_sheet_beside_the_view() {
        for (width, height) in [(844.0, 390.0), (932.0, 430.0), (667.0, 375.0), (568.0, 320.0)] {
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

    /// The grip strip is 16 points high, which a finger misses.
    #[test]
    fn a_finger_gets_44_points_to_pull_the_sheet_by() {
        for (width, height) in [(390.0, 844.0), (320.0, 568.0), (844.0, 390.0), (667.0, 375.0), (568.0, 320.0)] {
            for sheet_open in [0.0, 0.5, 1.0] {
                let layout = layout(width, height, true, sheet_open);
                let sheet = sheet(&layout);
                let target = sheet.grip_target;
                assert!(target.height() >= 44.0, "{width}x{height} at {sheet_open}: {target:?}");
                assert!(target.contains_rect(sheet.grip), "the target holds the strip");
                let others = [Some(sheet.tabs), sheet.body, Some(layout.tool_row), Some(layout.top_bar)];
                for other in others.into_iter().flatten() {
                    assert!(!target.intersects(other.shrink(0.5)), "{width}x{height} at {sheet_open}: {other:?}");
                }
            }
        }
        let mouse = sheet(&layout(600.0, 800.0, false, 0.0));
        assert_eq!(mouse.grip_target, mouse.grip, "a mouse pulls by the strip");
    }

    /// The warning about a software renderer once lay over the first cards
    /// of the gallery and over a screen's cards in the view.
    #[test]
    fn a_notice_has_its_own_strip_that_nothing_of_a_screen_covers() {
        for (width, height, touch) in [
            (1280.0, 800.0, false),
            (844.0, 390.0, true),
            (390.0, 844.0, true),
            (320.0, 568.0, true),
            (568.0, 320.0, true),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
            let metrics = Metrics::new(touch);
            let without = Layout::new(screen, MarginF32::ZERO, metrics, 1.0, 0, 0.0, 0.0);
            let with = Layout::new(screen, MarginF32::ZERO, metrics, 1.0, 0, 60.0, 0.0);
            assert_eq!(without.notice_bar.height(), 0.0);
            assert_eq!(without.content.top(), without.top_bar.bottom());
            let bar = with.notice_bar;
            assert_eq!((bar.top(), bar.left(), bar.right()), (with.top_bar.bottom(), 0.0, width));
            assert!(bar.contains_rect(with.notice) && with.notice.height() == 60.0, "{width}: {:?}", with.notice);
            assert_eq!(with.notice.width(), Layout::notice_width(screen, MarginF32::ZERO));
            let mut places = vec![with.content, with.view, with.bottom_bar];
            match with.panels {
                Panels::Sides { left, right } => places.extend([left, right]),
                Panels::Sheet(sheet) => places.extend([sheet.rect, sheet.grip_target]),
            }
            for place in places {
                assert!(place.top() >= bar.bottom(), "{width}x{height}: {place:?} begins below the notice");
            }
            let closed = Layout::new(screen, MarginF32::ZERO, metrics, 0.0, 0, 60.0, 0.0);
            assert!(closed.view.height() >= 100.0, "{width}x{height}: a view is left: {:?}", closed.view);
        }
    }

    /// The random player: a sentence about saving of several lines under
    /// the top bar of a small phone, and the sheet pulled up, left the view
    /// 33 points high, or none, and the grip's target 16 points.
    #[test]
    fn an_open_sheet_under_a_notice_leaves_a_view_and_a_grip_a_finger_high() {
        let metrics = Metrics::new(true);
        for (width, height) in [(320.0, 480.0), (320.0, 568.0), (390.0, 844.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
            for notice in [0.0, 44.0, 110.0] {
                let layout = Layout::new(screen, MarginF32::ZERO, metrics, 1.0, 0, notice, 0.0);
                let view = layout.view.height();
                assert!(view >= metrics.control_height, "{width}x{height}, notice {notice}: the view is {view} high");
                let grip = sheet(&layout).grip_target.height();
                assert!(grip >= 44.0, "{width}x{height}, notice {notice}: the grip's target is {grip} high");
            }
        }
    }

    #[test]
    fn the_top_bar_makes_room_for_a_screens_buttons() {
        for (width, touch) in [(1280.0, false), (390.0, true), (320.0, true)] {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 700.0));
            let metrics = Metrics::new(touch);
            let none = Layout::new(screen, MarginF32::ZERO, metrics, 0.0, 0, 0.0, 0.0);
            let two = Layout::new(screen, MarginF32::ZERO, metrics, 0.0, 2, 0.0, 0.0);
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
