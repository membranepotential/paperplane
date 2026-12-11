//! The stacks of a plane ([`stacks`]): parallel panels that lie on each
//! other or meet at a fold pressed flat, how each spreads when the paper is
//! drawn thicker ([`Spread`]), and how the stacks hang on each other at
//! their creases ([`Hanging`], D102). Pure geometry of the placed panels.

use paper_fold::Panel;
use paper_geom::DVec3;

use crate::Exaggeration;

use super::covers::{CoverRef, PARALLEL};
use super::creases::{CreaseMatch, EdgePart};
use super::crevice::outward;

/// How one stack of layers spreads when the thickness is exaggerated.
///
/// Heights are measured along the stack's normal, turned so that it points
/// up in the plane frame (`+Y`), from the plane through the frame's origin.
/// The stack grows from one height, its anchor ([`Anchor`]). Each layer
/// moves away from the anchor by `factor - 1` times the paper between the
/// anchor and its middle, so the paper is scaled by `factor` about the
/// anchor while gaps keep their width.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Spread {
    /// The middles of the layers, lowest first.
    levels: Vec<f64>,
    thickness: f64,
    anchor: f64,
    /// `factor - 1`.
    extra: f64,
}

/// Where a stack grows from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Anchor {
    /// For a stack that hangs on no other (D31): its bottom, the lower face
    /// of its lowest layer, when it lies flat, so a pile stands where the
    /// real pile stands and grows upward; the height of the plane frame's
    /// origin when it stands upright (or the middle of the layer nearest to
    /// it when the plane through the origin misses the stack), so a dart's
    /// keel grows to both sides alike. A leaning stack takes the height
    /// between the two in proportion to `up`, the share (0 to 1) of its
    /// normal along `+Y`, so nothing jumps while it turns.
    Leaning { up: f64 },
    /// For a stack that hangs on another: its outer face on the side where
    /// that stack lies, above it if `above`. It stays the same face while
    /// the stack turns about its creases.
    Face { above: bool },
}

impl Spread {
    /// The spread of a stack with layers at `heights`, at least one.
    pub(super) fn new(mut sorted: Vec<f64>, thickness: f64, anchor: Anchor, exaggeration: Exaggeration) -> Self {
        sorted.sort_by(f64::total_cmp);
        // Layers closer than a quarter of the paper are one level, at the
        // middle of their heights: the same in a mirror image.
        let mut groups: Vec<(f64, f64)> = Vec::new();
        for height in sorted {
            match groups.last_mut() {
                Some((first, last)) if height - *first < thickness / 4.0 => *last = height,
                _ => groups.push((height, height)),
            }
        }
        let heights: Vec<f64> = groups.into_iter().map(|(first, last)| (first + last) / 2.0).collect();
        let (lowest, highest) = (heights[0], heights[heights.len() - 1]);
        let bottom = lowest - thickness / 2.0;
        let anchor = match anchor {
            Anchor::Leaning { up } => {
                let through_origin = 0.0_f64.clamp(lowest, highest);
                through_origin + (bottom - through_origin) * up
            }
            Anchor::Face { above: true } => highest + thickness / 2.0,
            Anchor::Face { above: false } => bottom,
        };
        Spread { levels: heights, thickness, anchor, extra: exaggeration.factor() - 1.0 }
    }

    /// The middles of the layers, lowest first; layers of one level count
    /// once.
    pub(super) fn levels(&self) -> &[f64] {
        &self.levels
    }

    /// The height the stack grows from.
    pub(super) fn anchor(&self) -> f64 {
        self.anchor
    }

    /// The paper between the heights `low` and `high`: how much of that
    /// range the layers fill. Layers of two piles that share a height count
    /// once.
    fn paper_between(&self, low: f64, high: f64) -> f64 {
        let mut filled = 0.0;
        let mut reached = low;
        for &level in &self.levels {
            let (from, to) = ((level - self.thickness / 2.0).max(reached), (level + self.thickness / 2.0).min(high));
            if to > from {
                filled += to - from;
                reached = to;
            }
        }
        filled
    }

    /// How far the layer with its middle at `height` moves along the normal.
    pub(super) fn lift(&self, height: f64) -> f64 {
        let paper = self.paper_between(height.min(self.anchor), height.max(self.anchor));
        if height < self.anchor { -paper * self.extra } else { paper * self.extra }
    }
}

/// What joins a panel to others: the layers that overlap it and the crease
/// partners of each of its edges.
#[derive(Clone, Copy)]
pub(super) struct Links<'a> {
    pub(super) covers: &'a [CoverRef],
    pub(super) matches: &'a [Vec<CreaseMatch>],
}

/// The stacks of `panels`: sets of parallel panels that overlap or meet at
/// a crease (a fold pressed flat, a layer stepping over the edge of
/// another, a flat layer cut in pieces), each in panel order. `linked`
/// gives what joins each panel to others.
pub(super) fn stacks<'a>(panels: &[Panel], linked: impl Fn(usize) -> Links<'a>) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..panels.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let parallel = |a: &Panel, b: &Panel| a.normal().dot(b.normal()).abs() > 1.0 - PARALLEL;
    for index in 0..panels.len() {
        let Links { covers, matches } = linked(index);
        let creases = matches.iter().flatten().map(|m| m.b.panel);
        let joined = covers.iter().map(|cover| cover.panel).chain(creases);
        for other in joined.filter(|&other| parallel(&panels[index], &panels[other])) {
            let (a, b) = (root(&mut parent, index), root(&mut parent, other));
            parent[a] = b;
        }
    }
    let mut stacks: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for index in 0..panels.len() {
        stacks.entry(root(&mut parent, index)).or_default().push(index);
    }
    stacks.into_values().collect()
}

/// How the stacks hang on each other at their creases (D102).
///
/// The stacks joined by creases form a graph. In each connected part the
/// stack nearest to all others (the fewest creases to the farthest stack;
/// then the larger one; then the first) hangs on none. Every other stack
/// hangs on the stack through which a walk from there first reaches it.
/// The rule uses only the creases and the panels' areas, so it stays while
/// folds turn, and a plane that is mirror-symmetric keeps its keel in the
/// middle.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Hanging {
    /// The stack each panel belongs to.
    pub(super) stack_of: Vec<usize>,
    /// The stacks, each before those that hang on it.
    pub(super) order: Vec<usize>,
    /// Per stack: the creases where it hangs on another, each from a panel
    /// of that stack (`a`) to one of its own (`b`). Empty for a stack that
    /// hangs on none.
    pub(super) on: Vec<Vec<CreaseMatch>>,
}

impl Hanging {
    /// How the `stacks` of `panels` hang on each other; `matches` gives the
    /// crease partners of each panel's edges.
    pub(super) fn new<'a>(
        panels: &[Panel],
        stacks: &[Vec<usize>],
        matches: impl Fn(usize) -> &'a [Vec<CreaseMatch>],
    ) -> Self {
        let mut stack_of = vec![0; panels.len()];
        for (number, members) in stacks.iter().enumerate() {
            members.iter().for_each(|&index| stack_of[index] = number);
        }
        // The creases from each stack to others.
        let mut links: Vec<Vec<CreaseMatch>> = vec![Vec::new(); stacks.len()];
        for index in 0..panels.len() {
            for found in matches(index).iter().flatten() {
                if stack_of[found.b.panel] != stack_of[index] {
                    links[stack_of[index]].push(*found);
                }
            }
        }
        let neighbours: Vec<Vec<usize>> = links
            .iter()
            .map(|list| {
                let mut near: Vec<usize> = list.iter().map(|found| stack_of[found.b.panel]).collect();
                near.sort_unstable();
                near.dedup();
                near
            })
            .collect();
        // Breadth first from `start`: the stacks reached, in order, each
        // with the stack it was reached from and how many creases away.
        let walk = |start: usize| -> Vec<(usize, usize, usize)> {
            let mut reached = vec![(start, start, 0)];
            let mut seen = vec![false; stacks.len()];
            seen[start] = true;
            let mut next = 0;
            while next < reached.len() {
                let (at, _, depth) = reached[next];
                next += 1;
                for &to in &neighbours[at] {
                    if !seen[to] {
                        seen[to] = true;
                        reached.push((to, at, depth + 1));
                    }
                }
            }
            reached
        };
        let area = |stack: usize| stacks[stack].iter().map(|&index| panel_area(&panels[index])).sum::<f64>();
        let (mut order, mut on) = (Vec::new(), vec![Vec::new(); stacks.len()]);
        let mut placed = vec![false; stacks.len()];
        for start in 0..stacks.len() {
            if placed[start] {
                continue;
            }
            let farthest = |stack: usize| walk(stack).iter().map(|&(_, _, depth)| depth).max().unwrap_or(0);
            let keyed = walk(start).into_iter().map(|(stack, _, _)| (stack, farthest(stack), area(stack)));
            let (root, _, _) = keyed
                .reduce(|best, next| {
                    let nearer = next.1 < best.1 || (next.1 == best.1 && next.2 > best.2 * (1.0 + 1e-9));
                    if nearer { next } else { best }
                })
                .expect("a part has a stack");
            for (stack, from, _) in walk(root) {
                placed[stack] = true;
                order.push(stack);
                if stack != root {
                    on[stack] = links[from].iter().filter(|found| stack_of[found.b.panel] == stack).copied().collect();
                }
            }
        }
        Hanging { stack_of, order, on }
    }

    /// Where stack `stack`, of `members`, grows from: see [`Anchor`].
    /// `normal` is the stack's normal turned up.
    pub(super) fn anchor(&self, panels: &[Panel], stack: usize, members: &[usize], normal: DVec3) -> Anchor {
        if self.on[stack].is_empty() {
            let up = panels[members[0]].normal().y.abs();
            return Anchor::Leaning { up };
        }
        // From each crease into the panel it hangs on.
        let toward: f64 =
            self.on[stack].iter().map(|found| normal.dot(-outward(&panels[found.a.panel], found.a.edge))).sum();
        Anchor::Face { above: toward > 0.0 }
    }
}

/// One stack with its [`Spread`]: heights along `normal`, the stack's
/// normal turned to point up in the plane frame.
#[derive(Debug, Clone)]
pub(super) struct StackSpread {
    pub(super) normal: DVec3,
    pub(super) spread: Spread,
}

impl StackSpread {
    /// The spread of stack `stack` of `stacks`, which hang as `hanging`
    /// says.
    pub(super) fn of(
        panels: &[Panel],
        stacks: &[Vec<usize>],
        hanging: &Hanging,
        stack: usize,
        thickness: f64,
        exaggeration: Exaggeration,
    ) -> Self {
        let members = &stacks[stack];
        let first = panels[members[0]].normal();
        let normal = if first.y < 0.0 { -first } else { first };
        let heights = members.iter().map(|&index| normal.dot(panels[index].outline()[0])).collect();
        let anchor = hanging.anchor(panels, stack, members, normal);
        StackSpread { normal, spread: Spread::new(heights, thickness, anchor, exaggeration) }
    }

    /// The height of a panel of the stack.
    pub(super) fn height(&self, panel: &Panel) -> f64 {
        self.normal.dot(panel.outline()[0])
    }
}

/// The middle of the part of an edge that a crease match covers.
pub(super) fn edge_middle(panel: &Panel, part: EdgePart) -> DVec3 {
    let outline = panel.outline();
    let s = (part.from + part.to) / 2.0;
    outline[part.edge].lerp(outline[(part.edge + 1) % outline.len()], s)
}

fn panel_area(panel: &Panel) -> f64 {
    let outline = panel.outline();
    let n = outline.len();
    (0..n).map(|i| outline[i].cross(outline[(i + 1) % n])).sum::<DVec3>().length() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An upright stack grows to both sides of the plane through the origin
    /// alike, and a stack that leans grows from a height between that and
    /// its bottom.
    #[test]
    fn a_stack_spreads_from_its_bottom_the_more_the_flatter_it_lies() {
        let exaggeration = Exaggeration::new(4.0).expect("a valid factor");
        let t = 1e-4;
        let heights = vec![-1.5 * t, -0.5 * t, 0.5 * t, 1.5 * t];
        let spread = |up: f64| Spread::new(heights.clone(), t, Anchor::Leaning { up }, exaggeration);
        let upright = spread(0.0);
        assert!((upright.lift(1.5 * t) + upright.lift(-1.5 * t)).abs() < 1e-12);
        assert!((upright.lift(0.5 * t) - 1.5 * t).abs() < 1e-12);
        let flat = spread(1.0);
        assert!((flat.lift(-1.5 * t) - 1.5 * t).abs() < 1e-12, "the lowest layer rises by half its extra thickness");
        let leaning = spread(0.5);
        assert!(leaning.lift(0.5 * t) > upright.lift(0.5 * t) && leaning.lift(0.5 * t) < flat.lift(0.5 * t));
        let hung_below = Spread::new(heights.clone(), t, Anchor::Face { above: true }, exaggeration);
        assert!((hung_below.lift(1.5 * t) + 1.5 * t).abs() < 1e-12, "the top layer sinks by half its extra thickness");
    }
}
