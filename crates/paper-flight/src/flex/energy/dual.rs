//! Numbers that carry their first and second derivatives along, for the
//! second derivative of the angle of a hinge and of the height of a tie
//! (D105). Both depend on four points, so on twelve unknowns.

use std::ops::{Add, Mul, Sub};

use paper_geom::{DMat3, DVec3};

/// The unknowns: three coordinates of each of four points.
const UNKNOWNS: usize = 12;

/// A value with its first and second derivatives by the coordinates of four
/// points.
#[derive(Clone, Copy)]
pub(super) struct Dual {
    pub value: f64,
    first: [f64; UNKNOWNS],
    second: [[f64; UNKNOWNS]; UNKNOWNS],
}

impl Dual {
    /// `f(self)` for a function with the value `f`, the first derivative
    /// `f1` and the second derivative `f2` at `self.value`.
    fn map(&self, f: f64, f1: f64, f2: f64) -> Dual {
        let mut out = Dual { value: f, first: [0.0; UNKNOWNS], second: [[0.0; UNKNOWNS]; UNKNOWNS] };
        for i in 0..UNKNOWNS {
            out.first[i] = f1 * self.first[i];
            for j in 0..UNKNOWNS {
                out.second[i][j] = f1 * self.second[i][j] + f2 * self.first[i] * self.first[j];
            }
        }
        out
    }

    pub fn sqrt(&self) -> Dual {
        let root = self.value.sqrt();
        self.map(root, 0.5 / root, -0.25 / (root * self.value))
    }

    pub fn recip(&self) -> Dual {
        let r = 1.0 / self.value;
        self.map(r, -r * r, 2.0 * r * r * r)
    }

    pub fn times(&self, factor: f64) -> Dual {
        self.map(self.value * factor, factor, 0.0)
    }

    /// `atan2(y, x)`.
    pub fn atan2(y: Dual, x: Dual) -> Dual {
        let angle = y.value.atan2(x.value);
        // Through the smaller of the two ratios, so that neither a level nor
        // an upright angle divides by zero.
        if x.value.abs() >= y.value.abs() {
            let t = y * x.recip();
            let d = 1.0 + t.value * t.value;
            t.map(angle, 1.0 / d, -2.0 * t.value / (d * d))
        } else {
            let t = x * y.recip();
            let d = 1.0 + t.value * t.value;
            t.map(angle, -1.0 / d, 2.0 * t.value / (d * d))
        }
    }

    /// The derivative by the place of point `point` (0 to 3).
    pub fn gradient(&self, point: usize) -> DVec3 {
        DVec3::new(self.first[3 * point], self.first[3 * point + 1], self.first[3 * point + 2])
    }

    /// The second derivative by the places of the points `a` and `b`: rows
    /// for `a`, columns for `b`.
    pub fn hessian(&self, a: usize, b: usize) -> DMat3 {
        let column = |j: usize| DVec3::from_array([0, 1, 2].map(|i: usize| self.second[3 * a + i][3 * b + j]));
        DMat3::from_cols(column(0), column(1), column(2))
    }
}

impl Add for Dual {
    type Output = Dual;
    fn add(mut self, other: Dual) -> Dual {
        self.value += other.value;
        for i in 0..UNKNOWNS {
            self.first[i] += other.first[i];
            for j in 0..UNKNOWNS {
                self.second[i][j] += other.second[i][j];
            }
        }
        self
    }
}

impl Sub for Dual {
    type Output = Dual;
    fn sub(mut self, other: Dual) -> Dual {
        self.value -= other.value;
        for i in 0..UNKNOWNS {
            self.first[i] -= other.first[i];
            for j in 0..UNKNOWNS {
                self.second[i][j] -= other.second[i][j];
            }
        }
        self
    }
}

impl Mul for Dual {
    type Output = Dual;
    fn mul(self, other: Dual) -> Dual {
        let mut out =
            Dual { value: self.value * other.value, first: [0.0; UNKNOWNS], second: [[0.0; UNKNOWNS]; UNKNOWNS] };
        for i in 0..UNKNOWNS {
            out.first[i] = self.value * other.first[i] + other.value * self.first[i];
            for j in 0..UNKNOWNS {
                out.second[i][j] = self.value * other.second[i][j]
                    + other.value * self.second[i][j]
                    + self.first[i] * other.first[j]
                    + other.first[i] * self.first[j];
            }
        }
        out
    }
}

/// A vector of three [`Dual`] numbers.
#[derive(Clone, Copy)]
pub(super) struct DualVec([Dual; 3]);

impl DualVec {
    /// The place `p` of point `point` (0 to 3), as three of the unknowns.
    pub fn point(p: DVec3, point: usize) -> DualVec {
        DualVec([0, 1, 2].map(|axis| {
            let mut first = [0.0; UNKNOWNS];
            first[3 * point + axis] = 1.0;
            Dual { value: p[axis], first, second: [[0.0; UNKNOWNS]; UNKNOWNS] }
        }))
    }

    pub fn cross(self, other: DualVec) -> DualVec {
        let (a, b) = (self.0, other.0);
        DualVec([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]])
    }

    pub fn dot(self, other: DualVec) -> Dual {
        let (a, b) = (self.0, other.0);
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    pub fn times(self, factor: f64) -> DualVec {
        DualVec(self.0.map(|x| x.times(factor)))
    }
}

impl Add for DualVec {
    type Output = DualVec;
    fn add(self, other: DualVec) -> DualVec {
        DualVec([0, 1, 2].map(|i| self.0[i] + other.0[i]))
    }
}

impl Sub for DualVec {
    type Output = DualVec;
    fn sub(self, other: DualVec) -> DualVec {
        DualVec([0, 1, 2].map(|i| self.0[i] - other.0[i]))
    }
}
