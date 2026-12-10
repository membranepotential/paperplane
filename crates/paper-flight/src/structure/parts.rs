//! Plates, fold lines and the parts that hang from them.
//!
//! A **plate** is a flat piece of the plane: the panels of one aerodynamic
//! surface, all layers of a stack included. A **fold line** is where the
//! paper of two plates continues into each other: a crease opened to an
//! angle. The plates and fold lines form a graph. A **part** is the paper on
//! one side of a fold line: it hangs from that line like a shelf from a wall.

use std::collections::VecDeque;

use paper_geom::{ConvexPolygon, DVec3};

use super::joints::Joint;

/// Joints between the same two plates whose lines lie closer than this, in
/// metres, belong to one fold line. The layers of a folded stack bend around
/// each other, so their creases lie up to a few paper thicknesses apart.
/// The flexible plane holds a part at the joints within this reach of its
/// fold line.
pub(crate) const FOLD_LINE_REACH: f64 = 0.003;

/// Two panels of one surface whose outlines share more than this area, m²,
/// lie on each other. Panels that only touch share none.
const OVERLAP: f64 = 1e-7;

/// Two sides of a fold line whose masses differ by less than this share of
/// the larger weigh the same: the rounding of the areas decides nothing.
const SAME_MASS: f64 = 1e-9;

/// Directions closer than this cosine are parallel.
const PARALLEL: f64 = 0.9998; // about 1°

/// A fold line between two plates.
#[derive(Debug, Clone)]
pub(super) struct FoldLine {
    pub plates: [usize; 2],
    /// The joints that make up the line, indices into the list of joints.
    pub joints: Vec<usize>,
    /// Unit vector along the line.
    pub axis: DVec3,
    /// The ends of the line in the body frame.
    pub ends: [DVec3; 2],
    /// Sum of the lengths of the creases of all layers, metres.
    pub crease_length: f64,
}

/// The side of a fold line that bends: the plates that hang from the line
/// and the plate next to the line on that side.
#[derive(Debug, Clone)]
pub(super) struct Hanging {
    pub fold: usize,
    /// One flag per plate.
    pub plates: Vec<bool>,
    /// The plate of the part that touches the fold line.
    pub adjacent: usize,
}

/// The plate of every panel, and the number of plates.
///
/// Panels of one aerodynamic surface belong to one plate if the paper runs
/// from one into the other, flat or folded back, or if they lie on each
/// other. Two panels of a surface that only touch edge to edge without paper
/// between them, such as level wings that meet above a keel, are two plates:
/// the air sees one plate, but each hangs from its own fold. Panels whose
/// paper runs on flat are one plate even where no surface covers them.
pub(super) fn plates(
    surface_of: &[Option<usize>],
    outlines: &[Option<ConvexPolygon>],
    joints: &[Joint],
) -> (Vec<usize>, usize) {
    let count = surface_of.len();
    let mut leader: Vec<usize> = (0..count).collect();
    fn root(leader: &mut [usize], mut i: usize) -> usize {
        while leader[i] != i {
            leader[i] = leader[leader[i]];
            i = leader[i];
        }
        i
    }
    let join = |leader: &mut Vec<usize>, a: usize, b: usize| {
        let (ra, rb) = (root(leader, a), root(leader, b));
        leader[ra.max(rb)] = ra.min(rb);
    };
    let same_surface = |a: usize, b: usize| surface_of[a].is_some() && surface_of[a] == surface_of[b];
    for joint in joints {
        let [a, b] = joint.panels;
        if same_surface(a, b) || joint.is_flat() {
            join(&mut leader, a, b);
        }
    }
    for a in 0..count {
        for b in a + 1..count {
            let overlap = match (&outlines[a], &outlines[b]) {
                (Some(pa), Some(pb)) if same_surface(a, b) => pa.intersection(pb).is_some_and(|o| o.area() > OVERLAP),
                _ => false,
            };
            if overlap {
                join(&mut leader, a, b);
            }
        }
    }
    let mut label = vec![usize::MAX; count];
    let mut plates = 0;
    let plate_of = (0..count)
        .map(|i| {
            let r = root(&mut leader, i);
            if label[r] == usize::MAX {
                label[r] = plates;
                plates += 1;
            }
            label[r]
        })
        .collect();
    (plate_of, plates)
}

/// Groups the joints between different plates into fold lines.
pub(super) fn fold_lines(joints: &[Joint], plate_of: &[usize]) -> Vec<FoldLine> {
    let mut lines: Vec<FoldLine> = Vec::new();
    for (index, joint) in joints.iter().enumerate() {
        let (a, b) = (plate_of[joint.panels[0]], plate_of[joint.panels[1]]);
        if a == b {
            continue;
        }
        let plates = [a.min(b), a.max(b)];
        let direction = joint.direction();
        let middle = (joint.ends[0] + joint.ends[1]) / 2.0;
        let same_line = |line: &FoldLine| {
            let off = middle - line.ends[0];
            line.plates == plates
                && line.axis.dot(direction).abs() > PARALLEL
                && (off - line.axis * off.dot(line.axis)).length() < FOLD_LINE_REACH
        };
        match lines.iter_mut().find(|line| same_line(line)) {
            Some(line) => {
                line.joints.push(index);
                line.crease_length += joint.length();
                // Stretch the line to cover the joint.
                let along = |p: DVec3| (p - line.ends[0]).dot(line.axis);
                let (start, end) = (line.ends[0], line.ends[1]);
                let positions = [0.0, along(end), along(joint.ends[0]), along(joint.ends[1])];
                let low = positions.iter().copied().fold(f64::INFINITY, f64::min);
                let high = positions.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                line.ends = [start + line.axis * low, start + line.axis * high];
            }
            None => {
                let (start, end) = if (joint.ends[1] - joint.ends[0]).dot(direction) >= 0.0 {
                    (joint.ends[0], joint.ends[1])
                } else {
                    (joint.ends[1], joint.ends[0])
                };
                lines.push(FoldLine {
                    plates,
                    joints: vec![index],
                    axis: direction,
                    ends: [start, end],
                    crease_length: joint.length(),
                });
            }
        }
    }
    // Each line lies where its creases lie on average, whichever came first.
    for line in &mut lines {
        let middle = |j: &Joint| (j.ends[0] + j.ends[1]) / 2.0;
        let centre =
            line.joints.iter().map(|&j| middle(&joints[j]) * joints[j].length()).sum::<DVec3>() / line.crease_length;
        let along = |p: DVec3| (p - centre).dot(line.axis);
        let reach = line.joints.iter().flat_map(|&j| joints[j].ends.map(along));
        let (low, high) = reach.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), t| (lo.min(t), hi.max(t)));
        line.ends = [centre + line.axis * low, centre + line.axis * high];
    }
    lines
}

/// The parts that hang from each fold line.
///
/// If cutting the fold line splits the plane in two, the lighter side
/// hangs. If the two plates stay joined some other way (a closed section, or
/// a plate held by more than one fold line), the lighter of the two plates
/// hangs, with whatever hangs from it alone. This ignores the other fold
/// lines that hold it, so it overstates the bending: the rule errs on the
/// safe side. Two sides of the same mass both hang, each as a part of its
/// own.
pub(super) fn hanging(lines: &[FoldLine], plate_mass: &[f64]) -> Vec<Hanging> {
    let plates = plate_mass.len();
    let reach = |from: usize, skip_line: Option<usize>, skip_plate: Option<usize>| {
        let mut seen = vec![false; plates];
        let mut queue = VecDeque::from([from]);
        seen[from] = true;
        while let Some(plate) = queue.pop_front() {
            for (index, line) in lines.iter().enumerate() {
                if Some(index) == skip_line || !line.plates.contains(&plate) {
                    continue;
                }
                let other = if line.plates[0] == plate { line.plates[1] } else { line.plates[0] };
                if !seen[other] && Some(other) != skip_plate {
                    seen[other] = true;
                    queue.push_back(other);
                }
            }
        }
        seen
    };
    let mass = |set: &[bool]| set.iter().zip(plate_mass).filter(|(inside, _)| **inside).map(|(_, m)| m).sum::<f64>();
    // Which side is lighter; both if they weigh the same.
    let lighter = |a: f64, b: f64| {
        let tie = (a - b).abs() <= SAME_MASS * a.max(b);
        [tie || a < b, tie || b < a]
    };
    let mut hangs = Vec::new();
    for (fold, line) in lines.iter().enumerate() {
        let [a, b] = line.plates;
        let side_a = reach(a, Some(fold), None);
        if !side_a[b] {
            let side_b = reach(b, Some(fold), None);
            let [light_a, light_b] = lighter(mass(&side_a), mass(&side_b));
            for (light, plates, adjacent) in [(light_a, side_a, a), (light_b, side_b, b)] {
                if light {
                    hangs.push(Hanging { fold, plates, adjacent });
                }
            }
        } else {
            let [light_a, light_b] = lighter(plate_mass[a], plate_mass[b]);
            for (light, plate, other) in [(light_a, a, b), (light_b, b, a)] {
                if light {
                    let held = reach(other, None, Some(plate));
                    let around = reach(plate, None, None);
                    let plates = around.iter().zip(&held).map(|(&near, &held)| near && !held).collect();
                    hangs.push(Hanging { fold, plates, adjacent: plate });
                }
            }
        }
    }
    hangs
}
