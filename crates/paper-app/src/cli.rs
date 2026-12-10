//! The command line of the native program.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::core::Core;
use crate::plane::{Origin, Plane};
use crate::state::{App, KeepWork, Step};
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
  --help                   Print this help and exit.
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
    pub core: Core,
    /// Why the plane cannot be read, folded or shaped. The interface shows
    /// it too; `--screenshot` prints it and fails.
    pub problem: Option<String>,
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
            _ => {}
        }
        let mut value = |option: &'static str| {
            args.next().ok_or(CliError::MissingValue(option))?.into_string().map_err(CliError::NotText)
        };
        match arg.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--planes" => return Ok(Command::Planes),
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

impl Options {
    /// Whether the program starts as the player left it: with the plane in
    /// work as it was kept, which it keeps from then on (D52). Not after a
    /// start that names a step or a plane, which is for a look or a test.
    pub fn keep_work(&self) -> KeepWork {
        if self.step.is_none() && self.plane.is_none() { KeepWork::Restore } else { KeepWork::Never }
    }

    /// The program in the state the options ask for: the plane gallery, or
    /// a step if the options name a step or a plane. A plane that cannot be
    /// thrown opens in the Shape step instead of the Throw step.
    pub fn start(&self) -> Result<Started, CliError> {
        let app = if self.keep_work() == KeepWork::Restore {
            App::start()
        } else {
            let mut app = match &self.plane {
                Some(StartPlane::BuiltIn(origin)) => App::new(*origin),
                Some(StartPlane::File(path)) => App::with_plane(read_program(path)?),
                None => App::start(),
            };
            if app.go_to(self.step.unwrap_or(Step::Fold)).is_err() {
                let _ = app.go_to(Step::Shape);
            }
            app
        };
        let problem = text::plane_problem(&app.plane, |step| app.fold.row_of_step(step));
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

    /// The README lists the same options as `--help`.
    #[test]
    fn the_readme_shows_the_help_text() {
        let readme = include_str!("../README.md");
        assert!(readme.contains(HELP), "README.md must contain the output of --help verbatim:\n{HELP}");
    }
}
