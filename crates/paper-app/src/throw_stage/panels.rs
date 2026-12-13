//! The panels of the throw screen (D18 "Layout"): the throw panel on the
//! left, the flight panel with the flight record on the right, the tool
//! row, the hint line, and the cards over the view. They show the stage and
//! return what the player asked for as a [`Command`]; they change nothing
//! of the stage themselves.
//!
//! Each panel is ordered by what a player looks at after a throw, because
//! a panel in the sheet of a phone shows only its first rows without
//! scrolling. The flight panel starts with the flight record and what
//! happened in the flight, and the numbers of the moment follow. The throw
//! panel has the speed and the angle first, then the balance of the plane,
//! which says why it flew as it did, then the three finer values.

use std::borrow::Cow;

use egui::{Align2, Pos2, Rect, Stroke, Ui, Vec2};
use paper_flight::flex::{PaperBend, ReleaseShape};
use paper_flight::{AeroParams, Ending, FlightClass, FlightEvent, FlightReport, SpeedRange, Tip};
use paper_geom::Angle;

use super::arrow::{Arrow, Grip};
use super::flight::{self, Flown, Pace, Path, Readiness, Reading};
use super::phase::{Aiming, Card, Hand, Landed, Phase, Replay, Series, SeriesDone, SeriesThrow};
use super::record::{self, Log, Record};
use super::session::{Look, Session, pending};
use super::settings::{Paper, PaperStiffness, ThrowMode, range};
use super::text::ToolWords;
use super::{SERIES_THROWS, ThrowState, ThrowTab, balance, text};
use crate::screen::{Areas, PanelAreas, ScreenFrame};
use crate::state::Step;
use crate::ui::registry::{self, TestId};
use crate::ui::widgets::{self, Names, Scale, Tone, Unit};
use crate::ui::{layout, theme};

/// What the player asked for with a control of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// Throw with the exact fields.
    Throw,
    /// "Throw again": the plane back into the hand, set up as before (D90).
    ThrowAgain,
    /// "Repeat the throw": the throw set up, once more as a hand repeats it.
    Repeat,
    /// Replay the flight, in slow motion.
    Replay,
    CloseReplay,
    /// "Throw it 20 times".
    Series,
    StopSeries,
    /// "Change the plane": open the step in which the change is made.
    ChangePlane(Step),
    /// Back to the camera of the screen: the one that follows the plane, or
    /// the view of the hand.
    Follow,
    /// Play or pause the replay.
    TogglePlay,
    /// Show this moment of the flight, in seconds since release.
    Scrub(f64),
    ToggleSlow,
    /// Skip to the end of the flight.
    Skip,
    /// Take the result card off the view, and put it back.
    HideCard,
    ShowCard,
    /// The switch "Forces" (D115).
    ToggleForces,
}

/// What the panels did in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shown {
    pub command: Option<Command>,
    /// Where the card over the view stands, if there is one: the camera
    /// shows the plane beside it.
    pub card: Option<Rect>,
}

/// The scale of the angle of attack gauge, in degrees: twice the stall
/// angle, so the stall mark stands in the middle.
const ATTACK_SCALE: f64 = 2.0;
/// Below this height of the view, in points, a card over it is the short
/// one: a phone on its side, or a small phone held upright.
const COMPACT_BELOW: f32 = 420.0;
/// Below this width of the view a card stands in the middle of it.
const NARROW_BELOW: f32 = 2.0 * theme::CARD_WIDTH;
/// Width of a filled button that stands in a row with others: "Throw
/// again" on the short card.
const BUTTON_IN_ROW: f32 = 104.0;
/// The marks of the events on the replay's time slider reach from this far
/// above the middle of the timeline to this far above it: over the rail.
const EVENT_TICK: (f32, f32) = (10.0, 3.0);

/// Draws everything around the 3D view for one frame. No bar stands at
/// the bottom (D116): the tools stand under the throw panel, or over the view
/// where the panels are one sheet that may be closed; the timeline of a
/// landed flight is a strip at the bottom of the view, with the cards above
/// it; the hint is a free note at the top of the view.
pub fn show(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, ThrowTab>,
    session: &Session,
    state: &mut ThrowState,
    touch: bool,
) -> Shown {
    let presses = Presses { live: session.takes_presses() };
    let view = frame.view.rect;
    // What stands at the bottom of the view keeps out of the reach of the
    // grip of a phone's sheet.
    let bottom = view.with_max_y(view.bottom() - layout::grip_reach(widgets::metrics(ui), frame));
    let cards = cards_room(ui, bottom, touch);
    let (from_panels, narrow) = match frame.areas.panels {
        PanelAreas::Sides { left, right } => {
            // The tools stand at the foot of the throw panel, which does not
            // scroll: in the same place whatever the panel shows (D116).
            let room = left.width() - 2.0 * theme::SPACE_3;
            let words = tool_words(ui, false, short_card(cards), room);
            let foot = tools_height(ui, words, false, short_card(cards), room);
            let shows = Shows { session, forces: state.forces };
            let throw = |ui: &mut Ui| throw_panel(ui, session, state, presses, touch, false);
            let tools = |ui: &mut Ui| tools(ui, presses, shows, words, cards);
            let (throw, tools) = widgets::panel_with_foot(ui, "throw-panel", left, foot, throw, tools);
            let throw = throw.or(tools);
            let flight = widgets::panel(ui, "flight-panel", right, |ui| flight_panel(ui, session, state, false));
            (throw.or(flight), false)
        }
        PanelAreas::Sheet { tab, body: Some(body) } => {
            let command = widgets::panel_body(ui, "throw-sheet", body, |ui| match tab {
                ThrowTab::Throw => throw_panel(ui, session, state, presses, touch, true),
                ThrowTab::Flight => flight_panel(ui, session, state, true),
            });
            (command, true)
        }
        PanelAreas::Sheet { body: None, .. } => (None, true),
    };
    // The sheet may be closed: there the tools stand over the view.
    let (from_tools, below_tools) = if narrow {
        let with_throw = state.mode == ThrowMode::Exact;
        let (room, hides) = (view.width() - 2.0 * theme::SPACE_2, short_card(cards));
        let words = tool_words(ui, with_throw, hides, room);
        // A line each, so that the hall beside a shorter line takes the
        // pointer: an area takes it over the whole of its rectangle.
        let gap = ui.spacing().item_spacing.y;
        let (mut command, mut top) = (None, view.top() + theme::SPACE_2);
        for (index, line) in tool_lines(ui, words, with_throw, hides, room).into_iter().enumerate() {
            let shows = Shows { session, forces: state.forces };
            let (pressed, rect) = over_the_view(ui, view, top, index, |ui| tool_line(ui, presses, shows, words, line));
            command = command.or(pressed);
            top = rect.bottom() + gap;
        }
        (command, top - gap)
    } else {
        (None, view.top())
    };
    let (from_timeline, strip) = timeline(ui, bottom, session, presses, touch);
    // The hint after a landing asks for a press on the plane only where the
    // plane can be seen (review of step A1, finding 2). Elsewhere it names
    // "Throw again".
    let plane =
        session.targets(state, &frame.view.projection, widgets::metrics(ui)).and_then(|t| t.target(Grip::Plane));
    let covers = [session.card, strip];
    let in_sight = |place: Rect| plane.is_some_and(|plane| in_sight(plane, view, below_tools, place, &covers));
    let room = view.with_min_y(below_tools);
    let least = 1 + usize::from(narrow);
    let (mut words, mut tone) = hint(&session.phase, state.mode, touch, narrow, true);
    let mut hint_place = hint_place(ui, room, &words, least);
    if matches!(session.phase, Phase::Landed(_)) && !in_sight(hint_place) {
        (words, tone) = hint(&session.phase, state.mode, touch, narrow, false);
        hint_place = self::hint_place(ui, room, &words, least);
    }
    let hint = words;
    // The cards stand below the tools on the view, too.
    let cards = cards.with_min_y(cards.top().max(below_tools + theme::SPACE_2));
    let (from_card, card) = match &session.phase {
        Phase::Landed(Landed { card: Card::Hidden, .. }) => (None, None),
        Phase::Landed(landed) => {
            let marked = session.mark_of(landed.origin.set(), landed.flown.paper());
            result_card(ui, cards, landed, session, presses, marked)
        }
        Phase::SeriesDone(done) => series_card(ui, cards, done, session, presses),
        Phase::Replay(replay) => replay_card(ui, cards, replay, presses),
        Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) => (None, None),
    };
    // The card and the timeline under it show whole (D37).
    if let Some(card) = card {
        widgets::need_view_height(ui.ctx(), view.bottom() - card.top() + theme::SPACE_4);
    }
    // A card that reaches up to the hint, in a view too low for both,
    // takes its place: the hint gives way.
    if card.is_none_or(|card| !card.intersects(hint_place)) {
        hint_note(ui, hint_place, &hint, tone);
    }
    Shown { command: from_panels.or(from_tools).or(from_timeline).or(from_card), card }
}

/// Whether the plane, whose target is `plane`, can be seen for a press: in
/// `view`, below the tools that end at `below_tools`, clear of the hint at
/// `hint` and of what covers the view: the card (the one of the last
/// frame) and the floating timeline (review of the screens fix rounds,
/// finding 6).
pub(super) fn in_sight(plane: Rect, view: Rect, below_tools: f32, hint: Rect, covers: &[Option<Rect>]) -> bool {
    let centre = plane.center();
    view.contains(centre)
        && centre.y > below_tools
        && !plane.intersects(hint)
        && !covers.iter().flatten().any(|cover| cover.contains(centre))
}

/// The place of the hint (D116): a free note at the top of `room`, the view below the
/// tools that stand on it. It has as many lines as `hint` needs at the
/// width of `room`, at least `least` and at most what `room` holds: the
/// view beside two side panels is narrow too, and nothing may cut a hint.
/// Two lines at least where the panels are one sheet, so that the
/// place of a phone's hint does not jump between its short texts.
fn hint_place(ui: &Ui, room: Rect, hint: &str, least: usize) -> Rect {
    let band = room.shrink(theme::SPACE_2);
    let with = |rows| Rect::from_min_size(band.min, Vec2::new(band.width(), widgets::free_note_height(ui, rows)));
    let most = widgets::free_note_rows(ui, band.height()).max(least);
    (least..most).map(with).find(|place| widgets::free_note_fits(ui, *place, hint)).unwrap_or_else(|| with(most))
}

/// The hint at its place.
fn hint_note(ui: &Ui, place: Rect, hint: &str, tone: Tone) {
    widgets::free_note(ui, place, hint, tone);
    registry::record_rect(ui, TestId::new("throw-hint"), place);
}

/// The part of `view` the cards stand in, `view` without the reach of the
/// grip of a phone's sheet: above the place of the timeline,
/// whether the timeline shows or not, so that a card is the short one in
/// the same windows in every phase ([`short_card`]).
fn cards_room(ui: &Ui, view: Rect, touch: bool) -> Rect {
    let strip = timeline_height(ui, touch) + 2.0 * theme::SPACE_2;
    view.with_max_y(view.bottom() - strip - theme::SPACE_4)
}

/// The height of the timeline's contents: the row of its slider, and where
/// a keyboard is at hand the line under it that says how to scrub from the
/// view (D119). A touch screen has no Shift, so it has no such line.
fn timeline_height(ui: &Ui, touch: bool) -> f32 {
    let row = widgets::metrics(ui).control_height;
    if touch { row } else { row + ui.fonts_mut(|fonts| fonts.row_height(&scrub_font())) }
}

/// The font of the line under the timeline.
fn scrub_font() -> egui::FontId {
    egui::FontId::proportional(theme::TEXT_SMALL)
}

/// The screen around the view for a plane that cannot fly: `sentence` says
/// why, and one button leads back to the Fold step.
pub fn grounded(ui: &mut Ui, areas: &Areas<ThrowTab>, view: Rect, sentence: &str) -> Option<Command> {
    let change = |ui: &mut Ui| {
        let id = TestId::new("change-plane");
        widgets::tool_button(ui, id, text::CHANGE_PLANE, false, true).clicked()
    };
    let says_why = |ui: &mut Ui| {
        widgets::panel_title(ui, text::THROW);
        widgets::verdict(ui, sentence, Tone::Problem);
        change(ui)
    };
    let changes = match areas.panels {
        PanelAreas::Sides { left, right } => {
            widgets::panel(ui, "flight-panel", right, |ui| widgets::panel_title(ui, text::FLIGHT));
            widgets::panel(ui, "throw-panel", left, says_why)
        }
        // On the view, so it is there on a phone with the sheet closed too.
        PanelAreas::Sheet { body, .. } => {
            if let Some(body) = body {
                widgets::panel_body(ui, "throw-sheet", body, |ui| widgets::verdict(ui, sentence, Tone::Problem));
            }
            let (changes, rect) = over_the_view(ui, view, view.top() + theme::SPACE_2, 0, change);
            hint_note(ui, hint_place(ui, view.with_min_y(rect.bottom()), sentence, 2), sentence, Tone::Problem);
            changes
        }
    };
    changes.then_some(Command::ChangePlane(Step::Fold))
}

/// The rule for a press after the screen became another (D92), in one
/// place. Every control whose action depends on the phase is drawn through
/// it: "Throw", the tools, the cards' buttons and the
/// timeline. While the screen takes no press ([`Session::takes_presses`])
/// they are drawn off and take none.
#[derive(Debug, Clone, Copy)]
struct Presses {
    live: bool,
}

impl Presses {
    /// A tool, or a button like it on a card. Each under its
    /// own name: the tools of two phases stand at the same place, and a
    /// press on one must not end as a click on the other.
    fn tool(self, ui: &mut Ui, name: &'static str, label: &str, selected: bool, enabled: bool) -> bool {
        let enabled = enabled && self.live;
        ui.push_id(name, |ui| widgets::tool_button(ui, TestId::new(name), label, selected, enabled)).inner.clicked()
    }

    /// A tool that is a switch, on while `on`, with the tooltip `note`.
    fn switch_tool(self, ui: &mut Ui, name: &'static str, label: &str, on: bool, note: &str) -> bool {
        let enabled = self.live;
        let button = |ui: &mut Ui| widgets::tool_button(ui, TestId::new(name), label, on, enabled).on_hover_text(note);
        ui.push_id(name, button).inner.clicked()
    }

    /// A filled button.
    fn primary(self, ui: &mut Ui, name: &'static str, label: &str, enabled: bool) -> bool {
        let enabled = enabled && self.live;
        ui.push_id(name, |ui| widgets::primary_button(ui, TestId::new(name), label, enabled)).inner.clicked()
    }

    /// Controls of the kit that are not switched off one by one: a switch,
    /// the timeline.
    fn within<R>(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
        if self.live { contents(ui) } else { ui.add_enabled_ui(false, contents).inner }
    }
}

/// Whether "Throw" with the exact fields can be pressed now, the same in
/// every layout. While a plane flies it can: it then skips to the end of
/// that flight, as the space key does ([`super::Session::obey`]), so no
/// flight is dropped before it lands in the record. During a series and a
/// replay it cannot: they own the tools, and a replay owns Space.
fn can_throw(phase: &Phase) -> bool {
    match phase {
        Phase::Aiming(_) | Phase::Flying(_) | Phase::Landed(_) | Phase::SeriesDone(_) => true,
        Phase::Series(_) | Phase::Replay(_) => false,
    }
}

/// The throw panel: the switch between the two ways to throw, how to aim
/// or the exact fields, the speeds the plane takes, its balance, and the
/// section "Simulation" with the switch "Paper bends" (D73). The tools
/// stand under it (D116).
///
/// With the exact fields, "Throw" stands above them, where it shows without
/// scrolling in every window (D18: the main action of a state is always in
/// sight). In the `narrow` layout it stands with the tools over the view
/// instead, where they also show with the sheet closed, and the tab of the
/// sheet names the panel, so it has no title of its own.
///
/// The balance drawing stands after the speed and the angle and before the
/// direction, the tilt and the bank: a window 800 points high shows it
/// without scrolling, and those three are set less often.
fn throw_panel(
    ui: &mut Ui,
    session: &Session,
    state: &mut ThrowState,
    presses: Presses,
    touch: bool,
    narrow: bool,
) -> Option<Command> {
    // The button of the section "Simulation" takes no row of its own: under
    // it, the speed and the balance stay in sight without scrolling. It
    // stands at the right of the title, or beside "Set the throw by
    // numbers" in the sheet of a phone, which has no title. A sheet too
    // narrow for both, such as one 296 points wide, says "By numbers": in
    // the Throw tab, under its name, that names what the numbers set.
    let mut exact = state.mode == ThrowMode::Exact;
    let id = ui.make_persistent_id("throw-simulation");
    let mut open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    let section = |ui: &mut Ui, open: &mut bool| {
        let id = TestId::new("throw-simulation");
        if widgets::tool_button(ui, id, text::SIMULATION, *open, true).on_hover_text(text::SIMULATION_NOTE).clicked() {
            *open = !*open;
        }
    };
    if narrow {
        let gap = theme::SPACE_3 + ui.spacing().item_spacing.x;
        let both = widgets::toggle_width(ui, text::EXACT) + gap + tools_width(ui, &[text::SIMULATION]);
        let words = if both <= ui.available_width() { text::EXACT } else { text::EXACT_SHORT };
        ui.horizontal_wrapped(|ui| {
            widgets::toggle(ui, TestId::new("throw-exact"), words, &mut exact);
            ui.add_space(theme::SPACE_3);
            section(ui, &mut open);
        });
    } else {
        ui.horizontal(|ui| {
            widgets::panel_title(ui, text::THROW);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| section(ui, &mut open));
        });
    }
    ui.data_mut(|data| data.insert_temp(id, open));
    if open {
        simulation(ui, session, state);
    }
    if !narrow {
        widgets::toggle(ui, TestId::new("throw-exact"), text::EXACT, &mut exact);
    }
    state.mode = if exact { ThrowMode::Exact } else { ThrowMode::AimAndHold };
    throw_fields(ui, session, state, presses, touch, narrow)
}

/// The section "Simulation" (request 186), under the title of the throw
/// panel while its button is on: closed at the start of a session, and as
/// simple as the owner asked, with two controls only. The switch "Paper
/// bends" (D73) with the line under it, and the paper's stiffness
/// ([`PaperStiffness`]).
fn simulation(ui: &mut Ui, session: &Session, state: &mut ThrowState) {
    let mut bends = state.paper == Paper::Bending;
    widgets::toggle(ui, TestId::new("throw-bends"), text::PAPER_BENDS, &mut bends)
        .on_hover_text(text::PAPER_BENDS_NOTE);
    state.paper = if bends { Paper::Bending } else { Paper::Stiff };
    paper_note(ui, session, state.paper);
    stiffness_slider(ui, &mut state.stiffness);
    widgets::separator(ui);
}

/// The steps of the slider "Stiffness", in powers of two: a fifth more or
/// less per step, sixteen steps from a quarter to four times copy paper.
const STIFFNESS_STEP: f64 = 0.25;

/// The slider of the paper's stiffness, evenly in powers of two, with its
/// value in times copy paper. Test name `throw-stiffness`.
fn stiffness_slider(ui: &mut Ui, stiffness: &mut PaperStiffness) {
    widgets::number_readout(ui, text::STIFFNESS, &text::stiffness(*stiffness));
    let mut doublings = stiffness.doublings();
    let height = widgets::metrics(ui).control_height;
    let slider = egui::Slider::new(&mut doublings, PaperStiffness::DOUBLINGS).step_by(STIFFNESS_STEP);
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = height;
            ui.add(slider.show_value(false).text(""))
        })
        .inner
        .on_hover_text(text::STIFFNESS_NOTE);
    registry::record(ui, TestId::new("throw-stiffness"), &response, true);
    *stiffness = PaperStiffness::from_doublings(doublings);
}

/// The fields of the throw panel under its switch of the way to throw: how
/// to aim or the exact fields, the speeds the plane takes, and its balance.
fn throw_fields(
    ui: &mut Ui,
    session: &Session,
    state: &mut ThrowState,
    presses: Presses,
    touch: bool,
    narrow: bool,
) -> Option<Command> {
    let handling = session.airframe.handling();
    // The two lines about the plane's stiff handling read longer with
    // bending paper: each keeps the place of its longer reading, so the
    // switch "Paper bends" moves nothing under it (D92).
    let papers = [Paper::Stiff, Paper::Bending];
    let speeds = papers.map(|paper| text::speeds(handling, paper));
    let speeds_line = |ui: &mut Ui, paper: Paper| {
        let shown = &speeds[usize::from(paper == Paper::Bending)];
        note_in_place(ui, Some(shown), &speeds.each_ref().map(String::as_str));
    };
    let release = papers.map(|paper| text::release_error(handling.yaw_stability(), paper));
    let releases = release.each_ref().map(String::as_str);
    let release = releases[usize::from(state.paper == Paper::Bending)];

    match state.mode {
        ThrowMode::AimAndHold => {
            widgets::separator(ui);
            widgets::paragraph(ui, if touch { text::AIM_HELP_TOUCH } else { text::AIM_HELP });
            // The rows set what the arrow sets, read from and written to
            // the same place (D118), so the panel stays the complete way to
            // set the throw. While a throw charges or waits they show the
            // throw it makes, the strength it has reached, and take nothing.
            let gauge = session.gauge();
            let held = match &session.phase {
                Phase::Aiming(Aiming { hand: hand @ (Hand::Charging(_) | Hand::Waiting(_)), .. }) => {
                    Some(pending(state, hand, gauge))
                }
                _ => None,
            };
            let mut shown = held.map_or(state.arrow(gauge), |thrown| Arrow {
                elevation: thrown.angles.elevation,
                heading: thrown.angles.heading,
                speed: thrown.speed,
            });
            let limits = state.arrow_limits(gauge);
            let folds = session.can_fold_from(state.mark_angles(), state.paper);
            // In the order of the exact fields: the balance after the
            // strength and the angle, so that a window 800 points high
            // shows it whole (review of step A1, finding 8).
            let free = held.is_none();
            let first = ui
                .add_enabled_ui(free, |ui| {
                    let speeds = handling.throw_speeds();
                    let speed = speed_slider(ui, &mut shown.speed, limits.speed, speeds.as_ref(), folds);
                    speeds_line(ui, state.paper);
                    // The gauge shows the mark only while it charges.
                    mark_line(ui, session, state);
                    let angle = angle_slider(ui, "throw-angle", text::ANGLE, &mut shown.elevation, limits.elevation);
                    speed || angle
                })
                .inner;
            widgets::separator(ui);
            balance::show(ui, &handling.balance);
            widgets::separator(ui);
            let direction = ui
                .add_enabled_ui(free, |ui| {
                    angle_slider(ui, "throw-direction", text::DIRECTION, &mut shown.heading, limits.heading)
                })
                .inner;
            if first || direction {
                state.set_arrow(shown, gauge);
            }
            note_in_place(ui, Some(release), &releases);
            None
        }
        ThrowMode::Exact => {
            let throw = !narrow && {
                ui.add_space(theme::SPACE_1);
                presses.primary(ui, "throw", text::THROW, can_throw(&session.phase))
            };
            // No rule under "Throw": it heads the fields it throws, and the
            // place keeps "Glides at" whole in a window 800 points high
            // (review of step A1, finding 8).
            let folds = session.can_fold_from(state.mark_angles(), state.paper);
            speed_slider(ui, &mut state.speed, range::SPEED, handling.throw_speeds().as_ref(), folds);
            // Right under the band and the marks they explain.
            speeds_line(ui, state.paper);
            mark_line(ui, session, state);
            let angles = &mut state.angles;
            angle_slider(ui, "throw-angle", text::ANGLE, &mut angles.elevation, range::ELEVATION);
            widgets::separator(ui);
            balance::show(ui, &handling.balance);
            widgets::separator(ui);
            angle_slider(ui, "throw-direction", text::DIRECTION, &mut angles.heading, range::HEADING);
            angle_slider(ui, "throw-tilt", text::TILT, &mut angles.tilt, range::TILT);
            angle_slider(ui, "throw-bank", text::BANK, &mut angles.bank, range::BANK);
            // A panel 800 points high has no line to spare above the
            // balance: what becomes of an error of the release stands
            // under the angles that set one (D80, request 88).
            note_in_place(ui, Some(release), &releases);
            throw.then_some(Command::Throw)
        }
    }
}

/// What is known of the mark "can fold up" at the angle and the paper set
/// (D77, D80): that the scan looks for it, the angle and paper it is for,
/// or that no test throw folded the plane up. A plane that cannot bend
/// never folds up and leaves the place empty.
fn mark_line(ui: &mut Ui, session: &Session, state: &ThrowState) {
    let (marked, paper) = (state.mark_angles(), state.paper);
    let (mark, no_mark) = (text::fold_mark_for(marked.elevation), text::no_fold_for(marked.elevation));
    let airframe = &session.airframe;
    let shown = match (airframe.seeks_mark(marked, paper), airframe.can_fold_from(marked, paper)) {
        (true, _) => Some(text::SEEKING_MARK),
        (false, Some(_)) => Some(mark.as_str()),
        (false, None) if airframe.scanned(marked, paper) => Some(no_mark.as_str()),
        (false, None) => None,
    };
    note_in_place(ui, shown, &[text::SEEKING_MARK, &mark, &no_mark]);
}

/// A note of `shown`, or none, in a place as high as the tallest of `texts`
/// at the panel's width: when it shows another of them, or none, nothing
/// below it moves (D80, D92). `shown` is one of `texts`.
fn note_in_place(ui: &mut Ui, shown: Option<&str>, texts: &[&str]) {
    let width = ui.available_width();
    let height = texts
        .iter()
        .map(|text| {
            let text = egui::WidgetText::from(*text);
            text.into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::FontSelection::Default).size().y
        })
        .fold(0.0, f32::max);
    ui.allocate_ui(Vec2::new(width, height), |ui| {
        ui.set_min_height(height);
        if let Some(shown) = shown {
            widgets::note(ui, shown);
        }
    });
}

/// The line under the switch "Paper bends" (D73, test name `throw-bends`):
/// that the bending model, which both papers need (D68), is being worked
/// out, or why the plane flies stiff and never folds up. Once the model is
/// there it shows nothing: the switch moves nothing under it (D92), and
/// what the switch does is its tooltip.
///
/// With the switch off the wait is told only where it blocks a frame, in
/// the browser: natively the model comes on its thread.
fn paper_note(ui: &mut Ui, session: &Session, paper: Paper) {
    match (paper, session.airframe.readiness()) {
        (Paper::Stiff, Readiness::Waiting) if flight::RUNS_BESIDE => {}
        (_, Readiness::Waiting) => widgets::note(ui, text::preparing(paper)),
        (_, Readiness::Cannot(why)) => widgets::verdict(ui, text::cannot_bend(why), Tone::Problem),
        (_, Readiness::Ready) => {}
    }
}

/// The slider and the number field of the release speed. `speeds` are the
/// speeds the plane takes: a yellow band on the slider where it glides and
/// a named mark where it starts to loop, at the places the slider's handle
/// has for those speeds. `folds` is the slowest speed at which a throw can
/// fold the plane up ([`super::Session::can_fold_from`], D77), a second
/// named mark. The marks' names stand in one row that is always there.
/// Test names: `throw-speed`, `throw-speed-number`, `throw-speed-band` and
/// `throw-speed-mark-1`, `-2` for the marks in that order.
/// The slider of the speed over `limits`, with the band of the speeds the
/// plane takes and its marks. Whether the player changed it.
fn speed_slider(
    ui: &mut Ui,
    speed: &mut f64,
    limits: std::ops::RangeInclusive<f64>,
    speeds: Option<&SpeedRange>,
    folds: Option<f64>,
) -> bool {
    let loops = speeds.map(|speeds| (speeds.loops_above, text::LOOPS));
    let marks: Vec<(f64, &str)> =
        loops.into_iter().chain(folds.map(|at| (at, text::MAY_FOLD))).filter(|(at, _)| limits.contains(at)).collect();
    // The row of names is there before the first mark: a mark found while
    // the player types a speed moves nothing (D80).
    let band = speeds.map(|speeds| speeds.slowest..=speeds.fastest);
    let scale = Scale { band, marks: &marks, names: Names::OneRowKept };
    let id = TestId::new("throw-speed");
    widgets::number_slider(ui, id, text::SPEED, speed, limits, Unit::MetresPerSecond, &scale).changed()
}

/// A slider and a number field for an angle in degrees. Whether the player
/// changed it.
fn angle_slider(
    ui: &mut Ui,
    id: &'static str,
    label: &str,
    angle: &mut Angle,
    range: std::ops::RangeInclusive<f64>,
) -> bool {
    let mut degrees = angle.degrees();
    let id = TestId::new(id);
    let changed =
        widgets::number_slider(ui, id, label, &mut degrees, range, Unit::Degrees, &Scale::default()).changed();
    if changed {
        *angle = Angle::from_degrees(degrees);
    }
    changed
}

/// The flight the view shows as a finished one, and the moment of it that
/// shows: its end, or where the replay stands.
fn shown_flight(phase: &Phase) -> Option<(&Flown, f64)> {
    match phase {
        Phase::Landed(landed) => Some((&landed.flown, landed.flown.duration())),
        Phase::Replay(replay) => Some((&replay.landed.flown, replay.time)),
        Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
    }
}

/// The last of `events` that has happened `time` seconds after release.
fn latest(events: &[FlightEvent], time: f64) -> Option<usize> {
    events.iter().rposition(|event| event.time() <= time)
}

/// The flight panel: the flight record, the readouts of the plane the view
/// shows, and what happened in the flight. A press on an event shows its
/// moment in the replay. In the sheet of the `narrow` layout the tab names
/// the panel, so it has no title of its own.
fn flight_panel(ui: &mut Ui, session: &Session, state: &ThrowState, narrow: bool) -> Option<Command> {
    if !narrow {
        widgets::panel_title(ui, text::FLIGHT);
    }
    record::show(ui, &lines(session, &state.log));
    widgets::separator(ui);

    let reading = reading(session, state);
    let shown = |unit: Unit, value: fn(&Reading) -> f64| {
        reading.as_ref().map_or_else(|| text::NO_VALUE.to_owned(), |reading| unit.format(value(reading)))
    };
    widgets::live_readout(ui, text::DISTANCE, &shown(Unit::Metres, |reading| reading.distance));
    widgets::live_readout(ui, text::TIME, &shown(Unit::Seconds, |reading| reading.time));
    widgets::live_readout(ui, text::SPEED, &shown(Unit::MetresPerSecond, |reading| reading.speed));
    // The plane's own stall angle; the force model's for a plane without lift.
    let stall = session.airframe.handling().balance.stall_angle.unwrap_or(AeroParams::default().stall_angle).degrees();
    let attack = reading.map_or(0.0, |reading| reading.angle_of_attack.degrees());
    let scale = 0.0..=(stall * ATTACK_SCALE);
    widgets::gauge(ui, text::ANGLE_OF_ATTACK, attack, scale, Unit::Degrees, Some((stall, text::STALL)));
    // How far bending paper has bent so far, for the plane the view shows:
    // the larger of the card's two numbers (weakness 161). The row is there
    // whenever the paper of that plane bends, also before it has bent, so
    // that the events under it stay where they are (D92).
    let (bends, bent) = match &session.phase {
        Phase::Flying(flying) => (flying.flight.paper() == Paper::Bending, flying.flight.bend()),
        Phase::Landed(_) | Phase::Replay(_) => shown_flight(&session.phase)
            .map_or((false, None), |(flown, time)| (flown.paper() == Paper::Bending, flown.bent_until(time))),
        Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => (false, None),
    };
    if bends {
        let degrees = |bent: PaperBend| Unit::Degrees.format(bent.largest().degrees());
        let value = bent.map_or_else(|| text::NO_VALUE.to_owned(), degrees);
        widgets::live_readout(ui, text::BENT, &value);
    }
    if let Phase::Series(Series { done, .. }) = &session.phase {
        widgets::live_readout(ui, text::THROWS, &text::progress(done.len(), SERIES_THROWS));
    }
    // The list of events last: it is as long as the flight had events,
    // and the readouts above it stay in sight on a laptop's screen (R13).
    shown_flight(&session.phase).and_then(|(flown, time)| {
        let events = &flown.report().events;
        if !events.is_empty() {
            widgets::separator(ui);
        }
        let now = matches!(session.phase, Phase::Replay(_)).then(|| latest(events, time)).flatten();
        let mut pressed = None;
        for (index, event) in events.iter().enumerate() {
            let id = TestId::indexed("flight-event", index + 1);
            if widgets::list_row(ui, id, index + 1, &text::event_at(event), now == Some(index)).clicked() {
                pressed = Some(Command::Scrub(event.time()));
            }
        }
        pressed
    })
}

/// What the flight panel reads: the plane in flight, landed or replayed, or
/// the plane in the hand as it would be released.
fn reading(session: &Session, state: &ThrowState) -> Option<Reading> {
    match &session.phase {
        Phase::Flying(flying) => Some(Reading::of(&flying.flight.state(), flying.flight.time())),
        Phase::Aiming(aiming) => {
            Some(Reading::of(&pending(state, &aiming.hand, session.gauge()).params().release(), 0.0))
        }
        Phase::Landed(_) | Phase::Replay(_) => shown_flight(&session.phase).map(|(flown, time)| flown.reading_at(time)),
        Phase::Series(_) | Phase::SeriesDone(_) => None,
    }
}

/// The lines of the flight record in this frame.
fn lines<'a>(session: &'a Session, log: &'a Log) -> Record<'a> {
    match &session.phase {
        Phase::Flying(flying) => {
            let kept = flying.flight.kept();
            let now = flying.flight.state().position;
            let so_far = Path::through(kept.iter().map(|state| state.position), kept.len(), record::LINE_POINTS);
            let current = so_far.points().iter().copied().chain([now]).collect();
            Record { earlier: log.throws(), current: Cow::Owned(current), marker: Some(now), events: Vec::new() }
        }
        Phase::Landed(_) | Phase::Replay(_) => {
            // The log gets a flight when it lands, so the newest line of
            // the log is the flight that a result or a replay shows.
            let Some(((flown, time), (newest, earlier))) = shown_flight(&session.phase).zip(log.throws().split_last())
            else {
                return Record::default();
            };
            let events = flown.report().events.iter().map(|event| flown.state_at(event.time()).position).collect();
            let marker = Some(flown.state_at(time).position);
            Record { earlier, current: Cow::Borrowed(newest.points()), marker, events }
        }
        Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => {
            Record { earlier: log.throws(), ..Record::default() }
        }
    }
}

/// The places of the tools (D116), in their order: "Throw" in a phone's
/// place with the exact fields, one place for "Throw it 20 times", "Skip to
/// the end" and "Stop", "Repeat the throw", the switch "Forces" (D115),
/// "Show the result" where the
/// result's card can be taken away, and the way back to the screen's camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Throw,
    Phase,
    Repeat,
    Forces,
    ShowCard,
    Camera,
}

/// The places of the tools with their widths, each as wide as the widest
/// of its labels, in lines as wide as `room`: the same lines in every
/// phase, so no tool moves when the phase changes (D92).
fn tool_lines(ui: &Ui, words: &ToolWords, with_throw: bool, hides: bool, room: f32) -> Vec<Vec<(Place, f32)>> {
    let places = [
        with_throw.then(|| (Place::Throw, tools_width(ui, &[text::THROW]))),
        Some((Place::Phase, tools_width(ui, &[words.series, words.skip, words.stop_series]))),
        Some((Place::Repeat, tools_width(ui, &[words.repeat]))),
        Some((Place::Forces, tools_width(ui, &[words.forces]))),
        hides.then(|| (Place::ShowCard, tools_width(ui, &[words.show_card]))),
        Some((Place::Camera, tools_width(ui, &[words.follow, words.reset_view]))),
    ];
    let gap = ui.spacing().item_spacing.x;
    let mut lines: Vec<Vec<(Place, f32)>> = Vec::new();
    for place in places.into_iter().flatten() {
        match lines.last_mut() {
            Some(line) if line.iter().map(|(_, width)| width + gap).sum::<f32>() + place.1 <= room => line.push(place),
            _ => lines.push(vec![place]),
        }
    }
    lines
}

/// The words of the tools in `room` points of width: in full where they
/// take no more lines than the short ones.
fn tool_words(ui: &Ui, with_throw: bool, hides: bool, room: f32) -> &'static ToolWords {
    let lines = |words| tool_lines(ui, words, with_throw, hides, room).len();
    if lines(&text::TOOLS) <= lines(&text::TOOLS_SHORT) { &text::TOOLS } else { &text::TOOLS_SHORT }
}

/// How high the tools stand in `room` points of width.
fn tools_height(ui: &Ui, words: &ToolWords, with_throw: bool, hides: bool, room: f32) -> f32 {
    let lines = tool_lines(ui, words, with_throw, hides, room).len() as f32;
    lines * widgets::metrics(ui).control_height + (lines - 1.0).max(0.0) * ui.spacing().item_spacing.y
}

/// The tools of the screen (D116) at the foot of the throw panel, in the
/// lines of [`tool_lines`]; over the view of a phone each line stands in
/// an area of its own ([`over_the_view`]). Every tool has its place in
/// every phase and is off while it has nothing to do (D92). `cards` is the
/// room of the cards over the view, which says whether the result's card
/// can be taken away.
fn tools(ui: &mut Ui, presses: Presses, shown: Shows<'_>, words: &ToolWords, cards: Rect) -> Option<Command> {
    let lines = tool_lines(ui, words, false, short_card(cards), ui.available_width());
    lines.into_iter().fold(None, |command, line| command.or(tool_line(ui, presses, shown, words, line)))
}

/// What the tools show: the session, and whether the switch "Forces" is on.
#[derive(Clone, Copy)]
struct Shows<'a> {
    session: &'a Session,
    forces: bool,
}

/// One line of the tools, each in its place of [`tool_lines`].
fn tool_line(
    ui: &mut Ui,
    presses: Presses,
    shown: Shows<'_>,
    words: &ToolWords,
    line: Vec<(Place, f32)>,
) -> Option<Command> {
    let height = widgets::metrics(ui).control_height;
    let mut command = None;
    ui.horizontal(|ui| {
        for (place, width) in line {
            let size = Vec2::new(width, height);
            let pressed = ui
                .allocate_ui(size, |ui| {
                    ui.set_min_size(size);
                    tool(ui, presses, shown, words, place)
                })
                .inner;
            command = command.or(pressed);
        }
    });
    command
}

/// The tool at `place` (see [`Place`]).
fn tool(ui: &mut Ui, presses: Presses, shown: Shows<'_>, words: &ToolWords, place: Place) -> Option<Command> {
    let Shows { session, forces } = shown;
    let phase = &session.phase;
    match place {
        Place::Throw => presses.primary(ui, "throw", text::THROW, can_throw(phase)).then_some(Command::Throw),
        Place::Phase => match phase {
            Phase::Flying(flying) => {
                let skips = flying.pace == Pace::Fast;
                presses.tool(ui, "throw-skip", words.skip, skips, true).then_some(Command::Skip)
            }
            Phase::Series(_) => {
                presses.tool(ui, "throw-series-stop", words.stop_series, false, true).then_some(Command::StopSeries)
            }
            Phase::Aiming(_) | Phase::Landed(_) | Phase::Replay(_) | Phase::SeriesDone(_) => {
                presses.tool(ui, "throw-series", words.series, false, true).then_some(Command::Series)
            }
        },
        // There in every phase, so nothing moves when it turns on (D90).
        Place::Repeat => presses
            .tool(ui, "throw-repeat", words.repeat, false, phase.to_repeat().is_some())
            .then_some(Command::Repeat),
        // A switch with its place in every phase (D115): it can be flipped
        // where no arrows show, and they come with the next flight.
        Place::Forces => presses
            .switch_tool(ui, "throw-forces", words.forces, forces, text::FORCES_NOTE)
            .then_some(Command::ToggleForces),
        Place::ShowCard => {
            let hidden = matches!(phase, Phase::Landed(Landed { card: Card::Hidden, .. }));
            presses.tool(ui, "card-show", words.show_card, false, hidden).then_some(Command::ShowCard)
        }
        Place::Camera => camera_back(ui, presses, session, words).then_some(Command::Follow),
    }
}

/// The timeline of the last landed flight (D90, D116): a strip at the
/// bottom of the view, in the result as in the replay, and under its
/// slider, except on a touch screen, the line that says how to scrub from
/// the view (D119). Before the first landing, in flight and during a
/// series there is none.
fn timeline(
    ui: &mut Ui,
    view: Rect,
    session: &Session,
    presses: Presses,
    touch: bool,
) -> (Option<Command>, Option<Rect>) {
    let shown = match &session.phase {
        Phase::Landed(landed) => (&landed.flown, landed.flown.duration(), false),
        Phase::Replay(replay) => (&replay.landed.flown, replay.time, replay.playing),
        Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) | Phase::SeriesDone(_) => return (None, None),
    };
    let (flown, time, playing) = shown;
    let rect = widgets::bottom_strip(ui, "throw-timeline", view, timeline_height(ui, touch));
    registry::record_rect(ui, TestId::new("throw-timeline"), rect);
    let row = rect.with_max_y(rect.top() + widgets::metrics(ui).control_height);
    if !touch {
        let line = rect.with_min_y(row.bottom());
        let painter = ui.painter().with_clip_rect(line);
        painter.text(line.left_center(), Align2::LEFT_CENTER, text::SCRUB_HINT, scrub_font(), theme::PENCIL);
        registry::record_rect(ui, TestId::new("throw-scrub-hint"), line);
    }
    (presses.within(ui, |ui| time_bar(ui, row, (flown, time), playing)), Some(rect))
}

/// One line of tools that floats over the view at its left edge from
/// `top` down, without paper behind it: the tools of the screen where the
/// panels are one sheet that may be closed. `line` counts the lines from
/// the top. The line takes the pointer from the view behind it, the gaps
/// between its tools too. Returns where it stands, too.
fn over_the_view<R>(ui: &mut Ui, view: Rect, top: f32, line: usize, contents: impl FnOnce(&mut Ui) -> R) -> (R, Rect) {
    let anchor = Align2::LEFT_TOP;
    let room = view.shrink(theme::SPACE_2);
    let shown = egui::Area::new(egui::Id::unique("throw-view-tools").with(line))
        .order(egui::Order::Middle)
        .sense(egui::Sense::CLICK | egui::Sense::DRAG)
        .fade_in(false)
        .pivot(anchor)
        .fixed_pos(Pos2::new(room.left(), top))
        .constrain_to(view)
        .show(ui.ctx(), |ui| {
            ui.set_max_width(room.width());
            contents(ui)
        });
    (shown.inner, shown.response.rect)
}

/// The way back to the screen's camera (D91): on while the view is the
/// player's own. It is named by what the screen's camera does in the phase:
/// "Follow the plane" where it follows one ([`Phase::follows_a_plane`]),
/// "Reset the view" where it stands still. Its place is as wide as the
/// wider of the two ([`tool_lines`]).
fn camera_back(ui: &mut Ui, presses: Presses, session: &Session, words: &ToolWords) -> bool {
    let label = if session.phase.follows_a_plane() { words.follow } else { words.reset_view };
    let own_view = matches!(session.look, Look::Own { .. });
    presses.tool(ui, "camera-follow", label, false, own_view)
}

/// The width of a tool button wide enough for each of `labels`: the
/// button's own width is its label's plus its padding on both sides.
fn tools_width(ui: &Ui, labels: &[&str]) -> f32 {
    let padding = 2.0 * widgets::metrics(ui).button_padding;
    let font = egui::FontId::proportional(theme::TEXT_BODY);
    let label_width =
        |label: &&str| ui.painter().layout_no_wrap((*label).to_owned(), font.clone(), theme::INK).size().x;
    labels.iter().map(label_width).fold(0.0, f32::max) + padding
}

/// The timeline of a flight (D18 "Replay", D90): the kit's time slider over
/// `shown`, the flight and the moment shown, and on it a mark for
/// everything that happened in the flight. A press on the slider at a mark
/// shows that moment. Test names: `replay-time`, `replay-time-play`, and
/// `replay-event-1`, `replay-event-2`, ... for the marks.
fn time_bar(ui: &mut Ui, rect: Rect, shown: (&Flown, f64), playing: bool) -> Option<Command> {
    let (flown, mut time) = shown;
    let duration = flown.duration();
    let did = widgets::time_slider(ui, "replay-time", rect, playing, &mut time, duration);
    // Where the middle of the slider's handle stands for a moment.
    let handle = did.slider.x_range().shrink(widgets::slider_handle_inset(ui, did.slider));
    let middle = did.slider.center().y;
    let painter = ui.painter().with_clip_rect(rect);
    for (index, event) in flown.report().events.iter().enumerate() {
        let share = if duration > 0.0 { (event.time() / duration).clamp(0.0, 1.0) } else { 0.0 };
        let x = painter.round_to_pixel_center(egui::lerp(handle, share as f32));
        let tick = (middle - EVENT_TICK.0)..=(middle - EVENT_TICK.1);
        painter.vline(x, tick.clone(), Stroke::new(theme::ICON_STROKE, theme::INK));
        let mark = Rect::from_x_y_ranges((x - 0.5)..=(x + 0.5), tick);
        registry::record_rect(ui, TestId::indexed("replay-event", index + 1), mark);
    }
    match (did.toggled, did.scrubbed) {
        (true, _) => Some(Command::TogglePlay),
        (false, true) => Some(Command::Scrub(time)),
        (false, false) => None,
    }
}

/// Where a card stands over the view: in a lower corner, out of the way of
/// the plane, or across the bottom of a view too narrow for that.
fn card_anchor(view: Rect) -> Align2 {
    if view.width() < NARROW_BELOW { Align2::CENTER_BOTTOM } else { Align2::RIGHT_BOTTOM }
}

/// Whether a card of a result over `view` is the short one, which can be
/// taken away: the view is
/// lower than [`COMPACT_BELOW`], or too narrow for a card of its full width
/// with its margins, as between the side panels of a window of 720 points.
/// There the full card's lines would wrap and the card would grow over
/// most of the hall.
fn short_card(view: Rect) -> bool {
    let full_width = theme::CARD_WIDTH + 2.0 * (theme::SPACE_4 + theme::SPACE_3);
    view.height() < COMPACT_BELOW || view.width() < full_width
}

/// A card over the view, and where it stands.
fn card<R>(ui: &mut Ui, name: &'static str, view: Rect, contents: impl FnOnce(&mut Ui) -> R) -> (R, Option<Rect>) {
    let (inner, rect) = widgets::overlay(ui, name, view, card_anchor(view), |ui| {
        let inner = contents(ui);
        let rect = ui.min_rect().expand(theme::SPACE_3);
        registry::record_rect(ui, TestId::new(name), rect);
        (inner, rect)
    });
    (inner, Some(rect))
}

/// A filled button in a row with other buttons.
fn button_in_row(ui: &mut Ui, presses: Presses, id: &'static str, label: &str) -> bool {
    let size = Vec2::new(BUTTON_IN_ROW, widgets::metrics(ui).control_height);
    ui.allocate_ui(size, |ui| presses.primary(ui, id, label, true)).inner
}

/// The sentence of the card for a flight: what happened, from the report,
/// what it hit, and where it ended if that was behind the throw line.
pub(super) fn told(flown: &Flown) -> String {
    let report = flown.report();
    match flown.ending() {
        None => text::cut_off(flown.duration()),
        Some(Ending::FoldedUp(fold)) => {
            let speed = flown.state_at(fold.time).velocity.length();
            text::folded_up(flown.ended_in_the_hand(), fold.time, speed)
        }
        Some(ending) => {
            let behind = report.numbers.distance < 0.0;
            text::what_happened(&report.class, ending.landing().map(|landing| landing.obstacle), behind)
        }
    }
}

/// The result of a flight (D18 "Landed"). Every number on it is one of the
/// flight report's, or of the stiffness check of the plane.
///
/// On a small view the card is short, so the landed plane shows above it:
/// distance and time in one line, the sentence, the tip, and one row of
/// buttons, one of which takes the card away.
///
/// A plane that folded up as it left the hand never flew: its card states
/// no distance and no time, which would read "1.0 m in 0.0 s". A card of a
/// plane that folded up says when and how fast ([`told`]), and from which
/// speed a throw can do that: `marked`, the mark "can fold up" of the
/// throw's angles and paper (D77). It cites the mark only at or below the
/// speed thrown, which it is once the scan is done: the fold of this throw
/// lowered it ([`Session::mark_of`]). The tip is [`card_tip`]'s.
///
/// A flight of bending paper that left the hand unbent says so: it swung at
/// the start as a real throw does not.
fn result_card(
    ui: &mut Ui,
    view: Rect,
    landed: &Landed,
    session: &Session,
    presses: Presses,
    marked: Option<f64>,
) -> (Option<Command>, Option<Rect>) {
    let compact = short_card(view);
    let flat_sheet = flight::is_flat_sheet(session.airframe.geometry());
    let flown = &landed.flown;
    let report = flown.report();
    let FlightReport { numbers, class, .. } = report;
    let tip = card_tip(flown.paper(), report);
    let flew = !flown.ended_in_the_hand();
    let sentence = told(flown);
    let folds = match class {
        FlightClass::FoldedUp { .. } => marked.filter(|mark| *mark <= flown.thrown.speed).map(text::can_fold_from),
        _ => None,
    };
    let unbent = (flown.paper() == Paper::Bending && flown.release_shape() == Some(ReleaseShape::Unsettled))
        .then_some(text::LEFT_UNBENT.to_owned());
    let paper = text::paper_of(flown.bend());
    let change_in = step_to_change_in(tip.as_ref(), flat_sheet);
    let tip = tip.as_ref().map(|tip| text::advice(tip, flat_sheet));
    card(ui, "throw-result", view, |ui| {
        if compact {
            if flew {
                widgets::verdict(ui, &text::result_line(numbers.distance, numbers.time_aloft), Tone::Guide);
            }
            widgets::paragraph(ui, &sentence);
            // Stiff paper is what every session starts with: the short card
            // names only the other.
            let bending = (flown.paper() == Paper::Bending).then_some(&paper);
            for line in tip.iter().chain(&folds).chain(bending).chain(&unbent) {
                widgets::note(ui, line);
            }
            let (again, replay, hide) = ui
                .horizontal_wrapped(|ui| {
                    let again = button_in_row(ui, presses, "throw-again", text::THROW_AGAIN);
                    let replay = presses.tool(ui, "replay", text::REPLAY_SHORT, false, true);
                    let hide = presses.tool(ui, "card-hide", text::HIDE_CARD, false, true);
                    (again, replay, hide)
                })
                .inner;
            return match (again, replay, hide) {
                (true, _, _) => Some(Command::ThrowAgain),
                (false, true, _) => Some(Command::Replay),
                (false, false, true) => Some(Command::HideCard),
                (false, false, false) => None,
            };
        }
        let values = [
            (text::DISTANCE, Unit::Metres.format(numbers.distance)),
            (text::TIME, Unit::Seconds.format(numbers.time_aloft)),
        ];
        let values = values.each_ref().map(|(label, value)| (*label, value.as_str()));
        widgets::result_card(ui, if flew { &values } else { &[] }, &sentence, tip.as_deref());
        if let Some(folds) = &folds {
            widgets::note(ui, folds);
        }
        widgets::note(ui, &text::thrown(&flown.thrown));
        widgets::note(ui, &paper);
        if let Some(unbent) = &unbent {
            widgets::note(ui, unbent);
        }
        if let Some(measured) = text::measured(numbers) {
            widgets::note(ui, &measured);
        }
        ui.add_space(theme::SPACE_2);
        let again = presses.primary(ui, "throw-again", text::THROW_AGAIN, true);
        // Where the card is narrower than the two buttons, they wrap to two
        // lines: the card keeps to its width.
        let (replay, change) = ui
            .horizontal_wrapped(|ui| {
                let replay = presses.tool(ui, "replay", text::REPLAY, false, true);
                (replay, presses.tool(ui, "change-plane", text::CHANGE_PLANE, false, true))
            })
            .inner;
        match (again, replay, change) {
            (true, _, _) => Some(Command::ThrowAgain),
            (false, true, _) => Some(Command::Replay),
            (false, false, true) => Some(Command::ChangePlane(change_in)),
            (false, false, false) => None,
        }
    })
}

/// The result of "Throw it 20 times": the range of the distances, what
/// most of the throws did, and the throw they all repeat.
fn series_card(
    ui: &mut Ui,
    view: Rect,
    done: &SeriesDone,
    session: &Session,
    presses: Presses,
) -> (Option<Command>, Option<Rect>) {
    let flat_sheet = flight::is_flat_sheet(session.airframe.geometry());
    let landed = |throw: &&SeriesThrow| throw.ending.is_some_and(|ending| ending.landing().is_some());
    let distances = done.throws.iter().filter(landed).map(|throw| throw.report.numbers.distance);
    let range =
        distances
            .fold(None, |range: Option<(f64, f64)>, distance| {
                Some(range.map_or((distance, distance), |(shortest, longest)| {
                    (shortest.min(distance), longest.max(distance))
                }))
            })
            .map_or_else(|| text::NONE_LANDED.to_owned(), |(shortest, longest)| text::range(shortest, longest));
    let most = most_common(&done.throws, done.paper);
    let sentence = most.as_ref().map(|(sentence, count, _)| text::most_often(*count, done.throws.len(), sentence));
    let tip = most.and_then(|(_, _, tip)| tip);
    let change_in = step_to_change_in(tip.as_ref(), flat_sheet);
    let tip = tip.map(|tip| text::advice(&tip, flat_sheet));
    let compact = short_card(view);
    card(ui, "throw-result", view, |ui| {
        widgets::result_card(
            ui,
            &[(text::RANGE, range.as_str())],
            sentence.as_deref().unwrap_or_default(),
            tip.as_deref(),
        );
        let folded = done.throws.iter().filter(|throw| matches!(throw.ending, Some(Ending::FoldedUp(_)))).count();
        widgets::note(ui, &text::paper_of_series(done.paper, folded, done.throws.len()));
        if !compact {
            widgets::note(ui, &text::series_of(&done.set.intended(session.gauge())));
        }
        ui.add_space(theme::SPACE_2);
        let again = presses.primary(ui, "throw-again", text::THROW_AGAIN, true);
        let change = presses.tool(ui, "change-plane", text::CHANGE_PLANE, false, true);
        match (again, change) {
            (true, _) => Some(Command::ThrowAgain),
            (false, true) => Some(Command::ChangePlane(change_in)),
            (false, false) => None,
        }
    })
}

/// The step "Change the plane" opens from a card with this tip: the step in
/// which the player can do what the tip says. A bend is made in the Shape
/// step. Everything else is folded, and so is a flat sheet, whose card
/// says "fold it first" in place of such a tip ([`text::advice`]).
pub(super) fn step_to_change_in(tip: Option<&Tip>, flat_sheet: bool) -> Step {
    match tip {
        Some(Tip::BendTrailingEdgeUp) if !flat_sheet => Step::Shape,
        _ => Step::Fold,
    }
}

/// What most of `throws` did, in the words of the card, how many did it,
/// and the tip of the first of them. Among equals the one that came first.
/// Two flights did the same thing if the card has the same sentence for
/// them: "Looped." and "Looped twice." are two things.
fn most_common(throws: &[SeriesThrow], paper: Paper) -> Option<(String, usize, Option<Tip>)> {
    let mut counts: Vec<(String, usize, Option<Tip>)> = Vec::new();
    for throw in throws {
        let sentence = text::sentence(&throw.report.class);
        match counts.iter_mut().find(|(counted, _, _)| *counted == sentence) {
            Some((_, count, _)) => *count += 1,
            None => counts.push((sentence, 1, card_tip(paper, &throw.report))),
        }
    }
    counts.into_iter().rev().max_by_key(|(_, count, _)| *count)
}

/// The tip of a flight report that a card shows (R13). The report works
/// its tips out from the plane's stiff handling: the speeds it glides at,
/// its balance and its turn. So a card of bending paper, whose flight they
/// may not describe, shows none. Nor does a card of a fold-up: its tip
/// "Throw it slower" names a speed of the stiff handling, and a slow toss
/// that climbs steeply folds some planes up too. That card cites the mark
/// "can fold up" instead (D77).
fn card_tip(paper: Paper, report: &FlightReport) -> Option<Tip> {
    match (paper, &report.class) {
        (Paper::Bending, _) | (Paper::Stiff, FlightClass::FoldedUp { .. }) => None,
        (Paper::Stiff, _) => report.tip,
    }
}

/// What a replay offers besides its timeline: the switch "Slow motion"
/// and "Back to the result". It stands above the timeline like the result
/// card it came from; the top of the view belongs to the hint.
fn replay_card(ui: &mut Ui, view: Rect, replay: &Replay, presses: Presses) -> (Option<Command>, Option<Rect>) {
    card(ui, "throw-replay", view, |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut slow = replay.slow;
            let toggled = presses.within(ui, |ui| {
                widgets::toggle(ui, TestId::new("replay-slow"), text::SLOW_MOTION, &mut slow).changed()
            });
            let close = presses.tool(ui, "replay-close", text::CLOSE_REPLAY, false, true);
            match (close, toggled) {
                (true, _) => Some(Command::CloseReplay),
                (false, true) => Some(Command::ToggleSlow),
                (false, false) => None,
            }
        })
        .inner
    })
}

/// The hint: what the player can do now, what the replay just showed, or
/// why a throw did not start. With the `sheet` of the narrow layout the
/// exact values are in a tab, not at the left. After a landing it asks for
/// a press on the plane only if the plane is `in_sight`.
fn hint(phase: &Phase, mode: ThrowMode, touch: bool, sheet: bool, in_sight: bool) -> (Cow<'static, str>, Tone) {
    let by_pointer = |mouse: &'static str, finger: &'static str| Cow::Borrowed(if touch { finger } else { mouse });
    let guide = match (phase, mode) {
        (Phase::Aiming(Aiming { refused: Some(error), .. }), _) => {
            return (Cow::Owned(text::cannot_start(error)), Tone::Problem);
        }
        (Phase::Aiming(Aiming { hand: Hand::Charging(_), .. }), _) => {
            by_pointer(text::HINT_CHARGING, text::HINT_CHARGING_TOUCH)
        }
        (Phase::Aiming(Aiming { hand: Hand::Waiting(_), .. }), _) => Cow::Borrowed(text::HINT_WAITING),
        (Phase::Aiming(_), ThrowMode::AimAndHold) => by_pointer(text::HINT_AIM, text::HINT_AIM_TOUCH),
        (Phase::Aiming(_), ThrowMode::Exact) => {
            by_pointer(if sheet { text::HINT_EXACT_SHEET } else { text::HINT_EXACT }, text::HINT_EXACT_TOUCH)
        }
        (Phase::Flying(flying), _) if flying.pace == Pace::Fast => Cow::Borrowed(text::HINT_SKIPPING),
        (Phase::Flying(_), _) => by_pointer(text::HINT_FLYING, text::HINT_FLYING_TOUCH),
        (Phase::Landed(_), _) if in_sight => by_pointer(text::HINT_LANDED, text::HINT_LANDED_TOUCH),
        (Phase::Landed(_), _) => by_pointer(text::HINT_LANDED_HIDDEN, text::HINT_LANDED_HIDDEN_TOUCH),
        (Phase::SeriesDone(_), _) => by_pointer(text::HINT_SERIES_DONE, text::HINT_SERIES_DONE_TOUCH),
        (Phase::Replay(replay), _) => {
            let events = &replay.landed.flown.report().events;
            match latest(events, replay.time) {
                Some(index) => Cow::Owned(text::event_at(&events[index])),
                None => by_pointer(text::HINT_REPLAY, text::HINT_REPLAY_TOUCH),
            }
        }
        (Phase::Series(_), _) => by_pointer(text::HINT_SERIES, text::HINT_SERIES_TOUCH),
    };
    (guide, Tone::Guide)
}

#[cfg(test)]
mod tests {
    use paper_flight::{FlightClass, FlightNumbers, Moment};

    use super::*;

    fn throw(class: FlightClass, tip: Option<Tip>) -> SeriesThrow {
        let moment = Moment { speed: 0.0, angle_of_attack: Angle::ZERO, climb: Angle::ZERO };
        let numbers = FlightNumbers {
            time_aloft: 1.0,
            distance: 5.0,
            beside: 0.0,
            flown: 5.0,
            greatest_height: 2.0,
            release: moment,
            end: moment,
            glide_ratio: None,
        };
        SeriesThrow {
            path: Path::default(),
            ending: None,
            report: FlightReport { class, events: Vec::new(), numbers, tip },
            thrown: paper_flight::ThrowParams::default(),
            told: super::super::ToldFlight {
                distance: 5.0,
                seconds: 1.0,
                sentence: String::new(),
                speed: 0.0,
                paper: Paper::Stiff,
                stiffness: 1.0,
                bent: None,
                release: None,
            },
        }
    }

    #[test]
    fn what_most_throws_of_a_series_did_is_named_with_its_count_and_tip() {
        let glide = || throw(FlightClass::Glide, None);
        let wall = || throw(FlightClass::HitWall, Some(Tip::ThrowFlatter));
        let most = most_common(&[glide(), wall(), wall(), glide(), wall()], Paper::Stiff).expect("five throws");
        assert_eq!(most, ("Hit the wall.".to_owned(), 3, Some(Tip::ThrowFlatter)));
        let first = most_common(&[wall(), glide()], Paper::Stiff).expect("two throws");
        assert_eq!((first.0.as_str(), first.1), ("Hit the wall.", 1), "among equals the first");
        assert_eq!(most_common(&[], Paper::Stiff), None);
        // One loop and two loops are not the same flight.
        let loops = |loops| throw(FlightClass::Loop { loops }, None);
        assert_eq!(most_common(&[loops(1), loops(2), loops(2)], Paper::Stiff).expect("three").0, "Looped twice.");
    }

    #[test]
    fn the_latest_event_is_the_last_one_that_has_happened() {
        let events = [FlightEvent::Stalled { time: 0.4 }, FlightEvent::Recovered { time: 0.9 }];
        assert_eq!(latest(&events, 0.2), None);
        assert_eq!(latest(&events, 0.4), Some(0));
        assert_eq!(latest(&events, 5.0), Some(1));
    }
}
