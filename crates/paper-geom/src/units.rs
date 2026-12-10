//! Quantities with a unit, so that degrees and radians or grams and kilograms
//! cannot be mixed up. Files store them in the unit people use: degrees,
//! g/m² and millimetres.
//!
//! Invariants: an [`Angle`] read from a file is finite; a [`Grammage`] and a
//! [`Thickness`] are always positive and finite. The fields are private, and
//! every constructor and every `Deserialize` checks this.

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};

/// An angle. Stored in degrees, the unit that files use.
///
/// An angle read from a file is then exactly the angle that was written,
/// so a program equals itself after it is written and read back. Stored in
/// radians, an angle such as 12° came back one rounding step off: not every
/// number of radians is the conversion of a number of degrees.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Angle(f64);

impl Angle {
    /// No turn.
    pub const ZERO: Angle = Angle(0.0);
    /// 180°: a fold that lays the paper flat onto itself.
    pub const HALF_TURN: Angle = Angle(180.0);

    /// Converts to degrees, which rounds: `from_radians(r).radians()` can
    /// differ from `r` by a rounding step, about 1e-16 of `r`.
    pub const fn from_radians(radians: f64) -> Self {
        Angle(radians.to_degrees())
    }

    /// Exact: the angle keeps the number it was given.
    pub const fn from_degrees(degrees: f64) -> Self {
        Angle(degrees)
    }

    /// The angle in radians, the unit of the trigonometric functions.
    pub const fn radians(self) -> f64 {
        self.0.to_radians()
    }

    /// The angle in degrees, exactly as stored.
    pub const fn degrees(self) -> f64 {
        self.0
    }

    /// The sine, computed from [`Angle::radians`].
    pub fn sin(self) -> f64 {
        self.radians().sin()
    }

    /// The cosine, computed from [`Angle::radians`].
    pub fn cos(self) -> f64 {
        self.radians().cos()
    }
}

/// Mass of paper per area. Stored in kg/m².
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Grammage(f64);

impl Grammage {
    /// From grams per square metre, the unit printed on paper packs.
    /// Returns `None` unless the value is positive and finite.
    pub fn try_from_gsm(gsm: f64) -> Option<Self> {
        positive_and_finite(gsm).then_some(Grammage(gsm / 1000.0))
    }

    /// Like [`Grammage::try_from_gsm`] for values written in the source code.
    ///
    /// # Panics
    /// If the value is not positive and finite.
    pub const fn from_gsm(gsm: f64) -> Self {
        assert!(positive_and_finite(gsm), "grammage must be positive");
        Grammage(gsm / 1000.0)
    }

    /// In grams per square metre.
    pub const fn gsm(self) -> f64 {
        self.0 * 1000.0
    }

    /// In kilograms per square metre, the SI unit that physics uses.
    pub const fn kg_per_m2(self) -> f64 {
        self.0
    }
}

/// Thickness of one layer of paper. Stored in metres.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Thickness(f64);

impl Thickness {
    /// From millimetres, the unit paper thickness is given in.
    /// Returns `None` unless the value is positive and finite.
    pub fn try_from_mm(mm: f64) -> Option<Self> {
        positive_and_finite(mm).then_some(Thickness(mm / 1000.0))
    }

    /// Like [`Thickness::try_from_mm`] for values written in the source code.
    ///
    /// # Panics
    /// If the value is not positive and finite.
    pub const fn from_mm(mm: f64) -> Self {
        assert!(positive_and_finite(mm), "thickness must be positive");
        Thickness(mm / 1000.0)
    }

    /// In millimetres.
    pub const fn mm(self) -> f64 {
        self.0 * 1000.0
    }

    /// In metres, the SI unit that geometry and physics use.
    pub const fn metres(self) -> f64 {
        self.0
    }
}

/// The rule for a grammage and a thickness: a real amount of paper.
const fn positive_and_finite(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

impl Serialize for Angle {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.degrees())
    }
}

impl<'de> Deserialize<'de> for Angle {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let degrees = f64::deserialize(deserializer)?;
        if degrees.is_finite() {
            Ok(Angle::from_degrees(degrees))
        } else {
            Err(D::Error::custom("angle must be finite"))
        }
    }
}

impl Serialize for Grammage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.gsm())
    }
}

impl<'de> Deserialize<'de> for Grammage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Grammage::try_from_gsm(f64::deserialize(deserializer)?)
            .ok_or_else(|| D::Error::custom("grammage must be positive, in g/m²"))
    }
}

impl Serialize for Thickness {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.mm())
    }
}

impl<'de> Deserialize<'de> for Thickness {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Thickness::try_from_mm(f64::deserialize(deserializer)?)
            .ok_or_else(|| D::Error::custom("thickness must be positive, in mm"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angle_converts_between_degrees_and_radians() {
        let angle = Angle::from_degrees(180.0);
        assert!((angle.radians() - std::f64::consts::PI).abs() < 1e-15);
        assert!((Angle::from_radians(angle.radians()).degrees() - 180.0).abs() < 1e-12);
    }

    proptest::proptest! {
        /// Files store degrees: what is written, read back, is the same angle.
        #[test]
        fn an_angle_reads_back_from_its_degrees(bits: u64) {
            let number = f64::from_bits(bits);
            proptest::prop_assume!(number.is_finite());
            for angle in [Angle::from_degrees(number), Angle::from_radians(number)] {
                proptest::prop_assert_eq!(Angle::from_degrees(angle.degrees()), angle);
            }
        }
    }

    #[test]
    fn an_angle_keeps_the_degrees_it_was_given() {
        // 12° was 12.000000000000002° after a trip through radians.
        assert_eq!(Angle::from_degrees(12.0).degrees(), 12.0);
        assert_eq!(Angle::HALF_TURN.radians(), std::f64::consts::PI);
    }

    #[test]
    fn grammage_rejects_nonsense() {
        assert!(Grammage::try_from_gsm(0.0).is_none());
        assert!(Grammage::try_from_gsm(f64::NAN).is_none());
        assert_eq!(Grammage::try_from_gsm(80.0), Some(Grammage::from_gsm(80.0)));
        assert!((Grammage::from_gsm(80.0).kg_per_m2() - 0.08).abs() < 1e-15);
    }

    /// Reading a number from a file is the boundary: what the types forbid
    /// is refused there, and what they allow comes back unchanged.
    #[test]
    fn reading_refuses_what_the_types_forbid() {
        use serde::de::{IntoDeserializer, value::Error};
        fn read<T: Deserialize<'static>>(number: f64) -> Result<T, Error> {
            T::deserialize(number.into_deserializer())
        }
        assert_eq!(read::<Angle>(12.0), Ok(Angle::from_degrees(12.0)));
        assert_eq!(read::<Angle>(-400.0), Ok(Angle::from_degrees(-400.0)));
        assert!(read::<Angle>(f64::NAN).is_err() && read::<Angle>(f64::INFINITY).is_err());
        assert_eq!(read::<Grammage>(80.0), Ok(Grammage::from_gsm(80.0)));
        assert!(read::<Grammage>(0.0).is_err() && read::<Grammage>(-80.0).is_err());
        assert_eq!(read::<Thickness>(0.1), Ok(Thickness::from_mm(0.1)));
        assert!(read::<Thickness>(f64::INFINITY).is_err() && read::<Thickness>(-0.1).is_err());
    }

    #[test]
    fn thickness_is_stored_in_metres() {
        assert!((Thickness::from_mm(0.1).metres() - 1e-4).abs() < 1e-18);
        assert!(Thickness::try_from_mm(-1.0).is_none());
    }
}
