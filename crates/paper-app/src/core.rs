//! The core of the program: application state and one function per frame.
//!
//! It knows no window, no browser and no clock. A shell (the winit window,
//! the headless runner) gives it each frame's input and draws what it
//! returns. Everything except opening a window can therefore be tested.
//!
//! The core is also the shell's side of the contract in `screen`: it lays
//! the window out, draws the top bar and the sheet, calls the open screen,
//! and turns what the screen returns into a scene for the renderer.

use std::collections::HashSet;
use std::time::Duration;

use egui::{Id, Pos2, Rect, Sense, Ui, Vec2, ViewportId};
use paper_geom::DVec3;
use paper_render::{Camera, LinePattern, OverlayLine, Scene, Setting, UiFrame, ViewRect};

use crate::fold_stage::{self, FoldTab};
use crate::gallery;
use crate::graphics::Graphics;
use crate::journal::Noted;
use crate::pictures::{PictureJob, PictureWork, Pictures, Rendered};
use crate::plane::FlightReady;
use crate::screen::{
    Areas, CameraRequest, Destination, GalleryFrame, MAX_DT, OpenPlane, PanelAreas, Placed, Pointer, Projection,
    Request, SceneContent, SceneLine, ScreenFrame, ScreenOutput, ViewInput, WORK_SPOT,
};
use crate::state::{App, FoldView, ScreenMut, Stage, Step};
use crate::storage::Listed;
use crate::throw_stage::flight::Missing;
use crate::throw_stage::{self, ThrowTab};
use crate::ui::dump::{self, ShownText};
use crate::ui::layout::{Form, Layout, Panels, Pull, Sheet};
use crate::ui::pen::Dash;
use crate::ui::registry::{self, Registry, TestId};
use crate::ui::text;
use crate::ui::theme::{self, Metrics};
use crate::ui::widgets::{self, Answer, Icon, NoticeAnswer, NoticeText, Tab};
use crate::view::{self, Bounds, Framing, ViewOffset};

mod saving;
mod session_log;

pub use saving::Storage;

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
    /// What the shell does for the gallery's pictures after drawing this
    /// frame: free textures, and render at most one picture, which it
    /// hands back with [`Core::picture_ready`].
    pub pictures: PictureWork,
    /// What the screens noted for the journal in this frame and in calls
    /// since the last one. Without a journal the shell drops it.
    pub noted: Vec<Noted>,
    /// The player asked in the panel "Session log" for the folder
    /// (natively) or the download (in the browser).
    pub hand_over_log: bool,
}

impl std::fmt::Debug for FrameOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameOutput")
            .field("scene", &self.scene)
            .field("repaint_after", &self.repaint_after)
            .field("pictures", &self.pictures)
            .finish_non_exhaustive()
    }
}

/// The 3D part of a frame.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneFrame {
    /// Where the scene takes place: the workbench in the Fold step, the
    /// hall everywhere else. The shell hands it to the renderer with
    /// `Renderer::set_setting` before it draws the frame.
    pub setting: Setting,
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
    /// What the program draws with, once the shell has connected the GPU.
    graphics: Option<Graphics>,
    /// The shell draws with a new GPU, which has none of egui's textures:
    /// the next frame sends the font's whole texture again.
    send_fonts_again: bool,
    /// Plane files, and whether the plane in work is kept.
    keeping: saving::Keeping,
    /// Where the session log is kept, and what the panels show of it.
    log: session_log::LogShown,
}

/// A line of the notice strip under the top bar. One shows at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notice {
    /// The GPU ran out of memory although the window draws with less.
    OutOfMemory,
    /// What came of saving, or of a plane file (`Shell::told`).
    Saving,
    /// The adapter draws on the processor.
    Software,
    /// A session log is kept, new on this machine or in this tab.
    SessionLog,
}

impl Notice {
    fn name(self) -> &'static str {
        match self {
            Notice::OutOfMemory => "memory-notice",
            Notice::Saving => "saving-notice",
            Notice::Software => "software-warning",
            Notice::SessionLog => "session-log-notice",
        }
    }
}

/// State of the shell's own controls.
#[derive(Debug, Clone)]
struct Shell {
    sheet_open: bool,
    menu_open: bool,
    about_open: bool,
    /// The player has dismissed the warning about a software renderer.
    software_warning_dismissed: bool,
    /// The GPU ran out of memory, and the player has not dismissed the
    /// notice that says so.
    out_of_memory: bool,
    /// The last frame was asked for the Throw step and said "One moment";
    /// this frame enters it. See [`Core::open_step`].
    entering_throw: bool,
    /// Seconds since the player last did something and the picture last
    /// moved. See [`getting_ready`].
    rest: f64,
    /// A press was down while a panel of the shell was open, and has not
    /// ended. See [`Core::covered`].
    panel_press: bool,
    /// The player's changes to the orbit camera since `view_of` opened.
    view: ViewOffset,
    view_of: Option<Step>,
    /// The camera of the last frame: the picture the player sees and aims at.
    camera: Camera,
    /// What the notice strip says about saving, until it fades or the
    /// player dismisses it.
    told: Option<saving::Told>,
    /// Natively, the plane files "Open a file" lists, while the list is open.
    choosing_file: Option<Vec<Listed>>,
}

impl Core {
    pub fn new(app: App) -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let shell = Shell {
            sheet_open: false,
            menu_open: false,
            about_open: false,
            software_warning_dismissed: false,
            out_of_memory: false,
            entering_throw: false,
            rest: 0.0,
            panel_press: false,
            view: ViewOffset::default(),
            view_of: app.step(),
            camera: HALL_CAMERA,
            told: None,
            choosing_file: None,
        };
        Core {
            ctx,
            app,
            shell,
            pictures: Pictures::default(),
            controls: Registry::default(),
            layout: None,
            texts: None,
            graphics: None,
            send_fonts_again: false,
            keeping: saving::Keeping::default(),
            log: session_log::LogShown::default(),
        }
    }

    /// Tells the core what the program draws with. The window shell calls
    /// it once the GPU is connected; tests call it with any adapter.
    pub fn set_graphics(&mut self, graphics: Graphics) {
        self.graphics = Some(graphics);
        self.ctx.request_repaint();
    }

    pub fn graphics(&self) -> Option<&Graphics> {
        self.graphics.as_ref()
    }

    /// Whether the warning about a software renderer shows.
    pub fn software_warning(&self) -> bool {
        self.notice() == Some(Notice::Software)
    }

    /// The notice that shows, if any. Running out of memory is news, and
    /// so is what came of saving; the software renderer was known from the
    /// start.
    fn notice(&self) -> Option<Notice> {
        let software =
            self.graphics.as_ref().is_some_and(|graphics| graphics.software) && !self.shell.software_warning_dismissed;
        if self.shell.out_of_memory {
            Some(Notice::OutOfMemory)
        } else if self.shell.told.is_some() {
            Some(Notice::Saving)
        } else if software {
            Some(Notice::Software)
        } else if self.log.notice_left.is_some() {
            Some(Notice::SessionLog)
        } else {
            None
        }
    }

    /// What `notice` says and offers.
    fn notice_text(&self, notice: Notice) -> NoticeText<'_> {
        let plain = |text| NoticeText { text, action: None, dismiss: text::DISMISS };
        match notice {
            Notice::OutOfMemory => plain(text::OUT_OF_MEMORY),
            Notice::Software => plain(text::software_warning()),
            Notice::SessionLog => NoticeText {
                text: self.log.notice_text(),
                action: Some(crate::journal::text::MORE),
                dismiss: text::DISMISS,
            },
            Notice::Saving => match &self.shell.told {
                Some(told) => NoticeText {
                    text: &told.text,
                    action: told.show_folder.then_some(crate::storage::text::SHOW_FOLDER),
                    dismiss: text::DISMISS,
                },
                None => plain(""),
            },
        }
    }

    /// The sentence the notice strip shows, whichever notice it is: what
    /// the session journal writes down (D63).
    pub fn notice_shown(&self) -> Option<&str> {
        self.notice().map(|notice| self.notice_text(notice).text)
    }

    /// What the player sees of a sentence about saving, if one shows.
    pub fn saving_notice(&self) -> Option<&str> {
        self.shell.told.as_ref().map(|told| told.text.as_str())
    }

    /// The GPU ran out of memory although the window draws with less: the
    /// player reads that pictures are simpler now.
    pub fn tell_out_of_memory(&mut self) {
        self.shell.out_of_memory = true;
        self.ctx.request_repaint();
    }

    /// The GPU is short of memory: the shell has freed every picture, and
    /// the pictures are rendered anew with fewer pixels.
    pub fn lighten(&mut self) {
        self.pictures.lighten();
        self.ctx.request_repaint();
    }

    /// Whether the program draws with less since the GPU ran short of
    /// memory ([`Core::lighten`]). A renderer built anew draws with less
    /// too.
    pub fn lightened(&self) -> bool {
        self.pictures.lightened()
    }

    /// The shell draws with a new GPU: every texture of the old one is
    /// gone. The pictures are rendered anew, and egui's font texture is
    /// sent again with the next frame.
    pub fn gpu_replaced(&mut self) {
        self.pictures.forget();
        self.send_fonts_again = true;
        self.ctx.request_repaint();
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

    /// Takes what became of the job of [`FrameOutput::pictures`]: the
    /// texture a shell rendered it into, or the GPU's error (see
    /// `pictures`, "When the GPU cannot render a picture").
    pub fn picture_ready(&mut self, job: PictureJob, rendered: Rendered) {
        self.pictures.ready(job, rendered);
        self.ctx.request_repaint();
    }

    /// How many pictures the last frame asked for that no shell has rendered yet.
    pub fn pending_pictures(&self) -> usize {
        self.pictures.waiting()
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
        // The screens see a pause cut down; the rest of the player is the
        // whole pause.
        let passed = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let dt = passed.min(MAX_DT);
        let input = Input::of(&raw.events);
        if std::mem::take(&mut self.shell.entering_throw) {
            // Asked for in the last frame, for a plane that flies.
            let _ = self.app.go_to(Step::Throw);
        }
        self.before_frame(passed);
        self.log.before_frame(passed);

        let ctx = self.ctx.clone();
        let mut scene = None;
        let output = ctx.run_pass(raw, |ctx| scene = Some(self.interface(ctx, dt, touch)));
        self.controls = registry::take(&ctx);
        if let Some(texts) = &mut self.texts {
            *texts = dump::texts(&output.shapes);
        }

        let repaint_after =
            output.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |viewport| viewport.repaint_delay);
        let repaint_after = self.get_ready_to_fly(passed, input, repaint_after);
        let wake = match (self.after_frame(passed), self.log.notice_left) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let repaint_after = match wake {
            Some(seconds) => repaint_after.min(Duration::from_secs_f64(seconds.max(0.0))),
            None => repaint_after,
        };
        let mut textures_delta = output.textures_delta;
        if std::mem::take(&mut self.send_fonts_again) {
            // Egui sends the font texture whole only when it makes a new
            // one, and then only changes. The whole comes first.
            let fonts = ctx.fonts(|fonts| fonts.image());
            let whole = egui::epaint::ImageDelta::full(fonts, egui::epaint::TextureAtlas::texture_options());
            textures_delta.set.entry(egui::TextureId::default()).or_default().insert(0, whole);
        }
        let ui = UiFrame {
            primitives: ctx.tessellate(output.shapes, output.pixels_per_point),
            textures_delta,
            pixels_per_point: output.pixels_per_point,
        };
        FrameOutput {
            scene: scene.expect("egui runs the pass at least once"),
            ui,
            platform: output.platform_output,
            repaint_after,
            pictures: self.pictures.take_work(),
            noted: crate::journal::note::take(&ctx),
            hand_over_log: std::mem::take(&mut self.log.hand_over),
        }
    }

    /// Gets the plane that the open screen offers to throw ready to fly,
    /// one piece of work in a frame, once the player has rested for
    /// [`REST_BEFORE_WORK`] seconds. Returns when the next frame is due:
    /// `repaint_after`, or sooner if work waits.
    ///
    /// Why here: working a plane out blocks the frame that does it (see the
    /// README, "Slow starts"). When the player asks for the Throw step, that
    /// is a wait; while they look at the plane, nobody waits.
    ///
    /// Rest is: no key, no button, no wheel, no finger on the screen, and
    /// nothing that moves by itself. The pictures of the gallery do not
    /// count: the shell renders one after each frame, so those of a page
    /// are on screen before the rest is over.
    fn get_ready_to_fly(&mut self, passed: f64, input: Input, repaint_after: Duration) -> Duration {
        // Egui asks for one more frame after every frame with input, so
        // only a frame without input that asks for the next one is an
        // animation. One that runs while the pointer moves is not seen.
        let moving = input == Input::None && repaint_after.is_zero();
        // A held button or finger drags something: a slider of the Shape
        // step makes another plane in every frame. Such a frame does not
        // even ask whether its plane is ready, which compares the plane
        // with the ones kept; the frame of the release asks again.
        if self.ctx.input(|input| input.pointer.any_down()) {
            self.shell.rest = 0.0;
            return repaint_after;
        }
        self.shell.rest = if input == Input::Act || moving { 0.0 } else { self.shell.rest + passed };
        let waiting = self.app.next_to_fly().filter(|plane| self.app.throw.missing_for(plane).is_some()).cloned();
        match getting_ready(waiting.is_some(), self.shell.rest) {
            GettingReady::Nothing => repaint_after,
            GettingReady::Wait(rest) => repaint_after.min(rest),
            GettingReady::Work => {
                if let Some(plane) = waiting {
                    self.app.throw.prepare(&plane);
                }
                // The next frame looks for the next piece.
                Duration::ZERO
            }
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
        // The notice has a strip of the layout of its own, as high as its
        // text needs at this width, so that no card of a screen meets it.
        let notice = self.notice();
        let notice_height = notice.map_or(0.0, |notice| {
            let width = Layout::notice_width(screen, safe);
            widgets::notice_height(ctx, metrics, width, self.notice_text(notice))
        });
        // The cards of the last frame: the view keeps their height.
        let cards = widgets::take_card_height(ctx);
        let layout = Layout::new(screen, safe, metrics, sheet_open, slot_buttons(&self.app), notice_height, cards);
        self.layout = Some(layout);

        // Decided before anything is drawn: a key that closes the menu in
        // this frame must not reach the screen in the same frame.
        let covered = self.covered(ctx);
        ctx.root_ui(|ui| {
            // The question comes before anything reads the keys: Enter and
            // Escape answer it.
            self.ask_to_replace(ui);
            // Ctrl+S saves where the plane is at work, and not behind a
            // panel or a dialog.
            if !covered.chrome && self.app.step().is_some() {
                self.save_key(ui);
            }
            let (scene, menu_button) = match self.app.stage() {
                Stage::Gallery { .. } => self.gallery(ui, &layout, dt, covered),
                _ => self.step_screen(ui, &layout, dt, covered),
            };
            if let Some(notice) = notice {
                let withheld = (!chrome_free(ui, covered)).then(|| Withheld::take(ui.ctx()));
                let (bar, content) = (layout.notice_bar, layout.notice);
                let answer = widgets::notice(ui, notice.name(), bar, content, self.notice_text(notice));
                Withheld::give_back(withheld, ui.ctx());
                match (notice, answer) {
                    (_, None) => {}
                    (Notice::OutOfMemory, Some(_)) => self.shell.out_of_memory = false,
                    (Notice::Software, Some(_)) => self.shell.software_warning_dismissed = true,
                    (Notice::Saving, Some(NoticeAnswer::Dismiss)) => self.shell.told = None,
                    (Notice::Saving, Some(NoticeAnswer::Action)) => self.show_folder(),
                    (Notice::SessionLog, Some(answer)) => {
                        self.log.notice_left = None;
                        self.log.open = answer == NoticeAnswer::Action;
                    }
                }
                if answer.is_some() {
                    ui.ctx().request_repaint();
                }
            }
            self.menu(ui, menu_button);
            if self.shell.entering_throw {
                widgets::busy_note(ui, "one-moment", layout.content, text::ONE_MOMENT);
            }
            self.about(ui);
            self.session_log_panel(ui);
            self.choose_file(ui);
            scene
        })
    }

    /// What takes no input in this frame (see [`Covered`]). The panels of
    /// the shell take all of it while one is open (the menu, the About
    /// panel, the question before the gallery replaces a plane), and until
    /// a press that was down while one was open has ended. A dialog of a
    /// screen, such as the fold screen's question before it discards later
    /// steps, takes the input of the shell's chrome around the screen.
    ///
    /// Why not leave it to egui: its dialogs are modal layers, but egui
    /// finds the control under the pointer at the start of a frame, from
    /// the controls of the frame before, and a layer that is new spends its
    /// first frame unseen, measuring itself. So a dialog opened in one frame
    /// blocks nothing until the third: a press in the frame after it opened
    /// reached the top bar behind it, and its release clicked there.
    fn covered(&mut self, ctx: &egui::Context) -> Covered {
        let open = self.shell.menu_open
            || self.shell.about_open
            || self.log.open
            || self.shell.choosing_file.is_some()
            || self.app.replacing().is_some();
        let screen = open || self.shell.panel_press;
        self.shell.panel_press = screen && ctx.input(|input| input.pointer.any_down());
        // The registry still holds the last frame's controls.
        Covered { screen, chrome: screen || self.controls.dialog_shown() }
    }

    /// The question before the gallery replaces a plane with unsaved
    /// changes.
    fn ask_to_replace(&mut self, ui: &mut Ui) {
        if self.app.replacing().is_none() {
            return;
        }
        let answer = widgets::confirm_dialog(
            ui,
            "replace-plane",
            &text::replace_plane(self.app.unsaved_changes()),
            text::REPLACE,
            text::KEEP_MINE,
        );
        if let Some(answer) = answer {
            crate::journal::note::answered(ui.ctx(), "replace-plane", answer);
            if let Some(replacement) = self.app.take_replacing()
                && answer == Answer::Confirm
            {
                self.replace(replacement);
            }
            ui.ctx().request_repaint();
        }
    }

    /// Opens `step`, which this frame was asked for. Fold and Shape open at
    /// once, and so does Throw for a plane that is ready to fly: one thrown
    /// before, or one the shell got ready while the player rested
    /// ([`Core::get_ready_to_fly`]). For any other plane entering Throw
    /// takes a moment a player notices, because the program then works out
    /// how the plane flies (see the README, "Slow starts"). So this frame
    /// only says "One moment", and the next one enters the step: the
    /// player reads the message while the program is busy, instead of
    /// looking at a click that seems to have done nothing.
    fn open_step(&mut self, step: Step) {
        let unprepared = |plane: &FlightReady| self.app.throw.missing_for(plane) == Some(Missing::Model);
        let enters_throw = step == Step::Throw
            && self.app.step() != Some(Step::Throw)
            && self.app.plane.flight_ready().is_ok_and(unprepared);
        if enters_throw {
            self.shell.entering_throw = true;
        } else {
            // The step control and the screens offer Throw only for a
            // plane that flies; if one asks anyway, the step stays.
            let _ = self.app.go_to(step);
        }
    }

    /// The About panel: name and version, what the program draws with, and
    /// the credits with the font's notice and licence.
    fn about(&mut self, ui: &mut Ui) {
        if !self.shell.about_open {
            return;
        }
        let graphics = self.graphics.as_ref();
        let log = &self.log.log;
        let closed = widgets::info_dialog(ui, "about", text::ABOUT, text::CLOSE, |ui| {
            widgets::paragraph(ui, &text::name_and_version());
            widgets::paragraph(ui, &text::draws_with(graphics));
            if let Some(line) = crate::journal::text::about_line(log) {
                widgets::paragraph(ui, &line);
            }
            widgets::separator(ui);
            widgets::panel_title(ui, text::CREDITS);
            widgets::paragraph(ui, text::FONT_CREDIT);
            widgets::note(ui, text::FONT_LICENCE_WHERE);
            for paragraph in text::font_licence() {
                widgets::note(ui, &paragraph);
            }
        });
        if closed {
            self.shell.about_open = false;
            ui.ctx().request_repaint();
        }
    }

    /// The gallery covers the view, so the hall behind it stays empty.
    /// Returns the scene and the place of the menu button.
    fn gallery(&mut self, ui: &mut Ui, layout: &Layout, dt: f64, covered: Covered) -> (SceneFrame, Rect) {
        let below_top_bar = Rect::from_min_max(layout.top_bar.left_bottom(), layout.screen.max);
        widgets::bar(ui, "gallery", below_top_bar);
        let top_bar = self.top_bar(ui, layout, covered);
        if let ScreenMut::Gallery { state, shelf, current } = self.app.screen_mut() {
            let frame = GalleryFrame { area: layout.content, pictures: &self.pictures, dt };
            let withheld = covered.screen.then(|| Withheld::take(ui.ctx()));
            let shown = gallery::show(ui, &frame, state, shelf, current);
            // As after a step's screen: behind a dialog the gallery drew in
            // this frame, the top bar chooses nothing.
            let chrome = chrome_free(ui, covered);
            Withheld::give_back(withheld, ui.ctx());
            if shown.animating {
                ui.ctx().request_repaint();
            }
            if let Some(choice) = shown.choice {
                self.gallery_choice(choice);
            } else if let Some(request) = top_bar.request.filter(|_| chrome) {
                self.change_screen(ui.ctx(), request);
            }
            self.shell.menu_open |= top_bar.opens_menu && chrome;
        }
        let scene = SceneFrame {
            setting: Setting::Hall,
            camera: HALL_CAMERA,
            view_rect: ViewRect::FULL,
            paper: None,
            lines: Vec::new(),
        };
        (scene, top_bar.menu)
    }

    /// Replaces the plane in work by the one the player chose in the gallery
    /// and opens the step they chose it for.
    fn open_from_gallery(&mut self, OpenPlane { origin, to }: OpenPlane) {
        match to {
            Destination::FoldFromStart => self.app.open_plane_at_the_sheet(origin),
            Destination::Throw => {
                self.app.open_plane(origin);
                // Throw opens only for a plane that flies; otherwise Fold stays.
                self.open_step(Step::Throw);
            }
        }
    }

    /// One of the three steps: the 3D view with the screen's panels around
    /// it. Returns the scene and the place of the menu button.
    fn step_screen(&mut self, ui: &mut Ui, layout: &Layout, dt: f64, covered: Covered) -> (SceneFrame, Rect) {
        if self.app.step() != self.shell.view_of {
            self.shell.view = ViewOffset::default();
            self.shell.view_of = self.app.step();
        }
        let setting = setting(self.app.stage());
        // The screen works in its own frame, where flat paper lies on the
        // floor; the shell shows that floor on the setting's work surface.
        let shift = floor_shift(setting);
        let pixels_per_point = ui.ctx().pixels_per_point();
        let view_rect = view_rect(layout);
        // Added first, so every panel and bar above it takes the pointer
        // before the view does. Not in the Tab order: it shows no focus, and
        // its keys (Space throws) work while nothing has the focus.
        let response = ui.interact(layout.view, Id::unique("view"), Sense::CLICK | Sense::DRAG);
        registry::record(ui, TestId::new("view"), &response, true);
        let shown = self.shell.camera;
        let view = ViewInput {
            response,
            rect: layout.view,
            projection: Projection { camera: moved(shown, -shift), view_rect, screen: layout.screen },
            pixels_per_point,
        };

        let top_bar = self.top_bar(ui, layout, covered);
        widgets::bar(ui, "bottom-bar", layout.bottom_bar);
        let withheld = covered.screen.then(|| Withheld::take(ui.ctx()));
        let ScreenOutput { scene, camera, pointer, animating, request } = self.screen(ui, layout, &view, dt, covered);
        // From here on the shell knows whether the screen drew a dialog in
        // this frame. Behind it nothing of the shell takes input, also in
        // the dialog's first frame, which egui does not block yet.
        let chrome = chrome_free(ui, covered);
        Withheld::give_back(withheld, ui.ctx());
        let scene = shifted(scene, shift);

        let camera = match camera {
            CameraRequest::Orbit(orbit) | CameraRequest::OrbitAnew(orbit) => {
                let anew = matches!(camera, CameraRequest::OrbitAnew(_));
                if anew {
                    self.shell.view = ViewOffset::default();
                }
                let subject = Bounds { centre: orbit.subject.centre + shift, ..orbit.subject };
                let aspect = f64::from(layout.view.width() / layout.view.height().max(1.0));
                let framing = view::Orbit { subject, ..orbit }.framing(aspect);
                if pointer == Pointer::Camera && chrome && !anew {
                    navigate(&mut self.shell.view, ui, &view.response, &framing, layout.view);
                }
                self.shell.view.camera(&framing)
            }
            CameraRequest::Set(camera) => moved(camera, shift),
        };
        self.shell.camera = camera;
        let projection = Projection { camera, ..view.projection };
        paint_on_view(ui, layout.view, &projection, &scene);

        if animating {
            ui.ctx().request_repaint();
        }
        // The screen has drawn this frame as what it was; the next frame
        // shows the new one, and with it the new setting: a cut, as the
        // camera's change between steps is one.
        self.shell.menu_open |= top_bar.opens_menu && chrome;
        if let Some(request) = top_bar.request.filter(|_| chrome).or(request) {
            self.change_screen(ui.ctx(), request);
        }
        let lines = overlay_lines(&scene.lines, &projection, pixels_per_point);
        (SceneFrame { setting, camera, view_rect, paper: scene.paper, lines }, top_bar.menu)
    }

    fn change_screen(&mut self, ctx: &egui::Context, request: Request) {
        match request {
            Request::GoTo(step) => self.open_step(step),
            Request::OpenGallery => {
                self.app.open_gallery();
                // Another tab or window may have changed the shelf.
                if let Err(error) = self.app.reload_shelf() {
                    self.failed(crate::storage::text::Tried::ReadShelf, &error);
                }
            }
        }
        ctx.request_repaint();
    }

    /// Draws the top bar: the title, the steps and the menu button. Behind
    /// a dialog it takes no input, and the player chooses nothing in it.
    fn top_bar(&mut self, ui: &mut Ui, layout: &Layout, covered: Covered) -> TopBar {
        let withheld = covered.chrome.then(|| Withheld::take(ui.ctx()));
        widgets::bar(ui, "top-bar", layout.top_bar);
        if layout.form == Form::Wide {
            let title = Rect::from_x_y_ranges(
                (layout.top_bar.left() + theme::SPACE_4)..=(layout.steps.left() - theme::SPACE_2),
                layout.steps.y_range(),
            );
            widgets::row(ui, "title", title, |ui| widgets::panel_title(ui, text::APP_NAME));
        }
        let plane = &self.app.plane;
        // The step control names a step as the fold screen's list does.
        let fold = &self.app.fold;
        let blocked = plane.flight_ready().err().map(|error| text::throw_blocked(error, |step| fold.row_of_step(step)));
        let step = widgets::step_control(ui, layout.steps, self.app.step(), blocked.as_deref());
        let in_gallery = matches!(self.app.stage(), Stage::Gallery { .. });
        // On a desktop the menu button names the plane being built; in the
        // gallery, where planes are chosen, it shows the bare menu icon.
        let name = (layout.form == Form::Wide && !in_gallery).then(|| self.app.plane_name());
        let button = widgets::row(ui, "menu", layout.menu, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let id = TestId::new("app-menu");
                match &name {
                    Some(name) => widgets::menu_button(ui, id, Some(name), Icon::ChevronDown, text::MENU),
                    None => widgets::menu_button(ui, id, None, Icon::Menu, text::MENU),
                }
            })
            .inner
        });
        // While the menu is open the button lies behind it: a press on it
        // closes the menu as a press anywhere beside the menu does.
        Withheld::give_back(withheld, ui.ctx());
        TopBar {
            request: step.map(Request::GoTo).filter(|_| !covered.chrome),
            opens_menu: button.clicked() && !covered.chrome,
            menu: button.rect,
        }
    }

    /// The menu, while it is open, below its button at `under`.
    fn menu(&mut self, ui: &mut Ui, under: Rect) {
        if !self.shell.menu_open {
            return;
        }
        let in_gallery = matches!(self.app.stage(), Stage::Gallery { .. });
        let (picked, dismissed) = widgets::dropdown(ui, "app-menu-list", under, |ui| {
            // The gallery needs no way to itself, and its planes are saved
            // from their steps.
            if in_gallery {
                let log = self.session_log_item(ui);
                let about = widgets::menu_item(ui, TestId::new("menu-about"), text::ABOUT, false, true).clicked();
                return log.then_some(MenuChoice::SessionLog).or(about.then_some(MenuChoice::About));
            }
            let gallery = widgets::menu_item(ui, TestId::new("menu-gallery"), text::GALLERY, false, true).clicked();
            let saving = self.saving_items(ui);
            let log = self.session_log_item(ui);
            let about = widgets::menu_item(ui, TestId::new("menu-about"), text::ABOUT, false, true).clicked();
            gallery
                .then_some(MenuChoice::Gallery)
                .or(saving.map(MenuChoice::Saving))
                .or(log.then_some(MenuChoice::SessionLog))
                .or(about.then_some(MenuChoice::About))
        });
        match picked {
            Some(MenuChoice::Gallery) => self.change_screen(ui.ctx(), Request::OpenGallery),
            Some(MenuChoice::Saving(saving)) => self.save(saving),
            Some(MenuChoice::About) => self.shell.about_open = true,
            Some(MenuChoice::SessionLog) => self.log.open = true,
            None => {}
        }
        if dismissed || picked.is_some() {
            self.shell.menu_open = false;
            ui.ctx().request_repaint();
        }
    }

    /// Runs the open screen with the sheet around it. What the player did
    /// to the sheet's grip and tabs counts only where nothing covers the
    /// chrome ([`chrome_free`]), which is known after the screen ran.
    fn screen(&mut self, ui: &mut Ui, layout: &Layout, view: &ViewInput, dt: f64, covered: Covered) -> ScreenOutput {
        let sheet = match layout.panels {
            Panels::Sheet(sheet) => Some(sheet),
            Panels::Sides { .. } => None,
        };
        let open = &mut self.shell.sheet_open;
        match self.app.screen_mut() {
            ScreenMut::Fold { view: fold_view, state, plane } => {
                // In the Shape step the first tab holds the sliders that
                // shape the plane, under the title "Shape".
                let label = |tab: FoldTab| match (tab, fold_view) {
                    (FoldTab::Steps, FoldView::Shaped) => fold_stage::text::SHAPE,
                    _ => tab.label(),
                };
                let chosen = sheet.and_then(|sheet| sheet_chrome(ui, &sheet, state.tab, *open, label));
                let frame = ScreenFrame { areas: areas::<FoldTab>(layout, state.tab), view, dt };
                let output = fold_stage::show(ui, &frame, fold_view, state, plane);
                take_sheet_choice(ui, covered, chosen, &mut state.tab, open);
                output
            }
            ScreenMut::Throw { stage, state } => {
                let chosen = sheet.and_then(|sheet| sheet_chrome(ui, &sheet, state.tab, *open, ThrowTab::label));
                let frame = ScreenFrame { areas: areas::<ThrowTab>(layout, state.tab), view, dt };
                let output = throw_stage::show(ui, &frame, stage, state);
                take_sheet_choice(ui, covered, chosen, &mut state.tab, open);
                output
            }
            #[cfg(test)]
            ScreenMut::Probe(probe) => {
                let label = crate::probe::ProbeTab::label;
                let chosen = sheet.and_then(|sheet| sheet_chrome(ui, &sheet, probe.tab, *open, label));
                let areas = areas::<crate::probe::ProbeTab>(layout, probe.tab);
                let frame = ScreenFrame { areas, view, dt };
                let output = probe.show(ui, &frame);
                take_sheet_choice(ui, covered, chosen, &mut probe.tab, open);
                output
            }
            ScreenMut::Gallery { .. } => unreachable!("the gallery has its own frame"),
        }
    }
}

/// What takes no input in a frame, because a panel or a dialog lies over
/// it. See [`Core::covered`].
#[derive(Debug, Clone, Copy)]
struct Covered {
    /// The screen, and everything else behind the shell's panels.
    screen: bool,
    /// The shell's chrome around the screen: the top bar and the warning
    /// line. Also behind a dialog the screen drew in the frame before; one
    /// it draws in this frame counts through [`chrome_free`].
    chrome: bool,
}

/// An entry of the menu in the top bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuChoice {
    Gallery,
    Saving(saving::Saving),
    SessionLog,
    About,
}

/// What the player chose in the top bar, and where its menu button is.
struct TopBar {
    request: Option<Request>,
    /// The menu button was clicked.
    opens_menu: bool,
    menu: Rect,
}

/// Whether the shell's chrome around the screen (top bar, the sheet's grip
/// and tabs, the camera's gestures on the view) takes the player's input
/// in this frame: not while a panel of the shell or a dialog of the screen
/// covers it. A dialog the screen draws in this frame counts from that
/// frame on, so the shell asks after the screen ran and applies what the
/// chrome was told only then. Egui itself blocks nothing behind a new
/// dialog in its first two frames.
fn chrome_free(ui: &Ui, covered: Covered) -> bool {
    !covered.chrome && !registry::dialog_recorded(ui.ctx())
}

/// What the player did to the sheet's grip and tabs in one frame: the tab
/// to show, and whether the sheet is open.
#[derive(Debug, Clone, Copy)]
struct SheetChoice<T> {
    tab: T,
    open: bool,
}

/// Takes the player's choice on the sheet, made before the screen ran,
/// where the chrome takes input ([`chrome_free`]). The next frame shows it.
fn take_sheet_choice<T>(ui: &Ui, covered: Covered, chosen: Option<SheetChoice<T>>, tab: &mut T, open: &mut bool) {
    if let Some(chosen) = chosen.filter(|_| chrome_free(ui, covered)) {
        *tab = chosen.tab;
        *open = chosen.open;
        ui.ctx().request_repaint();
    }
}

/// The input that nothing behind the shell's panels sees while they take it
/// ([`Core::covered`]): every event of the frame, the keys that are down,
/// and the pointer.
///
/// A control clicks only on a release among the pointer's events, so
/// without them no control of the top bar or the screen clicks. A screen
/// also reads the keyboard and the pointer from `ui.input` without a
/// control, as the gallery does for its arrow keys and the throw screen for
/// Space; this takes those away too for the time the top bar and the screen
/// run, and gives them back to the panels, which are drawn after them. No
/// screen has to know that a panel exists.
struct Withheld {
    events: Vec<egui::Event>,
    keys_down: HashSet<egui::Key>,
    pointer: egui::PointerState,
}

impl Withheld {
    fn take(ctx: &egui::Context) -> Self {
        ctx.input_mut(|input| Withheld {
            events: std::mem::take(&mut input.events),
            keys_down: std::mem::take(&mut input.keys_down),
            pointer: std::mem::take(&mut input.pointer),
        })
    }

    /// Gives back what [`Withheld::take`] took, if it took anything.
    fn give_back(withheld: Option<Self>, ctx: &egui::Context) {
        if let Some(Withheld { events, keys_down, pointer }) = withheld {
            ctx.input_mut(|input| {
                input.events = events;
                input.keys_down = keys_down;
                input.pointer = pointer;
            });
        }
    }
}

/// How many buttons the open screen puts into the top bar.
fn slot_buttons(app: &App) -> usize {
    match app.stage() {
        Stage::Gallery { .. } => 0,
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
            // The camera turns with the first point the pointer moves while
            // pressed on the view. Egui calls a press a drag only after it
            // has moved 6 points, so that a shaky click stays a click; for
            // the camera that would swallow the start of every drag, while
            // every button keeps the threshold.
            // In the frame of the press the pointer may jump there from
            // elsewhere, as a finger does; that jump is no drag.
            let pressed_now = ui.input(|input| input.pointer.any_pressed());
            if response.is_pointer_button_down_on() && !pressed_now {
                let drag = ui.input(|input| input.pointer.delta());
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
    // The renderer has drawn the lines into the picture, so the ghost lies
    // on them and its outline hides a fold line along its edge. With a
    // ghost in the scene the lines are drawn once more, on top of it: the
    // same pens, and dashes that begin at the same end.
    if scene.ghost.is_some() {
        for line in &scene.lines {
            if let (Some(from), Some(to)) = (projection.to_screen(line.from), projection.to_screen(line.to)) {
                line.pen.paint(&painter, &[from, to]);
            }
        }
    }
    for mark in &scene.marks {
        if let Some(at) = projection.to_screen(mark.at) {
            widgets::paint_mark(&painter, at, mark.kind);
            registry::record_mark(ui.ctx(), at, mark.kind);
        }
    }
}

/// A screen's lines as the renderer draws them: in the theme's colours, the
/// width in pixels, and a dashed pen broken up with the renderer's
/// [`LinePattern`], its dashes as long on screen as the pen's dashes in a
/// drawing, at any distance from the camera.
fn overlay_lines(lines: &[SceneLine], projection: &Projection, pixels_per_point: f32) -> Vec<OverlayLine> {
    lines
        .iter()
        .flat_map(|line| {
            let colour = theme::scene_colour(line.pen.colour());
            let width = f64::from(line.pen.width() * pixels_per_point);
            let segment = OverlayLine { from: line.from, to: line.to, colour, width };
            let pattern = match line.pen.dash {
                Dash::Solid => LinePattern::Solid,
                Dash::Dashed => LinePattern::Dashed,
                Dash::DashDot => LinePattern::DashDot,
            };
            // Metres per point along the line, as the camera shows it. A
            // line that reaches behind the camera has no length on screen
            // and stays solid.
            let length = line.from.distance(line.to);
            let on_screen = projection.to_screen(line.from).zip(projection.to_screen(line.to));
            let dash = match on_screen {
                Some((from, to)) if from.distance(to) > 0.0 => {
                    let metres_per_point = length / f64::from(from.distance(to));
                    let dash_points = line.pen.pattern().first().map_or(0.0, |(dash, _)| f64::from(*dash));
                    // Bounded, so that a line through the camera does not
                    // break into countless dashes.
                    (dash_points * metres_per_point).max(length / theme::MAX_DASHES as f64)
                }
                _ => 0.0,
            };
            segment.with_pattern(pattern, dash)
        })
        .collect()
}

/// Where the scene of a stage takes place (D18): the Fold step on the
/// workbench, everything else in the hall.
fn setting(stage: &Stage) -> Setting {
    match stage {
        Stage::Fold(FoldView::Flat) => Setting::Workbench,
        _ => Setting::Hall,
    }
}

/// How far the shell moves what a screen returns: from [`WORK_SPOT`] on the
/// floor onto the setting's work surface, or not at all in the hall.
fn floor_shift(setting: Setting) -> DVec3 {
    setting.work_surface().map_or(DVec3::ZERO, |surface| surface - WORK_SPOT)
}

fn moved(camera: Camera, by: DVec3) -> Camera {
    Camera { eye: camera.eye + by, target: camera.target + by, ..camera }
}

/// A screen's scene moved by `by`, everything in it alike.
fn shifted(scene: SceneContent, by: DVec3) -> SceneContent {
    if by == DVec3::ZERO {
        return scene;
    }
    let SceneContent { paper, ghost, lines, marks } = scene;
    SceneContent {
        paper: paper.map(|placed| Placed {
            pose: paper_render::Pose { translation: placed.pose.translation + by, ..placed.pose },
            ..placed
        }),
        ghost: ghost.map(|ghost| crate::screen::Ghost {
            polygons: ghost.polygons.into_iter().map(|polygon| polygon.into_iter().map(|p| p + by).collect()).collect(),
            ..ghost
        }),
        lines: lines.into_iter().map(|line| SceneLine { from: line.from + by, to: line.to + by, ..line }).collect(),
        marks: marks.into_iter().map(|mark| crate::screen::Mark { at: mark.at + by, ..mark }).collect(),
    }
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
/// Returns what the player chose, which [`take_sheet_choice`] takes after
/// the screen ran.
fn sheet_chrome<T: Tab>(
    ui: &mut Ui,
    sheet: &Sheet,
    tab: T,
    open: bool,
    label: impl Fn(T) -> &'static str,
) -> Option<SheetChoice<T>> {
    widgets::bar(ui, "sheet", sheet.rect);
    let grip = widgets::grip(ui, TestId::new("sheet-grip"), sheet.grip, sheet.grip_target, text::SHEET_GRIP);
    let mut chosen = None;
    if grip.clicked() {
        chosen = Some(SheetChoice { tab, open: !open });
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
            Some(moved) if moved > theme::SHEET_DRAG_THRESHOLD => chosen = Some(SheetChoice { tab, open: true }),
            Some(moved) if moved < -theme::SHEET_DRAG_THRESHOLD => chosen = Some(SheetChoice { tab, open: false }),
            _ => {}
        }
    }
    if let Some(clicked) = widgets::tabs_with(ui, sheet.tabs, tab, label) {
        chosen = Some(SheetChoice { tab: clicked, open: !(open && clicked == tab) });
    }
    if sheet.body.is_some() {
        registry::record_rect(ui, TestId::new("sheet-body"), sheet.rect);
    }
    chosen
}

/// How long the player must have rested before the shell works a plane out
/// for flight, in seconds. Long enough that a pause inside a gesture is
/// not taken for rest; short enough that the plane is ready when a player
/// who looked at it reaches for "Throw".
pub const REST_BEFORE_WORK: f64 = 0.3;

/// What a frame does about a plane that is not ready to fly.
#[derive(Debug, Clone, Copy, PartialEq)]
enum GettingReady {
    /// Every plane in reach is ready.
    Nothing,
    /// A plane waits; the player has not rested long enough. A frame is
    /// due after this time.
    Wait(Duration),
    /// The frame does one piece of the work.
    Work,
}

/// The rule of [`Core::get_ready_to_fly`]: `waiting` says that a plane is
/// not ready, `rest` for how many seconds the player has rested.
fn getting_ready(waiting: bool, rest: f64) -> GettingReady {
    if !waiting {
        GettingReady::Nothing
    } else if rest >= REST_BEFORE_WORK {
        GettingReady::Work
    } else {
        GettingReady::Wait(Duration::from_secs_f64(REST_BEFORE_WORK - rest))
    }
}

/// What the player did in a frame, as far as their rest goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    None,
    /// The pointer moved and nothing else. That is still rest: a player
    /// reads a page with the pointer wandering over it, and a frame that
    /// takes longer then costs them nothing.
    PointerMoved,
    /// A key, a button, the wheel, a finger, text.
    Act,
}

impl Input {
    fn of(events: &[egui::Event]) -> Input {
        let only_moves = |event: &egui::Event| {
            matches!(event, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_) | egui::Event::PointerGone)
        };
        match events {
            [] => Input::None,
            events if events.iter().all(only_moves) => Input::PointerMoved,
            _ => Input::Act,
        }
    }
}

#[cfg(test)]
mod saving_tests;
#[cfg(test)]
mod tests;
