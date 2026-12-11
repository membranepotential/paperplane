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

use egui::{Align2, Rect, Stroke, Ui, Vec2};
use paper_flight::flex::ReleaseShape;
use paper_flight::{AeroParams, Ending, FlightClass, FlightEvent, FlightReport, SpeedRange, Tip};
use paper_geom::Angle;

use super::flight::{self, Flown, Pace, Path, Readiness, Reading};
use super::phase::{Aiming, Card, Hand, Landed, Phase, Replay, Series, SeriesDone, SeriesThrow};
use super::record::{self, Log, Record};
use super::session::{Look, Session, pending};
use super::settings::{Paper, ThrowMode, range};
use super::{SERIES_THROWS, ThrowState, ThrowTab, balance, text};
use crate::screen::{Areas, PanelAreas, ScreenFrame};
use crate::state::Step;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;
use crate::ui::widgets::{self, Names, Scale, Tone, Unit};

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
/// above the middle of the tool row to this far above it: over the rail.
const EVENT_TICK: (f32, f32) = (10.0, 3.0);

/// Draws everything around the 3D view for one frame.
pub fn show(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, ThrowTab>,
    session: &Session,
    state: &mut ThrowState,
    touch: bool,
) -> Shown {
    let (from_panels, narrow) = match frame.areas.panels {
        PanelAreas::Sides { left, right } => {
            let throw = widgets::panel(ui, "throw-panel", left, |ui| throw_panel(ui, session, state, touch, false));
            let flight = widgets::panel(ui, "flight-panel", right, |ui| flight_panel(ui, session, state, false));
            (throw.or(flight), false)
        }
        PanelAreas::Sheet { tab, body: Some(body) } => {
            let command = widgets::panel_body(ui, "throw-sheet", body, |ui| match tab {
                ThrowTab::Throw => throw_panel(ui, session, state, touch, true),
                ThrowTab::Flight => flight_panel(ui, session, state, true),
            });
            (command, true)
        }
        PanelAreas::Sheet { body: None, .. } => (None, true),
    };
    let from_tools = tool_row(ui, frame.areas.tool_row, session, state, narrow);
    let view = frame.view.rect;
    let (from_card, card) = match &session.phase {
        Phase::Landed(Landed { card: Card::Hidden, .. }) => (None, None),
        Phase::Landed(landed) => {
            let marked = session.mark_of(state, landed.origin, landed.flown.paper());
            result_card(ui, view, landed, session, marked)
        }
        Phase::SeriesDone(done) => series_card(ui, view, done, flight::is_flat_sheet(session.airframe.geometry())),
        Phase::Replay(replay) => replay_card(ui, view, replay, matches!(session.look, Look::Own { .. })),
        Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) => (None, None),
    };
    let (hint, tone) = hint(&session.phase, state.mode, touch, narrow);
    widgets::hint_line(ui, frame.areas.hint, &hint, tone);
    Shown { command: from_panels.or(from_tools).or(from_card), card }
}

/// The screen around the view for a plane that cannot fly: `sentence` says
/// why, and one button leads back to the Fold step.
pub fn grounded(ui: &mut Ui, areas: &Areas<ThrowTab>, sentence: &str) -> Option<Command> {
    let says_why = |ui: &mut Ui| {
        widgets::panel_title(ui, text::THROW);
        widgets::verdict(ui, sentence, Tone::Problem);
    };
    match areas.panels {
        PanelAreas::Sides { left, right } => {
            widgets::panel(ui, "throw-panel", left, says_why);
            widgets::panel(ui, "flight-panel", right, |ui| widgets::panel_title(ui, text::FLIGHT));
        }
        PanelAreas::Sheet { body: Some(body), .. } => widgets::panel_body(ui, "throw-sheet", body, says_why),
        PanelAreas::Sheet { body: None, .. } => {}
    }
    widgets::hint_line(ui, areas.hint, sentence, Tone::Problem);
    // In the tool row, so it is there on a phone with the sheet closed too.
    widgets::tool_row(ui, "throw-tools", areas.tool_row, |ui| {
        let id = TestId::new("change-plane");
        let change = widgets::tool_button(ui, id, text::CHANGE_PLANE, false, true).clicked();
        change.then_some(Command::ChangePlane(Step::Fold))
    })
}

/// Whether "Throw" with the exact fields can be pressed now, the same in
/// every layout. While a plane flies it can: it then skips to the end of
/// that flight, as the space key does ([`super::Session::obey`]), so no
/// flight is dropped before it lands in the record. During a series and a
/// replay it cannot: they own the tool row, and a replay owns Space.
fn can_throw(phase: &Phase) -> bool {
    match phase {
        Phase::Aiming(_) | Phase::Flying(_) | Phase::Landed(_) | Phase::SeriesDone(_) => true,
        Phase::Series(_) | Phase::Replay(_) => false,
    }
}

/// Whether "Repeat the throw" can be pressed now: once a throw was made,
/// while the plane is in the open hand or a result or a replay shows. The
/// button is there in every phase, so nothing moves when it turns on.
pub(super) fn can_repeat(phase: &Phase, throws: u64) -> bool {
    throws > 0
        && match phase {
            Phase::Aiming(Aiming { hand, .. }) => *hand == Hand::Open,
            Phase::Landed(_) | Phase::Replay(_) | Phase::SeriesDone(_) => true,
            Phase::Flying(_) | Phase::Series(_) => false,
        }
}

/// The throw panel: the switch "Paper bends" (D73), the switch between the
/// two ways to throw, how to aim or the exact fields, the speeds the plane
/// takes, and its balance.
///
/// With the exact fields, "Throw" stands above them, where it shows without
/// scrolling in every window (D18: the main action of a state is always in
/// sight). In the `narrow` layout it stands in the tool row instead, where
/// it also shows with the sheet closed, and the tab of the sheet names the
/// panel, so it has no title of its own.
///
/// The balance drawing stands after the speed and the angle and before the
/// direction, the tilt and the bank: a window 800 points high shows it
/// without scrolling, and those three are set less often.
fn throw_panel(ui: &mut Ui, session: &Session, state: &mut ThrowState, touch: bool, narrow: bool) -> Option<Command> {
    // The switch "Paper bends" takes no row of its own: under it, the speed
    // and the balance stay in sight without scrolling. It stands at the
    // right of the title, or beside "Set the throw by numbers" in the sheet of a phone,
    // which has no title and room for both.
    let mut exact = state.mode == ThrowMode::Exact;
    let mut bends = state.paper == Paper::Bending;
    let bends_switch = |ui: &mut Ui, bends: &mut bool| {
        widgets::toggle(ui, TestId::new("throw-bends"), text::PAPER_BENDS, bends).on_hover_text(text::PAPER_BENDS_NOTE);
    };
    if narrow {
        ui.horizontal_wrapped(|ui| {
            widgets::toggle(ui, TestId::new("throw-exact"), text::EXACT, &mut exact);
            ui.add_space(theme::SPACE_3);
            bends_switch(ui, &mut bends);
        });
    } else {
        ui.horizontal(|ui| {
            widgets::panel_title(ui, text::THROW);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| bends_switch(ui, &mut bends));
        });
        widgets::toggle(ui, TestId::new("throw-exact"), text::EXACT, &mut exact);
    }
    state.mode = if exact { ThrowMode::Exact } else { ThrowMode::AimAndHold };
    state.paper = if bends { Paper::Bending } else { Paper::Stiff };
    paper_note(ui, session, state.paper);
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
            widgets::live_readout(ui, text::ANGLE, &Unit::Degrees.format(state.aim.elevation.degrees()));
            widgets::live_readout(ui, text::DIRECTION, &text::direction(state.aim.heading));
            speeds_line(ui, state.paper);
            // The gauge shows the mark only while it charges.
            mark_line(ui, session, state);
            note_in_place(ui, Some(release), &releases);
            widgets::separator(ui);
            balance::show(ui, &handling.balance);
            None
        }
        ThrowMode::Exact => {
            let throw = !narrow && {
                ui.add_space(theme::SPACE_1);
                let free = can_throw(&session.phase);
                widgets::primary_button(ui, TestId::new("throw"), text::THROW, free).clicked()
            };
            widgets::separator(ui);
            let folds = session.can_fold_from(state.mark_angles(), state.paper);
            speed_slider(ui, &mut state.speed, handling.throw_speeds().as_ref(), folds);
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
fn speed_slider(ui: &mut Ui, speed: &mut f64, speeds: Option<&SpeedRange>, folds: Option<f64>) {
    let loops = speeds.map(|speeds| (speeds.loops_above, text::LOOPS));
    let marks: Vec<(f64, &str)> = loops
        .into_iter()
        .chain(folds.map(|at| (at, text::MAY_FOLD)))
        .filter(|(at, _)| range::SPEED.contains(at))
        .collect();
    // The row of names is there before the first mark: a mark found while
    // the player types a speed moves nothing (D80).
    let band = speeds.map(|speeds| speeds.slowest..=speeds.fastest);
    let scale = Scale { band, marks: &marks, names: Names::OneRowKept };
    let id = TestId::new("throw-speed");
    widgets::number_slider(ui, id, text::SPEED, speed, range::SPEED, Unit::MetresPerSecond, &scale);
}

/// A slider and a number field for an angle in degrees.
fn angle_slider(ui: &mut Ui, id: &'static str, label: &str, angle: &mut Angle, range: std::ops::RangeInclusive<f64>) {
    let mut degrees = angle.degrees();
    let id = TestId::new(id);
    if widgets::number_slider(ui, id, label, &mut degrees, range, Unit::Degrees, &Scale::default()).changed() {
        *angle = Angle::from_degrees(degrees);
    }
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
    // How far bending paper has bent so far, for the plane the view shows.
    // The row is there whenever the paper of that plane bends, also before
    // it has bent, so that the events under it stay where they are (D92).
    let (bends, bent) = match &session.phase {
        Phase::Flying(flying) => (flying.flight.paper() == Paper::Bending, flying.flight.most_bent()),
        Phase::Landed(_) | Phase::Replay(_) => shown_flight(&session.phase)
            .map_or((false, None), |(flown, time)| (flown.paper() == Paper::Bending, flown.bent_until(time))),
        Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => (false, None),
    };
    if bends {
        let value = bent.map_or_else(|| text::NO_VALUE.to_owned(), |bent| Unit::Degrees.format(bent.degrees()));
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

/// The tool row (D90): the actions that must be in reach with the sheet
/// closed, at the left, and in the wide layout the timeline of the flight
/// at the right ([`row_parts`]). On a phone the row has no room for both:
/// the replay has the whole row for its timeline, as before.
///
/// Every tool stands at the same place in every phase (D92): "Throw" on a
/// phone, then one place for "Throw it 20 times", "Skip to the end" and
/// "Stop", as wide as the widest of them, then "Repeat the throw", then the
/// tools that come and go, last.
fn tool_row(ui: &mut Ui, rect: Rect, session: &Session, state: &ThrowState, narrow: bool) -> Option<Command> {
    let (tools, timeline) = row_parts(rect, narrow);
    let phase = &session.phase;
    if let (Phase::Replay(replay), None) = (phase, timeline) {
        return time_bar(ui, rect, (&replay.landed.flown, replay.time), replay.playing);
    }
    let words = if narrow { text::TOOLS_SHORT } else { text::TOOLS };
    let from_tools = widgets::tool_row(ui, "throw-tools", tools, |ui| {
        let throw = narrow && state.mode == ThrowMode::Exact && {
            // As narrow as its word: the row of a phone needs the room.
            let size = Vec2::new(tools_width(ui, &[text::THROW]), widgets::metrics(ui).control_height);
            let enabled = can_throw(phase);
            let throw = |ui: &mut Ui| widgets::primary_button(ui, TestId::new("throw"), text::THROW, enabled);
            ui.allocate_ui(size, throw).inner.clicked()
        };
        // Each tool under its own name: the tools of two phases stand at the
        // same place, and a press on one must not end as a click on the
        // other when the phase changes under the pointer.
        let first = tools_width(ui, &[words.series, words.skip, words.stop_series]);
        let size = Vec2::new(first, widgets::metrics(ui).control_height);
        let from_phase = ui
            .allocate_ui(size, |ui| {
                ui.set_min_size(size);
                let tool = |ui: &mut Ui, name: &'static str, label: &str, selected: bool| {
                    ui.push_id(name, |ui| widgets::tool_button(ui, TestId::new(name), label, selected, true))
                        .inner
                        .clicked()
                };
                match phase {
                    Phase::Flying(flying) => {
                        tool(ui, "throw-skip", words.skip, flying.pace == Pace::Fast).then_some(Command::Skip)
                    }
                    Phase::Series(_) => {
                        tool(ui, "throw-series-stop", words.stop_series, false).then_some(Command::StopSeries)
                    }
                    Phase::Aiming(_) | Phase::Landed(_) | Phase::Replay(_) | Phase::SeriesDone(_) => {
                        tool(ui, "throw-series", words.series, false).then_some(Command::Series)
                    }
                }
            })
            .inner;
        let repeats = can_repeat(phase, state.throws);
        let repeat = widgets::tool_button(ui, TestId::new("throw-repeat"), words.repeat, false, repeats).clicked();
        let mut tool = |name: &'static str, label: &str| {
            ui.push_id(name, |ui| widgets::tool_button(ui, TestId::new(name), label, false, true)).inner.clicked()
        };
        let card_hidden = matches!(phase, Phase::Landed(Landed { card: Card::Hidden, .. }));
        let show_card = card_hidden && tool("card-show", words.show_card);
        let own_view = matches!(session.look, Look::Own { .. });
        let follows = matches!(phase, Phase::Flying(_) | Phase::Landed(_));
        let back = own_view && tool("camera-follow", if follows { words.follow } else { words.reset_view });
        if let Phase::Series(Series { done, .. }) = phase {
            widgets::note(ui, &text::progress(done.len(), SERIES_THROWS));
        }
        throw
            .then_some(Command::Throw)
            .or(from_phase)
            .or(repeat.then_some(Command::Repeat))
            .or(show_card.then_some(Command::ShowCard))
            .or(back.then_some(Command::Follow))
    });
    // The timeline's half of the row stays free without a finished flight:
    // nothing else stands there, so nothing moves when it comes.
    let from_timeline = timeline.and_then(|rect| match phase {
        Phase::Landed(landed) => time_bar(ui, rect, (&landed.flown, landed.flown.duration()), false),
        Phase::Replay(replay) => time_bar(ui, rect, (&replay.landed.flown, replay.time), replay.playing),
        Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
    });
    from_tools.or(from_timeline)
}

/// The tools' part of the tool row and, in the wide layout, the timeline's:
/// the right half of the row, so that it stands at the same place whatever
/// the phase.
pub(super) fn row_parts(row: Rect, narrow: bool) -> (Rect, Option<Rect>) {
    if narrow {
        return (row, None);
    }
    let middle = row.center().x;
    (row.with_max_x(middle - theme::SPACE_4), Some(row.with_min_x(middle)))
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
fn button_in_row(ui: &mut Ui, id: &'static str, label: &str) -> bool {
    let size = Vec2::new(BUTTON_IN_ROW, widgets::metrics(ui).control_height);
    ui.allocate_ui(size, |ui| widgets::primary_button(ui, TestId::new(id), label, true).clicked()).inner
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
    marked: Option<f64>,
) -> (Option<Command>, Option<Rect>) {
    let compact = view.height() < COMPACT_BELOW;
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
    let paper = text::paper_of(flown.most_bent());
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
                .horizontal(|ui| {
                    let again = button_in_row(ui, "throw-again", text::THROW_AGAIN);
                    let replay =
                        widgets::tool_button(ui, TestId::new("replay"), text::REPLAY_SHORT, false, true).clicked();
                    let hide = widgets::tool_button(ui, TestId::new("card-hide"), text::HIDE_CARD, false, true);
                    (again, replay, hide.clicked())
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
        let again = widgets::primary_button(ui, TestId::new("throw-again"), text::THROW_AGAIN, true).clicked();
        let (replay, change) = ui
            .horizontal(|ui| {
                let replay = widgets::tool_button(ui, TestId::new("replay"), text::REPLAY, false, true).clicked();
                let id = TestId::new("change-plane");
                (replay, widgets::tool_button(ui, id, text::CHANGE_PLANE, false, true).clicked())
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
fn series_card(ui: &mut Ui, view: Rect, done: &SeriesDone, flat_sheet: bool) -> (Option<Command>, Option<Rect>) {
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
    let compact = view.height() < COMPACT_BELOW;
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
            widgets::note(ui, &text::series_of(&done.base));
        }
        ui.add_space(theme::SPACE_2);
        let again = widgets::primary_button(ui, TestId::new("throw-again"), text::THROW_AGAIN, true).clicked();
        let id = TestId::new("change-plane");
        let change = widgets::tool_button(ui, id, text::CHANGE_PLANE, false, true).clicked();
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

/// What a replay offers besides its time slider in the tool row. It stands
/// at the bottom of the view like the result card it came from; the top of
/// the view belongs to the shell's notices.
fn replay_card(ui: &mut Ui, view: Rect, replay: &Replay, own_view: bool) -> (Option<Command>, Option<Rect>) {
    card(ui, "throw-replay", view, |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut slow = replay.slow;
            let toggled = widgets::toggle(ui, TestId::new("replay-slow"), text::SLOW_MOTION, &mut slow).changed();
            let id = TestId::new("replay-close");
            let close = widgets::tool_button(ui, id, text::CLOSE_REPLAY, false, true).clicked();
            let id = TestId::new("camera-follow");
            let follow = own_view && widgets::tool_button(ui, id, text::TOOLS.follow, false, true).clicked();
            match (close, toggled, follow) {
                (true, _, _) => Some(Command::CloseReplay),
                (false, true, _) => Some(Command::ToggleSlow),
                (false, false, true) => Some(Command::Follow),
                (false, false, false) => None,
            }
        })
        .inner
    })
}

/// The hint line: what the player can do now, what the replay just showed,
/// or why a throw did not start. With the `sheet` of the narrow layout the
/// exact values are in a tab, not at the left.
fn hint(phase: &Phase, mode: ThrowMode, touch: bool, sheet: bool) -> (Cow<'static, str>, Tone) {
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
        (Phase::Landed(_), _) => by_pointer(text::HINT_LANDED, text::HINT_LANDED_TOUCH),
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
