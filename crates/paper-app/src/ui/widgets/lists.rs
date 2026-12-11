//! Lists of choices drawn in place: a row of a list, the tabs of the sheet,
//! the three-step control, and the segmented choice.

use egui::accesskit::Role;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo,
};

use super::base::{metrics, paint_centred, paint_focus};
use crate::state::Step;
use crate::ui::registry::{self, TestId};
use crate::ui::text;
use crate::ui::theme;

/// One row of a list, such as a fold step, with its number on the left.
pub fn list_row(ui: &mut Ui, id: TestId, number: usize, label: &str, selected: bool) -> Response {
    let metrics = metrics(ui);
    let width = ui.available_width();
    let number = format!("{number}");
    let number_galley = ui.painter().layout_no_wrap(number, FontId::proportional(theme::TEXT_BODY), theme::PENCIL);
    let indent = theme::SPACE_6;
    let label_galley = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(theme::TEXT_BODY),
        theme::INK,
        width - indent - theme::SPACE_2,
    );
    let height = metrics.control_height.max(label_galley.size().y + theme::SPACE_2);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::ListItem, true, selected, label));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if selected {
            theme::MARKER
        } else if response.hovered() {
            theme::GRID
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(rect, CornerRadius::same(theme::CORNER), fill);
        let text_top = rect.center().y - label_galley.size().y / 2.0;
        painter.galley(Pos2::new(rect.left() + theme::SPACE_1, text_top), number_galley, theme::PENCIL);
        painter.galley(Pos2::new(rect.left() + indent, text_top), label_galley, theme::INK);
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, true);
    response
}

/// A tab of the sheet that holds the panels on a phone: something with a
/// label and a test name.
pub trait Tab: Copy + Eq + 'static {
    const ALL: &'static [Self];
    fn label(self) -> &'static str;
    fn test_id(self) -> TestId;
}

/// A row of tabs filling `rect`. Returns the tab that was clicked.
pub fn tabs<T: Tab>(ui: &mut Ui, rect: Rect, current: T) -> Option<T> {
    tabs_with(ui, rect, current, T::label)
}

/// [`tabs`] with labels the caller chooses, for a tab whose content has
/// another name in another view: the first tab of the fold screen holds
/// the steps in the Fold step and the sliders in the Shape step.
pub fn tabs_with<T: Tab>(ui: &mut Ui, rect: Rect, current: T, label: impl Fn(T) -> &'static str) -> Option<T> {
    let width = rect.width() / T::ALL.len() as f32;
    let mut clicked = None;
    for (i, &tab) in T::ALL.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + Vec2::new(i as f32 * width, 0.0), Vec2::new(width, rect.height()));
        let id = Id::unique("tab").with(tab.test_id().as_str());
        let response = ui.interact(cell, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let selected = tab == current;
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, selected, label(tab)));
        let painter = ui.painter();
        if response.hovered() && !selected {
            painter.rect_filled(cell, CornerRadius::same(theme::CORNER), theme::GRID);
        }
        let font = if selected {
            FontId::new(theme::TEXT_BODY, theme::bold())
        } else {
            FontId::proportional(theme::TEXT_BODY)
        };
        let colour = if selected { theme::INK } else { theme::PENCIL };
        painter.text(cell.center(), Align2::CENTER_CENTER, label(tab), font, colour);
        if selected {
            let underline = Rect::from_min_max(
                Pos2::new(cell.left() + theme::SPACE_3, cell.bottom() - theme::SPACE_1 / 2.0 - theme::HAIRLINE * 2.0),
                Pos2::new(cell.right() - theme::SPACE_3, cell.bottom() - theme::SPACE_1 / 2.0),
            );
            painter.rect_filled(underline, CornerRadius::ZERO, theme::INK);
        }
        paint_focus(ui, &response);
        registry::record(ui, tab.test_id(), &response, true);
        if response.clicked() {
            clicked = Some(tab);
        }
    }
    clicked
}

/// The three steps as one control (D18): Fold, Shape, Throw. `current` is
/// the open step, if one is open. `blocked` says why Throw cannot be
/// entered, if it cannot. Returns the step clicked.
pub fn step_control(ui: &mut Ui, rect: Rect, current: Option<Step>, blocked: Option<&str>) -> Option<Step> {
    let width = rect.width() / Step::ALL.len() as f32;
    let mut clicked = None;
    let painter = ui.painter().clone();
    painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::PAPER);
    // "1  Fold" where every cell has room for it in bold, "Fold" where the
    // screen's buttons leave the steps less of a phone's top bar.
    let label = |i: usize, step: Step, numbered: bool| match numbered {
        true => format!("{}  {}", i + 1, text::step_label(step)),
        false => text::step_label(step).to_owned(),
    };
    let numbered = Step::ALL.iter().enumerate().all(|(i, &step)| {
        let bold = FontId::new(theme::TEXT_BODY, theme::bold());
        painter.layout_no_wrap(label(i, step, true), bold, theme::INK).size().x + theme::SPACE_2 <= width
    });
    for (i, &step) in Step::ALL.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + Vec2::new(i as f32 * width, 0.0), Vec2::new(width, rect.height()));
        let enabled = step != Step::Throw || blocked.is_none();
        let selected = Some(step) == current;
        let id = Id::unique("step").with(step.test_id().as_str());
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let response = ui.interact(cell, id, sense);
        response.widget_info(|| WidgetInfo::selected(Role::Tab, enabled, selected, text::step_label(step)));
        let response = match (enabled, blocked) {
            (true, _) => response.on_hover_cursor(CursorIcon::PointingHand),
            (false, Some(reason)) => response.on_hover_text(reason),
            (false, None) => response,
        };
        let (fill, colour) = match (selected, enabled) {
            (true, _) => (theme::INK, theme::PAPER),
            (false, false) => (theme::PAPER, theme::PENCIL),
            (false, true) if response.is_pointer_button_down_on() => (theme::INK_HOVER, theme::PAPER),
            (false, true) if response.hovered() => (theme::GRID, theme::INK),
            (false, true) => (theme::PAPER, theme::INK),
        };
        painter.rect_filled(cell, CornerRadius::same(theme::CORNER), fill);
        let font = if selected {
            FontId::new(theme::TEXT_BODY, theme::bold())
        } else {
            FontId::proportional(theme::TEXT_BODY)
        };
        let galley = painter.layout_no_wrap(label(i, step, numbered), font, colour);
        paint_centred(&painter, cell, galley, colour);
        if i > 0 {
            painter.vline(cell.left(), cell.y_range(), Stroke::new(theme::HAIRLINE, theme::INK));
        }
        paint_focus(ui, &response);
        registry::record(ui, step.test_id(), &response, enabled);
        if response.clicked() && enabled {
            clicked = Some(step);
        }
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(theme::CORNER),
        Stroke::new(theme::HAIRLINE, theme::INK),
        StrokeKind::Inside,
    );
    clicked
}

/// A choice among a few options that exclude each other, as one control of
/// joined cells: the chosen one is filled with ink, as in the three-step
/// control. For up to about four short labels, such as valley, mountain
/// and crease; a longer list is a [`dropdown`](super::dropdown). The
/// control is as wide as its labels need and one control high. A click sets
/// `current`; the response says `changed()` then. Test names: `<id>-0`,
/// `<id>-1` and so on.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, id: TestId, options: &[(T, &str)], current: &mut T) -> Response {
    let metrics = metrics(ui);
    let font = |selected: bool| match selected {
        true => FontId::new(theme::TEXT_BODY, theme::bold()),
        false => FontId::proportional(theme::TEXT_BODY),
    };
    // Every cell is as wide as its label in bold, so no cell moves when
    // the choice does.
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, label)| {
            let bold = ui.painter().layout_no_wrap((*label).to_owned(), font(true), theme::INK);
            bold.size().x + 2.0 * metrics.button_padding
        })
        .collect();
    let size = Vec2::new(widths.iter().sum(), metrics.control_height);
    let (rect, mut whole) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, CornerRadius::same(theme::CORNER), theme::PAPER);
    let mut left = rect.left();
    for (index, (&(option, label), width)) in options.iter().zip(&widths).enumerate() {
        let cell = Rect::from_min_size(Pos2::new(left, rect.top()), Vec2::new(*width, rect.height()));
        left = cell.right();
        let cell_id = id.part(&index.to_string());
        let selected = option == *current;
        let response = ui
            .interact(cell, Id::unique("segment").with(cell_id.as_str()), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, label));
        let (fill, colour) = match selected {
            true => (theme::INK, theme::PAPER),
            false if response.is_pointer_button_down_on() => (theme::INK_HOVER, theme::PAPER),
            false if response.hovered() => (theme::GRID, theme::INK),
            false => (theme::PAPER, theme::INK),
        };
        painter.rect_filled(cell, CornerRadius::same(theme::CORNER), fill);
        let galley = painter.layout_no_wrap(label.to_owned(), font(selected), colour);
        paint_centred(&painter, cell, galley, colour);
        if index > 0 {
            painter.vline(cell.left(), cell.y_range(), Stroke::new(theme::HAIRLINE, theme::INK));
        }
        paint_focus(ui, &response);
        registry::record(ui, cell_id, &response, true);
        if response.clicked() && !selected {
            *current = option;
            whole.mark_changed();
        }
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(theme::CORNER),
        Stroke::new(theme::HAIRLINE, theme::INK),
        StrokeKind::Inside,
    );
    whole
}
