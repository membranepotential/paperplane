//! Preset planes: fold programs stored as RON files in `presets/`, and the
//! reader for that file format.

use crate::{FoldProgram, Paper, ProgramError};

/// What a plane is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaneKind {
    /// Narrow wings and a heavy nose: thrown hard, flies fast and far.
    Dart,
    /// Wide wings: thrown gently or upward, stays in the air for long.
    Glider,
}

/// Declares the preset planes. One line registers one file of `presets/`:
/// the variant, the file name without `.ron`, the kind, the name shown to
/// the player, and a description of one line.
macro_rules! presets {
    ($($variant:ident, $file:literal, $kind:ident, $name:literal, $description:literal;)+) => {
        /// A plane that ships with the game.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Preset {
            $(#[doc = $description] $variant,)+
        }

        impl Preset {
            /// Every preset, in the order in which the game lists them.
            pub const ALL: [Preset; [$(Preset::$variant,)+].len()] = [$(Preset::$variant,)+];

            /// The name of the file in `presets/`, without `.ron`. It does
            /// not change when the name shown to the player does, so it
            /// serves as the name of the preset on a command line.
            pub fn id(self) -> &'static str {
                match self { $(Preset::$variant => $file,)+ }
            }

            /// The name shown to the player.
            pub fn name(self) -> &'static str {
                match self { $(Preset::$variant => $name,)+ }
            }

            pub fn kind(self) -> PlaneKind {
                match self { $(Preset::$variant => PlaneKind::$kind,)+ }
            }

            /// One line about the plane, shown next to its name.
            pub fn description(self) -> &'static str {
                match self { $(Preset::$variant => $description,)+ }
            }

            /// The text of the file.
            fn source(self) -> &'static str {
                match self { $(Preset::$variant => include_str!(concat!("../presets/", $file, ".ron")),)+ }
            }
        }
    };
}

presets! {
    ClassicDart, "classic_dart", Dart, "Classic dart", "The dart everyone knows: narrow wings on a deep keel, fast and straight.";
    NakamuraLock, "nakamura_lock", Glider, "Nakamura lock", "A glider whose blunt nose is locked by a small folded tip.";
    TheStable, "the_stable", Glider, "The Stable", "A wide glider with a locked, blunt nose, for time aloft and loops.";
    TheBasic, "the_basic", Glider, "The Basic", "A long, narrow plane made with a handful of folds, for a gentle toss.";
    HeavyNosed, "heavy_nosed", Dart, "Heavy-Nosed Plane", "A short dart with the point folded back for nose weight; a very heavy nose makes it loop.";
    TheChamp, "the_champ", Glider, "The Champ", "Ken Blackburn's time-aloft glider: a wide wing behind a nose rolled up eight times.";
    Suzanne, "suzanne", Glider, "Suzanne", "John Collins' glider of the 2012 distance record, 69.14 m.";
    FrontFour, "front_four", Glider, "Front Four", "A short, wide glider with upright winglets; it flies erratically.";
    ZeroFighter, "zero_fighter", Glider, "The Zero Fighter", "Takuo Toda's glider of the 2010 time-aloft record, 29.2 s, folded from A5 with a locked nose and wing tip fins.";
}

impl Preset {
    /// The preset with this [`Preset::id`].
    pub fn from_id(id: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|preset| preset.id() == id)
    }

    /// The fold program of the preset.
    pub fn program(self) -> FoldProgram {
        // The files are part of the build, and a test parses every one.
        parse_program(self.source()).expect("a preset file is a valid fold program")
    }

    /// The sheet the preset is folded from.
    pub fn paper(self) -> Paper {
        self.program().paper
    }
}

/// Why a text is not a fold program.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ParseError {
    /// The text is not RON, or not of the shape of a fold program. The error
    /// names the line and column.
    #[error("{0}")]
    Syntax(#[from] ron::error::SpannedError),
    /// The text reads as a fold program, but a number in it is out of range.
    #[error("{0}")]
    Invalid(#[from] ProgramError),
}

/// Reads a fold program from its RON text, the format of preset and save
/// files, and checks it with [`FoldProgram::validate`].
pub fn parse_program(text: &str) -> Result<FoldProgram, ParseError> {
    let program: FoldProgram = ron::from_str(text)?;
    program.validate()?;
    Ok(program)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use paper_geom::Angle;

    use super::*;
    use crate::{fold, shape};

    #[test]
    fn every_preset_builds_a_plane_of_the_whole_sheet() {
        for preset in Preset::ALL {
            let program = parse_program(preset.source()).unwrap_or_else(|e| panic!("{}: {e}", preset.id()));
            let packet = fold(&program).unwrap_or_else(|e| panic!("{}: {e}", preset.id()));
            let plane = shape(&packet, &program.shape).unwrap_or_else(|e| panic!("{}: {e}", preset.id()));
            assert!((plane.mass() - program.paper.mass()).abs() < 1e-12, "{}", preset.id());
            assert_eq!(preset.paper(), program.paper);
            assert_eq!(Preset::from_id(preset.id()), Some(preset));
            assert!(!preset.description().contains('\n'));
        }
    }

    /// The example file in the README is a fold program that builds.
    #[test]
    fn the_readme_example_builds() {
        let readme = include_str!("../README.md");
        let (_, rest) = readme.split_once("```ron\n").expect("the README has an example file");
        let (text, _) = rest.split_once("```").expect("the example ends");
        let program = parse_program(text).expect("the example parses");
        let plane = crate::build(&program).expect("the example builds");
        // Four facets, and each elevator cuts one wing in two.
        assert_eq!((program.steps.len(), plane.panels().len()), (3, 6));
        // The two elevators are the panels that tilt about a line across the
        // nose axis. Both are triangles that point up: two corners lie on the
        // level wing, the free corner 7 mm above it.
        let elevators: Vec<_> = plane.panels().iter().filter(|panel| panel.normal().x.abs() > 0.01).collect();
        assert_eq!(elevators.len(), 2);
        for elevator in elevators {
            let mut heights: Vec<f64> = elevator.outline().iter().map(|corner| corner.y).collect();
            heights.sort_by(f64::total_cmp);
            let [low, middle, high] = heights[..] else { panic!("an elevator has {} corners", heights.len()) };
            assert!(middle - low < 1e-9 && (high - middle - 0.0071).abs() < 0.0002, "heights {heights:?}");
        }
    }

    /// A program written as text reads back as the same program.
    #[test]
    fn every_preset_reads_back_as_itself() {
        for preset in Preset::ALL {
            let program = preset.program();
            let text = ron::to_string(&program).unwrap();
            assert_eq!(parse_program(&text), Ok(program), "{}", preset.id());
        }
    }

    proptest::proptest! {
        /// Any angle in a program reads back as itself, whether it came from
        /// degrees, as in a file, or from radians, as the fold screen makes it.
        #[test]
        fn an_angle_reads_back_as_itself(bits: u64, from_radians: bool) {
            let number = f64::from_bits(bits);
            let angle = if from_radians { Angle::from_radians(number) } else { Angle::from_degrees(number) };
            // A file holds finite numbers only.
            proptest::prop_assume!(angle.degrees().is_finite());
            let up = crate::Up::Turned { pitch: angle, roll: angle };
            let text = ron::to_string(&up).unwrap();
            proptest::prop_assert_eq!(ron::from_str::<crate::Up>(&text).unwrap(), up, "{}", text);
        }
    }

    /// A file in `presets/` that no line registers would never reach the game.
    #[test]
    fn every_preset_file_is_registered() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
        let files: BTreeSet<String> = std::fs::read_dir(folder)
            .expect("the presets folder is readable")
            .filter_map(|entry| entry.ok()?.file_name().to_str()?.strip_suffix(".ron").map(str::to_string))
            .collect();
        let registered: BTreeSet<String> = Preset::ALL.iter().map(|preset| preset.id().to_string()).collect();
        assert_eq!(files, registered);
        let names: BTreeSet<&str> = Preset::ALL.iter().map(|preset| preset.name()).collect();
        assert_eq!(names.len(), Preset::ALL.len(), "two presets share a name");
    }
}
