//! The core of the program: application state and one function per frame.
//!
//! It knows no window, no browser and no clock. A shell (the winit window,
//! the headless runner) gives it each frame's input and draws what it
//! returns. Everything except opening a window can therefore be tested.
//!
//! The core is also the shell's side of the contract in `screen`: it lays
//! the window out, draws the top bar and the sheet, calls the open screen,
//! and turns what the screen returns into a scene for the renderer.

use std::time::Duration;

use egui::{Id, Pos2, Rect, Sense, Ui, Vec2, ViewportId};
use paper_geom::DVec3;
use paper_render::{Camera, OverlayLine, RgbaImage, Scene, UiFrame, ViewRect};

use crate::fold_stage::{self, FoldTab};
use crate::gallery;
use crate::pictures::{PictureJob, Pictures};
use crate::plane::Origin;
use crate::screen::{
    Areas, CameraRequest, GalleryFrame, MAX_DT, PanelAreas, Placed, Pointer, Projection, Request, SceneContent,
    SceneLine, ScreenFrame, ScreenOutput, ViewInput,
};
use crate::state::{App, ScreenMut, Stage, Step};
use crate::throw_stage::{self, ThrowTab};
use crate::ui::dump::{self, ShownText};
use crate::ui::layout::{Form, Layout, Panels, Pull, Sheet};
use crate::ui::registry::{self, Registry, TestId};
use crate::ui::theme::{self, Metrics};
use crate::ui::widgets::{self, Icon, Tab};
use crate::ui::{pen, text};
use crate::view::{self, Framing, ViewOffset};

/// The camera behind the gallery, and of the first frame of every screen:
/// from the throw line down the hall.
const HALL_CAMERA: Camera =
    Camera { eye: DVec3::new(-2.0, 1.6, 0.0), target: DVec3::new(6.0, 1.2, 0.0), fov_y: view::FIELD_OF_VIEW };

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
    /// Seconds since the last frame. The screens see at most `screen::MAX_DT`.
    pub dt: f64,
    /// True if the platform says the main pointer is a finger. The core also
    /// switches to touch sizes once it has seen a touch.
    pub touch: bool,
}

/// What to draw for one frame.
pub struct FrameOutput {
    pub scene: SceneFrame,
    pub ui: UiFrame,
    /// Cursor, links, text to copy: for the shell to carry out.
    pub platform: egui::PlatformOutput,
    /// When the next frame is due without new input. `Duration::MAX` if
    /// nothing moves.
    pub repaint_after: Duration,
    /// Pictures the gallery asked for in this frame. The shell renders each
    /// and answers with [`Core::picture_ready`] or [`Core::picture_failed`].
    pub picture_jobs: Vec<PictureJob>,
}

impl std::fmt::Debug for FrameOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameOutput")
            .field("scene", &self.scene)
            .field("repaint_after", &self.repaint_after)
            .field("picture_jobs", &self.picture_jobs)
            .finish_non_exhaustive()
    }
}

/// The 3D part of a frame.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneFrame {
    pub camera: Camera,
    /// Where the camera's picture is fitted, in the whole surface.
    pub view_rect: ViewRect,
    pub paper: Option<Placed>,
    pub lines: Vec<OverlayLine>,
}

impl SceneFrame {
    pub fn scene(&self) -> Scene<'_> {
        Scene { camera: self.camera, plane: self.paper.as_ref().map(Placed::for_renderer), overlay: &self.lines }
    }
}

/// The program without its window.
#[derive(Debug)]
pub struct Core {
    ctx: egui::Context,
    app: App,
    shell: Shell,
    pictures: Pictures,
    controls: Registry,
    layout: Option<Layout>,
    /// The text of the last frame, if a test asked for it.
    texts: Option<Vec<ShownText>>,
}

/// State of the shell's own controls.
#[derive(Debug, Clone)]
struct Shell {
    sheet_open: bool,
    /// The player's changes to the orbit camera since `view_of` opened.
    view: ViewOffset,
    view_of: Option<Step>,
    /// The camera of the last frame: the picture the player sees and aims at.
    camera: Camera,
}

impl Core {
    pub fn new(app: App) -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let shell = Shell { sheet_open: false, view: ViewOffset::default(), view_of: app.step(), camera: HALL_CAMERA };
        Core {
            ctx,
            app,
            shell,
            pictures: Pictures::default(),
            controls: Registry::default(),
            layout: None,
            texts: None,
        }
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

    /// The step that is open. `None` in the gallery.
    pub fn step(&self) -> Option<Step> {
        self.app.step()
    }

    /// The camera of the last frame that showed a step.
    pub fn camera(&self) -> Camera {
        self.shell.camera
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

    /// Opens or closes the sheet of the narrow layout.
    pub fn set_sheet_open(&mut self, open: bool) {
        self.shell.sheet_open = open;
    }

    /// Keeps the text of every frame from now on, for [`Core::texts`].
    pub fn record_texts(&mut self) {
        self.texts.get_or_insert_default();
    }

    /// Every piece of text the last frame drew. Empty unless
    /// [`Core::record_texts`] was called before that frame.
    pub fn texts(&self) -> &[ShownText] {
        self.texts.as_deref().unwrap_or_default()
    }

    /// Stores the picture a shell rendered for a job of
    /// [`FrameOutput::picture_jobs`].
    pub fn picture_ready(&mut self, origin: Origin, image: &RgbaImage) {
        self.pictures.ready(&self.ctx, origin, image);
        self.ctx.request_repaint();
    }

    /// Notes that the shell cannot render the picture of `origin`.
    pub fn picture_failed(&mut self, origin: Origin) {
        self.pictures.failed(origin);
        self.ctx.request_repaint();
    }

    /// Runs one frame.
    pub fn frame(&mut self, input: FrameInput) -> FrameOutput {
        let FrameInput { mut raw, size, scale, dt, touch } = input;
        let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        // In points the window is its pixels divided by the pixel ratio: the
        // one place where pixels become points for the layout.
        let points = Vec2::new(size[0].max(1) as f32, size[1].max(1) as f32) / scale;
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, points));
        raw.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let dt = if dt.is_finite() { dt.clamp(0.0, MAX_DT) } else { 0.0 };

        let ctx = self.ctx.clone();
        let mut scene = None;
        let output = ctx.run_pass(raw, |ctx| scene = Some(self.interface(ctx, dt, touch)));
        self.controls = registry::take(&ctx);
        if let Some(texts) = &mut self.texts {
            *texts = dump::texts(&output.shapes);
        }

        let repaint_after =
            output.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |viewport| viewport.repaint_delay);
        let ui = UiFrame {
            primitives: ctx.tessellate(output.shapes, output.pixels_per_point),
            textures_delta: output.textures_delta,
            pixels_per_point: output.pixels_per_point,
        };
        FrameOutput {
            scene: scene.expect("egui runs the pass at least once"),
            ui,
            platform: output.platform_output,
            repaint_after,
            picture_jobs: self.pictures.take_jobs(),
        }
    }

    /// The interface of one frame, and the scene behind it.
    fn interface(&mut self, ctx: &egui::Context, dt: f64, touch: bool) -> SceneFrame {
        registry::begin(ctx);
        let metrics = Metrics::new(touch || ctx.input(|input| input.has_touch_screen()));
        widgets::set_metrics(ctx, metrics);
        self.pictures.begin(ctx.pixels_per_point());
        let sheet_open = ctx.animate_bool_with_time(Id::unique("sheet"), self.shell.sheet_open, theme::SHEET_ANIMATION);
        // Egui holds the insets; the layout places everything in the whole
        // window and keeps content out of them itself.
        let (screen, safe) = ctx.input(|input| (input.viewport_rect(), input.safe_area_insets().0));
        let layout = Layout::new(screen, safe, metrics, sheet_open, slot_buttons(&self.app));
        self.layout = Some(layout);

        ctx.root_ui(|ui| match self.app.stage() {
            Stage::Gallery => self.gallery(ui, &layout, dt),
            _ => self.step_screen(ui, &layout, dt),
        })
    }

    /// The gallery covers the view, so the hall behind it stays empty.
    fn gallery(&mut self, ui: &mut Ui, layout: &Layout, dt: f64) -> SceneFrame {
        let below_top_bar = Rect::from_min_max(layout.top_bar.left_bottom(), layout.screen.max);
        widgets::bar(ui, "gallery", below_top_bar);
        let from_bar = self.top_bar(ui, layout);
        if let ScreenMut::Gallery { state, current } = self.app.screen_mut() {
            let frame = GalleryFrame { area: layout.content, pictures: &self.pictures, dt };
            let output = gallery::show(ui, &frame, state, current);
            if output.animating {
                ui.ctx().request_repaint();
            }
            if let Some(origin) = output.open {
                self.app.open_plane(origin);
                ui.ctx().request_repaint();
            } else if let Some(request) = from_bar {
                self.change_screen(ui.ctx(), request);
            }
        }
        SceneFrame { camera: HALL_CAMERA, view_rect: ViewRect::FULL, paper: None, lines: Vec::new() }
    }

    /// One of the three steps: the 3D view with the screen's panels around it.
    fn step_screen(&mut self, ui: &mut Ui, layout: &Layout, dt: f64) -> SceneFrame {
        if self.app.step() != self.shell.view_of {
            self.shell.view = ViewOffset::default();
            self.shell.view_of = self.app.step();
        }
        let pixels_per_point = ui.ctx().pixels_per_point();
        let view_rect = view_rect(layout);
        // Added first, so every panel and bar above it takes the pointer
        // before the view does.
        let response = ui.interact(layout.view, Id::unique("view"), Sense::click_and_drag());
        registry::record(ui, TestId::new("view"), &response, true);
        let view = ViewInput {
            response,
            rect: layout.view,
            projection: Projection { camera: self.shell.camera, view_rect, screen: layout.screen },
            pixels_per_point,
        };

        let from_bar = self.top_bar(ui, layout);
        widgets::bar(ui, "bottom-bar", layout.bottom_bar);
        let ScreenOutput { scene, camera, pointer, animating, request } = self.screen(ui, layout, &view, dt);

        let camera = match camera {
            CameraRequest::Orbit(orbit) => {
                let framing = orbit.framing(f64::from(layout.view.width() / layout.view.height().max(1.0)));
                if pointer == Pointer::Camera {
                    navigate(&mut self.shell.view, ui, &view.response, &framing, layout.view);
                }
                self.shell.view.camera(&framing)
            }
            CameraRequest::Set(camera) => camera,
        };
        self.shell.camera = camera;
        let projection = Projection { camera, ..view.projection };
        paint_on_view(ui, layout.view, &projection, &scene);

        if animating {
            ui.ctx().request_repaint();
        }
        // The screen has drawn this frame as what it was; the next frame
        // shows the new one.
        if let Some(request) = from_bar.or(request) {
            self.change_screen(ui.ctx(), request);
        }
        let lines = overlay_lines(&scene.lines, &projection, pixels_per_point);
        SceneFrame { camera, view_rect, paper: scene.paper, lines }
    }

    fn change_screen(&mut self, ctx: &egui::Context, request: Request) {
        match request {
            // The step control and the screens offer Throw only for a plane
            // that flies; if one asks anyway, the step stays.
            Request::GoTo(step) => {
                let _ = self.app.go_to(step);
            }
            Request::OpenGallery => self.app.open_gallery(),
        }
        ctx.request_repaint();
    }

    /// Draws the top bar. Returns the screen the player chose in it.
    fn top_bar(&self, ui: &mut Ui, layout: &Layout) -> Option<Request> {
        widgets::bar(ui, "top-bar", layout.top_bar);
        if layout.form == Form::Wide {
            let title = Rect::from_x_y_ranges(
                (layout.top_bar.left() + theme::SPACE_4)..=(layout.steps.left() - theme::SPACE_2),
                layout.steps.y_range(),
            );
            widgets::row(ui, "title", title, |ui| widgets::panel_title(ui, text::APP_NAME));
        }
        let blocked = self.app.plane.flight_ready().err().map(text::throw_blocked);
        let step = widgets::step_control(ui, layout.steps, self.app.step(), blocked.as_deref());
        // The gallery is where planes are chosen, so it needs no way to itself.
        if matches!(self.app.stage(), Stage::Gallery) {
            return step.map(Request::GoTo);
        }
        let name = text::source_name(self.app.plane.source());
        let opened = widgets::row(ui, "menu", layout.menu, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let id = TestId::new("plane-menu");
                match layout.form {
                    Form::Wide => widgets::menu_button(ui, id, Some(&name), Icon::ChevronDown, text::GALLERY),
                    Form::Narrow => widgets::menu_button(ui, id, None, Icon::Menu, text::GALLERY),
                }
                .clicked()
            })
            .inner
        });
        if opened { Some(Request::OpenGallery) } else { step.map(Request::GoTo) }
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
            #[cfg(test)]
            ScreenMut::Probe(probe) => {
                if let Some(sheet) = sheet {
                    sheet_chrome(ui, &sheet, &mut probe.tab, open);
                }
                let frame = ScreenFrame { areas: areas::<crate::probe::ProbeTab>(layout, probe.tab), view, dt };
                probe.show(ui, &frame)
            }
            ScreenMut::Gallery { .. } => unreachable!("the gallery has its own frame"),
        }
    }
}

/// How many buttons the open screen puts into the top bar.
fn slot_buttons(app: &App) -> usize {
    match app.stage() {
        Stage::Gallery => 0,
        Stage::Fold(_) => fold_stage::TOP_BAR_BUTTONS,
        Stage::Throw(_) => throw_stage::TOP_BAR_BUTTONS,
        #[cfg(test)]
        Stage::Probe(_) => crate::probe::TOP_BAR_BUTTONS,
    }
}

/// Camera moves from the pointer on the 3D view: one finger or the mouse
/// turns, two fingers move and zoom, the wheel zooms.
fn navigate(offset: &mut ViewOffset, ui: &Ui, response: &egui::Response, framing: &Framing, view: Rect) {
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

/// The part of the surface the camera frames its object in, as fractions of
/// the surface. `layout.screen` is the whole surface, so this rectangle, the
/// layout and [`Projection::to_screen`] agree with the rendered picture.
fn view_rect(layout: &Layout) -> ViewRect {
    let size = layout.screen.size();
    let to_fraction = |p: Pos2| {
        let at = p - layout.screen.min;
        glam::DVec2::new(f64::from(at.x / size.x), f64::from(at.y / size.y))
    };
    let min = to_fraction(layout.view.min).clamp(glam::DVec2::ZERO, glam::DVec2::ONE);
    let max = to_fraction(layout.view.max).clamp(glam::DVec2::ZERO, glam::DVec2::ONE);
    ViewRect::new(min, max).unwrap_or(ViewRect::FULL)
}

/// The ghost and the marks of a scene, painted over the picture where the
/// frame's camera shows their world points. The renderer has no pass for
/// them yet, so they are flat drawings on top of the scene.
fn paint_on_view(ui: &Ui, view: Rect, projection: &Projection, scene: &SceneContent) {
    let painter = ui.painter().with_clip_rect(view);
    if let Some(ghost) = &scene.ghost {
        for polygon in &ghost.polygons {
            // A piece that reaches behind the camera has no outline on screen.
            let corners: Option<Vec<Pos2>> = polygon.iter().map(|&corner| projection.to_screen(corner)).collect();
            if let Some(corners) = corners.filter(|corners| corners.len() >= 3) {
                widgets::paint_ghost(&painter, corners, ghost.tone);
            }
        }
    }
    for mark in &scene.marks {
        if let Some(at) = projection.to_screen(mark.at) {
            widgets::paint_mark(&painter, at, mark.kind);
        }
    }
}

/// A screen's lines as the renderer draws them: in the theme's colours, the
/// width in pixels, and a dashed pen cut into its dashes as the frame's
/// camera sees the line.
fn overlay_lines(lines: &[SceneLine], projection: &Projection, pixels_per_point: f32) -> Vec<OverlayLine> {
    let mut overlay = Vec::with_capacity(lines.len());
    for line in lines {
        let colour = theme::scene_colour(line.pen.colour());
        let width = f64::from(line.pen.width() * pixels_per_point);
        let on_screen = projection.to_screen(line.from).zip(projection.to_screen(line.to));
        // A line that reaches behind the camera has no length on screen: solid.
        let pieces = match on_screen {
            Some((from, to)) => pen::dashes(from.distance(to), line.pen.pattern()),
            None => vec![(0.0, 1.0)],
        };
        overlay.extend(pieces.into_iter().map(|(start, end)| OverlayLine {
            from: line.from.lerp(line.to, f64::from(start)),
            to: line.from.lerp(line.to, f64::from(end)),
            colour,
            width,
        }));
    }
    overlay
}

fn areas<T: Tab>(layout: &Layout, tab: T) -> Areas<T> {
    let panels = match layout.panels {
        Panels::Sides { left, right } => PanelAreas::Sides { left, right },
        Panels::Sheet(sheet) => PanelAreas::Sheet { tab, body: sheet.body },
    };
    Areas { panels, tool_row: layout.tool_row, hint: layout.hint, top_bar: layout.slot }
}

/// The sheet's paper, grip and tabs. A tap on the grip or a tab opens it; a
/// drag on the grip opens or closes it; a tap on the open tab closes it.
fn sheet_chrome<T: Tab>(ui: &mut Ui, sheet: &Sheet, tab: &mut T, open: &mut bool) {
    widgets::bar(ui, "sheet", sheet.rect);
    let grip = widgets::grip(ui, TestId::new("sheet-grip"), sheet.grip, text::SHEET_GRIP);
    if grip.clicked() {
        *open = !*open;
    }
    // Decided while the finger moves: after the release egui forgets the drag.
    if grip.dragged() {
        let moved = ui.input(|input| Some(input.pointer.latest_pos()? - input.pointer.press_origin()?));
        // Toward the side the sheet grows to opens it.
        let toward_open = moved.map(|moved| match sheet.pull {
            Pull::Up => -moved.y,
            Pull::Down => moved.y,
        });
        match toward_open {
            Some(moved) if moved > theme::SHEET_DRAG_THRESHOLD => *open = true,
            Some(moved) if moved < -theme::SHEET_DRAG_THRESHOLD => *open = false,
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
mod tests;
