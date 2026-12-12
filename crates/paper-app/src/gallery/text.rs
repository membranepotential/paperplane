//! Text of the plane gallery (D18 "Words"). The names, kinds and one-line
//! descriptions of the planes are shared with the top bar and the command
//! line, so they come from `ui::text`, which reads them from `paper-fold`.
//!
//! What is known about each preset's design ([`about`]) is not in the API
//! of `paper-fold`: it comes from the head comment of the preset's file in
//! `crates/paper-fold/presets/` and from the research notes
//! `docs/research/01-records.md` and `08-planes-and-throws.md`. A test
//! checks that each address shown here still stands in the preset's file.

use paper_fold::{
    Asymmetry, Direction, FoldFailure, PlaneKind, Preset, ReverseWay, SheetSize, Step as FoldStep, Symmetry,
};

use super::{Look, Viewpoint};
use crate::ui::number::shown_number;
use crate::ui::widgets::Unit;

pub const TITLE: &str = "Choose a plane";
pub const INVITE: &str = "Open a plane to look at it closely, fold it step by step, or throw it.";
pub const START_FRESH: &str = "Start from a blank sheet";

/// The shelf of saved planes (docs/interface/saving.md, "Words").
pub const MY_PLANES: &str = "My planes";
pub const SHELF_EMPTY: &str = "Planes you save show here. Fold a plane, then choose Save in the menu.";
/// The line under a saved plane's name on its page.
pub const SAVED_DESCRIPTION: &str = "One of your planes.";
pub const DUPLICATE: &str = "Duplicate";
pub const DELETE: &str = "Delete";
pub const KEEP_IT: &str = "Keep it";
pub use crate::storage::text::{OPEN_FILE, RENAME, SAVE_TO_FILE, delete_question};

/// The quiet heading over the planes of one kind.
pub fn kind_heading(kind: PlaneKind) -> &'static str {
    match kind {
        PlaneKind::Dart => "Darts",
        PlaneKind::Glider => "Gliders",
    }
}

/// The small line on a card under the name: the kind and two facts, such
/// as "Dart · 7 folds · 5.0 g".
pub fn card_facts(kind: Option<&str>, folds: usize, mass_kg: f64) -> String {
    let folds = match folds {
        0 => "No folds".to_owned(),
        1 => "1 fold".to_owned(),
        n => format!("{n} folds"),
    };
    let mass = Unit::Grams.format(mass_kg * 1000.0);
    match kind {
        Some(kind) => format!("{kind} · {folds} · {mass}"),
        None => format!("{folds} · {mass}"),
    }
}

/// What a card says instead of its facts when the plane does not build.
pub fn card_problem(kind: Option<&str>, problem: Problem) -> String {
    let problem = match problem {
        Problem::Fold => "does not fold",
        Problem::Shape => "does not shape",
    };
    match kind {
        Some(kind) => format!("{kind} · {problem}"),
        None => problem.to_owned(),
    }
}

/// Which part of building a plane fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Fold,
    Shape,
}

// The page of one plane.

pub const BACK: &str = "Back";
/// The page's main action (D86); the question before it replaces a plane
/// with unsaved changes answers with "Open" (`ui::text::OPEN`).
pub use crate::ui::text::{OPEN_PLANE, QUIT};
pub const FOLD_IT: &str = "Fold it step by step";
pub const THROW_IT: &str = "Throw it";
pub const TURN_HINT: &str = "Drag to turn, scroll or pinch to zoom.";
pub const FACTS: &str = "Facts";
pub const PAPER: &str = "Paper";
pub const MASS: &str = "Mass";
pub const SPAN: &str = "Span";
pub const LENGTH: &str = "Length";
pub const STEPS: &str = "Steps";
pub const NOT_SHAPED: &str = "not shaped";
pub const SYMMETRIC: &str = "Symmetric";

/// Whether the plane is folded the same on both sides of its mirror line,
/// and if not, the first step that breaks it, counted from 1.
pub fn symmetry(symmetry: &Result<Symmetry, FoldFailure>) -> String {
    match symmetry {
        Ok(Symmetry { broken: None, .. }) => "yes".to_owned(),
        Ok(Symmetry { broken: Some(Asymmetry::Step { step }), .. }) => {
            format!("no: step {} has no partner", step + 1)
        }
        Ok(Symmetry { broken: Some(Asymmetry::Hinges { step, partner }), .. }) => {
            format!("no: steps {} and {} open unequally", step + 1, partner + 1)
        }
        Ok(Symmetry { broken: Some(Asymmetry::Bend { bend }), .. }) => {
            format!("no: bend {} has no partner", bend + 1)
        }
        Err(_) => "does not fold".to_owned(),
    }
}
pub const ABOUT: &str = "About the design";
pub const DESIGNER: &str = "Designer";
pub const RECORD: &str = "Record";
pub const INSTRUCTIONS: &str = "Folding instructions";
pub const UNCERTAIN: &str = "Uncertain";
pub const NO_NOTES: &str = "There are no notes on this plane's design yet.";
pub const OWN_PLANE: &str = "A sheet with no folds yet: fold your own plane from it.";
pub const FOLD_STEPS: &str = "Fold steps";
pub const PREVIOUS: &str = "Previous step";
pub const NEXT: &str = "Next step";
pub const CREASES: &str = "Creases so far";
pub const SHOWS_FLAT: &str = "This plane does not shape, so every view shows the flat packet.";

/// What a view of the plane is called, on its button and in the contact sheet.
pub fn look(look: Look) -> &'static str {
    match look {
        Look::Shaped(Viewpoint::ThreeQuarter) => "From behind, above",
        Look::Shaped(Viewpoint::Above) => "From above",
        Look::Shaped(Viewpoint::Side) => "From the side",
        Look::Shaped(Viewpoint::Front) => "From the front",
        Look::Shaped(Viewpoint::Behind) => "From behind",
        Look::Flat => "Flat packet",
    }
}

/// The same in one word, for the row of views below the large picture
/// where there is no room for a picture of each.
pub fn look_short(look: Look) -> &'static str {
    match look {
        Look::Shaped(Viewpoint::ThreeQuarter) => "Behind, above",
        Look::Shaped(Viewpoint::Above) => "Above",
        Look::Shaped(Viewpoint::Side) => "Side",
        Look::Shaped(Viewpoint::Front) => "Front",
        Look::Shaped(Viewpoint::Behind) => "Behind",
        Look::Flat => "Flat",
    }
}

/// The accessible names of the large picture and of the picture of a fold step.
pub const LARGE_PICTURE: &str = "Picture of the plane";
pub const STEP_PICTURE: &str = "The paper after this step";

/// The sheet, such as "A4, 80 g/m²".
pub fn paper(size: SheetSize, gsm: f64) -> String {
    let size = if size == SheetSize::A4 {
        "A4".to_owned()
    } else if size == SheetSize::LETTER {
        "US Letter".to_owned()
    } else {
        format!("{} × {}", centimetres(size.width), centimetres(size.height))
    };
    format!("{size}, {}", Unit::GramsPerSquareMetre.format(gsm))
}

/// A length in centimetres with one decimal, such as "11.1 cm".
pub fn centimetres(metres: f64) -> String {
    format!("{} cm", shown_number(metres * 100.0, 1))
}

/// How many steps a program has, such as "8: 7 folds, 1 crease".
pub fn steps(folds: usize, creases: usize) -> String {
    let plural = |n: usize, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
    match creases {
        0 => plural(folds, "fold", "folds"),
        _ => format!("{}, {}", plural(folds, "fold", "folds"), plural(creases, "crease", "creases")),
    }
}

/// Where the walk through the fold steps stands.
pub fn step_caption(shown: usize, total: usize, step: Option<&FoldStep>) -> String {
    match (shown, step) {
        (0, _) | (_, None) => format!("The unfolded sheet, before step 1 of {total}"),
        (n, Some(step)) => format!("Step {n} of {total}: {}", step_kind(step)),
    }
}

/// The kind of a fold step in words.
pub fn step_kind(step: &FoldStep) -> &'static str {
    match step {
        FoldStep::Crease(_) => "crease (fold and unfold again)",
        FoldStep::Fold { direction: Direction::Valley, .. } => "valley fold",
        FoldStep::Fold { direction: Direction::Mountain, .. } => "mountain fold",
        FoldStep::Tuck { direction: Direction::Valley, .. } => "valley tuck",
        FoldStep::Tuck { direction: Direction::Mountain, .. } => "mountain tuck",
        FoldStep::Reverse { way: ReverseWay::Inside, .. } => "inside reverse fold",
        FoldStep::Reverse { way: ReverseWay::Outside, .. } => "outside reverse fold",
    }
}

/// Where a step that does not fold stops the walk.
pub fn step_fails(step: usize) -> String {
    format!("Step {} does not fold, so the walk ends before it.", step + 1)
}

/// What is known about the design of a preset, from its file and the
/// research notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct About {
    pub designer: Option<&'static str>,
    /// A record set with the plane, with its year.
    pub record: Option<&'static str>,
    pub sources: &'static [Source],
    /// What the preset's file states as uncertain, or as our own reading
    /// of the source.
    pub uncertain: &'static str,
}

/// Folding instructions: their title and their address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub title: &'static str,
    pub address: &'static str,
}

/// What is known about the design of `preset`. `None` for a preset added
/// to `paper-fold` after this was written: the page then says so.
pub fn about(preset: Preset) -> Option<About> {
    Some(match preset {
        Preset::ClassicDart => About {
            designer: None,
            record: None,
            sources: &[Source { title: "Fold'N Fly, “Basic Dart”", address: "https://www.foldnfly.com/1.html" }],
            uncertain: "Step 5 of the source says to fold the wings down to the bottom edge of the body; \
                we lay each wing's slanted edge on the centre fold, so the wing fold runs through the nose. \
                The source's numbers are for a Letter sheet; this plane is folded from A4.",
        },
        Preset::NakamuraLock => About {
            designer: None,
            record: None,
            sources: &[
                Source {
                    title: "Exploratorium, “Paper Airplanes”, for the order of the steps",
                    address: "https://annex.exploratorium.edu/exploring/paper/airplanes.html",
                },
                Source {
                    title: "CSIRO Double Helix, “Nakamura lock plane”, for the A4 distances",
                    address: "https://blog.doublehelix.csiro.au/nakamura-lock-plane/",
                },
            ],
            uncertain: "The tip mark is “about” 3 cm in CSIRO's text; the Exploratorium marks it at \
                about 2.5 cm. The wing fold is not given as a line: we fold it 23 mm from the centre fold at \
                the nose and 50 mm at the tail, our reading of the Exploratorium's step picture; CSIRO says \
                “about two centimetres”. The lock fold lies 7.7 mm below the point where the corners meet. \
                The dihedral and the size of the up-bend at the rear corners are our choice.",
        },
        Preset::TheStable => About {
            designer: None,
            record: None,
            sources: &[Source { title: "Fold'N Fly, “The Stable”", address: "https://www.foldnfly.com/2.html" }],
            uncertain: "The corners meet “about 1 inch” above the point. The wing fold is not given as a \
                number: Fold'N Fly's template draws it parallel to the centre fold, 41.6 mm from it by our \
                measure. The lock fold lies 5.5 mm below the point where the corners meet. The dihedral and \
                the size of the up-bend at the rear corners are our choice.",
        },
        Preset::TheBasic => About {
            designer: None,
            record: None,
            sources: &[Source { title: "Fold'N Fly, “The Basic”", address: "https://www.foldnfly.com/0.html" }],
            uncertain: "The wing step folds “the edges” down to the bottom of the body. We read them as \
                the long outer edges, so the wing folds lie parallel to the centre fold. The dihedral is our choice.",
        },
        Preset::HeavyNosed => About {
            designer: None,
            record: None,
            sources: &[Source {
                title: "Fold'N Fly, “Heavy-Nosed Plane”", address: "https://www.foldnfly.com/7.html"
            }],
            uncertain: "The point sticks out “about 5.5 cm” in step 6. The wing fold is not given as a \
                number, and Fold'N Fly's template draws it at a slant. We fold it 34 mm from the centre fold \
                at the nose and 44 mm at the tail, so that the plane has about the span, length and wing area \
                Fold'N Fly lists for Letter. The dihedral and the size of the up-bend at the rear corners \
                are our choice.",
        },
        Preset::TheChamp => About {
            designer: Some("Ken Blackburn"),
            record: Some(
                "Blackburn flew 27.6 s in 1998, the time-aloft record then. \
                 Whether with this plane is not certain.",
            ),
            sources: &[
                Source {
                    title: "10PaperAirplanes, “The Champ” (Wayback Machine copy)",
                    address: "https://web.archive.org/web/2012/http://www.10paperairplanes.com/how-to-make-paper-airplanes/08-the-champ.html",
                },
                Source {
                    title: "Blackburn's own page, for the paper and the trim (Wayback Machine copy)",
                    address: "https://web.archive.org/web/2012/http://www.paperplane.org/paero.htm",
                },
            ],
            uncertain: "The first step is our reading of the words and the small step pictures. The roll \
                folds are “about 1/2 inch”, the wing folds “about 1 inch”. Blackburn's record plane has wing \
                tip fins, which the Champ lacks. The sizes of dihedral and elevator are our choice, after \
                Blackburn's page and the source's trim advice.",
        },
        Preset::Suzanne => About {
            designer: Some("John Collins"),
            record: Some("Distance record of 2012: 69.14 m, thrown by Joe Ayoob."),
            sources: &[Source {
                title: "Make, “World's Best Paper Airplane”",
                address: "https://makezine.com/projects/worlds-best-paper-airplane/",
            }],
            uncertain: "The source sets the end of the wing fold by eye; 72.5 % of the way to the outer \
                corner is our reading of the step picture (70 to 75 %). The original is taped; ours is not. \
                Collins sets 165° between the wings at the nose and 155° at mid-wing; we use 160° throughout.",
        },
        Preset::FrontFour => About {
            designer: None,
            record: None,
            sources: &[Source {
                title: "Maker Camp 2015, week 5 handout “Paper Airplanes”",
                address: "https://makercamp.com/wp-content/uploads/2015/07/W5D1.pdf",
            }],
            uncertain: "The handout names no designer; it thanks John Collins for inspiration. It names no \
                paper weight; we use 80 g/m². The wing and tip folds are \
                measured with a thumb and a finger: 20 mm and 16 mm here. The winglets stand upright, our \
                reading of the last pictures.",
        },
        Preset::ZeroFighter => About {
            designer: Some("Takuo Toda"),
            record: Some(
                "Toda flew 29.2 s in 2010, the time-aloft record then. \
                 The book names this plane as the one of the record.",
            ),
            sources: &[Source {
                title: "Takuo Toda and Andrew Dewar, “Out of This World Paper Airplanes Kit” (Tuttle, 2018), \
                    “The Zero Fighter”: a book, no page on the web",
                address: "ISBN 978-0-8048-4637-0",
            }],
            uncertain: "The book gives no numbers. Two lengths are read from its pictures: the line across the \
                nose 12 mm above the tip (±1 mm), and the rudder's line, which meets the keel 12 mm below the \
                tail (±2 mm). The second step of the nose lock is our reading: a tuck of the diamond's top flap. \
                The paper weight, 80 g/m², and the up-bend at the rear of the wings, 2°, are our choice.",
        },
        #[allow(unreachable_patterns, reason = "a preset added to paper-fold later has no notes yet")]
        _ => return None,
    })
}
