//! The lattice of one piece of the band of parting angles: its sheets cut
//! into strips across the flow, the horseshoe vortices on the strips of a
//! lifting sheet, and the solve for their strengths.
//!
//! [`parted_at`] goes through the steps: [`SheetCut`] cuts one sheet into
//! strips, [`StripChain`] is the paper under the centre line of one strip
//! and lays its vortices, and [`Laid::solved`] solves the conditions of all
//! vortices at once.

use std::ops::Range;

use paper_geom::{DVec2, DVec3, LENGTH_EPS};

use super::sheet::{Piece, Sheet, followed, follows};
use super::span::FiniteSpan;
use super::vortex::{Segment, Vortex, arms, attached_load, circulations, conditions};
use super::{KeptVortex, MIN_CHORD, PieceVortices, Strip};
use crate::linalg::Factors;
use crate::surface::{SAME_AREA, Surface, effective_area, effective_extent, joined};

/// A sheet gets one more strip only if its extent exceeds a whole number
/// of strip widths by more than this share of a strip width.
const COUNT_TOLERANCE: f64 = 1e-9;

/// Strips across the widest sheet. Narrower sheets get strips of about the
/// same width. From the convergence study in `docs/flight/README.md`.
pub(super) const STRIPS_ACROSS: usize = 12;

/// Every sheet gets at least this many strips.
pub(super) const MIN_STRIPS: usize = 2;

/// Panels along each strip. With four, the load along the chord is resolved
/// well enough that the lift from a pitching motion acts at the right place.
const PANELS_ALONG: usize = 4;

/// At a free end of a surface the lattice ends a quarter of a strip width
/// before the edge (Hough's rule, quoted in Mason, "Applied Computational
/// Aerodynamics", section 6.13). With it the lift converges with few strips.
const TIP_INSET: f64 = 0.25;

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

/// Paper that lies above or below a larger surface, closer to it than this,
/// in metres, feels no air of its own: the gap is thinner than the boundary layer, which is 1 to
/// 3 mm thick on a paper plane (`5·√(ν x / u)` for 5 to 20 cm of chord at 3
/// to 10 m/s). Without this rule two sheets that almost touch would each get
/// vortices, and the lattice would push them apart with forces that have no
/// bound.
const COVER: f64 = 0.002;

/// The strips of the lattice for air from `from` with the parting angle
/// `parting`, in radians, and its vortices. A vortex names its strip by
/// its index in the returned strips.
pub(super) fn parted_at(
    surfaces: &[Surface],
    from: DVec3,
    joint_reach: f64,
    parting: f64,
) -> (Vec<Strip>, PieceVortices) {
    let groups = joined(surfaces, parting.cos());
    let sheets: Vec<Sheet> = groups.iter().filter_map(|group| Sheet::new(surfaces, group, from, parting)).collect();
    let extent_of = |sheet: &Sheet| sheet.across.1 - sheet.across.0;
    let widest = sheets.iter().filter(|sheet| sheet.lifting).map(extent_of).fold(0.0, f64::max);
    let mut laid = Laid::default();
    for (index, sheet) in sheets.iter().enumerate() {
        if let Some(cut) = SheetCut::new(surfaces, sheet, index, joint_reach, widest) {
            cut.lay(&mut laid);
        }
    }
    laid.solved(from)
}

/// The strips laid so far, the range of the vortices of each in
/// `vortices`, and the vortices, of each strip from the leading edge back.
#[derive(Default)]
struct Laid {
    strips: Vec<Strip>,
    ranges: Vec<Range<usize>>,
    vortices: Vec<Vortex>,
}

impl Laid {
    /// The strips with the loads of their vortices, and the vortices with
    /// the factored matrix of their conditions: one solve for all of them.
    fn solved(self, from: DVec3) -> (Vec<Strip>, PieceVortices) {
        let Laid { mut strips, ranges, vortices } = self;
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

/// One sheet, cut into strips across the flow: what all its strips share.
struct SheetCut<'a> {
    surfaces: &'a [Surface],
    sheet: &'a Sheet<'a>,
    /// The index of the sheet among the sheets of its piece of the band.
    index: usize,
    joint_reach: f64,
    /// The extent of the sheet across the strips, metres.
    extent: f64,
    /// The number of strips.
    count: usize,
    /// The aspect ratio of each member: the square of its extent across
    /// the strips over its area, both with the paper that continues it. The
    /// other half of a wing with dihedral makes the two a wider wing, a
    /// flap behind a wing a deeper one; a keel or a winglet at a right angle
    /// adds nothing, and neither does paper that folds back.
    aspect_ratios: Vec<f64>,
}

impl<'a> SheetCut<'a> {
    /// The cut of `sheet`, the sheet with the index `index` of its piece,
    /// whose lifting sheets are at most `widest` across. `None` if the sheet
    /// is too narrow for a strip.
    fn new(
        surfaces: &'a [Surface],
        sheet: &'a Sheet<'a>,
        index: usize,
        joint_reach: f64,
        widest: f64,
    ) -> Option<SheetCut<'a>> {
        let (low, high) = sheet.across;
        let extent = high - low;
        if extent.partial_cmp(&MIN_CHORD) != Some(std::cmp::Ordering::Greater) {
            return None;
        }
        // Two sheets of the same extent but for rounding, like the two
        // winglets of a plane, must get the same number of strips.
        let wanted = if widest > 0.0 { (extent * STRIPS_ACROSS as f64 / widest - COUNT_TOLERANCE).ceil() } else { 0.0 };
        let count = (wanted as usize).clamp(MIN_STRIPS, STRIPS_ACROSS);
        let aspect_ratios = sheet
            .members
            .iter()
            .map(|member| {
                let upstream = member.back.direction(sheet.host.point(sheet.flow) - sheet.host.point(DVec2::ZERO));
                let (low, high) = effective_extent(surfaces, member.index, member.surface.in_plane(upstream).perp());
                (high - low).powi(2) / effective_area(surfaces, member.index)
            })
            .collect();
        Some(SheetCut { surfaces, sheet, index, joint_reach, extent, count, aspect_ratios })
    }

    /// Adds the strips of the sheet to `laid`, and the vortices of a lifting
    /// sheet. A free end of the sheet keeps the strips [`TIP_INSET`] of a
    /// strip width away from its edge.
    fn lay(&self, laid: &mut Laid) {
        let (low, high) = self.sheet.across;
        let (free_low, free_high) = (self.free(low, 1.0), self.free(high, -1.0));
        let width = self.extent / (self.count as f64 + TIP_INSET * (free_low + free_high));
        let start = low + TIP_INSET * width * free_low;
        for k in 0..self.count {
            let (left, right) = (start + k as f64 * width, start + (k + 1) as f64 * width);
            let middle = (left + right) / 2.0;
            for chain in self.sheet.chains(middle, self.joint_reach) {
                let Some(strip) = StripChain::new(self, &chain, left, right, middle) else { continue };
                let centre = strip.centre();
                let longest = strip.longest();
                if self.covered(centre, longest.member) {
                    continue;
                }
                let upstream = strip.upstream();
                let normal = strip.normal(upstream);
                let first = laid.vortices.len();
                if self.sheet.lifting {
                    let kink = strip.kink();
                    let edges = [strip.edge(left), strip.edge(right)];
                    let vortices = (0..PANELS_ALONG).map(|j| strip.vortex(j, &edges, normal, kink, width));
                    laid.vortices.extend(vortices.filter(|vortex| !self.covered(vortex.control, longest.member)));
                }
                laid.strips.push(Strip {
                    surface: self.sheet.members[longest.member].index,
                    centre,
                    normal,
                    upstream,
                    chord: strip.chord,
                    width: self.extent / self.count as f64,
                    plate_coefficient: strip.average(|member| self.sheet.members[member].surface.plate_coefficient()),
                    span: FiniteSpan::new(strip.average(|member| self.aspect_ratios[member])),
                    attached: None,
                    share: 1.0,
                });
                laid.ranges.push(first..laid.vortices.len());
            }
        }
    }

    /// Whether paper of another sheet lies above or below `point`, close to
    /// it, and belongs to a larger surface than `member`, the member of the
    /// paper at the point. Two surfaces of the same area, such as the two
    /// sides of a keel, both keep their vortices: neither is the one that
    /// lies on the other, and a mirror-symmetric plane stays symmetric.
    fn covered(&self, point: DVec3, member: usize) -> bool {
        let area = self.sheet.members[member].surface.area();
        let larger = |other: &Surface| other.area() > area * (1.0 + SAME_AREA);
        let mut others = self.surfaces.iter().enumerate().filter(|&(other, _)| !self.sheet.has(other));
        others.any(|(_, other)| larger(other) && other.covers(point, COVER))
    }

    /// 1 if the end `end` of a lifting sheet is free, 0 otherwise. `inward`
    /// is the direction from the end into the sheet. A free end is one where
    /// no other sheet continues the paper.
    fn free(&self, end: f64, inward: f64) -> f64 {
        let half_strip = self.extent / (2.0 * self.count as f64);
        let chains = self.sheet.chains(end + inward * half_strip, self.joint_reach);
        let mut edges = chains.iter().flatten().map(|piece| self.sheet.point(piece.member, end, piece.middle()));
        let touches = |edge: DVec3| {
            let mut others = self.surfaces.iter().enumerate();
            others.any(|(other, s)| !self.sheet.has(other) && s.reaches(edge, self.joint_reach))
        };
        if self.sheet.lifting && !edges.any(touches) { 1.0 } else { 0.0 }
    }
}

/// The paper under the centre line of one strip: a chain of pieces of the
/// members of its sheet, from the trailing edge to the leading edge.
/// Positions across the strips are `s`, positions along them `t`.
struct StripChain<'a> {
    cut: &'a SheetCut<'a>,
    chain: &'a [Piece],
    /// The edges of the strip and its centre line.
    left: f64,
    right: f64,
    middle: f64,
    /// The trailing and the leading end of the paper on the centre line,
    /// and the chord between them.
    trailing: f64,
    leading: f64,
    chord: f64,
}

/// One side edge of a lifting strip.
struct Edge {
    /// Where it lies across the strips.
    s: f64,
    /// The trailing and the leading end of the paper on it
    /// ([`StripChain::ends_at`]).
    ends: (f64, f64),
    /// Where the paper under its leg can change ([`StripChain::stops`]).
    stops: Vec<f64>,
}

impl<'a> StripChain<'a> {
    /// The strip between `left` and `right` on the paper of `chain`. `None`
    /// if the chain is empty or its chord shorter than [`MIN_CHORD`].
    fn new(cut: &'a SheetCut<'a>, chain: &'a [Piece], left: f64, right: f64, middle: f64) -> Option<StripChain<'a>> {
        let (Some(rear), Some(front)) = (chain.first(), chain.last()) else { return None };
        let (trailing, leading) = (rear.start, front.end);
        let chord = leading - trailing;
        (chord > MIN_CHORD).then_some(StripChain { cut, chain, left, right, middle, trailing, leading, chord })
    }

    fn sheet(&self) -> &'a Sheet<'a> {
        self.cut.sheet
    }

    /// An average along the centre line, weighted by length.
    fn average(&self, value: impl Fn(usize) -> f64) -> f64 {
        self.chain.iter().map(|piece| value(piece.member) * piece.length() / self.chord).sum()
    }

    /// The middle of the paper along the centre line.
    fn centre(&self) -> DVec3 {
        let chord = self.chord;
        let at =
            |piece: &Piece| self.sheet().point(piece.member, self.middle, piece.middle()) * (piece.length() / chord);
        self.chain.iter().map(at).sum()
    }

    /// The longest piece of the chain; of equal ones the rearmost.
    fn longest(&self) -> Piece {
        let first = self.chain[0];
        self.chain.iter().fold(first, |best, piece| if piece.length() > best.length() { *piece } else { best })
    }

    /// The member under the centre line at the position `t` along the
    /// strip.
    fn owner(&self, t: f64) -> usize {
        self.chain[self.chain.iter().rposition(|piece| piece.start <= t).unwrap_or(0)].member
    }

    /// The point of the paper at `s` across and `t` along the strip, on the
    /// member under the centre line at `t` or the one beside it.
    fn at(&self, s: f64, t: f64) -> DVec3 {
        self.sheet().paper_at(s, t, self.owner(t), self.cut.joint_reach).0
    }

    /// The mean normal of the paper under the centre line between two
    /// positions along the strip, weighted by length. On flat paper it is
    /// the normal of the paper; across a kink it is the normal of the
    /// straight line between the two positions on paper without a step.
    /// The surfaces themselves can have a step at a joint: each lies in the
    /// middle of its stack of layers.
    fn slope(&self, from: f64, to: f64) -> DVec3 {
        let members = &self.sheet().members;
        let within = |piece: &Piece| (piece.end.min(from.max(to)) - piece.start.max(from.min(to))).max(0.0);
        let sum: DVec3 = self.chain.iter().map(|piece| members[piece.member].normal * within(piece)).sum();
        sum.try_normalize().unwrap_or(members[self.owner((from + to) / 2.0)].normal)
    }

    /// The unit vector from the trailing to the leading end of the paper on
    /// the centre line.
    fn upstream(&self) -> DVec3 {
        (self.at(self.middle, self.leading) - self.at(self.middle, self.trailing)).normalize()
    }

    /// The normal of the strip: [`StripChain::slope`] over the whole chord,
    /// made square to `upstream`.
    fn normal(&self, upstream: DVec3) -> DVec3 {
        let across_strip = self.slope(self.leading, self.trailing);
        (across_strip - upstream * upstream.dot(across_strip)).normalize()
    }

    /// The sharpest kink under the strip: the largest angle between the
    /// normals of two members that it touches, on its centre line or at a
    /// corner of a panel.
    fn kink(&self) -> f64 {
        let (sheet, members) = (self.sheet(), &self.sheet().members);
        let corners = (0..=PANELS_ALONG)
            .map(|j| self.leading - self.chord * j as f64 / PANELS_ALONG as f64)
            .flat_map(|t| [(self.left, t), (self.right, t)]);
        let touched: Vec<DVec3> = self
            .chain
            .iter()
            .map(|piece| members[piece.member].normal)
            .chain(corners.flat_map(|(s, t)| sheet.members_at(s, t, self.cut.joint_reach)).map(|member| member.normal))
            .collect();
        touched.iter().flat_map(|a| touched.iter().map(|b| a.angle_between(*b))).fold(0.0, f64::max)
    }

    /// The side edge of the strip at `s`.
    fn edge(&self, s: f64) -> Edge {
        Edge { s, ends: self.ends_at(s), stops: self.stops(s) }
    }

    /// The trailing and the leading end of the paper on the edge of the
    /// strip at `edge`, for as far as the outline runs on from the centre
    /// line to the edge. An end that jumps on the way, or paper that stops,
    /// is a step in the outline: the strip then keeps the end of its centre
    /// line, and its edge there is a side edge. An end that moves almost as
    /// steeply as a step goes part of the way, see [`follows`].
    fn ends_at(&self, edge: f64) -> (f64, f64) {
        let reach = (edge - self.middle) * (1.0 - EDGE_INSET);
        let spacing = reach.abs() / EDGE_STEPS as f64;
        let mut kept = (1.0, 1.0);
        let mut last = (self.trailing, self.leading);
        for step in 1..=EDGE_STEPS {
            let s = self.middle + reach * step as f64 / EDGE_STEPS as f64;
            let Some(next) = self.stretch_past_seam(s, last, reach.signum()) else {
                return (self.trailing, self.leading);
            };
            kept.0 *= follows((next.0 - last.0) / spacing);
            kept.1 *= follows((next.1 - last.1) / spacing);
            last = next;
        }
        (self.trailing + kept.0 * (last.0 - self.trailing), self.leading + kept.1 * (last.1 - self.leading))
    }

    /// Of the paper at `s`, the trailing and the leading end of the stretch
    /// that shares the most with `near`. `None` if none shares more than
    /// [`MIN_CHORD`].
    fn stretch(&self, s: f64, near: (f64, f64)) -> Option<(f64, f64)> {
        let ends = |chain: &Vec<Piece>| Some((chain.first()?.start, chain.last()?.end));
        let shared = |&(rear, front): &(f64, f64)| front.min(near.1) - rear.max(near.0);
        let beside = self.sheet().chains(s, self.cut.joint_reach);
        let stretches = beside.iter().filter_map(ends).filter(|ends| shared(ends) > MIN_CHORD);
        stretches.max_by(|a, b| shared(a).total_cmp(&shared(b)))
    }

    /// [`StripChain::stretch`] at `s`, or else at the nearest line on the
    /// way back to the centre if the gap there is narrower than the reach of
    /// a joint; `outward` is the sign of the way from the centre line to
    /// `s`. Such a gap is the seam between two members of the sheet, which
    /// laying them flat opens by a fraction of a millimetre as a joint turns
    /// (0.1 mm on `suzanne` with one wing at 118°). Taking the paper at the
    /// side of the seam keeps the ends moving smoothly as the seam opens
    /// (D55).
    fn stretch_past_seam(&self, s: f64, near: (f64, f64), outward: f64) -> Option<(f64, f64)> {
        self.stretch(s, near).or_else(|| {
            let mut inner = s - self.cut.joint_reach * outward;
            self.stretch(inner, near)?;
            let mut outer = s;
            for _ in 0..SEAM_BISECTIONS {
                let half = (inner + outer) / 2.0;
                if self.stretch(half, near).is_some() { inner = half } else { outer = half }
            }
            self.stretch(inner, near)
        })
    }

    /// Where the paper under a leg along `s` can change: where the centre
    /// line or the line of the leg passes from one member to the next.
    fn stops(&self, s: f64) -> Vec<f64> {
        let beside = self.sheet().chains(s, self.cut.joint_reach);
        let ends = beside.iter().flatten().flat_map(|piece| [piece.start, piece.end]);
        self.chain.iter().map(|piece| piece.start).chain(ends).collect()
    }

    /// The horseshoe vortex of the panel `j` of the strip, counted from the
    /// leading edge. `edges` are the left and the right edge of the strip,
    /// `normal` its normal and `kink` its sharpest kink; `width` is the
    /// width of a strip of the lattice.
    fn vortex(&self, j: usize, [left, right]: &[Edge; 2], normal: DVec3, kink: f64, width: f64) -> Vortex {
        let share = |part: f64| (j as f64 + part) / PANELS_ALONG as f64;
        let along = |part: f64| self.leading - self.chord * share(part);
        let slope = self.slope(along(0.0), along(1.0));
        // The bound segment joins the quarter points of the panel on the
        // two edges of the strip, so on a swept wing it is swept. Each leg
        // runs along its edge to the trailing edge of the paper there, and
        // the legs of two neighbours lie on each other for their whole
        // length.
        let quarter = |(rear, front): (f64, f64)| front - (front - rear) * share(0.25);
        let bound = Segment {
            from: self.at(left.s, quarter(left.ends)),
            to: self.at(right.s, quarter(right.ends)),
            normal: slope,
        };
        let forward = self.leg(left, quarter(left.ends)).into_iter().rev().map(|piece| Segment {
            from: piece.to,
            to: piece.from,
            ..piece
        });
        Vortex {
            sheet: self.cut.index,
            normal: followed(slope, normal, kink),
            control: self.at(self.middle, along(0.75)),
            bound,
            legs: forward.chain(self.leg(right, quarter(right.ends))).collect(),
            trailing: [self.at(left.s, left.ends.0), self.at(right.s, right.ends.0)],
            width,
        }
    }

    /// One leg of a vortex along `edge`, from the bound segment at `quarter`
    /// back to the trailing edge, in segments on each of which the paper
    /// does not change.
    fn leg(&self, edge: &Edge, quarter: f64) -> Vec<Segment> {
        let trailing = edge.ends.0;
        let mut stops: Vec<f64> = edge.stops.iter().copied().filter(|&t| t > trailing && t < quarter).collect();
        stops.extend([trailing, quarter]);
        stops.sort_by(|a, b| b.total_cmp(a));
        stops.dedup_by(|a, b| (*a - *b).abs() <= LENGTH_EPS);
        let segment = |pair: &[f64]| {
            let halfway = (pair[0] + pair[1]) / 2.0;
            let (_, normal) = self.sheet().paper_at(edge.s, halfway, self.owner(halfway), self.cut.joint_reach);
            Segment { from: self.at(edge.s, pair[0]), to: self.at(edge.s, pair[1]), normal }
        };
        stops.windows(2).map(segment).collect()
    }
}
