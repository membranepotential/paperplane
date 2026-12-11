//! The 3D view of a step: where its scene takes place, the camera moves
//! from the pointer, and what becomes of a screen's scene: lines for the
//! renderer, marks and the ghost painted on top.

use egui::{Pos2, Rect, Ui};
use paper_geom::DVec3;
use paper_render::{Camera, LinePattern, OverlayLine, Setting, ViewRect};

use crate::screen::{Placed, Projection, SceneContent, SceneLine, WORK_SPOT};
use crate::state::{FoldView, Stage};
use crate::ui::layout::Layout;
use crate::ui::pen::Dash;
use crate::ui::registry;
use crate::ui::theme;
use crate::ui::widgets;
use crate::view::{self, Framing, ViewOffset};

/// The camera behind the gallery, and of the first frame of every screen:
/// from the throw line down the hall.
pub(super) const HALL_CAMERA: Camera =
    Camera { eye: DVec3::new(-2.0, 1.6, 0.0), target: DVec3::new(6.0, 1.2, 0.0), fov_y: view::FIELD_OF_VIEW };

/// Camera moves from the pointer on the 3D view: one finger or the mouse
/// turns, two fingers move and zoom, the wheel zooms.
pub(super) fn navigate(offset: &mut ViewOffset, ui: &Ui, response: &egui::Response, framing: &Framing, view: Rect) {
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
pub(super) fn view_rect(layout: &Layout) -> ViewRect {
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
pub(super) fn paint_on_view(ui: &Ui, view: Rect, projection: &Projection, scene: &SceneContent) {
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
pub(super) fn overlay_lines(lines: &[SceneLine], projection: &Projection, pixels_per_point: f32) -> Vec<OverlayLine> {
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
pub(super) fn setting(stage: &Stage) -> Setting {
    match stage {
        Stage::Fold(FoldView::Flat) => Setting::Workbench,
        _ => Setting::Hall,
    }
}

/// How far the shell moves what a screen returns: from [`WORK_SPOT`] on the
/// floor onto the setting's work surface, or not at all in the hall.
pub(super) fn floor_shift(setting: Setting) -> DVec3 {
    setting.work_surface().map_or(DVec3::ZERO, |surface| surface - WORK_SPOT)
}

pub(super) fn moved(camera: Camera, by: DVec3) -> Camera {
    Camera { eye: camera.eye + by, target: camera.target + by, ..camera }
}

/// A screen's scene moved by `by`, everything in it alike.
pub(super) fn shifted(scene: SceneContent, by: DVec3) -> SceneContent {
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
