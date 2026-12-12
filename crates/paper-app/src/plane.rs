//! The plane being built: its fold program, the only stored state (D6), and
//! everything derived from it. The derived values are recomputed whenever the
//! program changes and cannot be set on their own.

use std::sync::{Arc, OnceLock};

use paper_fold::{
    BuildError, FoldFailure, FoldProgram, LineSpec, MirrorLine, Orientation, Packet, Paper, PlaneGeometry, Preset,
    Shape, Up, fold_step, parse_program, shape,
};
use paper_geom::{Angle, DVec2};

/// A plane that folds and shapes without error. The only way to make one is
/// [`Plane::flight_ready`], so the throw stage, which needs one, cannot be
/// entered with a broken plane (architecture, "Application state").
///
/// Cheap to clone: the geometry is shared.
#[derive(Debug, Clone, PartialEq)]
pub struct FlightReady {
    geometry: Arc<PlaneGeometry>,
}

impl FlightReady {
    /// The shaped plane. Clone the `Arc` to hand it to the 3D view.
    pub fn geometry(&self) -> &Arc<PlaneGeometry> {
        &self.geometry
    }
}

/// What the plane gallery offers: every preset of `paper-fold`, and a blank sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Preset(Preset),
    /// An unfolded A4 sheet of copy paper.
    BlankSheet,
}

impl Origin {
    /// Every preset, then the blank sheet. A preset added to `paper-fold`
    /// shows up here by itself.
    pub fn all() -> impl Iterator<Item = Origin> {
        Preset::ALL.into_iter().map(Origin::Preset).chain([Origin::BlankSheet])
    }

    /// The name on the command line and in test names, such as
    /// `classic_dart`. For a preset it is [`Preset::id`], which stays when
    /// the name shown to the player changes.
    pub fn id(self) -> &'static str {
        match self {
            Origin::Preset(preset) => preset.id(),
            Origin::BlankSheet => "blank_sheet",
        }
    }

    pub fn from_id(id: &str) -> Option<Origin> {
        Origin::all().find(|origin| origin.id() == id)
    }

    pub fn program(self) -> FoldProgram {
        match self {
            Origin::Preset(preset) => preset.program(),
            Origin::BlankSheet => FoldProgram {
                paper: Paper::A4_80,
                steps: Vec::new(),
                shape: Shape::default(),
                mirror: MirrorLine::default(),
            },
        }
    }
}

/// What the plane being built started as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    Gallery(Origin),
    /// A fold program file.
    File {
        name: String,
    },
    /// A file that is no fold program. A blank sheet stands in for it.
    Unreadable {
        name: String,
        why: String,
    },
}

/// Where the plane being built came from, and whether it is still that plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source<'a> {
    pub start: &'a Start,
    /// True while the fold program differs from the one the plane started
    /// with. Derived from the program, so undoing every change clears it.
    pub changed: bool,
}

/// Which parts of the plane the player changed (`Plane::changes`): what
/// replacing it loses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Changes {
    /// The sheet: its size or its paper.
    pub paper: bool,
    /// The folds, and the line they are mirrored at.
    pub folds: bool,
    /// The settings of the Shape step.
    pub shape: bool,
}

impl Source<'_> {
    /// The gallery entry this plane still is, if it is one.
    pub fn unchanged_origin(&self) -> Option<Origin> {
        match (self.start, self.changed) {
            (Start::Gallery(origin), false) => Some(*origin),
            _ => None,
        }
    }
}

/// The fold program and what follows from it.
#[derive(Debug, Clone)]
pub struct Plane {
    start: Start,
    /// The program the plane started with: what `Source::changed` compares to.
    start_program: FoldProgram,
    program: FoldProgram,
    derived: Derived,
}

#[derive(Debug, Clone)]
struct Derived {
    /// The packet before the first step, then after each step that folds:
    /// one more than the steps that fold.
    packets: Vec<Packet>,
    fold_failure: Option<FoldFailure>,
    /// `packets` pressed flat as 3D panels for the renderer, made when first
    /// shown: walking through the steps is rare, changing the program is not.
    flats: Vec<OnceLock<Option<Arc<PlaneGeometry>>>>,
    shaped: Result<FlightReady, BuildError>,
}

impl Derived {
    fn of(program: &FoldProgram) -> Self {
        // A sheet that cannot exist is shown as the standard sheet, unfolded;
        // the failure says why.
        let (sheet, mut fold_failure) = match Packet::unfolded(program.paper) {
            Ok(sheet) => (sheet, None),
            Err(error) => {
                (Packet::unfolded(Paper::A4_80).expect("the standard sheet is valid"), Some(FoldFailure::Paper(error)))
            }
        };
        let mut packets = vec![sheet];
        if fold_failure.is_none() {
            for (step, instruction) in program.steps.iter().enumerate() {
                match fold_step(packets.last().expect("starts with the sheet"), instruction) {
                    Ok(next) => packets.push(next),
                    Err(error) => {
                        fold_failure = Some(FoldFailure::Step { step, error });
                        break;
                    }
                }
            }
        }
        let shaped = shaped(&packets, fold_failure.as_ref(), &program.shape);
        let flats = packets.iter().map(|_| OnceLock::new()).collect();
        Derived { packets, fold_failure, flats, shaped }
    }
}

/// The folded packet, the last of `packets`, opened and bent as `shape`
/// says; the failure of the folds if they have one.
fn shaped(packets: &[Packet], fold_failure: Option<&FoldFailure>, shape_of: &Shape) -> Result<FlightReady, BuildError> {
    match fold_failure {
        Some(failure) => Err(BuildError::Fold(failure.clone())),
        None => shape(packets.last().expect("starts with the sheet"), shape_of)
            .map(|geometry| FlightReady { geometry: Arc::new(geometry) })
            .map_err(BuildError::Shape),
    }
}

/// The packet as it lies on the table: no fold opened, the front up, the
/// middle of the packet at the origin, the sheet's `+y` toward the nose.
fn flat_shape(packet: &Packet) -> Shape {
    let corners = packet.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
    let (min, max) = corners
        .fold((DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)), |(min, max), p| (min.min(p), max.max(p)));
    let middle = if min.x <= max.x { (min + max) / 2.0 } else { DVec2::ZERO };
    Shape {
        hinges: Vec::new(),
        bends: Vec::new(),
        orientation: Orientation {
            axis: LineSpec::Free { point: middle, direction: Angle::from_degrees(90.0) },
            up: Up::TowardViewer,
        },
    }
}

impl Plane {
    pub fn new(origin: Origin) -> Self {
        Plane::with_program(Start::Gallery(origin), origin.program())
    }

    /// The plane of a fold program file called `name` whose text is `text`.
    /// A text that is no fold program gives a blank sheet that says why.
    pub fn from_file(name: String, text: &str) -> Self {
        match parse_program(text) {
            Ok(program) => Plane::with_program(Start::File { name }, program),
            Err(error) => {
                Plane::with_program(Start::Unreadable { name, why: error.to_string() }, Origin::BlankSheet.program())
            }
        }
    }

    fn with_program(start: Start, program: FoldProgram) -> Self {
        Plane { start, derived: Derived::of(&program), start_program: program.clone(), program }
    }

    pub fn source(&self) -> Source<'_> {
        Source { start: &self.start, changed: self.program != self.start_program }
    }

    /// Which parts of the program differ from the one the plane started with.
    pub fn changes(&self) -> Changes {
        let (now, start) = (&self.program, &self.start_program);
        Changes {
            paper: now.paper != start.paper,
            folds: now.steps != start.steps || now.mirror != start.mirror,
            shape: now.shape != start.shape,
        }
    }

    pub fn program(&self) -> &FoldProgram {
        &self.program
    }

    /// The program the plane started with.
    pub fn start_program(&self) -> &FoldProgram {
        &self.start_program
    }

    /// Replaces the program and derives what the change touches. A change
    /// of the shape alone, as every frame of a dragged slider is, keeps the
    /// folded packets and their flat pictures and shapes the plane anew;
    /// another sheet or other steps fold everything anew. The mirror line
    /// folds nothing.
    pub fn set_program(&mut self, program: FoldProgram) {
        if program.paper == self.program.paper && program.steps == self.program.steps {
            let Derived { packets, fold_failure, .. } = &self.derived;
            self.derived.shaped = shaped(packets, fold_failure.as_ref(), &program.shape);
        } else {
            self.derived = Derived::of(&program);
        }
        self.program = program;
    }

    /// Starts over from `origin`.
    pub fn reset(&mut self, origin: Origin) {
        *self = Plane::new(origin);
    }

    /// The packet after the steps that fold. If a step fails, the packet as
    /// it was before that step.
    pub fn packet(&self) -> &Packet {
        self.packet_after(self.folded_steps())
    }

    /// How many steps from the start fold without error.
    pub fn folded_steps(&self) -> usize {
        self.derived.packets.len() - 1
    }

    /// The packet after the first `steps` steps, at most [`Plane::folded_steps`].
    pub fn packet_after(&self, steps: usize) -> &Packet {
        &self.derived.packets[steps.min(self.folded_steps())]
    }

    /// [`Plane::packet_after`] as flat 3D panels, the front facing `+y`.
    /// Clone the `Arc` to hand it to the 3D view.
    pub fn flat_after(&self, steps: usize) -> Option<&Arc<PlaneGeometry>> {
        let steps = steps.min(self.folded_steps());
        let packet = &self.derived.packets[steps];
        self.derived.flats[steps].get_or_init(|| shape(packet, &flat_shape(packet)).ok().map(Arc::new)).as_ref()
    }

    /// The first step that cannot be folded, if any.
    pub fn fold_failure(&self) -> Option<&FoldFailure> {
        self.derived.fold_failure.as_ref()
    }

    /// [`Plane::packet`] as flat 3D panels, the front facing `+y`.
    pub fn flat(&self) -> Option<&Arc<PlaneGeometry>> {
        self.flat_after(self.folded_steps())
    }

    /// The shaped plane, or why there is none.
    pub fn flight_ready(&self) -> Result<&FlightReady, &BuildError> {
        self.derived.shaped.as_ref()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use paper_fold::{Direction, FlapChoice, PaperPoint, Step};

    use super::*;

    /// A program whose second step folds along a line through one point twice.
    pub(crate) fn broken_program() -> FoldProgram {
        let mut program = Origin::Preset(Preset::ClassicDart).program();
        let point = PaperPoint(DVec2::new(0.05, 0.05));
        program.steps.insert(
            1,
            Step::Fold { line: LineSpec::Through(point, point), direction: Direction::Valley, flaps: FlapChoice::All },
        );
        program
    }

    #[test]
    fn the_dart_is_flight_ready_and_lies_flat() {
        let plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        assert!(plane.fold_failure().is_none());
        assert!(plane.flight_ready().is_ok());
        let flat = plane.flat().expect("the packet lies flat");
        // Pressed flat, every panel faces up or down.
        for panel in flat.panels() {
            assert!(panel.normal().y.abs() > 0.999, "panel normal {}", panel.normal());
        }
    }

    #[test]
    fn a_blank_sheet_is_a_flat_rectangle_around_the_origin() {
        let plane = Plane::new(Origin::BlankSheet);
        let flat = plane.flat().expect("a sheet lies flat");
        let points: Vec<_> = flat.panels().iter().flat_map(|panel| panel.outline().to_vec()).collect();
        let max_x = points.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
        let min_x = points.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        assert!((max_x + min_x).abs() < 1e-9, "centred along the nose axis");
        assert!((max_x - min_x - Paper::A4_80.size.height).abs() < 1e-9, "the sheet's height runs to the nose");
    }

    #[test]
    fn a_broken_step_keeps_the_packet_before_it_and_blocks_flight() {
        let mut plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        plane.set_program(broken_program());
        let failure = plane.fold_failure().expect("step 1 fails");
        assert!(matches!(failure, FoldFailure::Step { step: 1, .. }));
        assert_eq!(plane.packet().step_count(), 1);
        assert!(matches!(plane.flight_ready(), Err(BuildError::Fold(_))));
        plane.reset(Origin::Preset(Preset::ClassicDart));
        assert!(plane.flight_ready().is_ok(), "derived values follow the program");
    }

    /// A change of the shape alone, as a dragged slider makes in every
    /// frame, folds nothing again: the flat picture of the packet is the
    /// one made before, and only the shaped plane is new. Other steps fold
    /// everything again.
    #[test]
    fn a_change_of_the_shape_alone_keeps_the_folded_packet() {
        let mut plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        let flat = Arc::clone(plane.flat().expect("the dart lies flat"));
        let shaped = Arc::clone(plane.flight_ready().expect("the dart flies").geometry());

        let mut reshaped = plane.program().clone();
        let hinge = reshaped.shape.hinges.first_mut().expect("the dart opens a fold");
        hinge.angle = Angle::from_degrees(hinge.angle.degrees() - 10.0);
        plane.set_program(reshaped.clone());
        assert!(Arc::ptr_eq(&flat, plane.flat().expect("still flat")), "the packet was not folded again");
        let now = plane.flight_ready().expect("the dart still flies").geometry();
        assert_ne!(*shaped, **now, "the plane has the new shape");
        assert_eq!(plane.program(), &reshaped);

        let mut shorter = reshaped;
        shorter.shape = Shape::default();
        shorter.steps.pop();
        plane.set_program(shorter);
        assert!(!Arc::ptr_eq(&flat, plane.flat().expect("still flat")), "other steps are folded anew");
    }

    #[test]
    fn every_step_can_be_shown_flat() {
        let plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        let steps = plane.program().steps.len();
        assert_eq!(plane.folded_steps(), steps);
        assert_eq!(plane.packet_after(0).step_count(), 0);
        let sheet = plane.flat_after(0).expect("the sheet lies flat").panels().len();
        let folded = plane.flat_after(steps).expect("the packet lies flat").panels().len();
        assert_eq!(sheet, 1);
        assert!(folded > sheet);
        assert_eq!(plane.flat_after(steps + 5).map(|flat| flat.panels().len()), Some(folded), "clamped to the end");
    }

    #[test]
    fn every_origin_has_its_own_id() {
        let ids: Vec<&str> = Origin::all().map(Origin::id).collect();
        assert!(ids.contains(&"classic_dart") && ids.contains(&"blank_sheet"));
        for origin in Origin::all() {
            assert_eq!(Origin::from_id(origin.id()), Some(origin));
        }
    }

    #[test]
    fn a_file_that_is_no_program_gives_a_blank_sheet_that_says_why() {
        let plane = Plane::from_file("bad.ron".to_owned(), "(paper: oops");
        let Start::Unreadable { name, why } = plane.source().start else { panic!("{:?}", plane.source()) };
        assert_eq!(name, "bad.ron");
        assert!(!why.is_empty());
        assert!(plane.program().steps.is_empty());

        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../paper-fold/presets/classic_dart.ron");
        let text = std::fs::read_to_string(path).expect("the preset file is in the repository");
        let plane = Plane::from_file("dart.ron".to_owned(), &text);
        assert_eq!(plane.source(), Source { start: &Start::File { name: "dart.ron".to_owned() }, changed: false });
        assert_eq!(plane.program(), &Preset::ClassicDart.program());
    }

    /// The source of a plane changes when its program changes: after an
    /// edit the plane is no longer "Classic dart", and the reason a file
    /// could not be read no longer describes it.
    #[test]
    fn the_source_follows_the_program() {
        let dart = Origin::Preset(Preset::ClassicDart);
        let mut plane = Plane::new(dart);
        assert_eq!(plane.source().unchanged_origin(), Some(dart));
        let mut program = plane.program().clone();
        program.steps.pop();
        plane.set_program(program);
        assert!(plane.source().changed);
        assert_eq!(plane.source().unchanged_origin(), None);
        plane.set_program(dart.program());
        assert_eq!(plane.source().unchanged_origin(), Some(dart), "undoing every change is no change");
    }

    #[test]
    fn the_changes_name_the_parts_that_differ() {
        let mut plane = Plane::new(Origin::Preset(Preset::ClassicDart));
        assert_eq!(plane.changes(), Changes::default());
        let mut program = plane.program().clone();
        assert!(!program.shape.hinges.is_empty(), "the dart sets its wings");
        program.shape.hinges.clear();
        plane.set_program(program.clone());
        assert_eq!(plane.changes(), Changes { shape: true, ..Changes::default() });
        program.steps.pop();
        plane.set_program(program);
        assert_eq!(plane.changes(), Changes { folds: true, shape: true, ..Changes::default() });
    }
}
