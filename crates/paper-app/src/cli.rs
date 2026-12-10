//! The command line of the native program.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::core::Core;
use crate::journal::event::Screen;
use crate::journal::feed::{OpeningPlane, Start};
use crate::journal::read::Moment;
use crate::journal::{Mode, Opening};
use crate::plane::Origin;
use crate::state::{KeepWork, Step};
use crate::ui::text;

/// What `paperplane --help` prints. The README repeats it; a test keeps the two equal.
pub const HELP: &str = "\
Usage: paperplane [options]

Without --step, --plane and --program the plane gallery opens.

Options:
  --screenshot <file.png>  Render one frame without a window, save it as PNG, and exit.
  --step <step>            Open this step: fold, shape or throw. Default: fold.
  --plane <name>           Start with a built-in plane, such as blank_sheet. Default: classic_dart.
  --program <file.ron>     Start with the fold program in this file.
  --planes                 List the names of the built-in planes and exit.
  --size <width>x<height>  Window size in points, each side from 1 to 8192. Default: 1280x800.
  --scale <ratio>          Pixels per point of a screenshot, like a phone's pixel ratio. Default: 1.
  --touch                  Use the sizes for touch screens from the start.
  --sheet                  Open the sheet of the narrow layout in a screenshot.
  --frame-causes           Print for each frame the window draws who asked for it.
  --journal <mode>         Keep a session log: off, events or full. Default: full, or what
                           the variable PAPERPLANE_JOURNAL says.
  --help                   Print this help and exit.

Reading a session log (<session> is `latest`, a session's folder, or a file the browser saved):
  --journal-summary <session>
                           Print the session as a numbered timeline and exit.
  --journal-pictures <session> --out <folder> --at <moment> [--at <moment> ...]
                           Replay the session and save a picture of each moment: `throws`
                           (the end of every throw), a frame number, or a time of day
                           such as 14:30 or 14:30:12. Where the replay leaves the recorded
                           session, it says so, names later pictures *-unreliable.png,
                           stops and fails; with --even-if-diverged it replays on.
";

/// The longest side of a window, in points, and of a screenshot, in pixels.
pub const MAX_SIDE: f32 = 8192.0;
/// The most pixels a screenshot may have: 4096 by 4096. The renderer keeps
/// several targets of that size, some with four samples per pixel.
pub const MAX_SCREENSHOT_PIXELS: f32 = 4096.0 * 4096.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Run(Options),
    Help,
    /// List the built-in planes.
    Planes,
    /// Print a session log as a timeline.
    JournalSummary(SessionArg),
    /// Replay a session log and save pictures of moments of it.
    JournalPictures {
        session: SessionArg,
        out: PathBuf,
        at: Vec<Moment>,
        /// `--even-if-diverged`: replay on where the replay leaves the
        /// recorded session.
        go_on: bool,
    },
}

/// A session log named on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionArg {
    /// The newest session in the sessions folder.
    Latest,
    /// A session's folder, or the file the browser saved.
    Path(PathBuf),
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
    /// `None` opens the Fold step, or the gallery if no plane is named either.
    pub step: Option<Step>,
    /// `None` is the Classic dart.
    pub plane: Option<StartPlane>,
    /// Width and height in points.
    pub size: [f32; 2],
    pub scale: f32,
    pub touch: bool,
    pub sheet: bool,
    /// Print for each frame the window draws who asked for it.
    pub frame_causes: bool,
    /// `--journal`: `None` leaves the choice to the variable and the default.
    pub journal: Option<Mode>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            screenshot: None,
            step: None,
            plane: None,
            size: [1280.0, 800.0],
            scale: 1.0,
            touch: false,
            sheet: false,
            frame_causes: false,
            journal: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CliError {
    #[error("unknown option {0:?}")]
    Unknown(String),
    #[error("the argument {0:?} is not text")]
    NotText(OsString),
    #[error("{0} needs a value")]
    MissingValue(&'static str),
    #[error("{option}: {value:?} is not {expected}")]
    BadValue { option: &'static str, value: String, expected: &'static str },
    #[error(
        "a screenshot of {width} by {height} pixels is too large: \
         at most 8192 pixels a side and 4096 by 4096 pixels in all"
    )]
    ScreenshotTooLarge { width: u32, height: u32 },
    #[error("cannot read {path}: {error}")]
    Unreadable { path: String, error: String },
}

/// The program as the options open it, and what is wrong with its plane.
#[derive(Debug)]
pub struct Started {
    /// How it started, for the session journal.
    pub opening: Opening,
    pub core: Core,
    /// Why the plane cannot be read, folded or shaped. The interface shows
    /// it too; `--screenshot` prints it and fails.
    pub problem: Option<String>,
}

impl Started {
    /// The program as `opening` starts it. An opening the command line
    /// made always names a plane and a step that exist.
    pub fn new(opening: Opening) -> Started {
        let core = opening.core().expect("the command line names only planes and steps that exist");
        let app = core.app();
        let problem = text::plane_problem(&app.plane, |step| app.fold.row_of_step(step));
        Started { opening, core, problem }
    }
}

/// `paperplane --planes`: one built-in plane per line.
pub fn planes() -> String {
    Origin::all().map(|origin| format!("{}\t{}\n", origin.id(), text::origin_name(origin))).collect()
}

/// Reads the arguments after the program's name, as `std::env::args_os`
/// gives them. A file name need not be text; everything else must be.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, CliError> {
    let mut options = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let arg = arg.into_string().map_err(CliError::NotText)?;
        let mut path = |option: &'static str| args.next().map(PathBuf::from).ok_or(CliError::MissingValue(option));
        match arg.as_str() {
            "--program" => {
                options.plane = Some(StartPlane::File(path("--program")?));
                continue;
            }
            "--screenshot" => {
                options.screenshot = Some(path("--screenshot")?);
                continue;
            }
            "--journal-summary" => return Ok(Command::JournalSummary(session_arg(path("--journal-summary")?))),
            "--journal-pictures" => {
                let session = session_arg(path("--journal-pictures")?);
                return journal_pictures(session, args);
            }
            _ => {}
        }
        let mut value = |option: &'static str| {
            args.next().ok_or(CliError::MissingValue(option))?.into_string().map_err(CliError::NotText)
        };
        match arg.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--planes" => return Ok(Command::Planes),
            "--journal" => {
                let name = value("--journal")?;
                options.journal = Some(Mode::parse(&name).map_err(|_| CliError::BadValue {
                    option: "--journal",
                    value: name,
                    expected: "off, events or full",
                })?);
            }
            "--step" => {
                let name = value("--step")?;
                options.step = Some(Step::from_name(&name).ok_or(CliError::BadValue {
                    option: "--step",
                    value: name,
                    expected: "fold, shape or throw",
                })?);
            }
            "--plane" => {
                let name = value("--plane")?;
                // `classic-dart` works as well as the id `classic_dart`.
                let origin = Origin::from_id(&name.replace('-', "_")).ok_or(CliError::BadValue {
                    option: "--plane",
                    value: name,
                    expected: "a built-in plane (paperplane --planes lists them)",
                })?;
                options.plane = Some(StartPlane::BuiltIn(origin));
            }
            "--size" => {
                let text = value("--size")?;
                let size =
                    text.split_once('x').and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?]));
                // A range check also refuses infinity and NaN.
                let side = 1.0..=MAX_SIDE;
                options.size =
                    size.filter(|[w, h]| side.contains(w) && side.contains(h)).ok_or(CliError::BadValue {
                        option: "--size",
                        value: text,
                        expected: "a size such as 390x844, each side from 1 to 8192",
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
            "--frame-causes" => options.frame_causes = true,
            _ => return Err(CliError::Unknown(arg)),
        }
    }
    if options.screenshot.is_some() {
        let [width, height] = options.size.map(|side| side * options.scale);
        if width > MAX_SIDE || height > MAX_SIDE || width * height > MAX_SCREENSHOT_PIXELS {
            return Err(CliError::ScreenshotTooLarge { width: width.round() as u32, height: height.round() as u32 });
        }
    }
    Ok(Command::Run(options))
}

/// `latest`, or a path.
fn session_arg(path: PathBuf) -> SessionArg {
    if path.as_os_str() == "latest" { SessionArg::Latest } else { SessionArg::Path(path) }
}

/// The rest of `--journal-pictures <session>`: `--out <folder>` once and
/// `--at <moment>` at least once.
fn journal_pictures(session: SessionArg, args: impl Iterator<Item = OsString>) -> Result<Command, CliError> {
    let (mut out, mut at, mut go_on) = (None, Vec::new(), false);
    let mut args = args;
    while let Some(arg) = args.next() {
        let arg = arg.into_string().map_err(CliError::NotText)?;
        match arg.as_str() {
            "--out" => out = Some(PathBuf::from(args.next().ok_or(CliError::MissingValue("--out"))?)),
            "--even-if-diverged" => go_on = true,
            "--at" => {
                let text =
                    args.next().ok_or(CliError::MissingValue("--at"))?.into_string().map_err(CliError::NotText)?;
                at.push(Moment::parse(&text).ok_or(CliError::BadValue {
                    option: "--at",
                    value: text,
                    expected: "throws, a frame number, or a time of day such as 14:30 or 14:30:12",
                })?);
            }
            _ => return Err(CliError::Unknown(arg)),
        }
    }
    let out = out.ok_or(CliError::MissingValue("--out"))?;
    if at.is_empty() {
        return Err(CliError::MissingValue("--at"));
    }
    Ok(Command::JournalPictures { session, out, at, go_on })
}

impl Options {
    /// Whether the program starts as the player left it: with the plane in
    /// work as it was kept, which it keeps from then on (D52). Not after a
    /// start that names a step or a plane, which is for a look or a test.
    pub fn keep_work(&self) -> KeepWork {
        if self.step.is_none() && self.plane.is_none() { KeepWork::Restore } else { KeepWork::Never }
    }

    /// How the options start the program: the plane gallery, or a step if
    /// the options name a step or a plane. A plane that cannot be thrown
    /// opens in the Shape step instead of the Throw step. Without a session
    /// log; the caller sets it.
    pub fn opening(&self) -> Result<Opening, CliError> {
        let start = if self.keep_work() == KeepWork::Restore {
            Start::Gallery
        } else {
            let plane = match &self.plane {
                Some(StartPlane::BuiltIn(origin)) => OpeningPlane::Gallery { id: origin.id().to_owned() },
                Some(StartPlane::File(path)) => {
                    let (name, text) = read_program(path)?;
                    OpeningPlane::File { name, text }
                }
                None => OpeningPlane::Gallery { id: Origin::Preset(paper_fold::Preset::ClassicDart).id().to_owned() },
            };
            Start::Plane { plane, step: Screen::of(Some(self.step.unwrap_or(Step::Fold))) }
        };
        Ok(Opening { start, sheet_open: self.sheet, ..Opening::classic_dart() })
    }

    /// The program in the state the options ask for, see [`Options::opening`].
    pub fn start(&self) -> Result<Started, CliError> {
        Ok(Started::new(self.opening()?))
    }
}

/// The name and the text of the fold program file at `path`.
fn read_program(path: &Path) -> Result<(String, String), CliError> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| CliError::Unreadable { path: path.display().to_string(), error: error.to_string() })?;
    let name = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
    Ok((name, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<OsString> {
        text.split_whitespace().map(OsString::from).collect()
    }

    #[test]
    fn every_option_is_read() {
        let command = parse(args(
            "--screenshot a.png --step throw --plane blank_sheet --size 390x844 --scale 3 --touch --sheet --frame-causes",
        ));
        let expected = Options {
            screenshot: Some("a.png".into()),
            step: Some(Step::Throw),
            plane: Some(StartPlane::BuiltIn(Origin::BlankSheet)),
            size: [390.0, 844.0],
            scale: 3.0,
            touch: true,
            sheet: true,
            frame_causes: true,
            journal: None,
        };
        assert_eq!(command, Ok(Command::Run(expected)));
        assert_eq!(parse(args("")), Ok(Command::Run(Options::default())));
        let Ok(Command::Run(options)) = parse(args("--plane classic_dart --program my.ron")) else { panic!() };
        assert_eq!(options.plane, Some(StartPlane::File("my.ron".into())), "the last plane option wins");
        assert_eq!(parse(args("--planes")), Ok(Command::Planes));
        // `--planes` prints the ids with underscores; hyphens work too.
        assert!(planes().starts_with("classic_dart\t"));
        let Ok(Command::Run(options)) = parse(args("--plane classic-dart")) else { panic!() };
        assert_eq!(options.plane, Some(StartPlane::BuiltIn(Origin::Preset(paper_fold::Preset::ClassicDart))));
    }

    #[test]
    fn the_program_starts_in_the_gallery_unless_a_step_or_a_plane_is_named() {
        let step = |text: &str| {
            let Ok(Command::Run(options)) = parse(args(text)) else { panic!("{text} parses") };
            options.start().expect("starts").core.step()
        };
        assert_eq!(step(""), None);
        assert_eq!(step("--size 390x844 --touch"), None);
        assert_eq!(step("--plane blank_sheet"), Some(Step::Fold));
        assert_eq!(step("--step shape"), Some(Step::Shape));
        assert_eq!(step("--step throw"), Some(Step::Throw));
        assert_eq!(step("--step throw --plane blank_sheet"), Some(Step::Throw), "a flat sheet can be thrown");
    }

    #[test]
    fn a_program_that_does_not_fold_opens_in_the_shape_step_and_says_why() {
        let dir = std::env::temp_dir().join(format!("paperplane-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        let broken = dir.join("broken.ron");
        let program = crate::plane::tests::broken_program();
        std::fs::write(&broken, ron::to_string(&program).expect("a program writes as RON")).expect("written");
        let file = |path: PathBuf| Some(StartPlane::File(path));
        let options = Options { step: Some(Step::Throw), plane: file(broken), ..Options::default() };
        let started = options.start().expect("the file reads");
        assert_eq!(started.core.step(), Some(Step::Shape));
        assert!(started.problem.expect("a problem").starts_with("Step 2 cannot be folded"));

        let garbage = dir.join("garbage.ron");
        std::fs::write(&garbage, "not a program").expect("written");
        let options = Options { plane: file(garbage), ..Options::default() };
        let started = options.start().expect("the file reads");
        assert_eq!(started.core.step(), Some(Step::Fold));
        let problem = started.problem.expect("a problem");
        assert!(problem.starts_with("garbage.ron is not a fold program"), "{problem}");

        let missing = Options { plane: file(dir.join("missing.ron")), ..Options::default() };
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

    /// Each of these once reached the renderer and stopped the program with
    /// a panic there.
    #[test]
    fn sizes_no_graphics_device_can_draw_are_refused() {
        for size in ["infx800", "800xinf", "NaNx800", "1x100000", "0x800", "-5x800"] {
            let outcome = parse(args(&format!("--size {size}")));
            assert!(matches!(outcome, Err(CliError::BadValue { option: "--size", .. })), "{size}: {outcome:?}");
        }
        let too_large = parse(args("--screenshot a.png --size 3000x3000 --scale 4"));
        assert_eq!(too_large, Err(CliError::ScreenshotTooLarge { width: 12000, height: 12000 }));
        let too_long = parse(args("--screenshot a.png --size 4000x100 --scale 3"));
        assert_eq!(too_long, Err(CliError::ScreenshotTooLarge { width: 12000, height: 300 }));
        // A window is as large as the screen lets it be, whatever was asked.
        assert!(parse(args("--size 3000x3000 --scale 4")).is_ok());
        assert!(parse(args("--screenshot a.png --size 1280x800 --scale 3")).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn an_argument_that_is_not_text_is_named_and_a_file_name_need_not_be_text() {
        use std::os::unix::ffi::OsStringExt;
        let odd = OsString::from_vec(vec![b'a', 0xff, b'.', b'r', b'o', b'n']);
        assert_eq!(parse([odd.clone()]), Err(CliError::NotText(odd.clone())));
        assert_eq!(parse(["--step".into(), odd.clone()]), Err(CliError::NotText(odd.clone())));
        let Ok(Command::Run(options)) = parse(["--program".into(), odd.clone()]) else { panic!("a path parses") };
        assert_eq!(options.plane, Some(StartPlane::File(PathBuf::from(odd))));
    }

    #[test]
    fn a_session_log_is_named_for_reading_and_its_moments_too() {
        assert_eq!(parse(args("--journal events")).map(|_| ()), Ok(()));
        let Ok(Command::Run(options)) = parse(args("--journal off")) else { panic!() };
        assert_eq!(options.journal, Some(Mode::Off));
        assert!(matches!(parse(args("--journal some")), Err(CliError::BadValue { option: "--journal", .. })));
        assert_eq!(parse(args("--journal-summary latest")), Ok(Command::JournalSummary(SessionArg::Latest)));
        let pictures = parse(args("--journal-pictures s/2026 --out pics --at throws --at 412 --at 14:30:12"));
        let at = vec![Moment::ThrowEnds, Moment::Frame(412), Moment::Clock("14:30:12".into())];
        let session = SessionArg::Path("s/2026".into());
        let expected = Command::JournalPictures { session, out: "pics".into(), at, go_on: false };
        assert_eq!(pictures, Ok(expected));
        let Ok(Command::JournalPictures { go_on, .. }) =
            parse(args("--journal-pictures latest --even-if-diverged --out p --at 3"))
        else {
            panic!()
        };
        assert!(go_on);
        assert_eq!(parse(args("--journal-pictures latest --at throws")), Err(CliError::MissingValue("--out")));
        assert_eq!(parse(args("--journal-pictures latest --out p")), Err(CliError::MissingValue("--at")));
        assert!(parse(args("--journal-pictures latest --out p --at 1430")).is_ok(), "a frame number");
        assert!(matches!(
            parse(args("--journal-pictures latest --out p --at 14:3")),
            Err(CliError::BadValue { option: "--at", .. })
        ));
    }

    /// The README lists the same options as `--help`.
    #[test]
    fn the_readme_shows_the_help_text() {
        let readme = include_str!("../README.md");
        assert!(readme.contains(HELP), "README.md must contain the output of --help verbatim:\n{HELP}");
    }
}
