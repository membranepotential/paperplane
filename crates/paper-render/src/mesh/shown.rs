//! How thick the paper is drawn ([`Shown`]): its real thickness times the
//! exaggeration, and the darkened band beside a layer lying on a face, which
//! grows with it. The mesh and the frame uniform both take them from here.

use crate::Exaggeration;

/// The paper as it is drawn: thicker than it is by the exaggeration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shown {
    /// The shown thickness, in metres.
    thickness: f64,
    factor: f64,
}

impl Shown {
    /// Paper of `thickness` metres, drawn with `exaggeration`.
    pub(crate) fn new(thickness: f64, exaggeration: Exaggeration) -> Self {
        Shown { thickness: thickness * exaggeration.factor(), factor: exaggeration.factor() }
    }

    /// The shown thickness, in metres.
    pub(crate) fn thickness(self) -> f64 {
        self.thickness
    }

    /// How many times thicker than the paper it is drawn.
    pub(crate) fn factor(self) -> f64 {
        self.factor
    }

    /// The shown thickness of `layers` layers that lie on each other without
    /// a gap.
    pub(crate) fn of_layers(self, layers: u32) -> f64 {
        f64::from(layers) * self.thickness
    }

    /// Half the shown thickness: how far each face lies from the middle of
    /// its layer.
    pub(crate) fn half(self) -> f64 {
        self.thickness / 2.0
    }

    /// Width of the darkened band beside the edge of a layer lying on a face,
    /// in metres: a little more than a millimetre plus a few shown
    /// thicknesses, so the band grows with the step it stands for.
    pub(crate) fn band(self) -> f64 {
        0.0012 + 4.0 * self.thickness
    }
}
