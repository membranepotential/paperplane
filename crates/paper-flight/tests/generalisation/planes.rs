//! The planes of the corpus: one fold program per plane in `planes/`.
//! None of them was in view when a constant of the flight model, a trim or
//! a test band was chosen (`docs/flight/corpus.md`, "Held out").

use paper_fold::{FoldProgram, Preset, parse_program};
use paper_geom::Angle;

use crate::expectation::Work;

/// Where a plane comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Folded after a published sequence. `place` is the chapter, pages and
    /// steps.
    Published { work: Work, place: &'static str },
    /// A construction of our own: a preset with one change.
    Construction { of: Preset, family: Family },
}

/// What a construction changes on its preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// The nose folded back once more.
    NoseFolded,
    /// The angle of the wings against level.
    Dihedral,
    /// The wing fold moved: wider or narrower wings.
    WingFold,
    /// The rear bottom corner of the keel pushed in (request 132).
    KeelCorner,
}

macro_rules! planes {
    ($($plane:ident => $file:literal,)*) => {
        /// A plane of the corpus.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Plane {
            $($plane,)*
        }

        impl Plane {
            pub const ALL: &[Plane] = &[$(Plane::$plane,)*];

            /// The name of the program file in `planes/`, without `.ron`.
            pub fn file(self) -> &'static str {
                match self {
                    $(Plane::$plane => $file,)*
                }
            }

            /// The text of the program file.
            pub fn text(self) -> &'static str {
                match self {
                    $(Plane::$plane => include_str!(concat!("planes/", $file, ".ron")),)*
                }
            }
        }
    };
}

planes! {
    VeryEasy => "very_easy",
    Javelin => "javelin",
    FlyingLeaf => "flying_leaf",
    Icarus => "icarus",
    DartNoseFolded20 => "dart_nose_folded_20",
    DartNoseFolded40 => "dart_nose_folded_40",
    DartAnhedral10 => "dart_anhedral_10",
    DartDihedral10 => "dart_dihedral_10",
    DartDihedral20 => "dart_dihedral_20",
    DartWingWide => "dart_wing_wide",
    DartWingNarrow => "dart_wing_narrow",
    DartKeelCorner10 => "dart_keel_corner_10",
    DartKeelCorner20 => "dart_keel_corner_20",
    DartKeelCorner30 => "dart_keel_corner_30",
}

/// The largest rise of the trim rule, metres (`docs/flight/corpus.md`,
/// "The trim rule").
pub const LARGEST_RISE: f64 = 0.004;

/// The rises that the trim rule tries, from none to the largest, metres:
/// steps of 0.5 mm.
pub fn rises() -> impl Iterator<Item = f64> {
    (0..=8).map(|step| f64::from(step) * 0.0005)
}

impl Plane {
    pub fn origin(self) -> Origin {
        let dart = |family| Origin::Construction { of: Preset::ClassicDart, family };
        let collins = |place| Origin::Published { work: Work::Collins, place };
        match self {
            Plane::VeryEasy => collins("chapter 4, \"Very Easy\", steps 1 to 14"),
            Plane::Javelin => collins("chapter 4, \"Javelin\", steps 1 to 12"),
            Plane::FlyingLeaf => {
                Origin::Published { work: Work::Ita, place: "chapter \"The Flying Leaf\", pictures 1 to 10" }
            }
            Plane::Icarus => {
                Origin::Published { work: Work::TodaDewar, place: "\"Icarus\", printed pages 44 and 45, steps 1 to 11" }
            }
            Plane::DartNoseFolded20 | Plane::DartNoseFolded40 => dart(Family::NoseFolded),
            Plane::DartAnhedral10 | Plane::DartDihedral10 | Plane::DartDihedral20 => dart(Family::Dihedral),
            Plane::DartWingWide | Plane::DartWingNarrow => dart(Family::WingFold),
            Plane::DartKeelCorner10 | Plane::DartKeelCorner20 | Plane::DartKeelCorner30 => dart(Family::KeelCorner),
        }
    }

    /// The fold program. Panics if the file is no fold program: the fold
    /// test says which.
    pub fn program(self) -> FoldProgram {
        parse_program(self.text()).unwrap_or_else(|error| panic!("{}: {error}", self.file()))
    }

    /// By how many layers of paper one half of the folded plane may lie
    /// beside the mirror image of the other. On the Javelin the folded
    /// bands of the two sides cross at the nose, the right one over the
    /// left one, so the layers of the two halves are not stacked alike.
    pub fn crossing_layers(self) -> u8 {
        match self {
            Plane::Javelin => 3,
            _ => 0,
        }
    }

    /// For a plane with an elevator that the trim rule sets: how far the
    /// rear corner of each wing tip lies from its bend line, metres. The
    /// two bends of such a program are that elevator, at 0° in the file.
    /// The constructions have none: they keep the bends of their preset.
    pub fn elevator_lever(self) -> Option<f64> {
        match self {
            Plane::VeryEasy => Some(0.02258),
            Plane::Javelin => Some(0.02111),
            Plane::FlyingLeaf => Some(0.01947),
            Plane::Icarus => Some(0.01871),
            _ => None,
        }
    }

    /// The program with its elevator bent up so far that the rear corners
    /// of the wing tips rise by `rise` metres. `None` for a plane without
    /// such an elevator.
    pub fn with_elevator(self, rise: f64) -> Option<FoldProgram> {
        let lever = self.elevator_lever()?;
        let mut program = self.program();
        for bend in &mut program.shape.bends {
            bend.angle = Angle::from_radians((rise / lever).asin());
        }
        Some(program)
    }
}
