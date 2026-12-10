//! Every plane of the gallery, folded by hand: from a blank sheet of its
//! paper, with the pointer, the buttons of the Fold step and typed
//! measures, and compared with the plane's own program after every step.
//!
//! The classic dart and The Basic are also folded the way their sources
//! describe, edge to edge with "Mirror" on, in `folding`. Here one way of
//! working makes every line of every plane, so that no line is left that a
//! player cannot make:
//!
//! 1. Choose "Two points" and the kind of fold.
//! 2. Press on an edge or crease that the fold line crosses and drag to a
//!    second one. A marked point is taken where the line goes through one;
//!    elsewhere the pointer takes a point at a measure along the edge.
//! 3. Type the distance of each such point along its edge, which is drawn
//!    in yellow from the end the distance counts from.
//! 4. Press "Other side" if the wrong side moves, choose the tuck or the
//!    reverse fold in the list of moves (D56) if the step is one, choose
//!    the flaps in the list if several lie there, and press "Fold".
//!
//! The Zip Dart of the test corpus has tucks and reverse folds; it is
//! folded here as well.
//!
//! The test reads from the screen's state what a player reads from the
//! view: which end a measure counts from, and which way the line runs.

use egui::Pos2;
use paper_fold::{Direction, FlapChoice, FoldProgram, Packet, Preset, Step, ViewFrom, flaps, preview_step};
use paper_geom::{DVec2, Line2};

use super::{Player, same_packet};
use crate::fold_stage::pick::{Anchor, Edge, Picks, Ticks};
use crate::fold_stage::propose::{Draft, FlapRun, Move};
use crate::fold_stage::steps::{Made, Seen};
use crate::fold_stage::{FoldTool, Kind};
use crate::plane::Origin;

/// Two places of the packet closer than this are one, in metres.
const SAME_PLACE: f64 = 1e-6;
/// A point typed as a measure lies this near to where it is meant, in
/// metres. The measure is typed with all the digits the line of the
/// preset has: a later step of the preset may run through a corner that
/// this step makes, and the engine refuses a line that misses a corner by
/// less than a hundredth of a millimetre.
const TYPED: f64 = 1e-9;
/// Two packets are folded alike if their facets lie this near, in metres.
const FOLDED_ALIKE: f64 = 2e-6;
/// The pointer presses an edge at least this far from every marked point,
/// in points on screen, so that it takes the edge and not the point.
const CLEAR_OF_POINTS: f32 = 16.0;

/// Where a line crosses an edge of the packet.
#[derive(Debug, Clone, Copy)]
struct Crossing {
    at: DVec2,
    edge: Edge,
}

/// Where `line` crosses the edges and creases of the packet, one crossing
/// per place.
fn crossings(picks: &Picks, line: &Line2) -> Vec<Crossing> {
    let mut found: Vec<Crossing> = Vec::new();
    for edge in picks.edges() {
        let (a, b) = edge.on_packet;
        let (side_a, side_b) = (line.signed_distance(a), line.signed_distance(b));
        // An edge along the line crosses it nowhere.
        if side_a * side_b > 0.0 || (side_a - side_b).abs() < SAME_PLACE {
            continue;
        }
        let at = a.lerp(b, side_a / (side_a - side_b));
        if !found.iter().any(|known| known.at.distance(at) < SAME_PLACE) {
            found.push(Crossing { at, edge: *edge });
        }
    }
    found
}

fn on_edge(edge: &Edge, point: DVec2) -> bool {
    let (a, b) = edge.on_packet;
    let along = (b - a).normalize_or_zero();
    let share = (point - a).dot(along);
    share > -SAME_PLACE && share < a.distance(b) + SAME_PLACE && (a + along * share).distance(point) < SAME_PLACE
}

impl Player {
    /// Where to press to take `crossing`: on it if a marked point lies
    /// there, else on its edge, clear of the marked points.
    fn press_for(&self, picks: &Picks, crossing: &Crossing) -> Pos2 {
        let marked: Vec<Pos2> = picks.landmarks().iter().map(|anchor| self.at_place(anchor.on_packet)).collect();
        let clear = |at: Pos2| marked.iter().all(|mark| mark.distance(at) > CLEAR_OF_POINTS);
        let here = self.at_place(crossing.at);
        if picks.landmarks().iter().any(|anchor| anchor.on_packet.distance(crossing.at) < SAME_PLACE) || clear(here) {
            return here;
        }
        let (a, b) = crossing.edge.on_packet;
        let along = [0.5, 0.35, 0.65, 0.2, 0.8, 0.1, 0.9].map(|share| self.at_place(a.lerp(b, share)));
        along.into_iter().find(|&at| clear(at)).unwrap_or(here)
    }

    /// Brings the point of the waiting line that is meant to lie at `at`
    /// there: it lies there already, or its measure is typed.
    fn place_the_point(&mut self, end: usize, anchor: &Anchor, at: DVec2) -> Result<(), String> {
        if anchor.on_packet.distance(at) < TYPED {
            return Ok(());
        }
        let measure = anchor
            .measure
            .ok_or_else(|| format!("a marked point was taken, {} m from the line", anchor.on_packet.distance(at)))?;
        if !on_edge(&measure.edge, at) {
            return Err(format!("the edge taken does not reach the line at {at}"));
        }
        let millimetres = measure.from().distance(at) * 1000.0;
        self.type_into(&format!("measure-{end}-number"), &format!("{millimetres:.9}"));
        Ok(())
    }

    /// Chooses the fold line through two crossings with "Two points", and
    /// types the measures. On success the line waits.
    fn draw_the_line(&mut self, picks: &Picks, first: &Crossing, second: &Crossing) -> Result<(), String> {
        let (from, to) = (self.press_for(picks, first), self.press_for(picks, second));
        // Two clicks: a point on an edge is chosen by a click, and a drag
        // that starts on an edge turns the view.
        self.click_at(from);
        self.click_at(to);
        // The card with the measures shows in the frame after it is laid out.
        self.app.advance(0.0);
        for wanted in [first, second] {
            let Some((draft @ Draft::Through { .. }, _)) = self.waiting() else {
                return Err(format!("no line waits: {:?}", self.action()));
            };
            // The line may run either way: each crossing has the point of
            // the line that lies nearest to it.
            let points = draft.points();
            let nearest = |a: &(usize, &Anchor), b: &(usize, &Anchor)| {
                a.1.on_packet.distance(wanted.at).total_cmp(&b.1.on_packet.distance(wanted.at))
            };
            let (end, anchor) = points.iter().enumerate().min_by(nearest).expect("a line has two points");
            self.place_the_point(end, anchor, wanted.at)?;
        }
        let Some((Draft::Through { from, to }, _)) = self.waiting() else {
            return Err(format!("the line is gone: {:?}", self.action()));
        };
        let off = |anchor: &Anchor| {
            [first, second].map(|wanted| anchor.on_packet.distance(wanted.at)).into_iter().fold(1.0, f64::min)
        };
        if off(&from) > TYPED || off(&to) > TYPED {
            return Err(format!("the line lies {} m and {} m off", off(&from), off(&to)));
        }
        Ok(())
    }

    /// Makes one step of a program by hand, on the paper in the view, seen
    /// from the side it is turned to: with "Mirror" on, the step and its
    /// mirror image.
    pub(super) fn make_by_hand(&mut self, step: &Step) -> Result<(), String> {
        let before = self.packet().clone();
        self.draw_the_line_of(step)?;
        let wanted = match step {
            Step::Crease(_) => None,
            Step::Fold { flaps, .. } | Step::Tuck { flaps, .. } | Step::Reverse { flaps, .. } => Some(flaps),
        };
        if let Some(wanted) = wanted {
            if let Some(how) = Move::of(step).filter(|&how| how != Move::Fold) {
                self.choose_move(how)?;
            }
            if self.app.control("fold-flaps").is_some() {
                let total = flaps(&before, &self.waiting().expect("the line waits").0.spec())
                    .map_err(|error| error.to_string())?
                    .len();
                let run = match wanted {
                    FlapChoice::All => FlapRun::top(total),
                    FlapChoice::Only(chosen) => {
                        FlapRun { first: chosen.first().copied().unwrap_or(0), count: chosen.len() }
                    }
                };
                self.choose_flaps(run);
            }
        }
        if self.app.control("fold-commit").is_none() {
            let shown: Vec<&str> = self.app.texts().iter().map(|text| text.text.as_str()).collect();
            return Err(format!("the line is refused: {shown:?}"));
        }
        self.push("fold-commit");
        self.settle();
        Ok(())
    }

    /// Draws the line of a step of a program by hand, with the kind of the
    /// step, and turns it so that the side the step moves moves. The line
    /// then waits for its move and its flaps.
    pub(super) fn draw_the_line_of(&mut self, step: &Step) -> Result<(), String> {
        let before = self.packet().clone();
        let preview = preview_step(&before, step).map_err(|error| format!("the step does not fold: {error}"))?;
        let line = preview.line.line;
        let side = self.state().side;
        // The kind as the player sees it from their side of the paper.
        let seen = |direction: Direction| match Seen::from_stored(direction, side).direction() {
            Direction::Valley => Kind::Valley,
            Direction::Mountain => Kind::Mountain,
        };
        // A reverse fold has no direction: any kind but a crease makes one.
        let kind = match step {
            Step::Crease(_) => Kind::Crease,
            Step::Fold { direction, .. } | Step::Tuck { direction, .. } => seen(*direction),
            Step::Reverse { .. } => Kind::Valley,
        };
        self.tool(FoldTool::TwoPoints);
        self.kind(kind);
        let picks = Picks::of(&before, Ticks::Off, side);
        let crossings = crossings(&picks, &line);
        // Marked points first, as a player takes them, and of those the
        // two farthest apart: they give the truest line.
        let marked = |crossing: &Crossing| {
            picks.landmarks().iter().any(|anchor| anchor.on_packet.distance(crossing.at) < SAME_PLACE)
        };
        let mut pairs: Vec<(&Crossing, &Crossing)> = Vec::new();
        for (at, first) in crossings.iter().enumerate() {
            pairs.extend(crossings[at + 1..].iter().map(|second| (first, second)));
        }
        let rank = |pair: &(&Crossing, &Crossing)| usize::from(marked(pair.0)) + usize::from(marked(pair.1));
        pairs.sort_by(|a, b| rank(b).cmp(&rank(a)).then(b.0.at.distance(b.1.at).total_cmp(&a.0.at.distance(a.1.at))));
        let mut failures = Vec::new();
        let drawn = pairs.iter().take(24).any(|(first, second)| match self.draw_the_line(&picks, first, second) {
            Ok(()) => true,
            Err(why) => {
                failures.push(why);
                self.key(egui::Key::Escape);
                false
            }
        });
        if !drawn {
            return Err(format!("no two points give the line ({} crossings): {failures:?}", crossings.len()));
        }
        if step.is_fold() {
            // The side on the left of the line moves, in the engine and here.
            let Some((Draft::Through { from, to }, _)) = self.waiting() else {
                return Err("the line is gone".to_owned());
            };
            if (to.on_packet - from.on_packet).dot(line.dir()) < 0.0 {
                self.push("fold-flip");
            }
        }
        Ok(())
    }
}

/// How the player folds a preset by hand.
#[derive(Debug, Clone, Copy)]
struct Way {
    /// "Mirror" on: each mirrored pair of the preset is one fold of the
    /// player, and the engine makes its second fold.
    mirror: bool,
    /// The paper is turned over before the steps this is true for, and
    /// turned back before the others.
    below: fn(usize) -> bool,
}

/// Folds every step of a preset by hand, from a blank sheet of its paper,
/// one fold at a time with "Mirror" off and the paper as it lies.
fn fold_by_hand(preset: Preset) {
    fold_by_hand_as(preset, Way { mirror: false, below: |_| false });
}

/// Folds every step of a preset by hand in `way`, and compares the paper
/// with the preset's after every step.
fn fold_by_hand_as(preset: Preset, way: Way) {
    fold_program_by_hand(&preset.program(), &format!("{preset:?}"), way);
}

/// [`fold_by_hand_as`] for any program; `name` names it in a failure.
fn fold_program_by_hand(program: &FoldProgram, name: &str, way: Way) {
    let program = program.clone();
    let mut sheet = program.clone();
    sheet.truncate_steps(0);
    sheet.shape.bends.clear();
    let mut player = Player::desktop(Origin::BlankSheet);
    player.open(sheet);
    player.mirror(way.mirror);
    let mut at = 0;
    while let Some(step) = program.steps.get(at) {
        let below = (way.below)(at);
        if below != (player.state().side == ViewFrom::Below) {
            player.push("fold-turn-over");
            player.settle();
        }
        if let Err(why) = player.make_by_hand(step) {
            panic!("{name} {way:?}, step {at}: {why}");
        }
        // With "Mirror" on, the first step of a pair makes the second.
        let made = player.program().steps.len();
        assert!(made > at && made <= at + 2, "{name} {way:?}, step {at}: {made} steps");
        let mut after = program.clone();
        after.truncate_steps(made);
        let wanted = paper_fold::fold(&after).expect("the program folds");
        same_packet(player.packet(), &wanted, FOLDED_ALIKE).unwrap_or_else(|why| panic!("{name}, step {at}: {why}"));
        at = made;
    }
    let whole: &Packet = player.plane().packet();
    let wanted = paper_fold::fold(&program).expect("the program folds");
    same_packet(whole, &wanted, FOLDED_ALIKE).unwrap_or_else(|why| panic!("{name}: {why}"));
    // The lines are the player's, in other terms than the program's; each
    // step makes the same: crease, fold, tuck or reverse fold, its way.
    let made: Vec<Option<Made>> = player.program().steps.iter().map(Made::of).collect();
    let wanted: Vec<Option<Made>> = program.steps.iter().map(Made::of).collect();
    assert_eq!(made, wanted, "{name}: the steps make what the program's make");
}

/// The Zip Dart of the corpus: a waterbomb base made with two inside
/// reverse folds, and two tucks under the diamond.
pub(super) fn zip_dart() -> FoldProgram {
    paper_fold::parse_program(include_str!("../../../../paper-fold/tests/corpus/zip_dart.ron")).expect("it reads")
}

#[test]
fn the_zip_dart_is_folded_by_hand() {
    fold_program_by_hand(&zip_dart(), "the Zip Dart", Way { mirror: false, below: |_| false });
}

/// With "Mirror" on, each reverse fold and each tuck makes its partner.
#[test]
fn the_zip_dart_is_folded_by_hand_with_mirror_on() {
    fold_program_by_hand(&zip_dart(), "the Zip Dart", Way { mirror: true, below: |_| false });
}

/// The second review: every plane above was folded with "Mirror" off and
/// the paper as it lies. The dart again, with "Mirror" on throughout.
#[test]
fn the_classic_dart_is_folded_by_hand_with_mirror_on() {
    fold_by_hand_as(Preset::ClassicDart, Way { mirror: true, below: |_| false });
}

/// And The Champ, a pile of 54 layers at the nose, with every other step
/// folded on the paper turned over.
#[test]
fn the_champ_is_folded_by_hand_partly_from_below() {
    fold_by_hand_as(Preset::TheChamp, Way { mirror: false, below: |at| at % 2 == 1 });
}

#[test]
fn the_classic_dart_is_folded_by_hand() {
    fold_by_hand(Preset::ClassicDart);
}

#[test]
fn the_basic_is_folded_by_hand() {
    fold_by_hand(Preset::TheBasic);
}

#[test]
fn the_nakamura_lock_is_folded_by_hand() {
    fold_by_hand(Preset::NakamuraLock);
}

#[test]
fn the_stable_is_folded_by_hand() {
    fold_by_hand(Preset::TheStable);
}

#[test]
fn the_heavy_nosed_plane_is_folded_by_hand() {
    fold_by_hand(Preset::HeavyNosed);
}

#[test]
fn the_champ_is_folded_by_hand() {
    fold_by_hand(Preset::TheChamp);
}

#[test]
fn suzanne_is_folded_by_hand() {
    fold_by_hand(Preset::Suzanne);
}

#[test]
fn the_front_four_is_folded_by_hand() {
    fold_by_hand(Preset::FrontFour);
}
