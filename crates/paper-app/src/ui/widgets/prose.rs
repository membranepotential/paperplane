//! Text: titles, paragraphs, notes, verdicts, the hint line, readouts of a
//! value, and the result of a flight.

use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, TextStyle, Ui, Vec2};

use crate::ui::theme;

/// The title of a panel or of a section in it.
pub fn panel_title(ui: &mut Ui, title: &str) {
    ui.label(egui::RichText::new(title).text_style(TextStyle::Heading));
}

/// A `GRID` line across the panel: separates sections, which have no border
/// or shadow of their own (D18).
pub fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::SPACE_2), Sense::hover());
    let y = ui.painter().round_to_pixel_center(rect.center().y);
    ui.painter().hline(rect.x_range(), y, Stroke::new(theme::HAIRLINE, theme::GRID));
}

/// A paragraph of body text.
pub fn paragraph(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(theme::INK)).wrap());
}

/// A line of secondary text.
pub fn note(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(theme::PENCIL)).wrap());
}

/// A one-sentence judgement in bold, such as "Nose-heavy: will dive" under
/// the balance drawing. A problem is written in `mountain` red.
pub fn verdict(ui: &mut Ui, text: &str, tone: Tone) {
    let text = egui::RichText::new(text).family(theme::bold()).color(tone.colour());
    ui.add(egui::Label::new(text).wrap());
}

/// A label on the left and a value with its unit on the right, for a value
/// that stands still, such as the mass of the sheet.
pub fn number_readout(ui: &mut Ui, label: &str, value: &str) {
    readout(ui, label, value, FontId::proportional(theme::TEXT_BODY));
}

/// [`number_readout`] for a number that changes while the player watches,
/// such as the distance during a flight: set in B612 Mono, so the digits do
/// not shift sideways (D18 "Type").
pub fn live_readout(ui: &mut Ui, label: &str, value: &str) {
    readout(ui, label, value, theme::live_number());
}

/// A label and a value in one row, the value at the right. Where both do
/// not fit side by side, the label wraps in the room the value leaves; where
/// a word of the label does not fit there either, the value goes on a line
/// of its own below the label. The value never covers the label.
fn readout(ui: &mut Ui, label: &str, value: &str, font: FontId) {
    let label_text = egui::RichText::new(label).color(theme::PENCIL);
    let value_text = egui::RichText::new(value).font(font.clone()).color(theme::INK);
    let row = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let label_font = TextStyle::Body.resolve(ui.style());
    let width_of = |text: &str, font: &FontId| {
        ui.ctx().fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), theme::INK).size().x)
    };
    let room = row - width_of(value, &font) - gap;
    let longest_word = label.split_whitespace().map(|word| width_of(word, &label_font)).fold(0.0, f32::max);
    if width_of(label, &label_font) <= room {
        ui.horizontal(|ui| {
            ui.label(label_text);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(value_text));
        });
    } else if longest_word <= room {
        ui.horizontal_top(|ui| {
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(egui::Label::new(label_text).wrap());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| ui.label(value_text));
        });
    } else {
        ui.add(egui::Label::new(label_text).wrap());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(value_text));
    }
}

/// The result of a flight (D18 "Landed"): each value in large type over its
/// label, one sentence that names what happened, and a tip if there is one.
/// Without values the card starts with the sentence. Put it into an
/// [`overlay`](super::overlay) or a panel and add the buttons below it.
pub fn result_card(ui: &mut Ui, values: &[(&str, &str)], sentence: &str, tip: Option<&str>) {
    if !values.is_empty() {
        values_row(ui, values);
    }
    paragraph(ui, sentence);
    if let Some(tip) = tip {
        note(ui, tip);
    }
}

/// The values of a result card side by side, each over its label.
fn values_row(ui: &mut Ui, values: &[(&str, &str)]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_6;
        for (label, value) in values {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(egui::RichText::new(*value).text_style(theme::result_style()).color(theme::INK));
                ui.label(egui::RichText::new(*label).text_style(TextStyle::Small).color(theme::PENCIL));
            });
        }
    });
}

/// Whether a text is ordinary guidance or explains a problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Guide,
    Problem,
}

impl Tone {
    fn colour(self) -> Color32 {
        match self {
            Tone::Guide => theme::INK,
            Tone::Problem => theme::MOUNTAIN,
        }
    }
}

/// The hint text above the tool row. It wraps into as many lines as `rect`
/// is high: one in the wide layout, two in the narrow one, where a line is
/// short. What still does not fit is cut with an ellipsis, because a
/// further line would run into the tools.
pub fn hint_line(ui: &mut Ui, rect: Rect, text: &str, tone: Tone) {
    let colour = tone.colour();
    let (font, rows) = hint_rows(ui, rect);
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, colour, rect.width());
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    let galley = ui.painter().layout_job(job);
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter().with_clip_rect(rect).galley(Pos2::new(rect.left(), top), galley, colour);
}

/// Whether [`hint_line`] shows `text` whole in `rect`, with nothing cut.
pub fn hint_fits(ui: &Ui, rect: Rect, text: &str) -> bool {
    let (font, rows) = hint_rows(ui, rect);
    ui.painter().layout(text.to_owned(), font, theme::INK, rect.width()).rows.len() <= rows
}

/// The font of the hint line, and how many of its lines `rect` holds.
fn hint_rows(ui: &Ui, rect: Rect) -> (FontId, usize) {
    let font = FontId::proportional(theme::TEXT_BODY);
    let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
    (font, ((rect.height() / row_height).floor() as usize).max(1))
}
