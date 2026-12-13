//! The first layer of the journal (D63): what happened, typed. Each line of
//! the event log is an [`Entry`], written as one JSON object whose `kind`
//! names the event, so that `jq 'select(.kind == "landed")'` finds every
//! landing.
//!
//! Types of other modules appear here in a form of their own where they
//! cannot be read back from JSON, such as `paper_flight`'s results; the
//! fold program's steps and shape keep their own types, which read back.

use std::num::NonZeroUsize;

use paper_fold::{MirrorLine, Paper, Shape, Step};
use serde::{Deserialize, Serialize};

use crate::graphics::{Api, Graphics};
use crate::plane::Start;
use crate::state;
use crate::storage::StoreError;
use crate::ui::room::TooSmall;

/// One line of the event log. The journal sets `t`, `frame` and `clock`;
/// no caller can.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Seconds since the first frame, by the program's own clock: the sum
    /// of the frames' `dt`. A replay counts the same.
    t: f64,
    /// The number of the frame, from 1. Events before the first frame have 0.
    frame: u64,
    /// The time of day on the player's machine, in its local time, such as
    /// "14:30:12": what the owner's own notes name a moment by.
    clock: String,
    #[serde(flatten)]
    event: Event,
}

impl Entry {
    pub(super) fn new(t: f64, frame: u64, clock: String, event: Event) -> Entry {
        Entry { t, frame, clock, event }
    }

    pub fn t(&self) -> f64 {
        self.t
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn clock(&self) -> &str {
        &self.clock
    }

    pub fn event(&self) -> &Event {
        &self.event
    }
}

/// What happened. Not `Clone`: a [`ThrowNumber`] exists once.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    // The session.
    /// The first event of every session.
    Session(About),
    /// What the program draws with, once the GPU is connected.
    Graphics { api: ApiName, adapter: String, software: bool },
    /// The window's drawing surface, at the first frame and after each change.
    Window {
        /// In physical pixels.
        size: [u32; 2],
        /// Physical pixels per point.
        scale: f32,
    },

    // What the player did.
    /// A plane became the plane in work.
    Opened { plane: PlaneRef },
    /// The plane in work, unchanged, is now the saved plane `id`: it was
    /// saved, or saved as a copy.
    SavedAs { id: String },
    /// The gallery or a step opened.
    Screen { screen: Screen },
    /// A press ended. `control` is the test name of the control it began
    /// on, or `<name>-beside` for the place beside a dialog or the menu
    /// called `<name>`, which closes it; `at` is where it began, in points.
    Pressed { control: String, at: [f32; 2] },
    /// A key went down, with the modifiers held, such as "Ctrl+S" or "ArrowLeft".
    Key { key: String },
    /// Text typed into a field.
    Typed { text: String },
    /// A fold step was added at `index` of the program (from 0), in `row`
    /// of the step list. A fold made with its mirror image is two steps in
    /// one row: two events with the same row. Format 1 has no row.
    FoldMade {
        index: usize,
        step: Step,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        row: Option<Row>,
    },
    /// The fold step at `index` was replaced by `step`, in `row`.
    FoldChanged {
        index: usize,
        step: Step,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        row: Option<Row>,
    },
    /// Fold steps were taken away from `from` on: deleted, or undone.
    /// `rows` are the rows of the step list they stood in.
    FoldsRemoved {
        from: usize,
        count: NonZeroUsize,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        rows: Vec<Row>,
    },
    /// The player undid the last edit of the program.
    FoldUndone,
    /// The player redid an edit.
    FoldRedone,
    /// A fold line waits for the player's choice, once per line: the steps
    /// it adds after the first `at_step` steps of the program (a fold and
    /// its mirror image, or none where it is refused), and each move of
    /// the list "What the line does", greyed out or not.
    /// `after_row` is the row of the step list the line follows (0: the
    /// unfolded sheet); format 1 has none.
    LineOffered {
        at_step: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after_row: Option<usize>,
        steps: Vec<Step>,
        moves: Vec<MoveAnswer>,
    },
    /// The player chose a move of the list for the line that waits.
    MoveChosen {
        #[serde(rename = "move")]
        how: MoveName,
    },
    /// The line that waits is refused: the steps asked for after the first
    /// `at_step` steps (the step, and its mirror image where that is the
    /// one refused), the sentence the player reads, the engine's error,
    /// and the place it names, on the packet in metres. `file` keeps the
    /// program's first `at_step` steps and the asked ones after them:
    /// `paper-cli --program` meets the same refusal where `part` is
    /// [`RefusedPart::Fold`] or [`RefusedPart::MirrorImage`]; the file's
    /// header says how to meet the other. `after_row` as in `line_offered`.
    FoldRefused {
        at_step: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after_row: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<RefusedPart>,
        steps: Vec<Step>,
        reason: String,
        error: String,
        at: Option<[f64; 2]>,
        file: Option<String>,
    },
    /// A slider of the Shape step went no further: the control, such as
    /// "hinge of step 3", and why.
    ShapeRefused { control: String, reason: String },
    /// The sheet changed: its size or its paper.
    PaperChanged { paper: Paper },
    /// The line the two halves mirror across changed.
    MirrorChanged { mirror: MirrorLine },
    /// The shape after a slider was let go, and the sliders of the Shape
    /// step that changed with it, by the labels the player reads. Format 3
    /// and older have no sliders.
    ShapeSettled {
        shape: Shape,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sliders: Vec<SliderChange>,
    },
    /// The fold program came to rest after a change: its kept state.
    ProgramKept { file: String },
    /// A throw left the hand. See [`ThrowNumber`].
    Thrown {
        throw: ThrowNumber,
        how: ThrowHow,
        settings: ThrowSettings,
        /// How the paper behaves in the flight (D73). Journals written
        /// before the switch "Paper bends" have none: their paper was stiff.
        #[serde(default)]
        paper: PaperName,
        /// The shape the plane left the hand in (D61). Absent for a plane
        /// without a bending model, and in journals of format 2 and older.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        release: Option<ReleaseName>,
        /// How stiff the paper was, in times copy paper (the slider
        /// "Stiffness", request 186). Absent for copy paper, and in
        /// journals of format 9 and older, which had only copy paper.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stiffness: Option<f64>,
        /// The kept state: the plane, with the `paper-cli` call that throws it again.
        file: String,
    },
    /// A throw ended, as the result card tells it.
    Landed { throw: ThrowNumber, landing: Landing },
    /// "Throw it 20 times" began, from these settings.
    SeriesStarted { settings: ThrowSettings },
    /// The series ended after this many throws.
    SeriesEnded { throws: usize },
    /// The way of throwing changed.
    ThrowMode { mode: ThrowModeName },
    /// The switch "Forces" of the throw screen was flipped (D115).
    Forces { on: bool },
    /// A drag of the throw arrow ended (D118): the part dragged, and the
    /// throw the arrow then shows, in metres per second and degrees.
    ArrowSet { part: ArrowPart, speed: f64, elevation: f64, heading: f64 },
    /// The name in the top bar, with ", changed" while it has unsaved changes.
    Named { name: String },
    /// The player acted on the shelf "My planes" or on plane files.
    Shelf { action: ShelfAction },
    /// A dialog was answered: its test name and the answer.
    Answered { dialog: String, answer: Answer },
    // What the program did.
    /// A sentence the notice strip shows, exactly as shown.
    Notice { text: String },
    /// The GPU failed or came back.
    Gpu { fault: GpuFault },
    /// The program draws with less since the GPU ran short of memory.
    Lightened,
    /// The screen became too small for Paperplane: one message shows in
    /// place of its screens, which keep their state (D111).
    TooSmall { why: TooSmall },
    /// The screen is large enough again: its screens show as they were.
    LargeEnough,
    /// The store refused.
    StoreFailed { error: StoreErrorName },
    /// A frame took longer than `journal::SLOW_FRAME`.
    SlowFrame {
        /// Milliseconds the frame took in the shell, the core's work included.
        cost_ms: f64,
    },
    /// The program panicked.
    Panic { message: String, place: Option<String> },
    /// A record of the `log` facade.
    Log { level: Level, target: String, message: String },
    /// The journal could not do all it should: what it lost. Written once,
    /// at the first failure; what comes after it may be incomplete.
    Trouble { what: String },
    /// The program closed in order: the window closed, or the page was
    /// left. A session without it was killed, crashed, or still runs.
    Ended,
}

impl Event {
    /// Whether a replay of the input record writes this event again
    /// (D64). The window writes the others itself: what the GPU did, slow
    /// frames, records of the `log` facade, a panic and the end; the
    /// `session` event is the replay's own.
    pub fn replayed(&self) -> bool {
        !matches!(
            self,
            Event::Session(_)
                | Event::Gpu { .. }
                | Event::SlowFrame { .. }
                | Event::Log { .. }
                | Event::Panic { .. }
                | Event::Ended
        )
    }

    /// Whether the journal writes this event out at once, rather than
    /// within a second (D65): what a player complains about right before a
    /// crash or a kill, and what says the log may lack something.
    pub fn urgent(&self) -> bool {
        matches!(
            self,
            Event::Thrown { .. }
                | Event::Landed { .. }
                | Event::SeriesEnded { .. }
                | Event::SavedAs { .. }
                | Event::Shelf { .. }
                | Event::Answered { .. }
                | Event::FoldRefused { .. }
                | Event::ShapeRefused { .. }
                | Event::StoreFailed { .. }
                | Event::Gpu { .. }
                | Event::Trouble { .. }
                | Event::Panic { .. }
                | Event::Log { level: Level::Error, .. }
                | Event::Ended
        )
    }

    /// The kept state this event names, by its path in the session, such
    /// as `planes/0004-throw-1.ron`.
    pub fn kept_file(&self) -> Option<&str> {
        match self {
            Event::ProgramKept { file } | Event::Thrown { file, .. } => Some(file),
            Event::FoldRefused { file, .. } => file.as_deref(),
            _ => None,
        }
    }
}

/// A row of the fold screen's step list, as the player reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// The number the list shows, from 1.
    pub number: usize,
    /// The name the list shows, such as "Valley folds, both sides".
    pub name: String,
}

impl From<&crate::fold_stage::ListRow> for Row {
    fn from(row: &crate::fold_stage::ListRow) -> Row {
        Row { number: row.number, name: row.name.to_owned() }
    }
}

/// What of a fold line the engine refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusedPart {
    /// The fold itself.
    Fold,
    /// The fold can be made, its mirror image cannot: the event's steps
    /// are both.
    MirrorImage,
    /// "Mirror" is on and the fold has no mirror image: the event's step
    /// is the fold alone, which folds by itself.
    NoMirrorImage,
}

/// The format of the journal's files that this build writes. Format 1
/// (before 2026-12-11) has no `format` field, no rows of the step list, no
/// `ended` event and no repeated store reads; format 2 has no `release` in
/// a `thrown` event; format 3 has no names in `shelf` events and no
/// sliders in `shape_settled`, and writes the home folder in paths; format
/// 4 names the control a press ended on, and no control for a press beside
/// a dialog or the menu; format 5 has no `too_small` and `large_enough`
/// events, which a screen below the smallest size of D111 brings; format 6
/// has no `squash` move (D113), and its key 4 chose "Free", which is 5 now
/// (D112); format 7 has no file dialog: its `written` and `listed` answers
/// are the usual native way, and it has no `asked`, `answered`,
/// `written_without_dialog` and `listed_without_dialog` (D127); format 8
/// has no `arrow_set` event, and a press on the throw screen's hall aimed
/// and charged a throw where it now turns the view (D117, D118); format 9
/// has no `forces` event (D115), no `stiffness` of a throw (request 186),
/// and its `landed` has only the turn at a fold in `bent`, where `bent` is
/// now the larger of `at_fold` and `between_folds` (weakness 161). Format 9
/// also had another throw screen: its button "Simulation" now stands where
/// "Paper bends" stood, and "Forces" moved the tools after it. A session of
/// format 9 or older that pressed "Paper bends" or one of those tools
/// replays differently from that press on, as its presses land on other
/// controls; exact replay across a change of the screen's layout is not
/// promised. This build reads them all.
pub const FORMAT: u32 = 10;

/// The commit this program was built from, as `build.rs` found it.
pub const COMMIT: &str = env!("PAPERPLANE_COMMIT");

/// The `session` event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct About {
    /// The format of the files: [`FORMAT`] when this build wrote them, 1
    /// where the field is missing.
    #[serde(default = "format_one")]
    pub format: u32,
    /// The program's version, such as "0.1.0".
    pub version: String,
    /// The git commit the program was built from, such as "55a2451c3d4e",
    /// with "-dirty" when the checkout had changes, or "unknown" outside a
    /// checkout ([`COMMIT`]). Format 1 wrote null.
    pub commit: Option<String>,
    /// The system: "linux x86_64", or the browser's user agent.
    pub platform: String,
    pub mode: super::Mode,
    /// When the session started, in local time with its offset from UTC,
    /// such as "2026-12-10T15:03:22+01:00".
    pub started: String,
    /// Minutes the local time is ahead of UTC at the start. Every event's
    /// `clock` is in this local time.
    pub utc_offset_minutes: i32,
    /// Always true: what the player types, such as a plane's name, is in the
    /// journal. Written so that a reader of the file knows.
    pub typed_text_recorded: bool,
}

impl About {
    /// The session that starts now, on this build and system.
    pub fn now(mode: super::Mode, platform: String, wall: super::time::Wall) -> About {
        About {
            format: FORMAT,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            commit: Some(COMMIT.to_owned()),
            platform,
            mode,
            started: wall.local_iso(super::time::unix_now()),
            utc_offset_minutes: wall.offset_minutes(),
            typed_text_recorded: true,
        }
    }
}

fn format_one() -> u32 {
    1
}

/// [`Api`] as the journal writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiName {
    WebGpu,
    WebGl2,
    Vulkan,
    Metal,
    Direct3D12,
    OpenGl,
    Noop,
}

impl From<Api> for ApiName {
    fn from(api: Api) -> ApiName {
        match api {
            Api::WebGpu => ApiName::WebGpu,
            Api::WebGl2 => ApiName::WebGl2,
            Api::Vulkan => ApiName::Vulkan,
            Api::Metal => ApiName::Metal,
            Api::Direct3D12 => ApiName::Direct3D12,
            Api::OpenGl => ApiName::OpenGl,
            Api::Noop => ApiName::Noop,
        }
    }
}

impl From<ApiName> for Api {
    fn from(api: ApiName) -> Api {
        match api {
            ApiName::WebGpu => Api::WebGpu,
            ApiName::WebGl2 => Api::WebGl2,
            ApiName::Vulkan => Api::Vulkan,
            ApiName::Metal => Api::Metal,
            ApiName::Direct3D12 => Api::Direct3D12,
            ApiName::OpenGl => Api::OpenGl,
            ApiName::Noop => Api::Noop,
        }
    }
}

impl Event {
    pub fn graphics(graphics: &Graphics) -> Event {
        Event::Graphics { api: graphics.api.into(), adapter: graphics.adapter.clone(), software: graphics.software }
    }
}

/// The plane that was opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case")]
pub enum PlaneRef {
    /// A plane of the gallery, by its id, such as `classic_dart` or `blank_sheet`.
    Gallery { id: String },
    /// A saved plane, by its id on the shelf.
    Saved { id: String },
    /// A fold program file, by its name.
    File { name: String },
    /// A file that is no fold program; a blank sheet stands in.
    Unreadable { name: String, why: String },
}

impl PlaneRef {
    /// The plane `start` describes, or the saved plane `saved`.
    pub fn of(start: &Start, saved: Option<crate::storage::PlaneId>) -> PlaneRef {
        match (saved, start) {
            (Some(id), _) => PlaneRef::Saved { id: id.to_string() },
            (None, Start::Gallery(origin)) => PlaneRef::Gallery { id: origin.id().to_owned() },
            (None, Start::File { name }) => PlaneRef::File { name: name.clone() },
            (None, Start::Unreadable { name, why }) => PlaneRef::Unreadable { name: name.clone(), why: why.clone() },
        }
    }
}

/// The gallery or a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    Gallery,
    Fold,
    Shape,
    Throw,
}

impl Screen {
    pub fn of(step: Option<state::Step>) -> Screen {
        match step {
            None => Screen::Gallery,
            Some(state::Step::Fold) => Screen::Fold,
            Some(state::Step::Shape) => Screen::Shape,
            Some(state::Step::Throw) => Screen::Throw,
        }
    }

    /// The step, or `None` for the gallery.
    pub fn step(self) -> Option<state::Step> {
        match self {
            Screen::Gallery => None,
            Screen::Fold => Some(state::Step::Fold),
            Screen::Shape => Some(state::Step::Shape),
            Screen::Throw => Some(state::Step::Throw),
        }
    }
}

/// The number of a throw in the session, from 1. Only [`super::Journal::thrown`]
/// makes one, and [`super::Journal::landed`] takes it by value: a landing
/// always has its throw, and a throw lands at most once.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThrowNumber(u32);

impl ThrowNumber {
    pub(super) fn new(number: u32) -> ThrowNumber {
        ThrowNumber(number)
    }

    pub fn get(&self) -> u32 {
        self.0
    }

    /// The same number, for the `landed` event that ends the throw.
    pub(super) fn copy(&self) -> ThrowNumber {
        ThrowNumber(self.0)
    }
}

/// How the throw was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThrowHow {
    /// Aim and hold, with the error of the arm.
    AimAndHold,
    /// The exact values and the button.
    Exact,
    /// One throw of a series.
    Series,
}

/// The part of the throw arrow a drag held (D118).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrowPart {
    /// The head: the strength.
    Head,
    /// The shaft: the angle and the direction.
    Shaft,
}

/// The way of throwing the player chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThrowModeName {
    AimAndHold,
    Exact,
}

impl From<crate::throw_stage::settings::ThrowMode> for ThrowModeName {
    fn from(mode: crate::throw_stage::settings::ThrowMode) -> ThrowModeName {
        use crate::throw_stage::settings::ThrowMode;
        match mode {
            ThrowMode::AimAndHold => ThrowModeName::AimAndHold,
            ThrowMode::Exact => ThrowModeName::Exact,
        }
    }
}

/// How the paper of a throw behaves: the switch "Paper bends" (D73), as the
/// flight used it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperName {
    #[default]
    Stiff,
    Bending,
}

impl From<crate::throw_stage::settings::Paper> for PaperName {
    fn from(paper: crate::throw_stage::settings::Paper) -> PaperName {
        use crate::throw_stage::settings::Paper;
        match paper {
            Paper::Stiff => PaperName::Stiff,
            Paper::Bending => PaperName::Bending,
        }
    }
}

impl PaperName {
    /// The options of `paper-cli` that fly the same paper: none for stiff
    /// copy paper; `stiffness` in times copy paper where it is not 1.
    pub fn cli_options(self, stiffness: Option<f64>) -> String {
        let paper = match self {
            PaperName::Stiff => "",
            PaperName::Bending => " --bending",
        };
        let stiffness = stiffness.map_or(String::new(), |times| format!(" --stiffness {times}"));
        format!("{paper}{stiffness}")
    }
}

/// The shape a throw left the hand in (D61), as `paper_flight`'s
/// `ReleaseShape` says it: bent in the balance of the air load, or unbent
/// because that balance could not be found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseName {
    Balanced,
    Unsettled,
}

impl From<paper_flight::flex::ReleaseShape> for ReleaseName {
    fn from(shape: paper_flight::flex::ReleaseShape) -> ReleaseName {
        use paper_flight::flex::ReleaseShape;
        match shape {
            ReleaseShape::Balanced => ReleaseName::Balanced,
            ReleaseShape::Unsettled => ReleaseName::Unsettled,
        }
    }
}

/// A throw as `paper-flight` takes it, in the units of `paper-cli`'s options.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThrowSettings {
    /// Metres per second.
    pub speed: f64,
    /// Degrees across the hall, positive to the right.
    pub heading: f64,
    /// Degrees above the horizon.
    pub elevation: f64,
    /// Degrees of the nose above the velocity.
    pub pitch: f64,
    /// Degrees of roll to the right.
    pub bank: f64,
    /// Degrees of the nose to the right of the velocity.
    pub yaw: f64,
    /// Metres of the centre of mass above the floor.
    pub height: f64,
}

impl From<&paper_flight::ThrowParams> for ThrowSettings {
    fn from(params: &paper_flight::ThrowParams) -> ThrowSettings {
        ThrowSettings {
            speed: params.speed,
            heading: params.heading.degrees(),
            elevation: params.elevation.degrees(),
            pitch: params.pitch_offset.degrees(),
            bank: params.bank.degrees(),
            yaw: params.yaw_offset.degrees(),
            height: params.release_height,
        }
    }
}

impl ThrowSettings {
    /// The options of `paper-cli` that throw the same, after `--program <file>`.
    pub fn cli_options(&self) -> String {
        let ThrowSettings { speed, heading, elevation, pitch, bank, yaw, height } = self;
        format!(
            "--speed {speed} --heading {heading} --elevation {elevation} --pitch {pitch} --bank {bank} --yaw {yaw} --height {height}"
        )
    }
}

/// The end of a throw, as the result card tells it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Landing {
    /// Metres from the throw line.
    pub distance: f64,
    /// Seconds in the air.
    pub seconds: f64,
    /// The card's sentence of what happened.
    pub sentence: String,
    /// The speed really thrown, in m/s.
    pub speed: f64,
    /// Bending paper: the larger of [`Landing::at_fold`] and
    /// [`Landing::between_folds`], as the flight panel's "Bent up to" says
    /// it, in degrees. Format 9 and older wrote only the turn at a fold
    /// here. Absent for stiff paper and for a throw of a series.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bent: Option<f64>,
    /// The largest turn of a part against its fold line, degrees. Absent
    /// for a plane without a fold, where `bent` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_fold: Option<f64>,
    /// The bend of the paper between the folds, degrees (weakness 161).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub between_folds: Option<f64>,
}

impl From<&crate::throw_stage::ToldFlight> for Landing {
    fn from(told: &crate::throw_stage::ToldFlight) -> Landing {
        Landing {
            distance: told.distance,
            seconds: told.seconds,
            sentence: told.sentence.clone(),
            speed: told.speed,
            bent: told.bent.map(|bent| bent.largest().degrees()),
            at_fold: told.bent.and_then(|bent| bent.at_fold()).map(|turn| turn.degrees()),
            between_folds: told.bent.map(|bent| bent.between_folds().degrees()),
        }
    }
}

/// A slider of the Shape step that changed when a shape settled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum SliderChange {
    /// The slider `slider` stands at `degrees`.
    Set { slider: String, degrees: f64 },
    /// The slider went: its bend was removed, or a pair's two sliders
    /// became one.
    Gone { slider: String },
}

/// What the player did on the shelf or with plane files. `plane_name` is
/// the plane's name as the player read it (format 4; older logs have ids
/// only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ShelfAction {
    /// "Save": the plane in work under the name it was saved as.
    Save {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plane_name: Option<String>,
    },
    /// "Save as a copy": the name of the copy.
    SaveAsCopy {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plane_name: Option<String>,
    },
    /// "Save to a file", of the plane in work or of a saved plane.
    SaveToFile {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plane_name: Option<String>,
    },
    /// "Open a file" in the gallery: the list of files or the picker.
    ChooseFile,
    /// The saved plane `id` is called `name` now; it was `old_name`.
    Rename {
        id: String,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old_name: Option<String>,
    },
    /// The saved plane `id` was duplicated into `copy`, if that worked.
    Duplicate {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plane_name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        copy: Option<SavedPlane>,
    },
    Delete {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plane_name: Option<String>,
    },
    OpenFile {
        name: String,
    },
}

/// A plane on the shelf: its id and its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPlane {
    pub id: String,
    pub plane_name: String,
}

/// A move a fold line makes (D56).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveName {
    Fold,
    Tuck,
    InsideReverse,
    OutsideReverse,
    /// A squash (D113): format 6 has none.
    Squash,
}

/// A move of the list "What the line does" for one line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveAnswer {
    #[serde(rename = "move")]
    pub how: MoveName,
    /// Why the entry is greyed out, as the list says it; `None` for a move
    /// the line makes.
    pub grey: Option<String>,
    /// The engine's refusal behind a greyed-out entry, as Rust writes it.
    pub error: Option<String>,
}

/// The answer to a dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Confirm,
    Cancel,
    /// The third button of a question that has one, such as "Save mine
    /// first" before another plane replaces the plane in work.
    Other,
}

impl From<crate::ui::widgets::Answer> for Answer {
    fn from(answer: crate::ui::widgets::Answer) -> Answer {
        match answer {
            crate::ui::widgets::Answer::Confirm => Answer::Confirm,
            crate::ui::widgets::Answer::Cancel => Answer::Cancel,
        }
    }
}

impl From<crate::ui::widgets::Reply> for Answer {
    fn from(reply: crate::ui::widgets::Reply) -> Answer {
        match reply {
            crate::ui::widgets::Reply::Confirm => Answer::Confirm,
            crate::ui::widgets::Reply::Cancel => Answer::Cancel,
            crate::ui::widgets::Reply::Other => Answer::Other,
        }
    }
}

/// What became of the GPU.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum GpuFault {
    OutOfMemory {
        message: String,
    },
    Lost {
        message: String,
    },
    Refused {
        message: String,
    },
    /// The surface was taken away and the window connects anew.
    SurfaceLost,
    /// The window draws on a new connection.
    Reconnected,
    /// The window gave up connecting; the player reads why.
    GaveUp,
}

/// [`StoreError`] as the journal writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum StoreErrorName {
    Full,
    Forbidden,
    Unavailable,
    Failed { message: String },
}

impl From<&StoreError> for StoreErrorName {
    fn from(error: &StoreError) -> StoreErrorName {
        match error {
            StoreError::Full => StoreErrorName::Full,
            StoreError::Forbidden => StoreErrorName::Forbidden,
            StoreError::Unavailable => StoreErrorName::Unavailable,
            StoreError::Failed(message) => StoreErrorName::Failed { message: message.clone() },
        }
    }
}

impl From<StoreErrorName> for StoreError {
    fn from(error: StoreErrorName) -> StoreError {
        match error {
            StoreErrorName::Full => StoreError::Full,
            StoreErrorName::Forbidden => StoreError::Forbidden,
            StoreErrorName::Unavailable => StoreError::Unavailable,
            StoreErrorName::Failed { message } => StoreError::Failed(message),
        }
    }
}

/// The level of a `log` record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl From<log::Level> for Level {
    fn from(level: log::Level) -> Level {
        match level {
            log::Level::Error => Level::Error,
            log::Level::Warn => Level::Warn,
            log::Level::Info => Level::Info,
            log::Level::Debug => Level::Debug,
            log::Level::Trace => Level::Trace,
        }
    }
}
