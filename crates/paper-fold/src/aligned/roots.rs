//! The real roots of a polynomial of degree three or less on an interval.
//!
//! Every pair of alignments with "a point onto a line" is solved along that
//! line: the place `s` where the point lands fixes the fold line, and the
//! other alignment holds where a polynomial in `s` vanishes (degree one for
//! O7, two for O5, three for O6). Only roots on the segment count, so the
//! roots are found on a bounded interval: the turning points split it into
//! pieces on which the polynomial is monotone, and each piece with a change
//! of sign holds one root, found by halving. This needs no case for a
//! leading coefficient near zero (two lines nearly parallel in O6): the
//! turning point that runs off to infinity then lies outside the interval.

/// `c[0] + c[1]·s + c[2]·s² + c[3]·s³`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cubic(pub [f64; 4]);

impl Cubic {
    pub fn at(&self, s: f64) -> f64 {
        let [c0, c1, c2, c3] = self.0;
        ((c3 * s + c2) * s + c1) * s + c0
    }
}

/// The real roots of `poly` in `[lo, hi]`, ascending.
///
/// A double root comes out once. Rounding splits it into two roots a hair
/// apart, or into none: two roots on both sides of a turning point and
/// within `merge` of it count as one root at the turning point, and a
/// turning point with no root on either side counts as a root if `touches`
/// says that the polynomial misses zero there by no more than its caller
/// accepts.
pub(super) fn roots_in(poly: &Cubic, lo: f64, hi: f64, merge: f64, touches: impl Fn(f64) -> bool) -> Vec<f64> {
    let [_, c1, c2, c3] = poly.0;
    let turns: Vec<f64> = quadratic_roots(3.0 * c3, 2.0 * c2, c1).into_iter().filter(|&s| lo < s && s < hi).collect();
    let bounds: Vec<f64> = std::iter::once(lo).chain(turns.iter().copied()).chain(std::iter::once(hi)).collect();
    let mut found: Vec<Option<f64>> = bounds.windows(2).map(|piece| root_between(poly, piece[0], piece[1])).collect();
    // The turning point `at` lies between pieces `i` and `i + 1`.
    for (i, &at) in turns.iter().enumerate() {
        match (found[i], found[i + 1]) {
            (Some(left), Some(right)) if at - left <= merge && right - at <= merge => {
                found[i] = Some(at);
                found[i + 1] = None;
            }
            (None, None) if touches(at) => found[i] = Some(at),
            _ => {}
        }
    }
    found.into_iter().flatten().collect()
}

/// The roots of `a·s² + b·s + c`, ascending, computed so that neither
/// loses precision when `a` is tiny: one root is then huge (or infinite)
/// and the other exact.
fn quadratic_roots(a: f64, b: f64, c: f64) -> Vec<f64> {
    if a == 0.0 {
        return if b == 0.0 { Vec::new() } else { vec![-c / b] };
    }
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return Vec::new();
    }
    let q = -0.5 * (b + b.signum() * discriminant.sqrt());
    if q == 0.0 {
        // b and c are zero: a·s² = 0.
        return vec![0.0];
    }
    let (one, other) = (q / a, c / q);
    vec![one.min(other), one.max(other)]
}

/// The root of `poly` between `lo` and `hi`, where it is monotone, if its
/// sign changes there. Halving to the last bit of `f64`.
fn root_between(poly: &Cubic, lo: f64, hi: f64) -> Option<f64> {
    let (at_lo, at_hi) = (poly.at(lo), poly.at(hi));
    if !(at_lo.is_finite() && at_hi.is_finite()) {
        return None;
    }
    if at_lo == 0.0 {
        return Some(lo);
    }
    if at_hi == 0.0 {
        return Some(hi);
    }
    let rising = at_lo < 0.0;
    if rising == (at_hi < 0.0) {
        return None;
    }
    let (mut below, mut above) = (lo, hi);
    // 1100 halvings take any interval of finite numbers down to one ulp.
    for _ in 0..1100 {
        let middle = below + (above - below) / 2.0;
        if middle <= below || middle >= above {
            break;
        }
        let value = poly.at(middle);
        if value == 0.0 {
            return Some(middle);
        }
        if (value < 0.0) == rising {
            below = middle;
        } else {
            above = middle;
        }
    }
    Some(below + (above - below) / 2.0)
}
