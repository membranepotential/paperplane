//! The panels as the stiffness check sees them: in the body frame, with the
//! map between the unfolded sheet and space.

use paper_fold::Panel;
use paper_geom::{DMat2, DVec2, DVec3};

/// One panel in the body frame, and how its paper coordinates map to space.
#[derive(Debug, Clone)]
pub(super) struct PanelFrame {
    /// The corners in the body frame, in the order of the panel.
    pub corners: Vec<DVec3>,
    /// The same corners on the unfolded sheet.
    pub paper: Vec<DVec2>,
    pub normal: DVec3,
    /// Centre of area, body frame.
    pub centroid: DVec3,
    /// m².
    pub area: f64,
    /// Where the unit vectors along the paper's `x` and `y` axes point in
    /// space. Paper does not stretch, so the map is a rigid motion, possibly
    /// mirrored.
    axes: [DVec3; 2],
}

impl PanelFrame {
    /// `center_of_mass` is in the plane frame of the panel.
    pub fn new(panel: &Panel, center_of_mass: DVec3) -> PanelFrame {
        let corners: Vec<DVec3> = panel.outline().iter().map(|&c| c - center_of_mass).collect();
        let paper = panel.paper_points().to_vec();
        // Two edges from the first corner that span the panel well: the first
        // edge and the corner furthest off its line.
        let first = paper[1] - paper[0];
        let far = (2..paper.len())
            .max_by(|&a, &b| {
                first.perp_dot(paper[a] - paper[0]).abs().total_cmp(&first.perp_dot(paper[b] - paper[0]).abs())
            })
            .unwrap_or(2);
        let on_paper = DMat2::from_cols(first, paper[far] - paper[0]).inverse();
        let in_space = [corners[1] - corners[0], corners[far] - corners[0]];
        let image = |unit: DVec2| {
            let weights = on_paper * unit;
            in_space[0] * weights.x + in_space[1] * weights.y
        };
        PanelFrame {
            axes: [image(DVec2::X), image(DVec2::Y)],
            normal: panel.normal(),
            centroid: panel.centroid() - center_of_mass,
            area: panel.area(),
            corners,
            paper,
        }
    }

    /// A point on the unfolded sheet, placed in space with this panel.
    pub fn to_space(&self, point: DVec2) -> DVec3 {
        let offset = point - self.paper[0];
        self.corners[0] + self.axes[0] * offset.x + self.axes[1] * offset.y
    }

    /// A direction in the plane of the panel, as a direction on the
    /// unfolded sheet.
    pub fn to_paper(&self, direction: DVec3) -> DVec2 {
        DVec2::new(direction.dot(self.axes[0]), direction.dot(self.axes[1]))
    }

    /// Triangles that together cover the panel. All share the first corner.
    pub fn triangles(&self) -> impl Iterator<Item = [DVec3; 3]> + '_ {
        let first = self.corners[0];
        self.corners[1..].windows(2).map(move |pair| [first, pair[0], pair[1]])
    }
}
