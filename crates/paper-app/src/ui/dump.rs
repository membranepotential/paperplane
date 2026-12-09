//! Every piece of text a frame draws, read from egui's output before it
//! becomes triangles. Tests compare it with a stored list: a label that
//! vanishes, moves, or changes its colour or font shows up there exactly,
//! on every GPU and without one.

use egui::epaint::{ClippedShape, Shape, TextShape};
use egui::{Color32, FontFamily, Pos2, Rect};

/// One piece of text as drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownText {
    /// The text. If it was cut to fit, the part that shows, with its ellipsis.
    pub text: String,
    /// Its top left corner, in points.
    pub pos: Pos2,
    /// The size of its font, in points.
    pub size: f32,
    pub family: FontFamily,
    pub colour: Color32,
}

/// The visible text of `shapes`, in drawing order.
pub fn texts(shapes: &[ClippedShape]) -> Vec<ShownText> {
    let mut found = Vec::new();
    for clipped in shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut found);
    }
    found
}

fn collect(shape: &Shape, clip: Rect, found: &mut Vec<ShownText>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, clip, found)),
        Shape::Text(text) => found.extend(shown(text, clip)),
        _ => {}
    }
}

fn shown(shape: &TextShape, clip: Rect) -> Option<ShownText> {
    let galley = &shape.galley;
    let rect = Rect::from_min_size(shape.pos, galley.size());
    let format = &galley.job.sections.first()?.format;
    let colour = match (shape.override_text_color, format.color) {
        (Some(colour), _) => colour,
        (None, Color32::PLACEHOLDER) => shape.fallback_color,
        (None, colour) => colour,
    };
    let visible = clip.intersects(rect) && !galley.text().trim().is_empty() && colour.a() > 0;
    let text = match galley.elided {
        true => galley.rows.iter().map(|row| row.text()).collect::<Vec<_>>().join("\n"),
        false => galley.text().to_owned(),
    };
    visible.then(|| ShownText {
        text,
        pos: shape.pos,
        size: format.font_id.size,
        family: format.font_id.family.clone(),
        colour,
    })
}
