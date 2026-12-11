//! The card with the measures of the line that waits: a field and a
//! slider for each point that lies at a measure along an edge.

use egui::{Align2, Pos2, Ui};
use paper_geom::DVec2;

use crate::fold_stage::pick::{Anchor, Picks};
use crate::fold_stage::propose::Draft;
use crate::fold_stage::text;
use crate::ui::number::{shown_number, typed_number};
use crate::ui::registry::{self, TestId};
use crate::ui::theme;
use crate::ui::widgets::{self, Tone, Unit};

/// The width of the card with the measures of a line, in points.
const MEASURE_WIDTH: f32 = 200.0;

/// The points of a line that lie at a measure, with their names.
fn measured_points(draft: &Draft) -> Vec<(usize, &'static str, Anchor)> {
    let names = match draft {
        Draft::PointOnto { .. } => [text::MEASURE_MOVING, text::MEASURE_TARGET],
        _ => [text::MEASURE_FIRST, text::MEASURE_SECOND],
    };
    let points = draft.points().into_iter().enumerate();
    points.filter(|(_, anchor)| anchor.measure.is_some()).map(|(end, anchor)| (end, names[end], anchor)).collect()
}

/// How the card lays out its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Each field with a slider under it.
    Sliders,
    /// The fields alone, side by side.
    Beside,
    /// The fields alone, under each other: as many as fit, the first
    /// point's first.
    Stacked(usize),
}

/// The margins above and below a card without sliders, together: on a
/// phone on its side the part of the view below the rows is 88 points
/// high, and a line of fields with its frame takes 76.
const COMPACT_MARGINS: f32 = 2.0 * theme::SPACE_1;

/// The sizes the card is laid out by.
struct Sizes {
    /// A field, with the gap under it.
    row: f32,
    /// The card's frame around its content, both sides together.
    frame: egui::Vec2,
}

impl Sizes {
    fn of(ui: &Ui) -> Sizes {
        let row = widgets::metrics(ui).control_height + theme::SPACE_2;
        Sizes { row, frame: egui::Vec2::splat(2.0 * theme::SPACE_3) }
    }

    fn with_sliders(&self, count: f32) -> egui::Vec2 {
        egui::vec2(MEASURE_WIDTH, count * 2.0 * self.row) + self.frame
    }

    fn beside(&self, count: f32) -> egui::Vec2 {
        egui::vec2(count * MEASURE_WIDTH + (count - 1.0) * theme::SPACE_3, self.row) + self.frame
    }

    fn stacked(&self, count: f32) -> egui::Vec2 {
        egui::vec2(MEASURE_WIDTH, count * self.row) + self.frame
    }

    /// Whether `count` fields stand side by side in a free part `width`
    /// points wide; the card keeps `SPACE_4` from its sides.
    fn fit_beside(&self, count: f32, width: f32) -> bool {
        self.beside(count).x <= width - 2.0 * theme::SPACE_4
    }

    /// The card's form for `count` fields in a free part of `free` points.
    /// One less than twice as high as the card with sliders has no room
    /// for them: the fields alone stay.
    fn form(&self, count: usize, free: egui::Vec2) -> Form {
        let n = count as f32;
        if free.y >= 2.0 * self.with_sliders(n).y {
            Form::Sliders
        } else if self.fit_beside(n, free.x) && free.y >= self.beside(n).y + COMPACT_MARGINS {
            Form::Beside
        } else {
            let fit = ((free.y - COMPACT_MARGINS - self.frame.y) / self.row).floor().max(0.0) as usize;
            Form::Stacked(fit.min(count))
        }
    }

    /// The height a free part `width` points wide needs for every field of
    /// `count`, without sliders, with the margins.
    fn every_field(&self, count: usize, width: f32) -> f32 {
        let n = count as f32;
        let fields = if self.fit_beside(n, width) { self.beside(n) } else { self.stacked(n) };
        fields.y + COMPACT_MARGINS
    }
}

/// The height the part of the view below the free rows keeps for the card
/// of the line `draft`, in a view `width` points wide: every field without
/// its slider, with the margins. 0 for a line with no point at a measure.
/// The note over the rows gives way to it, and the rows ask the shell for a
/// view that holds it (D37), so a sheet pulled up leaves the card room.
pub(super) fn room_below(ui: &Ui, draft: Draft, width: f32) -> f32 {
    match measured_points(&draft).len() {
        0 => 0.0,
        count => Sizes::of(ui).every_field(count, width),
    }
}

/// The card with the measures of the line that waits: for each of its
/// points that lies at a measure along an edge, a slider along the edge
/// and a field to type the distance in. Returns the line with a measure
/// changed. The card keeps to `free`, the part of the view below the free
/// rows: it never lies over a free button (finding 1 of the review R19).
/// Where `free` is low the fields stand alone, side by side where it is
/// wide enough, as on a phone on its side; where it holds no field there
/// is no card, and the points of the line still move by hand.
/// Test names: `measure-0` and `measure-1` for the sliders,
/// `measure-0-number` and `measure-1-number` for the fields.
pub(super) fn measure_card(
    ui: &mut Ui,
    free: egui::Rect,
    picks: &Picks,
    draft: Draft,
    to_window: &dyn Fn(DVec2) -> Option<Pos2>,
) -> Option<Draft> {
    let measured = measured_points(&draft);
    if measured.is_empty() {
        return None;
    }
    // The card hides none of the points it sets, where a corner of the
    // view allows it: the points of the line and the ends they are
    // measured from.
    let ends = measured.iter().filter_map(|(_, _, anchor)| anchor.measure.map(|measure| measure.from()));
    let points = draft.points().into_iter().map(|anchor| anchor.on_packet);
    let keep_clear: Vec<Pos2> = points.chain(ends).filter_map(to_window).collect();
    let sizes = Sizes::of(ui);
    let form = sizes.form(measured.len(), free.size());
    let fields = match form {
        Form::Sliders | Form::Beside => measured.len(),
        Form::Stacked(fit) => fit,
    };
    let measured: Vec<_> = measured.into_iter().take(fields).collect();
    if measured.is_empty() {
        return None;
    }
    let shown = measured.len() as f32;
    let size = match form {
        Form::Sliders => sizes.with_sliders(shown),
        Form::Beside => sizes.beside(shown),
        Form::Stacked(_) => sizes.stacked(shown),
    };
    let room = free.shrink(theme::SPACE_4);
    let corner = card_corner(room, size, &keep_clear);
    let card = |ui: &mut Ui| {
        let mut changed = None;
        for (end, name, anchor) in measured {
            let Some(measure) = anchor.measure else { continue };
            let mut millimetres = measure.length * 1000.0;
            let range = 0.0..=measure.edge.length() * 1000.0;
            let id = TestId::indexed("measure", end);
            let field = |ui: &mut Ui, millimetres: &mut f64| {
                number_field(ui, id.part("number"), name, millimetres, range.clone())
            };
            let mut moved = match form {
                Form::Beside => {
                    let place = egui::vec2(MEASURE_WIDTH, sizes.row - theme::SPACE_2);
                    ui.allocate_ui(place, |ui| field(ui, &mut millimetres)).inner
                }
                Form::Sliders | Form::Stacked(_) => field(ui, &mut millimetres),
            };
            if form == Form::Sliders {
                moved |= measure_slider(ui, id, &mut millimetres, range);
            }
            if moved {
                let moved = picks.measured(measure.with_length(millimetres / 1000.0));
                changed = Some(draft.with_point(end, moved));
            }
        }
        changed
    };
    widgets::overlay_of_width(ui, "fold-measure", free, corner, size.x - sizes.frame.x, |ui| match form {
        Form::Beside => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_3;
                card(ui)
            })
            .inner
        }
        Form::Sliders | Form::Stacked(_) => card(ui),
    })
}

/// A label with a field for a number of millimetres, as in the kit's
/// `number_slider`. It reads what the player types by [`typed_number`],
/// and says so under the field when that is no number; the distance then
/// stays. True if the player changed the number.
fn number_field(
    ui: &mut Ui,
    id: TestId,
    label: &str,
    millimetres: &mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> bool {
    let height = widgets::metrics(ui).control_height;
    let span = (range.end() - range.start()).abs();
    // What the player typed, if the field could not read it.
    let refused: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    let field = ui
        .horizontal(|ui| {
            ui.label(egui::RichText::new(label).color(theme::PENCIL));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().interact_size = egui::vec2(theme::NUMBER_FIELD_WIDTH, height);
                let unit = Unit::Millimetres;
                let field = egui::DragValue::new(millimetres)
                    .range(range)
                    .speed(span / 200.0)
                    .fixed_decimals(unit.decimals())
                    .custom_formatter(|value, _| shown_number(value, unit.decimals()))
                    .suffix(unit.suffix())
                    // A long typed text scrolls inside the field.
                    .clip_text(true)
                    // Read once, when the player is done typing.
                    .update_while_editing(false)
                    .custom_parser(|typed| {
                        let number = typed_number(typed);
                        if number.is_none() {
                            *refused.borrow_mut() = Some(typed.trim().to_owned());
                        }
                        number
                    });
                ui.add(field)
            })
            .inner
        })
        .inner;
    registry::record(ui, id, &field, true);
    // The note stays until the player changes the number or types again.
    let note = field.id.with("refused number");
    if let Some(typed) = refused.into_inner() {
        ui.data_mut(|data| data.insert_temp(note, typed));
    } else if field.changed() || field.gained_focus() {
        ui.data_mut(|data| data.remove_temp::<String>(note));
    }
    if let Some(typed) = ui.data(|data| data.get_temp::<String>(note)) {
        widgets::verdict(ui, &text::not_a_number(&typed), Tone::Problem);
    }
    field.changed()
}

/// The slider under a measure's field, along the whole width of the card.
/// A press on it gives it the keys, so that the arrows move the point
/// along its edge instead of walking through the steps. True if the player
/// moved it.
fn measure_slider(ui: &mut Ui, id: TestId, millimetres: &mut f64, range: std::ops::RangeInclusive<f64>) -> bool {
    let height = widgets::metrics(ui).control_height;
    let slider = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = height;
            ui.add(egui::Slider::new(millimetres, range).show_value(false).text(""))
        })
        .inner
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(text::MEASURE_NOTE);
    if slider.clicked() || slider.drag_started() {
        slider.request_focus();
    }
    registry::record(ui, id, &slider, true);
    slider.changed()
}

/// The corner of `room` for a card of `size` points that hides the fewest
/// of the places `keep_clear`: the first of top left, top right, bottom
/// left and bottom right that hides none, else the one that hides fewest.
fn card_corner(room: egui::Rect, size: egui::Vec2, keep_clear: &[Pos2]) -> Align2 {
    let corners = [Align2::LEFT_TOP, Align2::RIGHT_TOP, Align2::LEFT_BOTTOM, Align2::RIGHT_BOTTOM];
    let hidden = |corner: &Align2| {
        let card = corner.align_size_within_rect(size, room).expand(theme::SPACE_2);
        keep_clear.iter().filter(|at| card.contains(**at)).count()
    };
    corners.into_iter().min_by_key(hidden).unwrap_or(Align2::LEFT_TOP)
}
