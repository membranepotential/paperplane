//! The second layer of the journal (D63): kept states. A kept state is a
//! bare fold program in RON, as in a preset file, after a header of
//! comments that says when it was kept and, for a throw, how to throw it
//! again. So the program opens it (`--program`, "Open a file") and
//! `paper-cli --program` flies it, without a replay of the interface.

use paper_fold::FoldProgram;

use super::event::{PaperName, RefusedPart, ThrowNumber, ThrowSettings};

/// The header line that says when a state was kept.
pub fn moment(t: f64, frame: u64) -> String {
    format!("Kept by Paperplane's session journal at {t:.3} s, frame {frame}.")
}

/// Where a `paper-cli` call of a kept state runs, and what it names the
/// session's folder by: `cargo run` finds `paper-cli` only in the
/// Paperplane repository, and the file lies in the session's folder.
pub const WHERE_TO_RUN: &str = "Run it in the Paperplane repository, with SESSION the session's folder:";

/// The header of a throw's kept state: the throw, and the `paper-cli`
/// call that throws it again, with the same paper, `stiffness` times as
/// stiff as copy paper where it is not copy paper.
pub fn throw_header(
    throw: &ThrowNumber,
    settings: &ThrowSettings,
    paper: PaperName,
    stiffness: Option<f64>,
    file: &str,
) -> Vec<String> {
    vec![
        format!("Throw {} of the session. Throw it again without the interface.", throw.get()),
        WHERE_TO_RUN.to_owned(),
        format!(
            "  cargo run --release -p paper-cli -- --program SESSION/{file} {}{}",
            settings.cli_options(),
            paper.cli_options(stiffness)
        ),
    ]
}

/// The header of a refused line's kept state: what was refused, the
/// player's sentence, the engine's error, and how to meet the refusal
/// again without the interface. A fold without a mirror image folds by
/// itself, so its file folds in `paper-cli`; only the mirror refuses it.
pub fn refused_header(part: RefusedPart, reason: &str, error: &str) -> Vec<String> {
    let cli = "cargo run -p paper-cli -- --program <this file>, in the Paperplane repository";
    let said = format!("The engine said: {error}");
    match part {
        RefusedPart::Fold => vec![
            format!("The last step is refused: {reason}"),
            said,
            format!("Fold it again without the interface, and meet the same refusal: {cli}"),
        ],
        RefusedPart::MirrorImage => vec![
            format!(
                "Mirror was on. The last two steps are a fold and its mirror image; the mirror image is refused: {reason}"
            ),
            said,
            format!("Fold it again without the interface, and meet the same refusal: {cli}"),
        ],
        RefusedPart::NoMirrorImage => vec![
            format!("Mirror was on, and the last step has no mirror image: {reason}"),
            said,
            "The last step folds alone: paper-cli and --program fold this file without a refusal.".to_owned(),
            "The refusal is the mirror's. To meet it again, with `before` this program without its last step:"
                .to_owned(),
            "  paper_fold::fold_pair(&paper_fold::fold(&before)?, &before.mirror, &last_step)".to_owned(),
            "returns the error above as Err(PairError::NoPartner(..)).".to_owned(),
        ],
    }
}

/// `program` as RON after a header of `// ` lines: `first`, then `more`.
pub fn program_text(program: &FoldProgram, first: &str, more: &[String]) -> String {
    let config = crate::storage::format::ron_form();
    let body = ron::ser::to_string_pretty(program, config).expect("a fold program is plain data");
    let mut text = String::new();
    for line in std::iter::once(first).chain(more.iter().map(String::as_str)) {
        text.push_str("// ");
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(&body);
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_state_reads_back_as_the_program_it_keeps() {
        for (preset, paper) in
            paper_fold::Preset::ALL.into_iter().zip([PaperName::Stiff, PaperName::Bending].into_iter().cycle())
        {
            let program = preset.program();
            let settings = ThrowSettings::from(&paper_flight::ThrowParams::default());
            let header = throw_header(&ThrowNumber::new(3), &settings, paper, None, "planes/0007-throw-3.ron");
            let text = program_text(&program, &moment(12.5, 750), &header);
            assert!(text.starts_with("// Kept by"), "{text}");
            assert!(text.contains("--program SESSION/planes/0007-throw-3.ron --speed "), "{text}");
            let call = text.lines().find(|line| line.contains("paper-cli")).expect("the call");
            assert_eq!(call.ends_with(" --bending"), paper == PaperName::Bending, "{call}");
            let back = paper_fold::parse_program(&text).expect("paper-cli and --program read it");
            assert_eq!(back, program, "{preset:?}");
        }
    }

    /// The program of `planes/0005-refused.ron` in the session of the
    /// review R10: a fold whose mirror image has no flaps to fold.
    const NO_MIRROR_IMAGE: &str = "(
        paper: (size: (width: 0.21, height: 0.297), grammage: 80.0, thickness: 0.1),
        steps: [
            Fold(line: PointOnto(moving: ((0.0, 0.297)), target: ((0.0, 0.1485))), direction: Valley, flaps: All),
            Fold(line: PointOnto(moving: ((0.0, 0.22275)), target: ((0.105, 0.297))), direction: Valley, flaps: All),
            Fold(line: PointOnto(moving: ((0.21, 0.22275)), target: ((0.105, 0.297))), direction: Valley, flaps: All),
            Fold(
                line: PointOnto(moving: ((0.07875267857142856, 0.22275)), target: ((0.105, 0.0))),
                direction: Valley,
                flaps: All,
            ),
        ],
        shape: (hinges: [], bends: [], orientation: (axis: Free(point: (0.105, 0.0), direction: 90.0), up: TowardViewer)),
    )";

    /// Finding 3 of the review R10: the kept state of a refused mirror
    /// image says how to meet the refusal again, and that way meets it.
    #[test]
    fn a_kept_refusal_of_a_missing_mirror_image_says_how_to_meet_it_again() {
        let program = paper_fold::parse_program(NO_MIRROR_IMAGE).expect("a program");
        let header = refused_header(RefusedPart::NoMirrorImage, "No flaps on the other side match this fold.", "");
        let text = program_text(&program, &moment(81.2, 146), &header);
        assert!(text.contains("paper-cli and --program fold this file without a refusal"), "{text}");
        assert!(text.contains("paper_fold::fold_pair(&paper_fold::fold(&before)?, &before.mirror, &last_step)"));

        let kept = paper_fold::parse_program(&text).expect("paper-cli reads it");
        assert!(paper_fold::fold(&kept).is_ok(), "paper-cli folds it without a refusal");
        let mut before = kept.clone();
        let last_step = before.steps.pop().expect("a last step");
        let packet = paper_fold::fold(&before).expect("the steps before fold");
        let pair = paper_fold::fold_pair(&packet, &before.mirror, &last_step);
        assert!(matches!(pair, Err(paper_fold::PairError::NoPartner(_))), "{pair:?}");
    }
}
