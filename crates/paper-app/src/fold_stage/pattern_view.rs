//! The crease pattern large over the view (row 100): opened by a click on
//! the small one, with the same pens; the wheel or two fingers zoom, a drag
//! moves it; "Close" or Escape goes back to the paper. It shows the pattern
//! and changes nothing.

use egui::{Align2, FontId, Id, Pos2, Rect, Sense, Ui, Vec2};

use super::panels::{paint_crease_pattern, seen_pattern};
use super::tools::{self, Glyph, Tool};
use super::{Command, FoldState, text};
use crate::plane::Plane;
use crate::ui::registry::TestId;
use crate::ui::theme;
use crate::ui::widgets::{FreeLook, free_button_size};

/// The pattern drawn at most this many times larger than it first opens.
const MOST: f32 = 8.0;

/// How the crease pattern shows.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum PatternView {
    /// In its panel, or in its tab of the sheet on a phone.
    #[default]
    InPanel,
    /// Over the view, `scale` times as large as it fits there, its middle
    /// `pan` points from the middle of the view.
    Large { scale: f32, pan: Vec2 },
}

impl PatternView {
    /// The pattern as it first opens: whole, in the middle of the view.
    pub fn opened() -> PatternView {
        PatternView::Large { scale: 1.0, pan: Vec2::ZERO }
    }

    /// The pattern zoomed by `factor` about the place `at`, measured from
    /// the middle of the view: the paper under `at` stays under it.
    pub fn zoomed(self, factor: f32, at: Vec2) -> PatternView {
        match self {
            PatternView::InPanel => self,
            PatternView::Large { scale, pan } => {
                let new = (scale * factor).clamp(1.0, MOST);
                let kept = new / scale;
                PatternView::Large { scale: new, pan: at - (at - pan) * kept }
            }
        }
    }

    pub fn moved(self, by: Vec2) -> PatternView {
        match self {
            PatternView::InPanel => self,
            PatternView::Large { scale, pan } => PatternView::Large { scale, pan: pan + by },
        }
    }
}

/// Draws the large pattern over `view` while it is open. Returns the new
/// zoom, or `Command::Pattern(InPanel)` when the player closes it. Test
/// name of the button: `pattern-close`.
pub fn show(ui: &mut Ui, view: Rect, state: &FoldState, plane: &Plane) -> Option<Command> {
    let PatternView::Large { scale, pan } = state.pattern else { return None };
    // The drawing takes the pointer from the view under it: it is made
    // after the view's own response, so egui gives it the presses.
    let response = ui.interact(view, Id::unique("pattern-large"), Sense::click_and_drag());
    let painter = ui.painter().with_clip_rect(view);
    painter.rect_filled(view, 0.0, theme::PAPER);
    let fitted = view.shrink(theme::SPACE_6);
    let drawn = Rect::from_center_size(fitted.center() + pan, fitted.size() * scale);
    let (creases, mirror) = seen_pattern(state, plane);
    paint_crease_pattern(&painter, drawn, &plane.program().paper, &creases, mirror.as_ref());
    let inset = Vec2::splat(theme::SPACE_3);
    painter.text(
        view.min + inset,
        Align2::LEFT_TOP,
        text::CREASE_PATTERN,
        FontId::proportional(theme::TEXT_BODY),
        theme::INK,
    );
    let legend = painter.layout(
        text::PATTERN_LEGEND.to_owned(),
        FontId::proportional(theme::TEXT_SMALL),
        theme::PENCIL,
        view.width() - 2.0 * theme::SPACE_3,
    );
    painter.galley(
        Pos2::new(view.left() + theme::SPACE_3, view.bottom() - theme::SPACE_3 - legend.size().y),
        legend,
        theme::PENCIL,
    );

    let close = Tool {
        id: TestId::new("pattern-close"),
        label: crate::ui::text::CLOSE,
        other_labels: &[],
        key: None,
        glyph: Glyph::Cancel,
        look: FreeLook::Plain,
        opens: false,
        tip: text::PATTERN_CLOSE_TIP,
        group: 0,
    };
    let size = free_button_size(ui, close.label, tools::LABELS, false);
    let place =
        Rect::from_min_size(Pos2::new(view.right() - theme::SPACE_2 - size.x, view.top() + theme::SPACE_2), size);
    if tools::button(ui, &close, place) {
        return Some(Command::Pattern(PatternView::InPanel));
    }
    let middle = view.center();
    let (scroll, zoom, pointer) =
        ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta(), input.pointer.hover_pos()));
    let at = pointer.filter(|at| view.contains(*at)).map_or(Vec2::ZERO, |at| at - middle);
    let factor = zoom * (scroll * 0.002).exp();
    let changed = state.pattern.zoomed(factor, at).moved(response.drag_delta());
    (changed != state.pattern).then_some(Command::Pattern(changed))
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::*;

    /// Zooming keeps the paper under the pointer where it is, and stays
    /// between whole and eight times as large.
    #[test]
    fn a_zoom_keeps_the_paper_under_the_pointer() {
        let at = vec2(100.0, -40.0);
        let PatternView::Large { scale, pan } = PatternView::opened().zoomed(2.0, at) else { panic!("open") };
        assert_eq!(scale, 2.0);
        // The point under `at` was `at` from the middle of the drawing at
        // scale 1; at scale 2 it lies at `pan + 2 at`, which is `at`.
        assert!((pan + at * 2.0 - at).length() < 1e-4, "{pan:?}");
        let PatternView::Large { scale, .. } = PatternView::opened().zoomed(0.5, at) else { panic!("open") };
        assert_eq!(scale, 1.0, "never smaller than whole");
        assert_eq!(PatternView::InPanel.zoomed(2.0, at), PatternView::InPanel);
    }
}
