//! A point carried onto an edge or a crease (D121): the drag of "Point to
//! point" over a line of the paper, away from its marked points.
//!
//! The point lands on the line at the place under the pointer and slides
//! along it as the pointer moves: the fold is the one that lays the point
//! there, as when it is dropped on a point at a measure along the line.
//! Near the places where that fold runs through a corner, a crease end or a
//! crossing of creases, it snaps to them: a hand holds paper there. Those
//! places are the **landings** of the drag. For each such marked point the
//! engine gives up to two folds that lay the point onto the line through it
//! (O5, [`paper_fold::candidate_lines`]); the lines are those of "Align"
//! ([`align::pair_of`], [`align::lines_of`]), so a fold that snapped is
//! stored as `LineSpec::Aligned` and is no second engine. The classic
//! dart's first fold, its corner carried onto the centre crease, is the
//! landing through the end of the crease.

use egui::Pos2;
use paper_fold::{LandmarkKind, Packet};
use paper_geom::DVec2;

use super::align::{self, Mover, Said, Side};
use super::pick::{Anchor, Edge, Picks};
use super::propose::Draft;

/// Two landings closer than this on the packet are one, in metres.
const SAME_PLACE: f64 = 1e-6;

/// A point held over a line of the paper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Carry {
    /// The point carried: it moves.
    pub moving: Anchor,
    /// The edge or crease it is carried onto.
    pub onto: Edge,
}

/// A place where the carried point snaps to, with the fold that lays it
/// there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landing {
    /// A [`Draft::Aligned`]: the point onto the line, the fold through `through`.
    pub draft: Draft,
    /// Where the point lands, on the packet.
    pub at: DVec2,
    /// The corner or crease end the fold runs through, on the packet.
    pub through: DVec2,
    /// What it is.
    pub kind: LandmarkKind,
}

/// Where the carried point lands for the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lands {
    /// On a landing: the pointer came near it.
    Snapped(Landing),
    /// On the place of the line under the pointer, at a round distance
    /// from the nearer end of the line.
    Slid(Anchor),
}

impl Lands {
    /// Where the point lands, on the packet.
    pub fn at(self) -> DVec2 {
        match self {
            Lands::Snapped(landing) => landing.at,
            Lands::Slid(target) => target.on_packet,
        }
    }

    /// The fold that lays `moving` there.
    pub fn draft(self, moving: Anchor) -> Draft {
        match self {
            Lands::Snapped(landing) => landing.draft,
            Lands::Slid(target) => Draft::PointOnto { moving, target },
        }
    }
}

/// What a carry can do, worked out once per point and line held.
#[derive(Debug, Clone, PartialEq)]
pub struct Landings {
    /// The landings, see [`landings`].
    pub all: Vec<Landing>,
    /// True if the carried point is a corner of the sheet, for the words of
    /// the help line. The anchor does not keep what kind of landmark it is,
    /// the packet's landmarks do.
    pub corner: bool,
}

/// Every landing of `carry` on `packet`: for every corner, crease end and
/// crossing of creases, the places where a fold through it lays the
/// carried point onto the line. Two marked points on one fold line give
/// one landing.
pub fn landings(packet: &Packet, picks: &Picks, carry: Carry) -> Landings {
    let Carry { moving, onto } = carry;
    let marks = packet.landmarks();
    let corner = marks
        .iter()
        .any(|mark| mark.kind == LandmarkKind::SheetCorner && mark.point.0.distance(moving.point.0) < SAME_PLACE);
    let ends: Vec<(DVec2, LandmarkKind)> = marks
        .into_iter()
        .filter(|mark| !matches!(mark.kind, LandmarkKind::EdgeMidpoint | LandmarkKind::CreaseMidpoint))
        .map(|mark| (mark.on_packet, mark.kind))
        .collect();
    let held =
        picks.landmarks().iter().filter(|mark| mark.on_packet.distance(moving.on_packet) > SAME_PLACE).filter_map(
            |mark| {
                let (_, kind) = ends.iter().find(|(end, _)| end.distance(mark.on_packet) < SAME_PLACE)?;
                Some((mark, *kind))
            },
        );
    let mut found: Vec<Landing> = Vec::new();
    for (mark, kind) in held {
        let Some(pair) =
            align::pair_of(Said::Through(*mark), Said::Onto { point: moving, line: onto, moves: Mover::Point })
        else {
            continue;
        };
        let Ok(lines) = align::lines_of(packet, pair, Side::Smaller(picks)) else { continue };
        for draft in lines {
            let Draft::Aligned { line, .. } = draft else { continue };
            let at = line.reflect(moving.on_packet);
            if found.iter().all(|kept| kept.at.distance(at) > SAME_PLACE) {
                found.push(Landing { draft, at, through: mark.on_packet, kind });
            }
        }
    }
    Landings { all: found, corner }
}

/// Where the point of `carry` lands with the pointer at `pointer`, over
/// `on_packet`: on the landing nearest to the pointer within `within`
/// points on screen, else on the line under the pointer.
pub fn lands(
    landings: &[Landing],
    picks: &Picks,
    carry: Carry,
    to_screen: &dyn Fn(DVec2) -> Option<Pos2>,
    pointer: Pos2,
    on_packet: DVec2,
    within: f32,
) -> Option<Lands> {
    let near = landings
        .iter()
        .filter_map(|landing| Some((landing, to_screen(landing.at)?.distance(pointer))))
        .filter(|(_, distance)| *distance <= within)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    match near {
        Some((landing, _)) => Some(Lands::Snapped(*landing)),
        None => picks.measured_on(carry.onto, to_screen, on_packet).map(Lands::Slid),
    }
}

#[cfg(test)]
mod tests {
    use paper_fold::{Paper, ViewFrom};

    use super::*;
    use crate::fold_stage::pick::Ticks;

    const W: f64 = 0.21;
    const H: f64 = 0.297;

    /// The classic dart's first fold: the top left corner carried onto the
    /// centre crease snaps where the fold through the crease's top end lays
    /// it, W/2 below that end. No fold runs through the middle of an edge.
    #[test]
    fn a_corner_carried_onto_the_centre_crease_snaps_to_the_fold_through_its_end() {
        let sheet = Packet::unfolded(Paper::A4_80).expect("A4");
        let crease = paper_fold::Step::Crease(paper_fold::LineSpec::Through(
            paper_fold::PaperPoint(DVec2::new(W / 2.0, 0.0)),
            paper_fold::PaperPoint(DVec2::new(W / 2.0, H)),
        ));
        let packet = paper_fold::fold_step(&sheet, &crease).expect("the crease folds");
        let picks = Picks::of(&packet, Ticks::Off, ViewFrom::Above);
        let at = |x: f64, y: f64| {
            let place = DVec2::new(x, y);
            *picks.landmarks().iter().find(|mark| mark.on_packet.distance(place) < 1e-9).expect("a landmark")
        };
        let corner = at(0.0, H);
        let onto = picks
            .edges()
            .iter()
            .copied()
            .find(|edge| (edge.on_packet.0.x - W / 2.0).abs() < 1e-9 && (edge.on_packet.1.x - W / 2.0).abs() < 1e-9)
            .expect("the crease is an edge");
        let found = landings(&packet, &picks, Carry { moving: corner, onto });
        assert!(found.corner, "the carried point is a corner of the sheet");
        let found = found.all;
        let dart = found.iter().find(|landing| landing.at.distance(DVec2::new(W / 2.0, H - W / 2.0)) < 1e-9);
        let dart = dart.unwrap_or_else(|| panic!("the dart's landing: {found:?}"));
        assert!(dart.through.distance(DVec2::new(W / 2.0, H)) < 1e-9, "{dart:?}");
        let middle = DVec2::new(W / 4.0, H);
        assert!(found.iter().all(|landing| landing.through.distance(middle) > 1e-9), "{found:?}");
    }
}
