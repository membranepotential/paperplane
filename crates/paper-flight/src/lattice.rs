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

use std::f64::consts::PI;
use std::ops::Range;
use std::sync::Arc;

use paper_geom::{Angle, ConvexPolygon, DMat3, DVec2, DVec3, LENGTH_EPS};

use crate::surface::{Rigid, SAME_AREA, Surface, chords, effective_area, effective_extent, joined, within};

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
pub(crate) struct AttachedLoad([[f64; 6]; 21]);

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
    fn add_force(&mut self, a: &Motion, b: &Motion, point: DVec3, normal: DVec3) {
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

/// The directions from which the air comes that have a lattice of their own:
/// the nose, the tail, and the four sides.
pub(crate) const DIRECTIONS: [DVec3; 6] = [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z];

/// The band of the parting angle (D22, D55). Surfaces that meet along a line
/// where the paper turns by at most the parting angle are one sheet: the
/// lattice lays its strips across all of them, and the line is a kink in the
/// strips. Surfaces that meet at a larger angle get strips of their own. A
/// sheet that is tilted against the direction of the lattice by more than
/// the parting angle carries no vortices in that lattice: its flow is
/// separated whenever the air comes from near that direction. The two rules
/// share the angle, so a flap behind a wing stays part of the wing's strips
/// for as long as it would carry vortices at all.
///
/// The parting angle is not one number. The lattice is the mean of the
/// lattices for all parting angles in this band, weighted by [`parted`]. A
/// joint or a tilt that passes through the band moves the weight from one
/// lattice to the other step by step, so no load jumps. With one angle of
/// 30°, the middle of the band, the loads jumped where a turn or a tilt
/// passed it: the lift of the classic dart by 13 % where its wings were
/// raised by 15°, so that the halves turned by 30° against each other.
///
/// The width is our choice. The two lattices on either side of an angle
/// differ by up to a tenth of the lift of a wing (the dart above) and much
/// more for a flap (D55): 20° spread that over ten steps of the shape
/// screen's slider of hinges, which turns the halves of a wing by 2° per
/// step. The band holds no turn of a joint and no tilt of the presets as
/// they are folded: their turns lie between 0° and 20° (`suzanne`'s wing
/// halves, raised by 10° each) and from 80° on (keels), so their loads are
/// the same as with one angle of 30°.
const PARTING: [Angle; 2] = [Angle::from_degrees(20.0), Angle::from_degrees(40.0)];

/// Turns and tilts closer than this, in radians, are one: those of the two
/// halves of a mirror-symmetric plane differ by rounding.
const SAME_TURN: f64 = 1e-9;

/// A piece of the band of a smaller weight than this is left out of the
/// lattice: its loads would not show, and its strips would cost as much as
/// the others. A turn that lies exactly on an end of the band, such as that
/// of a winglet raised by 20°, would otherwise add a lattice of a weight of
/// 10⁻¹⁶.
const LEAST_SHARE: f64 = 1e-9;

/// The largest angle by which the air turns at a kink in the paper, the `S`
/// of [`followed`]. Fitted to the lift that plain flaps with a sealed gap
/// add, as a share of what they add per degree at small angles: 0.98 at
/// 10°, 0.72 at 20°, 0.55 at 30°, 0.48 at 40° for a flap of 20 % of the
/// chord (Torenbeek, "Synthesis of Subsonic Airplane Design", 1982, as
/// plotted by Olson, "Semi-Empirical Prediction of Aircraft Low-Speed
/// Aerodynamic Characteristics", AIAA 2015, figure 3a; read from the
/// figure). The fit gives 0.97, 0.74, 0.52 and 0.40. The data are for
/// airfoils at the Reynolds numbers of aircraft; none was found for a bent
/// sheet of paper.
const KINK_FOLLOWED: Angle = Angle::from_degrees(16.0);

/// A sheet gets one more strip only if its extent exceeds a whole number
/// of strip widths by more than this share of a strip width.
const COUNT_TOLERANCE: f64 = 1e-9;

/// Strips across the widest sheet. Narrower sheets get strips of about the
/// same width. From the convergence study in `docs/flight/README.md`.
const STRIPS_ACROSS: usize = 12;

/// Every sheet gets at least this many strips.
const MIN_STRIPS: usize = 2;

/// Panels along each strip. With four, the load along the chord is resolved
/// well enough that the lift from a pitching motion acts at the right place.
const PANELS_ALONG: usize = 4;

/// At a free end of a surface the lattice ends a quarter of a strip width
/// before the edge (Hough's rule, quoted in Mason, "Applied Computational
/// Aerodynamics", section 6.13). With it the lift converges with few strips.
const TIP_INSET: f64 = 0.25;

/// The share of the Kutta–Joukowski force that a leg of a vortex carries.
/// Air that crosses a wing sideways meets the legs, and in Weissinger's and
/// Queijo's theory the legs at both side edges carry its force in full.
/// Linehan and Mohseni ("Theoretical Prediction of Roll Moment due to
/// Sideslip for Thin Low-Aspect-Ratio Wings", AIAA Journal 57(4), 2019,
/// equations 4 to 11) measured half of the resulting roll moment on thin
/// flat plates of aspect ratio 0.75 to 3 at a Reynolds number of 75 000. On
/// the side that the air comes from, the vortex of the side edge rolls up
/// over the wing and follows the stream, so it carries no force; on the lee
/// side it carries all of it. The lattice does not know which side of a leg
/// faces the wind when it sets up its table of loads, so every leg carries
/// half. For a wing with two side edges that is the same roll moment.
const LEG_SHARE: f64 = 0.5;

/// The lines between the centre line of a strip and one of its edges on
/// which the lattice looks whether the outline of the paper runs on to the
/// edge without a step.
const EDGE_STEPS: usize = 4;

/// The last of these lines lies inside the strip by this share of half its
/// width: a step of the outline that lies exactly on the edge, such as the
/// side of a body under a wing, belongs to one of the two strips there. A
/// hundredth, 40 to 50 µm on the presets, also keeps the line off the seam
/// between two members of a sheet that ends on the edge, a gap of a few
/// micrometres; with a thousandth the line fell into the seam or onto the
/// paper beyond it by turns as a wing moved, and the pitch moment of the
/// classic dart jumped by a third where one wing turned past 78° (D55).
const EDGE_INSET: f64 = 1e-2;

/// Halvings by which the edge walk finds the side of a seam between two
/// members of a sheet: 24 put it within a 16-millionth of the reach of a
/// joint, far below any length the loads notice.
const SEAM_BISECTIONS: usize = 24;

/// An end of the paper that moves along the strip between two lines of the
/// edge walk as an edge swept by more than the second angle does is a step:
/// such an edge runs along the flow, as a side edge does. Up to the first
/// angle the outline runs on, as it did with the one angle of 80° before
/// D55; between the two the end goes part of the way, see [`follows`]. The
/// band is our choice: 2° keep the ends of every edge of the presets where
/// they were (the steepest that runs on is swept by 79.2°, the gentlest
/// step by 82.0°) and spread the move of a bound vortex over several steps
/// of a slider.
const STEEPEST_EDGE: [Angle; 2] = [Angle::from_degrees(80.0), Angle::from_degrees(82.0)];

/// Core radius of a vortex as seen from another sheet, as a fraction of the
/// strip width of the vortex. Without a core the velocity next to a vortex
/// line has no bound, and a control point of one sheet can lie on a vortex
/// line of another. Within one sheet no control point lies on a line, and a
/// core would only distort the result (AVL does the same).
const CORE: f64 = 0.1;

/// Paper that lies above or below a larger surface, closer to it than this,
/// in metres, feels no air of its own: the gap is thinner than the boundary layer, which is 1 to
/// 3 mm thick on a paper plane (`5·√(ν x / u)` for 5 to 20 cm of chord at 3
/// to 10 m/s). Without this rule two sheets that almost touch would each get
/// vortices, and the lattice would push them apart with forces that have no
/// bound.
const COVER: f64 = 0.002;

/// Chords and extents shorter than this, in metres, are left out.
const MIN_CHORD: f64 = 1e-6;

/// A pivot smaller than this fraction of the largest matrix entry is raised to
/// it, so that the solution stays finite for any geometry.
const SINGULAR: f64 = 1e-10;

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

/// A straight piece of a vortex on the paper.
struct Segment {
    from: DVec3,
    to: DVec3,
    /// The normal of the paper under the piece.
    normal: DVec3,
}

/// A horseshoe vortex before the strengths are known.
struct Vortex {
    /// Index of the sheet in the lattice.
    sheet: usize,
    /// The normal of the panel: no air flows through the paper along it.
    normal: DVec3,
    control: DVec3,
    /// The bound segment, across the strip from its left edge to its right
    /// edge.
    bound: Segment,
    /// The pieces of the two legs on the paper, in the direction of the
    /// vortex: from the trailing edge forward along the left edge of the
    /// strip, and back to the trailing edge along the right edge.
    legs: Vec<Segment>,
    /// Where the legs leave the paper: where the vortex comes onto the
    /// paper and where it leaves it.
    trailing: [DVec3; 2],
    width: f64,
}

/// A surface of a sheet, laid into the plane of the sheet's host.
struct Member<'a> {
    /// Index of the surface in the model.
    index: usize,
    surface: &'a Surface,
    /// Takes a point of the host's plane to where it lies on this surface.
    back: Rigid,
    /// The outlines in the host's coordinates.
    outlines: Vec<ConvexPolygon>,
    /// The normal, on the side of the host's normal.
    normal: DVec3,
}

/// The part of a line along the flow that lies on one member of a sheet,
/// between two positions along the line.
#[derive(Debug, Clone, Copy)]
struct Piece {
    /// Index of the member in the sheet.
    member: usize,
    /// The trailing end.
    start: f64,
    /// The leading end.
    end: f64,
}

/// The surfaces of one sheet, unfolded into the plane of the largest one, the
/// host, and the direction of the strips on it.
struct Sheet<'a> {
    host: &'a Surface,
    members: Vec<Member<'a>>,
    /// True if the sheet carries vortices in this lattice.
    lifting: bool,
    /// Unit vector in the host's coordinates along the strips, toward the
    /// leading edge.
    flow: DVec2,
    /// The range that the unfolded sheet covers across the strips.
    across: (f64, f64),
}

impl<'a> Sheet<'a> {
    /// The sheet of the surfaces with the indices `indices` for air from
    /// `from`. It carries vortices if it is tilted against `from` by at most
    /// the angle `parting`, in radians.
    fn new(surfaces: &'a [Surface], indices: &[usize], from: DVec3, parting: f64) -> Option<Sheet<'a>> {
        // The largest surface is the host. Of two that are equally large,
        // such as the halves of a wing, the one that the air meets first: the
        // lattice for air from the left is then the mirror image of the one
        // for air from the right.
        let upwind = |index: usize| surfaces[index].centre().dot(from);
        let host = indices.iter().copied().reduce(|best, next| {
            let (area, other) = (surfaces[best].area(), surfaces[next].area());
            let larger = other > area * (1.0 + SAME_AREA);
            let as_large = other >= area * (1.0 - SAME_AREA);
            if larger || (as_large && upwind(next) > upwind(best) + MIN_CHORD) { next } else { best }
        })?;
        let laid = laid_flat(surfaces, indices, host);
        let host = &surfaces[host];
        let members: Vec<Member> = indices
            .iter()
            .zip(laid)
            .map(|(&index, laid)| {
                let surface = &surfaces[index];
                let facing = laid.direction(surface.normal()).dot(host.normal());
                Member {
                    index,
                    surface,
                    back: laid.inverse(),
                    outlines: surface.outlines_in(host, &laid),
                    normal: if facing < 0.0 { -surface.normal() } else { surface.normal() },
                }
            })
            .collect();
        let extent = |direction: DVec2| {
            let corners = members.iter().flat_map(|member| &member.outlines).flat_map(|outline| outline.vertices());
            corners.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(direction.dot(*v)), hi.max(direction.dot(*v)))
            })
        };
        let lifting = tilt(host, from) <= parting;
        let flow = if lifting {
            host.in_plane((from - host.normal() * host.normal().dot(from)).normalize())
        } else {
            // Air that meets a sheet steeply flows around it the short way:
            // the strips lie across the longer side, as on a wing.
            let length = |axis: DVec2| extent(axis).1 - extent(axis).0;
            if length(DVec2::X) <= length(DVec2::Y) { DVec2::X } else { DVec2::Y }
        };
        let across = extent(flow.perp());
        Some(Sheet { host, members, lifting, flow, across })
    }

    fn has(&self, surface: usize) -> bool {
        self.members.iter().any(|member| member.index == surface)
    }

    /// The point of the paper at the position `s` across the strips and `t`
    /// along them, if it lies on the member with the index `member`. For a
    /// position beside that member: the point in its plane.
    fn point(&self, member: usize, s: f64, t: f64) -> DVec3 {
        self.members[member].back.point(self.host.point(self.flow.perp() * s + self.flow * t))
    }

    /// The members whose paper lies at the position `s` across the strips
    /// and `t` along them, or closer to it than `reach`.
    fn members_at(&self, s: f64, t: f64, reach: f64) -> impl Iterator<Item = &Member<'a>> {
        let position = self.flow.perp() * s + self.flow * t;
        self.members.iter().filter(move |member| within(&member.outlines, position, reach))
    }

    /// The point of the paper at the position `s` across the strips and `t`
    /// along them, and the normal of the paper there. Where two members
    /// meet, closer than `reach` to both, it is the mean of the two: the
    /// strips on both sides of a joint then share their edge, also where
    /// the thickness of a keel lies between the members. Beside the paper it
    /// is the point in the plane of the member with the index `beside`.
    fn paper_at(&self, s: f64, t: f64, beside: usize, reach: f64) -> (DVec3, DVec3) {
        let flat = self.host.point(self.flow.perp() * s + self.flow * t);
        let (count, point, normal) =
            self.members_at(s, t, reach).fold((0.0, DVec3::ZERO, DVec3::ZERO), |(count, point, normal), member| {
                (count + 1.0, point + member.back.point(flat), normal + member.normal)
            });
        if count > 0.0 {
            (point / count, normal.normalize())
        } else {
            (self.members[beside].back.point(flat), self.members[beside].normal)
        }
    }

    /// The paper along the line at the position `s` across the strips: each
    /// entry is one stretch of paper without a gap, as the pieces of it that
    /// lie on one member each, from the trailing edge forward. Pieces that
    /// come closer than `reach` are one stretch: a slit that narrow is
    /// thinner than the boundary layer, like the gap between two layers.
    fn chains(&self, s: f64, reach: f64) -> Vec<Vec<Piece>> {
        let Some(line) = Surface::line(self.flow, s) else { return Vec::new() };
        let on_member = |(member, outlines): (usize, &Vec<ConvexPolygon>)| {
            chords(outlines, &line).into_iter().map(move |(start, end)| Piece { member, start, end })
        };
        let mut pieces: Vec<Piece> =
            self.members.iter().map(|member| &member.outlines).enumerate().flat_map(on_member).collect();
        pieces.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut chains: Vec<Vec<Piece>> = Vec::new();
        for piece in pieces {
            let before = chains.last().and_then(|chain| chain.last()).copied();
            match (before, chains.last_mut()) {
                (Some(last), Some(chain)) if piece.start <= last.end + reach => {
                    // The pieces meet where the one before ends. What the
                    // unfolded outlines overlap is counted once.
                    if piece.end > last.end {
                        chain.push(Piece { start: last.end, ..piece });
                    }
                }
                _ => chains.push(vec![piece]),
            }
        }
        chains
    }
}

/// A smooth step from 0 at `low` to 1 at `high`, `3t² − 2t³` of the place `t`
/// between them; its slope is zero at both ends.
fn smooth_step(x: f64, low: f64, high: f64) -> f64 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The share of a move of an end of the paper between two lines of the edge
/// walk that the end of a strip follows, for the move along the strip over
/// the distance across, `slope`: 1 for an edge swept by up to the first
/// angle of [`STEEPEST_EDGE`], 0 for a step, and a smooth step between.
fn follows(slope: f64) -> f64 {
    let [gentle, step] = STEEPEST_EDGE.map(Angle::radians);
    1.0 - smooth_step(slope.abs().atan(), gentle, step)
}

/// The angle in radians by which the plane of `surface` is tilted against
/// the direction `from`: 0 if it lies along it, a right angle across it.
fn tilt(surface: &Surface, from: DVec3) -> f64 {
    surface.normal().dot(from).abs().min(1.0).asin()
}

/// The share of the parting angles of the band [`PARTING`] that are smaller
/// than `angle`, in radians: of the lattices of the band, the share in which
/// a joint that turns by `angle` parts its surfaces, and in which a sheet
/// tilted by `angle` carries no vortices. 0 below the band, 1 above it, and
/// a smooth step between, so that the loads change smoothly at its ends as
/// well.
fn parted(angle: f64) -> f64 {
    let [low, high] = PARTING.map(Angle::radians);
    smooth_step(angle, low, high)
}

/// The sheets of a lattice: the indices of the surfaces of each, and
/// whether it carries vortices.
type Layout = Vec<(Vec<usize>, bool)>;

/// The sheets of the lattice for air from `from` with the parting angle
/// `parting`, in radians.
fn layout(surfaces: &[Surface], from: DVec3, parting: f64) -> Layout {
    let groups = joined(surfaces, parting.cos());
    let lifting = |group: &[usize]| Sheet::new(surfaces, group, from, parting).is_some_and(|sheet| sheet.lifting);
    groups
        .into_iter()
        .map(|group| {
            let lifting = lifting(&group);
            (group, lifting)
        })
        .collect()
}

/// The angles in the band [`PARTING`], in radians and in increasing order, at
/// which the lattice for air from `from` changes: the turn of every joint,
/// and the tilt of every surface, which decides whether a sheet that it
/// hosts carries vortices.
fn changes(surfaces: &[Surface], from: DVec3) -> Vec<f64> {
    let [low, high] = PARTING.map(Angle::radians);
    let turns = surfaces
        .iter()
        .enumerate()
        .flat_map(|(i, surface)| (i + 1..surfaces.len()).filter_map(move |j| surface.joint(j)))
        .map(f64::acos);
    let tilts = surfaces.iter().map(|surface| tilt(surface, from));
    let mut angles: Vec<f64> = turns.chain(tilts).filter(|&angle| angle > low && angle < high).collect();
    angles.sort_by(f64::total_cmp);
    angles.dedup_by(|later, earlier| *later - *earlier <= SAME_TURN);
    angles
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
        let [low, high] = PARTING.map(Angle::radians);
        let bounds: Vec<f64> =
            std::iter::once(low).chain(changes(surfaces, from)).chain(std::iter::once(high)).collect();
        // Each piece as a parting angle in it, its weight, and its sheets.
        let mut pieces: Vec<(f64, f64, Layout)> = Vec::new();
        for piece in bounds.windows(2) {
            let parting = (piece[0] + piece[1]) / 2.0;
            let share = parted(piece[1]) - parted(piece[0]);
            let layout = layout(surfaces, from, parting);
            match pieces.last_mut() {
                Some((_, last_share, last)) if *last == layout => *last_share += share,
                _ => pieces.push((parting, share, layout)),
            }
        }
        let mut strips: Vec<Strip> = Vec::new();
        let mut vortices: Vec<PieceVortices> = Vec::new();
        for (parting, share, _) in pieces.into_iter().filter(|&(_, share, _)| share >= LEAST_SHARE) {
            let (piece_strips, mut piece_vortices) = Lattice::parted_at(surfaces, from, joint_reach, parting);
            // The vortices name their strips by their index in the lattice.
            piece_vortices.vortices.iter_mut().for_each(|v| v.strip += strips.len());
            strips.extend(piece_strips.into_iter().map(|strip| Strip { share, ..strip }));
            vortices.push(piece_vortices);
        }
        Lattice { strips, vortices: vortices.into() }
    }

    /// The strips of the lattice for air from `from` with the parting angle
    /// `parting`, in radians, and its vortices. A vortex names its strip by
    /// its index in the returned strips.
    fn parted_at(surfaces: &[Surface], from: DVec3, joint_reach: f64, parting: f64) -> (Vec<Strip>, PieceVortices) {
        let groups = joined(surfaces, parting.cos());
        let sheets: Vec<Sheet> = groups.iter().filter_map(|group| Sheet::new(surfaces, group, from, parting)).collect();
        let extent_of = |sheet: &Sheet| sheet.across.1 - sheet.across.0;
        let widest = sheets.iter().filter(|sheet| sheet.lifting).map(extent_of).fold(0.0, f64::max);
        let mut strips = Vec::new();
        // The vortices of each strip, from the leading edge back.
        let mut ranges: Vec<Range<usize>> = Vec::new();
        let mut vortices = Vec::new();
        for (sheet_index, sheet) in sheets.iter().enumerate() {
            let (low, high) = sheet.across;
            let extent = high - low;
            if extent.partial_cmp(&MIN_CHORD) != Some(std::cmp::Ordering::Greater) {
                continue;
            }
            // Two sheets of the same extent but for rounding, like the two
            // winglets of a plane, must get the same number of strips.
            let wanted =
                if widest > 0.0 { (extent * STRIPS_ACROSS as f64 / widest - COUNT_TOLERANCE).ceil() } else { 0.0 };
            let count = (wanted as usize).clamp(MIN_STRIPS, STRIPS_ACROSS);
            let members = &sheet.members;
            // Paper of another sheet that lies above or below a point, close
            // to it, and belongs to a larger surface than the paper at the
            // point. Two surfaces of the same area, such as the two sides of
            // a keel, both keep their vortices: neither is the one that lies
            // on the other, and a mirror-symmetric plane stays symmetric.
            let covered = |point: DVec3, member: usize| {
                let area = members[member].surface.area();
                let larger = |other: &Surface| other.area() > area * (1.0 + SAME_AREA);
                let others = surfaces.iter().enumerate().filter(|&(other, _)| !sheet.has(other));
                others.into_iter().any(|(_, other)| larger(other) && other.covers(point, COVER))
            };
            // A free end is one where no other sheet continues the paper.
            let half_strip = extent / (2.0 * count as f64);
            let free = |end: f64, inward: f64| {
                let chains = sheet.chains(end + inward * half_strip, joint_reach);
                let mut edges = chains
                    .iter()
                    .flatten()
                    .map(|piece| sheet.point(piece.member, end, (piece.start + piece.end) / 2.0));
                let touches = |edge: DVec3| {
                    surfaces.iter().enumerate().any(|(other, s)| !sheet.has(other) && s.reaches(edge, joint_reach))
                };
                if sheet.lifting && !edges.any(touches) { 1.0 } else { 0.0 }
            };
            let (free_low, free_high) = (free(low, 1.0), free(high, -1.0));
            // The aspect ratio of each member: the square of its extent
            // across the strips over its area, both with the paper that
            // continues it. The other half of a wing with dihedral makes the
            // two a wider wing, a flap behind a wing a deeper one; a keel or
            // a winglet at a right angle adds nothing, and neither does
            // paper that folds back.
            let aspect_ratios: Vec<f64> = members
                .iter()
                .map(|member| {
                    let upstream = member.back.direction(sheet.host.point(sheet.flow) - sheet.host.point(DVec2::ZERO));
                    let (low, high) =
                        effective_extent(surfaces, member.index, member.surface.in_plane(upstream).perp());
                    (high - low).powi(2) / effective_area(surfaces, member.index)
                })
                .collect();
            let width = extent / (count as f64 + TIP_INSET * (free_low + free_high));
            let start = low + TIP_INSET * width * free_low;
            for k in 0..count {
                let (left, right) = (start + k as f64 * width, start + (k + 1) as f64 * width);
                let middle = (left + right) / 2.0;
                for chain in sheet.chains(middle, joint_reach) {
                    let (Some(rear), Some(front)) = (chain.first(), chain.last()) else { continue };
                    let (trailing, leading) = (rear.start, front.end);
                    let chord = leading - trailing;
                    if chord <= MIN_CHORD {
                        continue;
                    }
                    let length = |piece: &Piece| piece.end - piece.start;
                    // An average along the centre line, weighted by length.
                    let average = |value: &dyn Fn(usize) -> f64| -> f64 {
                        chain.iter().map(|piece| value(piece.member) * length(piece) / chord).sum()
                    };
                    let centre: DVec3 = chain
                        .iter()
                        .map(|piece| {
                            sheet.point(piece.member, middle, (piece.start + piece.end) / 2.0) * (length(piece) / chord)
                        })
                        .sum();
                    let longest = chain
                        .iter()
                        .fold(*rear, |best, piece| if length(piece) > length(&best) { *piece } else { best });
                    if covered(centre, longest.member) {
                        continue;
                    }
                    // The member under the centre line at the position `t`
                    // along the strip.
                    let owner = |t: f64| chain[chain.iter().rposition(|piece| piece.start <= t).unwrap_or(0)].member;
                    let at = |s: f64, t: f64| sheet.paper_at(s, t, owner(t), joint_reach).0;
                    // The mean normal of the paper under the centre line
                    // between two positions along the strip, weighted by
                    // length. On flat paper it is the normal of the paper;
                    // across a kink it is the normal of the straight line
                    // between the two positions on paper without a step.
                    // The surfaces themselves can have a step at a joint:
                    // each lies in the middle of its stack of layers.
                    let slope = |from: f64, to: f64| {
                        let within =
                            |piece: &Piece| (piece.end.min(from.max(to)) - piece.start.max(from.min(to))).max(0.0);
                        let sum: DVec3 = chain.iter().map(|piece| members[piece.member].normal * within(piece)).sum();
                        sum.try_normalize().unwrap_or(members[owner((from + to) / 2.0)].normal)
                    };
                    let upstream = (at(middle, leading) - at(middle, trailing)).normalize();
                    let across_strip = slope(leading, trailing);
                    let strip_normal = (across_strip - upstream * upstream.dot(across_strip)).normalize();
                    // The sharpest kink under the strip: the largest angle
                    // between the normals of two members that it touches,
                    // on its centre line or at a corner of a panel.
                    let corners = (0..=PANELS_ALONG)
                        .map(|j| leading - chord * j as f64 / PANELS_ALONG as f64)
                        .flat_map(|t| [(left, t), (right, t)]);
                    let touched: Vec<DVec3> = chain
                        .iter()
                        .map(|piece| members[piece.member].normal)
                        .chain(
                            corners.flat_map(|(s, t)| sheet.members_at(s, t, joint_reach)).map(|member| member.normal),
                        )
                        .collect();
                    let kink =
                        touched.iter().flat_map(|a| touched.iter().map(|b| a.angle_between(*b))).fold(0.0, f64::max);
                    let first = vortices.len();
                    // The trailing and the leading end of the paper on the
                    // edge of the strip at `edge`, for as far as the outline
                    // runs on from the centre line to the edge. An end that
                    // jumps on the way, or paper that stops, is a step in
                    // the outline: the strip then keeps the end of its
                    // centre line, and its edge there is a side edge. An
                    // end that moves almost as steeply as a step goes part
                    // of the way, see [`follows`].
                    let ends_at = |edge: f64| -> (f64, f64) {
                        let stretch = |s: f64, near: (f64, f64)| {
                            let ends = |chain: &Vec<Piece>| Some((chain.first()?.start, chain.last()?.end));
                            let shared = |&(rear, front): &(f64, f64)| front.min(near.1) - rear.max(near.0);
                            let beside = sheet.chains(s, joint_reach);
                            let stretches = beside.iter().filter_map(ends).filter(|ends| shared(ends) > MIN_CHORD);
                            stretches.max_by(|a, b| shared(a).total_cmp(&shared(b)))
                        };
                        let reach = (edge - middle) * (1.0 - EDGE_INSET);
                        let spacing = reach.abs() / EDGE_STEPS as f64;
                        // The paper at `s`, or else at the nearest line on
                        // the way back to the centre if the gap there is
                        // narrower than the reach of a joint: such a gap is
                        // the seam between two members of the sheet, which
                        // laying them flat opens by a fraction of a
                        // millimetre as a joint turns (0.1 mm on `suzanne`
                        // with one wing at 118°). Taking the paper at the
                        // side of the seam keeps the ends moving smoothly as
                        // the seam opens (D55).
                        let paper_at = |s: f64, near: (f64, f64)| {
                            stretch(s, near).or_else(|| {
                                let mut inner = s - joint_reach * reach.signum();
                                stretch(inner, near)?;
                                let mut outer = s;
                                for _ in 0..SEAM_BISECTIONS {
                                    let half = (inner + outer) / 2.0;
                                    if stretch(half, near).is_some() { inner = half } else { outer = half }
                                }
                                stretch(inner, near)
                            })
                        };
                        let mut kept = (1.0, 1.0);
                        let mut last = (trailing, leading);
                        for step in 1..=EDGE_STEPS {
                            let s = middle + reach * step as f64 / EDGE_STEPS as f64;
                            let Some(next) = paper_at(s, last) else {
                                return (trailing, leading);
                            };
                            kept.0 *= follows((next.0 - last.0) / spacing);
                            kept.1 *= follows((next.1 - last.1) / spacing);
                            last = next;
                        }
                        (trailing + kept.0 * (last.0 - trailing), leading + kept.1 * (last.1 - leading))
                    };
                    if sheet.lifting {
                        let (ends_left, ends_right) = (ends_at(left), ends_at(right));
                        // Where the paper under a leg can change: where the
                        // centre line or the line of the leg passes from one
                        // member to the next.
                        let stops = |s: f64| -> Vec<f64> {
                            let beside = sheet.chains(s, joint_reach);
                            let ends = beside.iter().flatten().flat_map(|piece| [piece.start, piece.end]);
                            chain.iter().map(|piece| piece.start).chain(ends).collect()
                        };
                        let (stops_left, stops_right) = (stops(left), stops(right));
                        let panels = (0..PANELS_ALONG).map(|j| {
                            let share = |part: f64| (j as f64 + part) / PANELS_ALONG as f64;
                            let along = |part: f64| leading - chord * share(part);
                            let slope = slope(along(0.0), along(1.0));
                            let normal = followed(slope, strip_normal, kink);
                            // The bound segment joins the quarter points of
                            // the panel on the two edges of the strip, so on
                            // a swept wing it is swept. Each leg runs along
                            // its edge to the trailing edge of the paper
                            // there, and the legs of two neighbours lie on
                            // each other for their whole length.
                            let quarter = |(rear, front): (f64, f64)| front - (front - rear) * share(0.25);
                            // One leg, from the bound segment back to the
                            // trailing edge.
                            let leg = |s: f64, stops: &[f64], ends: (f64, f64)| {
                                let (trailing, quarter) = (ends.0, quarter(ends));
                                let mut stops: Vec<f64> =
                                    stops.iter().copied().filter(|&t| t > trailing && t < quarter).collect();
                                stops.extend([trailing, quarter]);
                                stops.sort_by(|a, b| b.total_cmp(a));
                                stops.dedup_by(|a, b| (*a - *b).abs() <= LENGTH_EPS);
                                let pieces = stops.windows(2).map(|pair| {
                                    let halfway = (pair[0] + pair[1]) / 2.0;
                                    let (_, normal) = sheet.paper_at(s, halfway, owner(halfway), joint_reach);
                                    Segment { from: at(s, pair[0]), to: at(s, pair[1]), normal }
                                });
                                pieces.collect::<Vec<Segment>>()
                            };
                            let bound = Segment {
                                from: at(left, quarter(ends_left)),
                                to: at(right, quarter(ends_right)),
                                normal: slope,
                            };
                            let forward = leg(left, &stops_left, ends_left).into_iter().rev().map(|piece| Segment {
                                from: piece.to,
                                to: piece.from,
                                ..piece
                            });
                            Vortex {
                                sheet: sheet_index,
                                normal,
                                control: at(middle, along(0.75)),
                                bound,
                                legs: forward.chain(leg(right, &stops_right, ends_right)).collect(),
                                trailing: [at(left, ends_left.0), at(right, ends_right.0)],
                                width,
                            }
                        });
                        let uncovered = |panel: &Vortex| !covered(panel.control, longest.member);
                        vortices.extend(panels.filter(uncovered));
                    }
                    strips.push(Strip {
                        surface: members[longest.member].index,
                        centre,
                        normal: strip_normal,
                        upstream,
                        chord,
                        width: extent / count as f64,
                        plate_coefficient: average(&|member| members[member].surface.plate_coefficient()),
                        span: FiniteSpan::new(average(&|member| aspect_ratios[member])),
                        attached: None,
                        share: 1.0,
                    });
                    ranges.push(first..vortices.len());
                }
            }
        }
        let factors = Factors::new(conditions(&vortices, -from), vortices.len());
        let circulations = circulations(&vortices, &factors);
        let mut kept: Vec<KeptVortex> = Vec::with_capacity(vortices.len());
        for (index, (strip, range)) in strips.iter_mut().zip(ranges).enumerate() {
            kept.extend(vortices[range.clone()].iter().map(|v| KeptVortex {
                strip: index,
                normal: v.normal,
                control: v.control,
                arms: arms(v),
            }));
            if !range.is_empty() {
                strip.attached = Some(attached_load(&kept[range.clone()], &circulations[range]));
            }
        }
        (strips, PieceVortices { vortices: kept, factors })
    }
}

/// The motions that lay the surfaces of a sheet into the plane of its host,
/// in the order of `indices`.
///
/// Paper folded from one sheet lies flat without a tear only if it has no
/// corner where the angles do not add up. A wing with dihedral whose rear
/// part is bent up has one: four surfaces meet in a point, and laid flat
/// they tear along one of the four joints. Which one must not depend on the
/// host, or the left half of a plane would get other strips than the right
/// half. The surfaces are therefore laid in rounds. Each round takes the
/// largest surfaces not yet laid that are joined to one that is, all of the
/// same area at once, and turns each about its joint with the surface laid
/// before the round that it continues best. The two halves of a wing come
/// first, then what hangs on each half, on both sides in the same way.
fn laid_flat(surfaces: &[Surface], indices: &[usize], host: usize) -> Vec<Rigid> {
    let position = |index: usize| indices.iter().position(|&other| other == index);
    let mut laid: Vec<Option<Rigid>> =
        indices.iter().map(|&index| (index == host).then_some(Rigid::IDENTITY)).collect();
    loop {
        // For each surface not yet laid: the laid one that it continues
        // best, with the motion that lays it.
        let next: Vec<(usize, Rigid)> = indices
            .iter()
            .enumerate()
            .filter(|&(member, _)| laid[member].is_none())
            .filter_map(|(member, &index)| {
                let onto = |&other: &usize| Some((surfaces[other].joint(index)?, laid[position(other)?]?, other));
                let (_, base, parent) = indices.iter().filter_map(onto).max_by(|a, b| a.0.total_cmp(&b.0))?;
                Some((member, surfaces[parent].laid_at_joint(index)?.then(&base)))
            })
            .collect();
        let largest = next.iter().map(|&(member, _)| surfaces[indices[member]].area()).fold(0.0, f64::max);
        if next.is_empty() {
            break;
        }
        for (member, motion) in next {
            if surfaces[indices[member]].area() >= largest * (1.0 - SAME_AREA) {
                laid[member] = Some(motion);
            }
        }
    }
    // Every surface of a sheet is joined to the others; one that were not
    // would stay where it is.
    laid.into_iter().map(|motion| motion.unwrap_or(Rigid::IDENTITY)).collect()
}

/// The direction along which no air flows through a panel: the normal
/// `slope` of the panel, but turned away from the normal `strip` of its
/// strip by no more than the air follows.
///
/// A kink in the paper turns the air like a flap. Thin-airfoil theory, and
/// with it the lattice, lets the air follow a kink of any angle. Real air
/// follows a small kink and leaves the paper behind a sharp one: a plain
/// flap with a sealed gap adds 0.98 of the lift of small angles at 10°, 0.72
/// at 20° and 0.55 at 30° (see [`KINK_FOLLOWED`]). The model turns the air at
/// a kink of the angle `δ` by `δ / (1 + (δ / S)⁴)^¼` and scales the slopes of
/// all panels of a strip by that ratio, for the sharpest kink `kink` under
/// the strip, in radians.
fn followed(slope: DVec3, strip: DVec3, kink: f64) -> DVec3 {
    let share = (1.0 + (kink / KINK_FOLLOWED.radians()).powi(4)).powf(-0.25);
    let aside = slope - strip * strip.dot(slope);
    let (sine, cosine) = (aside.length().atan2(strip.dot(slope)) * share).sin_cos();
    strip * cosine + aside.normalize_or_zero() * sine
}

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

/// The matrix of the conditions of the vortices, whose lines leave toward
/// `wake`: row `i` holds the velocity that each vortex of unit strength
/// induces at the control point of vortex `i`, along its normal.
fn conditions(vortices: &[Vortex], wake: DVec3) -> Vec<f64> {
    let n = vortices.len();
    let mut matrix = Vec::with_capacity(n * n);
    for at in vortices {
        matrix.extend(vortices.iter().map(|vortex| {
            let core = if vortex.sheet == at.sheet { 0.0 } else { CORE * vortex.width };
            induced(at.control, vortex, wake, core).dot(at.normal)
        }));
    }
    matrix
}

/// The strengths of the vortices: the strength of each is the product of its
/// row with the motion. No flow through the paper: the velocity the vortices
/// induce along the normal cancels that of the motion, `air − ω × r`, at each
/// control point.
fn circulations(vortices: &[Vortex], factors: &Factors) -> Vec<Motion> {
    let mut through: Vec<Motion> = vortices.iter().map(|v| motion(-v.normal, v.control.cross(v.normal))).collect();
    factors.solve(&mut through);
    through
}

/// The pieces of a vortex that carry force. Kutta–Joukowski: a piece `l` of
/// a vortex of strength `Γ` in the air stream `u` feels the force
/// `ρ Γ u × l`. Of that the part along the normal `n` of the paper under the
/// piece is kept, `ρ Γ u · (l × n)`: a sharp edge carries no suction. The
/// force acts at the middle of the piece. Only the pieces on the paper carry
/// force: the bound piece in full, and the two legs by [`LEG_SHARE`].
fn arms(vortex: &Vortex) -> Vec<Arm> {
    let pieces = std::iter::once((&vortex.bound, 1.0)).chain(vortex.legs.iter().map(|leg| (leg, LEG_SHARE)));
    pieces
        .map(|(piece, share)| Arm {
            point: (piece.from + piece.to) / 2.0,
            along: piece.to - piece.from,
            share,
            normal: piece.normal,
        })
        .collect()
}

/// The load on the vortices of one strip, see [`arms`].
fn attached_load(vortices: &[KeptVortex], circulations: &[Motion]) -> AttachedLoad {
    let mut load = AttachedLoad([[0.0; 6]; 21]);
    for (v, circulation) in vortices.iter().zip(circulations) {
        for piece in &v.arms {
            let arm = piece.arm(piece.normal);
            // `u · arm` with the air stream `u = air − ω × point`.
            let stream = motion(arm, -piece.point.cross(arm));
            load.add_force(circulation, &stream, piece.point, piece.normal);
        }
    }
    load
}

/// A piece of a vortex that carries force (see [`arms`]), body frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Arm {
    /// Where the force acts: the middle of the piece.
    pub point: DVec3,
    /// The piece `l`, in the direction of the vortex, metres.
    pub along: DVec3,
    /// The share of the force that the piece carries.
    pub share: f64,
    /// The normal of the paper under the piece.
    pub normal: DVec3,
}

impl Arm {
    /// `(l × normal)` times the share: the force per unit of strength and
    /// density is `(u · arm) normal`.
    fn arm(&self, normal: DVec3) -> DVec3 {
        self.along.cross(normal) * self.share
    }
}

/// A vortex as the loads of a bent plane need it (D48).
#[derive(Debug, Clone)]
pub(crate) struct KeptVortex {
    /// Index of its strip in [`Lattice::strips`].
    pub strip: usize,
    pub normal: DVec3,
    pub control: DVec3,
    pub arms: Vec<Arm>,
}

/// The vortices of the lattice for one piece of the band of parting angles
/// (see [`Lattice::new`]) and the factored matrix of their conditions. Kept
/// for the loads of a bent plane: its turned paper asks for new strengths of
/// the same vortices, one solve with these factors (D48).
#[derive(Debug, Clone)]
pub(crate) struct PieceVortices {
    pub vortices: Vec<KeptVortex>,
    factors: Factors,
}

/// How the paper under a strip or a vortex has moved by bending (D48): it
/// has turned by `rotation` and moves with the velocity
/// `velocity + spin × x` at the body point `x`. The lattice keeps the places
/// of its vortices; only their directions turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PaperMotion {
    pub rotation: DMat3,
    /// Velocity of the paper at the origin of the body frame, m/s.
    pub velocity: DVec3,
    /// Rate of turn of the paper, rad/s, body frame.
    pub spin: DVec3,
}

impl PaperMotion {
    /// m/s, body frame.
    pub(crate) fn velocity_at(&self, x: DVec3) -> DVec3 {
        self.velocity + self.spin.cross(x)
    }
}

impl PieceVortices {
    /// The force of attached flow on each vortex of the bent paper and its
    /// torque about the centre of mass, body frame, per unit of air density.
    /// `paper[i]` is how the paper under vortex `i` has moved. The air
    /// velocity `air` at the centre of mass and the angular velocity `omega`
    /// are in the body frame.
    ///
    /// No flow through the turned paper at the control points, which see the
    /// air less the motion of the body and of the paper; the matrix of the
    /// conditions stays: the vortices of a piece of paper that turns as a
    /// whole turn with it, so what they induce along its normal does not
    /// change. The force of each piece is that of [`arms`] with the turned
    /// normal `n'` in place of `n`, `ρ Γ u · (l × n') n'`, and the piece `l`
    /// where it was. Turning `l` with the paper as well lifts the dart's
    /// wings, raised by 10°, by 0.940 of the level wings where the reshaped
    /// dart lifts 0.913; with `l` kept, 0.930 (D48, "Checks").
    pub(crate) fn bent_loads(&self, air: DVec3, omega: DVec3, paper: &[PaperMotion]) -> Vec<(DVec3, DVec3)> {
        let stream = |p: &PaperMotion, at: DVec3| air - omega.cross(at) - p.velocity_at(at);
        let mut strengths: Vec<[f64; 1]> = self
            .vortices
            .iter()
            .zip(paper)
            .map(|(v, p)| [-(p.rotation * v.normal).dot(stream(p, v.control))])
            .collect();
        self.factors.solve(&mut strengths);
        self.vortices
            .iter()
            .zip(paper)
            .zip(strengths)
            .map(|((v, p), [strength])| {
                v.arms.iter().fold((DVec3::ZERO, DVec3::ZERO), |(force, torque), piece| {
                    let normal = p.rotation * piece.normal;
                    let f = normal * (strength * stream(p, piece.point).dot(piece.arm(normal)));
                    (force + f, torque + piece.point.cross(f))
                })
            })
            .collect()
    }
}

impl PieceVortices {
    /// FX3 probe: as [`PieceVortices::bent_loads`], but the condition of
    /// each vortex sees the paper at its control point, `control[i]`, and
    /// each piece of it the paper under the piece, `arms[i][j]`. The force
    /// of each piece, per unit of air density, body frame.
    #[cfg(test)]
    pub(crate) fn bent_arm_forces(
        &self,
        air: DVec3,
        omega: DVec3,
        control: &[PaperMotion],
        arms: &[Vec<PaperMotion>],
    ) -> Vec<Vec<DVec3>> {
        let stream = |p: &PaperMotion, at: DVec3| air - omega.cross(at) - p.velocity_at(at);
        let mut strengths: Vec<[f64; 1]> = self
            .vortices
            .iter()
            .zip(control)
            .map(|(v, p)| [-(p.rotation * v.normal).dot(stream(p, v.control))])
            .collect();
        self.factors.solve(&mut strengths);
        self.vortices
            .iter()
            .zip(arms)
            .zip(strengths)
            .map(|((v, papers), [strength])| {
                v.arms
                    .iter()
                    .zip(papers)
                    .map(|(piece, p)| {
                        let normal = p.rotation * piece.normal;
                        normal * (strength * stream(p, piece.point).dot(piece.arm(normal)))
                    })
                    .collect()
            })
            .collect()
    }
}

/// Velocity at `p` induced by a horseshoe vortex of unit strength.
fn induced(p: DVec3, vortex: &Vortex, wake: DVec3, core: f64) -> DVec3 {
    let [start, end] = vortex.trailing;
    let pieces = std::iter::once(&vortex.bound).chain(&vortex.legs);
    let on_paper: DVec3 = pieces.map(|piece| segment(p, piece.from, piece.to, core)).sum();
    on_paper - ray(p, start, wake, core) + ray(p, end, wake, core)
}

/// Velocity at `p` induced by a straight vortex of unit strength from `a` to
/// `b` (Biot–Savart; Mason, eq. 6-48, after Bertin and Smith). `core` is the
/// core radius in metres.
fn segment(p: DVec3, a: DVec3, b: DVec3, core: f64) -> DVec3 {
    let (r0, r1, r2) = (b - a, p - a, p - b);
    let cross = r1.cross(r2);
    let denominator = cross.length_squared() + core * core * r0.length_squared();
    let (d1, d2) = (r1.length(), r2.length());
    if denominator < f64::MIN_POSITIVE || d1 < MIN_CHORD * MIN_CHORD || d2 < MIN_CHORD * MIN_CHORD {
        return DVec3::ZERO;
    }
    cross * (r0.dot(r1 / d1 - r2 / d2) / (4.0 * PI * denominator))
}

/// Velocity at `p` induced by a straight vortex of unit strength from `a` to
/// infinity along the unit vector `direction` (Mason, eq. 6-42).
fn ray(p: DVec3, a: DVec3, direction: DVec3, core: f64) -> DVec3 {
    let r1 = p - a;
    let cross = direction.cross(r1);
    let denominator = cross.length_squared() + core * core;
    let d1 = r1.length();
    if denominator < f64::MIN_POSITIVE || d1 < MIN_CHORD * MIN_CHORD {
        return DVec3::ZERO;
    }
    cross * ((1.0 + direction.dot(r1) / d1) / (4.0 * PI * denominator))
}

/// A square matrix factored by Gaussian elimination with row pivoting,
/// `P A = L U`, so that each further right-hand side costs `n²` (D48).
#[derive(Debug, Clone)]
pub(crate) struct Factors {
    n: usize,
    /// Row by row: `U` on and above the diagonal, the multipliers of `L`
    /// below it. The rows are in their order after all swaps.
    lu: Vec<f64>,
    /// The row that elimination step `k` swapped with row `k`.
    swaps: Vec<usize>,
}

impl Factors {
    /// `matrix` holds `n × n` numbers row by row.
    pub(crate) fn new(mut matrix: Vec<f64>, n: usize) -> Factors {
        debug_assert_eq!(matrix.len(), n * n);
        let floor = SINGULAR * matrix.iter().fold(0.0, |largest: f64, x| largest.max(x.abs()));
        let mut swaps = Vec::with_capacity(n);
        for col in 0..n {
            let pivot_row = (col..n)
                .max_by(|&i, &j| matrix[i * n + col].abs().total_cmp(&matrix[j * n + col].abs()))
                .unwrap_or(col);
            swaps.push(pivot_row);
            if pivot_row != col {
                for k in 0..n {
                    matrix.swap(col * n + k, pivot_row * n + k);
                }
            }
            if matrix[col * n + col].abs() < floor {
                matrix[col * n + col] = floor;
            }
            let (upper, lower) = matrix.split_at_mut((col + 1) * n);
            let pivot = &upper[col * n..];
            for row in lower.chunks_exact_mut(n) {
                let factor = row[col] / pivot[col];
                row[col] = factor;
                if factor != 0.0 {
                    row[col + 1..].iter_mut().zip(&pivot[col + 1..]).for_each(|(x, p)| *x -= factor * p);
                }
            }
        }
        Factors { n, lu: matrix, swaps }
    }

    /// Solves `A x = rhs` in place for the `C` columns of `rhs` at once.
    /// Every entry sees the same operations in the same order as in an
    /// elimination that carries the right-hand side along, so the strengths
    /// of the stiff lattice are what they were before the factors were
    /// kept, bit for bit.
    pub(crate) fn solve<const C: usize>(&self, rhs: &mut [[f64; C]]) {
        let n = self.n;
        debug_assert_eq!(rhs.len(), n);
        for (col, &swap) in self.swaps.iter().enumerate() {
            rhs.swap(col, swap);
        }
        for col in 0..n {
            let (upper, lower) = rhs.split_at_mut(col + 1);
            let solved = &upper[col];
            for (k, row) in lower.iter_mut().enumerate() {
                let factor = self.lu[(col + 1 + k) * n + col];
                if factor != 0.0 {
                    row.iter_mut().zip(solved).for_each(|(x, p)| *x -= factor * p);
                }
            }
        }
        for col in (0..n).rev() {
            let (upper, lower) = rhs.split_at_mut(col + 1);
            let row = &mut upper[col];
            for (k, solved) in lower.iter().enumerate() {
                let factor = self.lu[col * n + col + 1 + k];
                row.iter_mut().zip(solved).for_each(|(x, s)| *x -= factor * s);
            }
            let pivot = self.lu[col * n + col];
            row.iter_mut().for_each(|x| *x /= pivot);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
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

    #[test]
    fn the_solver_survives_a_singular_matrix() {
        let mut solved = vec![[1.0; 6], [2.0; 6]];
        Factors::new(vec![1.0, 2.0, 2.0, 4.0], 2).solve(&mut solved);
        assert!(solved.iter().flatten().all(|x| x.is_finite()));
        let mut solved = vec![[3.0; 6], [5.0; 6]];
        Factors::new(vec![2.0, 1.0, 1.0, 3.0], 2).solve(&mut solved);
        assert!((solved[0][0] - 0.8).abs() < 1e-12 && (solved[1][5] - 1.4).abs() < 1e-12);
    }
}
