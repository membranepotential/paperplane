//! The panels of the throw screen (D18 "Layout"): the throw panel on the
//! left, the flight panel with the flight record on the right, the tool
//! row, the hint line, and the cards over the view. They show the stage and
//! return what the player asked for as a [`Command`]; they change nothing
//! of the stage themselves.

use std::borrow::Cow;

use egui::{Align2, Rect, Ui};
use paper_flight::AeroParams;
use paper_geom::{Angle, DVec3};

use super::camera::CameraMode;
use super::classify::FlightClass;
use super::flight::{End, Pace, Path, Reading};
use super::record::{self, Log};
use super::settings::{ThrowMode, range};
use super::{
    Aiming, Hand, Landed, Phase, Replay, SERIES_THROWS, Series, SeriesDone, Session, ThrowState, ThrowTab, text,
};
use crate::screen::{Areas, PanelAreas, ScreenFrame};
use crate::ui::registry::TestId;
use crate::ui::theme;
use crate::ui::widgets::{self, Tone, Unit};

/// What the player asked for with a control of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// Throw with the exact fields.
    Throw,
    ThrowAgain,
    Replay,
    CloseReplay,
    /// "Throw it 20 times".
    Series,
    StopSeries,
    ChangePlane,
    /// Back to the camera that follows the plane.
    Follow,
    /// Play or pause the replay.
    TogglePlay,
    /// Show this moment of the replay, in seconds since release.
    Scrub(f64),
    ToggleSlow,
    /// Skip to the end of the flight.
    Skip,
}

/// The scale of the angle of attack gauge, in degrees: twice the stall
/// angle, so the stall mark stands in the middle.
const ATTACK_SCALE: f64 = 2.0;
/// Below this height of the view, in points, the result card leaves out
/// the tip and the thrown values: a phone on its side.
const COMPACT_BELOW: f32 = 330.0;
/// Below this width of the view a card stands in the middle of it.
const NARROW_BELOW: f32 = 2.0 * theme::CARD_WIDTH;

/// Draws everything around the 3D view for one frame.
pub fn show(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, ThrowTab>,
    session: &Session,
    state: &mut ThrowState,
    touch: bool,
) -> Option<Command> {
    let from_panels = match frame.areas.panels {
        PanelAreas::Sides { left, right } => {
            let command = widgets::panel(ui, "throw-panel", left, |ui| throw_panel(ui, session, state, touch));
            widgets::panel(ui, "flight-panel", right, |ui| flight_panel(ui, session, &state.log));
            command
        }
        PanelAreas::Sheet { tab, body: Some(body) } => widgets::panel_body(ui, "throw-sheet", body, |ui| match tab {
            ThrowTab::Throw => throw_panel(ui, session, state, touch),
            ThrowTab::Flight => {
                flight_panel(ui, session, &state.log);
                None
            }
        }),
        PanelAreas::Sheet { body: None, .. } => None,
    };
    let from_tools = tool_row(ui, frame.areas.tool_row, session);
    let from_card = match &session.phase {
        Phase::Landed(landed) => result_card(ui, frame.view.rect, landed),
        Phase::SeriesDone(done) => series_card(ui, frame.view.rect, done),
        Phase::Replay(replay) => replay_card(ui, frame.view.rect, replay, session.camera),
        Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) => None,
    };
    let (hint, tone) = hint(&session.phase, state.mode, touch);
    widgets::hint_line(ui, frame.areas.hint, &hint, tone);
    from_panels.or(from_tools).or(from_card)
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
        widgets::tool_button(ui, id, text::CHANGE_PLANE, false, true).clicked().then_some(Command::ChangePlane)
    })
}

/// The throw panel: the switch between the two ways to throw, and the
/// exact fields or how to aim.
fn throw_panel(ui: &mut Ui, session: &Session, state: &mut ThrowState, touch: bool) -> Option<Command> {
    widgets::panel_title(ui, text::THROW);
    let mut exact = state.mode == ThrowMode::Exact;
    widgets::toggle(ui, TestId::new("throw-exact"), text::EXACT, &mut exact);
    state.mode = if exact { ThrowMode::Exact } else { ThrowMode::AimAndHold };
    widgets::separator(ui);

    let command = match state.mode {
        ThrowMode::AimAndHold => {
            widgets::paragraph(ui, if touch { text::AIM_HELP_TOUCH } else { text::AIM_HELP });
            widgets::live_readout(ui, text::ANGLE, &Unit::Degrees.format(state.angles.elevation.degrees()));
            widgets::live_readout(ui, text::DIRECTION, &text::direction(state.angles.heading));
            None
        }
        ThrowMode::Exact => {
            let speed = TestId::new("throw-speed");
            widgets::labelled_slider(ui, speed, text::SPEED, &mut state.speed, range::SPEED, Unit::MetresPerSecond);
            let angles = &mut state.angles;
            angle_slider(ui, "throw-angle", text::ANGLE, &mut angles.elevation, range::ELEVATION);
            angle_slider(ui, "throw-direction", text::DIRECTION, &mut angles.heading, range::HEADING);
            angle_slider(ui, "throw-tilt", text::TILT, &mut angles.tilt, range::TILT);
            angle_slider(ui, "throw-bank", text::BANK, &mut angles.bank, range::BANK);
            ui.add_space(theme::SPACE_2);
            let free = !matches!(session.phase, Phase::Series(_));
            widgets::primary_button(ui, TestId::new("throw"), text::THROW, free).clicked().then_some(Command::Throw)
        }
    };
    if let Phase::Aiming(Aiming { refused: Some(error), .. }) = &session.phase {
        ui.add_space(theme::SPACE_2);
        widgets::verdict(ui, &text::cannot_start(error), Tone::Problem);
    }
    command
}

/// A slider for an angle in degrees.
fn angle_slider(ui: &mut Ui, id: &'static str, label: &str, angle: &mut Angle, range: std::ops::RangeInclusive<f64>) {
    let mut degrees = angle.degrees();
    if widgets::labelled_slider(ui, TestId::new(id), label, &mut degrees, range, Unit::Degrees).changed() {
        *angle = Angle::from_degrees(degrees);
    }
}

/// The flight panel: the readouts of the plane the view shows, and the
/// flight record.
fn flight_panel(ui: &mut Ui, session: &Session, log: &Log) {
    widgets::panel_title(ui, text::FLIGHT);
    let reading = reading(session);
    let shown = |unit: Unit, value: fn(&Reading) -> f64| {
        reading.as_ref().map_or_else(|| text::NO_VALUE.to_owned(), |reading| unit.format(value(reading)))
    };
    widgets::live_readout(ui, text::DISTANCE, &shown(Unit::Metres, |reading| reading.distance));
    widgets::live_readout(ui, text::TIME, &shown(Unit::Seconds, |reading| reading.time));
    widgets::live_readout(ui, text::SPEED, &shown(Unit::MetresPerSecond, |reading| reading.speed));
    let stall = AeroParams::default().stall_angle.degrees();
    let attack = reading.map_or(0.0, |reading| reading.angle_of_attack.degrees());
    let scale = 0.0..=(stall * ATTACK_SCALE);
    widgets::gauge(ui, text::ANGLE_OF_ATTACK, attack, scale, Unit::Degrees, Some((stall, text::STALL)));
    if let Phase::Series(Series { done, .. }) = &session.phase {
        widgets::live_readout(ui, text::THROWS, &text::progress(done.len(), SERIES_THROWS));
    }
    widgets::separator(ui);
    widgets::panel_title(ui, text::FLIGHT_RECORD);
    let Lines { earlier, current, marker } = lines(session, log);
    record::show(ui, earlier, &current, marker);
}

/// What the flight panel reads: the plane in flight, landed or replayed, or
/// the plane in the hand as it would be released.
fn reading(session: &Session) -> Option<Reading> {
    match &session.phase {
        Phase::Flying(flying) => Some(Reading::of(&flying.flight.state(), flying.flight.time())),
        Phase::Landed(landed) => Some(landed.reading()),
        Phase::Replay(replay) => Some(Reading::of(&replay.landed.flown.state_at(replay.time), replay.time)),
        Phase::Aiming(_) => {
            let (_, release) = session.hand.as_ref()?;
            release.as_ref().map(|release| Reading::of(release, 0.0))
        }
        Phase::Series(_) | Phase::SeriesDone(_) => None,
    }
}

/// The lines of the flight record in this frame.
struct Lines<'a> {
    /// Earlier throws, in pencil.
    earlier: &'a [Path],
    /// The throw the view shows, in ink.
    current: Cow<'a, [DVec3]>,
    /// Where the plane is on that line.
    marker: Option<DVec3>,
}

fn lines<'a>(session: &'a Session, log: &'a Log) -> Lines<'a> {
    // The log gets a flight when it lands, so the newest line of the log is
    // the flight that a result or a replay shows.
    let newest_apart = |marker: DVec3| match log.throws().split_last() {
        Some((newest, earlier)) => Lines { earlier, current: Cow::Borrowed(newest.points()), marker: Some(marker) },
        None => Lines { earlier: &[], current: Cow::Borrowed(&[]), marker: None },
    };
    match &session.phase {
        Phase::Flying(flying) => {
            let kept = flying.flight.kept();
            let now = flying.flight.state().position;
            let so_far = Path::through(kept.iter().map(|state| state.position), kept.len(), record::LINE_POINTS);
            let current = so_far.points().iter().copied().chain([now]).collect();
            Lines { earlier: log.throws(), current: Cow::Owned(current), marker: Some(now) }
        }
        Phase::Landed(landed) => newest_apart(landed.flown.last().position),
        Phase::Replay(replay) => newest_apart(replay.landed.flown.state_at(replay.time).position),
        Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => {
            Lines { earlier: log.throws(), current: Cow::Borrowed(&[]), marker: None }
        }
    }
}

/// The tool row: the replay bar during a replay, otherwise the actions that
/// must be in reach with the sheet closed.
fn tool_row(ui: &mut Ui, rect: Rect, session: &Session) -> Option<Command> {
    if let Phase::Replay(replay) = &session.phase {
        let mut time = replay.time;
        let duration = replay.landed.flown.duration();
        let did = widgets::time_slider(ui, "replay-time", rect, replay.playing, &mut time, duration);
        return match (did.toggled, did.scrubbed) {
            (true, _) => Some(Command::TogglePlay),
            (false, true) => Some(Command::Scrub(time)),
            (false, false) => None,
        };
    }
    widgets::tool_row(ui, "throw-tools", rect, |ui| {
        // Each tool under its own name: the tools of two phases stand at the
        // same place, and a press on one must not end as a click on the
        // other when the phase changes under the pointer.
        let mut tool = |name: &'static str, label: &str, selected: bool| {
            ui.push_id(name, |ui| widgets::tool_button(ui, TestId::new(name), label, selected, true).clicked()).inner
        };
        let from_phase = match &session.phase {
            Phase::Flying(flying) => tool("throw-skip", text::SKIP, flying.pace == Pace::Fast).then_some(Command::Skip),
            Phase::Series(_) => tool("throw-series-stop", text::STOP_SERIES, false).then_some(Command::StopSeries),
            Phase::Aiming(_) | Phase::Landed(_) | Phase::SeriesDone(_) => {
                tool("throw-series", text::SERIES, false).then_some(Command::Series)
            }
            Phase::Replay(_) => None,
        };
        let turned = session.camera == CameraMode::Free && matches!(session.phase, Phase::Flying(_) | Phase::Landed(_));
        let follow = turned && tool("camera-follow", text::FOLLOW, false);
        if let Phase::Series(Series { done, .. }) = &session.phase {
            widgets::note(ui, &text::progress(done.len(), SERIES_THROWS));
        }
        from_phase.or(follow.then_some(Command::Follow))
    })
}

/// Where a card stands over the view: in a lower or upper corner, out of
/// the way of the plane, or across a view too narrow for that.
fn card_anchor(view: Rect, corner: Align2, middle: Align2) -> Align2 {
    if view.width() < NARROW_BELOW { middle } else { corner }
}

/// The result of a flight (D18 "Landed").
fn result_card(ui: &mut Ui, view: Rect, landed: &Landed) -> Option<Command> {
    let compact = view.height() < COMPACT_BELOW;
    let flown = &landed.flown;
    let distance = landed.reading().distance;
    let sentence = match flown.end {
        End::Touched(_) if distance < 0.0 => {
            Cow::Owned(format!("{} {}", text::sentence(landed.class), text::BEHIND_THE_LINE))
        }
        End::Touched(_) | End::FoldedUp => Cow::Borrowed(text::sentence(landed.class)),
        End::CutOff => Cow::Owned(text::cut_off(flown.duration())),
    };
    let tip = match flown.end {
        End::Touched(_) | End::FoldedUp if !compact => text::tip(landed.class),
        End::Touched(_) | End::FoldedUp | End::CutOff => None,
    };
    let anchor = card_anchor(view, Align2::RIGHT_BOTTOM, Align2::CENTER_BOTTOM);
    widgets::overlay(ui, "throw-result", view, anchor, |ui| {
        let values =
            [(text::DISTANCE, Unit::Metres.format(distance)), (text::TIME, Unit::Seconds.format(flown.duration()))];
        widgets::result_card(ui, &values.each_ref().map(|(label, value)| (*label, value.as_str())), &sentence, tip);
        if !compact {
            widgets::note(ui, &text::thrown(&flown.thrown));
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
            (false, false, true) => Some(Command::ChangePlane),
            (false, false, false) => None,
        }
    })
}

/// The result of "Throw it 20 times": the range of the distances, and what
/// most of the throws did.
fn series_card(ui: &mut Ui, view: Rect, done: &SeriesDone) -> Option<Command> {
    let distances = done.throws.iter().filter_map(|throw| match throw.end {
        End::Touched(landing) => Some(landing.distance),
        End::CutOff | End::FoldedUp => None,
    });
    let range =
        distances
            .fold(None, |range: Option<(f64, f64)>, distance| {
                Some(range.map_or((distance, distance), |(shortest, longest)| {
                    (shortest.min(distance), longest.max(distance))
                }))
            })
            .map_or_else(|| text::NONE_LANDED.to_owned(), |(shortest, longest)| text::range(shortest, longest));
    let (class, count) = most_common(done.throws.iter().map(|throw| throw.class));
    let sentence = text::most_often(count, done.throws.len(), class);
    let compact = view.height() < COMPACT_BELOW;
    let anchor = card_anchor(view, Align2::RIGHT_BOTTOM, Align2::CENTER_BOTTOM);
    widgets::overlay(ui, "throw-result", view, anchor, |ui| {
        let tip = text::tip(class).filter(|_| !compact);
        widgets::result_card(ui, &[(text::RANGE, range.as_str())], &sentence, tip);
        ui.add_space(theme::SPACE_2);
        let again = widgets::primary_button(ui, TestId::new("throw-again"), text::THROW_AGAIN, true).clicked();
        let id = TestId::new("change-plane");
        let change = widgets::tool_button(ui, id, text::CHANGE_PLANE, false, true).clicked();
        match (again, change) {
            (true, _) => Some(Command::ThrowAgain),
            (false, true) => Some(Command::ChangePlane),
            (false, false) => None,
        }
    })
}

/// The class most of `classes` have, and how many. Among equals the one
/// that came first.
fn most_common(classes: impl Iterator<Item = FlightClass>) -> (FlightClass, usize) {
    let mut counts: Vec<(FlightClass, usize)> = Vec::new();
    for class in classes {
        match counts.iter_mut().find(|(counted, _)| *counted == class) {
            Some((_, count)) => *count += 1,
            None => counts.push((class, 1)),
        }
    }
    counts.into_iter().rev().max_by_key(|(_, count)| *count).unwrap_or((FlightClass::CleanGlide, 0))
}

/// What a replay offers besides its time slider in the tool row.
fn replay_card(ui: &mut Ui, view: Rect, replay: &Replay, camera: CameraMode) -> Option<Command> {
    let anchor = card_anchor(view, Align2::RIGHT_TOP, Align2::CENTER_TOP);
    widgets::overlay(ui, "throw-replay", view, anchor, |ui| {
        let mut slow = replay.slow;
        let toggled = widgets::toggle(ui, TestId::new("replay-slow"), text::SLOW_MOTION, &mut slow).changed();
        let (close, follow) = ui
            .horizontal(|ui| {
                let id = TestId::new("replay-close");
                let close = widgets::tool_button(ui, id, text::CLOSE_REPLAY, false, true).clicked();
                let id = TestId::new("camera-follow");
                let turned = camera == CameraMode::Free;
                (close, turned && widgets::tool_button(ui, id, text::FOLLOW, false, true).clicked())
            })
            .inner;
        match (close, toggled, follow) {
            (true, _, _) => Some(Command::CloseReplay),
            (false, true, _) => Some(Command::ToggleSlow),
            (false, false, true) => Some(Command::Follow),
            (false, false, false) => None,
        }
    })
}

/// The hint line: what the player can do now, or why a throw did not start.
fn hint(phase: &Phase, mode: ThrowMode, touch: bool) -> (Cow<'static, str>, Tone) {
    let by_pointer = |mouse: &'static str, finger: &'static str| Cow::Borrowed(if touch { finger } else { mouse });
    let guide = match (phase, mode) {
        (Phase::Aiming(Aiming { refused: Some(error), .. }), _) => {
            return (Cow::Owned(text::cannot_start(error)), Tone::Problem);
        }
        (Phase::Aiming(Aiming { hand: Hand::Charging(_), .. }), _) => {
            by_pointer(text::HINT_CHARGING, text::HINT_CHARGING_TOUCH)
        }
        (Phase::Aiming(_), ThrowMode::AimAndHold) => by_pointer(text::HINT_AIM, text::HINT_AIM_TOUCH),
        (Phase::Aiming(_), ThrowMode::Exact) => by_pointer(text::HINT_EXACT, text::HINT_EXACT_TOUCH),
        (Phase::Flying(flying), _) if flying.pace == Pace::Fast => Cow::Borrowed(text::HINT_SKIPPING),
        (Phase::Flying(_), _) => by_pointer(text::HINT_FLYING, text::HINT_FLYING_TOUCH),
        (Phase::Landed(_) | Phase::SeriesDone(_), ThrowMode::AimAndHold) => Cow::Borrowed(text::HINT_LANDED_AIM),
        (Phase::Landed(_), ThrowMode::Exact) => by_pointer(text::HINT_LANDED_EXACT, text::HINT_LANDED_EXACT_TOUCH),
        (Phase::SeriesDone(_), ThrowMode::Exact) => Cow::Borrowed(text::HINT_SERIES_DONE),
        (Phase::Replay(_), _) => Cow::Borrowed(text::HINT_REPLAY),
        (Phase::Series(_), _) => Cow::Borrowed(text::HINT_SERIES),
    };
    (guide, Tone::Guide)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::throw_stage::classify::Barrier;

    #[test]
    fn the_most_common_class_of_a_series_is_named_with_its_count() {
        let glide = FlightClass::CleanGlide;
        let wall = FlightClass::Hit(Barrier::Wall);
        assert_eq!(most_common([glide, wall, wall, glide, wall].into_iter()), (wall, 3));
        assert_eq!(most_common([wall, glide].into_iter()), (wall, 1), "among equals the first");
        assert_eq!(most_common(std::iter::empty()).1, 0);
    }
}
