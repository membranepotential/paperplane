//! The second layer of the journal (D63): kept states. A kept state is a
//! bare fold program in RON, as in a preset file, after a header of
//! comments that says when it was kept and, for a throw, how to throw it
//! again. So the program opens it (`--program`, "Open a file") and
//! `paper-cli --program` flies it, without a replay of the interface.

use paper_fold::FoldProgram;

use super::event::{PaperName, ThrowNumber, ThrowSettings};

/// The header line that says when a state was kept.
pub fn moment(t: f64, frame: u64) -> String {
    format!("Kept by Paperplane's session journal at {t:.3} s, frame {frame}.")
}

/// The header of a throw's kept state: the throw, and the `paper-cli`
/// call that throws it again from the session's folder, with the same paper.
pub fn throw_header(throw: &ThrowNumber, settings: &ThrowSettings, paper: PaperName, file: &str) -> Vec<String> {
    vec![
        format!("Throw {} of the session.", throw.get()),
        "Throw it again without the interface:".to_owned(),
        format!(
            "  cargo run --release -p paper-cli -- --program {file} {}{}",
            settings.cli_options(),
            paper.cli_option()
        ),
    ]
}

/// `program` as RON after a header of `// ` lines: `first`, then `more`.
pub fn program_text(program: &FoldProgram, first: &str, more: &[String]) -> String {
    let config = ron::ser::PrettyConfig::new().indentor("    ").struct_names(false);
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
            let header = throw_header(&ThrowNumber::new(3), &settings, paper, "planes/0007-throw-3.ron");
            let text = program_text(&program, &moment(12.5, 750), &header);
            assert!(text.starts_with("// Kept by"), "{text}");
            assert!(text.contains("--program planes/0007-throw-3.ron --speed "), "{text}");
            let call = text.lines().find(|line| line.contains("paper-cli")).expect("the call");
            assert_eq!(call.ends_with(" --bending"), paper == PaperName::Bending, "{call}");
            let back = paper_fold::parse_program(&text).expect("paper-cli and --program read it");
            assert_eq!(back, program, "{preset:?}");
        }
    }
}
