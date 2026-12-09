# paper-render

The wgpu renderer: it draws a folded plane in the timber hall, with overlay lines and the egui panels on top, into a window or into an image in memory. `paper-app` uses it for the window; tests and tools use it headless. It depends on `paper-fold` (for `PlaneGeometry`) and `paper-geom`, and on wgpu 30, egui 0.38 and egui-wgpu.

The renderer stays within WebGL2, so the same code runs natively, in browsers with WebGPU and in browsers with only WebGL2. The reasons for the look and the passes are in [rendering](../../docs/rendering/README.md) (decisions D14 and D15).

## Architecture

| Module | Content |
| --- | --- |
| `gpu` | `Gpu` (adapter, device, queue), `WindowSurface`, `GpuError` |
| `renderer` | `Renderer`: the GPU state and the four render passes; `UiFrame` |
| `scene` | What one frame shows, as plain data: `Scene`, `PlacedPlane`, `Pose`, `Exaggeration`, `OverlayLine`, `Colour` |
| `camera` | `Camera` (eye, target, field of view) and `OrbitCamera`, which input drives |
| `mesh` | The paper mesh: each panel of a `PlaneGeometry` becomes a front face, a back face and a rim |
| `hall` | The hall's size (`HALL`), its mesh and its materials |
| `image` | `RgbaImage`, a rendered picture in memory, and saving it as PNG |
| `shader` | `Shader`: links the files under `shaders/` into the WGSL each pipeline compiles |

Main types:

- **`Gpu`** is the connection to the GPU, one per program. `Gpu::headless` needs no window; `Gpu::with_window` also returns the `WindowSurface` of a window the application created. This crate knows nothing about windows otherwise.
- **`Scene`** is everything one frame shows: a `Camera`, an optional `PlacedPlane` (geometry, `Pose` and `Exaggeration` of the paper thickness) and a slice of `OverlayLine`s. The caller builds it every frame. Positions are `f64` in the world frame: `+X` down the hall, `+Y` up, `+Z` to the thrower's right, the floor at `Y = 0`.
- **`Renderer`** holds pipelines, buffers and targets. `render_to_surface` draws a `Scene` and an optional `UiFrame` (egui output) into a window; `render_to_image` draws a `Scene` into an `RgbaImage`. `set_max_pixels_per_point` caps the resolution of the scene on dense screens (default `Renderer::DEFAULT_MAX_PIXELS_PER_POINT`, 2): on a phone with 3 pixels per point the scene is drawn at two thirds of the resolution and scaled up, while the egui panels stay sharp.
- **`Shader`** names the four shaders. `Shader::wgsl` returns the WGSL text the renderer compiles.

How a `Scene` becomes a frame: the renderer rebuilds the paper mesh only when the geometry or the exaggeration changes, writes the overlay lines into an instance buffer and the camera, light and plane pose into the frame uniform. Then it records three passes:

```text
 plane ──▶ 1 shadow ──▶ shadow map (2048², Depth32Float)
                              │
 hall, plane,                 ▼
 overlay lines ──▶ 2 scene ──────▶ HDR colour (resolved; multisampled colour and depth are not stored)
                                          │
 egui panels ──▶ 3 present ◀──────────────┘ ──▶ window or image
```

D15 names four passes, with the overlay as a pass of its own. The overlay lines are drawn last in the scene pass instead, so that the multisampled colour and depth stay on the chip of a tiled GPU (as in phones) and are never written to memory and read back.

## Usage

Render the dart fixture to a PNG, without a window. This needs a GPU adapter (a software one will do), so the example is compiled but not run as a test:

```rust,no_run
use paper_geom::{Angle, DVec3};
use paper_render::{Camera, Exaggeration, Gpu, PlacedPlane, Pose, Renderer, Scene};

let gpu = pollster::block_on(Gpu::headless())?;
let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);

let geometry = paper_fold::fixtures::dart();
let plane = PlacedPlane { geometry: &geometry, pose: Pose::at(DVec3::new(0.0, 1.0, 0.0)), exaggeration: Exaggeration::NONE };
let camera = Camera { eye: DVec3::new(-0.5, 1.3, 0.0), target: DVec3::Y, fov_y: Angle::from_degrees(50.0) };
let scene = Scene { camera, plane: Some(plane), overlay: &[] };

let image = renderer.render_to_image(&gpu, &scene, [640, 480])?;
image.save_png(std::path::Path::new("plane.png"))?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

`cargo run -p paper-app -- --screenshot <file.png>` does the same with the start view of the app.

To check the look by eye, the example `look` renders a fixed set of views into a folder: the flat packet, the shaped plane close up, the throw view, a plane 60 m down the hall, stacks of many layers and a phone-sized picture:

```sh
cargo run --release -p paper-render --example look -- <folder>
```

Add overlay lines, for example a red line along the throw:

```rust
use paper_geom::DVec3;
use paper_render::{Colour, OverlayLine};

let line = OverlayLine {
    from: DVec3::new(0.0, 1.0, 0.0),
    to: DVec3::new(5.0, 1.2, 0.0),
    colour: Colour::from_srgb8(200, 40, 30),
    width: 3.0,
};
assert!(line.colour.r > line.colour.g);
```

Get the WGSL of a shader as the renderer compiles it, for a tool that checks it:

```rust
use paper_render::Shader;

let wgsl = Shader::Lines.wgsl();
assert!(wgsl.contains("struct Frame"));
assert!(!wgsl.contains("import package::"));
```

## Render passes

| Pass | Shader, entry points | Draws | Target and format |
| --- | --- | --- | --- |
| 1 shadow | `paper`: `vs_shadow`, no fragment stage | The plane's depth seen from the sun. The box is 1.2 m wide and 40 m deep, centred on the plane. | Shadow map, 2048 × 2048, `Depth32Float` |
| 2 scene | `hall`, `paper`, then `lines` (six vertices per line instance): `vs_main`, `fs_main` | The hall, then the plane, lit and shadowed, in linear light times `EXPOSURE`; then the overlay lines, tested against the depth but not writing it | HDR colour `Rgba16Float` (`Rgba8UnormSrgb` where the GPU cannot render to it), 4× multisampled where supported and resolved at the end of the pass; depth `Depth32Float`, reversed (cleared to 0, compare `Greater`), not stored. The size is the output's, reduced by the resolution cap. |
| 3 present | `present`: `vs_main`, `fs_main`, one triangle over the screen | Tone mapping and vignette, then the egui panels | The output: the window's surface format, or `Rgba8UnormSrgb` (`Renderer::IMAGE_FORMAT`) for images |

Bind groups:

| Group, binding | WGSL name, file | Content | Used by |
| --- | --- | --- | --- |
| 0, 0 | `frame`, `frame.wgsl` | Uniform `Frame`: `view_proj`, `light_view_proj`, `plane_model` (plane frame to world), `camera_position`, `sun_direction`, `viewport` (width, height, 1/width, 1/height in pixels). Rust: `FrameUniform` in `renderer.rs` | shadow, scene, overlay |
| 1, 0 | `shadow_map`, `light.wesl` | The shadow map, `texture_depth_2d` | scene |
| 1, 1 | `shadow_sampler`, `light.wesl` | Comparison sampler for it | scene |
| 0, 0 | `hdr`, `present.wgsl` | The resolved HDR texture | present |
| 0, 1 | `hdr_sampler`, `present.wgsl` | Linear filter, which scales the scene up when the resolution cap made it smaller | present |

## Shaders

The files under `shaders/` are [WESL](https://wesl-lang.dev/) modules: WGSL plus `import` statements between files. A file that imports something is `.wesl`; a file that imports nothing stays `.wgsl`. `wesl.toml` next to `Cargo.toml` tells wgsl-analyzer where the modules are, so the editor resolves every imported name.

### Files

| File | What it holds | Imports |
| --- | --- | --- |
| `paper.wesl` | The paper: matt, warm white, fibre grain in paper coordinates, dark lines along creases, light wrapped around the terminator and shining through the sheet. Also `vs_shadow` for the shadow pass. | `constants`, `frame`, `light`, `noise` |
| `hall.wesl` | The hall: oak parquet with inlaid distance marks, wooden walls and roof, glulam arches, skylights and the window at the far end. All patterns are procedural, in world coordinates. | `constants`, `frame`, `light`, `noise` |
| `lines.wesl` | Overlay lines as quads of constant pixel width, lifted a little toward the camera so fold lines on the paper win the depth test. | `frame` |
| `present.wgsl` | Tone mapping (Khronos PBR Neutral) with a soft vignette. The exposure is applied by the scene shaders, not here. | none |
| `light.wesl` | Shared light: soft sun shadows (`sun_visibility`), sky and bounce light (`ambient`), the skylights as a line light (`skylight`), haze (`apply_haze`) and the light colours. | `constants`, `frame`, `noise` |
| `frame.wgsl` | The per-frame uniform `Frame` and its binding. | none |
| `noise.wgsl` | Hashes, value noise, `fbm`, `detail_fade` (fades patterns finer than a pixel) and `pixel_noise`. | none |
| `constants.wgsl` | The constants generated from Rust, see below. Generated; do not edit. | none |

### Vertex inputs

| Shader | Location | Name | Type | Rust |
| --- | --- | --- | --- | --- |
| `paper` | 0 | `position` | `vec3<f32>` | `PaperVertex::position`, plane frame, metres |
| | 1 | `normal` | `vec3<f32>` | `PaperVertex::normal` |
| | 2 | `paper` | `vec2<f32>` | `PaperVertex::paper`, paper coordinates in metres |
| | 3 | `edge_distance` | `f32` | Distance to the one panel edge the triangle touches |
| | 4 | `crease` | `f32` | 1 if that edge is a crease, 0 for a sheet edge |
| | 5 | `surface` | `f32` | `SURFACE_FRONT`, `SURFACE_BACK` or `SURFACE_RIM` |
| `hall` | 0 | `position` | `vec3<f32>` | `HallVertex::position`, world frame, metres |
| | 1 | `normal` | `vec3<f32>` | `HallVertex::normal` |
| | 2 | `tangent` | `vec3<f32>` | Direction of the wood grain or the boards |
| | 3 | `material` | `f32` | One of the `MATERIAL_*` codes |
| `lines` (per instance) | 0 | `from_width` | `vec4<f32>` | Start point, and the width in physical pixels |
| | 1 | `to` | `vec4<f32>` | End point |
| | 2 | `colour` | `vec4<f32>` | Linear RGB, alpha 1 |

### Constants generated from Rust

The Rust values are the source of truth. The renderer generates the module `constants` from them at run time; `shaders/constants.wgsl` is a copy so that the editor sees the names. The test `constants_file_matches_rust` fails when the copy is out of date; this rewrites it:

```sh
UPDATE_SHADER_CONSTANTS=1 cargo test -p paper-render constants_file
```

| Constants | Type | From | Used in |
| --- | --- | --- | --- |
| `SURFACE_FRONT`, `SURFACE_BACK`, `SURFACE_RIM` | `f32` | `Surface::code` in `mesh.rs` | `paper.wesl` |
| `MATERIAL_FLOOR`, `_WALL`, `_CEILING`, `_BEAM`, `_SKYLIGHT`, `_END_WALL`, `_WINDOW` | `i32` | `Material::code` in `hall.rs` | `hall.wesl` |
| `HALL_START`, `HALL_END`, `HALL_HALF_WIDTH` | `f32` | `HALL` in `hall.rs` | `hall.wesl` |
| `HALL_RIDGE_HEIGHT` | `f32` | `HALL.ridge_height()` | `hall.wesl`, `light.wesl` |
| `SHADOW_DEPTH`, `SHADOW_HALF_EXTENT`, `SHADOW_SOFTNESS` | `f32` | Constants in `renderer.rs` | `light.wesl` |
| `EXPOSURE` | `f32` | `EXPOSURE` in `renderer.rs` | `hall.wesl`, `paper.wesl`, `lines.wesl`: each scales its output by it, so an 8-bit target clips only highlights |

### How the files become one shader

`Shader::wgsl` links a shader: first every module it imports, each once and dependencies first, then the shader itself. The import lines are removed, and each module starts with the comment `// linked from shaders/<file>` and keeps its line numbers, so an error in the linked text maps back to a file and line.

This linker supports only what the files need: `import package::<module>::<name>;` or `import package::<module>::{<name>, …};` at the start of a line, where `<module>` is a file directly in `shaders/`. It does not rename anything, so a name must be unique across the modules one shader links. To add a file, add it to `Module` in `src/shader.rs`; a test fails while a file under `shaders/` is missing there.

### Linting

```sh
tools/lint-shaders                  # all checks; exits non-zero on any finding
tools/lint-shaders --only analyzer  # only the editor's checks, in under a second
tools/lint-shaders --fix            # format the files first
```

It runs three checks:

| Check | What it catches |
| --- | --- |
| `analyzer` | wgsl-analyzer, the language server of the editor, over every shader file: unknown names, type errors, `^` mixed with `*`, its built-in naga on `.wgsl` files, and formatting |
| `naga` | `cargo test -p paper-render --lib shader::`: naga 30, the version wgpu uses, parses and validates every linked shader |
| `chromium` | `web-tests/tests/shaders.spec.ts`: Chromium's compiler (Tint) compiles every linked shader. Only it catches some errors of the WGSL specification, for example a derivative in non-uniform control flow. |

The script finds wgsl-analyzer through `$WGSL_ANALYZER`, `PATH` or Neovim's mason folder. Editors need two things beyond `wesl.toml`: treat `.wesl` files as WGSL, and set the server option `diagnostics.external.naga.version` to `"0.30"`.

## Testing

```sh
cargo test -p paper-render
cd web-tests && pnpm exec playwright test tests/shaders.spec.ts
```

| Tests | What they cover |
| --- | --- |
| Unit tests in `mesh.rs`, `camera.rs`, `hall.rs`, `scene.rs` | The paper mesh, the camera math, the hall's geometry (every triangle faces outward and stays inside), the scene types |
| `image_test.rs` | Renders the dart headless and checks the mean colour of the lit wing and of its shadow, with a tolerance for GPU differences. Skips with a message when there is no GPU adapter. |
| `shader.rs` | The naga check of every linked shader, the generated constants file, and the linker |
| `frame_time_test.rs` | Ignored by default. Draws two scenes 300 times each into an offscreen target and prints the mean time per frame: `cargo test --release -p paper-render frame_time -- --ignored --nocapture` (add `WGPU_BACKEND=gl` for OpenGL) |
| Doc tests | The examples in this README |
| `web-tests/tests/shaders.spec.ts` | Chromium's compiler on every linked shader, on its software adapter. It writes the shaders with `cargo run -p paper-render --example write_shaders -- <folder>`. |
