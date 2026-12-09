//! The pens every line of the interface is drawn with, in the drawings on
//! graph paper and in the 3D view alike (D18 "Colour"): a colour, a weight
//! and a dash pattern from the theme. A screen picks a pen; it never names a
//! colour or a width.

use egui::{Color32, Painter, Pos2, Shape, Stroke};
use paper_fold::CreaseKind;

use crate::ui::theme;

/// The colours a line can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Ink,
    Pencil,
    Grid,
    Valley,
    Mountain,
    Marker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Thin,
    Regular,
    Bold,
}

/// Dash patterns of origami diagrams: a valley fold is dashed, a mountain
/// fold dash-dot (D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dash {
    Solid,
    Dashed,
    DashDot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pen {
    pub ink: Ink,
    pub weight: Weight,
    pub dash: Dash,
}

impl Pen {
    /// Outlines, the newest crease, the path of the current flight.
    pub const INK: Pen = Pen::new(Ink::Ink, Weight::Regular, Dash::Solid);
    pub const INK_BOLD: Pen = Pen::new(Ink::Ink, Weight::Bold, Dash::Solid);
    /// Guide creases, earlier flights, the previewed throw arc.
    pub const PENCIL: Pen = Pen::new(Ink::Pencil, Weight::Thin, Dash::Solid);
    pub const VALLEY: Pen = Pen::new(Ink::Valley, Weight::Regular, Dash::Dashed);
    pub const MOUNTAIN: Pen = Pen::new(Ink::Mountain, Weight::Regular, Dash::DashDot);
    /// What stops a fold: the preview of a refused fold, the facet in the way.
    pub const PROBLEM: Pen = Pen::new(Ink::Mountain, Weight::Bold, Dash::Solid);
    /// A highlight behind ink, such as the creases of the selected step.
    pub const MARKER: Pen = Pen::new(Ink::Marker, Weight::Bold, Dash::Solid);

    pub const fn new(ink: Ink, weight: Weight, dash: Dash) -> Pen {
        Pen { ink, weight, dash }
    }

    /// The pen of a crease in a drawing: valley dashed blue, mountain
    /// dash-dot red, guide thin pencil.
    pub fn crease(kind: CreaseKind) -> Pen {
        match kind {
            CreaseKind::Valley => Pen::VALLEY,
            CreaseKind::Mountain => Pen::MOUNTAIN,
            CreaseKind::Guide => Pen::PENCIL,
        }
    }

    pub fn colour(self) -> Color32 {
        match self.ink {
            Ink::Ink => theme::INK,
            Ink::Pencil => theme::PENCIL,
            Ink::Grid => theme::GRID,
            Ink::Valley => theme::VALLEY,
            Ink::Mountain => theme::MOUNTAIN,
            Ink::Marker => theme::MARKER,
        }
    }

    /// Width in points.
    pub fn width(self) -> f32 {
        match self.weight {
            Weight::Thin => theme::GUIDE_WIDTH,
            Weight::Regular => theme::CREASE_WIDTH,
            Weight::Bold => theme::NEWEST_CREASE_WIDTH,
        }
    }

    pub fn stroke(self) -> Stroke {
        Stroke::new(self.width(), self.colour())
    }

    /// The dash pattern in points: the length of each dash and of the gap
    /// after it, repeated. Empty for a solid line.
    pub fn pattern(self) -> &'static [(f32, f32)] {
        match self.dash {
            Dash::Solid => &[],
            Dash::Dashed => &theme::VALLEY_DASH,
            Dash::DashDot => &theme::MOUNTAIN_DASH,
        }
    }

    /// Draws the open path through `points`.
    pub fn paint(self, painter: &Painter, points: &[Pos2]) {
        let pattern = self.pattern();
        if pattern.is_empty() {
            painter.add(Shape::line(points.to_vec(), self.stroke()));
        } else {
            let dashes: Vec<f32> = pattern.iter().map(|(dash, _)| *dash).collect();
            let gaps: Vec<f32> = pattern.iter().map(|(_, gap)| *gap).collect();
            painter.extend(Shape::dashed_line_with_offset(points, self.stroke(), &dashes, &gaps, 0.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creases_keep_their_dash_pattern_so_meaning_never_rests_on_colour() {
        assert_eq!(Pen::crease(CreaseKind::Valley).dash, Dash::Dashed);
        assert_eq!(Pen::crease(CreaseKind::Mountain).dash, Dash::DashDot);
        assert_ne!(Pen::VALLEY.pattern(), Pen::MOUNTAIN.pattern());
    }
}
