//! The native entry point.
//!
//! ```text
//! paperplane                          open the window
//! paperplane --screenshot <file.png>  render the start view to a file and exit
//! ```

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = match args.as_slice() {
        [] => paper_app::run().map_err(|error| error.to_string()),
        [flag, path] if flag == "--screenshot" => {
            paper_app::screenshot(std::path::Path::new(path)).map_err(|error| error.to_string())
        }
        _ => {
            eprintln!("usage: paperplane [--screenshot <file.png>]");
            return ExitCode::from(2);
        }
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("paperplane: {error}");
            ExitCode::FAILURE
        }
    }
}

/// In the browser the library's `start` runs instead; see `README.md`.
#[cfg(target_arch = "wasm32")]
fn main() {}
