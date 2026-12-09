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
//! | `screen` | `"gallery"`, `"fold"`, `"shape"` or `"throw"` |
//! | `step` | `"fold"`, `"shape"` or `"throw"`; `null` in the gallery |
//! | `layout` | `"wide"` or `"narrow"` |
//! | `sheetOpen` | whether the sheet of the narrow layout is open |
//! | `frames` | how many frames the program has drawn |
//! | `camera` | `{ eye: [x, y, z], target: [x, y, z] }` of the last step frame, in metres |
//! | `controls` | test name to `{ x, y, width, height, enabled }` in CSS pixels |
//!
//! `index.html` adds `rect(name)`, which returns one entry of `controls`.

use egui::epaint::MarginF32;
use js_sys::{Object, Reflect};
use paper_render::{BackendChoice, Gpu};
use wasm_bindgen::{JsCast, JsValue};

use crate::core::Core;
use crate::ui::layout::Form;

/// The id of the canvas in `index.html`.
const CANVAS_ID: &str = "paperplane";
/// The element that shows "Loading" and fatal errors.
const STATUS_ID: &str = "status";
/// The element whose padding is the safe-area insets.
const SAFE_AREA_ID: &str = "safe-area";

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
    let search = window().and_then(|window| window.location().search().ok()).unwrap_or_default();
    let backend = web_sys::UrlSearchParams::new_with_str(&search).ok().and_then(|params| params.get("backend"));
    match backend.as_deref() {
        Some("webgpu") => BackendChoice::WebGpu,
        Some("webgl2") => BackendChoice::WebGl2,
        _ => BackendChoice::Auto,
    }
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

/// Fills `window.paperplane` after a frame.
pub fn publish(core: &Core, gpu: &Gpu) {
    let Some(target) = window().and_then(|window| Reflect::get(&window, &"paperplane".into()).ok()) else { return };
    if !target.is_object() {
        return;
    }
    let backend = match gpu.adapter_info().backend {
        wgpu::Backend::BrowserWebGpu => "webgpu",
        wgpu::Backend::Gl => "webgl2",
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
    let layout = match core.layout().map(|layout| layout.form) {
        Some(Form::Narrow) => "narrow",
        Some(Form::Wide) | None => "wide",
    };
    let step = core.step().map(|step| step.name());
    let triple = |v: paper_geom::DVec3| JsValue::from(js_sys::Array::of3(&v.x.into(), &v.y.into(), &v.z.into()));
    let camera = Object::new();
    set(&camera, "eye", triple(core.camera().eye));
    set(&camera, "target", triple(core.camera().target));
    set(&target, "backend", backend.into());
    set(&target, "screen", step.unwrap_or("gallery").into());
    set(&target, "step", step.map_or(JsValue::NULL, JsValue::from));
    set(&target, "camera", camera.into());
    set(&target, "layout", layout.into());
    set(&target, "sheetOpen", core.sheet_open().into());
    let frames = Reflect::get(&target, &"frames".into()).ok().and_then(|frames| frames.as_f64()).unwrap_or(0.0);
    set(&target, "frames", (frames + 1.0).into());
    set(&target, "controls", controls.into());
    if !Reflect::get(&target, &"ready".into()).is_ok_and(|ready| ready.is_truthy()) {
        set(&target, "ready", true.into());
        set_status(None);
    }
}

fn set(object: &JsValue, key: &str, value: JsValue) {
    // Setting a property of a plain object cannot fail.
    let _ = Reflect::set(object, &key.into(), &value);
}
