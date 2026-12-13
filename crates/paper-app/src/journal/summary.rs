//! A session as a short text for a reader (D65): who ran what, then a
//! timeline with the time of day on the player's clock, how it ended, and
//! the totals. Fold steps carry the numbers and names of the step list's
//! rows and throws their numbers, so "the third throw", "the second row"
//! or "about 14:30" is found at once. Presses, keys and the kept states
//! stay in the event log; `jq` finds them there.
//!
//! A file the browser downloaded after a reload holds the events of each
//! page load, each from its own `session` event: the summary tells them
//! apart, and says that only the last one has its input record and kept
//! planes.

use std::fmt::Write;

use super::event::{
    About, ArrowPart, Entry, Event, Landing, Level, PaperName, PlaneRef, ReleaseName, ShelfAction, SliderChange,
};
use super::read::page_loads;
use crate::fold_stage::move_name;

/// Slow frames less than this many seconds apart make one line.
const SLOW_BURST_GAP: f64 = 5.0;

/// The summary of the session whose event log is `entries`.
pub fn summary(entries: &[Entry]) -> String {
    let loads = page_loads(entries);
    let mut text = String::new();
    for (number, load) in loads.iter().enumerate() {
        if loads.len() > 1 {
            let _ = writeln!(text, "Page load {} of {}.", number + 1, loads.len());
            if number + 1 < loads.len() {
                text.push_str(
                    "(Its input record and kept planes are not in the file: only the last page load's are.)\n",
                );
            }
        }
        let last = number + 1 == loads.len();
        part(&mut text, load, last);
        if !last {
            text.push('\n');
        }
    }
    text
}

/// The summary of one page load: from its `session` event on, or from the
/// first event the file still holds.
fn part(text: &mut String, entries: &[Entry], last: bool) {
    match entries.first().map(Entry::event) {
        Some(Event::Session(about)) => {
            let _ = writeln!(text, "{}", heading(about));
        }
        _ => text.push_str("The start of this session is not in the file: its first lines were dropped.\n"),
    }
    text.push_str("\nTimeline: time of day, seconds since the start, frame.\n");
    let mut timeline = Timeline::default();
    for entry in entries {
        timeline.add(entry);
    }
    let format = entries.iter().find_map(|entry| match entry.event() {
        Event::Session(about) => Some(about.format),
        _ => None,
    });
    for line in &timeline.lines {
        let _ = writeln!(text, "{}  {:>8.1} s  #{:<6}  {}", line.clock, line.t, line.frame, line.text);
    }
    text.push('\n');
    text.push_str(&end(entries, last, format));
    text.push('\n');
    text.push_str(&timeline.totals.line());
    text.push('\n');
}

/// The first line of a page load: who ran what.
fn heading(about: &About) -> String {
    let commit = about.commit.as_deref().map(|commit| format!(" (commit {commit})")).unwrap_or_default();
    format!(
        "Session of {}: Paperplane {}{commit} on {}, journal {}, format {}.",
        about.started,
        about.version,
        about.platform,
        about.mode.name(),
        about.format
    )
}

/// How the page load of `entries`, in `format`, ended. `last`: no page load
/// follows in the file.
fn end(entries: &[Entry], last: bool, format: Option<u32>) -> String {
    let ended = entries.iter().rev().find(|entry| matches!(entry.event(), Event::Ended));
    let panicked = entries.iter().rev().find(|entry| matches!(entry.event(), Event::Panic { .. }));
    match (ended, panicked, entries.last()) {
        (Some(entry), _, _) => {
            format!("End: the program closed in order at {}, frame {}.", entry.clock(), entry.frame())
        }
        (None, Some(entry), _) => {
            format!("End: the program panicked at {}, frame {} (see PANIC above).", entry.clock(), entry.frame())
        }
        (None, None, Some(entry)) if format == Some(1) => format!(
            "End: not known. Format 1 never wrote an `ended` line; the log stops at {}, frame {}.",
            entry.clock(),
            entry.frame()
        ),
        (None, None, Some(entry)) if last => format!(
            "End: none recorded. The log stops at {}, frame {}: the program was killed or crashed there, or it still runs.",
            entry.clock(),
            entry.frame()
        ),
        (None, None, Some(entry)) => format!(
            "End: none recorded. The log stops at {}, frame {}, before the next page load: the page was reloaded or crashed.",
            entry.clock(),
            entry.frame()
        ),
        (None, None, None) => "End: the log holds no event.".to_owned(),
    }
}

/// A line of the timeline.
#[derive(Debug)]
struct Line {
    clock: String,
    t: f64,
    frame: u64,
    text: String,
}

impl Line {
    fn at(entry: &Entry, text: String) -> Line {
        Line { clock: entry.clock().to_owned(), t: entry.t(), frame: entry.frame(), text }
    }
}

/// Slow frames that came close together: one line of the timeline, at the
/// first of them, also when other lines come between them.
#[derive(Debug)]
struct SlowBurst {
    /// Its line in [`Timeline::lines`].
    line: usize,
    count: usize,
    longest: f64,
    first_t: f64,
    last_t: f64,
}

impl SlowBurst {
    fn text(&self) -> String {
        match self.count {
            1 => format!("slow frame: {:.0} ms", self.longest),
            n => format!("{n} slow frames in {:.1} s, the longest {:.0} ms", self.last_t - self.first_t, self.longest),
        }
    }
}

/// The lines of a timeline, as the events come.
#[derive(Debug, Default)]
struct Timeline {
    lines: Vec<Line>,
    totals: Totals,
    slow: Option<SlowBurst>,
    /// The row and frame of the last line about a made or changed row: a
    /// fold and its mirror image are two steps of one row, and one line.
    row_line: Option<(RowEdit, usize, u64)>,
    /// A plane was opened: the first `opened` is the plane the program
    /// starts with, also when it starts in the gallery.
    opened: bool,
    /// The name of the plane last saved, for the `saved_as` that follows.
    saving: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowEdit {
    Made,
    Changed,
}

impl Timeline {
    fn add(&mut self, entry: &Entry) {
        let event = entry.event();
        self.totals.count(event);
        if let Event::SlowFrame { cost_ms } = event {
            self.slow_frame(entry, *cost_ms);
            return;
        }
        let row_edit = match event {
            Event::FoldMade { row: Some(row), .. } => Some((RowEdit::Made, row.number)),
            Event::FoldChanged { row: Some(row), .. } => Some((RowEdit::Changed, row.number)),
            _ => None,
        };
        if let Some((edit, row)) = row_edit {
            let key = (edit, row, entry.frame());
            if self.row_line == Some(key) {
                return;
            }
            self.row_line = Some(key);
            self.totals.row(edit);
        }
        let text = match event {
            Event::Opened { plane } if !self.opened => Some(format!("started with {}", plane_words(plane))),
            Event::SavedAs { id } => Some(match self.saving.take() {
                Some(name) => format!("saved as {name:?} ({id})"),
                None => format!("saved as {id}"),
            }),
            event => describe(event),
        };
        match event {
            Event::Opened { .. } => self.opened = true,
            Event::Shelf { action: ShelfAction::Save { plane_name } | ShelfAction::SaveAsCopy { plane_name } } => {
                self.saving = plane_name.clone()
            }
            _ => {}
        }
        if let Some(text) = text {
            self.lines.push(Line::at(entry, text));
        }
    }

    fn slow_frame(&mut self, entry: &Entry, cost_ms: f64) {
        let burst = match &mut self.slow {
            Some(burst) if entry.t() - burst.last_t <= SLOW_BURST_GAP => {
                burst.count += 1;
                burst.longest = burst.longest.max(cost_ms);
                burst.last_t = entry.t();
                burst
            }
            slow => {
                self.lines.push(Line::at(entry, String::new()));
                let line = self.lines.len() - 1;
                slow.insert(SlowBurst { line, count: 1, longest: cost_ms, first_t: entry.t(), last_t: entry.t() })
            }
        };
        self.lines[burst.line].text = burst.text();
    }
}

#[derive(Debug, Default)]
struct Totals {
    made: usize,
    changed: usize,
    removed: usize,
    refused: usize,
    throws: usize,
    landed: usize,
    notices: usize,
    gpu: usize,
    panics: usize,
    problems: usize,
    slow: usize,
    slowest: f64,
}

impl Totals {
    /// A row made or changed: counted once for its steps.
    fn row(&mut self, edit: RowEdit) {
        match edit {
            RowEdit::Made => self.made += 1,
            RowEdit::Changed => self.changed += 1,
        }
    }

    fn count(&mut self, event: &Event) {
        match event {
            // Format 1 has no rows: each step counts.
            Event::FoldMade { row: None, .. } => self.made += 1,
            Event::FoldChanged { row: None, .. } => self.changed += 1,
            Event::FoldsRemoved { count, rows, .. } => {
                self.removed += if rows.is_empty() { count.get() } else { rows.len() }
            }
            Event::FoldRefused { .. } => self.refused += 1,
            Event::Thrown { .. } => self.throws += 1,
            Event::Landed { .. } => self.landed += 1,
            Event::Notice { .. } => self.notices += 1,
            Event::Gpu { .. } => self.gpu += 1,
            Event::Panic { .. } => self.panics += 1,
            Event::Log { level: Level::Error | Level::Warn, .. }
            | Event::StoreFailed { .. }
            | Event::Trouble { .. } => {
                self.problems += 1;
            }
            Event::SlowFrame { cost_ms } => {
                self.slow += 1;
                self.slowest = self.slowest.max(*cost_ms);
            }
            _ => {}
        }
    }

    fn line(&self) -> String {
        format!(
            "Totals: {} made, {} changed, {} removed, {} refused; {}, {} landed; {}; {}; {}; {}; {} (longest {:.0} ms).",
            counted(self.made, "fold"),
            self.changed,
            self.removed,
            counted(self.refused, "line"),
            counted(self.throws, "throw"),
            self.landed,
            counted(self.notices, "notice"),
            counted(self.gpu, "GPU event"),
            counted(self.panics, "panic"),
            counted(self.problems, "warning or error"),
            counted(self.slow, "slow frame"),
            self.slowest
        )
    }
}

/// "1 fold", "2 folds", "0 warnings or errors".
fn counted(count: usize, thing: &str) -> String {
    match (count, thing.split_once(" or ")) {
        (1, _) => format!("1 {thing}"),
        (_, Some((one, other))) => format!("{count} {one}s or {other}s"),
        _ => format!("{count} {thing}s"),
    }
}

/// The kind of a fold step, as the program file names it: "Fold", "Crease".
/// For format 1, which has no rows of the step list.
fn step_kind(step: &paper_fold::Step) -> String {
    match serde_json::to_value(step) {
        Ok(serde_json::Value::Object(map)) => map.keys().next().cloned().unwrap_or_default(),
        Ok(serde_json::Value::String(name)) => name,
        _ => String::new(),
    }
}

/// Where a line lies, as the step list says it: after a row, or on the
/// unfolded sheet; format 1 by the steps of the program.
fn line_place(at_step: usize, after_row: Option<usize>) -> String {
    match after_row {
        Some(0) => "line on the unfolded sheet".to_owned(),
        Some(row) => format!("line after row {row}"),
        None => format!("line after step {at_step}"),
    }
}

/// The timeline's line of `event`, or `None` for what stays in the log only.
fn describe(event: &Event) -> Option<String> {
    Some(match event {
        Event::Session(_) | Event::Pressed { .. } | Event::Key { .. } | Event::ProgramKept { .. } => return None,
        Event::Log { level: Level::Info | Level::Debug | Level::Trace, .. } => return None,
        Event::Graphics { api, adapter, software } => {
            let software = if *software { ", drawing on the processor" } else { "" };
            format!("graphics: {api:?} on {adapter}{software}")
        }
        Event::Window { size, scale } => {
            format!("window: {} by {} pixels at {scale} pixels per point", size[0], size[1])
        }
        Event::Opened { plane } => format!("opened {}", plane_words(plane)),
        Event::SavedAs { id } => format!("saved as {id}"),
        Event::Screen { screen } => format!("screen: {screen:?}"),
        Event::Typed { text } => format!("typed {text:?}"),
        Event::FoldMade { row: Some(row), .. } => format!("row {} made: {}", row.number, row.name),
        Event::FoldMade { index, step, row: None } => format!("fold step {} made: {}", index + 1, step_kind(step)),
        Event::FoldChanged { row: Some(row), .. } => format!("row {} changed: {}", row.number, row.name),
        Event::FoldChanged { index, step, row: None } => {
            format!("fold step {} changed: {}", index + 1, step_kind(step))
        }
        Event::FoldsRemoved { rows, .. } if !rows.is_empty() => match &rows[..] {
            [row] => format!("row {} removed: {}", row.number, row.name),
            [first, .., last] => format!("rows {} to {} removed", first.number, last.number),
            [] => unreachable!("not empty"),
        },
        Event::FoldsRemoved { from, count, .. } => match count.get() {
            1 => format!("fold step {} removed", from + 1),
            n => format!("fold steps {} to {} removed", from + 1, from + n),
        },
        Event::FoldUndone => "undo".to_owned(),
        Event::FoldRedone => "redo".to_owned(),
        // A crease, or a line whose steps need no move: no list to choose
        // from.
        Event::LineOffered { at_step, after_row, moves, steps } if moves.is_empty() => {
            let kinds: Vec<String> = steps.iter().map(step_kind).collect();
            format!("{}: {}, no move to choose", line_place(*at_step, *after_row), kinds.join(" and "))
        }
        Event::LineOffered { at_step, after_row, moves, .. } => {
            let moves: Vec<String> = moves
                .iter()
                .map(|answer| match &answer.grey {
                    None => move_name(answer.how).to_owned(),
                    Some(why) => format!("{} grey ({why})", move_name(answer.how)),
                })
                .collect();
            format!("{}: {}", line_place(*at_step, *after_row), moves.join(", "))
        }
        Event::MoveChosen { how } => format!("move chosen: {}", move_name(*how)),
        Event::FoldRefused { at_step, after_row, reason, file, .. } => {
            let file = file.as_ref().map(|file| format!("; {file}")).unwrap_or_default();
            format!("{} refused: {reason:?}{file}", line_place(*at_step, *after_row))
        }
        Event::ShapeRefused { control, reason } => format!("shape refused at the {control}: {reason:?}"),
        Event::PaperChanged { paper } => format!("paper changed: {paper:?}"),
        Event::MirrorChanged { .. } => "mirror line changed".to_owned(),
        Event::ShapeSettled { sliders, .. } if sliders.is_empty() => "shape set".to_owned(),
        Event::ShapeSettled { sliders, .. } => {
            let sliders: Vec<String> = sliders
                .iter()
                .map(|change| match change {
                    SliderChange::Set { slider, degrees } => format!("{slider} {degrees:.1}°"),
                    SliderChange::Gone { slider } => format!("{slider} gone"),
                })
                .collect();
            format!("shape set: {}", sliders.join(", "))
        }
        Event::Thrown { throw, how, settings, paper, release, stiffness, file } => format!(
            "throw {}: {:.2} m/s, {:.1}° up, {:.1}° across, nose {:.1}°, bank {:.1}° ({how:?}, {paper:?} paper{}){}; {file}",
            throw.get(),
            settings.speed,
            settings.elevation,
            settings.heading,
            settings.pitch,
            settings.bank,
            stiffness.map(|times| format!(", {times}× copy paper")).unwrap_or_default(),
            unbent(*paper, *release)
        ),
        Event::Landed { throw, landing } => format!(
            "throw {} ended: {:.2} m in {:.2} s{}; {:?}",
            throw.get(),
            landing.distance,
            landing.seconds,
            bent_words(landing),
            landing.sentence
        ),
        Event::SeriesStarted { settings } => format!("series of throws at {:.2} m/s", settings.speed),
        Event::SeriesEnded { throws } => format!("series ended after {throws} throws"),
        Event::ThrowMode { mode } => format!("way of throwing: {mode:?}"),
        Event::Forces { on } => format!("force arrows {}", if *on { "on" } else { "off" }),
        Event::ArrowSet { part, speed, elevation, heading } => {
            let part = match part {
                ArrowPart::Head => "head",
                ArrowPart::Shaft => "shaft",
            };
            format!("throw arrow set by its {part}: {speed:.1} m/s, {elevation:.0}° up, {heading:.0}° across")
        }
        Event::Named { name } => format!("plane named {name:?}"),
        Event::Shelf { action } => shelf_words(action),
        Event::Answered { dialog, answer } => format!("answered {dialog}: {answer:?}"),
        Event::Notice { text } => format!("notice: {text:?}"),
        Event::Gpu { fault } => format!("GPU: {fault:?}"),
        Event::Lightened => "pictures lightened for a GPU short of memory".to_owned(),
        Event::TooSmall { why } => format!("screen too small ({why:?}): the message shows"),
        Event::LargeEnough => "screen large enough again".to_owned(),
        Event::StoreFailed { error } => format!("store failed: {error:?}"),
        Event::SlowFrame { cost_ms } => format!("slow frame: {cost_ms:.0} ms"),
        Event::Panic { message, place } => format!("PANIC at {}: {message}", place.as_deref().unwrap_or("?")),
        Event::Log { level, target, message } => format!("{level:?} from {target}: {message}"),
        Event::Trouble { what } => format!("SESSION LOG INCOMPLETE from here: {what}"),
        Event::Ended => "the program closed".to_owned(),
    })
}

/// What the result card adds for bending paper that left the hand unbent
/// (D61), in its words; nothing otherwise. Stiff paper flies unbent anyway.
fn unbent(paper: PaperName, release: Option<ReleaseName>) -> String {
    match (paper, release) {
        (PaperName::Bending, Some(ReleaseName::Unsettled)) => format!("; {}", crate::throw_stage::text::LEFT_UNBENT),
        (PaperName::Bending | PaperName::Stiff, _) => String::new(),
    }
}

fn plane_words(plane: &PlaneRef) -> String {
    match plane {
        PlaneRef::Gallery { id } => format!("the gallery's {id}"),
        PlaneRef::Saved { id } => format!("the saved plane {id}"),
        PlaneRef::File { name } => format!("the file {name:?}"),
        PlaneRef::Unreadable { name, why } => format!("the file {name:?}, which does not read: {why}"),
    }
}

/// What the player did on the shelf, by the names the player read; format
/// 3 and older by ids only.
fn shelf_words(action: &ShelfAction) -> String {
    // `"Wide Dart" (saved-3)`, or the id alone.
    let plane = |name: &Option<String>, id: &str| match name {
        Some(name) => format!("{name:?} ({id})"),
        None => id.to_owned(),
    };
    let named = |name: &Option<String>| name.as_ref().map(|name| format!(" {name:?}")).unwrap_or_default();
    match action {
        ShelfAction::Save { plane_name } => format!("save{}", named(plane_name)),
        ShelfAction::SaveAsCopy { plane_name } => format!("save as a copy{}", named(plane_name)),
        ShelfAction::SaveToFile { plane_name } => format!("save{} to a file", named(plane_name)),
        ShelfAction::ChooseFile => "open a file".to_owned(),
        ShelfAction::Rename { id, name, old_name } => format!("rename {} to {name:?}", plane(old_name, id)),
        ShelfAction::Duplicate { id, plane_name, copy } => {
            let copy =
                copy.as_ref().map(|copy| format!(" into {:?} ({})", copy.plane_name, copy.id)).unwrap_or_default();
            format!("duplicate {}{copy}", plane(plane_name, id))
        }
        ShelfAction::Delete { id, plane_name } => format!("delete {}", plane(plane_name, id)),
        ShelfAction::OpenFile { name } => format!("open the file {name:?}"),
    }
}

/// How far a landed throw's paper bent, as the result card says it: both
/// numbers where the journal has them, the one of format 9 and older else.
fn bent_words(landing: &Landing) -> String {
    match (landing.at_fold, landing.between_folds, landing.bent) {
        (Some(fold), Some(between), _) => format!(", bent up to {fold:.1}° at a fold, {between:.1}° between folds"),
        (None, Some(between), _) => format!(", bent up to {between:.1}°"),
        (_, None, Some(bent)) => format!(", bent up to {bent:.1}°"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::time::Wall;
    use crate::journal::{Journal, MemorySink, Mode};

    fn frame(dt: f64) -> crate::core::FrameInput {
        crate::core::FrameInput { raw: egui::RawInput::default(), size: [640, 480], scale: 1.0, dt, touch: false }
    }

    #[test]
    fn slow_frames_close_together_make_one_line_and_the_end_is_told() {
        let (sink, log) = MemorySink::new();
        let journal = Journal::new(sink, About::now(Mode::Events, "test".into(), Wall::UTC));
        for cost_ms in [60.0, 90.0, 70.0, 80.0] {
            journal.frame(&frame(0.5));
            journal.emit(Event::SlowFrame { cost_ms });
            // Finding 11 of the review R10: another line between them
            // does not split them.
            journal.emit(Event::Notice { text: "Saved.".into() });
        }
        journal.frame(&frame(10.0));
        journal.emit(Event::SlowFrame { cost_ms: 55.0 });
        let text = summary(&log.entries());
        assert!(text.contains("4 slow frames in 1.5 s, the longest 90 ms"), "{text}");
        assert!(text.contains("slow frame: 55 ms"), "{text}");
        assert_eq!(text.matches("slow frame").count(), 3, "two lines and the totals: {text}");
        assert!(text.contains("End: none recorded."), "{text}");

        journal.emit(Event::Ended);
        assert!(summary(&log.entries()).contains("End: the program closed in order at"));
    }

    /// Weaknesses 6, 7 and 9 of the review R14: the shelf by the names the
    /// player read, the slider set with its value, a crease's row, the
    /// first plane as the one the program starts with.
    #[test]
    fn the_timeline_names_planes_sliders_and_creases_as_the_player_reads_them() {
        use crate::journal::event::{SavedPlane, SliderChange};
        let (sink, log) = MemorySink::new();
        let journal = Journal::new(sink, About::now(Mode::Events, "test".into(), Wall::UTC));
        journal.emit(Event::Opened { plane: PlaneRef::Gallery { id: "classic_dart".into() } });
        journal.emit(Event::LineOffered {
            at_step: 0,
            after_row: Some(0),
            steps: vec![paper_fold::Preset::ClassicDart.program().steps[0].clone()],
            moves: Vec::new(),
        });
        let sliders = vec![
            SliderChange::Set { slider: "Wing angle".into(), degrees: 150.0 },
            SliderChange::Gone { slider: "Bend 2".into() },
        ];
        journal.emit(Event::ShapeSettled { shape: paper_fold::Shape::default(), sliders });
        journal.emit(Event::Shelf { action: ShelfAction::SaveAsCopy { plane_name: Some("Classic dart 2".into()) } });
        journal.emit(Event::SavedAs { id: "p-7".into() });
        journal.emit(Event::Shelf {
            action: ShelfAction::Rename {
                id: "p-7".into(),
                name: "Glider".into(),
                old_name: Some("Classic dart 2".into()),
            },
        });
        let copy = SavedPlane { id: "p-8".into(), plane_name: "Glider 2".into() };
        journal.emit(Event::Shelf {
            action: ShelfAction::Duplicate { id: "p-7".into(), plane_name: Some("Glider".into()), copy: Some(copy) },
        });
        journal
            .emit(Event::Shelf { action: ShelfAction::Delete { id: "p-7".into(), plane_name: Some("Glider".into()) } });
        journal.emit(Event::Opened { plane: PlaneRef::Saved { id: "p-8".into() } });
        let text = summary(&log.entries());
        for line in [
            "started with the gallery's classic_dart",
            "line on the unfolded sheet: Crease, no move to choose",
            "shape set: Wing angle 150.0°, Bend 2 gone",
            "save as a copy \"Classic dart 2\"",
            "saved as \"Classic dart 2\" (p-7)",
            "rename \"Classic dart 2\" (p-7) to \"Glider\"",
            "duplicate \"Glider\" (p-7) into \"Glider 2\" (p-8)",
            "delete \"Glider\" (p-7)",
            "opened the saved plane p-8",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
        // A format 3 line, without names, reads and says what it can.
        let old: Entry = serde_json::from_str(
            r#"{"t":1.0,"frame":2,"clock":"10:00:00","kind":"shelf","action":{"action":"delete","id":"p-7"}}"#,
        )
        .expect("a format 3 line reads");
        assert_eq!(describe(old.event()).as_deref(), Some("delete p-7"));
    }
}
