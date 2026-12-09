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

impl Paper {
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
    pub fn outline(&self) -> ConvexPolygon {
        ConvexPolygon::rect(self.size.width, self.size.height)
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
    fn sheet_edges_are_recognised() {
        let paper = Paper::A4_80;
        assert!(paper.on_sheet_edge(DVec2::new(0.0, 0.1), DVec2::new(0.0, 0.2)));
        assert!(paper.on_sheet_edge(DVec2::new(0.05, 0.297), DVec2::new(0.2, 0.297)));
        assert!(!paper.on_sheet_edge(DVec2::new(0.0, 0.1), DVec2::new(0.21, 0.1)));
    }
}
