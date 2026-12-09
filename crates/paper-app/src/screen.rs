//! What the shell hands a screen each frame, and what the screen hands back.
//! The two screens, `fold_stage` and `throw_stage`, share these types.

use egui::{Pos2, Rect, Response};
use paper_geom::DVec3;
use paper_render::{Camera, OverlayLine, ViewRect};

use crate::ui::widgets::Tab;

/// One frame for a screen whose pull-up sheet has tabs of type `T`.
#[derive(Debug)]
pub struct ScreenFrame<'a, T: Tab> {
    pub areas: Areas<T>,
    pub view: &'a ViewInput,
    /// Seconds since the last frame.
    pub dt: f64,
}

/// The places of the layout a screen fills.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Areas<T: Tab> {
    pub panels: PanelAreas<T>,
    /// The bottom row of tools. The shell has drawn its background.
    pub tool_row: Rect,
    /// The hint line. The screen writes it with `widgets::hint_line`.
    pub hint: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelAreas<T: Tab> {
    /// Wide layout: a panel on each side. The screen draws both with
    /// `widgets::panel`.
    Sides { left: Rect, right: Rect },
    /// Narrow layout: the content of tab `tab` of the pull-up sheet, inside
    /// the sheet the shell has drawn. `None` while the sheet is closed.
    Sheet { tab: T, body: Option<Rect> },
}

/// The 3D view in this frame.
#[derive(Debug)]
pub struct ViewInput {
    /// Pointer input on the free part of the view: drags, clicks, hover.
    /// The shell turns the camera with it unless the screen claims it.
    pub response: Response,
    pub camera: Camera,
    /// Where the camera's picture is fitted, in the whole window.
    pub view_rect: ViewRect,
    /// The whole window, in points.
    pub screen: Rect,
}

impl ViewInput {
    /// Where a world point appears on screen, in points. `None` behind the camera.
    pub fn to_screen(&self, point: DVec3) -> Option<Pos2> {
        let aspect = f64::from(self.screen.width() / self.screen.height());
        let ndc = self.camera.to_ndc_in(point, self.view_rect, aspect)?;
        let x = (ndc.x + 1.0) / 2.0 * f64::from(self.screen.width());
        let y = (1.0 - ndc.y) / 2.0 * f64::from(self.screen.height());
        Some(self.screen.min + egui::vec2(x as f32, y as f32))
    }
}

/// What a screen hands back to the shell.
#[derive(Debug, Default)]
pub struct ScreenOutput {
    /// Lines drawn into the 3D scene: fold previews, throw arcs, trails.
    pub overlay: Vec<OverlayLine>,
    /// True if the screen used this frame's pointer input on the view, for
    /// example to fold the sheet. The shell then leaves the camera alone.
    pub claims_pointer: bool,
}
