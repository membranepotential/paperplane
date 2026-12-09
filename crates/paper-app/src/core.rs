//! The core of the program: application state and one function per frame.
//!
//! It knows no window, no browser and no clock. A shell (the winit window,
//! the headless runner) gives it each frame's input and draws what it
//! returns. Everything except opening a window can therefore be tested.

use std::time::Duration;

use egui::epaint::MarginF32;
use egui::{Id, Pos2, Rect, Sense, Ui, Vec2, ViewportId};
use paper_fold::PlaneGeometry;
use paper_render::{Camera, Exaggeration, OverlayLine, PlacedPlane, Scene, UiFrame, ViewRect};

use crate::fold_stage::{self, FoldTab};
use crate::plane::{FlightReady, Origin, Source};
use crate::screen::{Areas, PanelAreas, ScreenFrame, ScreenOutput, ViewInput};
use crate::state::{App, FoldView, ScreenMut, Stage, Step};
use crate::throw_stage::{self, ThrowTab};
use crate::ui::layout::{Form, Layout, Panels, Sheet};
use crate::ui::registry::{self, Registry, TestId};
use crate::ui::text;
use crate::ui::theme::{self, Metrics};
use crate::ui::widgets::{self, Icon, Tab};
use crate::view::{self, Bounds, Framing, ViewOffset};

/// How many times thicker than real the paper is drawn, so its edges show.
const EXAGGERATION: f64 = 4.0;

/// The input of one frame.
#[derive(Debug, Clone)]
pub struct FrameInput {
    /// Pointer, touch, key and wheel events in points, and the safe-area
    /// insets if they changed. The core sets the screen size itself.
    pub raw: egui::RawInput,
    /// The drawing surface in physical pixels.
    pub size: [u32; 2],
    /// Physical pixels per point: the device pixel ratio.
    pub scale: f32,
    /// Seconds since the last frame.
    pub dt: f64,
    /// True if the platform says the main pointer is a finger. The core also
    /// switches to touch sizes once it has seen a touch.
    pub touch: bool,
}

/// What to draw for one frame.
pub struct FrameOutput<'a> {
    pub camera: Camera,
    pub view_rect: ViewRect,
    pub plane: Option<PlacedPlane<'a>>,
    pub overlay: Vec<OverlayLine>,
    pub ui: UiFrame,
    /// Cursor, links, text to copy: for the shell to carry out.
    pub platform: egui::PlatformOutput,
    /// When the next frame is due without new input. `Duration::MAX` if
    /// nothing moves.
    pub repaint_after: Duration,
}

impl std::fmt::Debug for FrameOutput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameOutput")
            .field("camera", &self.camera)
            .field("view_rect", &self.view_rect)
            .field("repaint_after", &self.repaint_after)
            .finish_non_exhaustive()
    }
}

impl FrameOutput<'_> {
    pub fn scene(&self) -> Scene<'_> {
        Scene { camera: self.camera, plane: self.plane, overlay: &self.overlay }
    }
}

/// The program without its window.
#[derive(Debug)]
pub struct Core {
    ctx: egui::Context,
    app: App,
    shell: Shell,
    controls: Registry,
    layout: Option<Layout>,
}

/// State of the shell's own controls.
#[derive(Debug, Clone)]
struct Shell {
    sheet_open: bool,
    /// The player's view changes since `view_step` opened.
    view: ViewOffset,
    view_step: Step,
    safe: MarginF32,
}

/// What the interface pass leaves for the scene.
struct Pass {
    camera: Camera,
    view_rect: ViewRect,
    overlay: Vec<OverlayLine>,
}

impl Default for Core {
    fn default() -> Self {
        Core::new(App::default())
    }
}

impl Core {
    pub fn new(app: App) -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let shell =
            Shell { sheet_open: false, view: ViewOffset::default(), view_step: app.step(), safe: MarginF32::ZERO };
        Core { ctx, app, shell, controls: Registry::default(), layout: None }
    }

    /// The egui context, for a shell that translates platform events.
    pub fn egui_ctx(&self) -> &egui::Context {
        &self.ctx
    }

    pub fn app(&self) -> &App {
        &self.app
    }

    pub fn app_mut(&mut self) -> &mut App {
        &mut self.app
    }

    pub fn step(&self) -> Step {
        self.app.step()
    }

    /// The controls drawn in the last frame, by test name.
    pub fn controls(&self) -> &Registry {
        &self.controls
    }

    /// The layout of the last frame.
    pub fn layout(&self) -> Option<&Layout> {
        self.layout.as_ref()
    }

    pub fn sheet_open(&self) -> bool {
        self.shell.sheet_open
    }

    /// Opens or closes the pull-up sheet of the narrow layout.
    pub fn set_sheet_open(&mut self, open: bool) {
        self.shell.sheet_open = open;
    }

    /// Runs one frame.
    pub fn frame(&mut self, input: FrameInput) -> FrameOutput<'_> {
        let FrameInput { mut raw, size, scale, dt, touch } = input;
        let points = Vec2::new(size[0].max(1) as f32, size[1].max(1) as f32) / scale;
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, points));
        raw.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        if let Some(safe) = raw.safe_area_insets {
            self.shell.safe = safe.0;
        }

        let ctx = self.ctx.clone();
        let mut pass = None;
        let output = ctx.run_pass(raw, |ctx| pass = Some(self.interface(ctx, dt, touch)));
        self.controls = registry::take(&ctx);
        let Pass { camera, view_rect, overlay } = pass.expect("egui runs the pass at least once");

        let repaint_after =
            output.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |viewport| viewport.repaint_delay);
        let ui = UiFrame {
            primitives: ctx.tessellate(output.shapes, output.pixels_per_point),
            textures_delta: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        };
        let step = self.app.step();
        let plane = shown_plane(&self.app).map(|geometry| PlacedPlane {
            geometry,
            pose: view::pose(step),
            exaggeration: Exaggeration::new(EXAGGERATION).unwrap_or(Exaggeration::NONE),
        });
        FrameOutput { camera, view_rect, plane, overlay, ui, platform: output.platform_output, repaint_after }
    }

    /// The interface of one frame; also turns the camera.
    fn interface(&mut self, ctx: &egui::Context, dt: f64, touch: bool) -> Pass {
        registry::begin(ctx);
        let metrics = Metrics::new(touch || ctx.input(|input| input.has_touch_screen()));
        widgets::set_metrics(ctx, metrics);
        let sheet_open = ctx.animate_bool_with_time(Id::unique("sheet"), self.shell.sheet_open, theme::SHEET_ANIMATION);
        let layout = Layout::new(ctx.content_rect(), self.shell.safe, metrics, sheet_open);
        self.layout = Some(layout);

        ctx.root_ui(|ui| {
            let step = self.app.step();
            if step != self.shell.view_step {
                self.shell.view = ViewOffset::default();
                self.shell.view_step = step;
            }
            let framing = self.framing(&layout);
            // Added first, so every panel and bar above it takes the pointer
            // before the view does.
            let response = ui.interact(layout.view, Id::unique("view"), Sense::click_and_drag());
            registry::record(ui, TestId::new("view"), &response, true);
            let view = ViewInput {
                response,
                camera: self.shell.view.camera(&framing),
                view_rect: view_rect(&layout),
                screen: layout.screen,
            };

            self.top_bar(ui, &layout);
            widgets::bar(ui, "bottom-bar", layout.bottom_bar);
            let output = self.screen(ui, &layout, &view, dt);
            if !output.claims_pointer {
                self.navigate(ui, &view.response, &framing, layout.view);
            }
            Pass { camera: self.shell.view.camera(&framing), view_rect: view.view_rect, overlay: output.overlay }
        })
    }

    fn framing(&self, layout: &Layout) -> Framing {
        let step = self.app.step();
        let bounds = shown_plane(&self.app).and_then(|geometry| Bounds::of(geometry, view::pose(step)));
        Framing::new(step, bounds, f64::from(layout.view.width() / layout.view.height().max(1.0)))
    }

    fn top_bar(&mut self, ui: &mut Ui, layout: &Layout) {
        widgets::bar(ui, "top-bar", layout.top_bar);
        if layout.form == Form::Wide {
            let title = Rect::from_x_y_ranges(
                (layout.top_bar.left() + theme::SPACE_4)..=(layout.steps.left() - theme::SPACE_2),
                layout.steps.y_range(),
            );
            widgets::row(ui, "title", title, |ui| widgets::panel_title(ui, text::APP_NAME));
        }
        let blocked = self.app.plane.flight_ready().err().map(text::throw_blocked);
        if let Some(step) = widgets::step_control(ui, layout.steps, self.app.step(), blocked.as_deref()) {
            // The control offers Throw only for a plane that flies.
            let _ = self.app.go_to(step);
        }
        widgets::row(ui, "menu", layout.menu, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let source = self.app.plane.source().clone();
                let response = match layout.form {
                    Form::Wide => widgets::menu_button(
                        ui,
                        TestId::new("plane-menu"),
                        Some(text::source_name(&source)),
                        Icon::ChevronDown,
                        text::PLANE_MENU,
                    ),
                    Form::Narrow => widgets::menu_button(ui, TestId::new("plane-menu"), None, Icon::Menu, text::MENU),
                };
                egui::Popup::menu(&response).width(theme::MENU_WIDTH).show(|ui| {
                    for choice in Origin::all() {
                        let id = TestId::prefixed("plane", &choice.name());
                        let checked = source == Source::Menu(choice);
                        if widgets::menu_item(ui, id, text::origin_name(choice), checked).clicked() {
                            self.app.start_plane(choice);
                            ui.close();
                        }
                    }
                });
            });
        });
    }

    fn screen(&mut self, ui: &mut Ui, layout: &Layout, view: &ViewInput, dt: f64) -> ScreenOutput {
        let sheet = match layout.panels {
            Panels::Sheet(sheet) => Some(sheet),
            Panels::Sides { .. } => None,
        };
        let open = &mut self.shell.sheet_open;
        match self.app.screen_mut() {
            ScreenMut::Fold { view: fold_view, state, plane } => {
                if let Some(sheet) = sheet {
                    sheet_chrome(ui, &sheet, &mut state.tab, open);
                }
                let frame = ScreenFrame { areas: areas::<FoldTab>(layout, state.tab), view, dt };
                fold_stage::show(ui, &frame, fold_view, state, plane)
            }
            ScreenMut::Throw { stage, state } => {
                if let Some(sheet) = sheet {
                    sheet_chrome(ui, &sheet, &mut state.tab, open);
                }
                let frame = ScreenFrame { areas: areas::<ThrowTab>(layout, state.tab), view, dt };
                throw_stage::show(ui, &frame, stage, state)
            }
        }
    }

    /// Camera moves from the pointer on the 3D view: one finger or the
    /// mouse turns, two fingers move and zoom, the wheel zooms.
    fn navigate(&mut self, ui: &Ui, response: &egui::Response, framing: &Framing, view: Rect) {
        let offset = &mut self.shell.view;
        let pinch = ui.ctx().multi_touch().filter(|touch| touch.num_touches >= 2);
        match pinch {
            Some(touch) if response.is_pointer_button_down_on() || response.dragged() => {
                offset.zoom(1.0 / f64::from(touch.zoom_delta));
                let moved = touch.translation_delta;
                offset.pan(framing, [f64::from(moved.x), f64::from(moved.y)], f64::from(view.height()));
            }
            Some(_) => {}
            None => {
                if response.dragged() {
                    let drag = response.drag_delta();
                    offset.turn(framing, [f64::from(drag.x), f64::from(drag.y)]);
                }
                if response.hovered() {
                    let (scroll, zoom) = ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
                    offset.scroll(f64::from(scroll));
                    offset.zoom(1.0 / f64::from(zoom));
                }
            }
        }
    }
}

/// The plane the current step shows: the flat packet while folding, the
/// shaped plane after. A plane that cannot be shaped shows flat.
fn shown_plane(app: &App) -> Option<&PlaneGeometry> {
    match app.stage() {
        Stage::Fold(FoldView::Flat) => fold_stage::shown_flat(&app.fold, &app.plane),
        Stage::Fold(FoldView::Shaped) => app.plane.flight_ready().ok().map(FlightReady::geometry).or(app.plane.flat()),
        Stage::Throw(throw) => Some(throw.plane().geometry()),
    }
}

fn view_rect(layout: &Layout) -> ViewRect {
    let size = layout.screen.size();
    let to_fraction = |p: Pos2| glam::DVec2::new(f64::from(p.x / size.x), f64::from(p.y / size.y));
    let min = to_fraction(layout.view.min).clamp(glam::DVec2::ZERO, glam::DVec2::ONE);
    let max = to_fraction(layout.view.max).clamp(glam::DVec2::ZERO, glam::DVec2::ONE);
    ViewRect::new(min, max).unwrap_or(ViewRect::FULL)
}

fn areas<T: Tab>(layout: &Layout, tab: T) -> Areas<T> {
    let panels = match layout.panels {
        Panels::Sides { left, right } => PanelAreas::Sides { left, right },
        Panels::Sheet(sheet) => PanelAreas::Sheet { tab, body: sheet.body },
    };
    Areas { panels, tool_row: layout.tool_row, hint: layout.hint }
}

/// The pull-up sheet's paper, grip and tabs. A tap on the grip or a tab
/// opens it; a drag on the grip opens or closes it; a tap on the open tab
/// closes it.
fn sheet_chrome<T: Tab>(ui: &mut Ui, sheet: &Sheet, tab: &mut T, open: &mut bool) {
    widgets::bar(ui, "sheet", sheet.rect);
    let grip = widgets::grip(ui, TestId::new("sheet-grip"), sheet.grip, text::SHEET_GRIP);
    if grip.clicked() {
        *open = !*open;
    }
    // Decided while the finger moves: after the release egui forgets the drag.
    if grip.dragged() {
        let moved = ui.input(|input| Some(input.pointer.latest_pos()? - input.pointer.press_origin()?));
        match moved {
            Some(moved) if moved.y < -theme::SHEET_DRAG_THRESHOLD => *open = true,
            Some(moved) if moved.y > theme::SHEET_DRAG_THRESHOLD => *open = false,
            _ => {}
        }
    }
    if let Some(clicked) = widgets::tabs(ui, sheet.tabs, *tab) {
        *open = !(*open && clicked == *tab);
        *tab = clicked;
    }
    if sheet.body.is_some() {
        registry::record_rect(ui, TestId::new("sheet-body"), sheet.rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_rect_is_the_free_part_of_the_screen() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 500.0));
        let layout = Layout::new(screen, MarginF32::ZERO, Metrics::new(false), 0.0);
        let rect = view_rect(&layout);
        assert!((rect.min().x - f64::from(layout.view.left() / 1000.0)).abs() < 1e-6);
        assert!((rect.max().y - f64::from(layout.view.bottom() / 500.0)).abs() < 1e-6);
    }
}
