//! The numbers of the stiffness check, their limits, and why the check
//! cannot answer.

use paper_fold::SheetSize;
use paper_geom::{Angle, DVec2};

use crate::SimulationError;

/// The numbers of the stiffness check, with their sources. The defaults are
/// for copy paper of 80 g/m².
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StiffnessParams {
    /// Apparent bending modulus `12·D/t³` along the machine direction, Pa.
    /// The bending stiffness of one layer is `D = E·t³/12` with the
    /// thickness `t` of the [`paper_fold::Paper`]. Research note 07 converts
    /// data sheets of 80 g/m² copy paper to `D` = 3.7e-4 N·m (machine) and
    /// 1.8e-4 N·m (cross); this modulus gives that `D` for the 0.1 mm of
    /// [`paper_fold::Paper::A4_80`]. Heavier paper is thicker and stiffer
    /// with the cube of its thickness: 0.125 mm gives 7.2e-4 N·m, while the
    /// only 100 g/m² data sheet says at least 5.7e-4 N·m.
    pub modulus_machine: f64,
    /// Apparent bending modulus across the machine direction, Pa. See
    /// [`StiffnessParams::modulus_machine`].
    pub modulus_cross: f64,
    /// Which side of the sheet the fibres run along. Research note 07: most
    /// A4 copy paper is "long grain".
    pub machine_direction: MachineDirection,
    /// Stiffness of a crease in one layer, N: torque per radian per metre of
    /// crease. Research note 07 proposes 0.015 N for copy paper (range 0.01
    /// to 0.05 N), from one measurement on paper (Pradier et al. 2016, via
    /// Filipov et al. 2017). A fold line through `n` layers has `n` creases.
    pub crease_stiffness: f64,
    /// A member whose far end turns further than this folds up (D17, start
    /// value 30°). At most 45°: the beam formulas take the shape of a member
    /// as unchanged, which is far from true beyond that.
    pub fold_limit: Angle,
}

impl Default for StiffnessParams {
    fn default() -> Self {
        StiffnessParams {
            modulus_machine: 3.7e-4 * 12.0 / 1e-12,
            modulus_cross: 1.8e-4 * 12.0 / 1e-12,
            machine_direction: MachineDirection::LongSide,
            crease_stiffness: 0.015,
            fold_limit: Angle::from_degrees(30.0),
        }
    }
}

impl StiffnessParams {
    /// Paper `times` as stiff as this: both bending moduli and the creases
    /// scaled alike, the limit of folding up kept. The one rule by which the
    /// screen's slider and `paper-cli --stiffness` change the paper
    /// (request 186). `Structure::new` checks the result's ranges.
    pub fn times(self, times: f64) -> StiffnessParams {
        StiffnessParams {
            modulus_machine: self.modulus_machine * times,
            modulus_cross: self.modulus_cross * times,
            crease_stiffness: self.crease_stiffness * times,
            ..self
        }
    }
}

/// The machine direction of the sheet: the direction in which the fibres
/// mostly lie and the paper is stiffest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineDirection {
    /// Along the long side of the sheet ("long grain").
    LongSide,
    /// Along the short side ("short grain").
    ShortSide,
}

impl MachineDirection {
    /// Unit vector on the unfolded sheet.
    pub(crate) fn axis(self, size: SheetSize) -> DVec2 {
        let height_is_long = size.height >= size.width;
        match (self, height_is_long) {
            (MachineDirection::LongSide, true) | (MachineDirection::ShortSide, false) => DVec2::Y,
            _ => DVec2::X,
        }
    }
}

/// A number of the stiffness check that lies outside its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StiffnessQuantity {
    ModulusMachine,
    ModulusCross,
    CreaseStiffness,
    FoldLimit,
    Speed,
}

impl StiffnessQuantity {
    /// The range the quantity must lie in, for messages.
    pub fn expected(self) -> &'static str {
        match self {
            StiffnessQuantity::FoldLimit => "above 0° and at most 45°",
            StiffnessQuantity::Speed => "0 m/s or more",
            _ => "above zero",
        }
    }
}

impl std::fmt::Display for StiffnessQuantity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            StiffnessQuantity::ModulusMachine => "the bending modulus along the machine direction",
            StiffnessQuantity::ModulusCross => "the bending modulus across the machine direction",
            StiffnessQuantity::CreaseStiffness => "the crease stiffness",
            StiffnessQuantity::FoldLimit => "the fold limit",
            StiffnessQuantity::Speed => "the speed",
        })
    }
}

/// Why the stiffness check cannot answer.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum StiffnessError {
    /// A number is not finite or lies outside its range. `value` is in SI
    /// units and radians.
    #[error("{quantity} is {value}; it must be {}", .quantity.expected())]
    OutOfRange { quantity: StiffnessQuantity, value: f64 },
    /// The force model refused the flight condition.
    #[error(transparent)]
    Flight(#[from] SimulationError),
    /// There is no glide at this angle of attack: the air pushes the plane
    /// down or not at all.
    #[error("the plane has no lift at an angle of attack of {:.1}°", .angle_of_attack.degrees())]
    NoLift { angle_of_attack: Angle },
    /// The air loads do not belong to the plane of the structure.
    #[error("{given} surface loads for a plane with {expected} surfaces")]
    LoadCount { expected: usize, given: usize },
}

/// The largest fold limit. Beyond it a member has turned so far that the
/// beam formulas, which take its shape as unchanged, say nothing.
const LARGEST_FOLD_LIMIT: Angle = Angle::from_degrees(45.0);

pub(super) fn check_params(params: &StiffnessParams) -> Result<(), StiffnessError> {
    let limit = params.fold_limit;
    let checks = [
        (StiffnessQuantity::ModulusMachine, params.modulus_machine, params.modulus_machine > 0.0),
        (StiffnessQuantity::ModulusCross, params.modulus_cross, params.modulus_cross > 0.0),
        (StiffnessQuantity::CreaseStiffness, params.crease_stiffness, params.crease_stiffness > 0.0),
        (StiffnessQuantity::FoldLimit, limit.radians(), limit > Angle::ZERO && limit <= LARGEST_FOLD_LIMIT),
    ];
    match checks.iter().find(|(_, value, in_range)| !(value.is_finite() && *in_range)) {
        Some(&(quantity, value, _)) => Err(StiffnessError::OutOfRange { quantity, value }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_direction_follows_the_long_side() {
        assert_eq!(MachineDirection::LongSide.axis(SheetSize::A4), DVec2::Y);
        assert_eq!(MachineDirection::ShortSide.axis(SheetSize::A4), DVec2::X);
        let landscape = SheetSize { width: 0.297, height: 0.21 };
        assert_eq!(MachineDirection::LongSide.axis(landscape), DVec2::X);
    }
}
