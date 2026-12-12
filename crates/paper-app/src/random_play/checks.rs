//! What must hold after every frame the random player runs, and after
//! every action. Each check is a small function that reads the runner and
//! says what is wrong, in words; [`after_frame`] runs the cheap ones,
//! [`after_action`] the one that folds the plane again.

use std::sync::Arc;
use std::time::Duration;

use egui::{Pos2, Rect};

use crate::fold_stage::text as fold_text;
use crate::headless::Headless;
use crate::plane::{FlightReady, Plane, Start};
use crate::state::Stage;
use crate::throw_stage::ToldPhase;
use crate::throw_stage::text as throw_text;
use crate::ui::dump::ShownText;
use crate::ui::layout::{Layout, Panels};
use crate::ui::text;
use crate::ui::theme::Metrics;

/// The invariants of the program that the random player checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Check {
    /// The program does not panic.
    Panics,
    /// No text on screen shows "NaN", an infinity, or a negative zero.
    ShowsBadNumber,
    /// Every control has a finite, non-empty rectangle inside the window,
    /// cut only by a scrolling area.
    ControlOutOfPlace,
    /// On a touch screen every enabled control is at least 44 points in
    /// both directions.
    TooSmallForAFinger,
    /// No two enabled controls overlap unless one holds the other.
    ControlsOverlap,
    /// The scene's camera and the paper's pose are finite.
    SceneNotFinite,
    /// The plane's packets, failure and shaped plane are what its fold
    /// program gives when folded anew, and the program survives RON.
    PlaneNotItsProgram,
    /// Throw is offered only for a plane that flies, and the Throw step
    /// throws the plane in work.
    ThrowOfferedWrongly,
    /// At rest in the Fold or Shape step, a plane whose steps do not fold
    /// says so on screen.
    FailureUnsaid,
    /// Undo then redo gives the program as it was.
    UndoRedoChanges,
    /// Without input the program stops asking for frames in time.
    NeverRests,
    /// No frame takes more than a second.
    SlowFrame,
    /// The throw screen moves only along the transitions of its phases.
    ThrowPhaseJumps,
    /// The flight record keeps every throw that landed, up to its size.
    RecordLosesThrow,
    /// The result card states the distance and time the flight panel shows.
    CardDisagrees,
    /// The sentence about saving in the notice strip is plain words: no
    /// debug print, no type name, no message of the system.
    SavingNoticeRaw,
    /// On a screen too small for Paperplane the message shows alone, in
    /// its words: no control, no 3D, no other text (D111).
    MessageNotAlone,
}

/// A check that failed, and what it saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub check: Check,
    pub detail: String,
}

impl Finding {
    pub fn new(check: Check, detail: impl Into<String>) -> Finding {
        Finding { check, detail: detail.into() }
    }

    /// The finding without its numbers, so that two runs that meet the
    /// same fault at other places count as one.
    pub fn signature(&self) -> String {
        let mut signature = format!("{:?}: ", self.check);
        let mut in_number = false;
        for character in self.detail.chars() {
            let numeric = character.is_ascii_digit() || (in_number && character == '.');
            if numeric {
                if !in_number {
                    signature.push('#');
                }
            } else {
                signature.push(character);
            }
            in_number = numeric;
        }
        signature
    }
}

/// What the checks remember from one frame to the next.
#[derive(Debug, Clone, Default)]
pub struct Watch {
    /// The phase of the throw screen in the last frame, while it is open.
    pub(super) phase: Option<ToldPhase>,
    /// How many throws of the series the last frame told.
    series: usize,
    /// The plane whose throws the record holds, and how many of them
    /// landed while the player watched.
    pub(super) record: Option<(FlightReady, usize)>,
    /// The controls cut in the last frame where nothing scrolls.
    cut: Vec<String>,
    /// The pairs of controls that overlapped in the last frame.
    overlapping: Vec<(String, String)>,
    /// Whether the plane flew after the last frame.
    flew: bool,
    /// Whether a field had the keyboard after the last frame.
    typed: bool,
}

/// The frame just run, which `took` this much processor time of its
/// thread. Returns what is wrong with it.
pub fn after_frame(app: &Headless, watch: &mut Watch, took: Duration) -> Vec<Finding> {
    let mut found = Vec::new();
    if took > Duration::from_secs(1) {
        found.push(Finding::new(Check::SlowFrame, format!("a frame took {} ms of processor time", took.as_millis())));
    }
    let typing = app.core().egui_ctx().egui_wants_keyboard_input();
    found.extend(bad_numbers(app, typing || watch.typed));
    watch.typed = typing;
    if let Some(layout) = app.core().layout() {
        found.extend(controls_out_of_place(app, layout, &mut watch.cut));
        if layout.metrics.touch {
            found.extend(too_small_for_a_finger(app));
        }
    }
    found.extend(overlaps(app, &mut watch.overlapping));
    found.extend(scene_not_finite(app));
    found.extend(throw_offered_wrongly(app, watch.flew));
    watch.flew = app.core().app().plane.flight_ready().is_ok();
    found.extend(throw_watch(app, watch));
    found.extend(saving_notice_raw(app));
    found.extend(message_not_alone(app));
    found
}

/// What shows beside the message on a screen too small, if it shows.
fn message_not_alone(app: &Headless) -> Vec<Finding> {
    let Some(why) = app.core().too_small() else { return Vec::new() };
    let found = |detail: String| Finding::new(Check::MessageNotAlone, detail);
    let mut findings: Vec<Finding> =
        app.core().controls().iter().map(|(id, _)| found(format!("{id:?} shows beside the message"))).collect();
    if app.scene().is_some_and(|scene| scene.paper.is_some() || !scene.lines.is_empty()) {
        findings.push(found("the 3D shows behind the message".to_owned()));
    }
    let words: Vec<&str> = app.texts().iter().flat_map(|shown| shown.text.split_whitespace()).collect();
    if words != text::too_small(why).split_whitespace().collect::<Vec<_>>() {
        findings.push(found(format!("the message reads {words:?}")));
    }
    findings
}

/// What only a debug print or a message of the system shows.
const RAW: [&str; 7] = ["{", "}", "::", "Error", "os error", "Some(", "\n"];

/// The sentence about saving, if it shows a raw error.
fn saving_notice_raw(app: &Headless) -> Option<Finding> {
    let text = app.core().saving_notice()?;
    let raw = RAW.iter().find(|raw| text.contains(**raw))?;
    Some(Finding::new(Check::SavingNoticeRaw, format!("the notice about saving shows {raw:?}: {text}")))
}

/// The program at rest. Returns what it should say and does not.
pub fn at_rest(app: &Headless) -> Option<Finding> {
    failure_unsaid(app).map(|detail| Finding::new(Check::FailureUnsaid, detail))
}

/// A step that does not fold, in the Fold or Shape step, with no text on
/// screen that says so: "Step 3 cannot be folded. …", which the hint line
/// may cut short with an ellipsis on a small screen. The finding quotes
/// the hint line.
fn failure_unsaid(app: &Headless) -> Option<String> {
    // Behind the message of a screen too small nothing is said.
    if app.core().too_small().is_some() {
        return None;
    }
    let state = app.core().app();
    let failure = state.plane.fold_failure()?;
    if !matches!(state.stage(), Stage::Fold(_)) {
        return None;
    }
    let says = |text: &str| text.contains(fold_text::CANNOT_FOLD) || (text.starts_with("Step ") && text.ends_with('…'));
    if app.texts().iter().any(|shown| says(&shown.text)) {
        return None;
    }
    let hint_line = app.core().layout().map(|layout| layout.hint);
    let hint: Vec<&str> = app
        .texts()
        .iter()
        .filter(|shown| hint_line.is_some_and(|line| line.contains(shown.pos)))
        .map(|shown| shown.text.as_str())
        .collect();
    Some(format!("{:?} with {failure}; the hint says {hint:?}", app.step()))
}

/// The action just done. Returns what is wrong with the plane.
pub fn after_action(plane: &Plane) -> Option<Finding> {
    plane_not_its_program(plane).map(|detail| Finding::new(Check::PlaneNotItsProgram, detail))
}

/// "NaN", "inf" and "-0" in a text the player reads. A minus before a
/// number that is written as zero is a negative zero: "-0.0 m", "−0°".
///
/// A number field the player types in shows what they typed until they
/// leave it, and in the frame they leave it, so its text counts only from
/// the frame after: `typing` says whether a field had the keyboard in this
/// frame or the last. The whole field counts, also where a scrolling panel
/// hides it.
fn bad_numbers(app: &Headless, typing: bool) -> Vec<Finding> {
    let fields: Vec<Rect> = app
        .core()
        .controls()
        .iter()
        .filter(|(id, _)| typing && id.as_str().ends_with("-number"))
        .map(|(_, control)| control.whole)
        .collect();
    app.texts()
        .iter()
        .filter(|shown| !fields.iter().any(|field| field.contains(shown.pos + egui::vec2(1.0, 1.0))))
        .filter(|shown| shows_bad_number(&shown.text))
        .map(|shown| Finding::new(Check::ShowsBadNumber, format!("{:?}", shown.text)))
        .collect()
}

/// Whether `text` holds "NaN", an infinity or a negative zero. What it
/// quotes in “…” does not count: there the program repeats what the player
/// typed, such as "“inf” is no number".
pub fn shows_bad_number(text: &str) -> bool {
    let text = &unquoted(text);
    let words = text.split(|character: char| !character.is_alphanumeric());
    let named = words.clone().any(|word| matches!(word.to_lowercase().as_str(), "nan" | "inf" | "infinity"));
    named || text.contains('∞') || negative_zero(text)
}

/// `text` without the parts between “ and ”.
fn unquoted(text: &str) -> String {
    let mut quoted = false;
    text.chars()
        .filter(|character| {
            match character {
                '“' => quoted = true,
                '”' => quoted = false,
                _ => return !quoted,
            }
            false
        })
        .collect()
}

fn negative_zero(text: &str) -> bool {
    let characters: Vec<char> = text.chars().collect();
    characters.iter().enumerate().any(|(index, character)| {
        let after_word = index > 0 && characters[index - 1].is_alphanumeric();
        if !matches!(character, '-' | '−') || after_word {
            return false;
        }
        let number: String = characters[index + 1..].iter().take_while(|c| c.is_ascii_digit() || **c == '.').collect();
        number.starts_with('0') && number.chars().all(|c| c == '0' || c == '.') && !number.ends_with('.')
    })
}

/// Where controls may be cut: the areas that scroll. In the gallery, the
/// one screen without a 3D view, the whole content scrolls. A floating card
/// names the part of it that scrolls itself (`Registry::scrolls`).
fn scrolling_areas(app: &Headless, layout: &Layout) -> Vec<Rect> {
    let mut areas = vec![layout.tool_row];
    match layout.panels {
        Panels::Sides { left, right } => areas.extend([left, right]),
        Panels::Sheet(sheet) => areas.extend(sheet.body),
    }
    if !app.is_visible("view") {
        areas.push(layout.content);
    }
    areas.extend_from_slice(app.core().controls().scrolls());
    areas
}

/// A control whose rectangle is not finite, is empty, reaches out of the
/// window, or is cut where nothing scrolls in this frame and the last.
/// One frame alone is no fault: egui places a floating card with its size
/// of the frame before, so a card whose content grows reaches beyond its
/// place for one frame. `cut_before` holds the controls cut in the last
/// frame, and afterwards those of this one.
fn controls_out_of_place(app: &Headless, layout: &Layout, cut_before: &mut Vec<String>) -> Vec<Finding> {
    let finite = |rect: Rect| {
        rect.min.x.is_finite() && rect.min.y.is_finite() && rect.max.x.is_finite() && rect.max.y.is_finite()
    };
    let scrolling = scrolling_areas(app, layout);
    let mut found = Vec::new();
    let mut cut_now = Vec::new();
    for (id, control) in app.core().controls().iter() {
        let (rect, whole) = (control.rect, control.whole);
        let problem = if !finite(rect) || !finite(whole) {
            Some(format!("{id} has no finite rectangle: {whole:?}"))
        } else if !rect.is_positive() {
            Some(format!("{id} is empty: {rect:?}"))
        } else if !layout.screen.expand(0.5).contains_rect(rect) {
            Some(format!("{id} reaches out of the window: {rect:?}"))
        } else if control.pressed
            && control.is_cut()
            && !scrolling.iter().any(|area| area.expand(1.0).contains_rect(rect))
        {
            cut_now.push(id.as_str().to_owned());
            cut_before
                .contains(&id.as_str().to_owned())
                .then(|| format!("{id} is cut where nothing scrolls: {rect:?} of {whole:?}"))
        } else {
            None
        };
        found.extend(problem.map(|detail| Finding::new(Check::ControlOutOfPlace, detail)));
    }
    *cut_before = cut_now;
    found
}

/// An enabled control smaller than a finger: 44 points, the height of a
/// control in touch sizes (D18).
fn too_small_for_a_finger(app: &Headless) -> Vec<Finding> {
    let least = Metrics::new(true).control_height - 0.1;
    app.core()
        .controls()
        .iter()
        .filter(|(_, control)| control.enabled && control.pressed)
        .filter(|(_, control)| control.whole.width() < least || control.whole.height() < least)
        .map(|(id, control)| {
            let size = control.whole.size();
            Finding::new(Check::TooSmallForAFinger, format!("{id} is {:.1} by {:.1} points", size.x, size.y))
        })
        .collect()
}

/// Two enabled controls whose visible rectangles overlap by more than a
/// point each way, neither holding the other: a press there is ambiguous.
///
/// Two kinds of overlap are no fault. The 3D view (`view`) lies under
/// everything: every bar, panel and floating widget takes the pointer from
/// it (README, "What a screen may and may not do"). And where a floating
/// layer of egui (a menu, a dialog, a card) is on top, it alone gets the
/// pointer; the registry does not say which layer a control is on, so a
/// layer above the background at the middle of the overlap stands for it.
/// As for a cut control, an overlap counts only in two frames in a row:
/// egui learns where a floating layer is in the frame after it first shows.
/// `before` holds the pairs of the last frame, and afterwards those of
/// this one.
fn overlaps(app: &Headless, before: &mut Vec<(String, String)>) -> Vec<Finding> {
    let ctx = app.core().egui_ctx();
    let floats = |at: Pos2| ctx.layer_id_at(at).is_some_and(|layer| layer.order != egui::Order::Background);
    let pressed: Vec<_> = app
        .core()
        .controls()
        .iter()
        .filter(|(id, control)| control.enabled && control.pressed && id.as_str() != "view")
        .collect();
    let mut found = Vec::new();
    let mut now = Vec::new();
    for (index, (first, a)) in pressed.iter().enumerate() {
        for (second, b) in &pressed[index + 1..] {
            if first == second {
                continue;
            }
            let shared = a.rect.intersect(b.rect);
            let holds = |outer: Rect, inner: Rect| outer.expand(0.5).contains_rect(inner);
            let apart = holds(a.rect, b.rect) || holds(b.rect, a.rect) || floats(shared.center());
            if shared.width() > 1.0 && shared.height() > 1.0 && !apart {
                let pair = (first.as_str().to_owned(), second.as_str().to_owned());
                if before.contains(&pair) {
                    let detail = format!("{first} and {second} overlap: {:?} and {:?}", a.rect, b.rect);
                    found.push(Finding::new(Check::ControlsOverlap, detail));
                }
                now.push(pair);
            }
        }
    }
    *before = now;
    found
}

/// A camera or a pose of the paper that is not finite.
fn scene_not_finite(app: &Headless) -> Option<Finding> {
    let scene = app.scene()?;
    let camera = scene.camera;
    let camera_finite = camera.eye.is_finite() && camera.target.is_finite() && camera.fov_y.radians().is_finite();
    let pose_finite =
        scene.paper.as_ref().is_none_or(|paper| paper.pose.translation.is_finite() && paper.pose.rotation.is_finite());
    match (camera_finite, pose_finite) {
        (true, true) => None,
        (false, _) => Some(Finding::new(Check::SceneNotFinite, format!("the camera: {camera:?}"))),
        (true, false) => Some(Finding::new(Check::SceneNotFinite, "the pose of the paper".to_owned())),
    }
}

/// The step control offers Throw for a plane that does not fly, or the
/// Throw step shows another plane than the one in work.
///
/// The fold screen changes the plane after the top bar is drawn, so the
/// step control shows the plane as it was at the start of the frame:
/// `flew` says whether the plane flew then.
fn throw_offered_wrongly(app: &Headless, flew: bool) -> Option<Finding> {
    let state = app.core().app();
    let ready = state.plane.flight_ready();
    let offered = app.control("step-throw").is_some_and(|control| control.enabled);
    match (ready, state.stage()) {
        (Err(error), _) if offered && !flew => Some(format!("Throw is offered for a plane that does not fly: {error}")),
        (Err(error), Stage::Throw(_)) => {
            Some(format!("the Throw step is open with a plane that does not fly: {error}"))
        }
        (Ok(plane), Stage::Throw(stage)) if !same_plane(plane, stage.plane()) => {
            Some("the Throw step throws another plane than the one in work".to_owned())
        }
        _ => None,
    }
    .map(|detail| Finding::new(Check::ThrowOfferedWrongly, detail))
}

fn same_plane(a: &FlightReady, b: &FlightReady) -> bool {
    Arc::ptr_eq(a.geometry(), b.geometry()) || a == b
}

/// Whether the throw screen may go from phase `from` to phase `to` in one
/// frame, as `Session::advance` and `Session::obey` allow: a series and a
/// throw by the button may start from any phase; a landing comes only from
/// a flight or a replay; a replay only from a landing; the end of a series
/// only from the series.
pub fn may_follow(from: ToldPhase, to: ToldPhase) -> bool {
    use ToldPhase::*;
    from == to
        || match to {
            Aiming | Flying | Series => true,
            Charging => matches!(from, Aiming | Landed | SeriesDone),
            Landed => matches!(from, Flying | Replay),
            Replay => from == Landed,
            SeriesDone => from == Series,
        }
}

/// The checks of the throw screen across frames: its phases, the record,
/// the result card.
fn throw_watch(app: &Headless, watch: &mut Watch) -> Vec<Finding> {
    let Stage::Throw(stage) = app.core().app().stage() else {
        watch.phase = None;
        watch.series = 0;
        return Vec::new();
    };
    let Some(told) = stage.told() else { return Vec::new() };
    let mut found = Vec::new();
    if let Some(from) = watch.phase
        && !may_follow(from, told.phase)
    {
        found.push(Finding::new(Check::ThrowPhaseJumps, format!("{} → {}", from.name(), told.phase.name())));
    }

    // The record of this plane.
    let plane = stage.plane();
    let kept = watch.record.as_ref().is_some_and(|(of, _)| same_plane(of, plane));
    if !kept {
        watch.record = Some((plane.clone(), 0));
    }
    let landed = usize::from(watch.phase == Some(ToldPhase::Flying) && told.phase == ToldPhase::Landed);
    let series = told.series.unwrap_or(0);
    let added = series.saturating_sub(if matches!(watch.phase, Some(ToldPhase::Series | ToldPhase::SeriesDone)) {
        watch.series
    } else {
        0
    });
    if let Some((_, count)) = &mut watch.record {
        *count += landed + added;
    }
    let arrived = watch.phase != Some(told.phase) && matches!(told.phase, ToldPhase::Landed | ToldPhase::SeriesDone);
    if arrived && let Some((_, count)) = &watch.record {
        let expected = (*count).min(RECORD_SIZE);
        let held = record_length(app);
        if held < expected {
            found.push(Finding::new(
                Check::RecordLosesThrow,
                format!("the record holds {held} throws after {count} landed"),
            ));
        }
    }
    if told.phase == ToldPhase::Landed {
        found.extend(card_disagrees(app));
    }
    watch.phase = Some(told.phase);
    watch.series = series;
    found
}

/// How many throws the flight record keeps: `throw_stage::record::EARLIER_THROWS`,
/// which is private to the throw screen.
const RECORD_SIZE: usize = 32;

/// How many throws the flight record holds. The record is private to the
/// throw screen, so this counts the paths in its debug text; it runs only
/// in the frame a flight or a series ends.
fn record_length(app: &Headless) -> usize {
    let text = format!("{:?}", app.core().app().throw);
    let Some(log) = text.find("log: Log {") else { return 0 };
    let log = &text[log..];
    let end = log.find("airframes:").unwrap_or(log.len());
    let Some(throws) = log[..end].find("throws: [") else { return 0 };
    log[throws..end].matches("Path(").count()
}

/// The distance and the time on the result card against those of the
/// flight panel, where both show. The card writes a value above its label,
/// the panel beside it.
fn card_disagrees(app: &Headless) -> Vec<Finding> {
    let Some(card) = app.control("throw-result").map(|card| card.whole) else { return Vec::new() };
    let Some(layout) = app.core().layout() else { return Vec::new() };
    let panels: Vec<Rect> = match layout.panels {
        Panels::Sides { left, right } => vec![left, right],
        Panels::Sheet(sheet) => sheet.body.into_iter().collect(),
    };
    let texts = app.texts();
    let in_card = |shown: &&ShownText| card.contains(shown.pos);
    let in_panel =
        |shown: &&ShownText| !card.contains(shown.pos) && panels.iter().any(|panel| panel.contains(shown.pos));
    let mut found = Vec::new();
    for label in [throw_text::DISTANCE, throw_text::TIME] {
        let on_card = value_above(texts.iter().filter(in_card), label);
        let on_panel = value_beside(texts.iter().filter(in_panel), label);
        if let (Some(on_card), Some(on_panel)) = (on_card, on_panel)
            && on_card != on_panel
        {
            found.push(Finding::new(
                Check::CardDisagrees,
                format!("{label}: the card says {on_card:?}, the flight panel {on_panel:?}"),
            ));
        }
    }
    found
}

/// The text right above the label `label`, as a result card writes values.
fn value_above<'a>(texts: impl Iterator<Item = &'a ShownText> + Clone, label: &str) -> Option<&'a str> {
    let label = texts.clone().find(|shown| shown.text == label)?;
    texts
        .filter(|shown| shown.pos.y < label.pos.y && (shown.pos.x - label.pos.x).abs() < 2.0)
        .max_by(|a, b| a.pos.y.total_cmp(&b.pos.y))
        .map(|shown| shown.text.as_str())
}

/// The text on the row of the label `label`, right of it, as a readout
/// writes its value.
fn value_beside<'a>(texts: impl Iterator<Item = &'a ShownText> + Clone, label: &str) -> Option<&'a str> {
    let label = texts.clone().find(|shown| shown.text == label)?;
    let row = |at: Pos2| (at.y - label.pos.y).abs() < 12.0 && at.x > label.pos.x;
    texts.filter(|shown| shown.text != label.text && row(shown.pos)).map(|shown| shown.text.as_str()).next()
}

/// What is wrong with a plane as it is against the plane its program makes:
/// the program written as RON and read back, folded and shaped anew.
fn plane_not_its_program(plane: &Plane) -> Option<String> {
    let text = match ron::to_string(plane.program()) {
        Ok(text) => text,
        Err(error) => return Some(format!("the program cannot be written as RON: {error}")),
    };
    let fresh = Plane::from_file("random play".to_owned(), &text);
    if let Start::Unreadable { why, .. } = &fresh.source().start {
        return Some(format!("the program written as RON cannot be read back: {why}"));
    }
    if fresh.program() != plane.program() {
        return Some("the program read back from RON is another program".to_owned());
    }
    if fresh.fold_failure() != plane.fold_failure() || fresh.folded_steps() != plane.folded_steps() {
        return Some(format!(
            "folded anew it fails at {:?} after {} steps; the plane says {:?} after {}",
            fresh.fold_failure(),
            fresh.folded_steps(),
            plane.fold_failure(),
            plane.folded_steps()
        ));
    }
    match (fresh.flight_ready(), plane.flight_ready()) {
        (Ok(fresh), Ok(kept)) if !same_plane(fresh, kept) => Some("shaped anew it is another plane".to_owned()),
        (Ok(_), Err(error)) => Some(format!("shaped anew it flies; the plane says {error}")),
        (Err(error), Ok(_)) => Some(format!("shaped anew it does not fly ({error}); the plane says it does")),
        (Err(fresh), Err(kept)) if fresh != kept => Some(format!("shaped anew: {fresh}; the plane says {kept}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_numbers_are_nan_infinities_and_negative_zeros() {
        for bad in ["NaN m", "inf", "-0", "−0°", "-0.0 m", "a -0.00 s", "speed: inf m/s", "∞", "“x” is -0 m"] {
            assert!(shows_bad_number(bad), "{bad}");
        }
        let typed = "“inf” is no number. Type a distance such as 50 or 50,5 mm.";
        for good in ["0", "0.0 m", "-0.1 m", "−10°", "information", "-05", "1-0", "Infinite glide", "-0.", typed] {
            assert!(!shows_bad_number(good), "{good}");
        }
    }

    #[test]
    fn a_landing_comes_from_a_flight_and_a_series_ends_only_from_a_series() {
        use ToldPhase::*;
        assert!(may_follow(Flying, Landed));
        assert!(may_follow(Replay, Landed));
        assert!(!may_follow(Aiming, Landed));
        assert!(!may_follow(Flying, Replay));
        assert!(!may_follow(Landed, SeriesDone));
        assert!(may_follow(Charging, Aiming));
        assert!(!may_follow(Flying, Charging));
    }

    /// The checks of the throw screen read what they need: a throw with
    /// the exact values lands, the record holds it, and the card and the
    /// flight panel each show a distance and a time.
    #[test]
    fn the_throw_checks_see_a_landing_its_record_and_its_card() {
        use super::super::{Action, Device, Gesture, Player, Setup, Tolerate, Window, control};
        let window = Window { size: [1280.0, 800.0], scale: 1.0, touch: false };
        let dart = crate::plane::Origin::Preset(paper_fold::Preset::ClassicDart);
        let mut player = Player::new(Setup { window, plane: Some(dart) }, Tolerate::Nothing);
        for name in ["step-throw", "throw-exact", "throw"] {
            assert!(player.app.is_visible(name), "{name}");
            player.perform(&Action::Point(control(name, [0.5, 0.5]), Gesture::Click(Device::Mouse))).expect(name);
            player.perform(&Action::Wait(0.5)).expect(name);
        }
        player.perform(&Action::Rest).expect("the flight lands and the program rests");
        assert_eq!(player.watch.phase, Some(ToldPhase::Landed));
        assert_eq!(player.watch.record.as_ref().map(|(_, count)| *count), Some(1));
        assert_eq!(record_length(&player.app), 1);
        let texts = player.app.texts();
        let card = player.app.control("throw-result").expect("the card shows").whole;
        let on_card = value_above(texts.iter().filter(|shown| card.contains(shown.pos)), throw_text::DISTANCE);
        let on_panel = value_beside(texts.iter().filter(|shown| !card.contains(shown.pos)), throw_text::DISTANCE);
        assert!(on_card.is_some_and(|value| value.ends_with(" m")), "{on_card:?}");
        assert_eq!(on_card, on_panel);
    }

    /// The windows of the random player below the smallest size (D111)
    /// show the message alone, and nothing says there that a step does
    /// not fold.
    #[test]
    fn a_window_too_small_shows_the_message_alone() {
        let small: Vec<_> = super::super::actions::WINDOWS
            .into_iter()
            .filter(|window| {
                let smallest = crate::ui::room::Smallest::of(Metrics::new(window.touch));
                crate::ui::room::TooSmall::of(window.size.into(), smallest, window.touch).is_some()
            })
            .collect();
        assert!(!small.is_empty(), "the random player plays below the smallest size");
        for window in small {
            let mut plane = Plane::new(crate::plane::Origin::Preset(paper_fold::Preset::ClassicDart));
            plane.set_program(crate::plane::tests::broken_program());
            let core = crate::core::Core::new(crate::state::App::with_plane(plane));
            let mut app = Headless::with_core(core, window.size[0], window.size[1]).touch(window.touch);
            app.core_mut().record_texts();
            app.advance(1.0);
            assert!(app.core().too_small().is_some(), "{window:?}");
            assert_eq!(message_not_alone(&app), Vec::new(), "{window:?}");
            assert_eq!(at_rest(&app), None, "{window:?}");
        }
    }

    /// A plane with a step that does not fold, on a desktop and a phone:
    /// the hint line says so, and the check finds the words.
    #[test]
    fn a_step_that_does_not_fold_is_said() {
        for (width, height) in [(1280.0, 800.0), (390.0, 844.0)] {
            let mut plane = Plane::new(crate::plane::Origin::Preset(paper_fold::Preset::ClassicDart));
            plane.set_program(crate::plane::tests::broken_program());
            let core = crate::core::Core::new(crate::state::App::with_plane(plane));
            let mut app = Headless::with_core(core, width, height);
            app.advance(1.0);
            assert!(app.core().app().plane.fold_failure().is_some());
            assert_eq!(at_rest(&app), None, "{width}×{height}");
        }
    }

    #[test]
    fn a_signature_forgets_the_numbers() {
        let a = Finding::new(Check::ControlsOverlap, "a-1 and b overlap: [1.5 2.0]");
        let b = Finding::new(Check::ControlsOverlap, "a-7 and b overlap: [10.25 3.0]");
        assert_eq!(a.signature(), b.signature());
    }
}
