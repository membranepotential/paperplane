//! The plane gallery: the start screen of D18 "The plane gallery", which the
//! plane button in the top bar opens too.
//!
//! # Entry point
//!
//! ```text
//! pub fn show(
//!     ui: &mut egui::Ui,
//!     frame: &GalleryFrame<'_>,
//!     state: &mut GalleryState,
//!     current: Option<Origin>,
//! ) -> GalleryOutput
//! ```
//!
//! The shell calls [`show`] once per frame while the gallery is open, after
//! it has drawn the top bar and covered the rest of the window with paper.
//! The contract is described in the README, section "Screens", and in
//! [`crate::screen`]. In short, the gallery:
//!
//! - fills `frame.area` with `ui::widgets`, one [`widgets::plane_card`] per
//!   entry of [`Origin::all`];
//! - gets `current`, the entry that the plane being built still is, to mark
//!   it. A plane the player has changed, or one from a file, is none of the
//!   entries;
//! - asks for the picture of each plane with `frame.pictures`, and says
//!   what the picture shows: the paper, where it lies, and the camera;
//! - returns the plane the player chose; the shell opens it in the Fold
//!   step;
//! - keeps what should survive between visits in [`GalleryState`].
//!
//! What is shown now is a placeholder: every plane as a card with its
//! picture, name, kind and one line of description, in rows that wrap. The
//! designed gallery replaces it.

pub mod text;

use std::sync::Arc;

use egui::{Ui, Vec2};
use paper_geom::{Angle, DVec3};
use paper_render::Pose;

use crate::pictures::PictureScene;
use crate::plane::{FlightReady, Origin, Plane};
use crate::screen::{GalleryFrame, GalleryOutput, Placed};
use crate::ui::registry::TestId;
use crate::ui::widgets;
use crate::ui::{text as shell_text, theme};
use crate::view::{Bounds, Orbit, ViewOffset};

/// Where the plane of a picture hangs: at hip height, clear of the walls.
const SPOT: DVec3 = DVec3::new(1.2, 0.7, 0.0);
/// How much room a picture leaves around its plane: 1 fits it exactly.
const ROOM: f64 = 1.25;

/// What the gallery keeps between visits. Nothing yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GalleryState {}

/// Draws the gallery for one frame. See the module documentation.
pub fn show(
    ui: &mut Ui,
    frame: &GalleryFrame<'_>,
    _state: &mut GalleryState,
    current: Option<Origin>,
) -> GalleryOutput {
    let mut output = GalleryOutput::default();
    let area = frame.area.shrink(theme::SPACE_3);
    widgets::panel_body(ui, "gallery", area, |ui| {
        widgets::panel_title(ui, text::TITLE);
        // Rows that wrap, with the cards of a row aligned at their tops.
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true), |ui| {
            let size = Vec2::new(theme::PLANE_CARD_WIDTH, theme::PLANE_CARD_PICTURE);
            for origin in Origin::all() {
                let picture = frame.pictures.get(origin, size, || picture(origin, f64::from(size.x / size.y)));
                let id = TestId::prefixed("plane", origin.id());
                let name = shell_text::origin_name(origin);
                let kind = shell_text::origin_kind(origin);
                let description = Some(shell_text::origin_description(origin));
                if widgets::plane_card(ui, id, picture, name, kind, description, current == Some(origin)).clicked() {
                    output.open = Some(origin);
                }
            }
        });
    });
    output
}

/// What the picture of a plane shows: the shaped plane from the front left,
/// or the flat packet if the plane cannot be shaped.
fn picture(origin: Origin, aspect: f64) -> PictureScene {
    let plane = Plane::new(origin);
    let geometry = plane.flight_ready().ok().map(FlightReady::geometry).or(plane.flat());
    let pose = Pose::at(SPOT);
    let subject = geometry
        .and_then(|geometry| Bounds::of(geometry, pose))
        .unwrap_or(Bounds { centre: SPOT, radius: plane.program().paper.size.height / 2.0 });
    let orbit = Orbit { subject, yaw: Angle::from_degrees(-38.0), pitch: Angle::from_degrees(24.0), room: ROOM };
    let paper = geometry.map(|geometry| Placed { geometry: Arc::clone(geometry), pose });
    PictureScene { paper, camera: ViewOffset::default().camera(&orbit.framing(aspect)) }
}
