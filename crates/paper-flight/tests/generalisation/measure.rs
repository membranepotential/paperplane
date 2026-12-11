//! Numbers read from the folded plane alone: no air, no flight. They are
//! the columns of the table in `docs/flight/corpus.md` (requests 128 and
//! 131), and what the fold test compares between two planes.
//!
//! Terms, used by every function here:
//!
//! - **Level paper**: every panel that is tilted less than 60° against the
//!   level plane of the plane frame. It is the wing as seen from above. The
//!   keel and upright fins are not level paper.
//! - **Mid-span**: halfway between the middle plane of the level paper and
//!   its tip, on the right wing.
//! - **Chord line**: the cut through the level paper at one span position,
//!   from its rear edge to its front edge. For the plan area the cut stands
//!   upright. For the layers at mid-span it stands square to the wing, so
//!   that the layers of a pile end at the same place of the line also on a
//!   wing with dihedral.

use paper_fold::{Panel, PlaneGeometry};
use paper_geom::{DVec2, DVec3};

/// A panel whose normal has at least this share along `y` is level paper:
/// it is tilted less than 60° (cos 60° = 0.5). Dihedral of the planes here
/// stays below 30°, and winglets stand steeper than 60°.
const LEVEL: f64 = 0.5;

/// The front edge is measured this far behind the foremost point of the
/// chord line, in metres: far enough to stand on the paper, near enough to
/// count only the layers of the edge itself.
const BEHIND_FRONT_EDGE: f64 = 1e-3;

/// The distance between two chord lines when the plan area is summed, in
/// metres. Along a chord line the sum is exact; across, the chord length is
/// piecewise linear, so 0.05 mm gives the area of an A4 plane to 0.01 cm².
const AREA_STEP: f64 = 5e-5;

/// Stretches of a chord line shorter than this are left out, in metres.
/// The two parts of a bent sheet lie up to the height of a pile apart, so
/// they overlap or gape by a few hundredths of a millimetre where they
/// meet. No layer of a fold is that short: the fold engine folds nothing
/// narrower than three paper thicknesses.
const SHORTEST_PIECE: f64 = 5e-5;

/// Two stretches of a chord line that lie less than this apart follow each
/// other without a gap, in metres: only stretches shorter than
/// [`SHORTEST_PIECE`] were left out between them.
const NO_GAP: f64 = 5e-4;

/// Two layers that show points of the sheet closer together than this, at
/// the place where one takes over from the other, are one sheet that goes
/// on across a bend or an opened fold, in metres. Two layers of a pile show
/// points this close only at the crease that joins them, and there both
/// end.
const SAME_PAPER_POINT: f64 = 5e-4;

/// The band around the middle plane that the mirror test leaves out is at
/// least this wide on each side, in metres. The layers of a keel stack
/// sideways there and are no mirror images of each other.
const MIN_BAND: f64 = 3e-3;

/// What the fold alone says about a plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measures {
    /// Kilograms.
    pub mass: f64,
    /// From the foremost to the rearmost corner, metres.
    pub length: f64,
    /// The width of the level paper, metres.
    pub span: f64,
    /// The area of the level paper as seen from above, m². Paper that lies
    /// on other paper counts once.
    pub plan_area: f64,
    /// The centre of mass, as a share of the length behind the nose.
    pub centre_of_mass: f64,
    /// The centre of the plan area, as a share of the length behind the nose.
    pub centre_of_area: f64,
    /// The layers of level paper 1 mm behind the front edge at mid-span.
    pub front_layers: usize,
    /// The most layers of level paper anywhere on the mid-span chord line.
    pub most_layers: usize,
    /// How often the upper side of the level paper steps from one layer to
    /// another along the mid-span chord line, between its front and rear edge.
    pub upper_steps: usize,
    /// The same for the lower side.
    pub lower_steps: usize,
}

impl Measures {
    /// The thickness of the front edge at mid-span, in millimetres.
    pub fn front_thickness_mm(&self, plane: &PlaneGeometry) -> f64 {
        self.front_layers as f64 * plane.paper().thickness.metres() * 1e3
    }

    /// Mass per plan area, g/m².
    pub fn wing_loading(&self) -> f64 {
        self.mass * 1e3 / self.plan_area
    }
}

pub fn measures(plane: &PlaneGeometry) -> Measures {
    let (tail, nose) = extent(plane, |corner| corner.x);
    let level = level_panels(plane);
    let (left, right) = level_extent(&level);
    let pieces = pieces(&chord_line(&level, &Section::through_wing(&level, left, right)));
    let front = pieces.last().map_or(0.0, |piece| piece.to);
    let front_layers = pieces
        .iter()
        .find(|piece| (piece.from..piece.to).contains(&(front - BEHIND_FRONT_EDGE)))
        .map_or(0, |piece| piece.layers.len());
    let (plan_area, area_moment) = plan_area(&level, left, right);
    let centre_of_mass: DVec3 =
        plane.panels().iter().map(|panel| panel.centroid() * panel.area()).sum::<DVec3>() / total_area(plane);
    Measures {
        mass: plane.mass(),
        length: nose - tail,
        span: right - left,
        plan_area,
        centre_of_mass: (nose - centre_of_mass.x) / (nose - tail),
        centre_of_area: (nose - area_moment / plan_area) / (nose - tail),
        front_layers,
        most_layers: pieces.iter().map(|piece| piece.layers.len()).max().unwrap_or(0),
        upper_steps: steps(&pieces, |piece| piece.layers.last()),
        lower_steps: steps(&pieces, |piece| piece.layers.first()),
    }
}

fn total_area(plane: &PlaneGeometry) -> f64 {
    plane.panels().iter().map(Panel::area).sum()
}

fn extent(plane: &PlaneGeometry, along: impl Fn(DVec3) -> f64) -> (f64, f64) {
    let corners = plane.panels().iter().flat_map(|panel| panel.outline().iter().copied());
    corners.fold((f64::MAX, f64::MIN), |(lo, hi), corner| (lo.min(along(corner)), hi.max(along(corner))))
}

fn level_panels(plane: &PlaneGeometry) -> Vec<&Panel> {
    plane.panels().iter().filter(|panel| panel.normal().y.abs() >= LEVEL).collect()
}

/// The span positions of the left and the right tip of the level paper.
fn level_extent(level: &[&Panel]) -> (f64, f64) {
    let corners = level.iter().flat_map(|panel| panel.outline().iter());
    corners.fold((f64::MAX, f64::MIN), |(lo, hi), corner| (lo.min(corner.z), hi.max(corner.z)))
}

/// A flat cut through the plane: the points `origin + a · along + h · up`.
/// `along` and `up` are unit vectors at a right angle. `a` is the place on
/// the chord line, `h` the height above it.
#[derive(Debug, Clone, Copy)]
struct Section {
    origin: DVec3,
    along: DVec3,
    up: DVec3,
}

impl Section {
    /// The upright cut at the span position `z`, along the plane's `x`.
    fn upright(z: f64) -> Section {
        Section { origin: DVec3::new(0.0, 0.0, z), along: DVec3::X, up: DVec3::Y }
    }

    /// The cut at mid-span of the right wing, square to the wing: `up` is
    /// the normal of the level paper there, so layers that lie on each
    /// other are cut at the same places of the chord line.
    fn through_wing(level: &[&Panel], left: f64, right: f64) -> Section {
        let middle = (left + right) / 2.0;
        let z = middle + (right - middle) / 2.0;
        let there = |panel: &&&Panel| {
            let (lo, hi) = panel.outline().iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| (lo.min(c.z), hi.max(c.z)));
            lo < z && z < hi
        };
        let upward = |panel: &Panel| panel.normal() * panel.normal().y.signum();
        let up =
            level.iter().filter(there).map(|panel| upward(panel) * panel.area()).sum::<DVec3>().normalize_or(DVec3::Y);
        let along = (DVec3::X - up * DVec3::X.dot(up)).normalize();
        // A point of the largest panel there, moved to the span position.
        let origin = level.iter().filter(there).max_by(|a, b| a.area().total_cmp(&b.area())).map_or(
            DVec3::new(0.0, 0.0, z),
            |panel| {
                let (normal, centre) = (panel.normal(), panel.centroid());
                DVec3::new(centre.x, centre.y - normal.z * (z - centre.z) / normal.y, z)
            },
        );
        Section { origin, along, up }
    }

    /// The unit vector square to the cut.
    fn across(&self) -> DVec3 {
        self.along.cross(self.up)
    }
}

/// The stretch of a chord line that one panel covers.
#[derive(Debug, Clone, Copy)]
struct Cut<'a> {
    panel: &'a Panel,
    section: Section,
    /// The rear end, as a place on the chord line.
    from: f64,
    /// The front end.
    to: f64,
}

impl Cut<'_> {
    /// How high the panel lies above the chord line at the place `a`.
    fn height(&self, a: f64) -> f64 {
        let Section { origin, along, up } = self.section;
        let normal = self.panel.normal();
        ((self.panel.outline()[0] - origin).dot(normal) - a * along.dot(normal)) / up.dot(normal)
    }

    /// The point of the panel at the place `a` of the chord line.
    fn point(&self, a: f64) -> DVec3 {
        self.section.origin + self.section.along * a + self.section.up * self.height(a)
    }

    /// The point of the sheet that lies at the place `a` of the chord line.
    fn paper_point(&self, a: f64) -> DVec2 {
        let (outline, paper) = (self.panel.outline(), self.panel.paper_points());
        let along = outline[1] - outline[0];
        // The corner farthest from the first edge spans the panel with it.
        let far = (2..outline.len())
            .max_by(|&a, &b| {
                let off = |corner: usize| along.cross(outline[corner] - outline[0]).length_squared();
                off(a).total_cmp(&off(b))
            })
            .unwrap_or(2);
        let across = outline[far] - outline[0];
        let offset = self.point(a) - outline[0];
        // offset = s · along + t · across, solved by least squares.
        let (aa, ab, bb) = (along.dot(along), along.dot(across), across.dot(across));
        let (pa, pb) = (offset.dot(along), offset.dot(across));
        let det = aa * bb - ab * ab;
        let (s, t) = ((pa * bb - pb * ab) / det, (pb * aa - pa * ab) / det);
        paper[0] + (paper[1] - paper[0]) * s + (paper[far] - paper[0]) * t
    }
}

/// Where the cut `section` crosses each panel.
fn chord_line<'a>(level: &[&'a Panel], section: &Section) -> Vec<Cut<'a>> {
    let across = section.across();
    let cut = |panel: &'a Panel| {
        let outline = panel.outline();
        let side = |corner: DVec3| (corner - section.origin).dot(across);
        let place = |corner: DVec3| (corner - section.origin).dot(section.along);
        let crossings = (0..outline.len()).filter_map(|corner| {
            let (a, b) = (outline[corner], outline[(corner + 1) % outline.len()]);
            (side(a) * side(b) < 0.0).then(|| place(a) + (place(b) - place(a)) * side(a) / (side(a) - side(b)))
        });
        let (from, to) = crossings.fold((f64::MAX, f64::MIN), |(lo, hi), a| (lo.min(a), hi.max(a)));
        (to > from).then_some(Cut { panel, section: *section, from, to })
    };
    level.iter().filter_map(|panel| cut(panel)).collect()
}

/// A stretch of a chord line over which the same panels lie on each other.
#[derive(Debug)]
struct Piece<'a> {
    from: f64,
    to: f64,
    /// From the lowest to the highest.
    layers: Vec<Cut<'a>>,
}

/// The chord line cut at every place where a layer starts or ends, from the
/// rear to the front. Stretches without paper are left out.
fn pieces<'a>(chord: &[Cut<'a>]) -> Vec<Piece<'a>> {
    let mut ends: Vec<f64> = chord.iter().flat_map(|cut| [cut.from, cut.to]).collect();
    ends.sort_by(f64::total_cmp);
    let piece = |pair: &[f64]| {
        let (from, to) = (pair[0], pair[1]);
        if to - from < SHORTEST_PIECE {
            return None;
        }
        let middle = (from + to) / 2.0;
        let mut layers: Vec<Cut> = chord.iter().filter(|cut| cut.from < middle && middle < cut.to).copied().collect();
        layers.sort_by(|a, b| a.height(middle).total_cmp(&b.height(middle)));
        (!layers.is_empty()).then_some(Piece { from, to, layers })
    };
    ends.windows(2).filter_map(piece).collect()
}

/// How often the outer layer of one side changes to another sheet of paper
/// along the chord line. `outer` picks that layer of a piece. Where the
/// same paper goes on across a bend or an opened fold, nothing steps.
fn steps<'a, 'b>(pieces: &'b [Piece<'a>], outer: impl Fn(&'b Piece<'a>) -> Option<&'b Cut<'a>>) -> usize {
    let steps_between = |pair: &'b [Piece<'a>]| {
        let (Some(rear), Some(front)) = (outer(&pair[0]), outer(&pair[1])) else { return false };
        let at = (pair[0].to + pair[1].from) / 2.0;
        // A gap in the paper between the two pieces is no step of a layer.
        let joined = pair[1].from - pair[0].to < NO_GAP;
        joined && rear.paper_point(at).distance(front.paper_point(at)) > SAME_PAPER_POINT
    };
    pieces.windows(2).filter(|pair| steps_between(pair)).count()
}

/// The layers along the chord line at mid-span, from the rear to the
/// front, one line per stretch: where it lies, and for each layer from the
/// lowest to the highest its height and the point of the sheet at its
/// middle. For whoever reads a step count and wants to see the steps.
pub fn chord_report(plane: &PlaneGeometry) -> Vec<String> {
    let level = level_panels(plane);
    let (left, right) = level_extent(&level);
    let line = |piece: &Piece| {
        let at = (piece.from + piece.to) / 2.0;
        let layer = |cut: &Cut| {
            let on_sheet = cut.paper_point(at) * 1e3;
            format!("{:+.2} mm, sheet ({:.1}, {:.1})", cut.height(at) * 1e3, on_sheet.x, on_sheet.y)
        };
        let layers: Vec<String> = piece.layers.iter().map(layer).collect();
        format!("{:.2} to {:.2} mm: {}", piece.from * 1e3, piece.to * 1e3, layers.join(" | "))
    };
    pieces(&chord_line(&level, &Section::through_wing(&level, left, right))).iter().map(line).collect()
}

/// The plan area of the level paper, m², and its moment along `x`
/// (area times the `x` of its centre). Paper under other paper counts once:
/// along each chord line the stretches of the panels are joined.
fn plan_area(level: &[&Panel], left: f64, right: f64) -> (f64, f64) {
    let lines = ((right - left) / AREA_STEP).ceil() as usize;
    let width = (right - left) / lines as f64;
    let covered = |line: usize| {
        let mut cuts = chord_line(level, &Section::upright(left + (line as f64 + 0.5) * width));
        cuts.sort_by(|a, b| a.from.total_cmp(&b.from));
        let mut stretches: Vec<(f64, f64)> = Vec::new();
        for cut in cuts {
            match stretches.last_mut() {
                Some(last) if cut.from <= last.1 => last.1 = last.1.max(cut.to),
                _ => stretches.push((cut.from, cut.to)),
            }
        }
        stretches
    };
    (0..lines)
        .flat_map(covered)
        .map(|(from, to)| {
            let area = (to - from) * width;
            (area, area * (from + to) / 2.0)
        })
        .fold((0.0, 0.0), |(area, moment), (a, m)| (area + a, moment + m))
}

/// The part of a polygon where `keep` is at least zero (Sutherland–Hodgman).
fn clip(polygon: &[DVec3], keep: impl Fn(DVec3) -> f64) -> Vec<DVec3> {
    let mut part = Vec::with_capacity(polygon.len() + 1);
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (da, db) = (keep(a), keep(b));
        if da >= 0.0 {
            part.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            part.push(a + (b - a) * (da / (da - db)));
        }
    }
    part
}

/// The paper of one side of the plane, outside the band around the middle
/// plane, as polygons. `side` is 1 for the right half and -1 for the left;
/// the left half comes mirrored, so that it can be laid on the right one.
fn half(plane: &PlaneGeometry, side: f64) -> Vec<Vec<DVec3>> {
    let (left, right) = extent(plane, |corner| corner.z);
    let middle = (left + right) / 2.0;
    let pile = plane.panels().iter().map(Panel::stack_rank).max().unwrap_or(0) + 1;
    let band = (2.0 * f64::from(pile) * plane.paper().thickness.metres()).max(MIN_BAND);
    let mirrored = |corner: DVec3| DVec3::new(corner.x, corner.y, side * (corner.z - middle));
    plane
        .panels()
        .iter()
        .map(|panel| clip(panel.outline(), |corner| side * (corner.z - middle) - band))
        .filter(|part| part.len() >= 3)
        .map(|part| part.into_iter().map(mirrored).collect())
        .collect()
}

/// How far two polygons lie apart, in metres: the largest distance from a
/// corner of one to the nearest corner of the other (the Hausdorff distance
/// of the corners). Zero for the same polygon, whatever corner it starts at
/// and whichever way round it runs.
fn apart(a: &[DVec3], b: &[DVec3]) -> f64 {
    let farthest = |from: &[DVec3], to: &[DVec3]| {
        let nearest = |corner: &DVec3| to.iter().map(|other| corner.distance(*other)).fold(f64::MAX, f64::min);
        from.iter().map(nearest).fold(0.0, f64::max)
    };
    farthest(a, b).max(farthest(b, a))
}

/// The largest distance from a piece of `these` to the piece of `those`
/// that lies nearest to it, in metres. Infinite if `those` is empty and
/// `these` is not.
fn gap(these: &[Vec<DVec3>], those: &[Vec<DVec3>]) -> f64 {
    let nearest = |piece: &Vec<DVec3>| those.iter().map(|other| apart(piece, other)).fold(f64::INFINITY, f64::min);
    these.iter().map(nearest).fold(0.0, f64::max)
}

/// How far the plane is from its own mirror image, in metres: the largest
/// distance between a panel on one side of the middle plane and the panel
/// nearest to its mirror image on the other side, corner by corner. The
/// paper within a band around the middle plane is left out.
pub fn mirror_gap(plane: &PlaneGeometry) -> f64 {
    let (left, right) = (half(plane, -1.0), half(plane, 1.0));
    gap(&left, &right).max(gap(&right, &left))
}

/// How far the level paper of `plane` is from that of `other`, in metres:
/// the largest distance between a level panel of one and the nearest level
/// panel of the other, corner by corner. Two planes with 0 have the same
/// wings, layer for layer and bends included, at the same places in the
/// plane frame; they differ only in their upright paper.
pub fn level_paper_gap(plane: &PlaneGeometry, other: &PlaneGeometry) -> f64 {
    let outlines = |plane: &PlaneGeometry| -> Vec<Vec<DVec3>> {
        level_panels(plane).into_iter().map(|panel| panel.outline().to_vec()).collect()
    };
    let (these, those) = (outlines(plane), outlines(other));
    gap(&these, &those).max(gap(&those, &these))
}

/// The area of the upright paper (everything that is not level paper), m²,
/// and the `x` of its centre in the plane frame: the keel and the fins.
pub fn upright_paper(plane: &PlaneGeometry) -> (f64, f64) {
    let upright = || plane.panels().iter().filter(|panel| panel.normal().y.abs() < LEVEL);
    let area: f64 = upright().map(Panel::area).sum();
    let moment: f64 = upright().map(|panel| panel.area() * panel.centroid().x).sum();
    (area, moment / area)
}

/// How far the middle of the level paper lies above the middle of the
/// upright paper, in metres. Above zero, the keel hangs below the wings: the
/// plane is the right way up.
pub fn wings_above_keel(plane: &PlaneGeometry) -> f64 {
    let height = |level: bool| {
        let panels = || plane.panels().iter().filter(move |panel| (panel.normal().y.abs() >= LEVEL) == level);
        panels().map(|panel| panel.area() * panel.centroid().y).sum::<f64>() / panels().map(Panel::area).sum::<f64>()
    };
    height(true) - height(false)
}
