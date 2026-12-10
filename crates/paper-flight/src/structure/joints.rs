//! Where the paper of two panels continues into each other: the stretches of
//! edge that two panels share on the unfolded sheet. The sheet is one piece,
//! so two panels that touch on the sheet are joined by paper there, whatever
//! the folds did to them in space.

use paper_geom::{Angle, DVec2, DVec3};

use super::panel::PanelFrame;

/// Paper points closer than this, in metres, to the line of an edge lie on
/// it. Looser than `LENGTH_EPS` because the corners went through many folds;
/// it matches the tolerance of `paper-fold` for the corners of a panel.
const ON_EDGE: f64 = 1e-7;

/// Two panels that share less than this, in metres, of edge only touch at a
/// corner.
const SHORTEST_JOINT: f64 = 1e-6;

/// A fold closed further than this is folded back: its two layers lie on
/// each other. Such layers slip against each other when the stack bends
/// (research note 07, "Stacked layers"), so they do not form one section.
const FOLDED_BACK: Angle = Angle::from_degrees(10.0);

/// A fold opened to within this of half a turn is flat: the paper runs on.
/// Matches the half degree within which the force model groups panels into
/// one surface.
const FLAT: Angle = Angle::from_degrees(0.5);

/// A stretch of edge that two panels share on the sheet.
#[derive(Debug, Clone)]
pub(crate) struct Joint {
    pub panels: [usize; 2],
    /// The two ends of the stretch in the body frame.
    pub ends: [DVec3; 2],
    /// Angle between the two panels at the joint: half a turn where the paper
    /// runs on flat, zero where it is folded back onto itself.
    pub opening: Angle,
}

impl Joint {
    pub fn length(&self) -> f64 {
        self.ends[0].distance(self.ends[1])
    }

    /// True if the two panels form one wall of a cross-section across the
    /// joint: the paper runs on flat or turns at an angle. Panels folded
    /// back onto each other slip and stay two walls.
    pub fn joins_walls(&self) -> bool {
        self.opening > FOLDED_BACK
    }

    /// True if the paper runs on flat across the joint: the two panels are
    /// one flat piece of paper.
    pub fn is_flat(&self) -> bool {
        self.opening.degrees() > 180.0 - FLAT.degrees()
    }

    /// Unit vector along the joint.
    pub fn direction(&self) -> DVec3 {
        (self.ends[1] - self.ends[0]).normalize()
    }
}

/// Every joint between the panels.
pub(crate) fn joints(frames: &[PanelFrame]) -> Vec<Joint> {
    let boxes: Vec<(DVec2, DVec2)> = frames
        .iter()
        .map(|f| f.paper.iter().fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), &p| (lo.min(p), hi.max(p))))
        .collect();
    let mut found = Vec::new();
    for i in 0..frames.len() {
        for j in i + 1..frames.len() {
            let (a, b) = (boxes[i], boxes[j]);
            let apart = (a.0 - b.1).max_element() > ON_EDGE || (b.0 - a.1).max_element() > ON_EDGE;
            if !apart {
                found
                    .extend(shared_edges(&frames[i], &frames[j]).map(|(start, end)| joint(frames, [i, j], start, end)));
            }
        }
    }
    found
}

/// The stretches of edge, in paper coordinates, that the two panels share.
pub(crate) fn shared_edges<'a>(a: &'a PanelFrame, b: &'a PanelFrame) -> impl Iterator<Item = (DVec2, DVec2)> + 'a {
    let edges = |f: &'a PanelFrame| (0..f.paper.len()).map(move |k| (f.paper[k], f.paper[(k + 1) % f.paper.len()]));
    edges(a).flat_map(move |(start, end)| {
        edges(b).filter_map(move |(other_start, other_end)| {
            let length = start.distance(end);
            let along = (end - start) / length;
            let off_line = |p: DVec2| along.perp_dot(p - start).abs() > ON_EDGE;
            if off_line(other_start) || off_line(other_end) {
                return None;
            }
            let (t0, t1) = (along.dot(other_start - start), along.dot(other_end - start));
            let (low, high) = (t0.min(t1).max(0.0), t0.max(t1).min(length));
            (high - low > SHORTEST_JOINT).then(|| (start + along * low, start + along * high))
        })
    })
}

fn joint(frames: &[PanelFrame], panels: [usize; 2], start: DVec2, end: DVec2) -> Joint {
    // The direction from the joint into each panel, in its own plane.
    let inward = |frame: &PanelFrame| {
        let (a, b) = (frame.to_space(start), frame.to_space(end));
        let across = frame.normal.cross(b - a).normalize();
        if (frame.centroid - a).dot(across) < 0.0 { -across } else { across }
    };
    let (first, second) = (&frames[panels[0]], &frames[panels[1]]);
    let cosine = inward(first).dot(inward(second)).clamp(-1.0, 1.0);
    // The layers of a stack lie a little apart, so the two panels place the
    // joint a little apart too; it lies between them.
    let place = |p: DVec2| (first.to_space(p) + second.to_space(p)) / 2.0;
    Joint { panels, ends: [place(start), place(end)], opening: Angle::from_radians(cosine.acos()) }
}
