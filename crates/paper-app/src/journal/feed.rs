//! The third layer of the journal (D64): every call from outside into the
//! core, with what it carried. One [`Feed`] per line of the input record. A
//! replay ([`super::replay`]) makes the same calls on a fresh core.
//!
//! egui's input types cannot be read back from JSON without egui's `serde`
//! feature, which would add a crate to the build for this alone, so the
//! frame's input has a form of its own here ([`FrameRecord`],
//! [`EventRecord`]), with conversions both ways that a test checks for
//! every key and every kind of event the shells send.

use egui::{Event as EguiEvent, Key, Modifiers, Pos2, Vec2};
use serde::{Deserialize, Serialize};

use super::event::{ApiName, Screen};
use super::tape::{FilesAnswer, PickedRecord, StoreAnswer};
use crate::core::FrameInput;
use crate::graphics::Graphics;
use crate::pictures::Rendered;
use crate::plane::{Origin, Plane};
use crate::state::{App, Step};
use crate::storage::text::Place;

/// One call into the core, or one answer the core got from outside.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "feed", rename_all = "snake_case")]
pub enum Feed {
    /// How the program started. The first feed of every record.
    Opening(Opening),
    /// `Core::frame`.
    Frame(FrameRecord),
    /// `Core::set_graphics`.
    Graphics { api: ApiName, adapter: String, software: bool },
    /// `Core::lighten`.
    Lighten,
    /// `Core::tell_out_of_memory`.
    OutOfMemory,
    /// `Core::gpu_replaced`.
    GpuReplaced,
    /// `Core::keep_now`.
    KeepNow,
    /// `Core::close_window`: the window's close button.
    CloseWindow,
    /// `Core::picture_ready`, for the job the last frame asked for.
    Picture { outcome: PictureOutcome },
    /// `Core::attach_storage`.
    AttachStorage { seed: u64, restore: bool, store_place: PlaceRecord, files_place: PlaceRecord },
    /// `Core::open_file`: a file dropped onto the window.
    OpenFile { picked: PickedRecord },
    /// `Core::session_log_incomplete`: the journal could not write `what`,
    /// and the player is told.
    LogIncomplete { what: String },
    /// An answer of the store, during the call before it.
    Store { answer: StoreAnswer },
    /// An answer of the plane files, during the call before it.
    Files { answer: FilesAnswer },
}

impl Feed {
    /// Whether this is a call into the core, as opposed to an answer the
    /// core got during one.
    pub fn is_call(&self) -> bool {
        !matches!(self, Feed::Store { .. } | Feed::Files { .. })
    }

    pub fn graphics(graphics: &Graphics) -> Feed {
        Feed::Graphics { api: graphics.api.into(), adapter: graphics.adapter.clone(), software: graphics.software }
    }
}

/// How the program started, as `cli::Options::start` builds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    pub start: Start,
    /// The sheet of the narrow layout was open (`--sheet`).
    #[serde(default)]
    pub sheet_open: bool,
    /// Where the session log is kept, as the menu says it.
    #[serde(default)]
    pub log: super::SessionLog,
    /// The session log is new on this machine or in this tab: the notice
    /// strip says so once.
    #[serde(default)]
    pub tell_log: bool,
    /// The menu offers "Quit Paperplane": the native window. A record
    /// written before the entry existed has none, as its program had.
    #[serde(default)]
    pub quit: bool,
}

/// The screen and the plane of the start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum Start {
    /// The gallery, with the Classic dart behind it (`App::start`).
    Gallery,
    /// A plane in a step. Throw falls back to Shape for a plane that does
    /// not fly, as the command line does.
    Plane { plane: OpeningPlane, step: Screen },
}

/// The plane of a start in a step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case")]
pub enum OpeningPlane {
    /// A plane of the gallery by its id, such as `classic_dart` or `blank_sheet`.
    Gallery { id: String },
    /// A fold program file: its name and its text.
    File { name: String, text: String },
}

/// Why an opening cannot be made again.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OpeningError {
    #[error("no plane of the gallery is called {0:?}")]
    NoSuchPlane(String),
    #[error("{0:?} is no step")]
    NoStep(Screen),
}

impl Opening {
    /// The opening of `Headless::new`: the Classic dart in the Fold step.
    pub fn classic_dart() -> Opening {
        let id = Origin::Preset(paper_fold::Preset::ClassicDart).id().to_owned();
        Opening {
            start: Start::Plane { plane: OpeningPlane::Gallery { id }, step: Screen::Fold },
            sheet_open: false,
            log: super::SessionLog::Off,
            tell_log: false,
            quit: false,
        }
    }

    /// The application state this opening starts with, as the command
    /// line makes it.
    pub fn app(&self) -> Result<App, OpeningError> {
        let (plane, screen) = match &self.start {
            Start::Gallery => return Ok(App::start()),
            Start::Plane { plane, step } => (plane, *step),
        };
        let step = screen.step().ok_or(OpeningError::NoStep(screen))?;
        let mut app = match plane {
            OpeningPlane::Gallery { id } => {
                App::new(Origin::from_id(id).ok_or_else(|| OpeningError::NoSuchPlane(id.clone()))?)
            }
            OpeningPlane::File { name, text } => App::with_plane(Plane::from_file(name.clone(), text)),
        };
        if app.go_to(step).is_err() {
            let _ = app.go_to(Step::Shape);
        }
        Ok(app)
    }

    /// The core this opening starts with.
    pub fn core(&self) -> Result<crate::core::Core, OpeningError> {
        let mut core = crate::core::Core::new(self.app()?);
        core.set_sheet_open(self.sheet_open);
        core.set_session_log(self.log.clone(), self.tell_log);
        if self.quit {
            core.offer_quit();
        }
        Ok(core)
    }
}

/// [`Place`] as the journal writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceRecord {
    Browser,
    Folder(String),
}

impl From<&Place> for PlaceRecord {
    fn from(place: &Place) -> PlaceRecord {
        match place {
            Place::Browser => PlaceRecord::Browser,
            Place::Folder(folder) => PlaceRecord::Folder(folder.clone()),
        }
    }
}

impl From<PlaceRecord> for Place {
    fn from(place: PlaceRecord) -> Place {
        match place {
            PlaceRecord::Browser => Place::Browser,
            PlaceRecord::Folder(folder) => Place::Folder(folder),
        }
    }
}

/// What became of a picture of the gallery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum PictureOutcome {
    /// Rendered into this texture of the renderer.
    Texture {
        managed: bool,
        id: u64,
    },
    OutOfMemory {
        message: String,
    },
    Lost {
        destroyed: bool,
        message: String,
    },
    Rejected {
        message: String,
    },
}

impl From<&Rendered> for PictureOutcome {
    fn from(rendered: &Rendered) -> PictureOutcome {
        use paper_render::RenderError;
        match rendered {
            Ok(egui::TextureId::Managed(id)) => PictureOutcome::Texture { managed: true, id: *id },
            Ok(egui::TextureId::User(id)) => PictureOutcome::Texture { managed: false, id: *id },
            Err(RenderError::OutOfMemory(message)) => PictureOutcome::OutOfMemory { message: message.clone() },
            Err(RenderError::DeviceLost { reason, message }) => PictureOutcome::Lost {
                destroyed: *reason == wgpu::DeviceLostReason::Destroyed,
                message: message.clone(),
            },
            Err(RenderError::Rejected(message)) => PictureOutcome::Rejected { message: message.clone() },
        }
    }
}

impl From<PictureOutcome> for Rendered {
    fn from(outcome: PictureOutcome) -> Rendered {
        use paper_render::RenderError;
        match outcome {
            PictureOutcome::Texture { managed: true, id } => Ok(egui::TextureId::Managed(id)),
            PictureOutcome::Texture { managed: false, id } => Ok(egui::TextureId::User(id)),
            PictureOutcome::OutOfMemory { message } => Err(RenderError::OutOfMemory(message)),
            PictureOutcome::Lost { destroyed, message } => Err(RenderError::DeviceLost {
                reason: if destroyed { wgpu::DeviceLostReason::Destroyed } else { wgpu::DeviceLostReason::Unknown },
                message,
            }),
            PictureOutcome::Rejected { message } => Err(RenderError::Rejected(message)),
        }
    }
}

/// The input of one frame: [`FrameInput`] with the parts of egui's
/// `RawInput` that the shells set and the core does not overwrite.
/// `screen_rect` and the pixels per point follow from `size` and `scale`
/// (`Core::frame` sets them); the window passes dropped files to
/// `Core::open_file`, not through egui.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameRecord {
    /// The drawing surface in physical pixels.
    pub size: [u32; 2],
    pub scale: f32,
    /// Seconds since the last frame, as the shell measured them.
    pub dt: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub touch: bool,
    /// egui's clock, in seconds.
    pub time: Option<f64>,
    pub predicted_dt: f32,
    pub focused: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<EventRecord>,
    /// Left, right, top, bottom, in points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_area: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_texture_side: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_theme: Option<ThemeRecord>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl FrameRecord {
    pub fn of(input: &FrameInput) -> FrameRecord {
        let raw = &input.raw;
        FrameRecord {
            size: input.size,
            scale: input.scale,
            dt: input.dt,
            touch: input.touch,
            time: raw.time,
            predicted_dt: raw.predicted_dt,
            focused: raw.focused,
            events: raw.events.iter().map(EventRecord::of).collect(),
            safe_area: raw.safe_area_insets.map(|insets| {
                let margin = insets.0;
                [margin.left, margin.right, margin.top, margin.bottom]
            }),
            max_texture_side: raw.max_texture_side,
            system_theme: raw.system_theme.map(ThemeRecord::of),
        }
    }

    /// The frame's input again. Events the shells never send come back as
    /// nothing; [`EventRecord::Unrecorded`] says which.
    pub fn input(&self) -> FrameInput {
        let raw = egui::RawInput {
            time: self.time,
            predicted_dt: self.predicted_dt,
            focused: self.focused,
            events: self.events.iter().filter_map(EventRecord::event).collect(),
            safe_area_insets: self.safe_area.map(|[left, right, top, bottom]| {
                egui::SafeAreaInsets(egui::epaint::MarginF32 { left, right, top, bottom })
            }),
            max_texture_side: self.max_texture_side,
            system_theme: self.system_theme.map(ThemeRecord::theme),
            ..Default::default()
        };
        FrameInput { raw, size: self.size, scale: self.scale, dt: self.dt, touch: self.touch }
    }
}

/// egui's light or dark theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeRecord {
    Dark,
    Light,
}

impl ThemeRecord {
    fn of(theme: egui::Theme) -> ThemeRecord {
        match theme {
            egui::Theme::Dark => ThemeRecord::Dark,
            egui::Theme::Light => ThemeRecord::Light,
        }
    }

    fn theme(self) -> egui::Theme {
        match self {
            ThemeRecord::Dark => egui::Theme::Dark,
            ThemeRecord::Light => egui::Theme::Light,
        }
    }
}

/// One input event of egui. Keys by egui's own names (`Key::name`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventRecord {
    Copy,
    Cut,
    Paste(String),
    Text(String),
    Key {
        key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        physical: Option<String>,
        pressed: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        repeat: bool,
        #[serde(default, skip_serializing_if = "ModifiersRecord::is_none")]
        modifiers: ModifiersRecord,
    },
    Modifiers(ModifiersRecord),
    PointerMoved([f32; 2]),
    MouseMoved([f32; 2]),
    PointerButton {
        pos: [f32; 2],
        button: ButtonRecord,
        pressed: bool,
        #[serde(default, skip_serializing_if = "ModifiersRecord::is_none")]
        modifiers: ModifiersRecord,
    },
    PointerGone,
    Zoom(f32),
    Rotate(f32),
    ImeCommit(String),
    ImePreedit {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<[usize; 2]>,
    },
    ImeDeleteSurrounding {
        before: usize,
        after: usize,
    },
    Touch {
        device: u64,
        id: u64,
        phase: PhaseRecord,
        pos: [f32; 2],
        #[serde(default, skip_serializing_if = "Option::is_none")]
        force: Option<f32>,
    },
    MouseWheel {
        unit: WheelUnitRecord,
        delta: [f32; 2],
        phase: PhaseRecord,
        source: WheelSourceRecord,
        #[serde(default, skip_serializing_if = "ModifiersRecord::is_none")]
        modifiers: ModifiersRecord,
    },
    MiddleClickPaste {
        pos: [f32; 2],
        text: String,
    },
    WindowFocused(bool),
    /// An event no shell of ours sends, by its kind: an image pasted, an
    /// accessibility request, an IME event egui no longer uses. A replay
    /// leaves it out and says so.
    Unrecorded {
        kind: String,
    },
}

fn pos(at: Pos2) -> [f32; 2] {
    [at.x, at.y]
}

fn vec(by: Vec2) -> [f32; 2] {
    [by.x, by.y]
}

impl EventRecord {
    pub fn of(event: &EguiEvent) -> EventRecord {
        let unrecorded = |kind: &str| EventRecord::Unrecorded { kind: kind.to_owned() };
        match event {
            EguiEvent::Copy => EventRecord::Copy,
            EguiEvent::Cut => EventRecord::Cut,
            EguiEvent::Paste(text) => EventRecord::Paste(text.clone()),
            EguiEvent::PasteImage(_) => unrecorded("paste_image"),
            EguiEvent::MiddleClickPaste { pos: at, text } => {
                EventRecord::MiddleClickPaste { pos: pos(*at), text: text.clone() }
            }
            EguiEvent::Text(text) => EventRecord::Text(text.clone()),
            EguiEvent::Key { key, physical_key, pressed, repeat, modifiers } => EventRecord::Key {
                key: key.name().to_owned(),
                physical: physical_key.map(|key| key.name().to_owned()),
                pressed: *pressed,
                repeat: *repeat,
                modifiers: ModifiersRecord::of(*modifiers),
            },
            EguiEvent::ModifiersChanged(modifiers) => EventRecord::Modifiers(ModifiersRecord::of(*modifiers)),
            EguiEvent::PointerMoved(at) => EventRecord::PointerMoved(pos(*at)),
            EguiEvent::MouseMoved(by) => EventRecord::MouseMoved(vec(*by)),
            EguiEvent::PointerButton { pos: at, button, pressed, modifiers } => EventRecord::PointerButton {
                pos: pos(*at),
                button: ButtonRecord::of(*button),
                pressed: *pressed,
                modifiers: ModifiersRecord::of(*modifiers),
            },
            EguiEvent::PointerGone => EventRecord::PointerGone,
            EguiEvent::Zoom(factor) => EventRecord::Zoom(*factor),
            EguiEvent::Rotate(angle) => EventRecord::Rotate(*angle),
            EguiEvent::Ime(ime) => match ime {
                egui::ImeEvent::Commit(text) => EventRecord::ImeCommit(text.clone()),
                egui::ImeEvent::Preedit { text, active_range_chars } => EventRecord::ImePreedit {
                    text: text.clone(),
                    range: active_range_chars.as_ref().map(|range| [range.start, range.end]),
                },
                egui::ImeEvent::DeleteSurrounding { before_chars, after_chars } => {
                    EventRecord::ImeDeleteSurrounding { before: *before_chars, after: *after_chars }
                }
                #[allow(deprecated)]
                egui::ImeEvent::Enabled | egui::ImeEvent::Disabled => unrecorded("ime_enabled_or_disabled"),
            },
            EguiEvent::Touch { device_id, id, phase, pos: at, force } => EventRecord::Touch {
                device: device_id.0,
                id: id.0,
                phase: PhaseRecord::of(*phase),
                pos: pos(*at),
                force: *force,
            },
            EguiEvent::MouseWheel { unit, delta, phase, source, modifiers } => EventRecord::MouseWheel {
                unit: WheelUnitRecord::of(*unit),
                delta: vec(*delta),
                phase: PhaseRecord::of(*phase),
                source: WheelSourceRecord::of(*source),
                modifiers: ModifiersRecord::of(*modifiers),
            },
            EguiEvent::WindowFocused(focused) => EventRecord::WindowFocused(*focused),
            EguiEvent::AccessKitActionRequest(_) => unrecorded("accesskit_action_request"),
        }
    }

    /// The event again; `None` for [`EventRecord::Unrecorded`] and for a
    /// key name this build does not know.
    pub fn event(&self) -> Option<EguiEvent> {
        let at = |[x, y]: [f32; 2]| Pos2::new(x, y);
        let by = |[x, y]: [f32; 2]| Vec2::new(x, y);
        Some(match self {
            EventRecord::Copy => EguiEvent::Copy,
            EventRecord::Cut => EguiEvent::Cut,
            EventRecord::Paste(text) => EguiEvent::Paste(text.clone()),
            EventRecord::Text(text) => EguiEvent::Text(text.clone()),
            EventRecord::Key { key, physical, pressed, repeat, modifiers } => EguiEvent::Key {
                key: Key::from_name(key)?,
                physical_key: match physical {
                    Some(name) => Some(Key::from_name(name)?),
                    None => None,
                },
                pressed: *pressed,
                repeat: *repeat,
                modifiers: modifiers.modifiers(),
            },
            EventRecord::Modifiers(modifiers) => EguiEvent::ModifiersChanged(modifiers.modifiers()),
            EventRecord::PointerMoved(to) => EguiEvent::PointerMoved(at(*to)),
            EventRecord::MouseMoved(delta) => EguiEvent::MouseMoved(by(*delta)),
            EventRecord::PointerButton { pos: to, button, pressed, modifiers } => EguiEvent::PointerButton {
                pos: at(*to),
                button: button.button(),
                pressed: *pressed,
                modifiers: modifiers.modifiers(),
            },
            EventRecord::PointerGone => EguiEvent::PointerGone,
            EventRecord::Zoom(factor) => EguiEvent::Zoom(*factor),
            EventRecord::Rotate(angle) => EguiEvent::Rotate(*angle),
            EventRecord::ImeCommit(text) => EguiEvent::Ime(egui::ImeEvent::Commit(text.clone())),
            EventRecord::ImePreedit { text, range } => EguiEvent::Ime(egui::ImeEvent::Preedit {
                text: text.clone(),
                active_range_chars: range.map(|[start, end]| start..end),
            }),
            EventRecord::ImeDeleteSurrounding { before, after } => {
                EguiEvent::Ime(egui::ImeEvent::DeleteSurrounding { before_chars: *before, after_chars: *after })
            }
            EventRecord::Touch { device, id, phase, pos: to, force } => EguiEvent::Touch {
                device_id: egui::TouchDeviceId(*device),
                id: egui::TouchId(*id),
                phase: phase.phase(),
                pos: at(*to),
                force: *force,
            },
            EventRecord::MouseWheel { unit, delta, phase, source, modifiers } => EguiEvent::MouseWheel {
                unit: unit.unit(),
                delta: by(*delta),
                phase: phase.phase(),
                source: source.source(),
                modifiers: modifiers.modifiers(),
            },
            EventRecord::MiddleClickPaste { pos: to, text } => {
                EguiEvent::MiddleClickPaste { pos: at(*to), text: text.clone() }
            }
            EventRecord::WindowFocused(focused) => EguiEvent::WindowFocused(*focused),
            EventRecord::Unrecorded { .. } => return None,
        })
    }
}

/// The modifier keys held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ModifiersRecord {
    #[serde(default, skip_serializing_if = "is_false")]
    pub alt: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ctrl: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub shift: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub mac_cmd: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub command: bool,
}

impl ModifiersRecord {
    pub fn of(modifiers: Modifiers) -> ModifiersRecord {
        let Modifiers { alt, ctrl, shift, mac_cmd, command } = modifiers;
        ModifiersRecord { alt, ctrl, shift, mac_cmd, command }
    }

    pub fn modifiers(self) -> Modifiers {
        let ModifiersRecord { alt, ctrl, shift, mac_cmd, command } = self;
        Modifiers { alt, ctrl, shift, mac_cmd, command }
    }

    fn is_none(&self) -> bool {
        *self == ModifiersRecord::default()
    }
}

/// [`egui::PointerButton`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonRecord {
    Primary,
    Secondary,
    Middle,
    Extra1,
    Extra2,
}

impl ButtonRecord {
    fn of(button: egui::PointerButton) -> ButtonRecord {
        match button {
            egui::PointerButton::Primary => ButtonRecord::Primary,
            egui::PointerButton::Secondary => ButtonRecord::Secondary,
            egui::PointerButton::Middle => ButtonRecord::Middle,
            egui::PointerButton::Extra1 => ButtonRecord::Extra1,
            egui::PointerButton::Extra2 => ButtonRecord::Extra2,
        }
    }

    fn button(self) -> egui::PointerButton {
        match self {
            ButtonRecord::Primary => egui::PointerButton::Primary,
            ButtonRecord::Secondary => egui::PointerButton::Secondary,
            ButtonRecord::Middle => egui::PointerButton::Middle,
            ButtonRecord::Extra1 => egui::PointerButton::Extra1,
            ButtonRecord::Extra2 => egui::PointerButton::Extra2,
        }
    }
}

/// [`egui::TouchPhase`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseRecord {
    Start,
    Move,
    End,
    Cancel,
}

impl PhaseRecord {
    fn of(phase: egui::TouchPhase) -> PhaseRecord {
        match phase {
            egui::TouchPhase::Start => PhaseRecord::Start,
            egui::TouchPhase::Move => PhaseRecord::Move,
            egui::TouchPhase::End => PhaseRecord::End,
            egui::TouchPhase::Cancel => PhaseRecord::Cancel,
        }
    }

    fn phase(self) -> egui::TouchPhase {
        match self {
            PhaseRecord::Start => egui::TouchPhase::Start,
            PhaseRecord::Move => egui::TouchPhase::Move,
            PhaseRecord::End => egui::TouchPhase::End,
            PhaseRecord::Cancel => egui::TouchPhase::Cancel,
        }
    }
}

/// [`egui::MouseWheelUnit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WheelUnitRecord {
    Point,
    Line,
    Page,
}

impl WheelUnitRecord {
    fn of(unit: egui::MouseWheelUnit) -> WheelUnitRecord {
        match unit {
            egui::MouseWheelUnit::Point => WheelUnitRecord::Point,
            egui::MouseWheelUnit::Line => WheelUnitRecord::Line,
            egui::MouseWheelUnit::Page => WheelUnitRecord::Page,
        }
    }

    fn unit(self) -> egui::MouseWheelUnit {
        match self {
            WheelUnitRecord::Point => egui::MouseWheelUnit::Point,
            WheelUnitRecord::Line => egui::MouseWheelUnit::Line,
            WheelUnitRecord::Page => egui::MouseWheelUnit::Page,
        }
    }
}

/// [`egui::MouseWheelSource`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WheelSourceRecord {
    Unknown,
    Wheel,
    Trackpad,
    Momentum,
}

impl WheelSourceRecord {
    fn of(source: egui::MouseWheelSource) -> WheelSourceRecord {
        match source {
            egui::MouseWheelSource::Unknown => WheelSourceRecord::Unknown,
            egui::MouseWheelSource::Wheel => WheelSourceRecord::Wheel,
            egui::MouseWheelSource::Trackpad => WheelSourceRecord::Trackpad,
            egui::MouseWheelSource::Momentum => WheelSourceRecord::Momentum,
        }
    }

    fn source(self) -> egui::MouseWheelSource {
        match self {
            WheelSourceRecord::Unknown => egui::MouseWheelSource::Unknown,
            WheelSourceRecord::Wheel => egui::MouseWheelSource::Wheel,
            WheelSourceRecord::Trackpad => egui::MouseWheelSource::Trackpad,
            WheelSourceRecord::Momentum => egui::MouseWheelSource::Momentum,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(event: EguiEvent) {
        let record = EventRecord::of(&event);
        let text = serde_json::to_string(&record).expect("plain data");
        let back: EventRecord = serde_json::from_str(&text).expect("reads back");
        assert_eq!(back.event(), Some(event), "{text}");
    }

    #[test]
    fn every_key_reads_back_by_its_name() {
        for &key in Key::ALL {
            round_trip(EguiEvent::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::CTRL,
            });
        }
    }

    #[test]
    fn every_kind_of_event_the_shells_send_reads_back() {
        let at = Pos2::new(12.25, -0.1);
        let events = [
            EguiEvent::Copy,
            EguiEvent::Cut,
            EguiEvent::Paste("Long glider".into()),
            EguiEvent::Text("ä".into()),
            EguiEvent::ModifiersChanged(Modifiers::SHIFT),
            EguiEvent::PointerMoved(at),
            EguiEvent::MouseMoved(Vec2::new(0.3, 1e-7)),
            EguiEvent::PointerButton {
                pos: at,
                button: egui::PointerButton::Extra2,
                pressed: false,
                modifiers: Modifiers::ALT,
            },
            EguiEvent::PointerGone,
            EguiEvent::Zoom(1.0625),
            EguiEvent::Rotate(-0.5),
            EguiEvent::Ime(egui::ImeEvent::Commit("x".into())),
            EguiEvent::Ime(egui::ImeEvent::Preedit { text: "ka".into(), active_range_chars: Some(0..2) }),
            EguiEvent::Ime(egui::ImeEvent::DeleteSurrounding { before_chars: 1, after_chars: 0 }),
            EguiEvent::Touch {
                device_id: egui::TouchDeviceId(3),
                id: egui::TouchId(u64::MAX),
                phase: egui::TouchPhase::Cancel,
                pos: at,
                force: Some(0.5),
            },
            EguiEvent::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, -3.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Trackpad,
                modifiers: Modifiers::COMMAND,
            },
            EguiEvent::MiddleClickPaste { pos: at, text: "t".into() },
            EguiEvent::WindowFocused(false),
        ];
        for event in events {
            round_trip(event);
        }
    }

    #[test]
    fn floats_read_back_to_the_same_bits() {
        // `float_roundtrip`: without it serde_json may read a number one
        // step of the last bit away, and a replay would drift.
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        for _ in 0..20_000 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let wide = f64::from_bits(state);
            let narrow = f32::from_bits((state >> 32) as u32);
            if wide.is_finite() {
                let back: f64 = serde_json::from_str(&serde_json::to_string(&wide).expect("finite")).expect("reads");
                assert_eq!(back.to_bits(), wide.to_bits(), "{wide:e}");
            }
            if narrow.is_finite() {
                let text = serde_json::to_string(&narrow).expect("finite");
                let back: f32 = serde_json::from_str(&text).expect("reads");
                assert_eq!(back.to_bits(), narrow.to_bits(), "{narrow:e} written as {text}");
            }
        }
    }

    #[test]
    fn a_frame_reads_back_as_the_same_input() {
        let raw = egui::RawInput {
            time: Some(3.25),
            predicted_dt: 1.0 / 60.0,
            focused: true,
            events: vec![EguiEvent::PointerMoved(Pos2::new(1.5, 2.5))],
            safe_area_insets: Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
                left: 1.0,
                right: 2.0,
                top: 47.0,
                bottom: 34.0,
            })),
            max_texture_side: Some(8192),
            system_theme: Some(egui::Theme::Light),
            ..Default::default()
        };
        let input = FrameInput { raw, size: [1170, 2532], scale: 3.0, dt: 0.016_666, touch: true };
        let record = FrameRecord::of(&input);
        let back: FrameRecord = serde_json::from_str(&serde_json::to_string(&record).expect("plain")).expect("reads");
        assert_eq!(back, record);
        let again = back.input();
        // `RawInput` has no `PartialEq`; its debug text names every field.
        assert_eq!(format!("{:?}", again.raw), format!("{:?}", input.raw));
        assert_eq!((again.size, again.scale, again.dt, again.touch), (input.size, input.scale, input.dt, input.touch));
    }

    #[test]
    fn an_opening_names_a_plane_of_the_gallery_or_fails() {
        let dart = Opening::classic_dart().app().expect("the dart opens");
        assert_eq!(dart.step(), Some(Step::Fold));
        let gallery = Opening { start: Start::Gallery, ..Opening::classic_dart() };
        assert_eq!(gallery.app().expect("the gallery opens").step(), None);
        let unknown = Opening {
            start: Start::Plane { plane: OpeningPlane::Gallery { id: "no_plane".into() }, step: Screen::Shape },
            ..Opening::classic_dart()
        };
        assert_eq!(unknown.app().err(), Some(OpeningError::NoSuchPlane("no_plane".into())));
    }
}
