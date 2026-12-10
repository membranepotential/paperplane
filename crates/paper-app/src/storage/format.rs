//! The plane file (D50): a versioned envelope around the fold program, as
//! RON text. The same text is what the shelf stores and what a player sends
//! to someone.
//!
//! ```text
//! // A paper plane folded in Paperplane. ...
//! (
//!     format: 1,
//!     name: "Long glider",
//!     program: ( paper: ..., steps: [...], shape: ..., mirror: ... ),
//! )
//! ```
//!
//! The program inside is the program's own RON form, as in a preset file,
//! so a new kind of fold step needs no new version of the envelope. A text
//! without a `format` field is read as a bare fold program (version 0).

use paper_fold::{FoldProgram, ParseError, ProgramError, parse_program};
use serde::{Deserialize, Serialize};

/// The version of the envelope this program writes, and the newest it reads.
pub const FORMAT: u32 = 1;

/// The extension of a plane file, without the dot.
pub const EXTENSION: &str = "paperplane";

/// The largest text that can be a plane file. A program at the limit of
/// 1000 steps of `paper-fold` takes about 300 kB.
pub const MAX_BYTES: usize = 1 << 20;

/// The most characters of a plane's name. Long enough for any name a person
/// gives a plane, short enough for a card.
pub const MAX_NAME_CHARS: usize = 60;

/// What a plane file says about itself, for a person who opens it by accident.
const HEADER: &str = "// A paper plane folded in Paperplane. To fly it, open this file in\n\
                      // Paperplane: \"Open a file\" in the gallery, or drop it onto the window.\n";

/// The name of a plane: what the player reads on its card and in the top
/// bar. One line of at most [`MAX_NAME_CHARS`] characters, never empty. It
/// is not what makes a saved plane the same plane; that is its id (D51).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaneName(String);

/// Why a text cannot be a plane's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    #[error("the name is empty")]
    Empty,
}

impl PlaneName {
    /// The name in `text`, made one line: control characters become spaces,
    /// runs of white space one space, and the name is cut to
    /// [`MAX_NAME_CHARS`] characters. Only a name with nothing left is refused.
    pub fn new(text: &str) -> Result<PlaneName, NameError> {
        let words: Vec<&str> =
            text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
        let joined = words.join(" ");
        let cut: String = joined.chars().take(MAX_NAME_CHARS).collect();
        let cut = cut.trim_end();
        if cut.is_empty() { Err(NameError::Empty) } else { Ok(PlaneName(cut.to_owned())) }
    }

    /// The name of the plane in a file called `file_name` that holds a bare
    /// fold program: the file's name without its extension.
    pub fn of_file(file_name: &str) -> PlaneName {
        let stem = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
        let stem = stem.rsplit_once('.').map_or(stem, |(stem, _)| stem);
        PlaneName::new(stem).unwrap_or_else(|_| PlaneName::untitled())
    }

    /// The name of a plane whose file named none.
    pub fn untitled() -> PlaneName {
        PlaneName("Untitled plane".to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for PlaneName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// One plane as a file holds it: its name and its fold program.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaneFile {
    pub name: PlaneName,
    pub program: FoldProgram,
}

/// Why a text is not a plane this program can open. Each carries what the
/// player is told; see `storage::text::refusal`.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ReadError {
    #[error("the text is larger than {MAX_BYTES} bytes")]
    TooLarge,
    /// Not RON, or not of the shape of a plane file or a fold program.
    #[error("not a plane file")]
    NotAPlane,
    /// Written by a newer program, in a version of the envelope this one
    /// does not know.
    #[error("format {format} is newer than {FORMAT}")]
    Newer { format: u32 },
    /// The program names a kind of step, line or flap choice this program
    /// does not know, such as a step kind of a newer program.
    #[error("unknown kind {kind:?}")]
    UnknownKind { kind: String },
    /// A fold program with a number out of range.
    #[error("{0}")]
    Damaged(ProgramError),
}

/// The envelope as it is written.
#[derive(Serialize)]
struct EnvelopeOut<'a> {
    format: u32,
    name: &'a str,
    program: &'a FoldProgram,
}

/// The envelope's version alone. Every other field is skipped, so this reads
/// a file of any version whose program this program cannot read.
#[derive(Deserialize)]
struct Header {
    format: u32,
}

/// The envelope of version 1 as it is read. Fields a later version adds
/// that an older program may ignore are skipped (D50).
#[derive(Deserialize)]
struct EnvelopeIn {
    name: String,
    program: FoldProgram,
}

impl PlaneFile {
    /// The text of the file: the header comment, then the envelope in the
    /// RON form of the presets, one field to a line.
    pub fn to_text(&self) -> String {
        let envelope = EnvelopeOut { format: FORMAT, name: self.name.as_str(), program: &self.program };
        let config = ron::ser::PrettyConfig::new().indentor("    ").struct_names(false);
        // A fold program holds only numbers, enums and lists, which RON
        // always writes.
        let body = ron::ser::to_string_pretty(&envelope, config).expect("a fold program is plain data");
        format!("{HEADER}{body}\n")
    }

    /// Reads the text of a file called `file_name` (D50, "Reading a file").
    /// The file name names a bare fold program, which has no name of its own.
    pub fn read(text: &str, file_name: &str) -> Result<PlaneFile, ReadError> {
        if text.len() > MAX_BYTES {
            return Err(ReadError::TooLarge);
        }
        match ron::from_str::<Header>(text) {
            Ok(Header { format }) if format > FORMAT => Err(ReadError::Newer { format }),
            Ok(Header { format: FORMAT }) => {
                let EnvelopeIn { name, program } = ron::from_str(text).map_err(|error| refusal(&error))?;
                program.validate().map_err(ReadError::Damaged)?;
                let name = PlaneName::new(&name).unwrap_or_else(|_| PlaneName::of_file(file_name));
                Ok(PlaneFile { name, program })
            }
            // Version 0 is the bare program; a file never names it.
            Ok(Header { .. }) => Err(ReadError::NotAPlane),
            Err(_) => match parse_program(text) {
                Ok(program) => Ok(PlaneFile { name: PlaneName::of_file(file_name), program }),
                Err(ParseError::Invalid(error)) => Err(ReadError::Damaged(error)),
                Err(ParseError::Syntax(error)) => match refusal(&error) {
                    // A bare program with an unknown word is a fold program
                    // of a newer kind; anything else was no program at all.
                    unknown @ ReadError::UnknownKind { .. } => Err(unknown),
                    _ => Err(ReadError::NotAPlane),
                },
            },
        }
    }
}

/// What a RON error in a file says to the player: a word this program does
/// not know as a kind, anything else as no plane.
pub(super) fn refusal(error: &ron::error::SpannedError) -> ReadError {
    match &error.code {
        ron::Error::NoSuchEnumVariant { found, .. } => ReadError::UnknownKind { kind: found.clone() },
        _ => ReadError::NotAPlane,
    }
}

/// The most bytes of a file name's stem. Systems allow 255 bytes for a
/// file's name; the rest is room for the extension, a " 2" for a second file
/// of the name, and the suffix of a temporary file while it is written.
pub const MAX_STEM_BYTES: usize = 200;

/// The file name a plane is written to: its name with every character that
/// some system forbids in a file name replaced, cut to [`MAX_STEM_BYTES`],
/// and the extension.
pub fn file_name(name: &PlaneName) -> String {
    let stem: String =
        name.as_str()
            .chars()
            .map(|c| {
                if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                    '-'
                } else {
                    c
                }
            })
            .collect();
    // A name of wide characters, such as 60 emoji of four bytes each, would
    // pass the limit; it is cut at a character's boundary.
    let cut = stem.char_indices().map(|(at, c)| at + c.len_utf8()).take_while(|end| *end <= MAX_STEM_BYTES).last();
    let stem = &stem[..cut.unwrap_or(0)];
    // Windows drops dots and spaces at the end of a name.
    let stem = stem.trim_end_matches(['.', ' ']);
    let stem = if stem.is_empty() {
        "Plane".to_owned()
    } else if is_device_name(stem) {
        format!("Plane {stem}")
    } else {
        stem.to_owned()
    };
    format!("{stem}.{EXTENSION}")
}

/// Whether Windows takes a file of the stem `stem` for a device: CON, PRN,
/// AUX, NUL, COM0 to COM9 and LPT0 to LPT9, whatever the case, also with an
/// extension of their own ("NUL.x") and spaces before it.
fn is_device_name(stem: &str) -> bool {
    let base = stem.split('.').next().unwrap_or(stem).trim_end_matches(' ').to_uppercase();
    let numbered = |prefix: &str| {
        base.strip_prefix(prefix).is_some_and(|digit| digit.len() == 1 && digit.bytes().all(|b| b.is_ascii_digit()))
    };
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT")
}

#[cfg(test)]
pub(crate) mod tests;
