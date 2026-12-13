//! The events that follow from what the core shows (D63): before a frame,
//! what its input does to the controls of the frame before (a press ends
//! on "step-throw"); after it, what changed since the frame before (the
//! screen, the fold program, the throw screen's phase, the notice). The
//! screens need no journal calls for any of this, and a new way to change
//! the plane cannot forget to log it.
//!
//! What no getter of the core shows is emitted where it is known: a
//! refused fold, undo as opposed to delete, the throws of a series one by
//! one, the answer to a dialog (docs/architecture/logging.md, "Part 2").

use std::num::NonZeroUsize;

use egui::Event as EguiEvent;
use paper_fold::{FoldProgram, Shape, Step};

use super::event::{
    Event, Landing, PlaneRef, ReleaseName, Row, Screen, ShelfAction, SliderChange, ThrowHow, ThrowModeName,
    ThrowNumber, ThrowSettings,
};
use super::{Journal, Noted};
use crate::core::{Core, FrameInput};
use crate::fold_stage::{ListRow, Slider};
use crate::state::{FoldView, Stage};
use crate::throw_stage::settings::ThrowMode;
use crate::throw_stage::{Told, ToldPhase};
use crate::ui::room::TooSmall;

/// Seconds the fold program must stay unchanged, with no button, finger or
/// key down, before its state is kept: a fold made and corrected at once
/// is one kept state.
pub const REST: f64 = 0.5;

/// What the core showed after the last frame, and what the observer has
/// written down so far.
#[derive(Debug, Default)]
pub struct Observer {
    seen: Option<Seen>,
    /// The program's clock: the sum of the frames' `dt`.
    t: f64,
    /// When the program last changed.
    changed_at: f64,
    /// The program whose state was kept last.
    kept: Option<FoldProgram>,
    /// The shape last written as settled.
    settled: Option<Shape>,
    /// The window's size and pixels per point last written.
    window: Option<([u32; 2], f32)>,
    /// The throw in the air, until it lands.
    throw: Option<ThrowNumber>,
    /// The throws of the series that runs written so far.
    series_written: usize,
    /// The rows of the step list of the program seen last: the journal
    /// names fold steps by them, as the player reads them.
    rows: Vec<ListRow>,
    /// The primary button or the first finger is down on a control.
    press: Option<Press>,
}

/// A press that has not ended: the control it began on, and where.
#[derive(Debug)]
struct Press {
    control: String,
    at: egui::Pos2,
}

#[derive(Debug)]
struct Seen {
    screen: Screen,
    plane: PlaneRef,
    program: FoldProgram,
    name: String,
    notice: Option<String>,
    told: Option<Told>,
    mode: ThrowModeName,
    forces: bool,
    lightened: bool,
    too_small: Option<TooSmall>,
}

impl Seen {
    fn of(core: &Core) -> Seen {
        let app = core.app();
        let told = match app.stage() {
            Stage::Throw(stage) => stage.told(),
            _ => None,
        };
        Seen {
            screen: Screen::of(app.step()),
            plane: PlaneRef::of(app.plane.source().start, app.saved_as()),
            program: app.plane.program().clone(),
            name: app.plane_name(),
            notice: core.notice_shown().map(str::to_owned),
            told,
            mode: app.throw.mode.into(),
            forces: app.throw.forces,
            lightened: core.lightened(),
            too_small: core.too_small(),
        }
    }
}

impl Observer {
    /// The row of the step list that a line after the program's first
    /// `at_step` steps follows, as the program seen last has its rows: 0
    /// for the unfolded sheet.
    pub fn row_after(&self, at_step: usize) -> Option<usize> {
        match at_step.checked_sub(1) {
            None => Some(0),
            Some(last) => row_of(&self.rows, last).map(|row| row.number),
        }
    }

    /// Before the frame with `input` runs: the window's size, presses that
    /// end, keys and typed text. A press counts for the control it began on,
    /// as egui finds it among the controls of the frame before the press:
    /// when it ends, that frame may be gone, such as the menu that a press
    /// beside it closed.
    pub fn before(&mut self, journal: &Journal, core: &Core, input: &FrameInput) {
        if !journal.is_on() {
            return;
        }
        self.t += if input.dt.is_finite() { input.dt.max(0.0) } else { 0.0 };
        let window = (input.size, input.scale);
        if self.window != Some(window) {
            self.window = Some(window);
            journal.emit(Event::Window { size: input.size, scale: input.scale });
        }
        let events = &input.raw.events;
        // Text goes into a field only while one has the keyboard, as the
        // frame before left it. There a key that types, such as "6", is
        // the text it typed, and every other key, such as Ctrl+A or
        // Backspace, is a key; elsewhere every key is a key, Space too.
        let field = core.egui_ctx().egui_wants_keyboard_input();
        let typed: String = events
            .iter()
            .filter_map(|event| match event {
                EguiEvent::Text(text) if field => Some(text.as_str()),
                _ => None,
            })
            .collect();
        for event in events {
            match event {
                EguiEvent::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. } => {
                    if *pressed {
                        self.press = control_at(core, *pos).map(|control| Press { control, at: *pos });
                    } else if let Some(Press { control, at }) = self.press.take() {
                        journal.emit(Event::Pressed { control, at: [at.x, at.y] });
                    }
                }
                EguiEvent::Key { key, pressed: true, repeat: false, modifiers, .. }
                    if !(field && types(*key, *modifiers)) =>
                {
                    journal.emit(Event::Key { key: key_name(*key, *modifiers) });
                }
                _ => {}
            }
        }
        if !typed.is_empty() {
            journal.emit(Event::Typed { text: typed });
        }
    }

    /// After a frame, whose screens noted `noted`: what changed in what the
    /// core shows.
    pub fn after(&mut self, journal: &Journal, core: &Core, noted: &[Noted]) {
        if !journal.is_on() {
            return;
        }
        let now = Seen::of(core);
        let busy = core.egui_ctx().input(|input| input.pointer.any_down() || !input.keys_down.is_empty());
        let before = self.seen.take();
        // The rows of the step list, worked out only when the steps changed.
        let steps_changed = before.as_ref().is_none_or(|before| !same_steps(&before.program, &now.program));
        let rows_before = steps_changed.then(|| std::mem::replace(&mut self.rows, list_rows(core)));
        match &before {
            None => {
                journal.emit(Event::Opened { plane: now.plane.clone() });
                journal.emit(Event::Screen { screen: now.screen });
                journal.emit(Event::Named { name: now.name.clone() });
                if let Some(text) = &now.notice {
                    journal.emit(Event::Notice { text: text.clone() });
                }
                self.settled = Some(now.program.shape.clone());
            }
            Some(before) => {
                let saved = noted.iter().any(|noted| {
                    matches!(noted, Noted::Shelf(ShelfAction::Save { .. } | ShelfAction::SaveAsCopy { .. }))
                });
                let rows_now = std::mem::take(&mut self.rows);
                let rows = (rows_before.as_deref().unwrap_or(&rows_now), &rows_now[..]);
                self.changes(journal, core, Change { before, now: &now, busy, saved, rows });
                self.rows = rows_now;
            }
        }
        if before.as_ref().is_none_or(|before| before.program != now.program) {
            self.changed_at = self.t;
        }
        let resting = !busy && self.t - self.changed_at >= REST;
        if resting && self.kept.as_ref() != Some(&now.program) {
            journal.keep_program(&now.program);
            self.kept = Some(now.program.clone());
        }
        self.seen = Some(now);
    }

    fn changes(&mut self, journal: &Journal, core: &Core, change: Change<'_>) {
        let Change { before, now, busy, saved, rows: (rows_before, rows_now) } = change;
        match &now.plane {
            // The same program under a saved plane's id, after a save: it
            // was saved. Opening a file puts it on the shelf too, and may
            // bring the same program: that is an opening.
            PlaneRef::Saved { id } if saved && now.plane != before.plane && now.program == before.program => {
                journal.emit(Event::SavedAs { id: id.clone() });
            }
            _ if now.plane != before.plane => {
                journal.emit(Event::Opened { plane: now.plane.clone() });
                self.settled = Some(now.program.shape.clone());
            }
            _ if now.program != before.program => {
                let edits = program_edits(&before.program, &now.program);
                let edits: Vec<Event> = edits.into_iter().map(|edit| with_rows(edit, rows_before, rows_now)).collect();
                // A fold step brings its hinge into the shape: no shape of
                // the player's own.
                if edits.iter().any(|edit| matches!(edit, Event::FoldMade { .. } | Event::FoldsRemoved { .. })) {
                    self.settled = Some(now.program.shape.clone());
                }
                for event in edits {
                    journal.emit(event);
                }
            }
            _ => {}
        }
        if !busy && self.settled.as_ref() != Some(&now.program.shape) {
            let sliders = self.settled.as_ref().map(|shape| moved_sliders(core, shape)).unwrap_or_default();
            journal.emit(Event::ShapeSettled { shape: now.program.shape.clone(), sliders });
            self.settled = Some(now.program.shape.clone());
        }
        if now.screen != before.screen {
            journal.emit(Event::Screen { screen: now.screen });
        }
        if now.name != before.name {
            journal.emit(Event::Named { name: now.name.clone() });
        }
        if now.notice != before.notice
            && let Some(text) = &now.notice
        {
            journal.emit(Event::Notice { text: text.clone() });
        }
        if now.mode != before.mode {
            journal.emit(Event::ThrowMode { mode: now.mode });
        }
        if now.forces != before.forces {
            journal.emit(Event::Forces { on: now.forces });
        }
        if now.lightened && !before.lightened {
            journal.emit(Event::Lightened);
        }
        if now.too_small != before.too_small {
            journal.emit(match now.too_small {
                Some(why) => Event::TooSmall { why },
                None => Event::LargeEnough,
            });
        }
        self.throws(journal, core, before.told.as_ref(), now.told.as_ref());
    }

    /// A throw leaves the hand when the phase becomes `Flying`, and lands
    /// when it becomes `Landed`; a series starts and ends.
    fn throws(&mut self, journal: &Journal, core: &Core, before: Option<&Told>, now: Option<&Told>) {
        let phase = |told: Option<&Told>| told.map(|told| told.phase);
        let (was, is) = (phase(before), phase(now));
        let app = core.app();
        // The throws of a series one by one, as they end: each is thrown
        // and lands in the same frame of the journal.
        if let Some(now) = now {
            for (params, flight) in now.series_throws.iter().skip(self.series_written) {
                let (paper, release) = (flight.paper.into(), flight.release.map(ReleaseName::from));
                let program = app.plane.program();
                let throw = journal.thrown(ThrowHow::Series, params, paper, release, flight.stiffness, program);
                journal.landed(throw, Landing::from(flight));
            }
            self.series_written = now.series_throws.len();
        }
        if was == is {
            return;
        }
        let settings = || ThrowSettings::from(&app.throw.settings().params());
        match is {
            Some(ToldPhase::Flying) => {
                let how = match app.throw.mode {
                    ThrowMode::AimAndHold => ThrowHow::AimAndHold,
                    ThrowMode::Exact => ThrowHow::Exact,
                };
                let params = now.and_then(|told| told.thrown).unwrap_or_else(|| app.throw.settings().params());
                let paper = now.and_then(|told| told.paper).unwrap_or(app.throw.paper).into();
                let release = now.and_then(|told| told.release).map(ReleaseName::from);
                let stiffness = now.and_then(|told| told.stiffness).unwrap_or(1.0);
                let thrown = journal.thrown(how, &params, paper, release, stiffness, app.plane.program());
                self.throw = Some(thrown);
            }
            Some(ToldPhase::Landed) => {
                if let (Some(throw), Some(flight)) = (self.throw.take(), now.and_then(|told| told.flight.as_ref())) {
                    journal.landed(throw, Landing::from(flight));
                }
            }
            Some(ToldPhase::Series) => journal.emit(Event::SeriesStarted { settings: settings() }),
            Some(ToldPhase::SeriesDone) => {
                journal.emit(Event::SeriesEnded { throws: now.and_then(|told| told.series).unwrap_or(0) });
            }
            _ => {}
        }
    }
}

/// What [`Observer::changes`] compares.
struct Change<'a> {
    before: &'a Seen,
    now: &'a Seen,
    /// A button, finger or key is down.
    busy: bool,
    /// The frame's screens noted a save.
    saved: bool,
    /// The rows of the step list before the frame and after it.
    rows: (&'a [ListRow], &'a [ListRow]),
}

/// Whether two programs have the same steps, on the same paper, with the
/// same mirror line: the same rows of the step list.
fn same_steps(a: &FoldProgram, b: &FoldProgram) -> bool {
    a.paper == b.paper && a.mirror == b.mirror && a.steps == b.steps
}

/// The rows of the step list as the player reads them now: in the Fold
/// step, named from the side the paper is turned to.
/// The sliders of the Shape step that changed since the plane had the
/// shape `before`. Both shapes are read with what the Shape step knows of
/// the plane now: what it knew when `before` settled may be of another
/// plane, or of none yet.
fn moved_sliders(core: &Core, before: &Shape) -> Vec<SliderChange> {
    let app = core.app();
    let sliders = |shape: &Shape| crate::fold_stage::sliders(&app.fold, &app.plane, shape);
    slider_changes(&sliders(before), &sliders(&app.plane.program().shape))
}

/// The sliders of `now` that are new or stand elsewhere than in `before`,
/// and those of `before` that went. A slider moves by its label: when a
/// bend before it goes, the bends after it take new numbers.
fn slider_changes(before: &[Slider], now: &[Slider]) -> Vec<SliderChange> {
    // A tenth of a degree: what the slider shows.
    let same = |a: f64, b: f64| (a - b).abs() < 0.05;
    let set = now
        .iter()
        .filter(|slider| !before.iter().any(|old| old.label == slider.label && same(old.degrees, slider.degrees)));
    let set = set.map(|slider| SliderChange::Set { slider: slider.label.clone(), degrees: slider.degrees });
    let gone = before.iter().filter(|old| !now.iter().any(|slider| slider.label == old.label));
    set.chain(gone.map(|old| SliderChange::Gone { slider: old.label.clone() })).collect()
}

fn list_rows(core: &Core) -> Vec<ListRow> {
    let app = core.app();
    let flat = matches!(app.stage(), Stage::Fold(FoldView::Flat));
    app.fold.list_rows(&app.plane, flat)
}

/// The row of `rows` that holds the program's step `index`.
fn row_of(rows: &[ListRow], index: usize) -> Option<Row> {
    rows.iter().find(|row| row.steps.contains(&index)).map(Row::from)
}

/// `edit` with the rows of the step list it touched: a step made or
/// changed in the rows after the frame, steps removed in the rows before.
fn with_rows(edit: Event, before: &[ListRow], after: &[ListRow]) -> Event {
    match edit {
        Event::FoldMade { index, step, .. } => Event::FoldMade { index, step, row: row_of(after, index) },
        Event::FoldChanged { index, step, .. } => Event::FoldChanged { index, step, row: row_of(after, index) },
        Event::FoldsRemoved { from, count, .. } => {
            let removed = from..from + count.get();
            let rows = before
                .iter()
                .filter(|row| row.steps.start < removed.end && removed.start < row.steps.end)
                .map(Row::from)
                .collect();
            Event::FoldsRemoved { from, count, rows }
        }
        other => other,
    }
}

/// The edits that make `after` of `before`: steps taken away from the first
/// that differs, then steps added; one step replaced is a change. Paper and
/// mirror line each once if they changed.
pub fn program_edits(before: &FoldProgram, after: &FoldProgram) -> Vec<Event> {
    let mut events = Vec::new();
    if after.paper != before.paper {
        events.push(Event::PaperChanged { paper: after.paper });
    }
    if after.mirror != before.mirror {
        events.push(Event::MirrorChanged { mirror: after.mirror });
    }
    events.extend(step_edits(&before.steps, &after.steps));
    events
}

fn step_edits(before: &[Step], after: &[Step]) -> Vec<Event> {
    let same = before.iter().zip(after).take_while(|(a, b)| a == b).count();
    let tail_same = |len: usize| before.len() == after.len() && before[len + 1..] == after[len + 1..];
    if before.len() == after.len() && same < before.len() && tail_same(same) {
        return vec![Event::FoldChanged { index: same, step: after[same].clone(), row: None }];
    }
    let mut events = Vec::new();
    if let Some(count) = NonZeroUsize::new(before.len() - same) {
        events.push(Event::FoldsRemoved { from: same, count, rows: Vec::new() });
    }
    events.extend(after[same..].iter().enumerate().map(|(n, step)| Event::FoldMade {
        index: same + n,
        step: step.clone(),
        row: None,
    }));
    events
}

/// What a press at `at` presses among the controls of the last frame
/// ([`Registry::press_at`](crate::ui::registry::Registry::press_at)).
fn control_at(core: &Core, at: egui::Pos2) -> Option<String> {
    // The layer on top at `at` takes the press: an open dialog covers the
    // screen behind it, and a press beside it closes it (review R10, a
    // click on a card behind the panel "Session log" was logged as one on
    // the card).
    let top = core.egui_ctx().layer_id_at(at);
    core.controls().press_at(at, top).map(|id| id.as_str().to_owned())
}

/// Whether `key` with `modifiers` types a character into a field, as
/// opposed to a command such as Ctrl+A, Backspace or an arrow.
fn types(key: egui::Key, modifiers: egui::Modifiers) -> bool {
    use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Space};
    let command = modifiers.ctrl || modifiers.command || modifiers.mac_cmd || modifiers.alt;
    let character = key == Space
        || (!matches!(key, ArrowDown | ArrowLeft | ArrowRight | ArrowUp) && key.symbol_or_name().chars().count() == 1);
    !command && character
}

/// A key as a player says it: "Ctrl+S", "Shift+Tab", "Left".
fn key_name(key: egui::Key, modifiers: egui::Modifiers) -> String {
    let mut name = String::new();
    for (held, word) in
        [(modifiers.ctrl || modifiers.command, "Ctrl+"), (modifiers.alt, "Alt+"), (modifiers.shift, "Shift+")]
    {
        if held {
            name.push_str(word);
        }
    }
    name.push_str(key.name());
    name
}

#[cfg(test)]
mod tests {
    use paper_fold::Preset;

    use super::*;

    #[test]
    fn edits_of_the_steps_say_what_was_made_changed_and_removed() {
        let dart = Preset::ClassicDart.program();
        let steps = &dart.steps;
        assert!(steps.len() >= 3);
        let fewer = FoldProgram { steps: steps[..1].to_vec(), ..dart.clone() };
        let removed = program_edits(&dart, &fewer);
        assert_eq!(
            removed,
            [Event::FoldsRemoved {
                from: 1,
                count: NonZeroUsize::new(steps.len() - 1).expect("some"),
                rows: Vec::new()
            }]
        );

        let made = program_edits(&fewer, &dart);
        assert_eq!(made.len(), steps.len() - 1);
        assert!(matches!(&made[0], Event::FoldMade { index: 1, step, .. } if *step == steps[1]));

        let mut changed = dart.clone();
        changed.steps[1] = steps[2].clone();
        assert_eq!(
            program_edits(&dart, &changed),
            [Event::FoldChanged { index: 1, step: steps[2].clone(), row: None }]
        );
        assert!(program_edits(&dart, &dart).is_empty());
    }

    #[test]
    fn keys_are_named_with_their_modifiers() {
        assert_eq!(key_name(egui::Key::S, egui::Modifiers::COMMAND), "Ctrl+S");
        assert_eq!(key_name(egui::Key::ArrowLeft, egui::Modifiers::NONE), "Left");
    }
}
