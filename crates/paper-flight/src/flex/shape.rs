//! The shape of a bending plane: the sizes of its modes and their rates,
//! and the shape in which a flight starts (D46, D61).

use serde::Serialize;

use super::MAX_SHAPE_COORDINATES;

/// The shape in which a bending flight starts (D61).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ReleaseShape {
    /// Bent so that the modes balance the air load of the release: the hand
    /// lets go of paper that the air has already bent.
    Balanced,
    /// Stiff, because the search for the balance did not settle: the air
    /// bends the plane only after the release, with a swing that a real
    /// throw does not have. Rare: one of the 96 preset throws of D61
    /// (`the_basic` at 30 m/s, 3° off).
    Unsettled,
}

/// The sizes of the modes of one [`FlexModel`](super::FlexModel), metres, and their rates,
/// m/s. Only a `FlexModel` (and later a flight) makes one, so the length
/// always fits.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shape {
    sizes: Coordinates,
    rates: Coordinates,
}

impl Shape {
    /// The size of each mode: how far the point that moves most in it has
    /// moved, metres.
    pub fn sizes(&self) -> &[f64] {
        &self.sizes
    }

    /// m/s.
    pub fn rates(&self) -> &[f64] {
        &self.rates
    }

    /// For the flight, which advances a shape of the same model. `sizes`
    /// and `rates` have one entry per mode.
    pub(crate) fn new(sizes: Coordinates, rates: Coordinates) -> Shape {
        debug_assert_eq!(sizes.len(), rates.len());
        Shape { sizes, rates }
    }

    /// The sizes and the rates.
    pub(crate) fn coordinates(&self) -> (Coordinates, Coordinates) {
        (self.sizes, self.rates)
    }
}

/// One value per shape coordinate of a plane: sizes, rates or
/// accelerations. A fixed array of [`MAX_SHAPE_COORDINATES`] entries, so
/// that the step of a flexible flight allocates nothing; it reads as a
/// slice of the plane's coordinates only.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Coordinates {
    len: usize,
    values: [f64; MAX_SHAPE_COORDINATES],
}

impl Coordinates {
    /// `len` values, `value(k)` for coordinate `k`.
    ///
    /// # Panics
    ///
    /// If `len` exceeds [`MAX_SHAPE_COORDINATES`].
    pub fn from_fn(len: usize, mut value: impl FnMut(usize) -> f64) -> Coordinates {
        assert!(len <= MAX_SHAPE_COORDINATES, "a plane has at most {MAX_SHAPE_COORDINATES} shape coordinates");
        let mut values = [0.0; MAX_SHAPE_COORDINATES];
        values[..len].iter_mut().enumerate().for_each(|(k, entry)| *entry = value(k));
        Coordinates { len, values }
    }

    pub fn zeros(len: usize) -> Coordinates {
        Coordinates::from_fn(len, |_| 0.0)
    }

    pub fn from_slice(values: &[f64]) -> Coordinates {
        Coordinates::from_fn(values.len(), |k| values[k])
    }
}

impl std::ops::Deref for Coordinates {
    type Target = [f64];

    fn deref(&self) -> &[f64] {
        &self.values[..self.len]
    }
}

impl PartialEq for Coordinates {
    fn eq(&self, other: &Coordinates) -> bool {
        **self == **other
    }
}

impl Serialize for Coordinates {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (**self).serialize(serializer)
    }
}
