//! Where everything goes on the screen (D18 "Layout"). A pure function of the
//! window, so it is tested without drawing anything.
//!
//! - Wide (720 points and more): top bar, a panel on each side, the 3D view
//!   between them, the tool row and hint line at the bottom.
//! - Narrow (a phone held upright): the 3D view fills the window, the top bar
//!   keeps the steps and a menu, the tool row sits at the bottom with the hint
//!   line above it, and the side panels become one sheet pulled up from the
//!   bottom.
//!
//! The hint line keeps its own row in every layout: beside the tools it
//! would cut off the last tool in a phone held sideways.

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

/// The pull-up sheet of the narrow layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    /// The whole sheet: grip, tabs and body.
    pub rect: Rect,
    /// The strip with the grip bar.
    pub grip: Rect,
    pub tabs: Rect,
    /// The content of the open tab. `None` while the sheet is closed.
    pub body: Option<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub form: Form,
    pub metrics: Metrics,
    pub screen: Rect,
    pub top_bar: Rect,
    /// The three-step control inside the top bar.
    pub steps: Rect,
    /// The plane menu at the right end of the top bar.
    pub menu: Rect,
    /// The free part of the screen the camera frames its object in.
    pub view: Rect,
    pub panels: Panels,
    /// The strip at the bottom that holds tool row and hint line.
    pub bottom_bar: Rect,
    pub tool_row: Rect,
    pub hint: Rect,
}

impl Layout {
    /// The layout of a window of `screen` points with `safe` insets (notches,
    /// rounded corners, browser bars). `sheet_open` runs from 0 (closed) to 1
    /// (open) while the sheet moves.
    pub fn new(screen: Rect, safe: MarginF32, metrics: Metrics, sheet_open: f32) -> Layout {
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

        let (steps, menu) = match form {
            Form::Wide => {
                let width = theme::STEPS_WIDTH.min(top_content.width() / 2.0);
                let steps = Rect::from_center_size(top_content.center(), Vec2::new(width, metrics.control_height));
                let menu = Rect::from_min_max(Pos2::new(steps.right() + gap, top_content.top()), top_content.max);
                (steps, menu)
            }
            Form::Narrow => {
                let menu_width = metrics.control_height;
                let menu =
                    Rect::from_min_max(Pos2::new(top_content.right() - menu_width, top_content.top()), top_content.max);
                let steps = Rect::from_min_max(top_content.min, Pos2::new(menu.left() - gap, top_content.bottom()));
                (steps, menu)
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
                let room = bottom_bar.top() - top_bar.bottom();
                let open = (screen.height() * theme::SHEET_OPEN_FRACTION).min(room).max(closed);
                let height = closed + (open - closed) * sheet_open.clamp(0.0, 1.0);
                let rect = Rect::from_min_max(
                    Pos2::new(screen.min.x, bottom_bar.top() - height),
                    Pos2::new(screen.max.x, bottom_bar.top()),
                );
                let content_x = (inner.left() + theme::SPACE_3)..=(inner.right() - theme::SPACE_3);
                let grip = Rect::from_min_max(
                    Pos2::new(*content_x.start(), rect.top()),
                    Pos2::new(*content_x.end(), rect.top() + theme::SHEET_GRIP_STRIP),
                );
                let tabs = Rect::from_min_max(
                    Pos2::new(*content_x.start(), grip.bottom()),
                    Pos2::new(*content_x.end(), grip.bottom() + metrics.control_height),
                );
                let body = (sheet_open > 0.0 && rect.bottom() - tabs.bottom() > theme::SPACE_2).then(|| {
                    Rect::from_min_max(
                        Pos2::new(*content_x.start(), tabs.bottom() + theme::SPACE_1),
                        Pos2::new(*content_x.end(), rect.bottom()),
                    )
                });
                let view =
                    Rect::from_min_max(Pos2::new(screen.min.x, top_bar.bottom()), Pos2::new(screen.max.x, rect.top()));
                (Panels::Sheet(Sheet { rect, grip, tabs, body }), view)
            }
        };

        Layout { form, metrics, screen, top_bar, steps, menu, view, panels, bottom_bar, tool_row, hint }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(width: f32, height: f32, touch: bool, sheet_open: f32) -> Layout {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
        Layout::new(screen, MarginF32::ZERO, Metrics::new(touch), sheet_open)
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
        let (Panels::Sheet(closed_sheet), Panels::Sheet(open_sheet)) = (closed.panels, open.panels) else {
            panic!("narrow layouts have a sheet")
        };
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
        let layout = Layout::new(screen, safe, Metrics::new(true), 0.0);
        assert_eq!(layout.top_bar.top(), 0.0);
        assert!(layout.steps.top() >= 47.0);
        assert_eq!(layout.bottom_bar.bottom(), 844.0);
        assert!(layout.tool_row.bottom() <= 844.0 - 34.0);
    }

    #[test]
    fn a_phone_on_its_side_keeps_a_usable_view() {
        let layout = layout(844.0, 390.0, true, 0.0);
        assert_eq!(layout.form, Form::Wide);
        assert!(layout.hint.bottom() <= layout.tool_row.top(), "the hint has its own row");
        assert!(layout.view.height() > 200.0);
    }
}
