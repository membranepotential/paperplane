//! What the Fold and the Shape step both show beside the view: the step
//! list, the crease pattern, the readouts of the sheet and the balance
//! drawing.

use egui::{Painter, Pos2, Rect, Ui};
use paper_fold::{
    Asymmetry, Crease, FoldFailure, MirrorLine, Paper, PaperPoint, PlaneGeometry, SheetSize, preview_step,
};
use paper_geom::{DVec2, DVec3, Line2};

use super::steps::{Entry, What, entry_of};
use super::{Command, FoldState, Way, bench, text};
use crate::plane::{FlightReady, Plane};
use crate::ui::pen::Pen;
use crate::ui::registry::TestId;
use crate::ui::theme;
use crate::ui::widgets::{self, Canvas, Tone, Unit};

/// The list of entries. With `shown`, the Fold step: choosing a row shows
/// the paper after it, row 0 being the unfolded sheet, and the entry shown
/// last has its buttons under its row: delete it, or fold it the other
/// way. Without, the Shape step: the list only lists.
pub fn steps(ui: &mut Ui, state: &FoldState, plane: &Plane, shown: Option<usize>) -> Option<Command> {
    let entries = &state.insight.entries;
    if entries.is_empty() {
        widgets::note(ui, text::BLANK_SHEET);
        return None;
    }
    let folded = plane.folded_steps();
    let mut command = None;
    if let Some(shown) = shown {
        command = walk_buttons(ui, shown, folded);
        if widgets::list_row(ui, TestId::indexed("fold-step", 0), 0, text::UNFOLDED, shown == 0).clicked() {
            command = Some(Command::Show(0));
        }
    }
    let failed = plane.fold_failure().and_then(|failure| match failure {
        FoldFailure::Step { step, error } => Some((*step, error)),
        FoldFailure::Paper(_) => None,
    });
    for (index, entry) in entries.iter().enumerate() {
        let name = text::entry(entry.what);
        let fails = failed.filter(|(step, _)| entry.steps.contains(step));
        let waits = failed.is_some_and(|(step, _)| entry.steps.start > step);
        let label = match (fails.is_some(), waits) {
            (true, _) => format!("{name}: {}", text::CANNOT_FOLD),
            (false, true) => format!("{name} {}", text::WAITS),
            (false, false) => name.to_owned(),
        };
        let selected = shown.is_some_and(|shown| entry.steps.start < shown && shown <= entry.steps.end);
        let id = TestId::indexed("fold-step", entry.steps.end);
        if widgets::list_row(ui, id, index + 1, &label, selected).clicked() && shown.is_some() {
            command = Some(Command::Show(entry.steps.end));
        }
        if selected && fails.is_none() {
            command = edit_buttons(ui, entry).or(command);
        }
        if let Some((_, error)) = fails {
            widgets::verdict(ui, text::stale_step(error), Tone::Problem);
            if shown.is_some()
                && widgets::tool_button(ui, TestId::new("step-delete-failed"), text::DELETE_FAILED, false, true)
                    .clicked()
            {
                command = Some(Command::Delete(entry.steps.clone()));
            }
        }
    }
    command
}

/// Previous and Next, which step through the program.
fn walk_buttons(ui: &mut Ui, shown: usize, folded: usize) -> Option<Command> {
    ui.horizontal(|ui| {
        let back = widgets::tool_button(ui, TestId::new("fold-previous"), text::PREVIOUS, false, shown > 0);
        let back = back.on_hover_text(text::PREVIOUS_TIP).clicked();
        let forward = widgets::tool_button(ui, TestId::new("fold-next"), text::NEXT, false, shown < folded);
        let forward = forward.on_hover_text(text::NEXT_TIP).clicked();
        match (back, forward) {
            (true, _) => Some(Command::Walk(Way::Back)),
            (false, true) => Some(Command::Walk(Way::Forward)),
            (false, false) => None,
        }
    })
    .inner
}

/// Delete and turn, for the entry shown last.
fn edit_buttons(ui: &mut Ui, entry: &Entry) -> Option<Command> {
    ui.horizontal_wrapped(|ui| {
        let mut command = None;
        if widgets::tool_button(ui, TestId::new("step-delete"), text::DELETE, false, true)
            .on_hover_text(text::DELETE_TIP)
            .clicked()
        {
            command = Some(Command::Delete(entry.steps.clone()));
        }
        if let What::Fold(direction) | What::Pair(direction) = entry.what
            && widgets::tool_button(ui, TestId::new("step-turn"), text::turn(direction), false, true).clicked()
        {
            command = Some(Command::Turn(entry.steps.clone()));
        }
        command
    })
    .inner
}

/// How a crease is drawn in the crease pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    Plain,
    /// A crease of the entry shown last: on a stroke of `marker`.
    Newest,
}

/// Where the unfolded sheet lies in a drawing: as large as fits, in the
/// middle, the sheet's `+y` up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetInDrawing {
    origin: Pos2,
    scale: f32,
}

impl SheetInDrawing {
    pub fn fitted(rect: Rect, size: SheetSize) -> SheetInDrawing {
        let inner = rect.shrink(theme::SPACE_3);
        let (width, height) = (size.width as f32, size.height as f32);
        let scale = (inner.width() / width).min(inner.height() / height);
        SheetInDrawing { origin: inner.center() - egui::vec2(width, -height) * scale / 2.0, scale }
    }

    /// Where a point of the sheet is drawn. Paper `y` runs up, the screen's down.
    pub fn at(&self, point: DVec2) -> Pos2 {
        self.origin + egui::vec2(point.x as f32, -(point.y as f32)) * self.scale
    }
}

/// Paints a crease pattern (D18 "The three drawings"): the outline of the
/// unfolded sheet, its creases in the pens of origami diagrams, and the
/// mirror line in pencil. It needs nothing of the fold screen, so that any
/// screen can show the pattern of a plane.
pub fn paint_crease_pattern(
    painter: &Painter,
    rect: Rect,
    paper: &Paper,
    creases: &[(Crease, Emphasis)],
    mirror: Option<&Line2>,
) {
    let sheet = SheetInDrawing::fitted(rect, paper.size);
    let outline = paper.outline();
    if let Some(mirror) = mirror
        && let Some((enter, exit)) = outline.line_interval(mirror)
    {
        // The mirror line reaches a little over the sheet, as a centre line
        // does in a technical drawing.
        let over = f64::from(theme::SPACE_2 / sheet.scale);
        Pen::PENCIL.paint(painter, &[sheet.at(mirror.at(enter - over)), sheet.at(mirror.at(exit + over))]);
    }
    for (crease, emphasis) in creases {
        if *emphasis == Emphasis::Newest {
            Pen::MARKER.paint(painter, &[sheet.at(crease.from), sheet.at(crease.to)]);
        }
    }
    let corners: Vec<Pos2> = outline.vertices().iter().map(|&corner| sheet.at(corner)).collect();
    painter.add(egui::Shape::closed_line(corners, Pen::INK.stroke()));
    for (crease, _) in creases {
        Pen::crease(crease.kind).paint(painter, &[sheet.at(crease.from), sheet.at(crease.to)]);
    }
}

/// The creases of the paper after `shown` steps, those of the entry shown
/// last marked as the newest.
fn creases_shown(plane: &Plane, entries: &[Entry], shown: usize) -> Vec<(Crease, Emphasis)> {
    let before = shown.checked_sub(1).and_then(|step| entry_of(entries, step)).map(|at| entries[at].steps.start);
    let earlier = before.map_or_else(Vec::new, |before| plane.packet_after(before).creases());
    // A crease the entry made lies on no crease of the same kind from before.
    let is_old = |crease: &Crease| {
        let middle = (crease.from + crease.to) / 2.0;
        earlier.iter().any(|old| old.kind == crease.kind && distance_to_segment(middle, old.from, old.to) < 1e-6)
    };
    let creases = plane.packet_after(shown).creases();
    let emphasis =
        |crease: &Crease| if before.is_some() && !is_old(crease) { Emphasis::Newest } else { Emphasis::Plain };
    creases.into_iter().map(|crease| (crease, emphasis(&crease))).collect()
}

fn distance_to_segment(point: DVec2, from: DVec2, to: DVec2) -> f64 {
    let along = to - from;
    let share = ((point - from).dot(along) / along.length_squared().max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    point.distance(from + along * share)
}

/// The crease pattern of the paper after `shown` steps.
pub fn crease_pattern(ui: &mut Ui, state: &FoldState, plane: &Plane, shown: usize) {
    let Canvas { rect, painter, .. } = widgets::graph_paper(ui, theme::DRAWING_HEIGHT);
    let program = plane.program();
    let creases = creases_shown(plane, &state.insight.entries, shown);
    let mirror = program.mirror.on_paper(&program.paper);
    paint_crease_pattern(&painter, rect, &program.paper, &creases, mirror.as_ref());
    ui.add_space(theme::SPACE_1);
    widgets::note(ui, text::PATTERN_LEGEND);
}

/// The line of the step at `step` on the unfolded sheet, as two points of
/// the paper: what "Set as mirror line" takes. `None` if the step cannot be
/// folded.
fn line_on_paper(plane: &Plane, step: usize) -> Option<(PaperPoint, PaperPoint)> {
    let packet = plane.packet_after(step);
    let line = preview_step(packet, plane.program().steps.get(step)?).ok()?.line.line;
    // The longest stretch of the line on one facet; a line across several
    // layers is straight on each, but not from one to the next.
    let stretches = packet.facets().iter().filter_map(|facet| {
        let (enter, exit) = facet.packet_outline().line_interval(&line)?;
        Some((facet, enter, exit))
    });
    let (facet, enter, exit) = stretches.max_by(|a, b| (a.2 - a.1).total_cmp(&(b.2 - b.1)))?;
    let on_paper = |along: f64| PaperPoint(facet.placement.inverse().apply(line.at(along)));
    Some((on_paper(enter), on_paper(exit)))
}

/// The readouts of the sheet, whether the plane is symmetric, and the
/// mirror line. `shown` is the number of steps of the paper in the view.
pub fn sheet(ui: &mut Ui, state: &FoldState, plane: &Plane, shown: usize) -> Option<Command> {
    let program = plane.program();
    let paper = program.paper;
    widgets::number_readout(ui, text::SIZE, &sheet_size(paper.size));
    widgets::number_readout(ui, text::PAPER, &Unit::GramsPerSquareMetre.format(paper.grammage.gsm()));
    widgets::number_readout(ui, text::MASS, &Unit::Grams.format(paper.mass() * 1000.0));
    let layers = plane.flat_after(shown).map_or(1, |flat| bench::layers(flat));
    widgets::number_readout(ui, text::LAYERS, &layers.to_string());
    widgets::number_readout(ui, text::THICKNESS, &text::millimetres(f64::from(layers) * paper.thickness.mm()));
    if let Ok(ready) = plane.flight_ready() {
        let (length, span) = size_of(ready.geometry());
        widgets::number_readout(ui, text::LENGTH, &Unit::Millimetres.format(length * 1000.0));
        widgets::number_readout(ui, text::SPAN, &Unit::Millimetres.format(span * 1000.0));
    }

    let mut command = None;
    let entries = &state.insight.entries;
    if let Some(symmetry) = &state.insight.symmetry {
        ui.add_space(theme::SPACE_1);
        match symmetry.broken {
            None => widgets::verdict(ui, text::SYMMETRIC, Tone::Guide),
            Some(broken) => {
                // Entries are numbered as the step list numbers them.
                let entry = |step: usize| entry_of(entries, step).map_or(step, |at| at) + 1;
                widgets::verdict(ui, &text::not_symmetric(broken, entry), Tone::Problem);
                let step = match broken {
                    Asymmetry::Step { step } | Asymmetry::Hinges { step, .. } => Some(step),
                    Asymmetry::Bend { .. } => None,
                };
                let row = step.and_then(|step| entry_of(entries, step)).map(|at| entries[at].steps.end);
                if let Some(row) = row
                    && widgets::tool_button(ui, TestId::new("symmetry-show"), text::SHOW_IT, false, true).clicked()
                {
                    command = Some(Command::Show(row));
                }
            }
        }
    }

    ui.add_space(theme::SPACE_1);
    let centre = program.mirror == MirrorLine::LongCentreLine;
    widgets::note(ui, if centre { text::MIRROR_CENTRE } else { text::MIRROR_CHOSEN });
    // The entry shown last can become the mirror line, if it is one line.
    let last = shown.checked_sub(1).and_then(|step| entry_of(entries, step)).map(|at| &entries[at]);
    let candidate =
        last.filter(|entry| entry.steps.len() == 1).and_then(|entry| line_on_paper(plane, entry.steps.start));
    if let Some((from, to)) = candidate
        && program.mirror != MirrorLine::Through(from, to)
        && widgets::tool_button(ui, TestId::new("mirror-set"), text::SET_MIRROR, false, true)
            .on_hover_text(text::SET_MIRROR_TIP)
            .clicked()
    {
        command = Some(Command::MirrorLine(MirrorLine::Through(from, to)));
    }
    if !centre && widgets::tool_button(ui, TestId::new("mirror-centre"), text::MIRROR_BACK, false, true).clicked() {
        command = Some(Command::MirrorLine(MirrorLine::LongCentreLine));
    }
    command
}

fn sheet_size(size: SheetSize) -> String {
    if size == SheetSize::A4 {
        "A4".to_owned()
    } else if size == SheetSize::LETTER {
        "Letter".to_owned()
    } else {
        format!("{:.0} × {}", size.width * 1000.0, Unit::Millimetres.format(size.height * 1000.0))
    }
}

/// The corners of the box around a shaped plane, in its own frame.
fn extent(geometry: &PlaneGeometry) -> (DVec3, DVec3) {
    let corners = geometry.panels().iter().flat_map(|panel| panel.outline().iter().copied());
    corners.fold((DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)), |(min, max), corner| {
        (min.min(corner), max.max(corner))
    })
}

/// Length from nose to tail and span from wing tip to wing tip, in metres.
pub fn size_of(geometry: &PlaneGeometry) -> (f64, f64) {
    let (min, max) = extent(geometry);
    ((max.x - min.x).max(0.0), (max.z - min.z).max(0.0))
}

/// The centre of mass of a shaped plane, in its own frame.
pub fn centre_of_mass(geometry: &PlaneGeometry) -> Option<DVec3> {
    let mass = geometry.mass();
    let weighted: DVec3 = geometry.panels().iter().map(|panel| panel.centroid() * geometry.panel_mass(panel)).sum();
    (mass > 0.0).then(|| weighted / mass)
}

/// The balance drawing: the shaped plane from the side, the nose to the
/// left, with its centre of mass. The centre of pressure joins it when the
/// flight model reports it.
pub fn balance(ui: &mut Ui, plane: &Plane) {
    let Ok(geometry) = plane.flight_ready().map(FlightReady::geometry) else {
        widgets::note(ui, text::BALANCE_NEEDS_A_PLANE);
        return;
    };
    let canvas = widgets::graph_paper(ui, theme::DRAWING_HEIGHT / 2.0);
    let (min, max) = extent(geometry);
    let inner = canvas.rect.shrink(theme::SPACE_3);
    let size = (max - min).max(DVec3::splat(1e-6));
    let scale = (inner.width() / size.x as f32).min(inner.height() / size.y as f32);
    let middle = (min + max) / 2.0;
    let at = |point: DVec3| {
        let offset = point - middle;
        inner.center() + egui::vec2(-(offset.x as f32), -(offset.y as f32)) * scale
    };
    for panel in geometry.panels() {
        let corners: Vec<Pos2> = panel.outline().iter().map(|&corner| at(corner)).collect();
        canvas.painter.add(egui::Shape::closed_line(corners, Pen::PENCIL.stroke()));
    }
    if let Some(centre) = centre_of_mass(geometry) {
        let mark = at(centre);
        widgets::paint_mark(&canvas.painter, mark, crate::screen::MarkKind::SnapTarget);
        widgets::note(ui, text::BALANCE_LEGEND);
        let from_nose = max.x - centre.x;
        widgets::number_readout(ui, text::MASS_FROM_NOSE, &Unit::Millimetres.format(from_nose * 1000.0));
    }
    widgets::note(ui, text::BALANCE_LATER);
}

#[cfg(test)]
mod tests {
    use paper_fold::{CreaseKind, Preset};

    use super::*;
    use crate::plane::Origin;

    #[test]
    fn the_sheet_fills_its_drawing_and_keeps_its_shape() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(240.0, 168.0));
        let sheet = SheetInDrawing::fitted(rect, SheetSize::A4);
        let (bottom_left, top_right) = (sheet.at(DVec2::ZERO), sheet.at(DVec2::new(0.21, 0.297)));
        assert!((top_right.y - (rect.top() + theme::SPACE_3)).abs() < 1e-3, "the long side fills the height");
        assert!(bottom_left.y > top_right.y && bottom_left.x < top_right.x, "paper y runs up");
        let (width, height) = (top_right.x - bottom_left.x, bottom_left.y - top_right.y);
        assert!((width / height - 0.21 / 0.297).abs() < 1e-4);
        assert!(((bottom_left.x + top_right.x) / 2.0 - rect.center().x).abs() < 1e-3, "in the middle");
    }

    #[test]
    fn the_creases_of_the_entry_shown_last_are_the_newest() {
        let plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        let mut state = FoldState::default();
        state.insight.refresh(&plane);
        // After the first pair of corner folds: its two creases are new, the
        // guide line down the middle is not.
        let shown = creases_shown(&plane, &state.insight.entries, 3);
        let newest: Vec<&Crease> =
            shown.iter().filter(|(_, emphasis)| *emphasis == Emphasis::Newest).map(|(crease, _)| crease).collect();
        assert_eq!(newest.len(), 2, "{shown:?}");
        assert!(newest.iter().all(|crease| crease.kind == CreaseKind::Valley));
        assert!(
            shown.iter().any(|(crease, emphasis)| crease.kind == CreaseKind::Guide && *emphasis == Emphasis::Plain)
        );
        assert!(creases_shown(&plane, &state.insight.entries, 0).is_empty());
    }

    #[test]
    fn the_centre_fold_of_the_dart_gives_the_centre_line_as_a_mirror_line() {
        let plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        let (from, to) = line_on_paper(&plane, 5).expect("the centre fold folds");
        assert!((from.0.x - 0.105).abs() < 1e-9 && (to.0.x - 0.105).abs() < 1e-9, "{from:?} {to:?}");
        assert!((from.0.y - to.0.y).abs() > 0.1);
    }

    #[test]
    fn the_dart_is_about_as_long_as_its_sheet_and_its_mass_lies_inside_it() {
        let plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        let geometry = plane.flight_ready().expect("the dart shapes").geometry();
        let (length, span) = size_of(geometry);
        // Measured along the root of the wings, which runs at a slant to
        // the long edge of the sheet.
        assert!(length > 0.28 && length < 0.33, "{length}");
        assert!(span > 0.05 && span < 0.21, "{span}");
        let (min, max) = extent(geometry);
        let centre = centre_of_mass(geometry).expect("the dart has mass");
        assert!(centre.x > min.x && centre.x < max.x, "between nose and tail: {centre}");
    }
}
