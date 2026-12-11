//! Rendered pictures (`crate::pictures`) in the interface: the card of a
//! plane in the gallery, and a large picture with its caption.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::{
    Color32, CornerRadius, CursorIcon, FontId, Galley, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo,
};

use super::base::paint_focus;
use super::prose::{Tone, note};
use crate::pictures::PictureState;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;

/// A plane in the gallery: its picture, its name, and its kind and one line
/// of description where the plane has them. `current` marks the plane that
/// is open. The whole card is one button.
pub fn plane_card(
    ui: &mut Ui,
    id: TestId,
    picture: PictureState,
    name: &str,
    kind: Option<&str>,
    description: Option<&str>,
    current: bool,
) -> Response {
    plane_card_with(ui, id, picture, &PlaneCard { kind, description, current, ..PlaneCard::named(name) })
}

/// What a [`plane_card_with`] says below its picture. Build it from
/// [`PlaneCard::named`], so that a field added later breaks no caller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneCard<'a> {
    pub name: &'a str,
    pub kind: Option<&'a str>,
    pub description: Option<&'a str>,
    /// Whether the description is ordinary or names a problem, such as a
    /// plane that cannot be folded: a problem is written in `mountain` red.
    pub tone: Tone,
    /// Values in a row below the text, each over its label, such as the
    /// distance and the time of the plane's best flight: label, then value.
    pub readouts: &'a [(&'a str, &'a str)],
    /// Marks the plane that is open.
    pub current: bool,
}

impl<'a> PlaneCard<'a> {
    /// A card with the name only.
    pub fn named(name: &'a str) -> Self {
        PlaneCard { name, kind: None, description: None, tone: Tone::Guide, readouts: &[], current: false }
    }
}

/// [`plane_card`] with everything a card can say: also a row of readouts,
/// and a description that names a problem.
pub fn plane_card_with(ui: &mut Ui, id: TestId, picture: PictureState, card: &PlaneCard<'_>) -> Response {
    let PlaneCard { name, kind, description, tone, readouts, current } = *card;
    let width = theme::PLANE_CARD_WIDTH.min(ui.available_width());
    let inner = width - 2.0 * theme::SPACE_2;
    let painter = ui.painter().clone();
    let name_galley = painter.layout(name.to_owned(), FontId::new(theme::TEXT_BODY, theme::bold()), theme::INK, inner);
    let small = |text: &str, colour: Color32| {
        painter.layout(text.to_owned(), FontId::proportional(theme::TEXT_SMALL), colour, inner)
    };
    let description_colour = match tone {
        Tone::Guide => theme::PENCIL,
        Tone::Problem => theme::MOUNTAIN,
    };
    let lines: Vec<Arc<Galley>> = kind
        .map(|kind| small(kind, theme::PENCIL))
        .into_iter()
        .chain(description.map(|description| small(description, description_colour)))
        .collect();
    let text_height = name_galley.size().y + lines.iter().map(|line| line.size().y + theme::SPACE_1).sum::<f32>();
    // Each readout: its value in bold over its label, in a column of its own.
    let column = inner / readouts.len().max(1) as f32;
    let readouts: Vec<(Arc<Galley>, Arc<Galley>)> = readouts
        .iter()
        .map(|(label, value)| {
            let value =
                painter.layout((*value).to_owned(), FontId::new(theme::TEXT_BODY, theme::bold()), theme::INK, column);
            (value, small(label, theme::PENCIL))
        })
        .collect();
    let readouts_height =
        readouts.iter().map(|(value, label)| theme::SPACE_2 + value.size().y + label.size().y).fold(0.0, f32::max);
    let height = theme::PLANE_CARD_PICTURE + text_height + readouts_height + 3.0 * theme::SPACE_2;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, current, name));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let active = response.hovered() || response.is_pointer_button_down_on();
        let border = if active { theme::INK } else { theme::GRID };
        painter.rect(
            rect,
            CornerRadius::same(theme::CORNER),
            theme::PAPER,
            Stroke::new(theme::HAIRLINE, border),
            StrokeKind::Inside,
        );
        let frame = Rect::from_min_size(rect.min, Vec2::new(width, theme::PLANE_CARD_PICTURE)).shrink(theme::HAIRLINE);
        paint_picture(ui, frame, picture);
        let mut top = frame.bottom() + theme::SPACE_2;
        let left = rect.left() + theme::SPACE_2;
        if current {
            // Highlighter behind the name of the open plane.
            let behind = Rect::from_min_size(Pos2::new(left, top), name_galley.size()).expand(theme::SPACE_1 / 2.0);
            painter.rect_filled(behind, CornerRadius::same(theme::CORNER), theme::MARKER);
        }
        let advance = name_galley.size().y;
        painter.galley(Pos2::new(left, top), name_galley, theme::INK);
        top += advance;
        for line in lines {
            let advance = line.size().y;
            painter.galley(Pos2::new(left, top + theme::SPACE_1), line, theme::PENCIL);
            top += advance + theme::SPACE_1;
        }
        top += theme::SPACE_2;
        for (index, (value, label)) in readouts.into_iter().enumerate() {
            let at = Pos2::new(left + index as f32 * column, top);
            let advance = value.size().y;
            painter.galley(at, value, theme::INK);
            painter.galley(at + Vec2::new(0.0, advance), label, theme::PENCIL);
        }
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, true);
    response
}

/// A large rendered picture, `size` points, with one line of caption below
/// it if `caption` is given, such as the picture of a plane the player
/// turns. Plain paper until the picture is ready. The response is the
/// picture's: it senses clicks and drags, which the caller gives a meaning,
/// and can take the keyboard focus. `name` is its accessible name.
pub fn picture(
    ui: &mut Ui,
    id: TestId,
    picture: PictureState,
    size: Vec2,
    name: &str,
    caption: Option<&str>,
) -> Response {
    // A window smaller than the layout's margins leaves no room.
    let (rect, response) = ui.allocate_exact_size(size.max(Vec2::ZERO), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, name));
    if ui.is_rect_visible(rect) {
        paint_picture(ui, rect, picture);
        let border = if response.has_focus() { theme::INK } else { theme::GRID };
        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(theme::HAIRLINE, border), StrokeKind::Inside);
        paint_focus(ui, &response);
    }
    registry::record(ui, id, &response, true);
    if let Some(caption) = caption {
        note(ui, caption);
    }
    response
}

/// A rendered picture in `rect`, or plain paper until it is ready.
fn paint_picture(ui: &Ui, rect: Rect, picture: PictureState) {
    match picture {
        PictureState::Ready(picture) => {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter().image(picture.texture, rect, uv, Color32::WHITE);
            registry::record_picture(ui.ctx(), rect.intersect(ui.clip_rect()));
        }
        PictureState::Pending => {
            ui.painter().rect_filled(rect, CornerRadius::ZERO, theme::GRID.gamma_multiply(theme::GRID_MINOR_OPACITY));
        }
    }
}
