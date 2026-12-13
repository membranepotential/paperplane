//! Pointing at the shaped plane (D114): where a window position falls on
//! the paper of the plane, and where a place of the finished packet shows
//! on it.
//!
//! A bend line is defined on the finished packet, but the player marks it
//! on the plane as it stands in the view. The line of sight meets a panel
//! of the plane; the panel's own placing ([`Lay`]) turns the place into a
//! point of the sheet, and the packet turns that into a place of the
//! packet. The other way, a place of the packet is one point of the sheet
//! per layer, so it shows on the plane once per layer: of those the viewer
//! sees, the pointer takes the one nearest to it.

use std::cell::RefCell;
use std::collections::HashMap;

use egui::{Pos2, Ui};
use paper_fold::{Packet, Panel, PaperPoint, ViewFrom};
use paper_geom::{DVec2, DVec3, Line2};

use super::gesture::Grip;
use super::orient::Laid;
use super::pick::Anchor;
use crate::screen::{MarkKind, Ray, ViewInput};
use crate::ui::pen::Pen;
use crate::ui::widgets;

/// Paper this far behind the paper the viewer sees still counts as seen,
/// in metres: the layers of a stack lie a paper's thickness apart, and they
/// share their places on the packet.
const SEEN_BEHIND: f64 = 1e-3;

/// How many pieces a line of the sheet is drawn in on the plane: enough to
/// follow a panel's edge where the line crosses it.
const LINE_PIECES: usize = 32;

/// A panel of the plane as the view shows it.
struct Shown {
    laid: Laid,
    /// A corner and the normal, in the world.
    corner: DVec3,
    normal: DVec3,
}

/// One showing of a place of the packet on the plane, seen by the viewer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Image {
    pub world: DVec3,
    pub window: Pos2,
    /// The point of the sheet that shows there: the layer's own.
    pub paper: PaperPoint,
}

/// The shaped plane in the view, for the pointer.
pub struct Aim<'a> {
    packet: &'a Packet,
    view: &'a ViewInput,
    /// Where the plane's frame lies in the world.
    spot: DVec3,
    panels: Vec<Shown>,
    /// Of the images of a place, the one nearest to this is taken.
    pointer: Option<Pos2>,
    /// The images of the places asked for in this frame.
    images: RefCell<HashMap<[u64; 2], Vec<Image>>>,
}

impl std::fmt::Debug for Aim<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Aim").field("spot", &self.spot).field("panels", &self.panels.len()).finish_non_exhaustive()
    }
}

impl<'a> Aim<'a> {
    /// The plane of `panels`, whose frame lies at `spot`, folded into
    /// `packet`, in `view`, with the pointer at `pointer`.
    pub fn new(panels: &[Panel], spot: DVec3, packet: &'a Packet, view: &'a ViewInput, pointer: Option<Pos2>) -> Self {
        let panels = panels
            .iter()
            .filter_map(|panel| {
                Some(Shown { laid: Laid::of(panel)?, corner: spot + *panel.outline().first()?, normal: panel.normal() })
            })
            .collect();
        Aim { packet, view, spot, panels, pointer, images: RefCell::default() }
    }

    /// Where the line of sight first meets the paper: how far along it, and
    /// the point of the sheet there.
    fn hit(&self, ray: &Ray) -> Option<(f64, DVec2)> {
        self.panels
            .iter()
            .filter_map(|panel| {
                let at = ray.hit_plane(panel.corner, panel.normal)?;
                let paper = panel.laid.lay.paper_of(at - self.spot);
                panel.laid.paper.contains(paper).then(|| ((at - ray.origin).dot(ray.direction), paper))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The point of the sheet under a window position. `None` beside the plane.
    pub fn paper_at(&self, pointer: Pos2) -> Option<DVec2> {
        self.hit(&self.view.ray(pointer)).map(|(_, paper)| paper)
    }

    /// The place of the packet under a window position.
    pub fn on_packet(&self, pointer: Pos2) -> Option<DVec2> {
        self.packet.locate(PaperPoint(self.paper_at(pointer)?))
    }

    /// Where a point of the sheet is in the world. `None` off the plane.
    pub fn world(&self, paper: DVec2) -> Option<DVec3> {
        self.panels.iter().find_map(|panel| panel.laid.place(paper)).map(|at| self.spot + at)
    }

    /// Where a point of the world shows in the window, if the viewer sees it.
    fn seen(&self, world: DVec3) -> Option<Pos2> {
        let window = self.view.to_screen(world)?;
        let ray = self.view.ray(window);
        let distance = (world - ray.origin).dot(ray.direction);
        let first = self.hit(&ray).map_or(f64::INFINITY, |(first, _)| first);
        (first >= distance - SEEN_BEHIND).then_some(window)
    }

    /// The images of a place of the packet that the viewer sees: one per
    /// layer there.
    pub fn images(&self, on_packet: DVec2) -> Vec<Image> {
        let key = [on_packet.x.to_bits(), on_packet.y.to_bits()];
        if let Some(images) = self.images.borrow().get(&key) {
            return images.clone();
        }
        let images: Vec<Image> = self
            .packet
            .layers_at(on_packet, ViewFrom::Above)
            .iter()
            .filter_map(|layer| {
                let world = self.world(layer.point.0)?;
                Some(Image { world, window: self.seen(world)?, paper: layer.point })
            })
            .collect();
        self.images.borrow_mut().insert(key, images.clone());
        images
    }

    /// Where a place of the packet shows in the window: of its images the
    /// viewer sees, the one nearest to the pointer.
    pub fn to_window(&self, on_packet: DVec2) -> Option<Pos2> {
        match self.pointer {
            Some(pointer) => self.nearest(on_packet, pointer).map(|image| image.window),
            None => self.images(on_packet).first().map(|image| image.window),
        }
    }

    /// The point of the sheet of the layer that the player took at a place
    /// of the packet with the pointer at `pointer`: of its images, the one
    /// nearest to the pointer.
    pub fn layer(&self, on_packet: DVec2, pointer: Pos2) -> Option<PaperPoint> {
        self.nearest(on_packet, pointer).map(|image| image.paper)
    }

    fn nearest(&self, on_packet: DVec2, pointer: Pos2) -> Option<Image> {
        let images = self.images(on_packet).into_iter();
        images.min_by(|a, b| a.window.distance(pointer).total_cmp(&b.window.distance(pointer)))
    }

    /// The pieces of a line of the packet on the plane, in the world: on
    /// every layer it crosses.
    pub fn line(&self, line: &Line2) -> Vec<[DVec3; 2]> {
        self.on_paper(line).into_iter().flat_map(|(from, to)| self.pieces(from, to)).collect()
    }

    /// The line of the packet on the sheet: one segment per layer it
    /// crosses, from point to point of the sheet.
    pub fn on_paper(&self, line: &Line2) -> Vec<(DVec2, DVec2)> {
        on_sheet(self.packet, line)
    }

    /// A segment of the sheet on the plane, in the world.
    pub fn pieces(&self, from: DVec2, to: DVec2) -> Vec<[DVec3; 2]> {
        pieces(|at| self.world(at), from, to)
    }

    /// The round lens over a finger that drags a point (D114): the edges of
    /// the plane the viewer sees, the points, the one aimed at, and `lines`.
    pub fn lens(&self, ui: &Ui, finger: Pos2, landmarks: &[Anchor], aimed: Option<Grip>, lines: &[([DVec3; 2], Pen)]) {
        let lens = widgets::magnifier(ui, "fold-lens", finger, self.view.rect);
        let stroke = |[from, to]: [DVec3; 2], pen: Pen| {
            if let Some((from, to)) = self.view.to_screen(from).zip(self.view.to_screen(to)) {
                lens.line(from, to, pen);
            }
        };
        for panel in &self.panels {
            for (from, to) in panel.laid.paper.edges() {
                let ends = [self.world(from), self.world(to), self.world((from + to) / 2.0)];
                if let [Some(from), Some(to), Some(middle)] = ends
                    && self.seen(middle).is_some()
                {
                    stroke([from, to], Pen::INK);
                }
            }
        }
        for &(piece, pen) in lines {
            stroke(piece, pen);
        }
        for anchor in landmarks {
            for image in self.images(anchor.on_packet) {
                lens.mark(image.window, MarkKind::Landmark);
            }
        }
        if let Some(Grip::Point(anchor)) = aimed
            && let Some(at) = self.to_window(anchor.on_packet)
        {
            lens.mark(at, MarkKind::SnapTarget);
        }
    }
}

/// A line of `packet` on the sheet: one segment per layer it crosses, from
/// point to point of the sheet.
pub fn on_sheet(packet: &Packet, line: &Line2) -> Vec<(DVec2, DVec2)> {
    packet
        .facets()
        .iter()
        .filter_map(|facet| {
            let (enter, exit) = facet.packet_outline().line_interval(line)?;
            let to_paper = facet.placement.inverse();
            Some((to_paper.apply(line.at(enter)), to_paper.apply(line.at(exit))))
        })
        .collect()
}

/// The line of the sheet from `from` to `to` in the pieces that lie on the
/// plane, where `place` puts a point of the sheet in the world.
pub fn pieces(place: impl Fn(DVec2) -> Option<DVec3>, from: DVec2, to: DVec2) -> Vec<[DVec3; 2]> {
    let points: Vec<Option<DVec3>> =
        (0..=LINE_PIECES).map(|at| place(from.lerp(to, at as f64 / LINE_PIECES as f64))).collect();
    points
        .windows(2)
        .filter_map(|pair| match pair {
            [Some(a), Some(b)] => Some([*a, *b]),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use paper_fold::{Preset, build};

    use super::*;
    use crate::fold_stage::orient::Lay;

    /// The way back from a panel's plane to its paper gives the point the
    /// way there started from.
    #[test]
    fn a_point_of_the_paper_comes_back_from_its_place() {
        let geometry = build(&Preset::ClassicDart.program()).expect("the dart shapes");
        for panel in geometry.panels() {
            let lay = Lay::of(panel).expect("a panel has area");
            let middle = panel.paper_points().iter().sum::<DVec2>() / panel.paper_points().len() as f64;
            assert!(lay.paper_of(lay.place(middle)).distance(middle) < 1e-9);
        }
    }
}
