//! The open screen in its frame: the gallery, or one of the three steps
//! with the 3D view, and the way from one screen to another.

use egui::{Id, Rect, Sense, Ui};
use paper_render::{Setting, ViewRect};

use super::chrome::{sheet_chrome, take_sheet_choice};
use super::cover::{Covered, Withheld, chrome_free};
use super::scene::{
    HALL_CAMERA, floor_shift, moved, navigate, overlay_lines, paint_on_view, setting, shifted, view_rect,
};
use super::{Core, SceneFrame};
use crate::fold_stage::{self, FoldTab};
use crate::gallery::{self, Item};
use crate::plane::FlightReady;
use crate::screen::{
    Areas, CameraRequest, Destination, GalleryFrame, OpenPlane, PanelAreas, Pointer, Projection, Request, ScreenFrame,
    ScreenOutput, ViewInput,
};
use crate::state::{FoldView, ScreenMut, Step};
use crate::throw_stage::flight::Missing;
use crate::throw_stage::{self, ThrowTab};
use crate::ui::layout::{Layout, Panels};
use crate::ui::registry::{self, TestId};
use crate::ui::widgets::{self, Tab};
use crate::view::{self, Bounds, ViewOffset};

impl Core {
    /// Opens `step`, which this frame was asked for. Fold and Shape open at
    /// once, and so does Throw for a plane that is ready to fly: one thrown
    /// before, or one the shell got ready while the player rested
    /// ([`Core::get_ready_to_fly`]). For any other plane entering Throw
    /// takes a moment a player notices, because the program then works out
    /// how the plane flies (see the README, "Slow starts"). So this frame
    /// only says "One moment", and the next one enters the step: the
    /// player reads the message while the program is busy, instead of
    /// looking at a click that seems to have done nothing.
    pub(super) fn open_step(&mut self, step: Step) {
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

    /// The gallery covers the view, so the hall behind it stays empty.
    /// Returns the scene and the place of the menu button.
    pub(super) fn gallery(&mut self, ui: &mut Ui, layout: &Layout, dt: f64, covered: Covered) -> (SceneFrame, Rect) {
        let below_top_bar = Rect::from_min_max(layout.top_bar.left_bottom(), layout.screen.max);
        widgets::bar(ui, "gallery", below_top_bar);
        let top_bar = self.top_bar(ui, layout, covered);
        // The step control acts on the plane whose page shows (D86).
        let on_the_page = self.app.gallery.on_the_page().map(|(item, _)| item);
        if let ScreenMut::Gallery { state, shelf, current } = self.app.screen_mut() {
            let frame = GalleryFrame { area: layout.content, pictures: &self.pictures, dt, quit: self.shell.can_quit };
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
                match (request, on_the_page) {
                    (Request::GoTo(step), Some(item)) => {
                        self.gallery_choice(gallery::Choice::Open(OpenPlane { item, at: Destination::Step(step) }));
                    }
                    _ => self.change_screen(ui.ctx(), request),
                }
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

    /// Replaces the plane in work by the one the player chose and opens it
    /// where they chose. A saved plane the shelf no longer has opens
    /// nothing.
    pub(super) fn replace(&mut self, OpenPlane { item, at }: OpenPlane) {
        let opened = match item {
            Item::Gallery(origin) => {
                self.app.open_plane(origin);
                true
            }
            Item::Shelf(id) => self.app.open_saved(id),
        };
        if !opened {
            return;
        }
        match at {
            Destination::FoldFromStart => self.app.fold.start_at_the_sheet(),
            // Throw opens only for a plane that flies; otherwise Fold stays.
            Destination::Step(step) => self.open_step(step),
        }
    }

    /// One of the three steps: the 3D view with the screen's panels around
    /// it. Returns the scene and the place of the menu button.
    pub(super) fn step_screen(
        &mut self,
        ui: &mut Ui,
        layout: &Layout,
        dt: f64,
        covered: Covered,
    ) -> (SceneFrame, Rect) {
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

    pub(super) fn change_screen(&mut self, ctx: &egui::Context, request: Request) {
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
fn areas<T: Tab>(layout: &Layout, tab: T) -> Areas<T> {
    let panels = match layout.panels {
        Panels::Sides { left, right } => PanelAreas::Sides { left, right },
        Panels::Sheet(sheet) => PanelAreas::Sheet { tab, body: sheet.body },
    };
    Areas { panels, tool_row: layout.tool_row, hint: layout.hint, top_bar: layout.slot }
}
