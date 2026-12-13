//! What the command line asks for, as one typed value: either to fly a
//! plane (which plane, how to throw it, how its paper behaves, how long to
//! fly and which files to write) or to export the crease pattern of a
//! folded plane. `clap` checks the options and their combinations
//! ([`crate::args`]); a [`Request`] can then hold only what makes sense
//! together, so the flight code never meets a weighted plate's fold count on
//! a dart, a rigid plane that also bends, or a fixture whose crease pattern
//! is to be written.
//!
//! The numbers of the throw and the flight time are not checked here:
//! `paper-flight` checks them and says what is wrong.

use std::path::{Path, PathBuf};

use paper_flight::{PaperMode, ThrowParams};
use paper_fold::Preset;

/// One run of the tool: it flies a plane, or it writes a crease pattern.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Fly(FlightRequest),
    ExportFold(FoldExport),
}

/// Throw a plane and report the flight.
#[derive(Debug, Clone, PartialEq)]
pub struct FlightRequest {
    pub plane: PlaneSource,
    pub throw: ThrowParams,
    pub paper: Paper,
    /// The flight stops after this many seconds.
    pub max_time: f64,
    /// Write the trajectory to this CSV file.
    pub csv: Option<PathBuf>,
    /// Write the handling values and the flight report to this JSON file.
    pub report: Option<PathBuf>,
}

/// Fold a plane and write its crease pattern as a FOLD file, without
/// flying it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldExport {
    pub source: FoldSource,
    pub to: Destination,
}

/// Where the FOLD file goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Stdout,
    File(PathBuf),
}

/// Where the plane comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaneSource {
    /// A hand-made plane of `paper_fold::fixtures`. It has no crease
    /// pattern, so it cannot be exported.
    Fixture(Fixture),
    /// A plane that `paper-fold` folds from a fold program and shapes.
    Folded(FoldSource),
}

/// The fold program of a plane that has a crease pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoldSource {
    /// A plane that ships with the game.
    Preset(Preset),
    /// A fold program (a RON file).
    Program(PathBuf),
}

/// The hand-made planes of `paper_fold::fixtures`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fixture {
    FlatSheet,
    /// A 5 cm × 15 cm plate whose leading edge is folded over `folds` times.
    WeightedPlate {
        folds: u32,
    },
    Dart,
}

/// How the paper behaves in the air.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Paper {
    /// A paper of the throw screen, flown as the screen flies it
    /// (`paper_flight::PaperFlight::new`, D68, D73): stiff paper by
    /// default, bending paper with `--bending`. Both fold up where a part
    /// turns too far against its fold line. A plane whose bending cannot be
    /// worked out flies rigid and never folds up, as on the screen.
    /// `stiffness` is how stiff the paper is in times copy paper
    /// (`--stiffness`, the screen's slider "Stiffness").
    Screen { mode: PaperMode, stiffness: f64 },
    /// A rigid body that never folds up (`--stiff`).
    Rigid,
}

impl PlaneSource {
    /// The name in the first line of the output and in the report file: a
    /// program is named after its file.
    pub fn name(&self) -> String {
        match self {
            PlaneSource::Fixture(Fixture::FlatSheet) => "flat sheet".to_owned(),
            PlaneSource::Fixture(Fixture::WeightedPlate { folds }) => format!("weighted plate with {folds} folds"),
            PlaneSource::Fixture(Fixture::Dart) => "dart".to_owned(),
            PlaneSource::Folded(FoldSource::Preset(preset)) => preset.id().to_owned(),
            PlaneSource::Folded(FoldSource::Program(path)) => file_name(path),
        }
    }
}

/// The file name without its extension, or the whole path if it has none.
fn file_name(path: &Path) -> String {
    path.file_stem().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}
