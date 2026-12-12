//! What the Fold and the Shape step both show beside the view: the step
//! list, the crease pattern, the readouts of the sheet and the balance
//! drawing.

use egui::{Painter, Pos2, Rect, Ui};
use paper_flight::{Balance, BalanceVerdict};
use paper_fold::{
    Asymmetry, Crease, CreaseKind, Direction, FoldError, FoldFailure, MirrorLine, Paper, PlaneGeometry, SheetSize,
    Unaligned, ViewFrom,
};
use paper_geom::{DVec2, DVec3, Line2};

use super::pattern_view::PatternView;
use super::steps::{Entry, Made, Seen, What, entry_of};
use super::{Command, FoldState, Way, bench, propose, reopen, text};
use crate::plane::{FlightReady, Plane};
use crate::throw_stage::text as flight_text;
use crate::ui::pen::Pen;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;
use crate::ui::widgets::{self, Canvas, Tone, Unit};

/// What the Fold step's step list shows besides the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Walk {
    /// The number of steps of the paper shown.
    pub shown: usize,
    /// The step of the fold to mark as having no mirror image: the one
    /// that keeps "Mirror" from folding the line asked about.
    pub lone: Option<usize>,
}

/// The list of entries. With `walk`, the Fold step: choosing a row shows
/// the paper after it, row 0 being the unfolded sheet, and the entry shown
/// last has its buttons under its row: delete it, or fold it the other
/// way. Without, the Shape step: the list only lists. The folds are named
/// as the player sees them from the side the paper is turned to.
pub fn steps(ui: &mut Ui, state: &FoldState, plane: &Plane, walk: Option<Walk>) -> Option<Command> {
    let entries = &state.insight.entries;
    let folded = plane.folded_steps();
    // The walk buttons show on a blank sheet too: the paper may be turned
    // over, and "Turn over" turns it back.
    let mut command = walk.and_then(|walk| walk_buttons(ui, state, walk.shown, folded));
    let side = state.list_side(walk.is_some());
    if side == ViewFrom::Below {
        widgets::note(ui, text::LIST_TURNED_OVER);
    }
    if entries.is_empty() {
        widgets::note(ui, text::BLANK_SHEET);
        return command;
    }
    let shown = walk.map(|walk| walk.shown);
    if let Some(shown) = shown
        && widgets::list_row(ui, TestId::indexed("fold-step", 0), 0, text::UNFOLDED, shown == 0).clicked()
    {
        command = Some(Command::Show(0));
    }
    let failed = plane.fold_failure().and_then(|failure| match failure {
        FoldFailure::Step { step, error } => Some((*step, error)),
        FoldFailure::Paper(_) => None,
    });
    let lone = walk.and_then(|walk| walk.lone);
    for (index, entry) in entries.iter().enumerate() {
        let name = text::entry(entry.what, side);
        let fails = failed.filter(|(step, _)| entry.steps.contains(step));
        let waits = failed.is_some_and(|(step, _)| entry.steps.start > step);
        let alone = lone.is_some_and(|step| entry.steps.contains(&step));
        let label = match (fails.is_some(), waits, alone) {
            (true, _, _) => format!("{name}: {}", text::CANNOT_FOLD),
            (false, true, _) => format!("{name} {}", text::WAITS),
            (false, false, true) => format!("{name} {}", text::NO_MIRROR_IMAGE),
            (false, false, false) => name.to_owned(),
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
            command = edit_buttons(ui, entry, state.sight.turns, side).or(command);
        }
        if let Some((step, error)) = fails {
            let opener = reopen::opener(plane, step, entry.steps.end);
            widgets::verdict(ui, &text::stale_step(error, opener), Tone::Problem);
            // An aligned line whose landing moved is chosen again (D112).
            let again = matches!(error, FoldError::Unaligned(Unaligned::NoneNear { .. } | Unaligned::TwoNear));
            if shown.is_some()
                && again
                && widgets::tool_button(ui, TestId::new("step-choose-again"), text::CHOOSE_AGAIN, false, true).clicked()
            {
                command = Some(Command::Again(step));
            }
            // A reverse fold or squash whose place is gone opens again at a
            // place chosen on the paper (D113).
            let places = reopen::places_now(plane, entry).filter(|places| *places > 0);
            if shown.is_some()
                && opener.is_some()
                && places.is_some()
                && widgets::tool_button(ui, TestId::new("step-choose-place"), text::CHOOSE_PLACE_AGAIN, false, true)
                    .clicked()
            {
                command = Some(Command::Reopen(entry.steps.start));
            }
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

/// Previous and Next, which step through the program, and Turn over. The
/// walk waits while a fold line waits on the paper (D27 "Walking").
fn walk_buttons(ui: &mut Ui, state: &FoldState, shown: usize, folded: usize) -> Option<Command> {
    let free = !state.action.holds_a_line();
    ui.horizontal_wrapped(|ui| {
        let walk = |ui: &mut Ui, id: &'static str, label: &str, can: bool, tip: &str| {
            let button = widgets::tool_button(ui, TestId::new(id), label, false, free && can);
            button.on_hover_text(tip).on_disabled_hover_text(if free { tip } else { text::WALK_WAITS }).clicked()
        };
        let back = walk(ui, "fold-previous", text::PREVIOUS, shown > 0, text::PREVIOUS_TIP);
        let forward = walk(ui, "fold-next", text::NEXT, shown < folded, text::NEXT_TIP);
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

/// Delete and turn, for the entry shown last, seen from `side`.
fn edit_buttons(ui: &mut Ui, entry: &Entry, turns: bool, side: ViewFrom) -> Option<Command> {
    ui.horizontal_wrapped(|ui| {
        let mut command = None;
        if widgets::tool_button(ui, TestId::new("step-delete"), text::DELETE, false, true)
            .on_hover_text(text::DELETE_TIP)
            .clicked()
        {
            command = Some(Command::Delete(entry.steps.clone()));
        }
        // Offered only where the paper folds with the step made the other
        // way: the engine was asked. A tuck or a reverse fold that does
        // not says so; a plain fold that does not has no button.
        let made = match entry.what {
            What::Crease => None,
            What::One(made) | What::Pair(made) => Some(made),
        };
        match (made, turns) {
            (Some(made), true) => {
                let label = text::turn(other_made(made, side), side);
                if widgets::tool_button(ui, TestId::new("step-turn"), label, false, true).clicked() {
                    command = Some(Command::Turn(entry.steps.clone()));
                }
            }
            (Some(Made::Tuck(_) | Made::Reverse(_)), false) => widgets::note(ui, text::TURN_REFUSED),
            (Some(Made::Fold(_)) | None, false) | (None, true) => {}
        }
        command
    })
    .inner
}

/// What a step becomes made the other way, as stored.
fn other_made(made: Made, side: ViewFrom) -> Made {
    let turned = |stored: Direction| Seen::from_stored(stored, side).turned().stored(side);
    match made {
        Made::Fold(stored) => Made::Fold(turned(stored)),
        Made::Tuck(stored) => Made::Tuck(turned(stored)),
        Made::Reverse(way) => Made::Reverse(propose::other_way(way)),
    }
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

/// The crease pattern of the paper in the view, drawn from the side the
/// paper is turned to: from below, the sheet is mirrored as the view turns
/// it over, and each crease reads the other way.
/// A click on it opens it large (row 100): `Command::Pattern`. Test name
/// of the drawing: `pattern-open`.
pub fn crease_pattern(ui: &mut Ui, state: &FoldState, plane: &Plane) -> Option<Command> {
    let Canvas { rect, painter, response } = widgets::graph_paper(ui, theme::DRAWING_HEIGHT);
    let (creases, mirror) = seen_pattern(state, plane);
    paint_crease_pattern(&painter, rect, &plane.program().paper, &creases, mirror.as_ref());
    let response = response.on_hover_text(text::PATTERN_OPEN_TIP).on_hover_cursor(egui::CursorIcon::ZoomIn);
    registry::record(ui, TestId::new("pattern-open"), &response, true);
    ui.add_space(theme::SPACE_1);
    widgets::note(ui, text::PATTERN_LEGEND);
    if state.side == ViewFrom::Below {
        widgets::note(ui, text::PATTERN_TURNED_OVER);
    }
    response.clicked().then_some(Command::Pattern(PatternView::opened()))
}

/// The creases and the mirror line of the paper in the view, as the player
/// sees them from the side the paper is turned to.
pub fn seen_pattern(state: &FoldState, plane: &Plane) -> (Vec<(Crease, Emphasis)>, Option<Line2>) {
    let program = plane.program();
    let side = state.side;
    let paper = &program.paper;
    let creases =
        state.sight.creases.iter().map(|&(crease, emphasis)| (seen_crease(crease, paper, side), emphasis)).collect();
    let mirror = program.mirror.on_paper(paper).and_then(|line| match side {
        ViewFrom::Above => Some(line),
        ViewFrom::Below => {
            let flip = |point| seen_point(point, paper, side);
            Line2::through(flip(line.at(0.0)), flip(line.at(1.0)))
        }
    });
    (creases, mirror)
}

/// A point of the sheet as the player sees it from `side`: turned over
/// about the long axis, as the view turns the paper.
fn seen_point(point: DVec2, paper: &Paper, side: ViewFrom) -> DVec2 {
    match side {
        ViewFrom::Above => point,
        ViewFrom::Below => DVec2::new(paper.size.width - point.x, point.y),
    }
}

/// A crease as the player sees it from `side`: in its place on the sheet
/// seen from there, its kind by the rule of [`Seen`].
fn seen_crease(crease: Crease, paper: &Paper, side: ViewFrom) -> Crease {
    let kind = |stored: Direction| match Seen::from_stored(stored, side).direction() {
        Direction::Valley => CreaseKind::Valley,
        Direction::Mountain => CreaseKind::Mountain,
    };
    Crease {
        from: seen_point(crease.from, paper, side),
        to: seen_point(crease.to, paper, side),
        kind: match crease.kind {
            CreaseKind::Valley => kind(Direction::Valley),
            CreaseKind::Mountain => kind(Direction::Mountain),
            CreaseKind::Guide => CreaseKind::Guide,
        },
    }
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
