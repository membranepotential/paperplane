# paper-render

The wgpu renderer: it draws a folded plane in the timber hall, with overlay lines and the egui panels on top, into a window or into an image in memory. `paper-app` uses it for the window; tests and tools use it headless. It depends on `paper-fold` (for `PlaneGeometry`) and `paper-geom`, and on wgpu 30, egui 0.38 and egui-wgpu.

The renderer stays within WebGL2, so the same code runs natively, in browsers with WebGPU and in browsers with only WebGL2. The reasons for the look and the passes are in [rendering](../../docs/rendering/README.md) (decisions D14 and D15).

## Architecture

| Module | Content |
| --- | --- |
| `gpu` | `Gpu` (adapter, device, queue), `WindowSurface`, `GpuError` |
| `renderer` | `Renderer`: the GPU state and the three render passes; `UiFrame`; `SceneTexture` |
| `scene` | What one frame shows, as plain data: `Scene`, `PlacedPlane`, `Pose`, `Exaggeration`, `OverlayLine`, `LinePattern`, `Colour`; and `Setting`, where the scene takes place |
| `camera` | `Camera` (eye, target, field of view) and `OrbitCamera`, which input drives |
| `mesh` | The paper mesh: each panel of a `PlaneGeometry` becomes two faces, rims on its free edges and joints to the panels it meets at creases (see [Paper mesh](#paper-mesh)) |
| `hall` | The hall's size (`HALL`), its mesh and its materials; the workbench (`BENCH`) and its mesh |
| `image` | `RgbaImage`, a rendered picture in memory, and saving it as PNG |
| `shader` | `Shader`: links the files under `shaders/` into the WGSL each pipeline compiles |

Main types:

- **`Gpu`** is the connection to the GPU, one per program. `Gpu::headless` needs no window; `Gpu::with_window` also returns the `WindowSurface` of a window the application created. This crate knows nothing about windows otherwise. `Gpu::max_texture_side` is the largest width or height of a texture the device supports.
- **`Scene`** is everything one frame shows: a `Camera`, an optional `PlacedPlane` (geometry, `Pose` and `Exaggeration` of the paper thickness) and a slice of `OverlayLine`s. The caller builds it every frame. Positions are `f64` in the world frame: `+X` down the hall, `+Y` up, `+Z` to the thrower's right, the floor at `Y = 0`.
- **`Renderer`** holds pipelines, buffers and targets. `render_to_surface` draws a `Scene` and an optional `UiFrame` (egui output) into a window; `render_to_image` draws a `Scene` into an `RgbaImage`. `set_max_pixels_per_point` caps the resolution of the scene on dense screens (default `Renderer::DEFAULT_MAX_PIXELS_PER_POINT`, 2): on a phone with 3 pixels per point the scene is drawn at two thirds of the resolution and scaled up, while the egui panels stay sharp.
- **`Ghost`** is a translucent copy of a folded plane in the interface's ghost style, for the fold preview: where the flap will lie after the fold. It has its own pose, a fill colour with an opacity and an opaque outline along every edge and fold, all shown on screen as given, like an overlay line. `Renderer::set_ghost` shows it in every scene from then on, until it is set to `None`; it is state of the renderer because `Scene` cannot gain a field without breaking the callers that build it. The ghost casts no shadow, hides nothing, and shows over paper it lies on.
- **`SceneTexture`** is a picture of a scene that stays on the GPU, where egui shows it without reading it back: `Renderer::create_scene_texture` makes one, `Renderer::render_to_texture` draws a `Scene` into it as often as needed, and `SceneTexture::id` is the `egui::TextureId` to show it with. `Renderer::free_scene_texture` frees it. This gives the browser, where reading pixels back is asynchronous, the pictures of the plane gallery, and the fold preview its magnified view: the same scene with a second camera. The renderer keeps the render targets of the last three sizes it drew, so drawing a texture between the frames of a window costs no new targets.
- **`OverlayLine`** is one straight segment drawn over the scene, with round caps, soft edges and a width in physical pixels. A segment whose ends coincide draws a dot, such as a snap mark. Its colour shows on screen exactly as given (an 8-bit sRGB colour comes back as the same 8 bits), not lit and not tone mapped, so the 3D view can use the interface's colours. Colours too bright and saturated for the tone mapping to reach keep their hue and lose brightness: pure red shows as 0.76 red. `OverlayLine::with_pattern` breaks a line up into dashes (`LinePattern::Dashed`, for valley folds) or dashes and dots (`LinePattern::DashDot`, for mountain folds), with dashes of a length in metres.
- **`Quality`** says how much work the renderer spends on each pixel: `Quality::High` (the default: soft shadows from 16 comparisons, 8 for the hall's, 4× multisampling where the GPU supports it, haze) or `Quality::Low` for weak GPUs (the scene at three quarters of the width and height while the interface stays sharp, shadows from 4 and 2 comparisons, no multisampling, no haze). `Renderer::set_quality` chooses it and builds the pipelines anew, since the sample count is part of them; the rest reaches the shaders in the frame uniform. On an Intel UHD 630 at 1280×800 the low quality takes 5.5 to 6.5 ms per frame against 11 to 14 ms (the integrated GPU varies by that much between runs); on a GeForce GTX 1650 0.5 to 1 ms against 1.1 to 1.5 ms.
- **`Setting`** says where the scene takes place: `Setting::Hall` (the default, the empty hall) or `Setting::Workbench`, the hall with a workbench behind the throw line: a green cutting mat with a centimetre grid on a birch table, under a warm lamp. `Renderer::set_setting` chooses it; it holds until changed, since `Scene` has no field for it. `Setting::work_surface` returns where a flat packet lies on the mat (`None` in the hall), so the app places the packet and aims the Fold step's camera there.
- **`Shader`** names the four shaders. `Shader::wgsl` returns the WGSL text the renderer compiles.

How a `Scene` becomes a frame: the renderer rebuilds the paper mesh only when the geometry or the exaggeration changes (and keeps its slow part while only the shape changes, see [Paper mesh](#paper-mesh)), writes the overlay lines into an instance buffer and the camera, light and plane pose into the frame uniform. Then it records three passes:

```text
 arches, purlins,
 plane ──▶ 1 shadows ──▶ shadow atlas (2048², Depth32Float)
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

Show a picture of the scene in an egui panel, also in the browser: draw it into a scene texture before the frame, and show the texture's id with `egui::Image`. A round magnified view is the same image with corners as round as it is wide.

```rust,no_run
use paper_render::{Gpu, Renderer, Scene, SceneTexture};

fn picture(gpu: &Gpu, renderer: &mut Renderer, scene: &Scene) -> SceneTexture {
    let side = 320.min(gpu.max_texture_side());
    let texture = renderer.create_scene_texture(gpu, [side, side]);
    renderer.render_to_texture(gpu, scene, &texture);
    texture
}

fn show(ui: &mut egui::Ui, texture: &SceneTexture) {
    let size = egui::vec2(160.0, 160.0);
    let image = egui::Image::new(egui::load::SizedTexture::new(texture.id(), size)).corner_radius(80);
    ui.add(image);
}
```

To check the look by eye, the example `look` renders a fixed set of views into a folder: the flat packet, the shaped plane close up, the throw view, a plane 60 m down the hall, a plane low over the floor (its shadow and the blob below it), stacks of many layers, a phone-sized picture, and the shaped dart from above and from four sides (`sym-*.png`), where a symmetric plane must look symmetric:

```sh
cargo run --release -p paper-render --example look -- <folder>
```

Show the Fold step on the workbench: put the packet on the mat.

```rust,no_run
# use paper_geom::DVec3;
# use paper_render::{Pose, Renderer, Setting};
# fn place(renderer: &mut Renderer) -> Pose {
let setting = Setting::Workbench;
renderer.set_setting(setting);
let spot = setting.work_surface().unwrap_or(DVec3::new(1.2, 0.002, 0.0));
Pose::at(spot)
# }
```

Add overlay lines, for example a red line along the throw, and a mountain fold as a dash-dotted line with 12 mm dashes:

```rust
use paper_geom::DVec3;
use paper_render::{Colour, LinePattern, OverlayLine};

let line = OverlayLine {
    from: DVec3::new(0.0, 1.0, 0.0),
    to: DVec3::new(5.0, 1.2, 0.0),
    colour: Colour::from_srgb8(200, 40, 30),
    width: 3.0,
};
assert!(line.colour.r > line.colour.g);

let crease = OverlayLine { from: DVec3::new(1.2, 0.003, -0.1), to: DVec3::new(1.2, 0.003, 0.1), ..line };
let pieces: Vec<OverlayLine> = crease.with_pattern(LinePattern::DashDot, 0.012);
assert!(pieces.len() > 1);
```

Get the WGSL of a shader as the renderer compiles it, for a tool that checks it:

```rust
use paper_render::Shader;

let wgsl = Shader::Lines.wgsl();
assert!(wgsl.contains("struct Frame"));
assert!(!wgsl.contains("import package::"));
```

## Paper mesh

`PaperMesh::build` turns a `PlaneGeometry` into triangles. Each panel gets:

- **Two faces**, one on each side of the paper, half the shown thickness away from the panel's middle plane. Each face is a fan around the panel's centre, so each triangle touches one edge and the distance to that edge (`edge_distance`) is linear across it. The fan is cut where other layers of the same stack begin and end, so each piece carries how many layers lie there (`layers`) and how far it is from the nearest layer lying on this face (`covered`).
- **A rim** on each part of an edge that no other panel continues: a flat wall on a sheet edge, a half-round on a crease whose partner is missing.
- **A joint** to each panel that continues one of its creases on the paper. For each side of the paper it is a curve from this face to the face of the other panel that shows the same side, so a fold pressed flat becomes a half circle and a step between layers a short ramp. Walls close the joint's ends.

**Exaggeration spreads each stack from one height.** With `Exaggeration` above 1 each panel is drawn thicker, and the layers that lie on each other move apart so that they still touch and never cross. A stack is a set of parallel panels that overlap or meet at a crease (a fold pressed flat, a layer stepping over the edge of another, a flat layer cut in pieces). It grows from one height, its anchor: the height of the plane frame's origin, or the middle of the stack's layer nearest to it when the plane through the origin misses the stack. Each layer moves away from the anchor by `(factor − 1)` times the paper that lies between the anchor and its middle.

What follows from the rule:

- A single layer does not move.
- Gaps between separate parts of a stack keep their width.
- A dart's keel, which the plane through the origin cuts, grows to both sides alike.
- A flat packet, whose origin lies at its base, keeps its lowest layer in place and grows upward. Its lowest face sinks by half the extra thickness, 0.15 mm at a factor of 4.
- A plane that is mirror-symmetric about a plane through its origin stays symmetric, because the rule uses only where the panels lie, not their ranks in the flat packet.
- Joints follow the panels they join, so they stay closed.

**Stacking.** Finding the layers that overlap and the creases that continue each other is the slow part: for a plane of a thousand panels a noticeable fraction of a second. It depends only on the panels on the paper and where the panels of a stack lie relative to each other, which shaping keeps (it turns whole stacks about hinges). So the renderer keeps it (`Stacking` in `mesh.rs`) and reuses it while `Stacking::fits` the new geometry; then a new mesh takes a few milliseconds. A stack that forms only by shaping, when two separate parts come to lie on each other, is not noticed until the folds change.

## Render passes

| Pass | Shader, entry points | Draws | Target and format |
| --- | --- | --- | --- |
| 1 shadows | `hall`: `vs_shadow`, then `paper`: `vs_shadow`; no fragment stage | The depth seen from the sun of the hall's arches and purlins (and the workbench in its setting), into the hall's map: a box around the whole hall. Then the plane's, into the plane's map: a box 40 m deep, centred on the plane and fitted to it with a margin of 6 cm. | The shadow atlas, 2048 × 2048, `Depth32Float`: the hall's map in the top half (2048 × 1024), the plane's in the square below it at the left (1024 × 1024) |
| 2 scene | `hall`, `paper`, `ghost` (`vs_ghost`, `fs_ghost`), then `lines` (six vertices per line instance): `vs_main`, `fs_main` | The hall (and the workbench in its setting), then the plane, lit and shadowed, in linear light times `EXPOSURE`; then the ghost, blended by its opacity and tested against the depth but not writing it, lifted toward the camera so it shows over paper it lies on; then the overlay lines, tested against the depth but not writing it, blended by their coverage | HDR colour `Rgba16Float` (`Rgba8UnormSrgb` where the GPU cannot render to it), 4× multisampled at `Quality::High` where supported and resolved at the end of the pass; depth `Depth32Float`, reversed (cleared to 0, compare `Greater`), not stored. The size is the output's, reduced by the resolution cap and, at `Quality::Low`, to three quarters. |
| 3 present | `present`: `vs_main`, then `fs_main` (into a window or an image) or `fs_encoded` (into a scene texture); one triangle over the screen | Tone mapping and vignette, then the egui panels (not into a scene texture) | The output: the window's surface format, or `Rgba8UnormSrgb` (`Renderer::IMAGE_FORMAT`) for images, both viewed as sRGB so the hardware applies the sRGB curve; or `Rgba8Unorm` for a scene texture, as egui-wgpu samples it, where `fs_encoded` applies the curve because WebGL2 cannot view such a texture as sRGB |

Bind groups:

| Group, binding | WGSL name, file | Content | Used by |
| --- | --- | --- | --- |
| 0, 0 | `frame`, `frame.wgsl` | Uniform `Frame`: `view_proj`, `light_view_proj` (world to the plane's shadow map), `plane_model` (plane frame to world), `camera_position`, `sun_direction`, `viewport` (width, height, 1/width, 1/height in pixels), `paper` (x: shown thickness, y: width of the darkened band beside a layer, `cover_band` in `mesh.rs`; metres), `hall_light_view_proj` (world to the hall's shadow map), `shadow` (half the side of the plane's map, its texel, width and height of the hall's map; metres), `plane_centre` and `plane_half` (the axis-aligned box around the plane in the world), `lamp` (the workbench lamp's position, and its strength: 1 in `Setting::Workbench`, else 0). Rust: `FrameUniform` in `renderer.rs` | shadows, scene, overlay |
| 1, 0 | `shadow_map`, `light.wesl` | The shadow atlas, `texture_depth_2d`. One texture for both maps: with two depth textures in this group, wgpu 30 on OpenGL read each map in place of the other. | scene |
| 1, 1 | `shadow_sampler`, `light.wesl` | Comparison sampler for it | scene |
| 0, 0 | `hdr`, `present.wesl` | The resolved HDR texture | present |
| 0, 1 | `hdr_sampler`, `present.wesl` | Linear filter, which scales the scene up when the resolution cap made it smaller | present |

## Shaders

The files under `shaders/` are [WESL](https://wesl-lang.dev/) modules: WGSL plus `import` statements between files. A file that imports something is `.wesl`; a file that imports nothing stays `.wgsl`. `wesl.toml` next to `Cargo.toml` tells wgsl-analyzer where the modules are, so the editor resolves every imported name.

### Files

| File | What it holds | Imports |
| --- | --- | --- |
| `paper.wesl` | The paper: matt, warm white front, cooler back, darker cut edges; fibre grain, speckle and clouds in paper coordinates. A valley seen from its inside shows a dark groove and a shade that deepens as the fold closes and reaches 4.5 cm from the crease, so the inner faces of a dart's keel are darker; a mountain shows a light crest with a fine dark core. Beside the edge of a layer lying on a face the face darkens in a narrow soft band, a contact line that separates stacked layers of the same colour; on rims a fine line marks where layers meet. Light wraps only slightly around the terminator, so faces at different angles to the sun differ, and shines through the sheet, less through each further layer. Also `vs_shadow` for the shadow pass, and the ghost: `vs_ghost` places the mesh with the ghost's pose, `fs_ghost` draws the ghost's fill, shaded a little by the sun so its shape reads, and its outline 1 pixel to each side of every edge and on the cut edges, undoing the tone mapping as overlay lines do. | `constants`, `display`, `frame`, `light`, `noise` |
| `hall.wesl` | The hall: oak parquet, a little less orange than raw oak so it stays calm beside the interface; walnut distance marks (a line every metre across the 6 m lane, wider every 5 m with the distance in seven-segment digits 1.7 m long inside the lane, ending 0.25 m left of its middle: under the line of sight of the app's throw camera, so a phone in portrait shows them, and clear of the plane's shadow; across the hall every 10 m), thin lines along the lane's edges, and the throw line as a pale maple inlay between walnut edges; walls and roof boards painted in the interface's cool pale tones (the D18 grid's grey-green and the paper's white, darkened), so the warm floor and the glulam arches stand out against them; rafters every 1.5 m, skylights, and a window at the far end dimmed to a pale sky; on the floor, soft bright patches where the sun shines through a skylight (`skylight_patch`: the floor point traced toward the sun to the ridge, one patch per bay, beside the lane on the side away from the sun); the workbench's birch table and its cutting mat (deep green, a centimetre grid that is stronger every 5 cm, two 45° lines, a plain border). All patterns are procedural, in world coordinates. Also `vs_shadow` for the hall's shadow map. | `constants`, `frame`, `light`, `noise` |
| `lines.wesl` | Overlay lines as quads one pixel wider than the line on every side, lifted a little toward the camera so fold lines on the paper win the depth test. The fragment measures its distance in pixels to the segment, which gives round caps and a soft edge one pixel wide, and outputs the colour that the present pass turns back into the given one (`pbr_neutral_inverse`, divided by the `vignette`). | `display`, `frame` |
| `present.wesl` | Tone mapping with a soft vignette. The exposure is applied by the scene shaders, not here. `fs_main` leaves the sRGB curve to the output's view; `fs_encoded` applies it, for a scene texture. | `display` |
| `display.wgsl` | From the scene's light to the display: `pbr_neutral` (Khronos PBR Neutral tone mapping), its inverse `pbr_neutral_inverse`, `srgb_encode` (the sRGB curve), and `vignette`. | none |
| `light.wesl` | Shared light: the plane's soft sun shadow (`sun_visibility`, 16 comparisons at `Quality::High` and 4 at `Quality::Low`, the penumbra widening with the distance behind the plane), the faint wide shadows of arches and purlins (`hall_visibility`, 8 comparisons, 2 at `Quality::Low`), a soft dark blob below the plane on surfaces facing up so that its height reads (`contact_shadow`: the plane's outline seen straight up while it is close, an ellipse under its box once it is higher), sky and bounce light (`ambient`), the skylights as a line light (`skylight`), the workbench's warm lamp, shining down from a shade (`lamp_light`), haze (`apply_haze`, thin enough that a plane 60 m away keeps its contrast; off at `Quality::Low`) and the light colours. Each surface tests its shadow a few texels of the map off itself, so the offsets follow the maps' resolution. | `constants`, `frame`, `noise` |
| `frame.wgsl` | The per-frame uniform `Frame` and its binding; it includes the ghost's pose and colours and what the `Quality` sets in the shaders. | none |
| `noise.wgsl` | Hashes, value noise, `fbm`, `detail_fade` (fades patterns finer than a pixel) and `pixel_noise`. | none |
| `constants.wgsl` | The constants generated from Rust, see below. Generated; do not edit. | none |

### Vertex inputs

| Shader | Location | Name | Type | Rust |
| --- | --- | --- | --- | --- |
| `paper` | 0 | `position` | `vec3<f32>` | `PaperVertex::position`, plane frame, metres |
| | 1 | `normal` | `vec3<f32>` | `PaperVertex::normal` |
| | 2 | `paper` | `vec2<f32>` | `PaperVertex::paper`, paper coordinates in metres |
| | 3 | `edge_distance` | `f32` | On faces: distance to the one panel edge the triangle touches, metres. On rims: 0 to 1 across the rim, from the face along the normal |
| | 4 | `crease` | `f32` | 1 if that edge is a crease that bends, 0 for a sheet edge or a step between layers |
| | 5 | `bend` | `f32` | The crease's angle over π: positive where the face is on the outside of the fold (a ridge), negative on the inside (a groove) |
| | 6 | `layers` | `f32` | Layers of paper at this point of the stack, this one included |
| | 7 | `covered` | `f32` | Distance to the nearest layer lying on this face, at most the band `frame.paper.y`; 0 under one |
| | 8 | `surface` | `f32` | `SURFACE_FRONT`, `SURFACE_BACK` or `SURFACE_RIM` |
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
| `MATERIAL_FLOOR`, `_WALL`, `_CEILING`, `_BEAM`, `_SKYLIGHT`, `_END_WALL`, `_WINDOW`, `_BENCH`, `_MAT` | `i32` | `Material::code` in `hall.rs` | `hall.wesl` |
| `MAT_CENTRE_X`, `MAT_CENTRE_Z`, `MAT_HALF_X`, `MAT_HALF_Z` | `f32` | `BENCH` in `hall.rs` | `hall.wesl` |
| `HALL_START`, `HALL_END`, `HALL_HALF_WIDTH` | `f32` | `HALL` in `hall.rs` | `hall.wesl` |
| `HALL_RIDGE_HEIGHT` | `f32` | `HALL.ridge_height()` | `hall.wesl`, `light.wesl` |
| `SHADOW_DEPTH`, `SHADOW_SOFTNESS` | `f32` | Constants in `renderer.rs` | `light.wesl` |
| `SHADOW_ATLAS_SIZE`, `HALL_SHADOW_HEIGHT`, `PLANE_SHADOW_SIZE` | `f32` | Constants in `renderer.rs`: the atlas and where each map lies in it | `light.wesl` |
| `EXPOSURE` | `f32` | `EXPOSURE` in `renderer.rs` | `hall.wesl`, `paper.wesl`: each scales its output by it, so an 8-bit target clips only highlights |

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
| Unit tests in `mesh.rs`, `camera.rs`, `hall.rs`, `scene.rs` | The paper mesh (orientation, layers above the first, panels facing down, crease flags and bend signs, the edge distance, layer counts, the darkened band, every plane of the fold corpus, the reused stacking; a mirror-symmetric plane gives a mirror-symmetric mesh, checked on every preset and corpus plane whose paper is symmetric; no vertex lies farther from the panels than the exaggerated stacks reach), the camera math, the hall's geometry (every triangle faces outward and stays inside; the workbench is closed boxes), the scene types and line patterns |
| `image_test.rs` | Renders headless and checks the pictures by content, with a tolerance for GPU differences: the dart's lit wing and its shadow; overlay dots on the correct side of the picture (not mirrored) in the exact 8-bit colours they were given; the workbench's dark green mat with its grid under a sheet, and the oak floor in the same place without it; a scene texture that holds the same picture as an image of the scene, within 2 steps of 8 bits, and that egui shows in a panel unchanged; a ghost that covers the floor by about its opacity, has an outline, leaves the real plane alone and leaves no trace once cleared; the low quality, whose picture stays close to the high one's, and the high one unchanged after a switch; a stack of nine layers seen edge-on, which grows with the exaggeration and shows its folds as bands; the classic dart seen from straight above and from straight ahead, turned so that the sun lies in its plane of symmetry, whose silhouette and brightness equal their mirror images. Skips with a message when there is no GPU adapter. Set `PAPER_RENDER_TEST_IMAGES` to a folder to keep the pictures. |
| `shader.rs` | The naga check of every linked shader, the generated constants file, and the linker |
| `frame_time_test.rs` | Ignored by default. Draws two scenes 300 times each at both quality levels into an offscreen target and prints the mean time per frame: `cargo test --release -p paper-render frame_time -- --ignored --nocapture` (add `WGPU_BACKEND=gl` for OpenGL; on a laptop with two GPUs, `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.json` or, with OpenGL, `__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json` picks the Intel one) |
| Doc tests | The examples in this README |
| `web-tests/tests/shaders.spec.ts` | Chromium's compiler on every linked shader, on its software adapter. It writes the shaders with `cargo run -p paper-render --example write_shaders -- <folder>`. |
