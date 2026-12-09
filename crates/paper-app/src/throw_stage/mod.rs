//! The throw screen: the Throw step of D18.
//!
//! # Entry point
//!
//! ```text
//! pub fn show(
//!     ui: &mut egui::Ui,
//!     frame: &ScreenFrame<'_, ThrowTab>,
//!     stage: &mut ThrowStage,
//!     state: &mut ThrowState,
//! ) -> ScreenOutput
//! ```
//!
//! The shell calls [`show`] once per frame while the throw stage is open.
//! The screen:
//!
//! - gets the plane as a [`FlightReady`] inside [`ThrowStage`]. A
//!   `FlightReady` exists only for a program that folds and shapes, so this
//!   screen never sees a broken plane. The stage is made anew each time the
//!   player enters Throw, and dropped when they leave;
//! - keeps what should survive leaving and coming back (throw settings,
//!   earlier flights, the open sheet tab) in [`ThrowState`];
//! - fills `frame.areas` with `ui::widgets`: both side panels or the open
//!   sheet tab, the tool row (the replay bar) and the hint line;
//! - may claim the pointer on the 3D view (`claims_pointer`), and returns
//!   overlay lines: the throw arc, the trail, force arrows.
//!
//! The flight itself (`ThrowStage::Flying`, `ThrowStage::Landed` of the
//! architecture doc) and the camera that follows the plane come with the
//! throw screen. What is shown now is a placeholder for judging the layout.

pub mod text;

use egui::Ui;

use crate::plane::FlightReady;
use crate::screen::{PanelAreas, ScreenFrame, ScreenOutput};
use crate::ui::registry::TestId;
use crate::ui::theme;
use crate::ui::widgets::{self, Tab, Tone, Unit};

/// The tabs of the pull-up sheet on a phone.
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
    pub fn new(plane: FlightReady) -> Self {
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
    _stage: &mut ThrowStage,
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
    ScreenOutput::default()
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
        widgets::number_readout(ui, label, text::NO_VALUE);
    }
    widgets::separator(ui);
    widgets::panel_title(ui, text::FLIGHT_RECORD);
    let canvas = widgets::graph_paper(ui, theme::DRAWING_HEIGHT);
    widgets::axis_labels(&canvas, text::DISTANCE_AXIS, text::HEIGHT_AXIS);
}
