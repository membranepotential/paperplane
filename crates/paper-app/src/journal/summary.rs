//! A session as a short text for a reader (D65): who ran what, then a
//! timeline with the time of day on the player's clock, and the totals.
//! Fold steps and throws carry their numbers, so "the third throw" or
//! "about 14:30" is found at once. Presses, keys and the kept states stay
//! in the event log; `jq` finds them there.

use std::fmt::Write;

use super::event::{Entry, Event, Level, PlaneRef, ShelfAction};

/// The summary of the session whose event log is `entries`.
pub fn summary(entries: &[Entry]) -> String {
    let mut text = String::new();
    let mut totals = Totals::default();
    for entry in entries {
        if let Event::Session(about) = entry.event() {
            let commit = about.commit.as_deref().map(|commit| format!(" ({commit})")).unwrap_or_default();
            let _ = writeln!(
                text,
                "Session of {}: Paperplane {}{commit} on {}, journal {}.",
                about.started,
                about.version,
                about.platform,
                about.mode.name()
            );
        }
    }
    text.push_str("\nTimeline: time of day, seconds since the start, frame.\n");
    for entry in entries {
        totals.count(entry.event());
        if let Some(line) = describe(entry.event()) {
            let _ = writeln!(text, "{}  {:>8.1} s  #{:<6}  {line}", entry.clock(), entry.t(), entry.frame());
        }
    }
    text.push('\n');
    text.push_str(&totals.line());
    text.push('\n');
    text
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
    fn count(&mut self, event: &Event) {
        match event {
            Event::FoldMade { .. } => self.made += 1,
            Event::FoldChanged { .. } => self.changed += 1,
            Event::FoldsRemoved { count, .. } => self.removed += count.get(),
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
            "Totals: {} fold steps made, {} changed, {} removed, {} refused; {} throws, {} landed; {} notices; \
             {} GPU events; {} panics; {} warnings or errors; {} slow frames (longest {:.0} ms).",
            self.made,
            self.changed,
            self.removed,
            self.refused,
            self.throws,
            self.landed,
            self.notices,
            self.gpu,
            self.panics,
            self.problems,
            self.slow,
            self.slowest
        )
    }
}

/// The kind of a fold step, as the program file names it: "Fold", "Crease".
fn step_kind(step: &paper_fold::Step) -> String {
    match serde_json::to_value(step) {
        Ok(serde_json::Value::Object(map)) => map.keys().next().cloned().unwrap_or_default(),
        Ok(serde_json::Value::String(name)) => name,
        _ => String::new(),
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
        Event::FoldMade { index, step } => format!("fold step {} made: {}", index + 1, step_kind(step)),
        Event::FoldChanged { index, step } => format!("fold step {} changed: {}", index + 1, step_kind(step)),
        Event::FoldsRemoved { from, count } => match count.get() {
            1 => format!("fold step {} removed", from + 1),
            n => format!("fold steps {} to {} removed", from + 1, from + n),
        },
        Event::FoldUndone => "undo".to_owned(),
        Event::FoldRedone => "redo".to_owned(),
        Event::LineOffered { at_step, moves, .. } => {
            let moves: Vec<String> = moves
                .iter()
                .map(|answer| match &answer.grey {
                    None => format!("{:?}", answer.how),
                    Some(why) => format!("{:?} grey ({why})", answer.how),
                })
                .collect();
            format!("line after step {at_step}: {}", moves.join(", "))
        }
        Event::MoveChosen { how } => format!("move chosen: {how:?}"),
        Event::FoldRefused { at_step, steps, reason, file, .. } => {
            let kind = steps.first().map(|step| format!("{} ", step_kind(step))).unwrap_or_default();
            let file = file.as_ref().map(|file| format!("; {file}")).unwrap_or_default();
            format!("{kind}line after step {at_step} refused: {reason:?}{file}")
        }
        Event::ShapeRefused { control, reason } => format!("shape refused at the {control}: {reason:?}"),
        Event::PaperChanged { paper } => format!("paper changed: {paper:?}"),
        Event::MirrorChanged { .. } => "mirror line changed".to_owned(),
        Event::ShapeSettled { .. } => "shape set".to_owned(),
        Event::Thrown { throw, how, settings, paper, file } => format!(
            "throw {}: {:.2} m/s, {:.1}° up, {:.1}° across, nose {:.1}°, bank {:.1}° ({how:?}, {paper:?} paper); {file}",
            throw.get(),
            settings.speed,
            settings.elevation,
            settings.heading,
            settings.pitch,
            settings.bank
        ),
        Event::Landed { throw, landing } => format!(
            "throw {} ended: {:.2} m in {:.2} s{}; {:?}",
            throw.get(),
            landing.distance,
            landing.seconds,
            landing.bent.map(|bent| format!(", bent up to {bent:.1}°")).unwrap_or_default(),
            landing.sentence
        ),
        Event::SeriesStarted { settings } => format!("series of throws at {:.2} m/s", settings.speed),
        Event::SeriesEnded { throws } => format!("series ended after {throws} throws"),
        Event::ThrowMode { mode } => format!("way of throwing: {mode:?}"),
        Event::Named { name } => format!("plane named {name:?}"),
        Event::Shelf { action } => shelf_words(action),
        Event::Answered { dialog, answer } => format!("answered {dialog}: {answer:?}"),
        Event::Notice { text } => format!("notice: {text:?}"),
        Event::Gpu { fault } => format!("GPU: {fault:?}"),
        Event::Lightened => "pictures lightened for a GPU short of memory".to_owned(),
        Event::StoreFailed { error } => format!("store failed: {error:?}"),
        Event::SlowFrame { cost_ms } => format!("slow frame: {cost_ms:.0} ms"),
        Event::Panic { message, place } => format!("PANIC at {}: {message}", place.as_deref().unwrap_or("?")),
        Event::Log { level, target, message } => format!("{level:?} from {target}: {message}"),
        Event::Trouble { what } => format!("journal trouble: {what}"),
    })
}

fn plane_words(plane: &PlaneRef) -> String {
    match plane {
        PlaneRef::Gallery { id } => format!("the gallery's {id}"),
        PlaneRef::Saved { id } => format!("the saved plane {id}"),
        PlaneRef::File { name } => format!("the file {name:?}"),
        PlaneRef::Unreadable { name, why } => format!("the file {name:?}, which does not read: {why}"),
    }
}

fn shelf_words(action: &ShelfAction) -> String {
    match action {
        ShelfAction::Save => "save".to_owned(),
        ShelfAction::SaveAsCopy => "save as a copy".to_owned(),
        ShelfAction::SaveToFile => "save to a file".to_owned(),
        ShelfAction::ChooseFile => "open a file".to_owned(),
        ShelfAction::Rename { id, name } => format!("rename {id} to {name:?}"),
        ShelfAction::Duplicate { id } => format!("duplicate {id}"),
        ShelfAction::Delete { id } => format!("delete {id}"),
        ShelfAction::OpenFile { name } => format!("open the file {name:?}"),
    }
}
