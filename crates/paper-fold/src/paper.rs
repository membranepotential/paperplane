use std::ops::RangeInclusive;

use paper_geom::{ConvexPolygon, DVec2, Grammage, LENGTH_EPS, Thickness};
use serde::{Deserialize, Serialize};

/// Width and height of the unfolded sheet, in metres.
///
/// Paper coordinates have their origin in one corner of the sheet, `x` along
/// the width and `y` along the height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SheetSize {
    pub width: f64,
    pub height: f64,
}

impl SheetSize {
    /// ISO 216 A4, portrait.
    pub const A4: SheetSize = SheetSize { width: 0.210, height: 0.297 };
    /// US Letter, portrait.
    pub const LETTER: SheetSize = SheetSize { width: 0.2159, height: 0.2794 };

    pub fn area(&self) -> f64 {
        self.width * self.height
    }
}

/// The sheet the plane is folded from.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Paper {
    pub size: SheetSize,
    pub grammage: Grammage,
    pub thickness: Thickness,
}

/// Why a [`Paper`] cannot be folded.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum PaperError {
    #[error(
        "a sheet of {width} m by {height} m: each side must be between {} m and {} m",
        Paper::SIDE_RANGE.start(),
        Paper::SIDE_RANGE.end()
    )]
    Size { width: f64, height: f64 },
    #[error(
        "a paper weight of {gsm} g/m²: it must be between {} and {} g/m²",
        Paper::GRAMMAGE_RANGE.start(),
        Paper::GRAMMAGE_RANGE.end()
    )]
    Grammage { gsm: f64 },
    #[error(
        "a paper thickness of {mm} mm: it must be between {} and {} mm",
        Paper::THICKNESS_RANGE.start(),
        Paper::THICKNESS_RANGE.end()
    )]
    Thickness { mm: f64 },
}

impl Paper {
    /// The side lengths a sheet may have, in metres: from a slip of paper to
    /// a poster. The fold engine works with fixed tolerances around a
    /// nanometre, which fit sheets of this size.
    pub const SIDE_RANGE: RangeInclusive<f64> = 0.02..=2.0;
    /// The paper weights a sheet may have, in g/m²: from tissue paper to
    /// thick cardboard.
    pub const GRAMMAGE_RANGE: RangeInclusive<f64> = 10.0..=2000.0;
    /// The thicknesses a sheet may have, in millimetres.
    pub const THICKNESS_RANGE: RangeInclusive<f64> = 0.01..=5.0;

    /// Checks that the sheet has a size, a weight and a thickness that the
    /// fold engine can work with. A number that is not finite fails too.
    pub fn validate(&self) -> Result<(), PaperError> {
        let SheetSize { width, height } = self.size;
        if !(Paper::SIDE_RANGE.contains(&width) && Paper::SIDE_RANGE.contains(&height)) {
            return Err(PaperError::Size { width, height });
        }
        if !Paper::GRAMMAGE_RANGE.contains(&self.grammage.gsm()) {
            return Err(PaperError::Grammage { gsm: self.grammage.gsm() });
        }
        if !Paper::THICKNESS_RANGE.contains(&self.thickness.mm()) {
            return Err(PaperError::Thickness { mm: self.thickness.mm() });
        }
        Ok(())
    }

    /// Ordinary copy paper.
    pub const A4_80: Paper =
        Paper { size: SheetSize::A4, grammage: Grammage::from_gsm(80.0), thickness: Thickness::from_mm(0.1) };

    /// The heaviest paper the Guinness rules allow.
    pub const A4_100: Paper =
        Paper { size: SheetSize::A4, grammage: Grammage::from_gsm(100.0), thickness: Thickness::from_mm(0.125) };

    /// Mass of the whole sheet in kilograms.
    pub fn mass(&self) -> f64 {
        self.grammage.kg_per_m2() * self.size.area()
    }

    /// The sheet as a polygon in paper coordinates.
    ///
    /// For a paper that fails [`Paper::validate`], each side is first brought
    /// into [`Paper::SIDE_RANGE`], so that the result is a rectangle in any case.
    pub fn outline(&self) -> ConvexPolygon {
        // `clamp` passes a NaN on, `max` and `min` do not.
        let side = |length: f64| length.max(*Paper::SIDE_RANGE.start()).min(*Paper::SIDE_RANGE.end());
        ConvexPolygon::rect(side(self.size.width), side(self.size.height))
    }

    /// True if the point lies on the sheet, its edges included.
    pub fn contains(&self, point: DVec2) -> bool {
        (-LENGTH_EPS..=self.size.width + LENGTH_EPS).contains(&point.x)
            && (-LENGTH_EPS..=self.size.height + LENGTH_EPS).contains(&point.y)
    }

    /// True if both points lie on the same edge of the sheet, so the segment
    /// between them is part of the sheet's boundary and not a crease.
    pub fn on_sheet_edge(&self, a: DVec2, b: DVec2) -> bool {
        let near = |value: f64, target: f64| (value - target).abs() < LENGTH_EPS;
        (near(a.x, 0.0) && near(b.x, 0.0))
            || (near(a.x, self.size.width) && near(b.x, self.size.width))
            || (near(a.y, 0.0) && near(b.y, 0.0))
            || (near(a.y, self.size.height) && near(b.y, self.size.height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_a4_sheet_of_copy_paper_weighs_five_grams() {
        assert!((Paper::A4_80.mass() - 0.0049896).abs() < 1e-9);
    }

    #[test]
    fn a_paper_out_of_range_is_refused() {
        assert_eq!(Paper::A4_80.validate(), Ok(()));
        assert_eq!(Paper::A4_100.validate(), Ok(()));
        let sized = |width, height| Paper { size: SheetSize { width, height }, ..Paper::A4_80 };
        for (width, height) in
            [(0.0, 0.297), (-0.21, 0.297), (0.21, f64::NAN), (f64::INFINITY, 0.297), (0.21, 5.0), (1e-30, 0.297)]
        {
            assert!(matches!(sized(width, height).validate(), Err(PaperError::Size { .. })), "{width} by {height}");
            // The outline is a rectangle all the same.
            assert!(sized(width, height).outline().area() > 0.0);
        }
        let heavy = Paper { grammage: Grammage::from_gsm(5000.0), ..Paper::A4_80 };
        assert_eq!(heavy.validate(), Err(PaperError::Grammage { gsm: 5000.0 }));
        let thin = Paper { thickness: Thickness::from_mm(0.001), ..Paper::A4_80 };
        assert_eq!(thin.validate(), Err(PaperError::Thickness { mm: 0.001 }));
    }

    #[test]
    fn sheet_edges_are_recognised() {
        let paper = Paper::A4_80;
        assert!(paper.on_sheet_edge(DVec2::new(0.0, 0.1), DVec2::new(0.0, 0.2)));
        assert!(paper.on_sheet_edge(DVec2::new(0.05, 0.297), DVec2::new(0.2, 0.297)));
        assert!(!paper.on_sheet_edge(DVec2::new(0.0, 0.1), DVec2::new(0.21, 0.1)));
    }
}
