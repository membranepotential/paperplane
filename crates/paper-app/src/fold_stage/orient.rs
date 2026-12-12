//! Where the nose of a plane is and which way is up (decision D27).
//!
//! A program must say both. For a plane the player folds, the screen finds
//! them from the plane as its folds stand open, without its bends:
//!
//! 1. **The two halves.** The mirror line of the program cuts the paper in
//!    two halves. The plane's plane of symmetry stands across the line from
//!    the middle of one half to the middle of the other. If the halves lie
//!    pressed on each other, it is the plane of the flat packet.
//! 2. **Up** lies in the plane of symmetry, across the wing area: across
//!    the direction in which the paper, seen from the side, shows the most
//!    of its face. It points from the centre of mass to the middle of that
//!    area, so the wings are above the keel. Where the two are the same
//!    place, it points from the mirror line to the centre of mass, and for
//!    a flat sheet toward the viewer of the packet.
//! 3. **The nose** lies in the plane of symmetry, square to up, at the end
//!    where the paper is thick: the centre of mass of the flat packet lies
//!    toward the nose of the middle of its outline. Paper planes are folded
//!    thick in front. Where both are the same place, the nose is at the far
//!    end of the mirror line.
//!
//! The result depends on the folds, the mirror line and the angles of the
//! opened folds, and on nothing else: not on the order in which the player
//! set the angles, and not on the bends.
//!
//! What the cases give:
//!
//! - A plane with a keel and wings: the nose along the root of the wings,
//!   up away from the keel, as the presets have it.
//! - A plane without a keel, and a flat sheet: the nose along the mirror
//!   line, up toward the viewer of the packet.
//! - A plane pressed flat, the halves on each other: the nose along the
//!   mirror line as it lies on the packet, up from that line to the paper.
//! - A plane folded across the sheet, whose halves are not alike: the same
//!   rule, which then gives the line between the two unlike halves. The
//!   screen promises nothing more for it.

use paper_fold::{HingeAngle, LineSpec, MirrorLine, Orientation, Packet, Panel, Shape, Up, ViewFrom, shape};
use paper_geom::{Angle, ConvexPolygon, DVec2, DVec3};

use super::bench;

/// The packet frame as an orientation: the nose along `x` of the packet,
/// up toward its viewer.
const PACKET_FRAME: Orientation =
    Orientation { axis: LineSpec::Free { point: DVec2::ZERO, direction: Angle::ZERO }, up: Up::TowardViewer };

/// A point of a plane shaped with [`PACKET_FRAME`], in the packet frame.
fn in_packet_frame(at: DVec3) -> DVec3 {
    DVec3::new(at.x, -at.z, at.y)
}

/// Lengths below this are no direction, in metres.
const NO_LENGTH: f64 = 1e-7;
/// The share of the paper's face that must show from the side for it to
/// count as wing area: paper tilted by less than a twentieth of a degree
/// from the plane of symmetry shows less.
const NO_FACE: f64 = 1e-6;
/// Angles nearer than this to a quarter turn are that quarter turn: a
/// tenth of a degree. The thickness of the paper puts the two halves of a
/// folded plane some hundredths of a millimetre out of true.
pub(super) const SAME_ANGLE: Angle = Angle::from_degrees(0.1);

/// How a panel lies in space: where each point of its paper is.
#[derive(Debug, Clone, Copy)]
pub struct Lay {
    origin: DVec2,
    first: DVec2,
    second: DVec2,
    at: DVec3,
    along: DVec3,
    across: DVec3,
}

impl Lay {
    /// `None` for a panel whose corners lie on one line.
    pub fn of(panel: &Panel) -> Option<Lay> {
        let (paper, space) = (panel.paper_points(), panel.outline());
        // A panel is flat and rigid: a point keeps its place between three
        // corners that do not lie on one line.
        let (origin, first) = (*paper.first()?, *paper.get(1)? - *paper.first()?);
        let third = (2..paper.len()).find(|&corner| first.perp_dot(paper[corner] - origin).abs() > 1e-12)?;
        Some(Lay {
            origin,
            first,
            second: paper[third] - origin,
            at: space[0],
            along: space[1] - space[0],
            across: space[third] - space[0],
        })
    }

    /// Where a point of the paper is, in the frame of the panel's plane.
    pub fn place(&self, point: DVec2) -> DVec3 {
        let at = point - self.origin;
        let cross = self.first.perp_dot(self.second);
        let (u, v) = (at.perp_dot(self.second) / cross, self.first.perp_dot(at) / cross);
        self.at + self.along * u + self.across * v
    }

    /// The point of the paper at a place of the panel's plane: the way back
    /// of [`Lay::place`]. A place beside the plane is taken to its foot on it.
    pub fn paper_of(&self, place: DVec3) -> DVec2 {
        let at = place - self.at;
        let (aa, ac, cc) = (self.along.dot(self.along), self.along.dot(self.across), self.across.dot(self.across));
        let (a, c) = (at.dot(self.along), at.dot(self.across));
        let det = aa * cc - ac * ac;
        let (u, v) = ((a * cc - c * ac) / det, (c * aa - a * ac) / det);
        self.origin + self.first * u + self.second * v
    }
}

/// The part of a panel on one side of the mirror line, in the packet frame.
struct Piece {
    area: f64,
    centre: DVec3,
    normal: DVec3,
    left: bool,
}

/// The stretch of the mirror line on one panel, in the packet frame.
struct Stretch {
    from: DVec3,
    to: DVec3,
}

/// How many places across and along a packet are asked for their layers.
const SAMPLES: usize = 32;

/// A folded packet with what the rule of the nose needs of it alone,
/// worked out once per packet: a slider frame asks for the orientation
/// anew, the packet stays the same.
#[derive(Debug, Clone, Copy)]
pub struct Folded<'a> {
    pub packet: &'a Packet,
    /// [`toward_the_thick_end`] of the packet.
    pub thick: DVec2,
}

impl<'a> Folded<'a> {
    pub fn of(packet: &'a Packet) -> Folded<'a> {
        Folded { packet, thick: toward_the_thick_end(packet) }
    }
}

/// From the middle of the outline of a flat packet to its centre of mass,
/// on the packet: toward the end where the paper lies thick.
pub fn toward_the_thick_end(packet: &Packet) -> DVec2 {
    let (min, max) = bench::extent(packet);
    let places = (0..SAMPLES * SAMPLES).map(|at| {
        let share = DVec2::new((at % SAMPLES) as f64 + 0.5, (at / SAMPLES) as f64 + 0.5) / SAMPLES as f64;
        min + (max - min) * share
    });
    let (mut covered, mut outline, mut layers, mut mass) = (0.0, DVec2::ZERO, 0.0, DVec2::ZERO);
    for place in places {
        let here = packet.layers_at(place, ViewFrom::Above).len() as f64;
        if here > 0.0 {
            covered += 1.0;
            outline += place;
            layers += here;
            mass += place * here;
        }
    }
    if covered == 0.0 { DVec2::ZERO } else { mass / layers - outline / covered }
}

/// The sign of `amount` if it is a length, else of the first of `otherwise`
/// that is one, else plus.
fn sign_of(amount: f64, otherwise: &[f64]) -> f64 {
    std::iter::once(amount)
        .chain(otherwise.iter().copied())
        .find(|amount| amount.abs() > NO_LENGTH)
        .map_or(1.0, f64::signum)
}

/// The nose and the upper side of the plane that the packet makes with the
/// folds of `hinges` opened: see the module documentation for the rule.
///
/// `None` if the folds do not open this way, or the mirror line is no
/// line: the plane then keeps the orientation it has.
pub fn orientation_of(folded: Folded<'_>, mirror: MirrorLine, hinges: &[HingeAngle]) -> Option<Orientation> {
    let packet = folded.packet;
    let mirror = mirror.on_paper(packet.paper())?;
    let opened =
        shape(packet, &Shape { hinges: hinges.to_vec(), bends: Vec::new(), orientation: PACKET_FRAME }).ok()?;

    let mut pieces = Vec::new();
    let mut stretches = Vec::new();
    let mut rear_corners = Vec::new();
    for panel in opened.panels() {
        let (Some(lay), Ok(paper)) = (Lay::of(panel), ConvexPolygon::new(panel.paper_points().to_vec())) else {
            continue;
        };
        let place = |point: DVec2| in_packet_frame(lay.place(point));
        let normal = in_packet_frame(panel.normal());
        let split = paper.split(&mirror);
        for (part, left) in [(split.left, true), (split.right, false)] {
            if let Some(part) = part {
                pieces.push(Piece { area: part.area(), centre: place(part.centroid()), normal, left });
            }
        }
        if let Some((enter, exit)) = paper.line_interval(&mirror) {
            stretches.push(Stretch { from: place(mirror.at(enter)), to: place(mirror.at(exit)) });
        }
        rear_corners.extend(panel.outline().iter().map(|&corner| in_packet_frame(corner)));
    }
    let half = |left: bool| {
        let (area, sum) = pieces
            .iter()
            .filter(|piece| piece.left == left)
            .fold((0.0, DVec3::ZERO), |(area, sum), piece| (area + piece.area, sum + piece.centre * piece.area));
        (area > 0.0).then(|| (area, sum / area))
    };
    let ((left_area, left), (right_area, right)) = (half(true)?, half(false)?);
    let area = left_area + right_area;
    let mass = (left * left_area + right * right_area) / area;

    // 1. The plane of symmetry: through `between`, across `side`.
    let apart = left - right;
    let side = if apart.length() > NO_LENGTH { apart.normalize() } else { DVec3::Z };
    let between = (left + right) / 2.0;
    let longest = stretches.iter().max_by(|a, b| (a.to - a.from).length().total_cmp(&(b.to - b.from).length()));
    let in_the_plane = |v: DVec3| v - side * v.dot(side);
    // The mirror line as it lies on the plane, and a point of it.
    let line = longest.map(|stretch| (in_the_plane(stretch.to - stretch.from), (stretch.from + stretch.to) / 2.0));
    let line = line.filter(|(along, _)| along.length() > NO_LENGTH).map(|(along, at)| (along.normalize(), at));

    // 2. Up: across the wing area, from the centre of mass to it.
    let (e1, e2) = side.any_orthonormal_pair();
    let (mut a, mut b, mut c, mut face, mut wing) = (0.0, 0.0, 0.0, 0.0, DVec3::ZERO);
    for piece in &pieces {
        let (x, y) = (piece.normal.dot(e1), piece.normal.dot(e2));
        a += piece.area * x * x;
        b += piece.area * x * y;
        c += piece.area * y * y;
        face += piece.area * (x * x + y * y);
        wing += piece.centre * piece.area * (x * x + y * y);
    }
    let has_wings = face > NO_FACE * area;
    let across = if has_wings {
        let turn = 0.5 * (2.0 * b).atan2(a - c);
        e1 * turn.cos() + e2 * turn.sin()
    } else {
        side.cross(line?.0).normalize()
    };
    let from_the_line = line.map_or(0.0, |(_, at)| (mass - at).dot(across));
    let above_the_mass = if has_wings { (wing / face - mass).dot(across) } else { 0.0 };
    let up = across * sign_of(above_the_mass, &[from_the_line, across.z]);

    // 3. The nose: square to up, at the thick end.
    let ahead = up.cross(side);
    let thick = folded.thick.extend(0.0).dot(ahead);
    let nose = ahead * sign_of(thick, &[line.map_or(0.0, |(along, _)| along.dot(ahead))]);

    // The origin: the rear end of the plane, in the plane of symmetry at
    // the height of the wing root, moved in that plane onto the packet.
    // The root is where the faces of the wing pieces, carried on, meet the
    // plane of symmetry.
    let height = if has_wings {
        let (weight, sum) = pieces.iter().fold((0.0, 0.0), |(weight, sum), piece| {
            let (faces_up, faces_aside) = (piece.normal.dot(up), piece.normal.dot(side));
            let beside = (piece.centre - between).dot(side);
            let lift = piece.area * faces_up;
            (weight + lift * faces_up, sum + lift * (faces_up * piece.centre.dot(up) + faces_aside * beside))
        });
        sum / weight
    } else {
        mass.dot(up)
    };
    let base = between + up * (height - between.dot(up));
    let rear = rear_corners.iter().map(|corner| corner.dot(nose)).fold(f64::INFINITY, f64::min);
    let mut origin = base + nose * (rear - base.dot(nose));
    if up.z.abs() > 1e-3 && up.z.abs() >= nose.z.abs() {
        origin -= up * (origin.z / up.z);
    } else if nose.z.abs() > 1e-3 {
        origin -= nose * (origin.z / nose.z);
    }

    // In the engine's terms: an axis on the packet, and up turned from the
    // viewer's side.
    let flat = nose.truncate();
    if flat.length() < NO_LENGTH {
        return None;
    }
    let along = flat.normalize();
    let pitch = nose.z.atan2(flat.length());
    let leftward = DVec3::new(-along.y, along.x, 0.0);
    let pitched = DVec3::Z * pitch.cos() - along.extend(0.0) * pitch.sin();
    let roll = up.dot(leftward).atan2(up.dot(pitched));
    let quarter = std::f64::consts::FRAC_PI_2;
    let is = |angle: f64| (roll - angle).abs() < SAME_ANGLE.radians();
    let up = match () {
        () if pitch.abs() >= SAME_ANGLE.radians() => {
            Up::Turned { pitch: Angle::from_radians(pitch), roll: Angle::from_radians(roll) }
        }
        () if is(0.0) => Up::TowardViewer,
        () if is(quarter) => Up::LeftOfAxis,
        () if is(-quarter) => Up::RightOfAxis,
        () if is(2.0 * quarter) || is(-2.0 * quarter) => Up::AwayFromViewer,
        () => Up::Turned { pitch: Angle::ZERO, roll: Angle::from_radians(roll) },
    };
    let axis = LineSpec::Free { point: origin.truncate(), direction: Angle::from_radians(along.y.atan2(along.x)) };
    Some(Orientation { axis, up })
}

/// Where a point of the paper is on a shaped plane, in the plane's frame.
pub fn on_plane(panels: &[Panel], point: DVec2) -> Option<DVec3> {
    panels.iter().filter_map(Laid::of).find_map(|laid| laid.place(point))
}

/// A panel of a shaped plane, ready to place points of the sheet on it:
/// its placing and its outline on the sheet.
pub struct Laid {
    pub lay: Lay,
    pub paper: ConvexPolygon,
}

impl Laid {
    pub fn of(panel: &Panel) -> Option<Laid> {
        Some(Laid { lay: Lay::of(panel)?, paper: ConvexPolygon::new(panel.paper_points().to_vec()).ok()? })
    }

    /// Where the point of the sheet `point` is, in the plane's frame, if
    /// it lies on this panel.
    pub fn place(&self, point: DVec2) -> Option<DVec3> {
        self.paper.contains(point).then(|| self.lay.place(point))
    }
}

#[cfg(test)]
mod tests {
    use paper_fold::{FoldProgram, PlaneGeometry, Preset, build, fold};

    use super::*;

    /// The directions of all edges of a plane: the same for two planes of
    /// one program that are turned alike.
    fn edges(plane: &PlaneGeometry) -> Vec<DVec3> {
        plane.panels().iter().flat_map(|panel| panel.outline().windows(2).map(|pair| pair[1] - pair[0])).collect()
    }

    fn turned_alike(a: &PlaneGeometry, b: &PlaneGeometry) -> bool {
        // A preset names its axis by points written to a hundredth of a
        // millimetre.
        edges(a).iter().zip(edges(b)).all(|(a, b)| a.distance(b) < 1e-4)
    }

    /// The plane of `program` with the orientation the screen finds.
    fn found(program: &FoldProgram) -> PlaneGeometry {
        let packet = fold(program).expect("folds");
        let orientation = orientation_of(Folded::of(&packet), program.mirror, &program.shape.hinges).expect("is found");
        build(&FoldProgram { shape: Shape { orientation, ..program.shape.clone() }, ..program.clone() })
            .expect("shapes")
    }

    /// The screen finds the nose and the upper side of every preset where
    /// its author put them.
    #[test]
    fn every_preset_gets_the_orientation_its_author_gave_it() {
        for preset in Preset::ALL {
            let program = preset.program();
            let (theirs, mine) = (build(&program).expect("shapes"), found(&program));
            assert!(turned_alike(&mine, &theirs), "{preset:?}");
            // The origins differ along the nose only, up to the height of
            // the wings above their root.
            let apart = mine.panels()[0].outline()[0] - theirs.panels()[0].outline()[0];
            assert!(apart.y.abs() < 0.02 && apart.z.abs() < 1e-3, "{preset:?}: {apart}");
        }
    }
}
