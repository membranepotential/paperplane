//! Sheets: the surfaces that the lattice of one direction treats as one
//! piece of paper (D22, D55), unfolded into the plane of the largest, and
//! the band of parting angles that blends between the ways to group them.

use paper_geom::{Angle, ConvexPolygon, DVec2, DVec3};

use super::MIN_CHORD;
use crate::surface::{Rigid, SAME_AREA, Surface, chords, joined, within};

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
pub(super) const PARTING: [Angle; 2] = [Angle::from_degrees(20.0), Angle::from_degrees(40.0)];

/// Turns and tilts closer than this, in radians, are one: those of the two
/// halves of a mirror-symmetric plane differ by rounding.
const SAME_TURN: f64 = 1e-9;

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

/// A surface of a sheet, laid into the plane of the sheet's host.
pub(super) struct Member<'a> {
    /// Index of the surface in the model.
    pub(super) index: usize,
    pub(super) surface: &'a Surface,
    /// Takes a point of the host's plane to where it lies on this surface.
    pub(super) back: Rigid,
    /// The outlines in the host's coordinates.
    pub(super) outlines: Vec<ConvexPolygon>,
    /// The normal, on the side of the host's normal.
    pub(super) normal: DVec3,
}

/// The part of a line along the flow that lies on one member of a sheet,
/// between two positions along the line.
#[derive(Debug, Clone, Copy)]
pub(super) struct Piece {
    /// Index of the member in the sheet.
    pub(super) member: usize,
    /// The trailing end.
    pub(super) start: f64,
    /// The leading end.
    pub(super) end: f64,
}

impl Piece {
    pub(super) fn length(&self) -> f64 {
        self.end - self.start
    }

    /// The position half-way between the two ends.
    pub(super) fn middle(&self) -> f64 {
        (self.start + self.end) / 2.0
    }
}

/// The surfaces of one sheet, unfolded into the plane of the largest one, the
/// host, and the direction of the strips on it.
pub(super) struct Sheet<'a> {
    pub(super) host: &'a Surface,
    pub(super) members: Vec<Member<'a>>,
    /// True if the sheet carries vortices in this lattice.
    pub(super) lifting: bool,
    /// Unit vector in the host's coordinates along the strips, toward the
    /// leading edge.
    pub(super) flow: DVec2,
    /// The range that the unfolded sheet covers across the strips.
    pub(super) across: (f64, f64),
}

impl<'a> Sheet<'a> {
    /// The sheet of the surfaces with the indices `indices` for air from
    /// `from`. It carries vortices if it is tilted against `from` by at most
    /// the angle `parting`, in radians.
    pub(super) fn new(surfaces: &'a [Surface], indices: &[usize], from: DVec3, parting: f64) -> Option<Sheet<'a>> {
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

    pub(super) fn has(&self, surface: usize) -> bool {
        self.members.iter().any(|member| member.index == surface)
    }

    /// The point of the paper at the position `s` across the strips and `t`
    /// along them, if it lies on the member with the index `member`. For a
    /// position beside that member: the point in its plane.
    pub(super) fn point(&self, member: usize, s: f64, t: f64) -> DVec3 {
        self.members[member].back.point(self.host.point(self.flow.perp() * s + self.flow * t))
    }

    /// The members whose paper lies at the position `s` across the strips
    /// and `t` along them, or closer to it than `reach`.
    pub(super) fn members_at(&self, s: f64, t: f64, reach: f64) -> impl Iterator<Item = &Member<'a>> {
        let position = self.flow.perp() * s + self.flow * t;
        self.members.iter().filter(move |member| within(&member.outlines, position, reach))
    }

    /// The point of the paper at the position `s` across the strips and `t`
    /// along them, and the normal of the paper there. Where two members
    /// meet, closer than `reach` to both, it is the mean of the two: the
    /// strips on both sides of a joint then share their edge, also where
    /// the thickness of a keel lies between the members. Beside the paper it
    /// is the point in the plane of the member with the index `beside`.
    pub(super) fn paper_at(&self, s: f64, t: f64, beside: usize, reach: f64) -> (DVec3, DVec3) {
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
    pub(super) fn chains(&self, s: f64, reach: f64) -> Vec<Vec<Piece>> {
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
pub(super) fn follows(slope: f64) -> f64 {
    let [gentle, step] = STEEPEST_EDGE.map(Angle::radians);
    1.0 - smooth_step(slope.abs().atan(), gentle, step)
}

/// The angle in radians by which the plane of `surface` is tilted against
/// the direction `from`: 0 if it lies along it, a right angle across it.
pub(super) fn tilt(surface: &Surface, from: DVec3) -> f64 {
    surface.normal().dot(from).abs().min(1.0).asin()
}

/// The share of the parting angles of the band [`PARTING`] that are smaller
/// than `angle`, in radians: of the lattices of the band, the share in which
/// a joint that turns by `angle` parts its surfaces, and in which a sheet
/// tilted by `angle` carries no vortices. 0 below the band, 1 above it, and
/// a smooth step between, so that the loads change smoothly at its ends as
/// well.
pub(super) fn parted(angle: f64) -> f64 {
    let [low, high] = PARTING.map(Angle::radians);
    smooth_step(angle, low, high)
}

/// The sheets of a lattice: the indices of the surfaces of each, and
/// whether it carries vortices.
pub(super) type Layout = Vec<(Vec<usize>, bool)>;

/// The sheets of the lattice for air from `from` with the parting angle
/// `parting`, in radians.
pub(super) fn layout(surfaces: &[Surface], from: DVec3, parting: f64) -> Layout {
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
pub(super) fn changes(surfaces: &[Surface], from: DVec3) -> Vec<f64> {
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
pub(super) fn followed(slope: DVec3, strip: DVec3, kink: f64) -> DVec3 {
    let share = (1.0 + (kink / KINK_FOLLOWED.radians()).powi(4)).powf(-0.25);
    let aside = slope - strip * strip.dot(slope);
    let (sine, cosine) = (aside.length().atan2(strip.dot(slope)) * share).sin_cos();
    strip * cosine + aside.normalize_or_zero() * sine
}
