//! What the Fold step draws into the 3D view: the packet on the bench and
//! what the tool can take hold of, the fold line with the paper it moves or
//! the place a refusal names, and the magnifier above a finger. The Shape
//! step draws its bends with the same parts.

use std::sync::Arc;

use egui::{Pos2, Ui};
use paper_fold::{Packet, PlaneGeometry};
use paper_geom::{ConvexPolygon, DVec2, Line2};
use paper_render::{Exaggeration, Pose};

use crate::fold_stage::FoldTool;
use crate::fold_stage::bench::{self, Bench};
use crate::fold_stage::gesture::Grip;
use crate::fold_stage::pick::{Anchor, Picks};
use crate::fold_stage::propose::{Draft, Kind, Moved, Proposal};
use crate::screen::{Ghost, GhostTone, Mark, MarkKind, Placed, SceneContent, ViewInput, WORK_SPOT};
use crate::ui::pen::{Dash, Ink, Pen, Weight};
use crate::ui::widgets;

/// How far a fold line is drawn beyond the paper, in metres: far enough to
/// show its pen, since the outline of the ghost lies on the line itself.
const LINE_REACH: f64 = 0.02;

/// Half the length of the cross on the place a refusal names, in metres.
const CROSS: f64 = 0.006;

/// The outline of moved paper that a tuck or a reverse fold puts under
/// other paper: the ghost lies over everything, so it cannot show that part
/// covered, and this pen marks it as a drawing marks a hidden edge.
const HIDDEN_PEN: Pen = Pen::new(Ink::Pencil, Weight::Regular, Dash::Dashed);

/// How many times thicker than real the renderer draws this paper.
pub fn exaggeration(geometry: &Arc<PlaneGeometry>) -> Exaggeration {
    Placed { geometry: Arc::clone(geometry), pose: Pose::at(WORK_SPOT) }.for_renderer().exaggeration
}

/// The packet in the view, and what the pointer can do with it.
pub struct Table<'a> {
    pub packet: &'a Packet,
    pub bench: Bench,
    pub picks: &'a Picks,
}

impl Table<'_> {
    pub fn to_window(&self, view: &ViewInput, at: DVec2) -> Option<Pos2> {
        view.to_screen(self.bench.to_world(at))
    }
}

/// The stretch of `line` over the packet, a little beyond its paper.
pub(super) fn across(table: &Table<'_>, line: &Line2) -> Option<(DVec2, DVec2)> {
    let (min, max) = bench::extent(table.packet);
    let reach = DVec2::splat(LINE_REACH);
    let (min, max) = (min - reach, max + reach);
    let frame = ConvexPolygon::new(vec![min, DVec2::new(max.x, min.y), max, DVec2::new(min.x, max.y)]).ok()?;
    let (enter, exit) = frame.line_interval(line)?;
    Some((line.at(enter), line.at(exit)))
}

pub fn draw_line(scene: &mut SceneContent, table: &Table<'_>, line: &Line2, pen: Pen) {
    if let Some((from, to)) = across(table, line) {
        scene.polyline(&[table.bench.to_world(from), table.bench.to_world(to)], pen);
    }
}

/// What the tool can take hold of: dots on the points, a stroke of marker
/// on the edge or point the pointer holds or aims at.
pub fn draw_grips(
    scene: &mut SceneContent,
    table: &Table<'_>,
    tool: FoldTool,
    first: Option<Grip>,
    aimed: Option<Grip>,
) {
    if tool != FoldTool::EdgeToEdge {
        let dots = table.picks.landmarks().iter();
        scene
            .marks
            .extend(dots.map(|anchor| Mark { at: table.bench.to_world(anchor.on_packet), kind: MarkKind::Landmark }));
    }
    for grip in first.into_iter().chain(aimed) {
        match grip {
            Grip::Point(anchor) => {
                draw_measure(scene, table, &anchor);
                scene.marks.push(Mark { at: table.bench.to_world(anchor.on_packet), kind: MarkKind::SnapTarget });
            }
            Grip::Spot(spot) => scene.marks.push(Mark { at: table.bench.to_world(spot), kind: MarkKind::SnapTarget }),
            Grip::Edge(edge) => {
                let ends = [table.bench.to_world(edge.on_packet.0), table.bench.to_world(edge.on_packet.1)];
                scene.polyline(&ends, Pen::MARKER);
                scene.polyline(&ends, Pen::INK);
            }
        }
    }
}

/// The measure of a point that lies at one: a stroke of marker along its
/// edge, from the end it is measured from, and a dot on that end.
pub(super) fn draw_measure(scene: &mut SceneContent, table: &Table<'_>, anchor: &Anchor) {
    if let Some(measure) = anchor.measure {
        let (from, to) = (table.bench.to_world(measure.from()), table.bench.to_world(anchor.on_packet));
        scene.polyline(&[from, to], Pen::MARKER);
        scene.marks.push(Mark { at: from, kind: MarkKind::Landmark });
        scene.marks.push(Mark { at: to, kind: MarkKind::SnapTarget });
    }
}

fn pen_of(kind: Kind) -> Pen {
    match kind {
        Kind::Valley => Pen::VALLEY,
        Kind::Mountain => Pen::MOUNTAIN,
        Kind::Crease => Pen::PENCIL,
    }
}

fn middle_of(corners: &[DVec2]) -> DVec2 {
    corners.iter().sum::<DVec2>() / corners.len().max(1) as f64
}

fn ghost<'a>(table: &Table<'_>, pieces: impl Iterator<Item = &'a Vec<DVec2>>, tone: GhostTone) -> Option<Ghost> {
    let polygons: Vec<Vec<paper_geom::DVec3>> =
        pieces.map(|piece| piece.iter().map(|&corner| table.bench.to_world(corner)).collect()).collect();
    (!polygons.is_empty()).then_some(Ghost { polygons, tone })
}

/// A fold line with the paper it moves, or a refused one with its reason's
/// place (D18 "Preview before commit").
pub(super) fn draw_proposal(
    scene: &mut SceneContent,
    table: &Table<'_>,
    proposal: &Proposal,
    draft: Option<Draft>,
    kind: Kind,
    eye: paper_geom::DVec3,
) {
    match proposal {
        Ok(offer) => {
            for line in &offer.lines {
                draw_line(scene, table, line, pen_of(kind));
            }
            // A crease moves no paper, so no arrow of a moving flap says
            // which point lands on which: an arrow from the first point to
            // the second does, on the line between them (row 95).
            if let (true, Some(Draft::PointOnto { moving, target })) = (offer.moving.iter().all(Vec::is_empty), draft) {
                scene.arrow(
                    table.bench.to_world(moving.on_packet),
                    table.bench.to_world(target.on_packet),
                    Pen::PENCIL,
                    eye,
                );
            }
            // An arrow from the largest piece of each fold to where it lands.
            for pieces in &offer.moving {
                let area = |piece: &Moved| ConvexPolygon::new(piece.from.clone()).map_or(0.0, |outline| outline.area());
                if let Some(largest) = pieces.iter().max_by(|a, b| area(a).total_cmp(&area(b))) {
                    let (from, to) = (middle_of(&largest.from), middle_of(&largest.to));
                    scene.arrow(table.bench.to_world(from), table.bench.to_world(to), Pen::INK, eye);
                }
            }
            // The ghost lies over all paper, so it fills only the moved
            // paper in sight. Where a tuck or a reverse fold puts the flap
            // under other paper, a dashed outline says so.
            scene.ghost = ghost(table, offer.in_sight.iter(), GhostTone::Allowed);
            for outline in &offer.hidden {
                let corners: Vec<paper_geom::DVec3> = outline.iter().map(|&at| table.bench.to_world(at)).collect();
                if let Some(&first) = corners.first() {
                    scene.polyline(&[corners.as_slice(), &[first]].concat(), HIDDEN_PEN);
                }
            }
        }
        Err(refusal) => {
            if let Some(line) = &refusal.line {
                draw_line(scene, table, line, Pen::PROBLEM);
            }
            if let Some(line) = &refusal.instead {
                draw_line(scene, table, line, Pen::PENCIL);
            }
            match refusal.at {
                Some(paper_fold::Mark::Segment(from, to)) => {
                    scene.polyline(&[table.bench.to_world(from), table.bench.to_world(to)], Pen::PROBLEM);
                }
                Some(paper_fold::Mark::Point(at)) => {
                    for arm in [DVec2::new(CROSS, CROSS), DVec2::new(CROSS, -CROSS)] {
                        scene.polyline(&[table.bench.to_world(at - arm), table.bench.to_world(at + arm)], Pen::PROBLEM);
                    }
                }
                None => {}
            }
            scene.ghost = ghost(table, refusal.would_move.iter().map(|piece| &piece.to), GhostTone::Refused);
        }
    }
}

/// What the pointer aims at, for the lens: the thing it would take, and
/// the places a carried point snaps to with the one where it lands (D121).
pub struct Aim<'a> {
    pub grip: Option<Grip>,
    pub snaps: &'a [DVec2],
}

/// The magnified view above a finger that drags (D18 "Touch"): the paper
/// around the finger, its points, and the fold line so far.
pub fn lens(
    ui: &Ui,
    view: &ViewInput,
    table: &Table<'_>,
    finger: Pos2,
    aim: Aim<'_>,
    proposal: Option<&Proposal>,
    kind: Kind,
) {
    let Aim { grip: aimed, snaps } = aim;
    let lens = widgets::magnifier(ui, "fold-lens", finger, view.rect);
    let shown = |at: DVec2| table.to_window(view, at);
    let stroke = |from: DVec2, to: DVec2, pen: Pen| {
        if let Some((from, to)) = shown(from).zip(shown(to)) {
            lens.line(from, to, pen);
        }
    };
    for outline in table.picks.outlines() {
        for (from, to) in outline.edges() {
            stroke(from, to, Pen::INK);
        }
    }
    let lines: Vec<(Line2, Pen)> = match proposal {
        Some(Ok(offer)) => offer.lines.iter().map(|line| (*line, pen_of(kind))).collect(),
        Some(Err(refusal)) => refusal.line.iter().map(|line| (*line, Pen::PROBLEM)).collect(),
        None => Vec::new(),
    };
    for (line, pen) in lines {
        if let Some((from, to)) = across(table, &line) {
            stroke(from, to, pen);
        }
    }
    for anchor in table.picks.landmarks() {
        if let Some(at) = shown(anchor.on_packet) {
            lens.mark(at, MarkKind::Landmark);
        }
    }
    match aimed {
        Some(Grip::Point(anchor)) => {
            if let Some(at) = shown(anchor.on_packet) {
                lens.mark(at, MarkKind::SnapTarget);
            }
        }
        Some(Grip::Spot(spot)) => {
            if let Some(at) = shown(spot) {
                lens.mark(at, MarkKind::SnapTarget);
            }
        }
        Some(Grip::Edge(edge)) => stroke(edge.on_packet.0, edge.on_packet.1, Pen::MARKER),
        None => {}
    }
    // The places a carried point snaps to, and where it lands (D121).
    for at in snaps.iter().filter_map(|at| shown(*at)) {
        lens.mark(at, MarkKind::SnapTarget);
    }
}
