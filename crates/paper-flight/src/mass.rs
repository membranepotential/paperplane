//! The mass properties of paper: the mass, first moment and second moment
//! of thin triangles of uniform density, and the centre of mass and inertia
//! that follow from them.

use paper_geom::{DMat3, DVec3};

use crate::linalg::{outer, trace};

/// Mass, first moment and second moment `Σ ∫ r rᵀ dm` of a set of
/// triangles or points, in one frame: kg, kg·m, kg·m².
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Moments {
    pub mass: f64,
    pub first: DVec3,
    pub second: DMat3,
}

impl Moments {
    pub const ZERO: Moments = Moments { mass: 0.0, first: DVec3::ZERO, second: DMat3::ZERO };

    /// These moments and those of a thin triangle with the corners `a`,
    /// `b` and `c` and the mass `mass`, spread evenly over it.
    pub fn plus_triangle(self, [a, b, c]: [DVec3; 3], mass: f64) -> Moments {
        let s = a + b + c;
        Moments {
            mass: self.mass + mass,
            first: self.first + s * (mass / 3.0),
            second: self.second + (outer(a, a) + outer(b, b) + outer(c, c) + outer(s, s)) * (mass / 12.0),
        }
    }

    /// Centre of mass, metres.
    pub fn centre(&self) -> DVec3 {
        self.first / self.mass
    }

    /// Inertia about the centre of mass, kg·m².
    pub fn inertia(&self) -> DMat3 {
        let about_origin = DMat3::from_diagonal(DVec3::splat(trace(self.second))) - self.second;
        let c = self.centre();
        about_origin - (DMat3::from_diagonal(DVec3::splat(c.length_squared())) - outer(c, c)) * self.mass
    }
}
