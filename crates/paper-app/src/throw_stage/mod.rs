//! The throw screen: the Throw step of D18.
//!
//! # Entry points
//!
//! ```text
//! pub const TOP_BAR_BUTTONS: usize
//! pub fn show(
//!     ui: &mut egui::Ui,
//!     frame: &ScreenFrame<'_, ThrowTab>,
//!     stage: &mut ThrowStage,
//!     state: &mut ThrowState,
//! ) -> ScreenOutput
//! impl ThrowStage { pub fn enter(plane: FlightReady, state: &mut ThrowState) -> ThrowStage }
//! ```
//!
//! The shell calls [`show`] once per frame while the Throw step is open. The
//! contract is described in the README, section "Screens", and in
//! [`crate::screen`]. In short, this screen:
//!
//! - gets the plane as a [`FlightReady`] inside [`ThrowStage`]. A
//!   `FlightReady` exists only for a program that folds and shapes, so this
//!   screen never sees a broken plane. The shell builds the stage with
//!   [`ThrowStage::enter`] each time the player enters Throw, and drops it
//!   when they leave;
//! - keeps what should survive leaving and coming back (throw settings,
//!   earlier flights, the open sheet tab) in [`ThrowState`]. `enter` gets
//!   that state too, for example to drop the flights of another plane;
//! - fills `frame.areas` with `ui::widgets`: both side panels or the open
//!   sheet tab, the tool row (the replay bar) and the hint line;
//! - returns what the 3D view shows: the plane and where it is, lines (the
//!   throw arc, the trail, force arrows), and the camera: the shell's orbit
//!   camera around the plane, or one it places itself. It sets `animating`
//!   while a flight or a replay runs.
//!
//! The flight itself (`ThrowStage::Flying`, `ThrowStage::Landed` of the
//! architecture doc) comes with the throw screen. What is shown now is a
//! placeholder for judging the layout.

pub mod text;

use std::sync::Arc;

use egui::Ui;
use paper_geom::{Angle, DVec3};
use paper_render::Pose;

use crate::plane::FlightReady;
use crate::screen::{CameraRequest, PanelAreas, Placed, SceneContent, ScreenFrame, ScreenOutput};
use crate::ui::registry::TestId;
use crate::ui::theme;
use crate::ui::widgets::{self, Tab, Tone, Unit};
use crate::view::{Bounds, Orbit};

/// How many buttons this screen puts into the top bar.
pub const TOP_BAR_BUTTONS: usize = 0;

/// At the throw line, in the thrower's right hand at shoulder height.
const THROW_SPOT: DVec3 = DVec3::new(0.0, 1.5, 0.25);
/// The camera stays this many times farther back than a tight fit, so the
/// hall shows ahead of the plane.
const ROOM: f64 = 2.6;

/// The tabs of the sheet on a phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThrowTab {
    #[default]
    Throw,
    Flight,
}

impl Tab for ThrowTab {
    const ALL: &'static [ThrowTab] = &[ThrowTab::Throw, ThrowTab::Flight];

    fn label(self) -> &'static str {
        text::tab(self)
    }

    fn test_id(self) -> TestId {
        TestId::new(match self {
            ThrowTab::Throw => "tab-throw",
            ThrowTab::Flight => "tab-flight",
        })
    }
}

/// The throw stage while it is open.
#[derive(Debug, Clone, PartialEq)]
pub enum ThrowStage {
    /// Setting up the throw.
    Aiming { plane: FlightReady },
}

impl ThrowStage {
    /// The stage as the player enters the Throw step with `plane`. `state`
    /// is what the screen kept from earlier visits.
    pub fn enter(plane: FlightReady, _state: &mut ThrowState) -> Self {
        ThrowStage::Aiming { plane }
    }

    pub fn plane(&self) -> &FlightReady {
        match self {
            ThrowStage::Aiming { plane } => plane,
        }
    }
}

/// What the throw screen keeps between visits.
#[derive(Debug, Clone, PartialEq)]
pub struct ThrowState {
    pub tab: ThrowTab,
    /// Launch speed in metres per second.
    pub speed: f64,
    /// Above the horizon, in degrees.
    pub angle: f64,
    /// Of the nose against the flight direction, in degrees.
    pub tilt: f64,
}

impl Default for ThrowState {
    fn default() -> Self {
        ThrowState { tab: ThrowTab::default(), speed: 6.0, angle: 5.0, tilt: 0.0 }
    }
}

/// Draws the throw screen for one frame. See the module documentation.
pub fn show(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, ThrowTab>,
    stage: &mut ThrowStage,
    state: &mut ThrowState,
) -> ScreenOutput {
    match frame.areas.panels {
        PanelAreas::Sides { left, right } => {
            widgets::panel(ui, "throw-left", left, |ui| {
                widgets::panel_title(ui, text::THROW);
                throw_controls(ui, state);
            });
            widgets::panel(ui, "throw-right", right, |ui| {
                widgets::panel_title(ui, text::FLIGHT);
                flight(ui);
            });
        }
        PanelAreas::Sheet { tab, body: Some(body) } => {
            widgets::panel_body(ui, "throw-sheet", body, |ui| match tab {
                ThrowTab::Throw => throw_controls(ui, state),
                ThrowTab::Flight => flight(ui),
            });
        }
        PanelAreas::Sheet { body: None, .. } => {}
    }
    widgets::tool_row(ui, "throw-tools", frame.areas.tool_row, |ui| {
        widgets::tool_button(ui, TestId::new("replay"), text::REPLAY, false, false);
    });
    widgets::hint_line(ui, frame.areas.hint, text::NOT_YET, Tone::Guide);
    let (scene, camera) = scene(stage);
    ScreenOutput::new(scene, camera)
}

/// The plane in the thrower's hand, seen over the shoulder, down the hall.
fn scene(stage: &ThrowStage) -> (SceneContent, CameraRequest) {
    let geometry = stage.plane().geometry();
    let pose = Pose::at(THROW_SPOT);
    let subject = Bounds::of(geometry, pose).unwrap_or(Bounds { centre: THROW_SPOT, radius: 0.0 });
    let orbit = Orbit { subject, yaw: Angle::from_degrees(14.0), pitch: Angle::from_degrees(9.0), room: ROOM };
    let paper = Placed { geometry: Arc::clone(geometry), pose };
    (SceneContent { paper: Some(paper), ..SceneContent::default() }, CameraRequest::Orbit(orbit))
}

fn throw_controls(ui: &mut Ui, state: &mut ThrowState) {
    widgets::labelled_slider(
        ui,
        TestId::new("throw-speed"),
        text::SPEED,
        &mut state.speed,
        1.0..=15.0,
        Unit::MetresPerSecond,
    );
    widgets::labelled_slider(
        ui,
        TestId::new("throw-angle"),
        text::ANGLE,
        &mut state.angle,
        -30.0..=45.0,
        Unit::Degrees,
    );
    widgets::labelled_slider(ui, TestId::new("throw-tilt"), text::TILT, &mut state.tilt, -20.0..=20.0, Unit::Degrees);
    ui.add_space(theme::SPACE_2);
    widgets::primary_button(ui, TestId::new("throw"), text::THROW, false);
}

fn flight(ui: &mut Ui) {
    for label in [text::DISTANCE, text::TIME, text::SPEED, text::ANGLE_OF_ATTACK] {
        widgets::live_readout(ui, label, text::NO_VALUE);
    }
    widgets::separator(ui);
    widgets::panel_title(ui, text::FLIGHT_RECORD);
    let canvas = widgets::graph_paper(ui, theme::DRAWING_HEIGHT);
    widgets::axis_labels(&canvas, text::DISTANCE_AXIS, text::HEIGHT_AXIS);
}
