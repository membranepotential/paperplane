//! The command line of the native program.

use std::path::{Path, PathBuf};

use crate::core::Core;
use crate::plane::{Origin, Plane};
use crate::state::{App, Step};
use crate::ui::text;

/// What `paperplane --help` prints. The README repeats it; a test keeps the two equal.
pub const HELP: &str = "\
Usage: paperplane [options]

Options:
  --screenshot <file.png>  Render one frame without a window, save it as PNG, and exit.
  --step <step>            Open this step: fold, shape or throw. Default: fold.
  --plane <name>           Start with a built-in plane, such as blank-a4-sheet. Default: classic-dart.
  --program <file.ron>     Start with the fold program in this file.
  --planes                 List the names of the built-in planes and exit.
  --size <width>x<height>  Window size in points. Default: 1280x800.
  --scale <ratio>          Pixels per point of a screenshot, like a phone's pixel ratio. Default: 1.
  --touch                  Use the sizes for touch screens.
  --sheet                  Open the pull-up sheet of the narrow layout in a screenshot.
  --help                   Print this help and exit.
";

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Run(Options),
    Help,
    /// List the built-in planes.
    Planes,
}

/// The plane to start with. The last of `--plane` and `--program` wins.
#[derive(Debug, Clone, PartialEq)]
pub enum StartPlane {
    BuiltIn(Origin),
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub screenshot: Option<PathBuf>,
    pub step: Step,
    pub plane: StartPlane,
    /// Width and height in points.
    pub size: [f32; 2],
    pub scale: f32,
    pub touch: bool,
    pub sheet: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            screenshot: None,
            step: Step::Fold,
            plane: StartPlane::BuiltIn(Origin::Preset(paper_fold::Preset::ClassicDart)),
            size: [1280.0, 800.0],
            scale: 1.0,
            touch: false,
            sheet: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CliError {
    #[error("unknown option {0:?}")]
    Unknown(String),
    #[error("{0} needs a value")]
    MissingValue(&'static str),
    #[error("{option}: {value:?} is not {expected}")]
    BadValue { option: &'static str, value: String, expected: &'static str },
    #[error("cannot read {path}: {error}")]
    Unreadable { path: String, error: String },
}

/// The program as the options open it, and what is wrong with its plane.
#[derive(Debug)]
pub struct Started {
    pub core: Core,
    /// Why the plane cannot be read, folded or shaped. The interface shows
    /// it too; `--screenshot` prints it and fails.
    pub problem: Option<String>,
}

/// `paperplane --planes`: one built-in plane per line.
pub fn planes() -> String {
    Origin::all().map(|origin| format!("{}\t{}\n", origin.name(), text::origin_name(origin))).collect()
}

/// Reads the arguments after the program's name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, CliError> {
    let mut options = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = |option: &'static str| args.next().ok_or(CliError::MissingValue(option));
        match arg.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--planes" => return Ok(Command::Planes),
            "--program" => options.plane = StartPlane::File(PathBuf::from(value("--program")?)),
            "--screenshot" => options.screenshot = Some(PathBuf::from(value("--screenshot")?)),
            "--step" => {
                let name = value("--step")?;
                options.step = Step::from_name(&name).ok_or(CliError::BadValue {
                    option: "--step",
                    value: name,
                    expected: "fold, shape or throw",
                })?;
            }
            "--plane" => {
                let name = value("--plane")?;
                let origin = Origin::from_name(&name).ok_or(CliError::BadValue {
                    option: "--plane",
                    value: name,
                    expected: "a built-in plane (paperplane --planes lists them)",
                })?;
                options.plane = StartPlane::BuiltIn(origin);
            }
            "--size" => {
                let text = value("--size")?;
                let size =
                    text.split_once('x').and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?]));
                options.size = size.filter(|[w, h]| *w >= 1.0 && *h >= 1.0).ok_or(CliError::BadValue {
                    option: "--size",
                    value: text,
                    expected: "a size such as 390x844",
                })?;
            }
            "--scale" => {
                let text = value("--scale")?;
                options.scale =
                    text.parse::<f32>().ok().filter(|s| (0.5..=4.0).contains(s)).ok_or(CliError::BadValue {
                        option: "--scale",
                        value: text,
                        expected: "a ratio between 0.5 and 4",
                    })?;
            }
            "--touch" => options.touch = true,
            "--sheet" => options.sheet = true,
            _ => return Err(CliError::Unknown(arg)),
        }
    }
    Ok(Command::Run(options))
}

impl Options {
    /// The program in the state the options ask for. A plane that cannot
    /// be thrown opens in the Shape step instead of the Throw step.
    pub fn start(&self) -> Result<Started, CliError> {
        let plane = match &self.plane {
            StartPlane::BuiltIn(origin) => Plane::new(*origin),
            StartPlane::File(path) => read_program(path)?,
        };
        let mut app = App::with_plane(plane);
        if app.go_to(self.step).is_err() {
            let _ = app.go_to(Step::Shape);
        }
        let problem = text::plane_problem(&app.plane);
        let mut core = Core::new(app);
        core.set_sheet_open(self.sheet);
        Ok(Started { core, problem })
    }
}

fn read_program(path: &Path) -> Result<Plane, CliError> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| CliError::Unreadable { path: path.display().to_string(), error: error.to_string() })?;
    let name = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
    Ok(Plane::from_file(name, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn every_option_is_read() {
        let command = parse(args(
            "--screenshot a.png --step throw --plane blank-a4-sheet --size 390x844 --scale 3 --touch --sheet",
        ));
        let expected = Options {
            screenshot: Some("a.png".into()),
            step: Step::Throw,
            plane: StartPlane::BuiltIn(Origin::BlankSheet),
            size: [390.0, 844.0],
            scale: 3.0,
            touch: true,
            sheet: true,
        };
        assert_eq!(command, Ok(Command::Run(expected)));
        assert_eq!(parse(args("")), Ok(Command::Run(Options::default())));
        let Ok(Command::Run(options)) = parse(args("--plane classic-dart --program my.ron")) else { panic!() };
        assert_eq!(options.plane, StartPlane::File("my.ron".into()), "the last plane option wins");
        assert_eq!(parse(args("--planes")), Ok(Command::Planes));
    }

    #[test]
    fn a_program_that_does_not_fold_opens_in_the_shape_step_and_says_why() {
        let dir = std::env::temp_dir().join(format!("paperplane-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        let broken = dir.join("broken.ron");
        let program = crate::plane::tests::broken_program();
        std::fs::write(&broken, ron::to_string(&program).expect("a program writes as RON")).expect("written");
        let options = Options { step: Step::Throw, plane: StartPlane::File(broken.clone()), ..Options::default() };
        let started = options.start().expect("the file reads");
        assert_eq!(started.core.step(), Step::Shape);
        assert!(started.problem.expect("a problem").starts_with("Step 2 cannot be folded"));

        let garbage = dir.join("garbage.ron");
        std::fs::write(&garbage, "not a program").expect("written");
        let options = Options { plane: StartPlane::File(garbage), ..Options::default() };
        let problem = options.start().expect("the file reads").problem.expect("a problem");
        assert!(problem.starts_with("garbage.ron is not a fold program"), "{problem}");

        let missing = Options { plane: StartPlane::File(dir.join("missing.ron")), ..Options::default() };
        assert!(matches!(missing.start(), Err(CliError::Unreadable { .. })));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn mistakes_are_named() {
        assert_eq!(parse(args("--steps")), Err(CliError::Unknown("--steps".into())));
        assert_eq!(parse(args("--size")), Err(CliError::MissingValue("--size")));
        assert!(matches!(parse(args("--size 10by20")), Err(CliError::BadValue { option: "--size", .. })));
        assert!(matches!(parse(args("--step fly")), Err(CliError::BadValue { option: "--step", .. })));
    }

    /// The README lists the same options as `--help`.
    #[test]
    fn the_readme_shows_the_help_text() {
        let readme = include_str!("../README.md");
        assert!(readme.contains(HELP), "README.md must contain the output of --help verbatim:\n{HELP}");
    }
}
