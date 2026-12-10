//! The shader sources and how they become the WGSL the GPU compiles.
//!
//! The files under `shaders/` are WESL modules: WGSL plus `import`
//! statements between files. The imports let wgsl-analyzer resolve every
//! name in the editor (`wesl.toml` tells it where the modules are). A file
//! that imports nothing stays `.wgsl`, because the editor runs naga only on
//! `.wgsl` files.
//!
//! [`Shader::wgsl`] links one shader into one WGSL text: every module it
//! imports, each once and dependencies first, then the shader itself. Each
//! module starts with a marker comment ([`MARKER`]) and keeps its line
//! numbers, so an error in the linked text maps back to a file and line.
//!
//! The linker supports only what the files use: `import package::<module>::…;`
//! statements at the start of a line, where `<module>` is a file directly
//! in `shaders/`. Unlike a full WESL linker it does not rename anything, so a
//! name must be unique across the modules one shader links; naga reports a
//! duplicate. The module `constants` comes from Rust, see [`constants`].

use std::borrow::Cow;

use crate::{hall, mesh, renderer};

/// A shader the renderer compiles, one per group of pipelines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shader {
    /// The paper: its colour pass and its shadow-map pass.
    Paper,
    /// The hall around the flight.
    Hall,
    /// Overlay lines on top of the scene.
    Lines,
    /// Tone mapping from the HDR scene to the output.
    Present,
}

impl Shader {
    pub const ALL: [Shader; 4] = [Shader::Paper, Shader::Hall, Shader::Lines, Shader::Present];

    /// The name of its source file without the extension. Also the label of
    /// the GPU module.
    pub fn name(self) -> &'static str {
        self.module().name()
    }

    /// The WGSL text the renderer compiles for this shader.
    ///
    /// # Panics
    ///
    /// If a shader file has an import this linker does not support. The
    /// shader files are part of the crate, and its tests link every shader.
    pub fn wgsl(self) -> String {
        link(self.module())
    }

    pub(crate) fn create_module(self, device: &wgpu::Device) -> wgpu::ShaderModule {
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(self.name()),
            source: wgpu::ShaderSource::Wgsl(self.wgsl().into()),
        })
    }

    fn module(self) -> Module {
        match self {
            Shader::Paper => Module::Paper,
            Shader::Hall => Module::Hall,
            Shader::Lines => Module::Lines,
            Shader::Present => Module::Present,
        }
    }
}

/// One file under `shaders/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Module {
    Constants,
    Frame,
    Noise,
    Light,
    Paper,
    Hall,
    Lines,
    Present,
    Display,
}

impl Module {
    const ALL: [Module; 9] = [
        Module::Constants,
        Module::Frame,
        Module::Noise,
        Module::Light,
        Module::Paper,
        Module::Hall,
        Module::Lines,
        Module::Present,
        Module::Display,
    ];

    /// The name an import uses: `import package::<name>::…;`.
    fn name(self) -> &'static str {
        match self {
            Module::Constants => "constants",
            Module::Frame => "frame",
            Module::Noise => "noise",
            Module::Light => "light",
            Module::Paper => "paper",
            Module::Hall => "hall",
            Module::Lines => "lines",
            Module::Present => "present",
            Module::Display => "display",
        }
    }

    fn file_name(self) -> &'static str {
        match self {
            Module::Constants => "constants.wgsl",
            Module::Frame => "frame.wesl",
            Module::Noise => "noise.wgsl",
            Module::Light => "light.wesl",
            Module::Paper => "paper.wesl",
            Module::Hall => "hall.wesl",
            Module::Lines => "lines.wesl",
            Module::Present => "present.wesl",
            Module::Display => "display.wgsl",
        }
    }

    fn source(self) -> Cow<'static, str> {
        match self {
            // From Rust, not from the file: the Rust values are the source of truth.
            Module::Constants => Cow::Owned(constants()),
            Module::Frame => Cow::Borrowed(include_str!("../shaders/frame.wesl")),
            Module::Noise => Cow::Borrowed(include_str!("../shaders/noise.wgsl")),
            Module::Light => Cow::Borrowed(include_str!("../shaders/light.wesl")),
            Module::Paper => Cow::Borrowed(include_str!("../shaders/paper.wesl")),
            Module::Hall => Cow::Borrowed(include_str!("../shaders/hall.wesl")),
            Module::Lines => Cow::Borrowed(include_str!("../shaders/lines.wesl")),
            Module::Present => Cow::Borrowed(include_str!("../shaders/present.wesl")),
            Module::Display => Cow::Borrowed(include_str!("../shaders/display.wgsl")),
        }
    }

    fn named(name: &str) -> Option<Module> {
        Module::ALL.into_iter().find(|module| module.name() == name)
    }
}

/// The first line of each module in a linked shader, followed by the
/// module's file name. `web-tests/tests/shaders.spec.ts` reads it too.
const MARKER: &str = "// linked from shaders/";

/// The constants the shaders share with this crate, as the WGSL module
/// `constants`. `shaders/constants.wgsl` holds the same text so that the
/// editor sees the names; a test fails when it is out of date.
fn constants() -> String {
    let shadow = [
        ("SHADOW_DEPTH", renderer::SHADOW_DEPTH),
        ("SHADOW_ATLAS_SIZE", f64::from(renderer::SHADOW_ATLAS_SIZE)),
        ("HALL_SHADOW_HEIGHT", f64::from(renderer::HALL_SHADOW_HEIGHT)),
        ("PLANE_SHADOW_SIZE", f64::from(renderer::PLANE_SHADOW_SIZE)),
        ("PLANE_SHADOW_LEVELS", f64::from(renderer::PLANE_SHADOW_LEVELS)),
        ("PLANE_SHADOW_LEVEL_STEP", f64::from(renderer::PLANE_SHADOW_LEVEL_STEP)),
        ("PLANE_SHADOW_PAD", f64::from(renderer::PLANE_SHADOW_PAD)),
        ("SHADOW_FOCUS", renderer::SHADOW_FOCUS),
        ("SHADOW_SOFTNESS", renderer::SHADOW_SOFTNESS),
        ("EXPOSURE", renderer::EXPOSURE),
    ]
    .map(|(name, value)| format!("const {name}: f32 = {:?};\n", value as f32));
    let header = "// Generated from the Rust constants by `constants()` in src/shader.rs. Do not edit.\n\
                  // Rewrite: UPDATE_SHADER_CONSTANTS=1 cargo test -p paper-render constants_file\n\n";
    let camera = format!("const CAMERA_NEAR: f32 = {:?};\n", crate::Camera::NEAR as f32);
    // The array's length as a number: wgsl-analyzer 0.11 takes no named
    // constant there.
    let motions = camera
        + &format!(
            "const MOTION_ROOM: u32 = {room}u;\n\
             // A rigid motion: the three rows of the matrix that turns and moves a point.\n\
             struct Motion {{\n    x: vec4<f32>,\n    y: vec4<f32>,\n    z: vec4<f32>,\n}}\n\
             // The motions of a mesh's panels, the last member of `Frame`.\n\
             alias Motions = array<Motion, {room}>;\n",
            room = renderer::MOTION_ROOM
        );
    header.to_owned() + &mesh::wgsl_constants() + &hall::wgsl_constants(&hall::HALL) + &shadow.concat() + &motions
}

fn link(entry: Module) -> String {
    let mut linked = Vec::new();
    add_with_imports(entry, &mut Vec::new(), &mut linked);
    linked.iter().map(|(module, body)| format!("{MARKER}{}\n{body}", module.file_name())).collect()
}

/// Appends `module` to `linked` after the modules it imports, unless it is
/// there already. `path` holds the modules being visited, to catch cycles.
fn add_with_imports(module: Module, path: &mut Vec<Module>, linked: &mut Vec<(Module, String)>) {
    if linked.iter().any(|(done, _)| *done == module) {
        return;
    }
    assert!(!path.contains(&module), "shaders/{}: import cycle through {path:?}", module.file_name());
    path.push(module);
    let (imports, body) = split_imports(module);
    for import in imports {
        add_with_imports(import, path, linked);
    }
    path.pop();
    linked.push((module, body));
}

/// The modules `module` imports, and its text with each import line blanked
/// so that the line numbers stay the same.
fn split_imports(module: Module) -> (Vec<Module>, String) {
    let mut imports = Vec::new();
    let mut body = String::new();
    let mut statement: Option<String> = None;
    for line in module.source().lines() {
        if statement.is_none() && !line.starts_with("import ") {
            body.push_str(line);
            body.push('\n');
            continue;
        }
        let text = statement.get_or_insert_with(String::new);
        text.push_str(line);
        body.push('\n');
        if line.trim_end().ends_with(';') {
            imports.push(imported_module(module, text));
            statement = None;
        }
    }
    assert!(statement.is_none(), "shaders/{}: an import statement has no `;`", module.file_name());
    (imports, body)
}

fn imported_module(module: Module, statement: &str) -> Module {
    let path = statement.trim_start_matches("import").trim_start();
    let name = path.strip_prefix("package::").and_then(|rest| rest.split_once("::")).map(|(name, _)| name);
    name.and_then(Module::named).unwrap_or_else(|| {
        panic!("shaders/{}: unsupported import `{statement}`; use `import package::<module>::…;`", module.file_name())
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn shader_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("shaders")
    }

    /// Where a line of a linked shader comes from: the file and its line.
    fn origin(wgsl: &str, line_number: usize) -> String {
        let lines: Vec<&str> = wgsl.lines().collect();
        (0..line_number.min(lines.len()))
            .rev()
            .find_map(|index| {
                let file = lines[index].strip_prefix(MARKER)?;
                Some(format!("shaders/{file}:{}", line_number - 1 - index))
            })
            .unwrap_or_else(|| format!("linked line {line_number}"))
    }

    /// Parses and validates a linked shader the way wgpu does on a device
    /// without optional features.
    fn naga_errors(shader: Shader) -> Option<String> {
        let wgsl = shader.wgsl();
        let capabilities = naga::valid::Capabilities::empty();
        let mut options = naga::front::wgsl::Options::new();
        options.capabilities = capabilities;
        let report = |line: Option<u32>, message: String| {
            let place = line.map_or_else(|| "unknown line".to_owned(), |line| origin(&wgsl, line as usize));
            format!("{} shader, {place}: {message}", shader.name())
        };
        let module = match naga::front::wgsl::Frontend::new_with_options(options).parse(&wgsl) {
            Ok(module) => module,
            Err(error) => {
                let line = error.location(&wgsl).map(|location| location.line_number);
                return Some(report(line, error.emit_to_string(&wgsl)));
            }
        };
        let mut validator = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), capabilities);
        validator.validate(&module).err().map(|error| {
            let line = error.location(&wgsl).map(|location| location.line_number);
            report(line, error.emit_to_string(&wgsl))
        })
    }

    #[test]
    fn naga_accepts_every_linked_shader() {
        let errors: Vec<String> = Shader::ALL.into_iter().filter_map(naga_errors).collect();
        assert!(errors.is_empty(), "naga rejects shaders:\n\n{}", errors.join("\n\n"));
    }

    #[test]
    fn constants_file_matches_rust() {
        let path = shader_dir().join(Module::Constants.file_name());
        let expected = constants();
        if std::env::var_os("UPDATE_SHADER_CONSTANTS").is_some() {
            std::fs::write(&path, &expected).expect("write the constants file");
        }
        let actual = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            actual == expected,
            "{} is out of date. Rewrite it with:\n  UPDATE_SHADER_CONSTANTS=1 cargo test -p paper-render constants_file",
            path.display()
        );
    }

    #[test]
    fn every_shader_file_is_a_module() {
        let mut on_disk: Vec<String> = std::fs::read_dir(shader_dir())
            .expect("read shaders/")
            .map(|entry| entry.expect("read shaders/").file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".wgsl") || name.ends_with(".wesl"))
            .collect();
        on_disk.sort();
        let mut known: Vec<String> = Module::ALL.iter().map(|module| module.file_name().to_owned()).collect();
        known.sort();
        assert_eq!(on_disk, known, "every file under shaders/ needs an entry in `Module`");
    }

    #[test]
    fn a_linked_shader_holds_each_module_once_after_its_imports() {
        let wgsl = Shader::Paper.wgsl();
        let files: Vec<&str> = wgsl.lines().filter_map(|line| line.strip_prefix(MARKER)).collect();
        assert_eq!(files, ["constants.wgsl", "display.wgsl", "frame.wesl", "light.wesl", "noise.wgsl", "paper.wesl"]);
        assert!(!wgsl.lines().any(|line| line.starts_with("import ")));
    }

    #[test]
    fn a_line_of_a_linked_shader_maps_back_to_its_file() {
        let wgsl = Shader::Lines.wgsl();
        let (index, _) = wgsl.lines().enumerate().find(|(_, line)| line.starts_with("struct LineIn")).unwrap();
        let file_line =
            include_str!("../shaders/lines.wesl").lines().position(|line| line.starts_with("struct LineIn"));
        assert_eq!(origin(&wgsl, index + 1), format!("shaders/lines.wesl:{}", file_line.unwrap() + 1));
    }
}
