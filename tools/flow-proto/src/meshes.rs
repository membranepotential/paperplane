//! Test surfaces. Body frame as in paper-flight: `+x` toward the nose, `+y`
//! up (the plate normal), `+z` toward the right wing.

use crate::uvlm::Grid;
use glam::DVec3;

/// Which edges shed a wake.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shedding {
    /// Trailing edge only: the classic lattice for attached flow.
    Trailing,
    /// Trailing edge and side edges.
    TrailingAndSides,
    /// Every free edge.
    All,
}

impl Shedding {
    pub fn name(self) -> &'static str {
        match self {
            Shedding::Trailing => "te",
            Shedding::TrailingAndSides => "te+sides",
            Shedding::All => "all",
        }
    }
}

/// A flat rectangle in the plane `y = 0`, leading edge at `x = chord / 2`.
/// Rows run from the leading to the trailing edge. Edge order of the grid:
/// leading edge, left side, trailing edge, right side.
pub fn rectangle(chord: f64, span: f64, nc: usize, ns: usize, shed: Shedding) -> Grid {
    rectangle_with_fence(chord, span, nc, ns, shed, 0.0)
}

/// As `rectangle`; a leading edge that sheds gets a fence of the given
/// length in panel chords.
pub fn rectangle_with_fence(chord: f64, span: f64, nc: usize, ns: usize, shed: Shedding, fence: f64) -> Grid {
    let sides = shed != Shedding::Trailing;
    // A side edge that sheds nothing ends a quarter of a panel width before
    // the tip (Hough's rule), as in the lattice of paper-flight.
    let lattice_span = if sides { span } else { span * (1.0 - 0.5 / ns as f64) };
    let mut nodes = Vec::new();
    for i in 0..=nc {
        for j in 0..=ns {
            nodes.push(DVec3::new(
                chord * (0.5 - i as f64 / nc as f64),
                0.0,
                lattice_span * (0.5 - j as f64 / ns as f64),
            ));
        }
    }
    Grid { ni: nc, nj: ns, nodes, shed: [shed == Shedding::All, sides, true, sides], fence: [fence, 0.0, 0.0, 0.0] }
}

/// A flat delta wing in the plane `y = 0`: apex at `x = chord`, trailing
/// edge at `x = 0`. The swept leading edges are the two side edges of the
/// grid.
pub fn delta(chord: f64, span: f64, nc: usize, ns: usize, shed: Shedding) -> Grid {
    delta_with_fence(chord, span, nc, ns, shed, 0.0)
}

/// As `delta`; the swept leading edges get a fence of the given length in
/// local panel widths.
pub fn delta_with_fence(chord: f64, span: f64, nc: usize, ns: usize, shed: Shedding, fence: f64) -> Grid {
    let mut nodes = Vec::new();
    for i in 0..=nc {
        let t = i as f64 / nc as f64;
        for j in 0..=ns {
            nodes.push(DVec3::new(chord * (1.0 - t), 0.0, 0.5 * span * t * (1.0 - 2.0 * j as f64 / ns as f64)));
        }
    }
    let sides = shed != Shedding::Trailing;
    Grid { ni: nc, nj: ns, nodes, shed: [false, sides, true, sides], fence: [0.0, fence, 0.0, fence] }
}
