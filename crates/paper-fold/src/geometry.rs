//! The folded plane as flat panels in 3D. This is what the flight simulation
//! and the renderer consume.

use paper_geom::{AREA_EPS, DVec2, DVec3};

use crate::Paper;

/// A side of the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperSide {
    /// The side that faces up while the sheet lies unfolded.
    Front,
    Back,
}

/// What an edge of a panel is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// Part of the boundary of the sheet.
    SheetEdge,
    /// A fold line, where the paper continues into another panel.
    Crease,
}

/// Why a set of corners is not a valid [`Panel`].
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum PanelError {
    #[error("a panel needs at least three corners, and one paper point per corner")]
    CornerCount,
    #[error("the corners span no area")]
    NoArea,
    #[error("corner {corner} lies {distance} m off the plane of the panel")]
    NotPlanar { corner: usize, distance: f64 },
    #[error("the panel is not convex at corner {corner}")]
    NotConvex { corner: usize },
    #[error("edge {edge} is {in_space} m long in space but {on_paper} m on the paper")]
    Stretched { edge: usize, in_space: f64, on_paper: f64 },
}

/// One flat piece of one layer of paper, placed in space.
///
/// Guaranteed by construction: planar, convex, with area, and exactly as large
/// in space as on the paper, because paper does not stretch.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    outline: Vec<DVec3>,
    paper_points: Vec<DVec2>,
    normal: DVec3,
    stack_rank: u32,
}

/// Largest allowed deviation, in metres, when a panel is checked for being
/// planar and unstretched. Looser than `LENGTH_EPS` because the corners went
/// through 3D rotations.
const PANEL_TOLERANCE: f64 = 1e-7;

impl Panel {
    /// `outline` holds the corners in the plane frame, counter-clockwise when
    /// seen from the side the layers stack toward. `paper_points` holds the
    /// same corners in paper coordinates. For `stack_rank` see
    /// [`Panel::stack_rank`].
    pub fn new(outline: Vec<DVec3>, paper_points: Vec<DVec2>, stack_rank: u32) -> Result<Self, PanelError> {
        let n = outline.len();
        if n < 3 || paper_points.len() != n {
            return Err(PanelError::CornerCount);
        }
        // Newell's method: the area vector of a closed polygon in space.
        let area_vector: DVec3 = (0..n).map(|i| outline[i].cross(outline[(i + 1) % n])).sum::<DVec3>() / 2.0;
        let normal =
            area_vector.try_normalize().filter(|_| area_vector.length() > AREA_EPS).ok_or(PanelError::NoArea)?;
        for (corner, point) in outline.iter().enumerate() {
            let distance = normal.dot(*point - outline[0]).abs();
            if distance > PANEL_TOLERANCE {
                return Err(PanelError::NotPlanar { corner, distance });
            }
        }
        for corner in 0..n {
            let (a, b, c) = (outline[corner], outline[(corner + 1) % n], outline[(corner + 2) % n]);
            if (b - a).cross(c - b).dot(normal) < -PANEL_TOLERANCE * ((b - a).length() + (c - b).length()) {
                return Err(PanelError::NotConvex { corner: (corner + 1) % n });
            }
        }
        for edge in 0..n {
            let in_space = outline[edge].distance(outline[(edge + 1) % n]);
            let on_paper = paper_points[edge].distance(paper_points[(edge + 1) % n]);
            if (in_space - on_paper).abs() > PANEL_TOLERANCE {
                return Err(PanelError::Stretched { edge, in_space, on_paper });
            }
        }
        Ok(Panel { outline, paper_points, normal, stack_rank })
    }

    /// The corners in the plane frame, in metres, at the middle of the paper's
    /// thickness. Counter-clockwise when seen from where [`Panel::normal`]
    /// points to.
    pub fn outline(&self) -> &[DVec3] {
        &self.outline
    }

    /// The corners in paper coordinates, in the same order as [`Panel::outline`].
    pub fn paper_points(&self) -> &[DVec2] {
        &self.paper_points
    }

    /// Unit vector across the panel. Layers stack in this direction: a panel
    /// with a higher [`Panel::stack_rank`] lies further along it.
    pub fn normal(&self) -> DVec3 {
        self.normal
    }

    /// The place of the panel in the stack while the plane lies pressed
    /// flat: the length of the longest pile of panels below it, each lying
    /// on the one before. Of two panels that overlap in the flat packet, the
    /// one with the higher rank lies above the other. The height itself is
    /// part of [`Panel::outline`]. Opening a fold turns its flap as one rigid
    /// body, so the panels of the flap keep their ranks and their distances.
    pub fn stack_rank(&self) -> u32 {
        self.stack_rank
    }

    /// The side of the paper that faces along [`Panel::normal`].
    pub fn facing(&self) -> PaperSide {
        let n = self.paper_points.len();
        let turning: f64 = (0..n).map(|i| self.paper_points[i].perp_dot(self.paper_points[(i + 1) % n])).sum();
        // A mirrored copy of the paper turns the other way.
        if turning > 0.0 { PaperSide::Front } else { PaperSide::Back }
    }

    /// Area in m².
    pub fn area(&self) -> f64 {
        self.triangles().map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0).sum()
    }

    /// Centre of area.
    pub fn centroid(&self) -> DVec3 {
        let weighted: DVec3 =
            self.triangles().map(|[a, b, c]| (a + b + c) / 3.0 * (b - a).cross(c - a).length() / 2.0).sum();
        weighted / self.area()
    }

    /// Triangles that together cover the panel. All share the first corner.
    pub fn triangles(&self) -> impl Iterator<Item = [DVec3; 3]> + '_ {
        let first = self.outline[0];
        self.outline[1..].windows(2).map(move |pair| [first, pair[0], pair[1]])
    }
}

/// A folded plane: every layer of paper as flat panels in space.
///
/// The plane frame: `+x` points to the nose, `+y` up, `+z` to the right wing.
/// The origin is arbitrary; the flight simulation finds the centre of mass.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaneGeometry {
    paper: Paper,
    panels: Vec<Panel>,
}

impl PlaneGeometry {
    pub fn new(paper: Paper, panels: Vec<Panel>) -> Self {
        PlaneGeometry { paper, panels }
    }

    pub fn paper(&self) -> &Paper {
        &self.paper
    }

    pub fn panels(&self) -> &[Panel] {
        &self.panels
    }

    /// Mass of one panel in kilograms.
    pub fn panel_mass(&self, panel: &Panel) -> f64 {
        self.paper.grammage.kg_per_m2() * panel.area()
    }

    /// Mass of all panels in kilograms. For a plane folded from a whole sheet
    /// this equals [`Paper::mass`].
    pub fn mass(&self) -> f64 {
        self.panels.iter().map(|panel| self.panel_mass(panel)).sum()
    }

    /// What the edge from corner `edge` to the next corner of `panel` is.
    /// Corners are counted around the panel, so corner `n` of a panel with
    /// `n` corners is corner 0 again.
    pub fn edge_kind(&self, panel: &Panel, edge: usize) -> EdgeKind {
        let points = panel.paper_points();
        let (a, b) = (points[edge % points.len()], points[(edge % points.len() + 1) % points.len()]);
        if self.paper.on_sheet_edge(a, b) { EdgeKind::SheetEdge } else { EdgeKind::Crease }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(paper_points: Vec<DVec2>) -> Result<Panel, PanelError> {
        let outline = vec![DVec3::ZERO, DVec3::Z * 0.1, DVec3::new(0.1, 0.0, 0.1), DVec3::X * 0.1];
        Panel::new(outline, paper_points, 0)
    }

    #[test]
    fn normal_follows_the_turning_direction() {
        let panel = square(vec![DVec2::ZERO, DVec2::X * 0.1, DVec2::ONE * 0.1, DVec2::Y * 0.1]).unwrap();
        assert!(panel.normal().distance(DVec3::Y) < 1e-12);
        assert_eq!(panel.facing(), PaperSide::Front);
        assert!((panel.area() - 0.01).abs() < 1e-15);
        assert!(panel.centroid().distance(DVec3::new(0.05, 0.0, 0.05)) < 1e-12);
    }

    #[test]
    fn mirrored_paper_shows_its_back() {
        let panel = square(vec![DVec2::ZERO, DVec2::Y * 0.1, DVec2::ONE * 0.1, DVec2::X * 0.1]).unwrap();
        assert_eq!(panel.facing(), PaperSide::Back);
    }

    #[test]
    fn stretched_paper_is_rejected() {
        let result = square(vec![DVec2::ZERO, DVec2::X * 0.2, DVec2::new(0.2, 0.1), DVec2::Y * 0.1]);
        assert!(matches!(result, Err(PanelError::Stretched { edge: 0, .. })));
    }

    #[test]
    fn bent_panels_are_rejected() {
        let outline = vec![DVec3::ZERO, DVec3::Z * 0.1, DVec3::new(0.1, 0.01, 0.1), DVec3::X * 0.1];
        let paper = vec![DVec2::ZERO, DVec2::X * 0.1, DVec2::ONE * 0.1, DVec2::Y * 0.1];
        assert!(matches!(Panel::new(outline, paper, 0), Err(PanelError::NotPlanar { .. })));
    }
}
