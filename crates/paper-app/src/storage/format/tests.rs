use paper_fold::{
    Bend, Direction, FlapChoice, FoldProgram, HingeAngle, LineSpec, MirrorLine, Orientation, Paper, PaperPoint, Preset,
    ReverseWay, Shape, SheetSize, Step, Up,
};
use paper_geom::{Angle, DVec2, Grammage, Thickness};
use proptest::prelude::*;

use super::*;

fn dart_file() -> PlaneFile {
    PlaneFile { name: PlaneName::new("My dart").unwrap(), program: Preset::ClassicDart.program() }
}

#[test]
fn every_preset_reads_back_exactly() {
    for preset in Preset::ALL {
        let file = PlaneFile { name: PlaneName::new(preset.name()).unwrap(), program: preset.program() };
        let text = file.to_text();
        let read = PlaneFile::read(&text, "ignored.paperplane").unwrap_or_else(|e| panic!("{}: {e}", preset.id()));
        assert_eq!(read, file, "{}", preset.id());
        assert_eq!(read.to_text(), text, "{}: written again, the text is the same", preset.id());
    }
}

/// What a person sees who opens the file.
#[test]
fn a_file_says_what_it_is_and_holds_the_program_in_the_preset_form() {
    let text = dart_file().to_text();
    assert!(text.starts_with("// A paper plane folded in Paperplane."), "{text}");
    // The same bytes on every platform: RON alone would end lines in
    // `\r\n` on Windows.
    assert!(!text.contains('\r'), "{text:?}");
    assert!(text.contains("    format: 1,\n    name: \"My dart\",\n    program: (\n"), "{text}");
    assert!(text.contains("Crease(Through(((0.105, 0.0)), ((0.105, 0.297))))"), "{text}");
}

/// A fold program file without an envelope, such as a preset file or a
/// file for `--program`, is version 0: its name is the file's.
#[test]
fn a_bare_fold_program_reads_as_version_0() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../paper-fold/presets/the_champ.ron");
    let text = std::fs::read_to_string(path).unwrap();
    let read = PlaneFile::read(&text, "/somewhere/the_champ.ron").unwrap();
    assert_eq!(read.name.as_str(), "the_champ");
    assert_eq!(read.program, Preset::TheChamp.program());
}

#[test]
fn a_newer_version_is_refused() {
    let text = dart_file().to_text().replace("format: 1,", "format: 2,");
    assert_eq!(PlaneFile::read(&text, "a.paperplane"), Err(ReadError::Newer { format: 2 }));
    // Also when the newer file holds what this program cannot read.
    let text = text.replace("Crease(", "Twirl(").replace("name:", "notes: [1, 2], name:");
    assert_eq!(PlaneFile::read(&text, "a.paperplane"), Err(ReadError::Newer { format: 2 }));
}

/// A step kind of a newer program, such as a squash fold, needs no new
/// version;
/// this program refuses the file with the kind's name.
#[test]
fn an_unknown_step_kind_is_refused_by_its_name() {
    let text = dart_file().to_text().replacen("Fold(", "Squash(", 1);
    assert_eq!(PlaneFile::read(&text, "a.paperplane"), Err(ReadError::UnknownKind { kind: "Squash".to_owned() }));
    let bare = ron::to_string(&Preset::ClassicDart.program()).unwrap().replacen("Crease(", "Sink(", 1);
    assert_eq!(PlaneFile::read(&bare, "a.ron"), Err(ReadError::UnknownKind { kind: "Sink".to_owned() }));
}

/// A field a newer version adds and an older one may ignore is skipped.
#[test]
fn a_field_this_version_does_not_know_is_skipped() {
    let text = dart_file().to_text().replace("    name:", "    notes: \"folded on the train\",\n    name:");
    assert_eq!(PlaneFile::read(&text, "a.paperplane"), Ok(dart_file()));
}

#[test]
fn numbers_out_of_range_and_garbage_are_refused() {
    let wide = dart_file().to_text().replace("width: 0.21", "width: 0.0");
    assert!(matches!(PlaneFile::read(&wide, "a.paperplane"), Err(ReadError::Damaged(_))), "a sheet of no width");
    for garbage in ["", "hello", "(", "(format: \"one\")", "(format: 0, name: \"x\", program: ())", "\u{0}\u{1}"] {
        assert_eq!(PlaneFile::read(garbage, "a.paperplane"), Err(ReadError::NotAPlane), "{garbage:?}");
    }
    let half = dart_file().to_text();
    assert_eq!(PlaneFile::read(&half[..half.len() / 2], "a.paperplane"), Err(ReadError::NotAPlane));
    let large = format!("{}{}", dart_file().to_text(), " ".repeat(MAX_BYTES));
    assert_eq!(PlaneFile::read(&large, "a.paperplane"), Err(ReadError::TooLarge));
}

#[test]
fn a_name_is_one_short_line_and_never_empty() {
    assert_eq!(PlaneName::new("  My \t dart\n2 ").unwrap().as_str(), "My dart 2");
    assert_eq!(PlaneName::new(" \n\u{7}"), Err(NameError::Empty));
    let long = PlaneName::new(&"ä".repeat(100)).unwrap();
    assert_eq!(long.as_str().chars().count(), MAX_NAME_CHARS);
    // A file whose name is empty takes the file's name.
    let text = dart_file().to_text().replace("\"My dart\"", "\"  \"");
    assert_eq!(PlaneFile::read(&text, "C:\\planes\\glider.paperplane").unwrap().name.as_str(), "glider");
    assert_eq!(PlaneName::of_file(".paperplane"), PlaneName::untitled());
}

#[test]
fn a_file_name_has_no_character_a_system_forbids() {
    let name = |text: &str| file_name(&PlaneName::new(text).unwrap());
    assert_eq!(name("My dart"), "My dart.paperplane");
    assert_eq!(name("a/b\\c:d*e?f\"g<h>i|j"), "a-b-c-d-e-f-g-h-i-j.paperplane");
    assert_eq!(name("dots..."), "dots.paperplane");
    assert_eq!(name("..."), "Plane.paperplane");
    assert_eq!(name("con"), "Plane con.paperplane");
}

/// Review finding 7: every name gives a file name a system takes: at most
/// 255 bytes with a temporary file's suffix, and no device of Windows.
#[test]
fn a_file_name_fits_every_system() {
    let name = |text: &str| file_name(&PlaneName::new(text).unwrap());
    let wide = name(&"\u{1F600}".repeat(60));
    assert!(wide.len() <= MAX_STEM_BYTES + ".paperplane".len(), "{} bytes", wide.len());
    assert!(wide.starts_with(&"\u{1F600}".repeat(50)), "cut at a character's boundary");
    for device in ["COM5", "lpt9", "NUL.x", "con .txt", "Com0"] {
        assert_eq!(name(device), format!("Plane {device}.paperplane"), "{device}");
    }
    for plain in ["COM10", "Compass", "LPT", "nullify"] {
        assert_eq!(name(plain), format!("{plain}.paperplane"), "{plain}");
    }
    // Windows takes the superscript digits one to three for digits too.
    for device in ["COM¹", "com²", "LPT³.txt"] {
        assert_eq!(name(device), format!("Plane {device}.paperplane"), "{device}");
    }
}

/// Review 2, finding 8: invisible format characters never enter a name, so
/// a name always shows something and a file name holds no override of the
/// writing direction. Letters of every script and emoji stay whole.
#[test]
fn a_name_holds_no_invisible_format_character() {
    let named = |text: &str| PlaneName::new(text).map(|name| name.as_str().to_owned());
    for invisible in ["\u{200B}", "\u{FEFF}", "\u{202E}", "\u{2066}\u{2069}", "\u{AD}", " \u{200D} ", "\u{E0067}"] {
        assert_eq!(named(invisible), Err(NameError::Empty), "{invisible:?}");
    }
    assert_eq!(named("glider\u{202E}reverse"), Ok("gliderreverse".to_owned()));
    assert_eq!(named("\u{FEFF}Dart\u{200B}2"), Ok("Dart2".to_owned()));
    assert_eq!(file_name(&PlaneName::new("a\u{202E}fdp.exe").unwrap()), "afdp.exe.paperplane");
    // Joiners of emoji and of scripts, tags of flags, variation selectors.
    for whole in [
        "👩\u{200D}💻",
        "🏴\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}",
        "می\u{200C}خواهم",
        "✈\u{FE0F}",
        "Kranich 鶴",
    ] {
        assert_eq!(named(whole), Ok(whole.to_owned()), "{whole:?}");
    }
    // A name read from a file goes through the same rule.
    let text = dart_file().to_text().replace("\"My dart\"", "\"\u{200B}\"");
    assert_eq!(PlaneFile::read(&text, "glider.paperplane").unwrap().name.as_str(), "glider");
}

/// Fold programs of every shape the file can hold, not only ones that fold:
/// the file keeps what the player made, also a step that fails.
pub(crate) fn program() -> impl Strategy<Value = FoldProgram> {
    let card = Paper { size: SheetSize::A4, grammage: Grammage::from_gsm(300.0), thickness: Thickness::from_mm(0.4) };
    let square = Paper { size: SheetSize { width: 0.15, height: 0.15 }, ..Paper::A4_80 };
    let paper = prop_oneof![Just(Paper::A4_80), Just(Paper::A4_100), Just(card), Just(square)];
    paper.prop_flat_map(|paper| {
        let point = move || {
            (0.0..=1.0_f64, 0.0..=1.0_f64)
                .prop_map(move |(x, y)| PaperPoint(DVec2::new(x * paper.size.width, y * paper.size.height)))
        };
        let angle = || prop_oneof![-720.0..720.0_f64, (0..16_i32).prop_map(|n| f64::from(n) * 22.5)];
        let line = prop_oneof![
            (point(), point()).prop_map(|(a, b)| LineSpec::Through(a, b)),
            (point(), point()).prop_map(|(moving, target)| LineSpec::PointOnto { moving, target }),
            (point(), point(), point(), point())
                .prop_map(|(a, b, c, d)| LineSpec::EdgeOnto { moving: (a, b), target: (c, d) }),
            ((-1.0..1.0_f64, -1.0..1.0_f64), angle())
                .prop_map(|((x, y), d)| LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(d) }),
        ]
        .boxed();
        let direction = prop_oneof![Just(Direction::Valley), Just(Direction::Mountain)];
        let flaps =
            prop_oneof![Just(FlapChoice::All), prop::collection::vec(0..6_usize, 0..4).prop_map(FlapChoice::Only)];
        // Every kind of step `paper_fold::Step` has.
        let way = prop_oneof![Just(ReverseWay::Inside), Just(ReverseWay::Outside)];
        let step = prop_oneof![
            line.clone().prop_map(Step::Crease),
            (line.clone(), direction.clone(), flaps.clone()).prop_map(|(line, direction, flaps)| Step::Fold {
                line,
                direction,
                flaps
            }),
            (line.clone(), direction.clone(), flaps.clone()).prop_map(|(line, direction, flaps)| Step::Tuck {
                line,
                direction,
                flaps
            }),
            (line.clone(), way, flaps.clone()).prop_map(|(line, way, flaps)| Step::Reverse {
                line,
                way,
                flaps,
                spine: None
            }),
        ];
        let hinge = (0..12_usize, 0.0..=180.0_f64)
            .prop_map(|(step, angle)| HingeAngle { step, angle: Angle::from_degrees(angle) });
        let bend = (line.clone(), direction, 0.0..=180.0_f64, flaps).prop_map(|(line, direction, angle, flaps)| Bend {
            line,
            direction,
            angle: Angle::from_degrees(angle),
            flaps,
        });
        let up = prop_oneof![
            Just(Up::TowardViewer),
            Just(Up::AwayFromViewer),
            Just(Up::LeftOfAxis),
            Just(Up::RightOfAxis),
            (angle(), angle())
                .prop_map(|(p, r)| Up::Turned { pitch: Angle::from_degrees(p), roll: Angle::from_degrees(r) }),
        ];
        let mirror = prop_oneof![
            Just(MirrorLine::LongCentreLine),
            (point(), point()).prop_map(|(a, b)| MirrorLine::Through(a, b)),
        ];
        (
            prop::collection::vec(step, 0..12),
            prop::collection::vec(hinge, 0..4),
            prop::collection::vec(bend, 0..3),
            line,
            up,
            mirror,
        )
            .prop_map(move |(steps, hinges, bends, axis, up, mirror)| FoldProgram {
                paper,
                steps,
                shape: Shape { hinges, bends, orientation: Orientation { axis, up } },
                mirror,
            })
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Every program and every name read back exactly as written.
    #[test]
    fn any_program_reads_back_exactly(program in program(), name in "\\PC{1,80}") {
        let Ok(name) = PlaneName::new(&name) else { return Ok(()) };
        prop_assume!(program.validate().is_ok());
        let file = PlaneFile { name, program };
        let text = file.to_text();
        prop_assert_eq!(PlaneFile::read(&text, "x.paperplane"), Ok(file), "{}", text);
    }

    /// No text makes the reader panic, whatever it is.
    #[test]
    fn no_text_panics(bytes in prop::collection::vec(any::<u8>(), 0..2000)) {
        let _ = PlaneFile::read(&String::from_utf8_lossy(&bytes), "x.paperplane");
    }

    /// Nor does a valid file with some bytes changed, cut or added: the
    /// near misses a damaged download or a hand edit make.
    #[test]
    fn no_damaged_file_panics(edits in prop::collection::vec((any::<prop::sample::Index>(), 0..3_u8, any::<u8>()), 1..8)) {
        let mut bytes = dart_file().to_text().into_bytes();
        for (at, kind, byte) in edits {
            let at = at.index(bytes.len().max(1)).min(bytes.len());
            match kind {
                0 if at < bytes.len() => bytes[at] = byte,
                1 if at < bytes.len() => { bytes.remove(at); }
                _ => bytes.insert(at, byte),
            }
        }
        let _ = PlaneFile::read(&String::from_utf8_lossy(&bytes), "x.paperplane");
    }
}
