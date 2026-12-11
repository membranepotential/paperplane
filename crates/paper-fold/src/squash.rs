//! Probe of the squash fold of the design D109 (`docs/folding/fold-moves.md`).
//! Nothing here is built for the player: no step spells it, no file holds
//! it, and only tests call it.
//!
//! A squash fold takes a flap that is folded onto itself along a spine and
//! lies folded over a hinge, the line of the step. The spine meets the
//! hinge at a point `V`. The flap opens and its spine is pressed onto the
//! hinge. Every part of the paper moves by mirrors, as in every other move:
//!
//! - the half of the flap that lies against the paper it hangs on (`A`)
//!   keeps its part between the hinge and the bisector `ℓ` of hinge and
//!   spine at `V`, and its part beyond `ℓ` turns over `ℓ` onto it;
//! - the other half (`B`) turns back across the hinge, its part near the
//!   hinge by the mirror in the hinge, its part beyond `ℓ` by the mirror in
//!   `ℓ` and then in the hinge, so that it lies face up as before.
//!
//! The spine lands on the hinge and lies flat; the new creases are `ℓ` on
//! both halves. The layer order comes from the rule of the other moves
//! (`motion::Plan`) with three halves: `B` near the hinge, `B` beyond `ℓ`
//! (two mirrors, so its order stays), and `A` beyond `ℓ`. No order is
//! searched for.

use paper_geom::{ConvexPolygon, DVec2, Isometry2, Line2};

use crate::construction::constructed_line;
use crate::crease_pattern::{Assignment, fold_assignment};
use crate::cut::{Cut, Part, cut_for, settle};
use crate::guide::GuideLine;
use crate::joined::{Joined, joined_pairs};
use crate::layers::{Crossing, lie_flat, passes_through};
use crate::motion::{Half, Landing, NoSpineAt, Plan, halves};
use crate::packet::{CreasePiece, StepRecord};
use crate::piece::cut;
use crate::program::Motion;
use crate::rules::{check_blocked, check_tear, require_a_fold};
use crate::{Direction, Facet, FlapChoice, FoldError, LineSpec, Location, Mark, Packet, ReverseWay};

/// The part of the squashed flap a piece belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Stays,
    /// Half `A`, between the hinge and `ℓ`: it stays where it is.
    NearA,
    /// Half `A` beyond `ℓ`: mirrored in `ℓ`.
    FarA,
    /// Half `B`, between the hinge and `ℓ`: mirrored in the hinge.
    NearB,
    /// Half `B` beyond `ℓ`: mirrored in `ℓ`, then in the hinge.
    FarB,
}

/// The squash fold of the flap on the left of `line`, chosen by `choice`
/// as for a fold. Refused as for a reverse fold if the flap has no spine at
/// the line (`NoSpine`), and if the flap does not lie folded over the line
/// onto the paper it hangs on (also `NoSpine` in the probe; the design
/// names its own error).
pub(crate) fn squash_step(packet: &Packet, line: &LineSpec, choice: &FlapChoice) -> Result<Packet, FoldError> {
    let constructed = constructed_line(packet.paper(), packet.facets(), line)?;
    let guides = GuideLine::all(packet);
    let Cut { line: hinge, pieces, moving, .. } = cut_for(packet.facets(), &guides, constructed, choice)?;
    require_a_fold(&pieces, &moving)?;
    let parts = settle(packet.facets(), pieces, &moving);
    let joined = joined_pairs(parts.iter().map(|part| &part.facet.outline));
    check_tear(&parts, &joined, &hinge)?;
    let no_spine = |piece: usize| FoldError::NoSpine {
        at: Location { facet: parts[piece].origin, on_sheet: Mark::Point(parts[piece].facet.outline.centroid()) },
    };
    let pairs: Vec<(&Facet, bool)> = parts.iter().map(|part| (&part.facet, part.moving)).collect();
    // The halves at the spine, as a reverse fold finds them (D44).
    let found = halves(&pairs, &joined, &hinge, Motion::Reverse(ReverseWay::Inside))
        .map_err(|NoSpineAt { piece, .. }| no_spine(piece))?;
    let [lower, upper] = <[Half; 2]>::try_from(found).map_err(|_| no_spine(0))?;
    let hangs_on = |half: &Half| match &half.landing {
        Landing::Against { hangs_on } => hangs_on.clone(),
        Landing::Outside => Vec::new(),
    };
    let packet_outline = |piece: usize| parts[piece].facet.packet_outline();
    // The flap must lie folded over the hinge: the paper it hangs on lies
    // on its side of the line.
    for half in [&lower, &upper] {
        if let Some(&open) =
            hangs_on(half).iter().find(|&&paper| hinge.signed_distance(packet_outline(paper).centroid()) < 0.0)
        {
            return Err(no_spine(open));
        }
    }
    // On top of its paper, or under it. Half A lies against that paper.
    let on_top = upper.members[0] > *hangs_on(&upper).iter().max().unwrap_or(&0);
    let (a, b) = if on_top { (lower, upper) } else { (upper, lower) };
    let direction = if on_top { Direction::Valley } else { Direction::Mountain };

    // The spine on the packet: the seams between the two halves.
    let spine_ends: Vec<DVec2> = joined
        .iter()
        .filter(|pair| {
            (a.members.contains(&pair.lower) && b.members.contains(&pair.upper))
                || (b.members.contains(&pair.lower) && a.members.contains(&pair.upper))
        })
        .flat_map(|pair| {
            let placement = parts[pair.lower].facet.placement;
            [placement.apply(pair.edge.0), placement.apply(pair.edge.1)]
        })
        .collect();
    let far = *spine_ends
        .iter()
        .max_by(|p, q| hinge.signed_distance(**p).total_cmp(&hinge.signed_distance(**q)))
        .ok_or(no_spine(a.members[0]))?;
    let near = *spine_ends
        .iter()
        .min_by(|p, q| hinge.signed_distance(**p).total_cmp(&hinge.signed_distance(**q)))
        .ok_or(no_spine(a.members[0]))?;
    let spine = Line2::through(near, far).ok_or(no_spine(a.members[0]))?;
    let across = spine.dir().dot(hinge.left_normal());
    if across.abs() < 1e-9 {
        return Err(no_spine(a.members[0]));
    }
    let v = spine.point() - spine.dir() * (hinge.signed_distance(spine.point()) / across);
    let to_spine = (far - v).normalize();
    // The hinge from V along the edge where half A hangs on its paper.
    let a_paper = hangs_on(&a);
    let hinge_middle = joined
        .iter()
        .find(|pair| {
            (a.members.contains(&pair.lower) && a_paper.contains(&pair.upper))
                || (a.members.contains(&pair.upper) && a_paper.contains(&pair.lower))
        })
        .map(|pair| {
            let placement = parts[pair.lower].facet.placement;
            (placement.apply(pair.edge.0) + placement.apply(pair.edge.1)) / 2.0
        })
        .ok_or(no_spine(a.members[0]))?;
    let to_hinge = hinge.dir() * (hinge_middle - v).dot(hinge.dir()).signum();
    let bisector = Line2::new(v, to_hinge + to_spine).ok_or(no_spine(a.members[0]))?;
    // The far parts lie on the left of the bisector.
    let bisector = if bisector.signed_distance(v + to_spine) > 0.0 { bisector } else { bisector.reversed() };

    // Cut the flap, and only the flap, along the bisector.
    let mut all: Vec<(Part, Role)> = Vec::with_capacity(parts.len() + 8);
    let mut new_of: Vec<Vec<usize>> = vec![Vec::new(); parts.len()];
    for (at, part) in parts.iter().enumerate() {
        let in_a = a.members.contains(&at);
        let in_b = b.members.contains(&at);
        if !(in_a || in_b) {
            new_of[at].push(all.len());
            all.push((part.clone(), Role::Stays));
            continue;
        }
        for piece in cut(std::slice::from_ref(&part.facet), &bisector) {
            let role = match (in_a, piece.left) {
                (true, false) => Role::NearA,
                (true, true) => Role::FarA,
                (false, false) => Role::NearB,
                (false, true) => Role::FarB,
            };
            new_of[at].push(all.len());
            let moves = role != Role::NearA;
            all.push((Part { facet: piece.facet, origin: part.origin, moving: moves }, role));
        }
    }
    let with = |role: Role| -> Vec<usize> { (0..all.len()).filter(|&at| all[at].1 == role).collect() };
    let (far_a, near_b, far_b) = (with(Role::FarA), with(Role::NearB), with(Role::FarB));
    let all_parts: Vec<Part> = all.iter().map(|(part, _)| part.clone()).collect();
    let outlines: Vec<ConvexPolygon> = all_parts.iter().map(|part| part.facet.packet_outline()).collect();
    let moving: Vec<bool> = all_parts.iter().map(|part| part.moving).collect();
    let all_joined = joined_pairs(all_parts.iter().map(|part| &part.facet.outline));
    let b_paper: Vec<usize> = hangs_on(&b).iter().flat_map(|&old| new_of[old].clone()).collect();
    let a_near_far: Vec<usize> = all_joined
        .iter()
        .filter_map(|pair| {
            let (r1, r2) = (all[pair.lower].1, all[pair.upper].1);
            match (r1, r2) {
                (Role::NearA, Role::FarA) => Some(pair.lower),
                (Role::FarA, Role::NearA) => Some(pair.upper),
                _ => None,
            }
        })
        .collect();
    if far_a.is_empty() || near_b.is_empty() {
        return Err(no_spine(a.members[0]));
    }
    let landing_b = Landing::Against { hangs_on: b_paper };
    let half_near_b = Half { members: near_b.clone(), direction, landing: landing_b.clone(), flips: true };
    let half_far_b = Half { members: far_b.clone(), direction, landing: landing_b, flips: false };
    let half_far_a =
        Half { members: far_a.clone(), direction, landing: Landing::Against { hangs_on: a_near_far }, flips: true };
    // Lowest half first: on top of its paper, B lies at the level of the
    // paper it hangs on, under A; under its paper, the other way round.
    let plan_halves =
        if on_top { vec![half_near_b, half_far_b, half_far_a] } else { vec![half_far_a, half_far_b, half_near_b] };
    let (b_near_at, a_far_at) = if on_top { (0, 2) } else { (2, 0) };
    let flat = || {
        let staying = all_joined.iter().filter(|pair| !moving[pair.lower] && !moving[pair.upper]);
        let flat = staying.filter(|pair| lie_flat(&all_parts[pair.lower].facet.placement, &outlines, pair));
        flat.map(|pair| (pair.lower, pair.upper)).collect()
    };
    let plan = Plan::new(&outlines, &moving, flat, plan_halves).map_err(|between| {
        let on_sheet = Mark::Point(all_parts[between].facet.outline.centroid());
        FoldError::PassesThrough {
            by: all_parts[between].origin,
            at: Location { facet: all_parts[between].origin, on_sheet },
        }
    })?;
    // B turns across the hinge, A's far part across the bisector.
    let mut b_all: Vec<usize> = near_b.iter().chain(&far_b).copied().collect();
    b_all.sort_unstable();
    check_blocked(&all_parts, &outlines, &hinge, direction, &b_all, |s| plan.passes(b_near_at, s))?;
    check_blocked(&all_parts, &outlines, &bisector, direction, &far_a, |s| plan.passes(a_far_at, s))?;

    let in_hinge = Isometry2::reflection(&hinge);
    let in_bisector = Isometry2::reflection(&bisector);
    let step = packet.step_count();
    let order = plan.order(&moving);
    let facets: Vec<Facet> = order
        .iter()
        .map(|&at| {
            let (part, role) = &all[at];
            let mut facet = part.facet.clone();
            let motion = match role {
                Role::Stays | Role::NearA => None,
                Role::FarA => Some(in_bisector),
                Role::NearB => Some(in_hinge),
                Role::FarB => Some(in_bisector.then(&in_hinge)),
            };
            if let Some(motion) = motion {
                facet.placement = facet.placement.then(&motion);
                facet.moved_by.push(step);
            }
            facet
        })
        .collect();
    let mut new_position = vec![0; order.len()];
    for (now, &before) in order.iter().enumerate() {
        new_position[before] = now;
    }
    let renumbered: Vec<Joined> = all_joined
        .iter()
        .map(|pair| {
            let (x, y) = (new_position[pair.lower], new_position[pair.upper]);
            Joined { lower: x.min(y), upper: x.max(y), edge: pair.edge }
        })
        .collect();
    let moved: Vec<bool> = order.iter().map(|&before| moving[before]).collect();
    if let Some(Crossing { by, crease, stretch }) = passes_through(&facets, &moved, &renumbered) {
        let at = Location { facet: all_parts[order[crease]].origin, on_sheet: Mark::Segment(stretch.0, stretch.1) };
        return Err(FoldError::PassesThrough { by: all_parts[order[by]].origin, at });
    }
    // The crease of the step: the bisector on both halves.
    let crease = renumbered
        .iter()
        .filter(|pair| {
            let roles = (all[order[pair.lower]].1, all[order[pair.upper]].1);
            matches!(
                roles,
                (Role::NearA, Role::FarA)
                    | (Role::FarA, Role::NearA)
                    | (Role::NearB, Role::FarB)
                    | (Role::FarB, Role::NearB)
            )
        })
        .map(|pair| CreasePiece {
            from: pair.edge.0,
            to: pair.edge.1,
            valley: fold_assignment(&facets, pair.lower, pair.upper) == Assignment::Valley,
        })
        .collect();
    Ok(packet.after_step(facets, StepRecord::Fold { crease, motion: Motion::Squash }))
}
