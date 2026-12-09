//! The M1 stage: one hand-made plane in the hall, an orbit camera and a small
//! panel. The fold and throw stages replace it in M2.

use paper_fold::{PlaneGeometry, fixtures};
use paper_geom::{Angle, DVec3};
use paper_render::{Colour, Exaggeration, OrbitCamera, OverlayLine, PlacedPlane, Pose, Scene};

use crate::gesture::CameraMove;

/// Where the plane hangs: just past the throw line, at hip height, low enough
/// that its shadow shows in the start view.
const PLANE_POSITION: DVec3 = DVec3::new(0.6, 0.7, 0.0);
/// Orbit speed of a drag.
const RADIANS_PER_PIXEL: f64 = 0.006;
/// Zoom of one notch of the mouse wheel.
const ZOOM_PER_NOTCH: f64 = 0.9;
/// Length of the axis cross that marks the plane's origin.
const AXIS_LENGTH: f64 = 0.05;

/// The hand-made planes from `paper_fold::fixtures`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fixture {
    Dart,
    FlatSheet,
    /// The small plate with its leading edge folded back this many times.
    WeightedPlate(u32),
}

impl Fixture {
    pub fn geometry(self) -> PlaneGeometry {
        match self {
            Fixture::Dart => fixtures::dart(),
            Fixture::FlatSheet => fixtures::flat_sheet(),
            Fixture::WeightedPlate(folds) => fixtures::weighted_plate(folds),
        }
    }
}

#[derive(Debug)]
pub struct Viewer {
    pub fixture: Fixture,
    /// How many times thicker than real the paper is drawn.
    exaggeration: f64,
    pub orbit: OrbitCamera,
    show_axes: bool,
    /// Smoothed time between frames, in seconds.
    frame_time: Option<f64>,
}

impl Default for Viewer {
    fn default() -> Self {
        Viewer {
            fixture: Fixture::Dart,
            exaggeration: 4.0,
            orbit: OrbitCamera::new(PLANE_POSITION, 0.8, Angle::from_degrees(-30.0), Angle::from_degrees(14.0)),
            show_axes: false,
            frame_time: None,
        }
    }
}

impl Viewer {
    /// The frame to draw. The plane's geometry is borrowed from the caller,
    /// who builds it with [`Fixture::geometry`].
    pub fn scene<'a>(&self, geometry: &'a PlaneGeometry, overlay: &'a [OverlayLine]) -> Scene<'a> {
        let plane = PlacedPlane {
            geometry,
            pose: Pose::at(PLANE_POSITION),
            exaggeration: Exaggeration::new(self.exaggeration).unwrap_or(Exaggeration::NONE),
        };
        Scene { camera: self.orbit.camera(), plane: Some(plane), overlay }
    }

    /// The overlay lines: an axis cross at the plane's origin when switched on.
    pub fn overlay(&self) -> Vec<OverlayLine> {
        if !self.show_axes {
            return Vec::new();
        }
        let axis = |direction: DVec3, colour: Colour| OverlayLine {
            from: PLANE_POSITION,
            to: PLANE_POSITION + direction * AXIS_LENGTH,
            colour,
            width: 2.0,
        };
        vec![
            axis(DVec3::X, Colour::from_srgb8(214, 72, 52)),
            axis(DVec3::Y, Colour::from_srgb8(84, 160, 74)),
            axis(DVec3::Z, Colour::from_srgb8(64, 110, 200)),
        ]
    }

    pub fn move_camera(&mut self, change: CameraMove) {
        match change {
            CameraMove::Orbit(drag) => self.orbit.orbit(
                Angle::from_radians(-drag.x * RADIANS_PER_PIXEL),
                Angle::from_radians(drag.y * RADIANS_PER_PIXEL),
            ),
            CameraMove::Zoom(factor) => self.orbit.zoom(factor),
        }
    }

    /// Zoom by mouse wheel notches; positive scrolls away from the user.
    pub fn scroll(&mut self, notches: f64) {
        self.orbit.zoom(ZOOM_PER_NOTCH.powf(notches));
    }

    /// The panel: choice of plane, paper thickness, frame time.
    pub fn ui(&mut self, ctx: &egui::Context, adapter: &str) {
        let dt = f64::from(ctx.input(|input| input.unstable_dt));
        self.frame_time = Some(self.frame_time.map_or(dt, |smoothed| smoothed + (dt - smoothed) * 0.05));

        egui::Window::new("paperplane").default_pos([12.0, 12.0]).resizable(false).show(ctx, |ui| {
            ui.label("Plane");
            ui.radio_value(&mut self.fixture, Fixture::Dart, "Dart");
            ui.radio_value(&mut self.fixture, Fixture::FlatSheet, "Flat sheet");
            let plate = matches!(self.fixture, Fixture::WeightedPlate(_));
            if ui.radio(plate, "Weighted plate").clicked() && !plate {
                self.fixture = Fixture::WeightedPlate(3);
            }
            if let Fixture::WeightedPlate(folds) = &mut self.fixture {
                ui.add(egui::Slider::new(folds, 0..=8).text("folds"));
            }
            ui.separator();
            ui.add(egui::Slider::new(&mut self.exaggeration, 1.0..=20.0).text("thickness ×"));
            ui.checkbox(&mut self.show_axes, "Axes");
            ui.separator();
            if let Some(seconds) = self.frame_time {
                ui.monospace(format!("frame {:5.1} ms", seconds * 1000.0));
            }
            ui.small(adapter);
        });
    }
}
