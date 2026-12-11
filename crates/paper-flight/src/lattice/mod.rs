//! The vortex lattice: the attached flow about all surfaces at once, computed
//! from the geometry. See `docs/flight/README.md`, decisions D10 and D11.
//!
//! A lattice is built for one direction from which the air comes. Each sheet
//! is cut into strips along that direction and each strip into panels. A
//! sheet is a group of surfaces that meet along lines where the paper turns
//! by a small angle, see `PARTING`; a surface without such
//! a neighbour is a sheet of its own. The strips are laid out on the sheet
//! unfolded into one plane and then put back onto the paper, so that a line
//! where the paper turns is a kink in the strips that cross it. A panel
//! carries one horseshoe vortex: a bound segment across the strip at the
//! panel's quarter chord, two legs along the strip to the trailing edge, and
//! from there two straight lines to infinity, away from where the air comes
//! from. The strength of every vortex follows from one condition per panel: no
//! air flows through the paper at the panel's three-quarter chord point.
//!
//! The geometry is rigid, so the matrix of the conditions is solved once. The
//! result is a table: the strength of every vortex as a linear function of the
//! six numbers that describe the motion.
//!
//! A bent plane (D48) turns the paper under the vortices but keeps them in
//! place. The lattice keeps its vortices and the factored matrix for that:
//! [`PieceVortices::bent_loads`] finds their strengths for turned paper with
//! one solve.
//!
//! This file builds a lattice from the lattices of the pieces of the band
//! of parting angles; [`strips`] cuts the sheets of one piece into strips
//! and lays and solves its vortices, [`sheet`] groups
//! the surfaces into sheets, [`span`] holds the corrections for the free
//! ends of a sheet, [`vortex`] the vortices, their conditions and loads,
//! and [`load`] the table of the attached load.

mod load;
mod sheet;
mod span;
mod strips;
mod vortex;

use load::AttachedLoad;
pub(crate) use load::{Products, motion, products};
use sheet::{Layout, PARTING, changes, layout, parted};
use span::FiniteSpan;
use strips::parted_at;
pub(crate) use vortex::{KeptVortex, PaperMotion, PieceVortices};

use std::sync::Arc;

use paper_geom::{Angle, DVec3};

use crate::surface::Surface;

/// The directions from which the air comes that have a lattice of their own:
/// the nose, the tail, and the four sides.
pub(crate) const DIRECTIONS: [DVec3; 6] = [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z];

/// A piece of the band of a smaller weight than this is left out of the
/// lattice: its loads would not show, and its strips would cost as much as
/// the others. A turn that lies exactly on an end of the band, such as that
/// of a winglet raised by 20°, would otherwise add a lattice of a weight of
/// 10⁻¹⁶.
const LEAST_SHARE: f64 = 1e-9;

/// Chords and extents shorter than this, in metres, are left out.
const MIN_CHORD: f64 = 1e-6;

/// One strip of a sheet: a band along the direction of the lattice, from the
/// leading edge of the paper to its trailing edge. On a flat surface it is a
/// rectangle. Where it crosses a line at which the paper turns, it has a kink;
/// the values below then describe the flat plate that stands for it in
/// separated flow.
#[derive(Debug, Clone)]
pub(crate) struct Strip {
    /// Index of the surface in the model that carries the longest part of
    /// the strip. The whole load of the strip is counted for that surface.
    pub surface: usize,
    /// Middle of the paper along the centre line of the strip. Body frame.
    pub centre: DVec3,
    /// The normal, averaged along the centre line.
    pub normal: DVec3,
    /// Unit vector from the trailing to the leading edge.
    pub upstream: DVec3,
    /// Length of the paper along the centre line.
    pub chord: f64,
    /// The share of the sheet's extent that the strip stands for.
    pub width: f64,
    /// Force coefficient of the surface held across the flow.
    pub plate_coefficient: f64,
    /// What the ends of the surface change, see [`FiniteSpan`].
    pub span: FiniteSpan,
    /// The load from the strip's horseshoe vortices. `None` if the sheet
    /// carries no vortices in this lattice.
    pub attached: Option<AttachedLoad>,
    /// The weight of the parting angles whose lattice the strip belongs to,
    /// see [`PARTING`]: its load counts by this share. 1 where no turn of a
    /// joint and no tilt lies in the band.
    pub share: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct Lattice {
    pub strips: Vec<Strip>,
    /// The vortices of each piece of the band, for the loads of a bent plane
    /// (D48). Shared between the clones of a flight model: the factors of a
    /// piece hold `n²` numbers for its `n` vortices.
    pub vortices: Arc<[PieceVortices]>,
}

impl Lattice {
    /// The lattice for air that comes from the unit vector `from`. Two
    /// surfaces are joined where they come closer than `joint_reach` metres.
    ///
    /// The mean of the lattices for the parting angles of the band
    /// [`PARTING`]: the turns and tilts in the band cut it into pieces, all
    /// parting angles of a piece give the same lattice, and the strips of
    /// that lattice count by the weight of the piece. Neighbouring pieces
    /// with the same sheets are one, and a piece of a weight below
    /// [`LEAST_SHARE`] is left out.
    pub(crate) fn new(surfaces: &[Surface], from: DVec3, joint_reach: f64) -> Lattice {
        let mut strips: Vec<Strip> = Vec::new();
        let mut vortices: Vec<PieceVortices> = Vec::new();
        for piece in band_pieces(surfaces, from).into_iter().filter(|piece| piece.share >= LEAST_SHARE) {
            let (piece_strips, mut piece_vortices) = parted_at(surfaces, from, joint_reach, piece.parting);
            // The vortices name their strips by their index in the lattice.
            piece_vortices.vortices.iter_mut().for_each(|v| v.strip += strips.len());
            strips.extend(piece_strips.into_iter().map(|strip| Strip { share: piece.share, ..strip }));
            vortices.push(piece_vortices);
        }
        Lattice { strips, vortices: vortices.into() }
    }
}

/// A piece of the band of parting angles [`PARTING`] in which every
/// parting angle gives the same sheets.
struct BandPiece {
    /// A parting angle in the piece, radians.
    parting: f64,
    /// The weight of the piece.
    share: f64,
    /// Its sheets.
    layout: Layout,
}

/// The pieces of the band of parting angles for air from `from`: the turns
/// and tilts in the band cut it, and neighbouring pieces with the same
/// sheets are one.
fn band_pieces(surfaces: &[Surface], from: DVec3) -> Vec<BandPiece> {
    let [low, high] = PARTING.map(Angle::radians);
    let bounds: Vec<f64> = std::iter::once(low).chain(changes(surfaces, from)).chain(std::iter::once(high)).collect();
    let mut pieces: Vec<BandPiece> = Vec::new();
    for piece in bounds.windows(2) {
        let parting = (piece[0] + piece[1]) / 2.0;
        let share = parted(piece[1]) - parted(piece[0]);
        let layout = layout(surfaces, from, parting);
        match pieces.last_mut() {
            Some(last) if last.layout == layout => last.share += share,
            _ => pieces.push(BandPiece { parting, share, layout }),
        }
    }
    pieces
}

#[cfg(test)]
pub(crate) mod tests {
    use std::f64::consts::PI;

    use super::sheet::followed;
    use super::strips::{MIN_STRIPS, STRIPS_ACROSS};
    use super::vortex::LEG_SHARE;
    use super::*;
    use crate::surface::build_surfaces;
    use paper_fold::Panel;
    use paper_geom::DVec2;

    /// A flat panel in the plane `y = 0` with the given corners `(x, z)`,
    /// counter-clockwise seen from above.
    pub(crate) fn flat(corners: &[(f64, f64)]) -> Panel {
        let outline = corners.iter().map(|&(x, z)| DVec3::new(x, 0.0, z)).collect();
        // Seen from above, `(z, x)` is a right-handed picture of the panel.
        let paper = corners.iter().map(|&(x, z)| DVec2::new(z, x)).collect();
        Panel::new(outline, paper, 0).expect("the corners form a convex panel")
    }

    pub(crate) fn rectangle(chord: f64, span: f64) -> Vec<Panel> {
        let (x, z) = (chord / 2.0, span / 2.0);
        vec![flat(&[(-x, -z), (-x, z), (x, z), (x, -z)])]
    }

    /// A delta wing of two halves with the apex at the nose.
    pub(crate) fn delta(root: f64, span: f64) -> Vec<Panel> {
        let z = span / 2.0;
        vec![flat(&[(0.0, 0.0), (root, 0.0), (0.0, -z)]), flat(&[(0.0, 0.0), (0.0, z), (root, 0.0)])]
    }

    pub(crate) fn lattice(panels: &[Panel], from: DVec3) -> Lattice {
        Lattice::new(&build_surfaces(panels, 1e-4, DVec3::ZERO), from, 1e-3)
    }

    /// Force and torque of the attached flow, per unit of air density.
    pub(crate) fn attached(lattice: &Lattice, air: DVec3, omega: DVec3) -> (DVec3, DVec3) {
        let products = products(&motion(air, omega));
        let loads = lattice.strips.iter().filter_map(|strip| strip.attached.as_ref().map(|load| load.at(&products)));
        loads.fold((DVec3::ZERO, DVec3::ZERO), |(force, torque), (f, t)| (force + f, torque + t))
    }

    /// Air of speed 1 that meets the plane at the angle of attack `alpha` and
    /// from the right at the sideslip angle `beta`, both in degrees.
    pub(crate) fn air(alpha: f64, beta: f64) -> DVec3 {
        let (a, b) = (alpha.to_radians(), beta.to_radians());
        -DVec3::new(a.cos() * b.cos(), -a.sin() * b.cos(), b.sin())
    }

    /// Normal force slope `K_p = dC_N/dα` at small angles.
    fn slope(panels: &[Panel], area: f64) -> f64 {
        let (force, _) = attached(&lattice(panels, DVec3::X), air(1.0, 0.0), DVec3::ZERO);
        force.y / (0.5 * area * 1f64.to_radians())
    }

    #[test]
    fn the_lift_slope_of_rectangular_wings_matches_lifting_surface_theory() {
        // Converged values of this lattice (32 × 8 panels in the prototype):
        // 0.773, 1.459, 2.472, 4.21. They lie within 1 % of Helmbold's formula
        // at aspect ratio 0.5 and 7 % below it at 6.
        for (aspect, expected) in [(0.5, 0.773), (1.0, 1.459), (2.0, 2.472), (6.0, 4.21)] {
            let slope = slope(&rectangle(0.1, 0.1 * aspect), 0.01 * aspect);
            println!("rectangle of aspect ratio {aspect}: K_p = {slope:.3}, converged {expected}");
            assert!((slope / expected - 1.0).abs() < 0.02, "{aspect}: {slope}");
        }
    }

    #[test]
    fn the_lift_slope_of_delta_wings_matches_polhamus() {
        // Polhamus (NASA TN D-3767, figure 6, read from the figure, ±0.1).
        for (aspect, expected) in [(0.5, 0.85), (1.0, 1.35), (1.5, 1.9), (2.0, 2.25), (3.0, 2.85)] {
            let (root, span) = (0.2, 0.1 * aspect);
            let slope = slope(&delta(root, span), root * span / 2.0);
            println!("delta of aspect ratio {aspect}: K_p = {slope:.3}, Polhamus {expected}");
            assert!((slope - expected).abs() < 0.15, "{aspect}: {slope}");
        }
    }

    #[test]
    fn a_pitching_wing_of_large_span_has_the_rotational_lift_of_thin_airfoil_theory() {
        // Pitching about mid-chord at zero angle of attack: the circulation
        // follows the normal velocity at three quarters of the chord, `q c/4`,
        // so the lift per span is `π ρ U c · q c/4`, and its moment about
        // mid-chord is cancelled by the damping couple `−π ρ U c³ q / 16`.
        // In Andersen's notation that is `C_R = π/2`; the other half of Munk's
        // `C_R = π` is the added mass (see the doc, "Added mass").
        let (chord, span, rate) = (0.1, 20.0, 0.3);
        let lattice = lattice(&rectangle(chord, span), DVec3::X);
        let (force, torque) = attached(&lattice, air(0.0, 0.0), DVec3::Z * rate);
        let expected = PI * chord * rate * chord / 4.0 * span;
        // The same wing held at the angle of attack that gives the same
        // normal velocity at three quarters of the chord.
        let held = attached(&lattice, DVec3::new(-1.0, rate * chord / 4.0, 0.0), DVec3::ZERO).0;
        println!(
            "rotational lift {:.5}, held {:.5}, thin airfoil theory {expected:.5}; moment {:.2e}",
            force.y, held.y, torque.z
        );
        assert!((force.y / expected - 1.0).abs() < 0.06);
        assert!((force.y / held.y - 1.0).abs() < 0.01);
        assert!(torque.z.abs() < 0.06 * expected * chord / 4.0);
    }

    #[test]
    fn a_flat_wing_in_sideslip_rolls_away_from_the_wind() {
        // Weissinger's model of a rectangular wing: the legs on the paper,
        // three quarters of a chord long, feel the crossflow. That gives
        // `C_lβ / C_L = −0.75 / AR`, and half of it with [`LEG_SHARE`], as
        // Linehan and Mohseni (2019) measured.
        for aspect in [1.0, 2.0] {
            let span = 0.1 * aspect;
            let (force, torque) = attached(&lattice(&rectangle(0.1, span), DVec3::X), air(5.0, 5.0), DVec3::ZERO);
            let ratio = torque.x / (force.y * span) / 5f64.to_radians();
            let expected = -0.75 * LEG_SHARE / aspect;
            println!("rectangle of aspect ratio {aspect}: C_lβ / C_L = {ratio:.3}, half of Weissinger {expected:.3}");
            assert!((ratio * aspect + 0.75 * LEG_SHARE).abs() < 0.06, "{ratio}");
        }
    }

    #[test]
    fn a_wing_flies_backwards_as_well_as_forwards() {
        let panels = delta(0.2, 0.2);
        let forwards = attached(&lattice(&panels, DVec3::X), air(4.0, 0.0), DVec3::ZERO).0;
        let backwards = attached(&lattice(&panels, DVec3::NEG_X), -air(-4.0, 0.0), DVec3::ZERO).0;
        println!("lift forwards {:.5}, backwards {:.5}", forwards.y, backwards.y);
        assert!(forwards.y > 0.0 && backwards.y > 0.0);
        // The reversed delta is a wing of the same aspect ratio.
        assert!((backwards.y / forwards.y - 1.0).abs() < 0.25);
    }

    /// A wing of chord 0.1 m and span 0.2 m in two halves, each raised by
    /// `dihedral` degrees, with a keel of 0.02 m depth below the joint.
    fn wing_with_keel(dihedral: f64) -> Vec<Panel> {
        let (sine, cosine) = dihedral.to_radians().sin_cos();
        let half = |side: f64| {
            let corners = [(0.0, 0.0), (0.0, 0.1), (0.1, 0.1), (0.1, 0.0)];
            let mut outline: Vec<DVec3> =
                corners.iter().map(|&(x, z)| DVec3::new(x, z * sine, side * z * cosine)).collect();
            let mut paper: Vec<DVec2> = corners.iter().map(|&(x, z)| DVec2::new(0.1 + side * z, x)).collect();
            if side < 0.0 {
                outline.reverse();
                paper.reverse();
            }
            Panel::new(outline, paper, 0).expect("a wing half is a convex panel")
        };
        let keel = [(0.0, 0.0), (0.1, 0.0), (0.1, -0.02), (0.0, -0.02)];
        let outline = keel.iter().map(|&(x, y)| DVec3::new(x, y, 0.0)).collect();
        let paper = keel.iter().map(|&(x, y)| DVec2::new(0.3 + y, x)).collect();
        vec![half(1.0), half(-1.0), Panel::new(outline, paper, 0).expect("the keel is a convex panel")]
    }

    #[test]
    fn the_halves_of_a_wing_with_dihedral_have_the_span_of_the_whole_wing() {
        // Each half alone has an aspect ratio of 1, the wing one of 2, the
        // keel one of 0.02² / 0.002 = 0.2. The aspect ratio is read back
        // from the share of the circulation, `s = AR / (2 + √(AR² + 4))`.
        let aspect_ratio = |strip: &Strip| {
            let share = strip.span.circulation_share;
            4.0 * share / (1.0 - share * share)
        };
        let ratios = |dihedral: f64, wing: bool| -> Vec<f64> {
            let lattice = lattice(&wing_with_keel(dihedral), DVec3::X);
            lattice.strips.iter().filter(|s| (s.normal.y.abs() > 0.5) == wing).map(aspect_ratio).collect()
        };
        // Flat: the halves are one surface, and the keel at a right angle
        // adds nothing to it or takes anything from it.
        assert!(ratios(0.0, true).iter().all(|r| (r - 2.0).abs() < 1e-9));
        assert!(ratios(0.0, false).iter().all(|r| (r - 0.2).abs() < 1e-9));
        // Raised by 5°: two surfaces, each continued by the other one, by
        // the cosine of 10°. The keel hangs 85° off each half and adds 9 %
        // of its area but no span: laid flat it lies under the other half.
        // That lowers the ratio by 1 %. The value changes smoothly from the
        // flat wing.
        assert!(ratios(5.0, true).iter().all(|r| (1.95..2.0).contains(r)), "{:?}", ratios(5.0, true));
        // Folded up by 80°: the halves stand almost against each other and
        // no longer widen each other.
        assert!(ratios(80.0, true).iter().all(|r| (1.0..1.2).contains(r)), "{:?}", ratios(80.0, true));
    }

    /// A panel with the given corners in the body frame.
    fn panel(corners: &[DVec3]) -> Panel {
        let (origin, first) = (corners[0], (corners[1] - corners[0]).normalize());
        let second = first.cross(corners[2] - origin).normalize().cross(first);
        let paper = corners.iter().map(|&c| DVec2::new((c - origin).dot(first), (c - origin).dot(second))).collect();
        Panel::new(corners.to_vec(), paper, 0).expect("the corners form a convex panel")
    }

    /// A rectangle in the plane `y = 0` between two values of `x` and two of
    /// `z`, turned by `degrees` about the axis `along` through `hinge`.
    pub(crate) fn turned(x: (f64, f64), z: (f64, f64), hinge: DVec3, along: DVec3, degrees: f64) -> Panel {
        let turn = paper_geom::DQuat::from_axis_angle(along.normalize(), degrees.to_radians());
        let corners = [(x.0, z.0), (x.0, z.1), (x.1, z.1), (x.1, z.0)];
        let moved: Vec<DVec3> = corners.iter().map(|&(x, z)| hinge + turn * (DVec3::new(x, 0.0, z) - hinge)).collect();
        panel(&moved)
    }

    fn aspect_ratios(lattice: &Lattice) -> Vec<f64> {
        let ratio = |strip: &Strip| {
            let share = strip.span.circulation_share;
            4.0 * share / (1.0 - share * share)
        };
        lattice.strips.iter().map(ratio).collect()
    }

    #[test]
    fn a_wing_in_two_halves_with_a_narrow_gap_lifts_like_the_whole_wing() {
        // The halves of a wing meet across the thickness of the keel. Paper
        // closes that gap, so no air passes through it: the strips next to
        // it share their edge. With two edges 1 mm apart instead, the wing
        // of the classic dart loses 10 % of its lift.
        let half = |z: (f64, f64)| turned((-0.05, 0.05), z, DVec3::ZERO, DVec3::X, 0.0);
        let halves = [half((-0.1, -0.0005)), half((0.0005, 0.1))];
        let (whole, apart) = (slope(&rectangle(0.1, 0.2), 0.02), slope(&halves, 0.02));
        println!("K_p of the whole wing {whole:.4}, of two halves 1 mm apart {apart:.4}");
        assert!((apart / whole - 1.0).abs() < 0.01);
        assert_eq!(lattice(&halves, DVec3::X).strips.len(), STRIPS_ACROSS);
    }

    #[test]
    fn paper_beyond_a_kink_counts_for_the_aspect_ratio_by_the_cosine_of_the_turn() {
        let cosine = 10f64.to_radians().cos();
        // A flap of 3 cm behind a square wing of 10 cm, bent down by 10°.
        // Wing and flap are one surface of 10 cm by 13 cm with a kink: each
        // strip runs over both. Alone, the flap had an aspect ratio of 3.3.
        let hinge = DVec3::new(-0.05, 0.0, 0.0);
        let wing = turned((-0.05, 0.05), (-0.05, 0.05), hinge, DVec3::Z, 0.0);
        let flap = turned((-0.08, -0.05), (-0.05, 0.05), hinge, DVec3::Z, 10.0);
        let with_flap = lattice(&[wing, flap], DVec3::X);
        assert_eq!(with_flap.strips.len(), STRIPS_ACROSS);
        let (of_wing, of_flap) = (0.01 / (0.01 + cosine * 0.003), 0.01 / (0.003 + cosine * 0.01));
        let expected = (0.1 * of_wing + 0.03 * of_flap) / 0.13;
        assert!(
            aspect_ratios(&with_flap).iter().all(|r| (r - expected).abs() < 1e-6),
            "{:?}",
            aspect_ratios(&with_flap)
        );
        assert!(with_flap.strips.iter().all(|strip| (strip.chord - 0.13).abs() < 1e-9));

        // Three squares of 10 cm side by side, the outer ones raised by 10°:
        // one wing of 30 cm. The outer ones count the far one by the product
        // of two cosines.
        let outer = |side: f64| {
            let hinge = DVec3::new(0.0, 0.0, side * 0.05);
            turned((-0.05, 0.05), (side * 0.05, side * 0.15), hinge, DVec3::X, -side * 10.0)
        };
        let three = lattice(
            &[outer(-1.0), turned((-0.05, 0.05), (-0.05, 0.05), DVec3::ZERO, DVec3::X, 0.0), outer(1.0)],
            DVec3::X,
        );
        assert_eq!(three.strips.len(), STRIPS_ACROSS);
        let inner = (0.1 + 2.0 * cosine * 0.1).powi(2) / (0.01 * (1.0 + 2.0 * cosine));
        let far = (0.1 + cosine * cosine * 0.2).powi(2) / (0.01 * (1.0 + cosine + cosine * cosine));
        let ratios = aspect_ratios(&three);
        println!("three squares side by side: aspect ratios {ratios:.3?}, inner {inner:.3}, outer {far:.3}");
        assert!(ratios.iter().all(|r| (r - inner).abs() < 1e-6 || (r - far).abs() < 1e-6));
        assert!(far > 2.9 && inner < 3.0);
    }

    #[test]
    fn surfaces_at_a_right_angle_stay_apart_and_surfaces_at_a_small_angle_share_their_strips() {
        // A wing of 10 cm by 20 cm with winglets of 3 cm at the tips.
        let wing_with_tips = |raised: f64| {
            let tip = |side: f64| {
                let hinge = DVec3::new(0.0, 0.0, side * 0.1);
                turned((-0.05, 0.05), (side * 0.1, side * 0.13), hinge, DVec3::X, -side * raised)
            };
            lattice(&[tip(-1.0), turned((-0.05, 0.05), (-0.1, 0.1), DVec3::ZERO, DVec3::X, 0.0), tip(1.0)], DVec3::X)
        };
        // Upright: three sheets. The wing keeps its aspect ratio of 2, each
        // winglet has its own of 0.3, and each gets strips of its own, as
        // wide as those of the wing at most.
        let upright = wing_with_tips(90.0);
        let of_wing: Vec<f64> = upright
            .strips
            .iter()
            .zip(aspect_ratios(&upright))
            .filter(|(s, _)| s.normal.y.abs() > 0.5)
            .map(|(_, r)| r)
            .collect();
        assert_eq!((of_wing.len(), upright.strips.len()), (STRIPS_ACROSS, STRIPS_ACROSS + 2 * MIN_STRIPS));
        assert!(of_wing.iter().all(|r| (r - 2.0).abs() < 1e-6), "{of_wing:?}");
        assert!(aspect_ratios(&upright).iter().all(|r| (r - 2.0).abs() < 1e-6 || (r - 0.3).abs() < 1e-6));
        // Raised by 20°: one sheet of 26 cm. The number of strips follows
        // its width, not the number of its parts.
        let raised = wing_with_tips(20.0);
        assert_eq!(raised.strips.len(), STRIPS_ACROSS);
        assert!(aspect_ratios(&raised).iter().all(|r| *r > 2.1 && *r < 2.6), "{:?}", aspect_ratios(&raised));
    }

    #[test]
    fn a_bent_flap_changes_the_lift_in_proportion_to_the_bend() {
        // A flap of 3 cm behind a wing of 10 cm by 20 cm at 4°. Bent by
        // nothing it is flat paper; the lift changes by the same amount for
        // each tenth of a degree from there, through the angle of 0.5° below
        // which the two are one flat surface to the model.
        let lift = |bend: f64| {
            let hinge = DVec3::new(-0.05, 0.0, 0.0);
            let wing = turned((-0.05, 0.05), (-0.1, 0.1), hinge, DVec3::Z, 0.0);
            let flap = turned((-0.08, -0.05), (-0.1, 0.1), hinge, DVec3::Z, bend);
            attached(&lattice(&[wing, flap], DVec3::X), air(4.0, 0.0), DVec3::ZERO).0.y
        };
        let flat = lift(0.0);
        let per_degree = (lift(2.0) - flat) / 2.0;
        println!("lift {flat:.5}, change per degree of bend {per_degree:.5}");
        assert!(per_degree.abs() > 0.05 * flat.abs());
        for bend in [-2.0, -0.6, 0.6, 1.0, 4.0] {
            let change = lift(bend) - flat;
            assert!(
                (change / (per_degree * bend) - 1.0).abs() < 0.05,
                "{bend}°: {change} against {}",
                per_degree * bend
            );
        }
        // Below 0.5° the model takes the paper as flat.
        for bend in [0.1, 0.4] {
            assert!((lift(bend) - flat).abs() <= (per_degree * bend).abs() * 1.05, "{bend}°");
        }
    }

    #[test]
    fn the_air_follows_a_sharp_kink_only_in_part() {
        let strip = DVec3::Y;
        let slope = |degrees: f64| DVec3::new(degrees.to_radians().sin(), degrees.to_radians().cos(), 0.0);
        let turn = |degrees: f64| {
            followed(slope(degrees), strip, degrees.to_radians()).angle_between(strip).to_degrees() / degrees
        };
        // The shares of the plain flap in the source: 0.98, 0.72, 0.55.
        let shares = [turn(1.0), turn(10.0), turn(20.0), turn(30.0)];
        println!("share of a kink that the air follows at 1°, 10°, 20°, 30°: {shares:.3?}");
        assert!(shares[0] > 0.9999);
        assert!((shares[1] - 0.98).abs() < 0.03 && (shares[2] - 0.72).abs() < 0.03 && (shares[3] - 0.55).abs() < 0.04);
        // A panel that lies in the plane of its strip is left alone.
        assert!(followed(strip, strip, 0.5).distance(strip) < 1e-15);
    }

    #[test]
    fn a_narrow_surface_stalls_later_and_carries_vortex_lift() {
        // Torres and Mueller's angles up to which the flow stays attached:
        // 35° at an aspect ratio of 0.5 and below, 28° at 1, 13° at 2, a
        // straight line between the rows, and beyond them a fall toward the
        // 5° of a surface without ends.
        let later = |aspect_ratio: f64| FiniteSpan::new(aspect_ratio).stalls_later.to_degrees();
        let expected = [(0.1, 30.0), (0.5, 30.0), (1.0, 23.0), (1.125, 19.0), (2.0, 8.0), (4.0, 4.0), (16.0, 1.0)];
        for (aspect_ratio, degrees) in expected {
            assert!((later(aspect_ratio) - degrees).abs() < 1e-9, "{aspect_ratio}: {}", later(aspect_ratio));
        }
        // The side-edge constant: π up to an aspect ratio of 2, then the
        // same force per edge.
        let vortex = |aspect_ratio: f64| FiniteSpan::new(aspect_ratio).vortex_lift;
        assert_eq!([vortex(0.0), vortex(0.5), vortex(2.0), vortex(4.0)], [PI, PI, PI, PI / 2.0]);
        // Helmbold's lift slope over 2π.
        assert!((FiniteSpan::new(3.0).circulation_share - 3.0 / (2.0 + 13f64.sqrt())).abs() < 1e-12);
    }
}
