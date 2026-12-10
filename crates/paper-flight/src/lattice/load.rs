//! The attached load of a strip as a quadratic function of the motion:
//! the table that the rigid lattice leaves behind (D10).

use paper_geom::DVec3;

/// How the air moves relative to the body: the air velocity at the centre of
/// mass, then the angular velocity of the body, both in the body frame.
pub(crate) type Motion = [f64; 6];

pub(crate) fn motion(air: DVec3, omega: DVec3) -> Motion {
    [air.x, air.y, air.z, omega.x, omega.y, omega.z]
}

/// The products `m_i · m_j` of the entries of a motion, for `i ≤ j`.
pub(crate) type Products = [f64; 21];

pub(crate) fn products(m: &Motion) -> Products {
    let mut pairs = (0..6).flat_map(|i| (i..6).map(move |j| (i, j)));
    std::array::from_fn(|_| pairs.next().map_or(0.0, |(i, j)| m[i] * m[j]))
}

/// The force of attached flow on a strip, per unit of air density. Six
/// numbers depend on the motion through the products of its entries: the
/// three components of the force, and the three components of its torque
/// about the centre of mass. Each is the sum of
/// `coefficients[k][which] · products[k]`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AttachedLoad(pub(super) [[f64; 6]; 21]);

impl AttachedLoad {
    /// The force and its torque about the centre of mass, in the body frame.
    pub(crate) fn at(&self, products: &Products) -> (DVec3, DVec3) {
        // Two running sums, so that the processor can add them side by side.
        let mut sums = [[0.0; 6]; 2];
        for (k, (row, product)) in self.0.iter().zip(products).enumerate() {
            for (sum, coefficient) in sums[k % 2].iter_mut().zip(row) {
                *sum += coefficient * product;
            }
        }
        let [fx, fy, fz, tx, ty, tz] = std::array::from_fn(|i| sums[0][i] + sums[1][i]);
        (DVec3::new(fx, fy, fz), DVec3::new(tx, ty, tz))
    }

    /// Adds the force of one piece of a vortex, which acts at `point` along
    /// `normal`. Its size is the product of two numbers that depend on the
    /// motion linearly, `a · m` and `b · m`.
    pub(super) fn add_force(&mut self, a: &Motion, b: &Motion, point: DVec3, normal: DVec3) {
        let pairs = (0..6).flat_map(|i| (i..6).map(move |j| (i, j)));
        let torque = point.cross(normal);
        let scales = [normal.x, normal.y, normal.z, torque.x, torque.y, torque.z];
        for (row, (i, j)) in self.0.iter_mut().zip(pairs) {
            let force = if i == j { a[i] * b[i] } else { a[i] * b[j] + a[j] * b[i] };
            for (coefficient, scale) in row.iter_mut().zip(scales) {
                *coefficient += scale * force;
            }
        }
    }
}
