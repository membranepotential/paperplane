//! Preset planes: fold programs stored as RON files in `presets/`.

use crate::FoldProgram;

/// A plane that ships with the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// The classic dart, see [`crate::fixtures::dart`].
    ClassicDart,
}

impl Preset {
    pub const ALL: [Preset; 1] = [Preset::ClassicDart];

    pub fn name(self) -> &'static str {
        match self {
            Preset::ClassicDart => "Classic dart",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Preset::ClassicDart => include_str!("../presets/classic_dart.ron"),
        }
    }

    /// The fold program of the preset.
    pub fn program(self) -> FoldProgram {
        // The files are part of the build and every one is parsed by a test.
        parse_program(self.source()).expect("a preset file is a valid fold program")
    }
}

/// Reads a fold program from its RON text, the format of preset and save files.
pub fn parse_program(text: &str) -> Result<FoldProgram, ron::error::SpannedError> {
    ron::from_str(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_parses() {
        for preset in Preset::ALL {
            assert!(parse_program(preset.source()).is_ok(), "{} does not parse", preset.name());
        }
    }
}
