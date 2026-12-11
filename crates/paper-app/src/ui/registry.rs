//! Test names of controls. Every widget of `widgets.rs` records its name and
//! rectangle each frame, so a test script can click a control by name and
//! ask whether it is visible, natively and in the browser.

use std::borrow::Cow;

use egui::{Id, Rect, Response};

/// The stable name a test uses for a control, such as `step-throw`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TestId(Cow<'static, str>);

impl TestId {
    pub const fn new(name: &'static str) -> Self {
        TestId(Cow::Borrowed(name))
    }

    /// One of a numbered series, such as `fold-step-3`.
    pub fn indexed(series: &'static str, index: usize) -> Self {
        TestId(Cow::Owned(format!("{series}-{index}")))
    }

    /// A name made of a kind and a name, such as `plane-blank-sheet`.
    pub fn prefixed(kind: &'static str, name: &str) -> Self {
        TestId(Cow::Owned(format!("{kind}-{name}")))
    }

    /// The name of a part of this control, such as `speed-number` for the
    /// number field of the slider `speed`.
    pub fn part(&self, part: &str) -> Self {
        TestId(Cow::Owned(format!("{}-{part}", self.0)))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for TestId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a control was drawn in the last frame, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Control {
    /// The visible part: clipped to its panel and the window.
    pub rect: Rect,
    /// The whole control, as large as it was laid out. Larger than `rect`
    /// where a panel or the window cuts the control.
    pub whole: Rect,
    pub enabled: bool,
    /// Whether the player presses or drags it. Not so for a place that only
    /// has a name, such as a card, a drawing or the open sheet.
    pub pressed: bool,
    /// The egui layer it was drawn on. A dialog's layer lies above the
    /// screen's, and takes every press while it shows.
    pub layer: egui::LayerId,
}

impl Control {
    /// Whether a panel or the window cuts the control, by more than the
    /// half point by which a layout is rounded to whole pixels.
    pub fn is_cut(&self) -> bool {
        let (rect, whole) = (self.rect, self.whole);
        let beyond = |shown: f32, laid_out: f32| (shown - laid_out).abs() > 0.5;
        beyond(rect.left(), whole.left())
            || beyond(rect.right(), whole.right())
            || beyond(rect.top(), whole.top())
            || beyond(rect.bottom(), whole.bottom())
    }
}

/// The controls of one frame, in the order they were drawn.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    controls: Vec<(TestId, Control)>,
    surfaces: Vec<Rect>,
    scrolls: Vec<Rect>,
    pictures: Vec<Rect>,
    marks: Vec<(egui::Pos2, crate::screen::MarkKind)>,
    /// A dialog was drawn: everything behind it takes no input.
    dialog: bool,
}

impl Registry {
    /// The paper surfaces drawn in the frame: bars, panels, the sheet,
    /// cards, dialogs. Inside them the picture is all interface, so the
    /// picture tests compare them strictly; outside lies the 3D scene.
    pub fn surfaces(&self) -> &[Rect] {
        &self.surfaces
    }

    /// The areas of floating cards that scroll in the frame, such as the
    /// moves of a fold line in a low view ([`record_scroll`]). A control may
    /// be cut there. The panels and the sheet scroll too; the layout names
    /// those.
    pub fn scrolls(&self) -> &[Rect] {
        &self.scrolls
    }

    /// The rendered pictures drawn on paper surfaces in the frame, such as
    /// the picture of a plane in the gallery: 3D scene again.
    pub fn pictures(&self) -> &[Rect] {
        &self.pictures
    }

    /// The dots of the 3D view drawn in the frame, where they are on
    /// screen: the points a fold can start from or snap to. They are no
    /// controls and have no names; a test picks them by their place.
    pub fn marks(&self) -> &[(egui::Pos2, crate::screen::MarkKind)] {
        &self.marks
    }

    /// Whether a dialog was drawn in the frame ([`record_dialog`]).
    pub fn dialog_shown(&self) -> bool {
        self.dialog
    }

    /// The control called `name`. `None` if it was not drawn or is fully
    /// hidden, for example in a closed sheet.
    pub fn get(&self, name: &str) -> Option<Control> {
        // A name drawn twice counts where it was drawn last, on top.
        self.controls.iter().rev().find(|(id, _)| id.as_str() == name).map(|(_, control)| *control)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&TestId, &Control)> {
        self.controls.iter().map(|(id, control)| (id, control))
    }

    fn insert(&mut self, id: TestId, control: Control) {
        self.controls.push((id, control));
    }
}

/// Where the registry of the frame being built lives in egui's memory.
fn storage() -> Id {
    Id::unique("paperplane test registry")
}

/// Starts the registry of a new frame.
pub fn begin(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(storage(), Registry::default()));
}

/// The registry of the frame just built.
pub fn take(ctx: &egui::Context) -> Registry {
    ctx.data_mut(|data| data.remove_temp::<Registry>(storage())).unwrap_or_default()
}

/// Records the control behind `response` under `id` if any of it is visible.
/// A disabled control senses only hover, so the caller says whether it is enabled.
pub fn record(ui: &egui::Ui, id: TestId, response: &Response, enabled: bool) {
    let rect = response.rect.intersect(ui.clip_rect()).intersect(ui.ctx().viewport_rect());
    if rect.is_positive() && ui.is_visible() {
        let control = Control {
            rect,
            whole: response.rect,
            enabled,
            pressed: response.sense.interactive(),
            layer: response.layer_id,
        };
        ui.ctx().data_mut(|data| data.get_temp_mut_or_default::<Registry>(storage()).insert(id, control));
    }
}

/// Records a surface that is not a control, such as the open sheet, so
/// tests can ask whether it shows.
pub fn record_rect(ui: &egui::Ui, id: TestId, whole: Rect) {
    let rect = whole.intersect(ui.ctx().viewport_rect());
    if rect.is_positive() {
        let control = Control { rect, whole, enabled: true, pressed: false, layer: ui.layer_id() };
        ui.ctx().data_mut(|data| data.get_temp_mut_or_default::<Registry>(storage()).insert(id, control));
    }
}

/// Records a paper surface: an opaque part of the interface.
pub fn record_surface(ctx: &egui::Context, rect: Rect) {
    let rect = rect.intersect(ctx.viewport_rect());
    if rect.is_positive() {
        ctx.data_mut(|data| data.get_temp_mut_or_default::<Registry>(storage()).surfaces.push(rect));
    }
}

/// Records the visible part of an area that scrolls inside a floating
/// card. See [`Registry::scrolls`].
pub fn record_scroll(ctx: &egui::Context, rect: Rect) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<Registry>(storage()).scrolls.push(rect));
}

/// Records that a dialog shows, which takes all input from what lies
/// behind it. See [`Registry::dialog_shown`].
pub fn record_dialog(ctx: &egui::Context) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<Registry>(storage()).dialog = true);
}

/// Whether a dialog was recorded so far in the frame being built.
pub fn dialog_recorded(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<Registry>(storage()).is_some_and(|registry| registry.dialog))
}

/// Records a dot of the 3D view. See [`Registry::marks`].
pub fn record_mark(ctx: &egui::Context, at: egui::Pos2, kind: crate::screen::MarkKind) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<Registry>(storage()).marks.push((at, kind)));
}

/// Records a rendered picture drawn on a paper surface.
pub fn record_picture(ctx: &egui::Context, rect: Rect) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<Registry>(storage()).pictures.push(rect));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_drawn_control_of_a_name_wins() {
        let mut registry = Registry::default();
        let control = |rect: Rect, enabled: bool| Control {
            rect,
            whole: rect,
            enabled,
            pressed: true,
            layer: egui::LayerId::background(),
        };
        let first = control(Rect::from_min_max([0.0, 0.0].into(), [1.0, 1.0].into()), true);
        let second = control(Rect::from_min_max([5.0, 5.0].into(), [6.0, 6.0].into()), false);
        registry.insert(TestId::new("a"), first);
        registry.insert(TestId::indexed("b", 2), first);
        registry.insert(TestId::new("a"), second);
        assert_eq!(registry.get("a"), Some(second));
        assert_eq!(registry.get("b-2"), Some(first));
        assert_eq!(registry.get("c"), None);
    }
}
