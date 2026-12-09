//! Writes the linked WGSL of every shader into a folder, one `<name>.wgsl`
//! per shader, exactly as the renderer compiles it. The browser test
//! `web-tests/tests/shaders.spec.ts` compiles these files with Chromium.
//!
//! ```sh
//! cargo run -p paper-render --example write_shaders -- <folder>
//! ```

use std::path::PathBuf;

use paper_render::Shader;

fn main() -> std::io::Result<()> {
    let Some(folder) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: write_shaders <folder>");
        std::process::exit(2);
    };
    std::fs::create_dir_all(&folder)?;
    for shader in Shader::ALL {
        std::fs::write(folder.join(format!("{}.wgsl", shader.name())), shader.wgsl())?;
    }
    Ok(())
}
