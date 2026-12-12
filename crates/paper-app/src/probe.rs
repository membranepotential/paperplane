//! A screen that exists only in this crate's tests. It uses every part of
//! the contract in `screen` the way the fold and throw screens will: its
//! own geometry, computed each frame; its own camera; lines, marks and a
//! ghost in the world; an animation; a button in the top bar; a request to
//! the shell; and the widgets of D18 that the placeholder screens do not
//! show yet. The tests below drive it through the headless runner.

use std::sync::Arc;

use egui::{Align2, Key, Pos2, Ui};
use paper_geom::DVec3;
use paper_render::{Camera, Pose};

use crate::pictures::PictureState;
use crate::screen::{
    CameraRequest, Ghost, GhostTone, Mark, MarkKind, PanelAreas, Placed, Pointer, Request, SceneContent, ScreenFrame,
    ScreenOutput,
};
use crate::state::Step;
use crate::ui::pen::Pen;
use crate::ui::registry::TestId;
use crate::ui::theme;
use crate::ui::widgets::{self, Answer, GaugeShape, Icon, PlaneCard, Scale, Tab, Tone, Unit};
use crate::view::{self, Bounds, Orbit};
use paper_geom::Angle;

/// The probe's place in the top bar holds one button.
pub const TOP_BAR_BUTTONS: usize = 1;

/// Where the probe's paper starts, and how fast it moves along the hall.
const SPOT: DVec3 = DVec3::new(2.0, 1.0, 0.0);
const SPEED: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProbeTab {
    #[default]
    Values,
    Drawing,
}

impl Tab for ProbeTab {
    const ALL: &'static [ProbeTab] = &[ProbeTab::Values, ProbeTab::Drawing];

    fn label(self) -> &'static str {
        match self {
            ProbeTab::Values => "Values",
            ProbeTab::Drawing => "Drawing",
        }
    }

    fn test_id(self) -> TestId {
        TestId::new(match self {
            ProbeTab::Values => "tab-values",
            ProbeTab::Drawing => "tab-drawing",
        })
    }
}

/// Which camera the probe asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProbeCamera {
    /// A side view the probe places itself, following its paper.
    Side,
    /// The shell's orbit camera around its paper.
    Orbit,
}

/// What a test sets up, and what the probe saw.
#[derive(Debug, Clone)]
pub struct Probe {
    pub tab: ProbeTab,
    pub camera: ProbeCamera,
    /// The paper moves, and the probe asks for frames, until this many
    /// seconds have passed.
    pub animate_for: f64,
    /// Take the pointer on the view for the probe.
    pub claim_pointer: bool,
    /// Show the floating widgets: result card, flap list, magnifier.
    pub floating: bool,
    /// Ask whether to discard, in a dialog.
    pub asking: bool,
    /// Ask the shell once to start the orbit camera anew, as a screen does
    /// when it cuts to another subject.
    pub start_orbit_anew: bool,

    /// Seconds the probe has seen pass.
    pub elapsed: f64,
    /// The `dt` of every frame.
    pub steps: Vec<f64>,
    /// Presses of the button in the top bar.
    pub undone: usize,
    pub arrows: bool,
    pub playing: bool,
    pub time: f64,
    /// The value of the slider with a number field.
    pub speed: f64,
    pub answer: Option<Answer>,
    pub chosen: Option<usize>,
    /// Where presses on the view met the floor.
    pub floor_hits: Vec<DVec3>,
    /// The keys the probe saw go down, read from `ui.input` as a screen does.
    pub keys: Vec<Key>,
    /// In how many frames the probe saw a key held down.
    pub frames_with_a_key_down: usize,
    /// In how many frames the probe saw a pointer button go down anywhere
    /// in the window, read from `ui.input` without asking a widget.
    pub presses: usize,
    /// In how many frames the pointer was on the view, by the view's response.
    pub frames_on_view: usize,
    /// The paper of the last frame.
    pub shown: Option<Placed>,
}

impl Probe {
    pub fn new(camera: ProbeCamera) -> Self {
        Probe {
            tab: ProbeTab::default(),
            camera,
            animate_for: 0.0,
            claim_pointer: false,
            floating: false,
            asking: false,
            start_orbit_anew: false,
            elapsed: 0.0,
            steps: Vec::new(),
            undone: 0,
            arrows: true,
            playing: false,
            time: 2.4,
            speed: 6.0,
            answer: None,
            chosen: None,
            floor_hits: Vec::new(),
            keys: Vec::new(),
            frames_with_a_key_down: 0,
            presses: 0,
            frames_on_view: 0,
            shown: None,
        }
    }

    /// Where the paper is after the time the probe has seen.
    pub fn spot(&self) -> DVec3 {
        SPOT + DVec3::X * SPEED * self.elapsed.min(self.animate_for)
    }

    /// The side camera for a paper at `spot`.
    pub fn side_camera(spot: DVec3) -> Camera {
        Camera { eye: spot + DVec3::new(0.0, 0.2, 1.5), target: spot, fov_y: view::FIELD_OF_VIEW }
    }

    /// The ends of the probe's dashed line, relative to the paper.
    pub const LINE: [DVec3; 2] = [DVec3::new(-0.1, 0.05, 0.0), DVec3::new(0.1, 0.05, 0.0)];

    pub fn show(&mut self, ui: &mut Ui, frame: &ScreenFrame<'_, ProbeTab>) -> ScreenOutput {
        self.steps.push(frame.dt);
        self.elapsed += frame.dt;
        ui.input(|input| {
            self.keys.extend(input.events.iter().filter_map(|event| match event {
                egui::Event::Key { key, pressed: true, .. } => Some(*key),
                _ => None,
            }));
            self.frames_with_a_key_down += usize::from(!input.keys_down.is_empty());
            self.presses += usize::from(input.pointer.any_pressed());
        });
        self.frames_on_view += usize::from(frame.view.response.hovered());
        let animating = self.elapsed < self.animate_for;

        match frame.areas.panels {
            PanelAreas::Sides { left, right } => {
                widgets::panel(ui, "probe-left", left, |ui| self.values(ui));
                widgets::panel(ui, "probe-right", right, drawing);
            }
            PanelAreas::Sheet { tab, body: Some(body) } => {
                widgets::panel_body(ui, "probe-sheet", body, |ui| match tab {
                    ProbeTab::Values => self.values(ui),
                    ProbeTab::Drawing => drawing(ui),
                });
            }
            PanelAreas::Sheet { body: None, .. } => {}
        }
        widgets::row(ui, "probe-history", frame.areas.top_bar, |ui| {
            if widgets::icon_button(ui, TestId::new("probe-undo"), Icon::Undo, "Undo", true).clicked() {
                self.undone += 1;
            }
        });
        let height = widgets::metrics(ui).control_height;
        let timeline = widgets::bottom_strip(ui, "probe-timeline", frame.view.rect, height);
        let replay = widgets::time_slider(ui, "probe-replay", timeline, self.playing, &mut self.time, 5.1);
        if replay.toggled {
            self.playing = !self.playing;
        }

        let mut request = None;
        if self.floating {
            // Above the timeline, as the throw screen's cards stand (D116).
            let view = frame.view.rect.with_max_y(timeline.top() - 2.0 * theme::SPACE_4);
            widgets::overlay(ui, "probe-result", view, Align2::CENTER_BOTTOM, |ui| {
                let values = [("Distance", "12.4 m"), ("Time aloft", "3.1 s")];
                widgets::result_card(ui, &values, "A long, steady glide.", Some("Try a flatter throw."));
                if widgets::primary_button(ui, TestId::new("probe-again"), "Throw again", true).clicked() {
                    request = Some(Request::GoTo(Step::Throw));
                }
                if widgets::secondary_button(ui, TestId::new("probe-gallery"), "Other planes", true).clicked() {
                    request = Some(Request::OpenGallery);
                }
            });
            let at = view.left_top() + egui::vec2(24.0, 24.0);
            let choice = widgets::choice_list(ui, "probe-flap", at, "Which flap", &["Top flap", "Both flaps"]);
            self.chosen = choice.chosen.or(self.chosen);
            widgets::overlay_of_width(ui, "probe-height", view, Align2::RIGHT_CENTER, 96.0, |ui| {
                let scale =
                    Scale { band: Some(1.0..=2.5), marks: &[(2.0, "release"), (0.0, "floor")], ..Scale::default() };
                let upright = GaugeShape::Upright { height: 160.0 };
                widgets::scale_gauge(ui, "Height", 1.4, 0.0..=3.0, Unit::Metres, &scale, upright);
            });
            let focus = view.center();
            let lens = widgets::magnifier(ui, "probe-lens", focus, view);
            lens.line(focus - egui::vec2(30.0, 6.0), focus + egui::vec2(30.0, 6.0), Pen::VALLEY);
            lens.mark(focus, MarkKind::SnapTarget);
        }
        if self.asking {
            let answer = widgets::confirm_dialog(ui, "probe-discard", "Discard the later steps?", "Discard", "Keep");
            if answer.is_some() {
                self.answer = answer;
                self.asking = false;
            }
        }

        // Egui calls a press a drag once the pointer has moved a little;
        // where the press began is the pointer's press origin.
        let pressed: Option<Pos2> =
            ui.input(|input| input.pointer.press_origin()).filter(|_| frame.view.response.drag_started());
        if let Some(hit) = pressed.and_then(|pos| frame.view.ray(pos).hit_plane(DVec3::ZERO, DVec3::Y)) {
            self.floor_hits.push(hit);
        }

        // A geometry no one else owns, made for this frame.
        let folds = 1 + (self.elapsed * 4.0) as u32 % 3;
        let geometry = Arc::new(paper_fold::fixtures::weighted_plate(folds));
        let spot = self.spot();
        let pose = Pose::at(spot);
        let paper = Placed { geometry, pose };
        let mut scene = SceneContent { paper: Some(paper.clone()), ..SceneContent::default() };
        let [from, to] = Probe::LINE.map(|end| spot + end);
        scene.polyline(&[from, to], Pen::VALLEY);
        scene.marks.push(Mark { at: from, kind: MarkKind::Landmark });
        scene.marks.push(Mark { at: to, kind: MarkKind::SnapTarget });
        if self.arrows {
            scene.arrow(spot, spot + DVec3::Y * 0.1, Pen::INK, frame.view.projection.camera.eye);
        }
        let corner = spot + DVec3::new(0.0, 0.0, 0.1);
        scene.ghost = Some(Ghost {
            polygons: vec![vec![corner, corner + DVec3::X * 0.08, corner + DVec3::Z * 0.08]],
            tone: GhostTone::Allowed,
        });
        self.shown = Some(paper);

        let orbit = Orbit {
            subject: Bounds { centre: spot, radius: 0.15 },
            yaw: Angle::from_degrees(20.0),
            pitch: Angle::from_degrees(15.0),
            room: 1.5,
        };
        let camera = match self.camera {
            ProbeCamera::Side => CameraRequest::Set(Probe::side_camera(spot)),
            ProbeCamera::Orbit if std::mem::take(&mut self.start_orbit_anew) => CameraRequest::OrbitAnew(orbit),
            ProbeCamera::Orbit => CameraRequest::Orbit(orbit),
        };
        let pointer = if self.claim_pointer { Pointer::Screen } else { Pointer::Camera };
        ScreenOutput { scene, camera, pointer, animating, request }
    }

    fn values(&mut self, ui: &mut Ui) {
        widgets::panel_title(ui, "Values");
        widgets::toggle(ui, TestId::new("probe-arrows"), "Force arrows", &mut self.arrows);
        widgets::number_readout(ui, "Mass", &Unit::Grams.format(4.9));
        widgets::live_readout(ui, "Distance", &Unit::Metres.format(self.elapsed * SPEED));
        widgets::gauge(ui, "Angle of attack", 9.0, 0.0..=30.0, Unit::Degrees, Some((14.0, "stall")));
        widgets::gauge(ui, "Speed", 26.0, 0.0..=30.0, Unit::MetresPerSecond, Some((20.0, "too fast")));
        widgets::separator(ui);
        widgets::verdict(ui, "Nose-heavy: will dive", Tone::Problem);
        widgets::paragraph(ui, "The centre of mass lies ahead of the centre of lift.");
        widgets::note(ui, "Move it back with a smaller nose fold.");
        if widgets::secondary_button(ui, TestId::new("probe-ask"), "Discard steps", true).clicked() {
            self.asking = true;
        }
        widgets::separator(ui);
        let flies = Scale { band: Some(4.0..=9.0), marks: &[(3.0, "stall"), (12.0, "too fast")], ..Scale::default() };
        let id = TestId::new("probe-speed");
        widgets::number_slider(ui, id, "Throw speed", &mut self.speed, 1.0..=15.0, Unit::MetresPerSecond, &flies);
    }
}

fn drawing(ui: &mut Ui) {
    widgets::panel_title(ui, "Drawing");
    let canvas = widgets::graph_paper(ui, 168.0);
    let at = |x: f32, y: f32| canvas.rect.left_top() + egui::vec2(x, y);
    Pen::INK.paint(&canvas.painter, &[at(16.0, 24.0), at(200.0, 24.0)]);
    Pen::VALLEY.paint(&canvas.painter, &[at(16.0, 56.0), at(200.0, 56.0)]);
    Pen::MOUNTAIN.paint(&canvas.painter, &[at(16.0, 88.0), at(200.0, 88.0)]);
    Pen::MARKER.paint(&canvas.painter, &[at(16.0, 120.0), at(200.0, 120.0)]);
    widgets::paint_mark(&canvas.painter, at(16.0, 144.0), MarkKind::Landmark);
    widgets::paint_mark(&canvas.painter, at(48.0, 144.0), MarkKind::SnapTarget);
    widgets::paint_ghost(
        &canvas.painter,
        vec![at(96.0, 132.0), at(160.0, 132.0), at(128.0, 160.0)],
        GhostTone::Refused,
    );
    canvas.label(at(208.0, 24.0), Align2::LEFT_CENTER, "edge");
    widgets::axis_labels(&canvas, "x", "y");

    let glide = Scale {
        band: Some(4.0..=12.0),
        marks: &[(8.0, "best glide"), (9.0, "trim"), (14.0, "stall")],
        ..Scale::default()
    };
    widgets::scale_gauge(ui, "Angle of attack", 17.0, 0.0..=30.0, Unit::Degrees, &glide, GaugeShape::Across);
    let card = PlaneCard {
        kind: Some("Dart · 7 folds · 5.0 g"),
        description: Some("Step 3 cannot be folded."),
        tone: Tone::Problem,
        readouts: &[("Best distance", "12.4 m"), ("Time aloft", "3.1 s")],
        ..PlaneCard::named("Classic dart")
    };
    widgets::plane_card_with(ui, TestId::new("probe-card"), PictureState::Pending, &card);
}

#[cfg(test)]
mod tests;
