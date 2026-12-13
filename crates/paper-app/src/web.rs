//! What only the browser has: the canvas of `index.html`, the page's URL,
//! the safe-area insets, the status message, and the test interface.
//!
//! The test interface is the object `window.paperplane`, which `index.html`
//! creates and this module fills after every frame:
//!
//! | Field | Value |
//! |---|---|
//! | `ready` | `true` once the first frame is drawn |
//! | `backend` | `"webgpu"` or `"webgl2"` |
//! | `adapter` | the graphics adapter's name, such as `"NVIDIA GeForce GTX 1650"`; `""` if the browser does not tell |
//! | `software` | whether the adapter draws on the processor (SwiftShader, llvmpipe, a fallback adapter) |
//! | `softwareWarning` | whether the warning about a software renderer shows |
//! | `frameTime` | the mean time of the program's own draw over the last 30 frames, in milliseconds |
//! | `frameTimes` | those 30 times, oldest first |
//! | `screen` | `"gallery"`, `"fold"`, `"shape"` or `"throw"` |
//! | `step` | `"fold"`, `"shape"` or `"throw"`; `null` in the gallery |
//! | `layout` | `"wide"` or `"narrow"` |
//! | `sheetOpen` | whether the sheet of the narrow layout is open |
//! | `frames` | how many frames the program has drawn |
//! | `frameCauses` | who asked for each of the last 20 frames, oldest first, such as `"412: CursorMoved, next"` (`frames.rs`) |
//! | `wakes` | how often the browser has woken the program's event loop; set at each wake, not after a frame |
//! | `wakeAfter` | milliseconds after the last frame at which the program draws again by itself; `0` for at once, `null` if it sleeps until the next input |
//! | `camera` | `{ eye: [x, y, z], target: [x, y, z] }` of the last step frame, in metres |
//! | `controls` | test name to `{ x, y, width, height, enabled }` in CSS pixels |
//! | `marks` | the dots on the view, `{ x, y, kind }` in CSS pixels, `kind` `"landmark"` or `"snap-target"` |
//! | `throw` | in the Throw step: `{ phase, flight, paper, release, series }`, see [`throw_told`]; else `null` |
//! | `planeName` | the plane's name as the top bar shows it, such as `"Long glider, changed"` |
//! | `savedPlanes` | the names of the saved planes, in the order of the shelf |
//! | `savingNotice` | the sentence of the notice strip about saving, or `null` |
//!
//! `index.html` adds `rect(name)`, which returns one entry of `controls`.
//! The program adds `loseDevice()`, which destroys the GPU device at once,
//! outside a frame, as a driver reset does ([`offer_lose_device`]). The
//! program then connects anew by itself. It adds `sessionLog()`, which
//! returns the session journal of the tab as the text the download holds
//! ([`offer_session_log`]), or `null` if no journal is kept.

use std::cell::Cell;
use std::collections::VecDeque;
use std::time::Duration;

use egui::epaint::MarginF32;
use js_sys::{Object, Reflect};
use paper_render::BackendChoice;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use crate::core::Core;
use crate::graphics::{self, Api};
use crate::journal::{PaperName, ReleaseName};
use crate::ui::layout::Form;

/// The id of the canvas in `index.html`.
const CANVAS_ID: &str = "paperplane";
/// The element that shows "Loading" and fatal errors.
const STATUS_ID: &str = "status";
/// The element whose padding is the safe-area insets.
const SAFE_AREA_ID: &str = "safe-area";

thread_local! {
    /// How often the event loop woke.
    static WAKES: Cell<u64> = const { Cell::new(0) };
}

fn window() -> Option<web_sys::Window> {
    web_sys::window()
}

pub fn canvas() -> Option<web_sys::HtmlCanvasElement> {
    window()?.document()?.get_element_by_id(CANVAS_ID)?.dyn_into().ok()
}

/// Canvas pixels per CSS pixel, once the canvas has a size on the page.
pub fn canvas_pixels_per_point() -> Option<f32> {
    let canvas = canvas()?;
    (canvas.client_width() > 0).then(|| canvas.width() as f32 / canvas.client_width() as f32)
}

/// The graphics API the page asks for with `?backend=webgpu` or
/// `?backend=webgl2`. Tests use it to reach a browser's WebGPU shader
/// compiler even where it runs only on a CPU fallback adapter.
pub fn backend_choice() -> BackendChoice {
    match url_parameter("backend").as_deref() {
        Some("webgpu") => BackendChoice::WebGpu,
        Some("webgl2") => BackendChoice::WebGl2,
        _ => BackendChoice::Auto,
    }
}

/// The value of the parameter `name` of the page's URL, such as `full`
/// for `?journal=full`.
pub fn url_parameter(name: &str) -> Option<String> {
    let search = window().and_then(|window| window.location().search().ok()).unwrap_or_default();
    web_sys::UrlSearchParams::new_with_str(&search).ok().and_then(|params| params.get(name))
}

/// True if the main pointer is a finger, as on phones and tablets.
pub fn coarse_pointer() -> bool {
    window()
        .and_then(|window| window.match_media("(pointer: coarse)").ok().flatten())
        .is_some_and(|query| query.matches())
}

/// The safe-area insets in CSS pixels: the padding of the hidden element
/// `#safe-area`, which `index.html` sets to CSS's `env(safe-area-inset-*)`.
/// A browser reports a used padding as a length in pixels, whatever it was
/// written as; a custom property could come back as the unresolved text
/// `env(...)`. Anything that is not such a length counts as no inset.
pub fn safe_area() -> MarginF32 {
    let style = window().and_then(|window| {
        let probe = window.document()?.get_element_by_id(SAFE_AREA_ID)?;
        window.get_computed_style(&probe).ok().flatten()
    });
    let inset = |side: &str| {
        style
            .as_ref()
            .and_then(|style| style.get_property_value(&format!("padding-{side}")).ok())
            .and_then(|value| pixels(&value))
            .unwrap_or(0.0)
    };
    MarginF32 { left: inset("left"), right: inset("right"), top: inset("top"), bottom: inset("bottom") }
}

/// The number of a CSS length in pixels, such as `47px`.
fn pixels(value: &str) -> Option<f32> {
    let number = value.trim().strip_suffix("px")?.parse::<f32>().ok()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}

/// Shows `message` in the page instead of the canvas, or hides the status
/// line if `None`.
pub fn set_status(message: Option<&str>) {
    let Some(status) = window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id(STATUS_ID)) else {
        return;
    };
    match message {
        Some(message) => {
            status.set_text_content(Some(message));
            let _ = status.remove_attribute("hidden");
        }
        None => {
            let _ = status.set_attribute("hidden", "");
        }
    }
}

/// Counts a wake of the event loop and publishes the count at once: an
/// event loop that spins draws no frame that would publish it.
pub fn count_wake() {
    let wakes = WAKES.get() + 1;
    WAKES.set(wakes);
    if let Some(target) = window().and_then(|window| Reflect::get(&window, &"paperplane".into()).ok()) {
        set(&target, "wakes", (wakes as f64).into());
    }
}

/// Puts `loseDevice()` into the test interface: it calls `lose`.
pub fn offer_lose_device(lose: impl Fn() + 'static) {
    let Some(target) = window().and_then(|window| Reflect::get(&window, &"paperplane".into()).ok()) else { return };
    let lose = Closure::<dyn Fn()>::new(lose);
    set(&target, "loseDevice", lose.as_ref().clone());
    // The page keeps it for as long as it lives.
    lose.forget();
}

/// Puts `sessionLog()` into the test interface: the whole session of
/// `journal`, as [`crate::journal::browser::download`] hands it over.
pub fn offer_session_log(journal: crate::journal::Journal) {
    let Some(target) = window().and_then(|window| Reflect::get(&window, &"paperplane".into()).ok()) else { return };
    let whole = Closure::<dyn Fn() -> JsValue>::new(move || {
        journal.flush();
        journal.whole().map_or(JsValue::NULL, |text| text.into())
    });
    set(&target, "sessionLog", whole.as_ref().clone());
    // The page keeps it for as long as it lives.
    whole.forget();
}

/// Watches the WebGL context of `window`'s canvas. A browser loses it with
/// a driver reset, or when too many pages use the GPU, and offers it back
/// only to a page that asked to keep it. `lost` tells the window, which
/// lets go of the GPU, draws nothing, and says that it reconnects; when the
/// context is back, `restored` tells it to connect anew. WebGPU says the
/// same through its device (`device.lost`), which the renderer reports as
/// a lost device.
pub fn watch_webgl_context(window: &winit::window::Window, lost: impl Fn() + 'static, restored: impl Fn() + 'static) {
    use winit::platform::web::WindowExtWebSys;
    let Some(canvas) = window.canvas() else { return };
    let lost = Closure::<dyn Fn(web_sys::Event)>::new(move |event: web_sys::Event| {
        // Without this the browser does not offer the context back.
        event.prevent_default();
        lost();
    });
    let back = Closure::<dyn Fn()>::new(restored);
    let _ = canvas.add_event_listener_with_callback("webglcontextlost", lost.as_ref().unchecked_ref());
    let _ = canvas.add_event_listener_with_callback("webglcontextrestored", back.as_ref().unchecked_ref());
    // The canvas lives as long as the page.
    lost.forget();
    back.forget();
}

/// The name of the browser's WebGPU adapter from its `GPUAdapterInfo`,
/// which wgpu passes on only in part: Chromium fills in only the vendor and
/// the architecture. Empty if the browser offers no WebGPU adapter.
pub async fn webgpu_adapter_name() -> String {
    let get = |object: &JsValue, key: &str| Reflect::get(object, &key.into()).ok().filter(|v| !v.is_undefined());
    let text = |object: &JsValue, key: &str| get(object, key).and_then(|value| value.as_string()).unwrap_or_default();
    let Some(gpu) = window().and_then(|window| get(&window, "navigator")).and_then(|navigator| get(&navigator, "gpu"))
    else {
        return String::new();
    };
    // The same options as the renderer's request, so the same adapter.
    let options = Object::new();
    set(&options, "powerPreference", "high-performance".into());
    let request = get(&gpu, "requestAdapter")
        .and_then(|request| request.dyn_into::<js_sys::Function>().ok())
        .and_then(|request| request.call1(&gpu, &options).ok())
        .and_then(|promise| promise.dyn_into::<js_sys::Promise>().ok());
    let Some(request) = request else { return String::new() };
    let Some(info) = wasm_bindgen_futures::JsFuture::from(request).await.ok().and_then(|adapter| get(&adapter, "info"))
    else {
        return String::new();
    };
    graphics::webgpu_name(&text(&info, "vendor"), &text(&info, "architecture"), &text(&info, "description"))
}

/// How long the program's own draw took over the last frames: the core's
/// frame, the renderer's commands, and handing them to the browser. The
/// GPU's work runs after that and is not in it.
#[derive(Debug, Default)]
pub struct DrawTimes {
    recent: VecDeque<Duration>,
}

impl DrawTimes {
    /// How many frames the mean covers.
    const KEPT: usize = 30;

    pub fn add(&mut self, time: Duration) {
        if self.recent.len() == Self::KEPT {
            self.recent.pop_front();
        }
        self.recent.push_back(time);
    }

    /// The mean in milliseconds.
    fn mean(&self) -> Option<f64> {
        let total: Duration = self.recent.iter().sum();
        (!self.recent.is_empty()).then(|| total.as_secs_f64() * 1000.0 / self.recent.len() as f64)
    }

    /// Each time in milliseconds, oldest first. A frame that did work once
    /// stands out here, such as the first frame of the gallery, which
    /// folds every plane.
    fn each(&self) -> impl Iterator<Item = f64> + '_ {
        self.recent.iter().map(|time| time.as_secs_f64() * 1000.0)
    }
}

/// Fills `window.paperplane` after a frame.
pub fn publish(core: &Core, draw_times: &DrawTimes, frames: &crate::frames::Frames, then: crate::frames::Then) {
    let Some(target) = window().and_then(|window| Reflect::get(&window, &"paperplane".into()).ok()) else { return };
    if !target.is_object() {
        return;
    }
    let graphics = core.graphics();
    let backend = match graphics.map(|graphics| graphics.api) {
        Some(Api::WebGpu) => "webgpu",
        Some(Api::WebGl2) => "webgl2",
        _ => "other",
    };
    let controls = Object::new();
    for (name, control) in core.controls().iter() {
        let rect = control.rect;
        let entry = Object::new();
        set(&entry, "x", rect.left().into());
        set(&entry, "y", rect.top().into());
        set(&entry, "width", rect.width().into());
        set(&entry, "height", rect.height().into());
        set(&entry, "enabled", control.enabled.into());
        set(&controls, name.as_str(), entry.into());
    }
    let marks: js_sys::Array = core
        .controls()
        .marks()
        .iter()
        .map(|&(at, kind)| {
            let entry = Object::new();
            set(&entry, "x", at.x.into());
            set(&entry, "y", at.y.into());
            let kind = match kind {
                crate::screen::MarkKind::Landmark => "landmark",
                crate::screen::MarkKind::SnapTarget => "snap-target",
            };
            set(&entry, "kind", kind.into());
            JsValue::from(entry)
        })
        .collect();
    let layout = match (core.too_small(), core.layout().map(|layout| layout.form)) {
        (Some(_), _) => "too-small",
        (None, Some(Form::Narrow)) => "narrow",
        (None, Some(Form::Wide) | None) => "wide",
    };
    let step = core.step().map(|step| step.name());
    let triple = |v: paper_geom::DVec3| JsValue::from(js_sys::Array::of3(&v.x.into(), &v.y.into(), &v.z.into()));
    let camera = Object::new();
    set(&camera, "eye", triple(core.camera().eye));
    set(&camera, "target", triple(core.camera().target));
    set(&target, "backend", backend.into());
    set(&target, "adapter", graphics.map_or("", |graphics| graphics.adapter.as_str()).into());
    set(&target, "software", graphics.is_some_and(|graphics| graphics.software).into());
    set(&target, "frameTime", draw_times.mean().map_or(JsValue::NULL, JsValue::from));
    let times: js_sys::Array = draw_times.each().map(JsValue::from).collect();
    set(&target, "frameTimes", times.into());
    set(&target, "softwareWarning", core.software_warning().into());
    set(&target, "screen", step.unwrap_or("gallery").into());
    set(&target, "step", step.map_or(JsValue::NULL, JsValue::from));
    set(&target, "camera", camera.into());
    set(&target, "layout", layout.into());
    set(&target, "sheetOpen", core.sheet_open().into());
    set(&target, "frames", (frames.count() as f64).into());
    let causes: js_sys::Array = frames.lines().map(JsValue::from).collect();
    set(&target, "frameCauses", causes.into());
    // When the program draws again by itself: at once, after a time, never.
    let wake_after = match (then.draw_now, then.wake_after) {
        (true, _) => JsValue::from(0.0),
        (false, Some(after)) => JsValue::from(after.as_secs_f64() * 1000.0),
        (false, None) => JsValue::NULL,
    };
    set(&target, "wakeAfter", wake_after);
    set(&target, "throw", throw_told(core));
    set(&target, "controls", controls.into());
    set(&target, "marks", marks.into());
    set(&target, "planeName", core.app().plane_name().into());
    let saved: js_sys::Array =
        core.app().library().planes().iter().map(|saved| JsValue::from(saved.plane.name.as_str())).collect();
    set(&target, "savedPlanes", saved.into());
    set(&target, "savingNotice", core.saving_notice().map_or(JsValue::NULL, JsValue::from));
    if !Reflect::get(&target, &"ready".into()).is_ok_and(|ready| ready.is_truthy()) {
        set(&target, "ready", true.into());
        set_status(None);
    }
}

/// What the throw screen is doing (`ThrowStage::told`): its phase, the
/// landed flight as the card tells it, the paper and the shape the plane
/// left the hand in, and how far a series has come. `null` on every other
/// screen. The paper and the shape have the names the session journal
/// writes.
fn throw_told(core: &Core) -> JsValue {
    let crate::state::Stage::Throw(stage) = core.app().stage() else { return JsValue::NULL };
    let Some(told) = stage.told() else { return JsValue::NULL };
    let entry = Object::new();
    set(&entry, "phase", told.phase.name().into());
    let flight = told.flight.map_or(JsValue::NULL, |flight| {
        let entry = Object::new();
        set(&entry, "distance", flight.distance.into());
        set(&entry, "seconds", flight.seconds.into());
        set(&entry, "sentence", flight.sentence.as_str().into());
        set(&entry, "speed", flight.speed.into());
        let degrees = |angle: Option<paper_geom::Angle>| angle.map_or(JsValue::NULL, |angle| angle.degrees().into());
        set(&entry, "bent", degrees(flight.bent.map(|bent| bent.largest())));
        set(&entry, "atFold", degrees(flight.bent.and_then(|bent| bent.at_fold())));
        set(&entry, "betweenFolds", degrees(flight.bent.map(|bent| bent.between_folds())));
        entry.into()
    });
    set(&entry, "flight", flight);
    set(&entry, "paper", told.paper.map(PaperName::from).map_or(JsValue::NULL, journal_name));
    set(&entry, "release", told.release.map(ReleaseName::from).map_or(JsValue::NULL, journal_name));
    set(&entry, "series", told.series.map_or(JsValue::NULL, |landed| (landed as f64).into()));
    entry.into()
}

/// The name the session journal writes for `value`, a unit variant such
/// as `PaperName::Bending`: one name in the log and in the test interface.
fn journal_name(value: impl serde::Serialize) -> JsValue {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => JsValue::from(name),
        _ => JsValue::NULL,
    }
}

fn set(object: &JsValue, key: &str, value: JsValue) {
    // Setting a property of a plain object cannot fail.
    let _ = Reflect::set(object, &key.into(), &value);
}
