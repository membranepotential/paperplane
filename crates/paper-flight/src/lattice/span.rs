//! What the free ends of a surface change in its flow: the corrections for
//! a finite span (D11).

use std::f64::consts::PI;

/// What the ends of a surface change in its flow, from its aspect ratio: the
/// square of its extent across the flow of the lattice over its area, both
/// with the paper that continues the surface beyond a line where it turns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FiniteSpan {
    /// The circulation about the surface as a share of the circulation about
    /// the same chord in plane flow: Helmbold's lift slope
    /// `2π·AR / (2 + √(AR² + 4))` over the `2π` of plane flow (verified in
    /// research note 06). The vortices that leave the ends lower the
    /// circulation by this factor, whatever sets the flow through the
    /// surface: an angle of attack or a turning motion.
    pub circulation_share: f64,
    /// By how much later than a surface without ends the surface stalls, in
    /// radians. The vortices from the ends keep the flow on a narrow
    /// surface attached up to larger angles, see [`ATTACHED_UP_TO`].
    pub stalls_later: f64,
    /// The constant `K_v` of the lift that the vortices along the side edges
    /// add, `C_N = K_v sin² α`: `π` up to an aspect ratio of 2. Torres and
    /// Mueller (2004) fitted their plates of `AR` 0.5 to 2 with this
    /// constant, and a free-wake lattice with wakes from the side edges
    /// gives it from the geometry (research note 11: the lattice's lift
    /// slope plus `π sin² α` lies 4 % to 7 % below the measured fit, with
    /// Larson's `π / (1 + AR/2)` 6 % to 20 % below). Wider surfaces have
    /// no measurement. There the force of each side edge stays what it is
    /// at `AR` 2, so the constant falls as `2π / AR`: the edge vortex
    /// reaches about one chord inward (our assumption).
    pub vortex_lift: f64,
}

/// The angle of attack up to which the lift of thin rectangular plates
/// follows the fit for attached flow, by aspect ratio, in degrees. Torres
/// and Mueller (2004) measured it at Reynolds numbers of 7e4 to 1e5; the
/// values are read from their figure 6 by Ortiz, Rival and Wood (2015,
/// table 1: "the highest angle for which the equations are valid"), and
/// research note 06 quotes the table. Between the rows the angle is
/// interpolated; below the first it stays.
///
/// These are not the angles of the greatest lift. Plates of the same kind
/// reach it 5° to 10° later: at 37° to 38° for an aspect ratio of 1, 28° for
/// 1.2, 20° for 1.5 (Mizoguchi et al. 2016; Okamoto and Jinba 2009), see
/// the doc, D29.
const ATTACHED_UP_TO: [(f64, f64); 7] =
    [(0.5, 35.0), (0.75, 33.0), (1.0, 28.0), (1.25, 20.0), (1.5, 15.0), (1.75, 14.0), (2.0, 13.0)];

/// The same angle for a surface without ends, in degrees: the blend of Li et
/// al. (2022) for a plate in plane flow keeps 95 % of the attached flow up to
/// one and a half widths before its middle, `14° − 1.5 · 6°`. Beyond the
/// last row of [`ATTACHED_UP_TO`] the angle falls toward this value with
/// `1 / AR`, as the effect of the ends does (our assumption; plates of
/// aspect ratio 2 to 5 leave their straight lift curve at 8° to 10°, Ananda
/// et al. 2015).
const ATTACHED_UP_TO_WITHOUT_ENDS: f64 = 5.0;

/// Up to this aspect ratio the side edges give the full vortex lift.
const WIDEST_FULL_VORTEX_LIFT: f64 = 2.0;

impl FiniteSpan {
    pub(crate) fn new(aspect_ratio: f64) -> FiniteSpan {
        let [.., (widest, last)] = ATTACHED_UP_TO;
        let attached_up_to = match ATTACHED_UP_TO.iter().position(|&(ratio, _)| aspect_ratio <= ratio) {
            Some(0) => ATTACHED_UP_TO[0].1,
            Some(next) => {
                let ((r0, a0), (r1, a1)) = (ATTACHED_UP_TO[next - 1], ATTACHED_UP_TO[next]);
                a0 + (a1 - a0) * (aspect_ratio - r0) / (r1 - r0)
            }
            None => ATTACHED_UP_TO_WITHOUT_ENDS + (last - ATTACHED_UP_TO_WITHOUT_ENDS) * widest / aspect_ratio,
        };
        FiniteSpan {
            circulation_share: aspect_ratio / (2.0 + (aspect_ratio * aspect_ratio + 4.0).sqrt()),
            stalls_later: (attached_up_to - ATTACHED_UP_TO_WITHOUT_ENDS).to_radians(),
            vortex_lift: PI * (WIDEST_FULL_VORTEX_LIFT / aspect_ratio).min(1.0),
        }
    }
}
