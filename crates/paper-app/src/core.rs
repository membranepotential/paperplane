//! The core of the program: application state and one function per frame.
//!
//! It knows no window, no browser and no clock. A shell (the winit window,
//! the headless runner) gives it each frame's input and draws what it
//! returns. Everything except opening a window can therefore be tested.
//!
//! The core is also the shell's side of the contract in `screen`: it lays
//! the window out, draws the top bar and the sheet, calls the open screen,
//! and turns what the screen returns into a scene for the renderer.
//!
//! This module holds the frame types, `Core` and `Core::frame`. Its parts
//! add to `Core`: `screens` runs the gallery or a step in its frame,
//! `chrome` draws the top bar, its menu, the About panel and the sheet,
//! `cover` says what takes no input behind a panel or dialog, `scene`
//! turns a screen's scene into what the renderer draws, `rest` gets a plane
//! ready to fly while the player rests, and `saving` and `session_log`
//! hold what their names say.

use std::time::Duration;

use egui::epaint::MarginF32;
use egui::{Id, Pos2, Rect, Vec2, ViewportId};
use paper_render::{Camera, OverlayLine, Scene, Setting, UiFrame, ViewRect};

use crate::graphics::Graphics;
use crate::journal::Noted;
use crate::pictures::{PictureJob, PictureWork, Pictures, Rendered};
use crate::screen::{MAX_DT, Placed};
use crate::state::{App, Stage, Step};
use crate::ui::dump::{self, ShownText};
use crate::ui::layout::Layout;
use crate::ui::registry::{self, Registry};
use crate::ui::room::{Smallest, TooSmall};
use crate::ui::text;
use crate::ui::theme::{self, Metrics};
use crate::ui::widgets::{self, NoticeAnswer, NoticeText};
use crate::view::ViewOffset;

mod asking;
mod chrome;
mod cover;
mod rest;
mod saving;
mod scene;
mod screens;
mod session_log;

use chrome::slot_buttons;
use cover::{Withheld, chrome_free};
use rest::Input;
pub use rest::REST_BEFORE_WORK;
pub use saving::Storage;
use scene::HALL_CAMERA;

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
    /// True if the platform says the main pointer is coarse, a finger (a
    /// browser's `(pointer: coarse)`, or `--touch`): a phone or a tablet.
    /// The core also switches to touch sizes once it has seen a touch, but
    /// only this says the screen is a phone's (D111).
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
    /// The hall with nothing in it, behind a screen without 3D.
    pub fn empty_hall() -> SceneFrame {
        SceneFrame {
            setting: Setting::Hall,
            camera: HALL_CAMERA,
            view_rect: ViewRect::FULL,
            paper: None,
            lines: Vec::new(),
        }
    }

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
    /// What the last frame showed; `None` before the first.
    shown: Option<Shown>,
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
    /// Off, the screens show at every size: for the survey that measures
    /// the smallest size (`fold_stage::tests::room`).
    #[cfg(test)]
    limit: bool,
}

/// What the shell shows in a frame: its screens, or on a screen too small
/// for them one message in their place (D111). The message changes nothing
/// of the screens: when it goes they show as they were.
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(clippy::large_enum_variant, reason = "one value in the core, written once a frame")]
enum Shown {
    /// The screens, laid out so.
    Screens(Layout),
    /// The message. `focus` is the control that had the keyboard before it
    /// showed: egui forgets the focus of a control it does not draw, and
    /// the control gets it back when the screens show again.
    TooSmall { why: TooSmall, focus: Option<Id> },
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
    /// moved. See [`getting_ready`](rest::getting_ready).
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
    /// The shell's own question, while it asks: one at a time.
    asking: Option<asking::Asking>,
    /// The program can end itself: natively, not in the browser.
    can_quit: bool,
    /// The player chose to quit; the window ends the program.
    quits: bool,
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
            asking: None,
            can_quit: false,
            quits: false,
        };
        Core {
            ctx,
            app,
            shell,
            pictures: Pictures::default(),
            controls: Registry::default(),
            shown: None,
            texts: None,
            graphics: None,
            send_fonts_again: false,
            keeping: saving::Keeping::default(),
            log: session_log::LogShown::default(),
            #[cfg(test)]
            limit: true,
        }
    }

    /// This core shows its screens at every size, below the smallest too.
    #[cfg(test)]
    pub(crate) fn without_the_limit(mut self) -> Self {
        self.limit = false;
        self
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

    /// Offers "Quit Paperplane" in the menu: the native window can end the
    /// program, the browser cannot.
    pub fn offer_quit(&mut self) {
        self.shell.can_quit = true;
    }

    /// The player chose to quit: the window ends the program after this
    /// frame. The plane in work is kept (D52), or the player chose a second
    /// time to quit though it could not be.
    pub fn quits(&self) -> bool {
        self.shell.quits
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

    /// The layout of the last frame, if it showed the screens.
    pub fn layout(&self) -> Option<&Layout> {
        match &self.shown {
            Some(Shown::Screens(layout)) => Some(layout),
            Some(Shown::TooSmall { .. }) | None => None,
        }
    }

    /// Why the last frame showed the message in place of the screens, if
    /// it did (D111).
    pub fn too_small(&self) -> Option<TooSmall> {
        match self.shown {
            Some(Shown::TooSmall { why, .. }) => Some(why),
            Some(Shown::Screens(_)) | None => None,
        }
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
        let passed = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let input = Input::of(&raw.events);

        let ctx = self.ctx.clone();
        let mut scene = None;
        let output = ctx.run_pass(raw, |ctx| scene = Some(self.interface(ctx, passed, touch)));
        self.controls = registry::take(&ctx);
        if let Some(texts) = &mut self.texts {
            *texts = dump::texts(&output.shapes);
        }

        let repaint_after =
            output.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |viewport| viewport.repaint_delay);
        // Behind the message no plane gets ready to fly and no picture is
        // rendered or freed; the plane in work is still kept (D52).
        let screens = self.layout().is_some();
        let repaint_after = if screens { self.get_ready_to_fly(passed, input, repaint_after) } else { repaint_after };
        // The notices count down only in the frames of the screens; behind
        // the message their time stands still and wakes nothing.
        let notices = [self.shell.told.as_ref().and_then(|told| told.fades_in), self.log.notice_left];
        let wake = std::iter::once(self.after_frame(passed))
            .chain(notices.into_iter().filter(|_| screens))
            .flatten()
            .min_by(f64::total_cmp);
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
            pictures: if screens { self.pictures.take_work() } else { PictureWork::default() },
            noted: crate::journal::note::take(&ctx),
            hand_over_log: std::mem::take(&mut self.log.hand_over),
        }
    }

    /// The interface of one frame, `passed` seconds after the last, and the
    /// scene behind it: the screens, or the message in their place on a
    /// screen too small for them (D111).
    fn interface(&mut self, ctx: &egui::Context, passed: f64, touch: bool) -> SceneFrame {
        registry::begin(ctx);
        let metrics = Metrics::new(touch || ctx.input(|input| input.has_touch_screen()));
        widgets::set_metrics(ctx, metrics);
        // Egui holds the insets; the layout places everything in the whole
        // window and keeps content out of them itself.
        let (screen, safe) = ctx.input(|input| (input.viewport_rect(), input.safe_area_insets().0));
        let inside = screen - safe;
        // The controls decide the room they need; the platform's pointer decides
        // what the message says: a touch on a laptop's screen gives it a
        // finger's controls, and it is still a window.
        let too_small = TooSmall::of(inside.size(), Smallest::of(metrics), touch);
        #[cfg(test)]
        let too_small = too_small.filter(|_| self.limit);
        match too_small {
            Some(why) => {
                let focus = match self.shown {
                    Some(Shown::TooSmall { focus, .. }) => focus,
                    Some(Shown::Screens(_)) | None => ctx.memory(|memory| memory.focused()),
                };
                self.shown = Some(Shown::TooSmall { why, focus });
                ctx.root_ui(|ui| {
                    widgets::message_page(ui, "too-small", screen, inside, text::too_small(why));
                    // Closing the window asks only when the plane in work
                    // cannot be kept (D52, D87): only the player can say
                    // whether to quit without it, so that question shows
                    // over the message.
                    if matches!(self.shell.asking, Some(asking::Asking::Quit(_))) {
                        self.ask(ui);
                    }
                });
                SceneFrame::empty_hall()
            }
            None => {
                if let Some(Shown::TooSmall { focus, .. }) = self.shown {
                    // The screens saw none of the presses, releases and
                    // cancels behind the message. They end every gesture as
                    // a window that lost the focus ends it: a drag, a turn of
                    // the view, a throw being charged.
                    ctx.input_mut(|input| input.events.push(egui::Event::WindowFocused(false)));
                    if let Some(focus) = focus {
                        ctx.memory_mut(|memory| memory.request_focus(focus));
                    }
                }
                self.screens(ctx, passed, metrics, screen, safe)
            }
        }
    }

    /// The screens of one frame, `passed` seconds after the last frame, and
    /// the scene behind them.
    fn screens(
        &mut self,
        ctx: &egui::Context,
        passed: f64,
        metrics: Metrics,
        screen: Rect,
        safe: MarginF32,
    ) -> SceneFrame {
        // The screens see a pause cut down; the rest of the player is the
        // whole pause.
        let dt = passed.min(MAX_DT);
        if std::mem::take(&mut self.shell.entering_throw) {
            // Asked for in the last frame, for a plane that flies.
            let _ = self.app.go_to(Step::Throw);
        }
        self.before_frame(passed);
        self.log.before_frame(passed);
        self.pictures.begin(ctx.pixels_per_point());
        let sheet_open = ctx.animate_bool_with_time(Id::unique("sheet"), self.shell.sheet_open, theme::SHEET_ANIMATION);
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
        self.shown = Some(Shown::Screens(layout));

        // Decided before anything is drawn: a key that closes the menu in
        // this frame must not reach the screen in the same frame.
        let covered = self.covered(ctx);
        ctx.root_ui(|ui| {
            // The question comes before anything reads the keys: Enter and
            // Escape answer it.
            self.ask(ui);
            // Ctrl+S saves where the plane is at work, and not behind a
            // panel or a dialog.
            if !covered.chrome && self.app.step().is_some() {
                self.save_key(ui);
            }
            let (scene, menu_button) = match self.app.stage() {
                Stage::Gallery => self.gallery(ui, &layout, dt, covered),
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
            scene
        })
    }
}

#[cfg(test)]
mod saving_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod too_small_tests;
