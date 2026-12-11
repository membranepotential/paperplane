//! The timber hall the planes fly in: one definition for the flight, which
//! ends where a plane meets it, and for the picture, which draws it
//! (decision D93 of the flight docs).
//!
//! The cross-section is the same along the whole hall: low side walls, then
//! half an ellipse of roof that joins them without a kink. Arched beams
//! follow that section every bay, and purlins run along the hall under the
//! roof. Lengths are in metres, in the world frame: `+X` down the hall,
//! `+Y` up, `+Z` to the thrower's right, the floor at `Y = 0`, the thrower
//! at `X = 0` in the middle of the width. A point of the cross-section is a
//! [`DVec2`] of (`Z`, `Y`).

use crate::{Angle, DVec2};

/// The cross-section of a beam.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam {
    /// How far the beam reaches into the hall from the surface it is fixed
    /// to.
    pub depth: f64,
    /// Its thickness across the hall's surface: along the hall for an
    /// arch, along the roof for a purlin.
    pub width: f64,
}

/// The shape of the hall. Plain numbers: the flight checks them before a
/// flight starts, and [`HALL`] is the hall of the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hall {
    /// `X` of the back wall, behind the thrower. Negative.
    pub start: f64,
    /// `X` of the far wall. Positive.
    pub end: f64,
    /// From the middle of the width to a side wall.
    pub half_width: f64,
    /// Height of the side walls, where the roof begins.
    pub wall_height: f64,
    /// Height of the roof's ridge above the top of the side walls: the
    /// vertical half axis of the roof's ellipse. The horizontal one is
    /// [`Hall::half_width`].
    pub rise: f64,
    /// Distance between two arches along the hall.
    pub bay: f64,
    /// The arches: one every [`Hall::bay`], from the floor along the side
    /// walls and the roof to the floor on the other side; none at the end
    /// walls.
    pub arch: Beam,
    /// The purlins, which run the whole length of the hall under the roof.
    pub purlin: Beam,
    /// Where the purlins sit on the roof, as angles on its ellipse (see
    /// [`Hall::roof_point`]).
    pub purlin_angles: [Angle; 6],
}

/// The long timber hall of the game (D14): 120 m long, 30 m wide, 15 m to
/// the ridge, with 9 m behind the throw line. The world record of about
/// 77 m fits inside.
pub const HALL: Hall = Hall {
    start: -9.0,
    end: 111.0,
    half_width: 15.0,
    wall_height: 4.0,
    rise: 11.0,
    bay: 6.0,
    arch: Beam { depth: 0.55, width: 0.24 },
    purlin: Beam { depth: 0.3, width: 0.18 },
    purlin_angles: [
        Angle::from_degrees(8.0),
        Angle::from_degrees(40.0),
        Angle::from_degrees(68.0),
        Angle::from_degrees(112.0),
        Angle::from_degrees(140.0),
        Angle::from_degrees(172.0),
    ],
};

impl Hall {
    /// Height of the ridge above the floor.
    pub fn ridge_height(&self) -> f64 {
        self.wall_height + self.rise
    }

    /// The point of the roof at `angle` on its ellipse: 0° at the top of
    /// the right side wall (`+Z`), 90° at the ridge, 180° at the top of the
    /// left one.
    pub fn roof_point(&self, angle: Angle) -> DVec2 {
        let (sin, cos) = angle.radians().sin_cos();
        DVec2::new(self.half_width * cos, self.wall_height + self.rise * sin)
    }

    /// The unit normal of the roof at `angle`, pointing into the hall. At
    /// 0° and 180° it is the normal of the side wall below: wall and roof
    /// join without a kink.
    pub fn roof_inward(&self, angle: Angle) -> DVec2 {
        let (sin, cos) = angle.radians().sin_cos();
        -DVec2::new(cos / self.half_width, sin / self.rise).normalize()
    }

    /// `X` of every arch, from the back wall to the far wall.
    pub fn arches(&self) -> impl Iterator<Item = f64> + '_ {
        self.arches_between(f64::NEG_INFINITY, f64::INFINITY)
    }

    /// `X` of the arches whose middle lies from `low` to `high`.
    pub fn arches_between(&self, low: f64, high: f64) -> impl Iterator<Item = f64> + '_ {
        let bays = ((self.end - self.start) / self.bay).round();
        // The arches are numbered from 1 to `bays - 1`; 0 and `bays` would
        // stand in the end walls.
        let first = ((low - self.start) / self.bay).ceil().max(1.0);
        let last = ((high - self.start) / self.bay).floor().min(bays - 1.0);
        let count = if last >= first { (last - first) as usize + 1 } else { 0 };
        (0..count).map(move |k| self.start + (first + k as f64) * self.bay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roof_joins_the_side_walls_and_reaches_the_ridge() {
        let right = HALL.roof_point(Angle::ZERO);
        assert!((right - DVec2::new(HALL.half_width, HALL.wall_height)).length() < 1e-12);
        assert!((HALL.roof_inward(Angle::ZERO) + DVec2::X).length() < 1e-12);
        let ridge = HALL.roof_point(Angle::from_degrees(90.0));
        assert!((ridge - DVec2::new(0.0, HALL.ridge_height())).length() < 1e-12);
        assert!((HALL.roof_inward(Angle::from_degrees(90.0)) + DVec2::Y).length() < 1e-12);
        // The inward normal is perpendicular to the roof.
        let (a, b) = (Angle::from_degrees(40.0), Angle::from_degrees(40.001));
        let along = HALL.roof_point(b) - HALL.roof_point(a);
        assert!(along.normalize().dot(HALL.roof_inward(a)).abs() < 1e-4);
    }

    #[test]
    fn the_arches_stand_one_bay_apart_between_the_end_walls() {
        let all: Vec<f64> = HALL.arches().collect();
        assert_eq!(all.len(), 19);
        assert_eq!((all[0], all[18]), (-3.0, 105.0));
        assert_eq!(HALL.arches_between(-3.0, 9.0).collect::<Vec<_>>(), [-3.0, 3.0, 9.0]);
        assert_eq!(HALL.arches_between(3.1, 8.9).count(), 0);
        assert_eq!(HALL.arches_between(-100.0, -4.0).count(), 0);
        assert_eq!(HALL.arches_between(104.0, 1e9).collect::<Vec<_>>(), [105.0]);
    }
}
