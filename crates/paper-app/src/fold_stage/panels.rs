//! What the Fold and the Shape step both show beside the view: the step
//! list, the crease pattern, the readouts of the sheet and the balance
//! drawing.

use egui::{Painter, Pos2, Rect, Ui};
use paper_flight::{Balance, BalanceVerdict};
use paper_fold::{Asymmetry, Crease, FoldFailure, MirrorLine, Paper, PlaneGeometry, SheetSize, ViewFrom};
use paper_geom::{DVec2, DVec3, Line2};

use super::steps::{Entry, What, entry_of};
use super::{Command, FoldState, Way, bench, text};
use crate::plane::{FlightReady, Plane};
use crate::throw_stage::text as flight_text;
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
        command = walk_buttons(ui, state, shown, folded);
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
        // The paper after a step that is not folded cannot be shown: a
        // press on its row does nothing, and a press on the row of the
        // step that stops it shows the paper before that step.
        let reachable = entry.steps.end.min(failed.map_or(usize::MAX, |(step, _)| step));
        if widgets::list_row(ui, id, index + 1, &label, selected).clicked() && shown.is_some() && !waits {
            command = Some(Command::Show(reachable));
        }
        if selected && fails.is_none() {
            command = edit_buttons(ui, entry, state.sight.turns).or(command);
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
fn walk_buttons(ui: &mut Ui, state: &FoldState, shown: usize, folded: usize) -> Option<Command> {
    ui.horizontal_wrapped(|ui| {
        let back = widgets::tool_button(ui, TestId::new("fold-previous"), text::PREVIOUS, false, shown > 0);
        let back = back.on_hover_text(text::PREVIOUS_TIP).clicked();
        let forward = widgets::tool_button(ui, TestId::new("fold-next"), text::NEXT, false, shown < folded);
        let forward = forward.on_hover_text(text::NEXT_TIP).clicked();
        let turned = state.side == ViewFrom::Below;
        let over = widgets::tool_button(ui, TestId::new("fold-turn-over"), text::TURN_OVER, turned, true);
        let over = over.on_hover_text(text::TURN_OVER_TIP).clicked();
        match (back, forward, over) {
            (true, _, _) => Some(Command::Walk(Way::Back)),
            (false, true, _) => Some(Command::Walk(Way::Forward)),
            (false, false, true) => Some(Command::TurnOver),
            (false, false, false) => None,
        }
    })
    .inner
}

/// Delete and turn, for the entry shown last.
fn edit_buttons(ui: &mut Ui, entry: &Entry, turns: bool) -> Option<Command> {
    ui.horizontal_wrapped(|ui| {
        let mut command = None;
        if widgets::tool_button(ui, TestId::new("step-delete"), text::DELETE, false, true)
            .on_hover_text(text::DELETE_TIP)
            .clicked()
        {
            command = Some(Command::Delete(entry.steps.clone()));
        }
        // Offered only where the paper folds with the fold made the other
        // way: the engine was asked.
        if let (true, What::Fold(direction) | What::Pair(direction)) = (turns, entry.what)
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

/// The crease pattern of the paper in the view.
pub fn crease_pattern(ui: &mut Ui, state: &FoldState, plane: &Plane) {
    let Canvas { rect, painter, .. } = widgets::graph_paper(ui, theme::DRAWING_HEIGHT);
    let program = plane.program();
    let mirror = program.mirror.on_paper(&program.paper);
    paint_crease_pattern(&painter, rect, &program.paper, &state.sight.creases, mirror.as_ref());
    ui.add_space(theme::SPACE_1);
    widgets::note(ui, text::PATTERN_LEGEND);
}

/// What the readouts of the sheet measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measured {
    /// The Fold step: the flat paper after this many steps.
    Packet(usize),
    /// The Shape step: the shaped plane.
    ShapedPlane,
}

/// The readouts of the sheet, whether the plane is symmetric, and the
/// mirror line. Every number describes the paper in the view: the layers
/// and the size of the packet shown in the Fold step, of the shaped plane
/// in the Shape step. The mass is that of the sheet, which no fold changes.
pub fn sheet(ui: &mut Ui, state: &FoldState, plane: &Plane, measured: Measured) -> Option<Command> {
    let program = plane.program();
    let paper = program.paper;
    widgets::number_readout(ui, text::SIZE, &sheet_size(paper.size));
    widgets::number_readout(ui, text::PAPER, &Unit::GramsPerSquareMetre.format(paper.grammage.gsm()));
    widgets::number_readout(ui, text::MASS, &Unit::Grams.format(paper.mass() * 1000.0));
    let layers = state.sight.layers.max(1);
    widgets::number_readout(ui, text::LAYERS, &layers.to_string());
    widgets::number_readout(ui, text::THICKNESS, &text::millimetres(layers as f64 * paper.thickness.mm()));
    let millimetres = |metres: f64| Unit::Millimetres.format(metres * 1000.0);
    match measured {
        Measured::Packet(shown) => {
            let (min, max) = bench::extent(plane.packet_after(shown));
            widgets::number_readout(ui, text::LENGTH, &millimetres(max.y - min.y));
            widgets::number_readout(ui, text::WIDTH, &millimetres(max.x - min.x));
        }
        Measured::ShapedPlane => {
            if let Ok(ready) = plane.flight_ready() {
                let (length, span) = size_of(ready.geometry());
                widgets::number_readout(ui, text::LENGTH, &millimetres(length));
                widgets::number_readout(ui, text::SPAN, &millimetres(span));
            }
        }
    }
    let shown = match measured {
        Measured::Packet(shown) => shown,
        Measured::ShapedPlane => plane.folded_steps(),
    };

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
    let _ = shown;
    if let Some((from, to)) = state.sight.line_shown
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
/// left, with its centre of mass and the point where the lift acts in the
/// glide, and what that means for the flight. The values are
/// `paper_flight::Balance`'s, as on the throw screen; `Insight` keeps them
/// and works them out when the player has let go of the sliders.
pub fn balance(ui: &mut Ui, state: &FoldState, plane: &Plane) {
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
    let current = state.insight.balance_is_current(plane);
    let balance: Option<&Balance> = state.insight.balance.as_ref().filter(|_| current);
    // Where the lift acts in the glide: a tick through the plane.
    if let Some(lift) = balance.and_then(|balance| balance.trim).and_then(|trim| trim.neutral_point) {
        let x = at(DVec3::new(lift, middle.y, 0.0)).x;
        canvas.painter.vline(x, inner.y_range(), Pen::INK.stroke());
    }
    if let Some(centre) = centre_of_mass(geometry) {
        widgets::paint_mark(&canvas.painter, at(centre), crate::screen::MarkKind::SnapTarget);
        widgets::note(ui, text::BALANCE_LEGEND);
        let from_nose = max.x - centre.x;
        widgets::number_readout(ui, text::MASS_FROM_NOSE, &Unit::Millimetres.format(from_nose * 1000.0));
    }
    match balance {
        Some(balance) => {
            let verdict = balance.verdict();
            let tone = match verdict {
                BalanceVerdict::Balanced => Tone::Guide,
                BalanceVerdict::NoseHeavy | BalanceVerdict::TailHeavy => Tone::Problem,
            };
            widgets::verdict(ui, flight_text::verdict(verdict), tone);
            if let Some(trim) = balance.trim {
                let angle = Unit::Degrees.format(trim.angle_of_attack.degrees());
                widgets::number_readout(ui, flight_text::TRIM_ANGLE, &angle);
                if let Some(glide) = trim.glide {
                    let steady = flight_text::glide(glide.speed, glide.descent);
                    widgets::number_readout(ui, flight_text::steady_flight(verdict), &steady);
                }
            }
        }
        None if current => widgets::note(ui, text::BALANCE_NO_FLIGHT),
        None => widgets::note(ui, text::BALANCE_WAITS),
    }
}

#[cfg(test)]
mod tests {
    use paper_fold::Preset;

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
