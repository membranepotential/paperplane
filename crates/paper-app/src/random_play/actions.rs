//! What the random player does. [`draw`] picks the next [`Action`] from a
//! source of random numbers and what the last frame showed ([`Seen`]); it is
//! a pure function, so a seed gives the same play every time. An action
//! names what it presses by test name or by a point of the window, so the
//! list of a run can be replayed and printed as a test.

use std::fmt;

use egui::{Key, Pos2, Rect, Vec2};

use crate::state::Step;

/// A source of random numbers that gives the same numbers for the same
/// seed (SplitMix64, as `throw_stage::settings::Dice`, whose ranges are
/// private to the throw screen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dice(u64);

impl Dice {
    pub fn seeded(seed: u64) -> Dice {
        Dice(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// From 0 up to, not including, 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// From `low` up to `high`, rounded to a tenth, so that a printed
    /// action replays exactly.
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        ((low + (high - low) * self.unit()) * 10.0).round() / 10.0
    }

    /// True with the chance `share`, from 0 to 1.
    pub fn chance(&mut self, share: f32) -> bool {
        self.unit() < share
    }

    /// From 0 up to, not including, `count`; 0 if `count` is 0.
    pub fn below(&mut self, count: usize) -> usize {
        if count == 0 { 0 } else { (self.next() % count as u64) as usize }
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() { None } else { items.get(self.below(items.len())) }
    }

    /// An index into `weights`, each drawn as often as its weight says.
    pub fn weighted(&mut self, weights: &[f32]) -> usize {
        let total: f32 = weights.iter().sum();
        let mut left = self.unit() * total;
        for (index, weight) in weights.iter().enumerate() {
            if left < *weight {
                return index;
            }
            left -= weight;
        }
        weights.len().saturating_sub(1)
    }
}

/// What points: the mouse, or a finger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Mouse,
    Finger,
}

/// Keys held with another key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    Nothing,
    /// Ctrl, or Cmd on a Mac.
    Command,
    CommandShift,
    Shift,
    Alt,
}

impl Held {
    pub fn modifiers(self) -> egui::Modifiers {
        match self {
            Held::Nothing => egui::Modifiers::NONE,
            Held::Command => egui::Modifiers::COMMAND,
            Held::CommandShift => egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            Held::Shift => egui::Modifiers::SHIFT,
            Held::Alt => egui::Modifiers::ALT,
        }
    }
}

/// Where a gesture happens.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// A point of the control called `name` where it is when the action
    /// starts: `at` is the share of its width and height, `[0.5, 0.5]` its
    /// middle, and may lie beyond 0 to 1. Nothing happens if the control is
    /// not on screen.
    Control { name: String, at: [f32; 2] },
    /// A point of the window, in points from its top left corner. It may
    /// lie outside the window.
    Window([f32; 2]),
}

/// What happens in the middle of a drag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Middle {
    Nothing,
    /// A second finger comes down, and goes up again at the end.
    SecondFinger,
    /// This many seconds pass, the pointer held still.
    Time(f32),
    /// Escape is pressed.
    Escape,
}

/// A press that moves.
#[derive(Debug, Clone, PartialEq)]
pub struct Drag {
    pub device: Device,
    /// From the start to the end, in points.
    pub by: [f32; 2],
    /// How many frames the move takes.
    pub frames: u8,
    /// The key held from the press to the release: Alt for the fold
    /// screen's free line, Shift to scrub a flight (D119).
    pub held: Held,
    pub middle: Middle,
    /// The system takes the touch away at the end, or for the mouse the
    /// window loses the focus there: no release follows.
    pub cancelled: bool,
}

/// What the player does at a place.
#[derive(Debug, Clone, PartialEq)]
pub enum Gesture {
    /// Down and up.
    Click(Device),
    /// Two clicks in a row.
    DoubleClick(Device),
    /// Down, this many seconds, up.
    LongPress(Device, f32),
    Drag(Drag),
    /// The right mouse button.
    RightClick,
    /// The mouse wheel, by this many points; positive scrolls up.
    Wheel(f32),
    /// Two fingers whose distance goes from `from` to `to` points.
    Pinch {
        from: f32,
        to: f32,
    },
    /// The zoom of a trackpad or of Ctrl and the wheel: this factor.
    Zoom(f32),
}

/// One thing the player does.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Point(Place, Gesture),
    /// A key goes down, repeats `repeats` times, and goes up.
    Key {
        key: Key,
        held: Held,
        repeats: u8,
    },
    /// A key stays down for this many seconds.
    HoldKey(Key, f32),
    /// Presses the field called `field` and types `text` into it.
    Type {
        field: String,
        text: String,
    },
    /// Replaces all the text of the field that has the keyboard, such as
    /// the name in the dialog "Rename", with `text`; an empty `text` takes
    /// it all away.
    Name {
        text: String,
    },
    /// This many seconds pass, a frame at a time.
    Wait(f32),
    /// One frame after this many seconds without one, as when the window
    /// was hidden.
    Pause(f32),
    /// The window gets this size in points.
    Resize([f32; 2]),
    /// The window gets this many pixels per point.
    Scale(f32),
    /// The window loses the focus (`false`) or gets it back.
    Focus(bool),
    /// The mouse leaves the window.
    PointerLeaves,
    /// If undo is offered: undo, then redo, and the program must be as
    /// before. A check as much as an action.
    UndoRedo,
    /// No input until the program sleeps. A check as much as an action.
    Rest,
}

/// The window sizes of the random player, in points, with pixels per point
/// and whether the screen is a touch screen: a desktop, narrow windows,
/// phones upright and on their side, a small phone, a large screen.
pub const WINDOWS: [Window; 9] = [
    Window { size: [1280.0, 800.0], scale: 1.0, touch: false },
    Window { size: [600.0, 800.0], scale: 1.0, touch: false },
    Window { size: [390.0, 844.0], scale: 2.0, touch: true },
    Window { size: [390.0, 844.0], scale: 3.0, touch: true },
    Window { size: [844.0, 390.0], scale: 3.0, touch: true },
    Window { size: [568.0, 320.0], scale: 2.0, touch: true },
    Window { size: [320.0, 480.0], scale: 2.0, touch: true },
    Window { size: [2560.0, 1440.0], scale: 1.0, touch: false },
    Window { size: [1280.0, 800.0], scale: 2.0, touch: true },
];

/// A window: its size in points, its pixels per point, and whether the
/// platform reports a touch screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub size: [f32; 2],
    pub scale: f32,
    pub touch: bool,
}

/// What the last frame showed, as far as the player cares.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub window: Vec2,
    pub touch: bool,
    /// Every control by test name, with its visible rectangle and whether
    /// it is enabled, in drawing order.
    pub controls: Vec<(String, Rect, bool)>,
    /// The dots of the 3D view.
    pub marks: Vec<Pos2>,
    /// The paper surfaces: bars, panels, sheet, cards, dialogs.
    pub surfaces: Vec<Rect>,
    /// The free part of the 3D view, if a step is open.
    pub view: Option<Rect>,
    pub step: Option<Step>,
}

/// Texts typed into fields: numbers, nothing, and what a number parser
/// may stumble over.
const TYPED: [&str; 12] = ["7", "0", "", "nan", "-0", "1e400", "2,5", "-12.5", "inf", "999999999", "0.0000001", "abc"];

/// Names typed into a name field: an empty one, blanks, one longer than a
/// name may be, letters beyond ASCII. None holds what the check for bad
/// numbers looks for, such as "inf": the program shows a name as typed,
/// not in quotes, and a plane may be called that.
const NAMES: [&str; 5] =
    ["", "   ", "Glider", "Ünïcødé dart ✈", "A name much longer than any name field shows at once"];

/// The next action of the random player.
pub fn draw(dice: &mut Dice, seen: &Seen) -> Action {
    let device = match (seen.touch, dice.chance(0.8)) {
        (true, true) | (false, false) => Device::Finger,
        _ => Device::Mouse,
    };
    let weights = [
        34.0, // press a control
        22.0, // a gesture on the 3D view
        5.0,  // a gesture anywhere, also beside the window
        5.0,  // on a paper surface
        10.0, // keys
        3.0,  // typed text
        8.0,  // time
        4.0,  // the window
        3.0,  // undo and redo
        4.0,  // rest
        2.0,  // a slider to its ends
    ];
    match dice.weighted(&weights) {
        0 => press_control(dice, seen, device),
        1 => on_view(dice, seen, device),
        2 => {
            let at = [dice.between(-40.0, seen.window.x + 40.0), dice.between(-40.0, seen.window.y + 40.0)];
            Action::Point(Place::Window(at), gesture(dice, device, seen.window))
        }
        3 => match dice.pick(&seen.surfaces) {
            Some(rect) => {
                let at = [dice.between(rect.left(), rect.right()), dice.between(rect.top(), rect.bottom())];
                Action::Point(Place::Window(at), gesture(dice, device, seen.window))
            }
            None => Action::Wait(0.0),
        },
        4 => key(dice),
        5 if seen.controls.iter().any(|(name, ..)| name.ends_with("-field")) && dice.chance(0.8) => {
            Action::Name { text: (*dice.pick(&NAMES).expect("some")).to_owned() }
        }
        5 => {
            let fields: Vec<&String> =
                seen.controls.iter().map(|(name, ..)| name).filter(|name| name.ends_with("-number")).collect();
            match dice.pick(&fields) {
                Some(field) => {
                    let text =
                        if dice.chance(0.1) { "8".repeat(300) } else { (*dice.pick(&TYPED).expect("some")).to_owned() };
                    Action::Type { field: (*field).clone(), text }
                }
                None => key(dice),
            }
        }
        6 => match dice.weighted(&[4.0, 3.0, 1.0, 1.0]) {
            0 => Action::Wait(0.0),
            1 => Action::Wait(0.5),
            2 => Action::Wait(10.0),
            _ => Action::Pause(dice.between(0.2, 120.0)),
        },
        7 => match dice.weighted(&[4.0, 1.0, 1.0, 1.0]) {
            0 => Action::Resize(dice.pick(&WINDOWS).expect("some").size),
            1 => Action::Scale(*dice.pick(&[1.0, 1.5, 2.0, 3.0]).expect("some")),
            2 => Action::Focus(dice.chance(0.5)),
            _ => Action::PointerLeaves,
        },
        8 => Action::UndoRedo,
        9 => Action::Rest,
        _ => {
            let control = dice.pick(&seen.controls);
            match control {
                Some((name, rect, _)) => {
                    let toward = if dice.chance(0.5) { 1.0 } else { -1.0 };
                    let by = [toward * (rect.width() + dice.between(0.0, 200.0)), dice.between(-10.0, 10.0)];
                    let start = dice.between(0.0, 1.0);
                    let drag =
                        Drag { device, by, frames: 6, held: Held::Nothing, middle: Middle::Nothing, cancelled: false };
                    Action::Point(Place::Control { name: name.clone(), at: [start, 0.5] }, Gesture::Drag(drag))
                }
                None => Action::Wait(0.0),
            }
        }
    }
}

/// A press of a control of the last frame, the disabled ones too. The step
/// control and the menu are pressed less often than the rest, so a run
/// stays on a screen long enough to get deep into it. The button of the
/// moves, "Tuck, reverse", and the entries of its list are pressed more
/// often: the list shows only once the button opens it, and tucks and
/// reverse folds are rare otherwise (D89). So is
/// the switch "Paper bends" of the throw screen (D73): one control among
/// many there, it would leave most throws stiff.
fn press_control(dice: &mut Dice, seen: &Seen, device: Device) -> Action {
    let weight = |name: &str, enabled: bool| {
        let shell = name.starts_with("step-") || name.starts_with("menu-") || name == "app-menu";
        let rare = name == "fold-move" || name.starts_with("move-choice-") || name == "throw-bends";
        let base = if shell {
            0.3
        } else if rare {
            3.0
        } else {
            1.0
        };
        if enabled { base } else { base * 0.2 }
    };
    let weights: Vec<f32> = seen.controls.iter().map(|(name, _, enabled)| weight(name, *enabled)).collect();
    if weights.is_empty() {
        return Action::Wait(0.0);
    }
    let (name, ..) = &seen.controls[dice.weighted(&weights)];
    let at = if dice.chance(0.8) { [0.5, 0.5] } else { [dice.between(-0.2, 1.2), dice.between(-0.2, 1.2)] };
    let gesture = match dice.weighted(&[10.0, 1.0, 1.0, 1.0]) {
        0 => Gesture::Click(device),
        1 => Gesture::DoubleClick(device),
        2 => Gesture::LongPress(device, dice.between(0.3, 1.5)),
        _ => gesture(dice, device, seen.window),
    };
    Action::Point(Place::Control { name: name.clone(), at }, gesture)
}

/// A gesture on the 3D view: often from a dot of the paper to another,
/// which is how a fold line is drawn; also on its edges, on the paper
/// between dots, and anywhere in the view.
fn on_view(dice: &mut Dice, seen: &Seen, device: Device) -> Action {
    let Some(view) = seen.view else {
        let at = [dice.between(0.0, seen.window.x), dice.between(0.0, seen.window.y)];
        return Action::Point(Place::Window(at), gesture(dice, device, seen.window));
    };
    let anywhere =
        |dice: &mut Dice| Pos2::new(dice.between(view.left(), view.right()), dice.between(view.top(), view.bottom()));
    let near = |dice: &mut Dice, at: Pos2| at + Vec2::new(dice.between(-6.0, 6.0), dice.between(-6.0, 6.0));
    let mark = |dice: &mut Dice| dice.pick(&seen.marks).copied();
    let from = match (dice.weighted(&[5.0, 2.0, 2.0]), mark(dice), mark(dice)) {
        (0, Some(a), _) => near(dice, a),
        (1, Some(a), Some(b)) => a.lerp(b, dice.unit()),
        _ => anywhere(dice),
    };
    let gesture = if dice.chance(0.5) {
        // A fold line from a dot to a dot, or past the edge of the view.
        let to = match mark(dice) {
            Some(to) if dice.chance(0.8) => near(dice, to),
            _ => Pos2::new(dice.between(-20.0, seen.window.x + 20.0), dice.between(-20.0, seen.window.y + 20.0)),
        };
        Gesture::Drag(drag(dice, device, to - from))
    } else {
        gesture(dice, device, seen.window)
    };
    Action::Point(Place::Window([from.x, from.y]), gesture)
}

/// Any gesture, with sizes for a window of `window` points.
fn gesture(dice: &mut Dice, device: Device, window: Vec2) -> Gesture {
    match dice.weighted(&[5.0, 1.0, 1.0, 5.0, 1.0, 1.0, 1.0, 1.0]) {
        0 => Gesture::Click(device),
        1 => Gesture::DoubleClick(device),
        2 => Gesture::LongPress(device, dice.between(0.3, 2.0)),
        3 => {
            let by = Vec2::new(dice.between(-window.x, window.x), dice.between(-window.y, window.y)) * 0.5;
            Gesture::Drag(drag(dice, device, by))
        }
        4 => Gesture::RightClick,
        5 => Gesture::Wheel(dice.between(-400.0, 400.0)),
        6 => Gesture::Pinch { from: dice.between(20.0, 300.0), to: dice.between(20.0, 300.0) },
        _ => Gesture::Zoom(dice.between(0.5, 2.0)),
    }
}

fn drag(dice: &mut Dice, device: Device, by: Vec2) -> Drag {
    let middle = match dice.weighted(&[6.0, 1.0, 1.0, 1.0]) {
        0 => Middle::Nothing,
        1 if device == Device::Finger => Middle::SecondFinger,
        1 | 2 => Middle::Time(dice.between(0.2, 3.0)),
        _ => Middle::Escape,
    };
    Drag {
        device,
        by: [by.x, by.y],
        frames: *dice.pick(&[2, 6, 12, 30]).expect("some"),
        // One draw, as when this was Alt alone, so that older seeds play
        // as before up to the drags that now hold Shift.
        held: match dice.unit() {
            share if share < 0.10 => Held::Alt,
            share if share < 0.15 => Held::Shift,
            _ => Held::Nothing,
        },
        middle,
        cancelled: dice.chance(0.1),
    }
}

/// Keys a player presses, and the shortcuts of undo and redo.
fn key(dice: &mut Dice) -> Action {
    const KEYS: [Key; 11] = [
        Key::Space,
        Key::Enter,
        Key::Escape,
        Key::Tab,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::Z,
        Key::Y,
        Key::Backspace,
    ];
    let key = *dice.pick(&KEYS).expect("some");
    if dice.chance(0.15) {
        return Action::HoldKey(key, dice.between(0.1, 2.5));
    }
    let held = match (key, dice.weighted(&[6.0, 2.0, 1.0, 1.0])) {
        (Key::Z | Key::Y, 0 | 1) => Held::Command,
        (Key::Z, 2) => Held::CommandShift,
        (Key::Tab, 2) => Held::Shift,
        (_, 3) => Held::Alt,
        _ => Held::Nothing,
    };
    let repeats = if dice.chance(0.15) { dice.between(1.0, 12.0) as u8 } else { 0 };
    Action::Key { key, held, repeats }
}

/// Prints an action as the Rust expression that makes it, to paste into a
/// regression test.
pub struct Code<'a>(pub &'a Action);

impl fmt::Display for Code<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Action::Point(place, gesture) => {
                let place = match place {
                    Place::Control { name, at } => format!("control({name:?}, {})", pair(*at)),
                    Place::Window(at) => format!("Place::Window({})", pair(*at)),
                };
                write!(f, "Action::Point({place}, {})", gesture_code(gesture))
            }
            Action::Key { key, held, repeats } => {
                write!(f, "Action::Key {{ key: Key::{key:?}, held: Held::{held:?}, repeats: {repeats} }}")
            }
            Action::HoldKey(key, seconds) => write!(f, "Action::HoldKey(Key::{key:?}, {})", number(*seconds)),
            Action::Name { text } => write!(f, "Action::Name {{ text: {text:?}.into() }}"),
            Action::Type { field, text } => {
                write!(f, "Action::Type {{ field: {field:?}.into(), text: {text:?}.into() }}")
            }
            Action::Wait(seconds) => write!(f, "Action::Wait({})", number(*seconds)),
            Action::Pause(seconds) => write!(f, "Action::Pause({})", number(*seconds)),
            Action::Resize(size) => write!(f, "Action::Resize({})", pair(*size)),
            Action::Scale(scale) => write!(f, "Action::Scale({})", number(*scale)),
            Action::Focus(focused) => write!(f, "Action::Focus({focused})"),
            Action::PointerLeaves => f.write_str("Action::PointerLeaves"),
            Action::UndoRedo => f.write_str("Action::UndoRedo"),
            Action::Rest => f.write_str("Action::Rest"),
        }
    }
}

fn gesture_code(gesture: &Gesture) -> String {
    match gesture {
        Gesture::Click(device) => format!("Gesture::Click(Device::{device:?})"),
        Gesture::DoubleClick(device) => format!("Gesture::DoubleClick(Device::{device:?})"),
        Gesture::LongPress(device, seconds) => format!("Gesture::LongPress(Device::{device:?}, {})", number(*seconds)),
        Gesture::Drag(Drag { device, by, frames, held, middle, cancelled }) => {
            let middle = match middle {
                Middle::Time(seconds) => format!("Middle::Time({})", number(*seconds)),
                other => format!("Middle::{other:?}"),
            };
            format!(
                "Gesture::Drag(Drag {{ device: Device::{device:?}, by: {}, frames: {frames}, held: Held::{held:?}, middle: {middle}, cancelled: {cancelled} }})",
                pair(*by)
            )
        }
        Gesture::RightClick => "Gesture::RightClick".to_owned(),
        Gesture::Wheel(points) => format!("Gesture::Wheel({})", number(*points)),
        Gesture::Pinch { from, to } => format!("Gesture::Pinch {{ from: {}, to: {} }}", number(*from), number(*to)),
        Gesture::Zoom(factor) => format!("Gesture::Zoom({})", number(*factor)),
    }
}

/// A number as Rust source that reads back as the same number.
fn number(value: f32) -> String {
    format!("{value:?}")
}

fn pair([x, y]: [f32; 2]) -> String {
    format!("[{}, {}]", number(x), number(y))
}

/// [`Place::Control`] in fewer words, for the printed tests.
pub fn control(name: &str, at: [f32; 2]) -> Place {
    Place::Control { name: name.to_owned(), at }
}
