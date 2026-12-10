//! The page of one plane: everything a person needs to judge by eye whether
//! a preset is folded and shaped right, and the two ways on from there.
//!
//! # Layout
//!
//! - **Two columns** where the page is at least 720 points wide or lies on
//!   its side (a phone held sideways): the large picture with the fixed
//!   views in a row below it stands still at the left, and a column at the
//!   right scrolls: the actions, the facts, what is known about the design,
//!   and the walk through the fold steps.
//! - **One column** on an upright phone: the whole page scrolls, with the
//!   large picture on top, the fixed views below it, and the actions right
//!   after, within reach of the thumb. The picture takes at most half of
//!   the page's height, so there is always paper beside it to scroll by.
//!
//! The fixed views are cards with a picture each where the left column is
//! high enough for them below a picture of a good size, and a row of names
//! otherwise. Either way they are in view without scrolling.
//!
//! # Gestures
//!
//! Each place has one owner. On the large picture a drag or a finger turns
//! it, two fingers and the wheel zoom it, and nothing scrolls. Everywhere
//! else on the page a finger and the wheel scroll, and nothing turns.

use egui::{Id, Key, Pos2, Rect, Sense, Ui, UiBuilder, Vec2};
use paper_fold::Paper;

use super::text;
use super::{Choice, Detail, Entry, Item, Look, Viewpoint, stage, step_scene};
use crate::fold_stage::{Emphasis, paint_crease_pattern};
use crate::pictures::{PictureState, Slot};
use crate::plane::Origin;
use crate::screen::{Destination, GalleryFrame, OpenPlane};
use crate::state::Step;
use crate::storage::PlaneId;
use crate::ui::registry::TestId;
use crate::ui::widgets::{self, Canvas, Tone, Unit};
use crate::ui::{text as shell_text, theme};
use crate::view::ViewOffset;

/// What the player did on the page in this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Action {
    Stay,
    Back,
    Choose(Choice),
    /// Ask before the saved plane is deleted.
    AskToDelete(PlaneId),
    /// Ask for the saved plane's new name.
    AskToRename(PlaneId),
}

/// The width of the right column, as a share of the page and in points. On
/// a small phone held sideways it takes at most half of the page.
const SIDE_SHARE: f32 = 0.32;
const SIDE_WIDTH: std::ops::RangeInclusive<f32> = 300.0..=400.0;
const SIDE_MOST: f32 = 0.5;
/// The large picture in one column: its height as a share of its width, and
/// the most it takes of the page's height.
const NARROW_VIEW_SHAPE: f32 = 0.8;
const NARROW_VIEW_MOST: f32 = 0.5;
/// The smallest height of the large picture beside which the fixed views
/// get a picture each, and its caption a line.
const MIN_VIEW_HEIGHT: f32 = 240.0;
/// The picture of a fold step: its height as a share of its width.
const STEP_PICTURE_SHAPE: f32 = 0.5;

/// Draws the page of `entry`. See the module documentation.
pub(super) fn show(ui: &mut Ui, frame: &GalleryFrame<'_>, entry: &Entry, detail: &mut Detail) -> Action {
    let mut action = Action::Stay;
    let mut step_buttons = [Id::NULL; 2];
    let area = frame.area.shrink(theme::SPACE_3);
    let two_columns = frame.area.width() >= theme::NARROW_BELOW || area.width() > area.height();
    if two_columns {
        let header_height = widgets::metrics(ui).control_height;
        let header = Rect::from_min_size(area.min, Vec2::new(area.width(), header_height));
        widgets::row(ui, "gallery-header", header, |ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_3;
            back(ui, &mut action);
            widgets::panel_title(ui, &entry.name);
            widgets::note(ui, entry.description());
        });
        let body = Rect::from_min_max(Pos2::new(area.left(), header.bottom() + theme::SPACE_3), area.max);
        let side =
            (body.width() * SIDE_SHARE).clamp(*SIDE_WIDTH.start(), *SIDE_WIDTH.end()).min(body.width() * SIDE_MOST);
        let left = Rect::from_min_max(body.min, Pos2::new(body.right() - side - theme::SPACE_4, body.bottom()));
        let right = Rect::from_min_max(Pos2::new(body.right() - side, body.top()), body.max);
        // Not a scrolling panel: the picture and its views always fit.
        let mut views = ui.new_child(UiBuilder::new().id_salt("gallery-views").max_rect(left));
        views.set_clip_rect(left.intersect(ui.clip_rect()));
        standing_views(&mut views, frame, entry, detail, left.size());
        widgets::panel_body(ui, "gallery-side", right, |ui| {
            actions(ui, entry, &mut action);
            facts(ui, entry);
            about(ui, entry.item);
            step_buttons = fold_steps(ui, frame, entry, detail);
        });
    } else {
        widgets::panel_body(ui, "gallery-page", area, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_3;
                back(ui, &mut action);
                widgets::panel_title(ui, &entry.name);
            });
            widgets::note(ui, entry.description());
            let width = ui.available_width();
            let height = (width * NARROW_VIEW_SHAPE).min(area.height() * NARROW_VIEW_MOST).round();
            large_view(ui, frame, entry, detail, Vec2::new(width, height), true);
            view_names(ui, detail);
            actions(ui, entry, &mut action);
            facts(ui, entry);
            about(ui, entry.item);
            step_buttons = fold_steps(ui, frame, entry, detail);
        });
    }
    keys(ui, entry, detail, step_buttons, &mut action);
    action
}

fn back(ui: &mut Ui, action: &mut Action) {
    if widgets::tool_button(ui, TestId::new("gallery-back"), text::BACK, false, true).clicked() {
        *action = Action::Back;
    }
}

/// Escape goes back; the left and right arrow keys walk through the steps
/// while nothing has the keyboard focus or one of `step_buttons` has it.
/// With the focus on another control they move it, as egui does.
fn keys(ui: &Ui, entry: &Entry, detail: &mut Detail, step_buttons: [Id; 2], action: &mut Action) {
    let focused = ui.memory(|memory| memory.focused());
    let walks = focused.is_none_or(|focused| step_buttons.contains(&focused));
    let (escape, left, right) = ui.input(|input| {
        (input.key_pressed(Key::Escape), input.key_pressed(Key::ArrowLeft), input.key_pressed(Key::ArrowRight))
    });
    let (left, right) = (left && walks, right && walks);
    if escape && *action == Action::Stay {
        *action = Action::Back;
    }
    if left {
        detail.step = detail.step.saturating_sub(1);
    }
    if right {
        detail.step = (detail.step + 1).min(entry.plane.folded_steps());
    }
}

/// The large picture and the fixed views in a place of `size` points that
/// does not scroll: the views in a row at the bottom, the picture in the
/// rest. The views are cards with a picture each, and the picture has its
/// caption, where that leaves the picture [`MIN_VIEW_HEIGHT`]; in a low
/// window, such as a phone held sideways, the views are a row of names.
fn standing_views(ui: &mut Ui, frame: &GalleryFrame<'_>, entry: &Entry, detail: &mut Detail, size: Vec2) {
    // A window smaller than the page's margins leaves no room.
    let size = size.max(Vec2::ZERO);
    let gap = ui.spacing().item_spacing.y;
    let caption = ui.text_style_height(&egui::TextStyle::Body) + gap;
    let cards = view_card_height(ui) + theme::SPACE_2;
    let names = widgets::metrics(ui).control_height;
    let roomy = size.y - cards - caption - gap >= MIN_VIEW_HEIGHT;
    let below = if roomy { cards + caption } else { names };
    let picture = Vec2::new(size.x, (size.y - below - gap).max(names).round());
    large_view(ui, frame, entry, detail, picture, roomy);
    if roomy {
        view_cards(ui, frame, entry, detail);
    } else {
        view_names(ui, detail);
    }
}

/// The large picture, which the player turns with a drag and zooms with two
/// fingers or the wheel. A double click turns it back to the look chosen.
/// The picture owns these gestures: the page never scrolls from here.
fn large_view(ui: &mut Ui, frame: &GalleryFrame<'_>, entry: &Entry, detail: &mut Detail, size: Vec2, caption: bool) {
    let staged = stage(entry, detail.look);
    let aspect = f64::from(size.x / size.y.max(1.0));
    // The scene of this frame is the state before this frame's input, as
    // for every picture of the page; the next frame shows the change.
    let scene = staged.scene(&detail.turn, aspect);
    let framing = stage(entry, detail.look).framing(aspect);
    let picture = frame.pictures.get(Slot::Large, size, scene);
    let id = TestId::new("gallery-view");
    let caption = caption.then_some(text::TURN_HINT);
    let response = widgets::picture(ui, id, picture, size, text::LARGE_PICTURE, caption);
    if response.dragged() {
        let drag = response.drag_delta();
        detail.turn.turn(&framing, [f64::from(drag.x), f64::from(drag.y)]);
    }
    if response.hovered() {
        // Taken out of the input, so that the page around the picture does
        // not scroll by the same turn of the wheel.
        let (pinch, scroll) =
            ui.input_mut(|input| (input.zoom_delta(), std::mem::take(&mut input.smooth_scroll_delta)));
        if pinch != 1.0 {
            detail.turn.zoom(1.0 / f64::from(pinch));
        }
        if scroll.y != 0.0 {
            detail.turn.scroll(f64::from(scroll.y));
        }
    }
    if response.double_clicked() {
        detail.turn = ViewOffset::default();
    }
}

/// The fixed view the large picture shows as chosen: none once the player
/// has turned it.
fn chosen_view(detail: &Detail) -> Option<Look> {
    (detail.turn == ViewOffset::default()).then_some(detail.look)
}

/// The fixed views as a row of names: a tap shows that view large.
fn view_names(ui: &mut Ui, detail: &mut Detail) {
    let height = widgets::metrics(ui).control_height;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    // The look of the cards is none of the fixed views, so it marks none.
    let marked = chosen_view(detail).unwrap_or(Look::Shaped(Viewpoint::ThreeQuarter));
    if let Some(look) = widgets::tabs(ui, rect, marked) {
        detail.look = look;
        detail.turn = ViewOffset::default();
    }
}

/// How high a card of [`view_cards`] is.
fn view_card_height(ui: &Ui) -> f32 {
    let name = ui.fonts_mut(|fonts| fonts.row_height(&egui::FontId::new(theme::TEXT_BODY, theme::bold())));
    theme::PLANE_CARD_PICTURE + name + 3.0 * theme::SPACE_2
}

/// The fixed views as cards with a picture each, in one row: a click shows
/// that view large.
fn view_cards(ui: &mut Ui, frame: &GalleryFrame<'_>, entry: &Entry, detail: &mut Detail) {
    let columns = Look::FIXED.len();
    let gap = theme::SPACE_2;
    let width = ((ui.available_width() - (columns as f32 - 1.0) * gap) / columns as f32).floor();
    let size = Vec2::new(width, theme::PLANE_CARD_PICTURE);
    let aspect = f64::from(size.x / size.y);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (column, &look) in Look::FIXED.iter().enumerate() {
            let scene = super::look_scene(entry, look, aspect);
            let picture: PictureState = frame.pictures.get(Slot::Small(column), size, scene);
            let chosen = chosen_view(detail) == Some(look);
            let id = TestId::prefixed("gallery-view", look.test_name());
            let clicked = ui
                .allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_max_width(width);
                    widgets::plane_card(ui, id, picture, text::look(look), None, None, chosen).clicked()
                })
                .inner;
            if clicked {
                detail.look = look;
                detail.turn = ViewOffset::default();
            }
        }
    });
}

/// The two ways on: fold the plane, or throw it if it flies. A gallery
/// plane folds from the sheet; a saved plane goes on where it was. A saved
/// plane's page also renames it, duplicates it, writes it to a file and
/// deletes it.
fn actions(ui: &mut Ui, entry: &Entry, action: &mut Action) {
    let (fold, throw) = match entry.item {
        Item::Gallery(origin) => {
            let open = |to| Choice::Open(OpenPlane { origin, to });
            (open(Destination::FoldFromStart), open(Destination::Throw))
        }
        Item::Shelf(id) => (Choice::OpenSaved { id, to: Step::Fold }, Choice::OpenSaved { id, to: Step::Throw }),
    };
    let fold_label = match entry.item {
        Item::Gallery(_) => text::FOLD_IT,
        Item::Shelf(_) => text::GO_ON_FOLDING,
    };
    if widgets::primary_button(ui, TestId::new("gallery-fold"), fold_label, true).clicked() {
        *action = Action::Choose(fold);
    }
    let flies = entry.plane.flight_ready();
    if widgets::primary_button(ui, TestId::new("gallery-throw"), text::THROW_IT, flies.is_ok()).clicked() {
        *action = Action::Choose(throw);
    }
    if let Item::Shelf(id) = entry.item {
        let buttons = [
            ("gallery-rename", text::RENAME, Action::AskToRename(id)),
            ("gallery-duplicate", text::DUPLICATE, Action::Choose(Choice::Duplicate(id))),
            ("gallery-save-to-file", text::SAVE_TO_FILE, Action::Choose(Choice::SaveToFile(id))),
            ("gallery-delete", text::DELETE, Action::AskToDelete(id)),
        ];
        for (name, label, chosen) in buttons {
            if widgets::secondary_button(ui, TestId::new(name), label, true).clicked() {
                *action = chosen;
            }
        }
    }
    if let Err(error) = flies {
        widgets::verdict(ui, &shell_text::throw_blocked(error, shell_text::position_number), Tone::Problem);
    }
    if entry.shaped().is_none() {
        widgets::note(ui, text::SHOWS_FLAT);
    }
}

fn facts(ui: &mut Ui, entry: &Entry) {
    widgets::separator(ui);
    widgets::panel_title(ui, text::FACTS);
    let paper: Paper = entry.plane.program().paper;
    widgets::number_readout(ui, text::PAPER, &text::paper(paper.size, paper.grammage.gsm()));
    widgets::number_readout(ui, text::MASS, &Unit::Grams.format(paper.mass() * 1000.0));
    let (length, span) = match entry.length_and_span() {
        Some((length, span)) => (text::centimetres(length), text::centimetres(span)),
        None => (text::NOT_SHAPED.to_owned(), text::NOT_SHAPED.to_owned()),
    };
    widgets::number_readout(ui, text::SPAN, &span);
    widgets::number_readout(ui, text::LENGTH, &length);
    let (folds, creases) = entry.step_counts();
    widgets::number_readout(ui, text::STEPS, &text::steps(folds, creases));
    widgets::number_readout(ui, text::SYMMETRIC, &text::symmetry(&entry.symmetry));
}

/// What is known about the design: designer, record, the folding
/// instructions with their address, and what is uncertain. A saved plane
/// has no such notes and no section.
fn about(ui: &mut Ui, item: Item) {
    let Item::Gallery(origin) = item else { return };
    widgets::separator(ui);
    widgets::panel_title(ui, text::ABOUT);
    let about = match origin {
        Origin::Preset(preset) => text::about(preset),
        Origin::BlankSheet => {
            widgets::note(ui, text::OWN_PLANE);
            return;
        }
    };
    let Some(about) = about else {
        widgets::note(ui, text::NO_NOTES);
        return;
    };
    if let Some(designer) = about.designer {
        widgets::number_readout(ui, text::DESIGNER, designer);
    }
    if let Some(record) = about.record {
        widgets::verdict(ui, text::RECORD, Tone::Guide);
        widgets::paragraph(ui, record);
    }
    widgets::verdict(ui, text::INSTRUCTIONS, Tone::Guide);
    for source in about.sources {
        widgets::paragraph(ui, source.title);
        widgets::note(ui, source.address);
    }
    widgets::verdict(ui, text::UNCERTAIN, Tone::Guide);
    widgets::note(ui, about.uncertain);
}

/// The walk through the fold steps: the paper after the step, the step's
/// kind in words, and the creases so far.
/// Returns the ids of the step buttons.
fn fold_steps(ui: &mut Ui, frame: &GalleryFrame<'_>, entry: &Entry, detail: &mut Detail) -> [Id; 2] {
    widgets::separator(ui);
    widgets::panel_title(ui, text::FOLD_STEPS);
    let plane = &entry.plane;
    let steps = &plane.program().steps;
    let folded = plane.folded_steps();
    detail.step = detail.step.min(folded);

    let width = ui.available_width();
    let size = Vec2::new(width, (width * STEP_PICTURE_SHAPE).round());
    let picture = frame.pictures.get(
        Slot::Small(Look::FIXED.len()),
        size,
        step_scene(entry, detail.step, f64::from(width / size.y)),
    );
    widgets::picture(ui, TestId::new("gallery-step-picture"), picture, size, text::STEP_PICTURE, None);

    let buttons = ui.horizontal(|ui| {
        let previous =
            widgets::tool_button(ui, TestId::new("gallery-step-previous"), text::PREVIOUS, false, detail.step > 0);
        if previous.clicked() {
            detail.step -= 1;
        }
        let next = widgets::tool_button(ui, TestId::new("gallery-step-next"), text::NEXT, false, detail.step < folded);
        if next.clicked() {
            detail.step += 1;
        }
        // A step button with the focus keeps it on the arrow keys, which
        // walk the steps (`keys`).
        let arrows = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
        [previous.id, next.id].map(|id| {
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, arrows));
            id
        })
    });
    let step = detail.step.checked_sub(1).and_then(|index| steps.get(index));
    widgets::paragraph(ui, &text::step_caption(detail.step, steps.len(), step));
    if detail.step == folded && folded < steps.len() {
        widgets::verdict(ui, &text::step_fails(folded), Tone::Problem);
    }
    widgets::note(ui, text::CREASES);
    crease_pattern(ui, entry, detail.step);
    buttons.inner
}

/// The unfolded sheet with the creases of the first `steps` steps and the
/// mirror line, drawn as the Fold step draws its crease pattern.
fn crease_pattern(ui: &mut Ui, entry: &Entry, steps: usize) {
    let Canvas { rect, painter, .. } = widgets::graph_paper(ui, theme::DRAWING_HEIGHT);
    let program = entry.plane.program();
    let creases: Vec<_> =
        entry.plane.packet_after(steps).creases().into_iter().map(|crease| (crease, Emphasis::Plain)).collect();
    let mirror = program.mirror.on_paper(&program.paper);
    paint_crease_pattern(&painter, rect, &program.paper, &creases, mirror.as_ref());
}
