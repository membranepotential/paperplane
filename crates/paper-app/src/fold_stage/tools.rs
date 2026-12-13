//! The free tool rows of the fold screen (D88): where they stand in the
//! view, how their buttons flow, the icons, and the keys of the tools.
//!
//! The view holds two rows of free buttons and a free note, at the top
//! centre of the view, at places that follow from the view alone:
//!
//! - the top row: the tools, which say what the next line is, and in the
//!   Shape step "Bend a corner";
//! - the free note under it: what the active tool does (row 95);
//! - the line's row under the note: what to do with a line that waits,
//!   shown while one does.
//!
//! The rows are laid out by pure functions of the view's rectangle and the
//! buttons' sizes ([`flow`], [`places`]); [`draw`] draws them for
//! `folding::tool_row` and the Shape step.
//!
//! Nothing in a row moves while the player points at it (row 87, D88):
//! every button of a row is there in every state of the row, off where it
//! does not apply, and is as wide as the widest label it can show. So the
//! sizes, and with them the places, follow from the row's buttons alone,
//! never from the state.

use egui::{Color32, Event, Key, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use paper_fold::ReverseWay;
use paper_geom::DVec3;

use super::hint::Said;
use super::propose::{Kind, Move};
use super::{FoldTab, FoldTool, text};
use crate::screen::ScreenFrame;
use crate::ui::registry::TestId;
use crate::ui::widgets::{self, FreeLook, Labels, Tone, free_button, free_button_size, free_note, free_note_height};
use crate::ui::{layout, theme};
use crate::view::{Bounds, FIELD_OF_VIEW, Orbit};

/// The free buttons show their labels. A setting may turn them off later
/// (the owner, row 99); `widgets::Labels::Hidden` is ready for it.
pub const LABELS: Labels = Labels::Shown;

/// The fewest and the most lines the note under the top row has: the
/// lines its longest text needs, within these. The hint stands in its place
/// (D116), and a problem takes two lines, as the hint line of a phone had.
const NOTE_ROWS: (usize, usize) = (2, 3);

/// The share of the view's height the paper keeps below the rows.
const PAPER_SHARE: f64 = 0.4;

/// The gap between two buttons of a group, and between two groups.
const GAP: f32 = theme::SPACE_1;
const GROUP_GAP: f32 = theme::SPACE_3;

/// The icon of a free button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Tool(FoldTool),
    /// The button of the advanced tools while a basic tool is in force.
    Advanced,
    Kind(Kind),
    /// The list of moves: a tuck or a reverse fold (D56, D89).
    Move(Move),
    Mirror,
    /// Make the line that waits.
    Commit,
    Cancel,
    OtherSide,
    Flaps,
    /// The nearest line the engine offers for a refused one.
    Nearest,
    /// Bend a corner of the shaped plane.
    Bend,
}

/// Where each button of a row stands: centred in `band` from its top, the
/// buttons of a group `GAP` apart and the groups `GROUP_GAP` apart, flowing
/// into a new line where the band is too narrow, as text does. `sizes` are
/// the sizes of the buttons and `groups` the group of each, in order.
pub fn flow(band: Rect, sizes: &[Vec2], groups: &[usize]) -> Vec<Rect> {
    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut width = 0.0;
    for (at, size) in sizes.iter().enumerate() {
        let gap = match at.checked_sub(1) {
            Some(before) if groups.get(before) != groups.get(at) => GROUP_GAP,
            Some(_) => GAP,
            None => 0.0,
        };
        match lines.last_mut() {
            Some(line) if !line.is_empty() && width + gap + size.x <= band.width() => {
                line.push(at);
                width += gap + size.x;
            }
            _ => {
                lines.push(vec![at]);
                width = size.x;
            }
        }
    }
    let mut placed = vec![Rect::NOTHING; sizes.len()];
    let mut top = band.top();
    for line in &lines {
        let height = line.iter().map(|&at| sizes[at].y).fold(0.0, f32::max);
        let gaps = line.windows(2).map(|pair| if groups[pair[0]] == groups[pair[1]] { GAP } else { GROUP_GAP });
        let width: f32 = line.iter().map(|&at| sizes[at].x).sum::<f32>() + gaps.sum::<f32>();
        let mut x = band.center().x - width / 2.0;
        for (index, &at) in line.iter().enumerate() {
            if let Some(&before) = index.checked_sub(1).and_then(|before| line.get(before)) {
                x += if groups[before] == groups[at] { GAP } else { GROUP_GAP };
            }
            placed[at] = Rect::from_min_size(Pos2::new(x, top), sizes[at]);
            x += sizes[at].x;
        }
        top += height + GAP;
    }
    placed
}

/// How much of the band's height the buttons flowed by [`flow`] take.
pub fn flowed_height(placed: &[Rect]) -> f32 {
    let top = placed.iter().map(|rect| rect.top()).fold(f32::INFINITY, f32::min);
    let bottom = placed.iter().map(|rect| rect.bottom()).fold(f32::NEG_INFINITY, f32::max);
    if bottom > top { bottom - top } else { 0.0 }
}

/// Whether the buttons of `sizes` fit side by side in one line `width`
/// points wide.
pub fn fits_one_line(sizes: &[Vec2], groups: &[usize], width: f32) -> bool {
    let gaps: f32 = groups.windows(2).map(|pair| if pair[0] == pair[1] { GAP } else { GROUP_GAP }).sum();
    sizes.iter().map(|size| size.x).sum::<f32>() + gaps <= width
}

/// The band of the view a free row may use: the view less a margin of
/// `SPACE_2` on every side.
pub fn band(view: Rect) -> Rect {
    view.shrink(theme::SPACE_2)
}

/// The places of the top row, the free note under it and the line's row
/// under the note, for a view `view` and the heights they take. Each keeps
/// its height whatever it shows, and the line's row its place while no
/// line waits, so that nothing moves when a line comes or the note changes
/// (D80). All stand at the top: the top of the view stays where it is when
/// the sheet of an upright phone opens, its bottom does not.
pub fn places(view: Rect, top_height: f32, note_height: f32, line_height: f32) -> Places {
    let band = band(view);
    let top = Rect::from_min_size(band.min, Vec2::new(band.width(), top_height));
    let note = Rect::from_min_size(Pos2::new(band.left(), top.bottom() + GAP), Vec2::new(band.width(), note_height));
    let line = Rect::from_min_size(Pos2::new(band.left(), note.bottom() + GAP), Vec2::new(band.width(), line_height));
    let free = Rect::from_min_max(Pos2::new(view.left(), line.bottom().min(view.bottom())), view.max);
    Places { top, note, line, free }
}

/// See [`places`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Places {
    pub top: Rect,
    pub note: Rect,
    pub line: Rect,
    /// The rest of the view, below the rows: the measure card, the reason
    /// of a refusal and the lists keep to it.
    pub free: Rect,
}

/// The orbit that shows the subject of `orbit` in the part of `view`
/// between its top `above` points, where the free rows stand, and its
/// bottom `below` points, which the grip of a phone's sheet reaches into:
/// the same look, aimed a little higher or lower, so that the paper lies
/// between and not under them. The room the orbit leaves around the subject
/// may go to them: the eye moves back only as far as the subject needs to
/// fit between. The shell's camera frames a subject in the middle of the
/// whole view; this hands it a subject it frames that way.
///
/// `above` and `below` count in whole steps of `SPACE_2`: the rows' text
/// rounds to pixels a little differently at each pixel ratio, and the camera
/// counts points.
pub fn framed_between(orbit: Orbit, view: Rect, above: f32, below: f32) -> Orbit {
    let step = |points: f32| f64::from((points / theme::SPACE_2).ceil() * theme::SPACE_2);
    let (above, below) = (step(above), step(below));
    let (width, height) = (f64::from(view.width()), f64::from(view.height()).max(1.0));
    // The paper keeps at least `PAPER_SHARE` of the view: on a small phone
    // the line's row may then lie over its far edge.
    let below = below.clamp(0.0, height * (1.0 - PAPER_SHARE));
    let above = above.clamp(0.0, height * (1.0 - PAPER_SHARE) - below);
    let half_y = FIELD_OF_VIEW.radians() / 2.0;
    let half_x = (half_y.tan() * width / height).atan();
    let free_half_y = (half_y.tan() * (height - above - below) / height).atan();
    // The distance that frames the whole view as asked and fits the subject
    // into the free part, and the radius with which the shell's framing of
    // the whole view comes to it.
    let narrower = half_y.min(half_x).sin();
    let distance =
        (orbit.subject.radius / narrower * orbit.room).max(orbit.subject.radius / free_half_y.min(half_x).sin());
    let radius = distance * narrower / orbit.room;
    // The middle of the free part lies `(above - below) / 2` points below
    // the middle of the view: so far the aim goes up, along the screen's up.
    let shift = (above - below) / height * half_y.tan() * distance;
    let (pitch, yaw) = (orbit.pitch.radians(), orbit.yaw.radians());
    let up = DVec3::new(pitch.sin() * yaw.cos(), pitch.cos(), -pitch.sin() * yaw.sin());
    Orbit { subject: Bounds { centre: orbit.subject.centre + up * shift, radius }, ..orbit }
}

/// A free button of a row: what it shows and what it says.
#[derive(Debug, Clone)]
pub struct Tool<'a> {
    pub id: TestId,
    pub label: &'a str,
    /// The labels the button shows in the other states of its row, such as
    /// "Fold both sides" beside "Fold": it is as wide as the widest of these
    /// and `label`, so that a new label moves nothing.
    pub other_labels: &'a [&'a str],
    pub glyph: Glyph,
    pub look: FreeLook,
    /// It opens a list.
    pub opens: bool,
    pub tip: &'a str,
    /// The key that presses it, shown in its corner with a mouse (D112).
    pub key: Option<&'a str>,
    /// Buttons of one group stand closer together than groups.
    pub group: usize,
}

/// The rows of a screen in one frame.
pub struct Rows<'a> {
    pub top: Vec<Tool<'a>>,
    /// What the note under the top row says now.
    pub note: &'a str,
    /// Every text the note of this screen can say: the note keeps the
    /// height of the longest, so that the line's row never moves.
    pub notes: &'a [&'a str],
    /// The line's row, every button of it, also while no line waits: its
    /// place and the place of each of its buttons are the same for every
    /// line, and kept while none waits.
    pub line: Vec<Tool<'a>>,
    /// Whether a line waits: the line's row shows only then.
    pub waits: bool,
    /// The test name of the button whose list is open. While a list is
    /// open, every other button of the rows is off in its place: it takes
    /// the press, which closes the list, and does nothing else (D88).
    pub open: Option<&'static str>,
    /// How high the part of the view below the rows must stay for a card
    /// there, such as the measures of the line that waits; 0 for none.
    pub below: f32,
}

/// Which button of the rows was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    Top(usize),
    Line(usize),
}

/// What [`draw`] drew: the press, where each button stands (those of the
/// line's row also while it does not show), and where the rest of the
/// view is.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub pressed: Option<Pressed>,
    pub top: Vec<Rect>,
    pub line: Vec<Rect>,
    pub places: Places,
    /// Where the button of the open list stands, if it is drawn and on. A
    /// list whose button is not is closed by its screen: what it chose
    /// from is gone.
    pub opener: Option<Rect>,
    /// Why the off button the player pressed last is off, while it still
    /// is: its present tip (weakness row 115). A finger does not rest on a
    /// button, so on a touch screen the tip never shows.
    pub told: Option<String>,
}

/// The size of each button of `tools`: that of its widest label.
fn sizes(ui: &Ui, tools: &[Tool<'_>]) -> Vec<Vec2> {
    let size = |tool: &Tool<'_>| {
        let labels = std::iter::once(tool.label).chain(tool.other_labels.iter().copied());
        labels.map(|label| free_button_size(ui, label, LABELS, tool.opens)).fold(Vec2::ZERO, Vec2::max)
    };
    tools.iter().map(size).collect()
}

fn groups(tools: &[Tool<'_>]) -> Vec<usize> {
    tools.iter().map(|tool| tool.group).collect()
}

/// Whether the buttons of `tools` stand in one line of the view `view`.
pub fn fit_in_one_line(ui: &Ui, view: Rect, tools: &[Tool<'_>]) -> bool {
    fits_one_line(&sizes(ui, tools), &groups(tools), band(view).width())
}

/// The height the note keeps: the most lines any of `notes` takes at the
/// width of `band`, three at most.
fn note_height(ui: &Ui, band: Rect, notes: &[&str]) -> f32 {
    let room = band.width() - 2.0 * theme::SPACE_2;
    let font = egui::FontId::proportional(theme::TEXT_BODY);
    let rows = notes
        .iter()
        .map(|note| ui.fonts_mut(|fonts| fonts.layout((*note).to_owned(), font.clone(), theme::INK, room).rows.len()))
        .max()
        .unwrap_or(0);
    if rows == 0 { 0.0 } else { free_note_height(ui, rows.clamp(NOTE_ROWS.0, NOTE_ROWS.1)) }
}

/// Draws the rows of a screen over the view of `frame`, leaving out a
/// button that does not fit whole in it: all of the view but the reach of
/// the sheet's grip (D88). The rows ask the shell for a view that holds
/// the top row, the line's row and the card below them (`Rows::below`),
/// so that the sheet of an upright phone, pulled up, leaves all of them in
/// sight (D37).
pub fn draw<'a>(ui: &mut Ui, frame: &ScreenFrame<'_, FoldTab>, rows: &Rows<'a>) -> Drawn {
    let reach = layout::grip_reach(widgets::metrics(ui), frame);
    let mut view = frame.view.rect;
    view.max.y -= reach;
    let band = band(view);
    let top_placed = flow(band, &sizes(ui, &rows.top), &groups(&rows.top));
    let (line_sizes, line_groups) = (sizes(ui, &rows.line), groups(&rows.line));
    let line_height = flowed_height(&flow(band, &line_sizes, &line_groups));
    let top_height = flowed_height(&top_placed);
    let without_note = places(view, top_height, 0.0, line_height);
    // Asked without the note, which gives way first: so what the rows ask
    // for does not change with the view they get.
    let below = rows.below.max(theme::SPACE_2);
    widgets::need_view_height(ui.ctx(), without_note.line.bottom() - view.top() + below + reach);
    // A view too low for all three, with a third of it left below them for
    // the paper and its cards, and room for the card below, gives up the
    // note: the buttons, the card and the paper matter more, and the hint
    // line still says what to do.
    let with_note = places(view, top_height, note_height(ui, band, rows.notes), line_height);
    let room =
        with_note.line.bottom() <= band.bottom() && with_note.free.height() >= (view.height() / 3.0).max(rows.below);
    let places = if room { with_note } else { without_note };
    let line_placed = flow(places.line, &line_sizes, &line_groups);
    let beside_the_list = |tool: &Tool<'a>| match rows.open {
        Some(open) if open != tool.id.as_str() => Tool { look: FreeLook::Off, tip: text::LIST_OPEN, ..tool.clone() },
        _ => tool.clone(),
    };
    let mut pressed = None;
    let mut opener = None;
    // The off button pressed last is forgotten at the next press of the
    // pointer or of a key: Escape, Enter, undo and the arrows change
    // what the player is doing.
    let anew = ui.input(|input| {
        input.pointer.any_pressed()
            || input.raw.events.iter().any(|event| matches!(event, Event::Key { pressed: true, .. }))
    });
    if anew {
        ui.ctx().data_mut(|data| data.remove::<TestId>(told_id()));
    }
    let asked: Option<TestId> = ui.ctx().data(|data| data.get_temp(told_id()));
    let mut told = None;
    let mut draw_row = |ui: &mut Ui, row: &[Tool<'a>], placed: &[Rect], pressed_at: fn(usize) -> Pressed| {
        for (index, (tool, rect)) in row.iter().zip(placed).enumerate() {
            if !view.contains_rect(*rect) {
                continue;
            }
            let tool = beside_the_list(tool);
            if button(ui, &tool, *rect) {
                pressed = Some(pressed_at(index));
            }
            // The button's own response: a click on a list over it is not
            // a click on it.
            let clicked = || ui.ctx().read_response(egui::Id::unique(tool.id.as_str())).is_some_and(|r| r.clicked());
            if tool.look == FreeLook::Off && clicked() {
                // Shown from the next frame on, while the button is still
                // off: a press that closes a list turns it on again.
                ui.ctx().data_mut(|data| data.insert_temp(told_id(), tool.id.clone()));
                ui.ctx().request_repaint();
            }
            if tool.look == FreeLook::Off && asked.as_ref() == Some(&tool.id) {
                told = Some(tool.tip.to_owned());
            }
            if rows.open == Some(tool.id.as_str()) && tool.look != FreeLook::Off {
                opener = Some(*rect);
            }
        }
    };
    draw_row(ui, &rows.top, &top_placed, Pressed::Top);
    // The note itself is drawn by [`hint`], with the hint's text where it
    // has more to say (D116).
    if rows.waits {
        draw_row(ui, &rows.line, &line_placed, Pressed::Line);
    }
    Drawn { pressed, top: top_placed, line: line_placed, places, opener, told }
}

/// The hint of the Fold and the Shape step (D116): the problem of a plane
/// that does not fold, a refusal, what the player is in the middle of, or
/// what to do next, from `hint::line`. There is no bar at the bottom: the
/// hint stands in the place of the note under the top row, and says the
/// note `rows_note` itself where it has nothing more to say. `note` is the
/// note's place, `None` or empty where the note gave way (D88 "Limits"), a
/// list that a button of the top row opened covers it, or the large crease
/// pattern lies over the view: the hint then stands as one
/// free line at the bottom of the view, two where its text needs them,
/// above the reach of the grip of an upright phone's sheet as the rows of
/// [`draw`] are, so that a tap on it does not pull the sheet.
/// Returns whether the text of what the player is doing shows whole.
pub fn hint(
    ui: &Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    note: Option<Rect>,
    problem: Option<String>,
    doing: Option<Said>,
    rest: impl FnOnce() -> Option<Said>,
    rows_note: &str,
) -> bool {
    let band =
        band(frame.view.rect.with_max_y(frame.view.rect.bottom() - layout::grip_reach(widgets::metrics(ui), frame)));
    let at_bottom = |rows| {
        let height = free_note_height(ui, rows);
        Rect::from_min_max(Pos2::new(band.left(), band.bottom() - height), band.max)
    };
    let note = note.filter(|note| note.height() > 0.0);
    let most = note.unwrap_or_else(|| at_bottom(2));
    let rest = || rest().unwrap_or_else(|| (rows_note.to_owned(), Tone::Guide));
    let line = super::hint::line(problem, doing, rest, |text| widgets::free_note_fits(ui, most, text));
    // At the bottom the hint keeps to the bottom edge.
    let place = match note {
        None if widgets::free_note_fits(ui, at_bottom(1), &line.text) => at_bottom(1),
        _ => most,
    };
    free_note(ui, place, &line.text, line.tone);
    crate::ui::registry::record_rect(ui, TestId::new("fold-hint"), place);
    line.doing_whole
}

/// What the player is `doing`, for the hint line, with the reason `told`
/// of an off button they pressed: after a refusal, never in its place.
pub fn with_told(doing: Option<Said>, told: Option<String>) -> Option<Said> {
    match doing {
        Some((_, Tone::Problem)) => doing,
        _ => told.map(|told| (told, Tone::Guide)).or(doing),
    }
}

/// Where the off button the player pressed last is kept, by its name.
fn told_id() -> egui::Id {
    egui::Id::unique("fold-off-button-told")
}

/// What the player did in a list that a button of the rows opened, in one
/// frame: an entry chosen or pointed at, or a press let go beside the
/// list and its button, which closes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    pub chosen: Option<usize>,
    pub hovered: Option<usize>,
    pub beside: bool,
}

/// The list of `labels` that the button at `opener` opened, titled
/// `title`, under the button and inside `within`, with the entry in force
/// at `selected`. Test names: `<name>-N`.
pub fn list(
    ui: &mut Ui,
    name: &'static str,
    within: Rect,
    opener: Rect,
    title: &str,
    labels: &[&str],
    selected: Option<usize>,
) -> Listed {
    let height = labels.len() as f32 * widgets::metrics(ui).control_height + theme::TEXT_SMALL + 4.0 * theme::SPACE_1;
    let size = Vec2::new(theme::MENU_WIDTH + 2.0 * theme::SPACE_1, height);
    let at = list_place(opener, size, within);
    let rect = Rect::from_min_size(at, size);
    let choice = widgets::choice_list_with(ui, name, at, title, labels, selected);
    Listed { chosen: choice.chosen, hovered: choice.hovered, beside: let_go_beside(ui, rect, opener) }
}

/// Whether the pointer was let go beside the open list at `list` and its
/// button at `opener`, which closes the list. On the release, not the
/// press: the free button under the pointer is still off in that frame,
/// so the click that closes the list does nothing else (D88). Closed on
/// the press, the list would turn that button on before the release, and
/// the button would take the click.
pub fn let_go_beside(ui: &Ui, list: Rect, opener: Rect) -> bool {
    ui.input(|input| {
        input.pointer.any_released()
            && input.pointer.interact_pos().is_some_and(|at| !list.contains(at) && !opener.contains(at))
    })
}

/// Draws the free button `tool` at `rect`. Returns whether it was pressed.
pub fn button(ui: &mut Ui, tool: &Tool<'_>, rect: Rect) -> bool {
    let glyph = tool.glyph;
    free_button(
        ui,
        tool.id.clone(),
        rect,
        tool.label,
        LABELS,
        tool.look,
        tool.opens,
        tool.tip,
        tool.key.filter(|_| !widgets::metrics(ui).touch),
        &|painter, rect, colour| {
            paint(glyph, painter, rect, colour);
        },
    )
}

/// Where a list opened by the button at `opener` stands: under it, inside
/// `within` as far as it can.
pub fn list_place(opener: Rect, size: Vec2, within: Rect) -> Pos2 {
    let left = opener.left().min(within.right() - size.x).max(within.left());
    let top = (opener.bottom() + GAP).min(within.bottom() - size.y).max(within.top());
    Pos2::new(left, top)
}

/// The key of a fold tool, of a kind of line, and of the list of moves:
/// pressed while no control has the focus, so never into a number field.
pub fn tool_key(tool: FoldTool) -> Key {
    match tool {
        FoldTool::PointToPoint => Key::Num1,
        FoldTool::EdgeToEdge => Key::Num2,
        FoldTool::TwoPoints => Key::Num3,
        FoldTool::Align => Key::Num4,
        FoldTool::Free => Key::Num5,
    }
}

/// The name of the key of a tool, as its button shows it.
pub const fn tool_key_name(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => "1",
        FoldTool::EdgeToEdge => "2",
        FoldTool::TwoPoints => "3",
        FoldTool::Align => "4",
        FoldTool::Free => "5",
    }
}

/// The name of the key of a kind of line, as its button shows it.
pub const fn kind_key_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Valley => "V",
        Kind::Mountain => "M",
        Kind::Crease => "C",
    }
}

pub fn kind_key(kind: Kind) -> Key {
    match kind {
        Kind::Valley => Key::V,
        Kind::Mountain => Key::M,
        Kind::Crease => Key::C,
    }
}

/// The key that opens the list of moves of the line that waits.
pub const MOVES_KEY: Key = Key::T;
pub const MOVES_KEY_NAME: &str = "T";

/// The key of "Bend a corner" in the Shape step (request 163). B is free in
/// both steps: the tools have 1 to 5, the kinds V, M and C, the moves T.
pub const BEND_KEY: Key = Key::B;
pub const BEND_KEY_NAME: &str = "B";

/// Paints `glyph` into the square `rect` in `colour`, with the theme's line
/// weight: simple shapes in one style for every tool.
pub fn paint(glyph: Glyph, painter: &Painter, rect: Rect, colour: Color32) {
    let stroke = Stroke::new(theme::ICON_STROKE, colour);
    // A point of the unit square, y down.
    let at = |x: f32, y: f32| rect.min + Vec2::new(x * rect.width(), y * rect.height());
    let line = |points: &[Pos2]| painter.add(Shape::line(points.to_vec(), stroke));
    let dot = |centre: Pos2| painter.circle_filled(centre, rect.width() * 0.09, colour);
    let head = |tip: Pos2, from: Pos2| {
        let back = (from - tip).normalized() * rect.width() * 0.22;
        let side = Vec2::new(-back.y, back.x) * 0.6;
        painter.add(Shape::line(vec![tip + back + side, tip, tip + back - side], stroke));
    };
    let dashed = |from: Pos2, to: Pos2, dash: f32, gap: f32| {
        painter.extend(Shape::dashed_line(&[from, to], stroke, dash, gap));
    };
    match glyph {
        Glyph::Tool(FoldTool::PointToPoint) => {
            // A point carried over onto another.
            let (from, to) = (at(0.15, 0.8), at(0.85, 0.8));
            dot(from);
            painter.circle_stroke(to, rect.width() * 0.12, stroke);
            let arc: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    let x = 0.15 + 0.7 * t;
                    at(x, 0.65 - 0.5 * (std::f32::consts::PI * t).sin())
                })
                .collect();
            let tip = arc[arc.len() - 1];
            let before = arc[arc.len() - 3];
            line(&arc);
            head(tip, before);
        }
        Glyph::Tool(FoldTool::EdgeToEdge) => {
            // An edge carried over onto another.
            line(&[at(0.1, 0.1), at(0.1, 0.9)]);
            line(&[at(0.9, 0.1), at(0.9, 0.9)]);
            line(&[at(0.25, 0.5), at(0.75, 0.5)]);
            head(at(0.75, 0.5), at(0.25, 0.5));
        }
        Glyph::Tool(FoldTool::TwoPoints) => {
            // A line through two points.
            dashed(at(0.0, 1.0), at(1.0, 0.0), 2.5, 2.0);
            dot(at(0.3, 0.7));
            dot(at(0.7, 0.3));
        }
        Glyph::Tool(FoldTool::Align) => {
            // A point carried onto a line, the fold line dashed between.
            line(&[at(0.85, 0.1), at(0.85, 0.9)]);
            dot(at(0.15, 0.3));
            line(&[at(0.2, 0.35), at(0.75, 0.7)]);
            head(at(0.75, 0.7), at(0.2, 0.35));
            dashed(at(0.45, 0.05), at(0.55, 0.95), 2.0, 2.0);
        }
        Glyph::Advanced => {
            // More: three dots.
            for x in [0.2, 0.5, 0.8] {
                dot(at(x, 0.5));
            }
        }
        Glyph::Tool(FoldTool::Free) => {
            // A line drawn by hand, and the pen's end.
            line(&[at(0.1, 0.9), at(0.8, 0.2)]);
            dot(at(0.1, 0.9));
            line(&[at(0.7, 0.1), at(0.9, 0.3)]);
        }
        Glyph::Kind(kind) => {
            // The profile of the fold above, its line in the dash of
            // origami diagrams below.
            match kind {
                Kind::Valley => line(&[at(0.15, 0.15), at(0.5, 0.45), at(0.85, 0.15)]),
                Kind::Mountain => line(&[at(0.15, 0.45), at(0.5, 0.15), at(0.85, 0.45)]),
                Kind::Crease => line(&[at(0.15, 0.3), at(0.85, 0.3)]),
            };
            let (from, to) = (at(0.0, 0.8), at(1.0, 0.8));
            match kind {
                Kind::Valley => dashed(from, to, 3.0, 2.0),
                Kind::Mountain => {
                    for (start, end) in [(0.0, 0.3), (0.4, 0.45), (0.55, 0.85), (0.95, 1.0)] {
                        line(&[at(start, 0.8), at(end, 0.8)]);
                    }
                }
                Kind::Crease => {
                    painter.add(Shape::line(vec![from, to], Stroke::new(theme::HAIRLINE, colour)));
                }
            }
        }
        Glyph::Move(how) => match how {
            // A flap that lies on top.
            Move::Fold => {
                line(&[at(0.1, 0.8), at(0.9, 0.8)]);
                line(&[at(0.5, 0.8), at(0.2, 0.3), at(0.9, 0.3)]);
            }
            // A flap that slides under a layer, as into a pocket.
            Move::Tuck => {
                line(&[at(0.1, 0.35), at(0.9, 0.35)]);
                line(&[at(0.1, 0.65), at(0.9, 0.65)]);
                line(&[at(0.95, 0.1), at(0.6, 0.1), at(0.6, 0.5), at(0.3, 0.5)]);
                head(at(0.3, 0.5), at(0.6, 0.5));
            }
            // A flap opened and pressed flat: a triangle over a square.
            Move::Squash => {
                line(&[at(0.1, 0.9), at(0.9, 0.9), at(0.5, 0.2), at(0.1, 0.9)]);
                line(&[at(0.5, 0.2), at(0.5, 0.9)]);
                head(at(0.25, 0.55), at(0.05, 0.4));
                head(at(0.75, 0.55), at(0.95, 0.4));
            }
            // The tip of a flap folded in two turned in or out.
            Move::Reverse(way) => {
                line(&[at(0.05, 0.9), at(0.55, 0.9), at(0.55, 0.15)]);
                let tip = match way {
                    ReverseWay::Inside => [at(0.55, 0.15), at(0.3, 0.45), at(0.55, 0.6)],
                    ReverseWay::Outside => [at(0.55, 0.15), at(0.85, 0.45), at(0.55, 0.6)],
                };
                line(&tip);
            }
        },
        Glyph::Mirror => {
            // Two halves mirrored across a centre line.
            line(&[at(0.4, 0.15), at(0.05, 0.85), at(0.4, 0.85), at(0.4, 0.15)]);
            line(&[at(0.6, 0.15), at(0.95, 0.85), at(0.6, 0.85), at(0.6, 0.15)]);
            dashed(at(0.5, 0.0), at(0.5, 1.0), 2.0, 2.0);
        }
        Glyph::Commit => {
            line(&[at(0.1, 0.55), at(0.4, 0.85), at(0.9, 0.15)]);
        }
        Glyph::Cancel => {
            line(&[at(0.2, 0.2), at(0.8, 0.8)]);
            line(&[at(0.8, 0.2), at(0.2, 0.8)]);
        }
        Glyph::OtherSide => {
            line(&[at(0.1, 0.35), at(0.9, 0.35)]);
            head(at(0.9, 0.35), at(0.1, 0.35));
            line(&[at(0.9, 0.7), at(0.1, 0.7)]);
            head(at(0.1, 0.7), at(0.9, 0.7));
        }
        Glyph::Flaps => {
            // Layers on each other.
            for (y, inset) in [(0.25, 0.0), (0.5, 0.1), (0.75, 0.2)] {
                line(&[at(0.1 + inset, y), at(0.9 - inset, y)]);
            }
        }
        Glyph::Nearest => {
            // A line that works, and the line moving onto it.
            dashed(at(0.0, 0.8), at(1.0, 0.8), 2.5, 2.0);
            line(&[at(0.5, 0.1), at(0.5, 0.65)]);
            head(at(0.5, 0.65), at(0.5, 0.1));
        }
        Glyph::Bend => {
            // A sheet with its corner bent up.
            line(&[at(0.1, 0.9), at(0.1, 0.1), at(0.6, 0.1), at(0.9, 0.4), at(0.9, 0.9), at(0.1, 0.9)]);
            line(&[at(0.6, 0.1), at(0.6, 0.4), at(0.9, 0.4)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{pos2, vec2};

    use super::*;

    fn overlap(rects: &[Rect]) -> bool {
        rects.iter().enumerate().any(|(i, a)| rects[i + 1..].iter().any(|b| a.intersects(*b)))
    }

    /// A row that fits stands in one line in the middle of its band; one
    /// that does not flows into more lines, each inside the band, and no
    /// two buttons lie on each other.
    #[test]
    fn a_row_flows_into_lines_inside_its_band() {
        let band = Rect::from_min_size(pos2(100.0, 50.0), vec2(400.0, 300.0));
        let sizes = [vec2(90.0, 48.0); 6];
        let groups = [0, 0, 0, 1, 1, 2];
        assert!(!fits_one_line(&sizes, &groups, band.width()));
        let placed = flow(band, &sizes, &groups);
        assert!(placed.iter().all(|rect| band.contains_rect(*rect)), "{placed:?}");
        assert!(!overlap(&placed));
        assert_eq!(placed[0].top(), band.top(), "the first line at the top");
        assert!(placed[5].top() > placed[0].top(), "the last button on a lower line");

        let three = [vec2(90.0, 48.0); 3];
        let one = flow(band, &three, &[0, 0, 1]);
        assert!(one.iter().all(|rect| rect.top() == band.top()), "one line");
        let middle = (one[0].left() + one[2].right()) / 2.0;
        assert!((middle - band.center().x).abs() < 1e-3, "in the middle");
        assert!((one[2].left() - one[1].right() - GROUP_GAP).abs() < 1e-3, "groups stand apart");
        assert!((flowed_height(&one) - 48.0).abs() < 1e-3);
    }

    /// The paper is framed below the rows: its middle shows in the middle
    /// of the free part of the view.
    #[test]
    fn the_paper_is_framed_below_the_rows() {
        use paper_geom::Angle;

        use crate::view::ViewOffset;
        let subject = Bounds { centre: DVec3::new(1.0, 0.7, 0.0), radius: 0.2 };
        let orbit = Orbit { subject, yaw: Angle::from_degrees(0.0), pitch: Angle::from_degrees(58.0), room: 1.2 };
        let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(720.0, 680.0));
        let rows = 140.0;
        let framed = framed_between(orbit, view, rows, 0.0);
        let aspect = f64::from(view.width() / view.height());
        let camera = ViewOffset::default().camera(&framed.framing(aspect));
        let seen = camera.to_ndc(subject.centre, aspect).expect("in front of the eye");
        // Normalised device y runs from -1 at the bottom of the view to 1
        // at its top: the free part's middle lies `rows` points lower.
        let free_middle = -f64::from(rows) / f64::from(view.height());
        assert!((seen.y - free_middle).abs() < 0.02, "{seen:?} {free_middle}");
        assert!(framed.subject.radius >= subject.radius, "never nearer");
    }

    /// The note, the line's row and the cards keep out of each other, and
    /// the rows hang from the top of the view: a view whose bottom moves,
    /// as above the sheet of an upright phone, leaves them where they are.
    #[test]
    fn the_rows_hang_from_the_top_of_the_view() {
        let view = Rect::from_min_size(pos2(280.0, 48.0), vec2(720.0, 680.0));
        let at = places(view, 56.0, 20.0, 56.0);
        assert!(at.note.top() > at.top.bottom() && at.line.top() > at.note.bottom());
        assert!(at.free.top() >= at.line.bottom() && at.free.bottom() == view.bottom());
        assert!(view.contains_rect(at.top) && view.contains_rect(at.line));
        let shorter = Rect::from_min_size(view.min, vec2(720.0, 300.0));
        let moved = places(shorter, 56.0, 20.0, 56.0);
        assert_eq!((moved.top, moved.note, moved.line), (at.top, at.note, at.line));
    }
}
