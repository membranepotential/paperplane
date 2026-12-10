//! The native entry point. `paperplane --help` lists the options. In the
//! browser, trunk builds this binary and `main` starts the library.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    use paper_app::cli::{self, Command};

    // `args_os`: `args` panics on an argument that is not Unicode.
    let options = match cli::parse(std::env::args_os().skip(1)) {
        Ok(Command::Run(options)) => options,
        Ok(Command::Help) => {
            print!("{}", cli::HELP);
            return ExitCode::SUCCESS;
        }
        Ok(Command::Planes) => {
            print!("{}", cli::planes());
            return ExitCode::SUCCESS;
        }
        Ok(Command::JournalSummary(session)) => {
            return match paper_app::journal_summary(&session) {
                Ok(summary) => {
                    print!("{summary}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("paperplane: {error}");
                    ExitCode::FAILURE
                }
            };
        }
        Ok(Command::JournalPictures { session, out, at }) => {
            return match paper_app::journal_pictures(&session, &out, &at) {
                Ok(written) => {
                    for file in written {
                        println!("{}", file.display());
                    }
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("paperplane: {error}");
                    ExitCode::FAILURE
                }
            };
        }
        Err(error) => {
            eprintln!("paperplane: {error}\n\n{}", cli::HELP);
            return ExitCode::from(2);
        }
    };
    let outcome = match &options.screenshot {
        // The picture is saved either way; a plane with a problem still fails.
        Some(path) => paper_app::screenshot(&options, path).map(|problem| match problem {
            Some(problem) => {
                eprintln!("paperplane: {problem}");
                ExitCode::FAILURE
            }
            None => ExitCode::SUCCESS,
        }),
        None => paper_app::run(&options, paper_render::BackendChoice::Auto).map(|()| ExitCode::SUCCESS),
    };
    outcome.unwrap_or_else(|error| {
        eprintln!("paperplane: {error}");
        ExitCode::FAILURE
    })
}

#[cfg(target_arch = "wasm32")]
fn main() {
    paper_app::start();
}
