//! Why a run failed. `main` prints the message after `error: ` and ends with
//! the exit code 1. Each message says what was wrong and, where the tool can
//! do something else, which option does it.

use std::fmt;
use std::io;
use std::path::PathBuf;

use paper_flight::{ModelError, SimulationError};
use paper_fold::{FoldFailure, ParseError, ShapeError};

#[derive(Debug)]
pub enum Error {
    /// The fold program of `--program` gives no plane.
    Program { path: PathBuf, problem: Box<ProgramProblem> },
    /// `paper-flight` cannot fly the folded shape.
    Model(ModelError),
    /// The throw or the flight time is out of range.
    Flight(SimulationError),
    /// A file of `--csv` or `--report` cannot be written.
    Write { path: PathBuf, error: io::Error },
}

/// What went wrong with a fold program, in the order the tool reads it.
#[derive(Debug)]
pub enum ProgramProblem {
    Read(io::Error),
    Parse(ParseError),
    Fold(FoldFailure),
    Shape(ShapeError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Program { path, problem } => write!(f, "{}: {problem}", path.display()),
            Error::Model(error) => write!(f, "{error}"),
            Error::Flight(error) => write!(f, "{error}"),
            Error::Write { path, error } => write!(f, "cannot write {}: {error}", path.display()),
        }
    }
}

impl fmt::Display for ProgramProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProgramProblem::Read(error) => write!(f, "cannot read the file: {error}"),
            ProgramProblem::Parse(error) => write!(f, "{error}"),
            ProgramProblem::Fold(error) => write!(f, "{error}"),
            ProgramProblem::Shape(error) => write!(f, "{error}"),
        }
    }
}
