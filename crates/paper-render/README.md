# paper-render

The wgpu renderer: it draws a folded plane in the timber hall, with overlay lines and the egui panels on top, into a window or into an image in memory. `paper-app` uses it for the window; tests and tools use it headless. It depends on `paper-fold` (for `PlaneGeometry`) and `paper-geom`, and on wgpu 30, egui 0.38 and egui-wgpu.

The renderer stays within WebGL2, so the same code runs natively, in browsers with WebGPU and in browsers with only WebGL2. The reasons for the look and the passes are in [rendering](../../docs/rendering/README.md) (decisions D14 and D15).

## Architecture

| Module | Content |
| --- | --- |
| `gpu` | `Gpu` (adapter, device, queue), `WindowSurface`, `GpuError` (no device at start), `RenderError` (what the GPU reported later), `FrameOutcome` and `SkipReason` (whether a window got its frame) |
| `renderer` | `Renderer`: the GPU state and the three render passes (`mod.rs`); `UiFrame`; `SceneTexture`. Its parts are listed in [Modules of mesh and renderer](#modules-of-mesh-and-renderer) |
| `scene` | What one frame shows, as plain data: `Scene`, `PlacedPlane`, `Pose`, `Exaggeration`, `OverlayLine`, `LinePattern`, `Colour`; and `Setting`, where the scene takes place |
| `camera` | `Camera` (eye, target, field of view) and `OrbitCamera`, which input drives: its eye stays above the floor and never straight above or below its target, wherever the target is; `right` and `up` are the axes of its picture |
| `mesh` | The paper mesh: each panel of a `PlaneGeometry` becomes two faces, rims on its free edges and joints to the panels it meets at creases (see [Paper mesh](#paper-mesh)). Its parts are listed in [Modules of mesh and renderer](#modules-of-mesh-and-renderer); `tests.rs` holds the tests of the whole mesh |
| `hall` | The hall's mesh and its materials, built from `HALL` of `paper-geom` (D93), and `hall_triangles` for the test that the flight ends on it; the workbench (`BENCH`) and its mesh |
| `image` | `RgbaImage`, a rendered picture in memory, and saving it as PNG |
| `shader` | `Shader`: links the files under `shaders/` into the WGSL each pipeline compiles |

### Modules of mesh and renderer

The modules of `mesh/` and `renderer/` import each other without a cycle. Each table lists them from the bottom up: a module imports only modules above it in its table, and none imports its folder's `mod.rs`, which uses them all. The test `module_test.rs` reads the `use` lines and fails on a cycle.

| `mesh/` | Job | Imports from `mesh/` |
| --- | --- | --- |
| `flat` | Plane geometry on the paper and in a panel's own 2D frame: `PanelFrame`, `Box2`, distances to and cuts along convex outlines | none |
| `vertex` | The two vertex buffers as the GPU reads them (`PaperVertex`, `FoldShading`), the `Corner` they are made from, and the shade inside folds as a vertex holds it (`Crevice`) | none |
| `shown` | How thick the paper is drawn and the darkened band beside a layer (`Shown`); the frame uniform reads it too | none |
| `creases` | Which panel edges are the same crease of the paper (`CreaseMatch`) | `flat` |
| `covers` | Which layers of a stack lie on a panel (`Cover`), and where they lay (`CoverRef`) | `flat` |
| `crevice` | The crease line and the shade inside folds (`EdgeBend`, `ClosingFold`, `CreviceSlots`) | `creases`, `flat`, `vertex` |
| `stack` | The stacks of a plane (`stacks`), how each spreads (`Spread`, `Anchor`), and how they hang on each other at their creases (`Hanging`, D102) | `covers`, `creases`, `crevice` |
| `sag` | How far each part of a panel steps down onto the paper under it (`Sag`, D94), the strips beside creases where it does not (`held_strip`), and the stack's reach there | `covers`, `shown`, `stack`, `vertex` |
| `faces` | A panel's faces cut into pieces where the same layers lie (`FacePiece`), the seams between pieces, and their triangles with the risers between pieces that step apart | `covers`, `crevice`, `flat`, `sag`, `shown`, `vertex` |
| `edges` | Rims, caps and the joints around creases | `creases`, `crevice`, `shown`, `vertex` |
| `stacking` | The analysis of a plane's layers (`Stacking`), kept while it fits | `covers`, `creases`, `crevice`, `faces`, `flat`, `sag`, `shown`, `stack` |
| `pile` | How far each panel is drawn from where it lies (`lifts`), and `DrawnPile` | `covers`, `shown`, `stack`, `stacking` |
| `mod.rs` | `PaperMesh`: builds the mesh and follows a plane whose panels move | all |

| `renderer/` | Job | Imports from `renderer/` |
| --- | --- | --- |
| `buffers` | Vertex buffers that grow, and the overlay lines as the line shader reads them | none |
| `shadow` | The sun, the shadow atlas and its levels, the light's projections | none |
| `pipelines` | Bind group layouts, pipelines, target formats, `SceneColour` | `buffers` |
| `targets` | Render targets per size within a budget (`KeptTargets`), outputs, scene textures, reading an image back | `pipelines` |
| `frame` | The uniform block `Frame` and how a scene fills it, with what it takes from the renderer (`FrameContext`), and the block on the GPU (`FrameBlock`) | `pipelines`, `shadow` |
| `paper` | The paper meshes of the plane and the ghost on the GPU (`PaperCache`, `GhostCache`), and what they cost (`PaperWork`) | `buffers`, `frame` |
| `mod.rs` | `Renderer`: the GPU state and the three passes | all |

Main types:

- **`Gpu`** is the connection to the GPU, one per program. `Gpu::headless` needs no window; `Gpu::with_window` also returns the `WindowSurface` of a window the application created. This crate knows nothing about windows otherwise. `Gpu::max_texture_side` is the largest width or height of a texture the device supports.
- **`Scene`** is everything one frame shows: a `Camera`, an optional `PlacedPlane` (geometry, `Pose` and `Exaggeration` of the paper thickness) and a slice of `OverlayLine`s. The caller builds it every frame. Positions are `f64` in the world frame: `+X` down the hall, `+Y` up, `+Z` to the thrower's right, the floor at `Y = 0`.
- **`Renderer`** holds pipelines, buffers and targets. `render_to_surface` draws a `Scene` and an optional `UiFrame` (egui output) into a window and says whether it drew the frame (see [GPU errors](#gpu-errors)); `render_to_image` draws a `Scene` into an `RgbaImage`. `set_max_pixels_per_point` caps the resolution of the scene on dense screens (default `Renderer::DEFAULT_MAX_PIXELS_PER_POINT`, 2): on a phone with 3 pixels per point the scene is drawn at two thirds of the resolution and scaled up, while the egui panels stay sharp.
- **`Ghost`** is a translucent copy of a folded plane in the interface's ghost style, meant for a fold preview: where the flap will lie after the fold. The app does not use it at present; egui paints its fold preview over the view. It has its own pose, a fill colour with an opacity and an opaque outline along every edge and fold, all shown on screen as given, like an overlay line. `Renderer::set_ghost` shows it in every scene from then on, until it is set to `None`; it is state of the renderer because `Scene` cannot gain a field without breaking the callers that build it. The ghost casts no shadow, hides nothing, and shows over paper it lies on.
- **`SceneTexture`** is a picture of a scene that stays on the GPU, where egui shows it without reading it back: `Renderer::create_scene_texture` makes one, `Renderer::render_to_texture` draws a `Scene` into it as often as needed, and `SceneTexture::id` is the `egui::TextureId` to show it with. Dropping it frees its texture; egui forgets its id when the renderer is next used. This gives the browser, where reading pixels back is asynchronous, the pictures of the plane gallery, and the fold preview its magnified view: the same scene with a second camera. The renderer keeps render targets by the memory they take: a window keeps the targets of the one size it has and frees the old ones when it is resized; pictures (scene textures and images) keep theirs, most recently used first, up to 64 MiB together. So drawing a few textures between the frames of a window costs no new targets, and a large picture does not hold its targets for the rest of the session.
- **`OverlayLine`** is one straight segment drawn over the scene, with round caps, soft edges and a width in physical pixels. A segment whose ends coincide draws a dot, such as a snap mark. Its colour shows on screen exactly as given (an 8-bit sRGB colour comes back as the same 8 bits), not lit and not tone mapped, so the 3D view can use the interface's colours. Colours too bright and saturated for the tone mapping to reach keep their hue and lose brightness: pure red shows as 0.76 red. `OverlayLine::with_pattern` breaks a line up into dashes (`LinePattern::Dashed`, for valley folds) or dashes and dots (`LinePattern::DashDot`, for mountain folds), with dashes of a length in metres.
- **`Quality`** says how much work the renderer spends on each pixel: `Quality::High` (the default) or `Quality::Low` for weak GPUs, a cheaper picture of the same look (see [Quality levels](#quality-levels)). `Renderer::set_quality` chooses it and builds the pipelines anew, since the sample count is part of them; the rest reaches the shaders in the frame uniform.
- **`Setting`** says where the scene takes place: `Setting::Hall` (the default, the empty hall) or `Setting::Workbench`, the hall with a workbench behind the throw line: a green cutting mat with a centimetre grid on a birch table, under a warm lamp. `Renderer::set_setting` chooses it; it holds until changed, since `Scene` has no field for it. `Setting::work_surface` returns where a flat packet lies on the mat (`None` in the hall), so the app places the packet and aims the Fold step's camera there.
- **`Shader`** names the four shaders. `Shader::wgsl` returns the WGSL text the renderer compiles.

How a `Scene` becomes a frame: the renderer updates the paper mesh when the geometry or the exaggeration changes (while the panels only move, it writes their motions and a few joints, see [Paper that moves](#paper-that-moves)), writes the overlay lines into an instance buffer and the camera, light and plane pose into the frame uniform. Then it records three passes:

```text
 arches, purlins,
 plane ──▶ 1 shadows ──▶ shadow atlas (2048², Depth32Float)
                              │
 hall, plane,                 ▼
 overlay lines ──▶ 2 scene ──────▶ HDR colour (resolved; multisampled colour and depth are not stored)
                                          │
 egui panels ──▶ 3 present ◀──────────────┘ ──▶ window or image
```

The overlay lines are drawn last in the scene pass, not in a pass of their own, so that the multisampled colour and depth stay on the chip of a tiled GPU (as in phones) and are never written to memory and read back (D15).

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
use paper_render::{Gpu, RenderError, Renderer, Scene, SceneTexture};

fn picture(gpu: &Gpu, renderer: &mut Renderer, scene: &Scene) -> Result<SceneTexture, RenderError> {
    let texture = renderer.create_scene_texture(gpu, [320, 320]);
    renderer.render_to_texture(gpu, scene, &texture)?;
    Ok(texture)
}

fn show(ui: &mut egui::Ui, texture: &SceneTexture) {
    let size = egui::vec2(160.0, 160.0);
    let image = egui::Image::new(egui::load::SizedTexture::new(texture.id(), size)).corner_radius(80);
    ui.add(image);
}
```

To check the look by eye, the example `look` renders a fixed set of views into a folder: the flat packet, the shaped plane close up, the throw view, a plane 60 m down the hall, a plane low over the floor (its shadow and the blob below it), stacks of many layers, a phone-sized picture, the shaped dart from above and from four sides (`sym-*.png`), where a symmetric plane must look symmetric; each preset pressed flat on the mat from above and from the side (`pressed-*`), the dart's wing half open on the mat (`fold-half-open`), the dart at 0.1, 0.5, 1, 1.8 and 4 m above the floor with the same patch of floor around its shadow (`shadow-*`), the hall without a plane from eight places, among them down its length, at the foot of an arch, at its far end, from the throw line and from under the ridge (`hall-*`), and the dart in the hall without a trail (`plane-*`); the `hall-*` and `plane-*` views are the pictures of [docs/aesthetics](../../docs/aesthetics/README.md):

```sh
cargo run --release -p paper-render --example look -- <folder>
```

Show the Fold step on the workbench: put the packet on the mat. `DrawnPile` says how far below and above the packet's origin its drawn layers reach at the chosen exaggeration, so the pose puts the lowest face on the mat, and a mark that must lie on the paper goes to `pile.top`.

```rust,no_run
# use paper_fold::PlaneGeometry;
# use paper_geom::DVec3;
# use paper_render::{DrawnPile, Exaggeration, Pose, Renderer, Setting};
# fn place(renderer: &mut Renderer, flat_packet: &PlaneGeometry, exaggeration: Exaggeration) -> Pose {
let setting = Setting::Workbench;
renderer.set_setting(setting);
let spot = setting.work_surface().unwrap_or(DVec3::new(1.2, 0.002, 0.0));
// `None` for a geometry that is not a flat packet; then its origin goes to the spot.
let bottom = DrawnPile::of(flat_packet, exaggeration).map_or(0.0, |pile| pile.bottom);
Pose::at(spot - DVec3::Y * bottom)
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
- **Steps and risers** (D94). A panel is one flat piece at the height of its thickest place. In a stack that grows from inside its paper, such as a keel, its paper rests on the paper under it: where a layer between the panel and its stack's anchor ends, the piece beyond steps down by that layer's drawn paper, no deeper than the layers under it as drawn. A stack that grows from an outer face, such as a wing or a pile, keeps its panels flat. Two triangles per face side, a riser, close each step between neighbouring pieces. Within the darkened band beside a crease that has a partner panel nothing steps, so the joint stays as it was.
- **A rim** on each part of an edge that no other panel continues: a flat wall on a sheet edge, a half-round on a crease whose partner is missing.
- **A joint** to each panel that continues one of its creases on the paper. For each side of the paper it is a curve from this face to the face of the other panel that shows the same side, so a fold pressed flat becomes a half circle and a step between layers a short ramp. Walls close the joint's ends.

**Exaggeration: a stack that lies stands on its lowest face.** With `Exaggeration` above 1 each panel is drawn thicker, and the layers that lie on each other move apart so that they still touch and never cross. A stack is a set of parallel panels that overlap or meet at a crease (a fold pressed flat, a layer stepping over the edge of another, a flat layer cut in pieces). Heights in a stack are measured along its normal, turned so that it points up. The stack grows from one height, its anchor, and each layer moves away from the anchor by `(factor − 1)` times the paper that lies between the anchor and its middle.

The anchor depends on how the stack lies and on whether it hangs on another stack (`Spread` and `Anchor` in `mesh/stack.rs`):

- **A stack that lies flat** (normal straight up) has its anchor at the lower face of its lowest layer. That face stays where it is at every factor, and the stack grows upward. This is the flat packet of the Fold step: put its lowest face on the mat once, and it stays there whatever the exaggeration.
- **A stack that stands upright** (normal level, such as a dart's keel) has its anchor at the height of the plane frame's origin, or at the layer nearest to it when the plane through the origin misses the stack. It grows to both sides alike, so a plane that is mirror-symmetric about a plane through its origin stays symmetric.
- **A stack in between** has its anchor between the two, by how far its normal tilts: the share of the first rule is the normal's vertical part.
- **A stack that hangs on another** (D102) has its anchor at its outer face on the side of that stack. Stacks joined by creases form a graph; in each connected part the stack nearest to all others hangs on none and takes one of the three rules above, and every other stack hangs on the stack through which it is reached from there. After it has spread, a hanging stack moves as a whole by the mean of what its creases ask: across each crease, the drawn ends of the two panels lie `factor` times as far apart as the real ends. So every fold between stacks is the real fold grown by the factor about its axis: a wing meets the keel wall it is folded from, and a flap that turns meets the pile at its crease at every angle inside the turn. When the flap lands on the pile or leaves it, the drawn plane still jumps (weakness 47, open).

`DrawnPile::of(&geometry, exaggeration)` returns where the drawn layers of a flat packet end, as heights above the plane frame's origin: `bottom` (the lower face of the lowest layer, which does not depend on the factor) and `top`. It is `None` unless every panel lies flat. `paper-fold` centres the layer heights of a packet on the packet's middle, so `bottom` is negative for a packet of several layers: place the packet at `spot.y - pile.bottom`.

What else follows from the rule:

- A single layer does not move.
- Gaps between separate parts of a stack keep their width.
- Joints follow the panels they join, so they stay closed.
- The two walls of a dart's keel touch at every factor, also behind the nose where only they lie (D94).

One known limit: within the darkened band below a crease with a partner, a stepping panel keeps its height, so a keel's walls stand apart there by the paper folded in elsewhere along the crease, and a riser closes the step a band below the wing.

**Stacking.** Finding the layers that overlap and the creases that continue each other is the slow part: for a plane of a thousand panels a noticeable fraction of a second. It depends only on the panels on the paper and where the panels of a stack lie relative to each other, which shaping keeps (it turns whole stacks about hinges) and a plane that bends in flight keeps nearly (its loose layers move apart by a tenth of a millimetre at most). So the renderer keeps it (`Stacking` in `mesh/stacking.rs`) and reuses it while `Stacking::fits` the new geometry: while every corner of a layer lying on a panel stays within half the darkened band of where it lay, seen from that panel. Then the mesh follows, or a new one takes a few milliseconds. A stack that forms only by shaping, when two separate parts come to lie on each other, is not noticed until the folds change.

### Paper that moves

While a fold turns or a hinge slider moves, the panels of the plane only move rigidly against each other. The mesh follows without being built anew (`PaperMesh::follow`):

- Every vertex stays where it was built and names its panel (`PaperVertex::panel`). The vertex shader moves it with that panel's rigid motion (`placed` in `paper.wesl`). The motions are the last member of the frame uniform, 256 of them (`MOTION_ROOM`); each mesh has its own frame uniform. A plane with more panels gets its vertices moved on the CPU and written whole.
- A joint between two panels changes its shape when the panels turn against each other. It keeps room for its largest form (`JOINT_VERTICES`), filled up with triangles without area, and is rebuilt in place; only its range of the vertex buffer is written.
- What the angle of a fold sets on the faces beside it, the crease line and the shade inside the fold (`crease`, `bend`, `crevice_depth`), lives in a second vertex buffer of its own (`FoldShading`, D76), 24 bytes per vertex. For the faces of panels that turned only this buffer is written. Everything a turn leaves alone, including where the shade inside a fold reaches (`crevice_distance`, measured on the flat paper), is worked out once when the mesh is built.

So a frame of a turning fold costs no analysis of the layers (`Stacking`), no new mesh and no new buffer: `Renderer::paper_work` counts all three, and a test holds them at zero after the first frame. For The Champ (64 panels) a frame of the last fold took 21 ms on average (worst 33 ms) before this and takes 0.8 to 1.2 ms (worst 1.8 ms) now; a frame of the hinge slider 10 ms before and 0.9 to 1.5 ms now. Of its 94 890 vertices a frame of the turning fold rewrites 2016 whole (the joints) and the shading of 26 400, 0.77 MB, against 2.6 MB when every vertex of those faces was written whole (GeForce GTX 1650, release build, `cargo test --release -p paper-render --lib paper_change_time -- --ignored --nocapture`). A new fold step, which changes the panels, still needs one full analysis: about 45 ms for The Champ on its first frame (analysis 21 ms, mesh 20 ms). A plane that bends in flight keeps its analysis too: The Champ bending takes about 4 ms a frame, since every joint and every face's shading is written anew.

## Render passes

| Pass | Shader, entry points | Draws | Target and format |
| --- | --- | --- | --- |
| 1 shadows | `hall`: `vs_shadow`, then `paper`: `vs_shadow`; no fragment stage | The depth seen from the sun of the hall's arches and purlins (and the workbench in its setting), into the hall's map: the box around the whole hall, each point projected along the sun onto the floor, so that a texel is a square of 6.45 cm on the floor (`HallShadow`, D67). Then the plane's, into the plane's map, five times: once per level, each level with texels four times larger than the one before (`PlaneShadowLevel`). The map is a box 40 m deep along the light, fitted to the ball around the plane with a third of its radius as margin, so the plane stays inside when its focus moves by up to half a texel of the coarsest level onto its grid. Its side takes one of eight sizes per doubling and its focus lies on a grid of the coarsest level's texels that starts at the plane's origin and so moves with the plane (D75): a plane that flies keeps its place on the texels of every level, and its shadow keeps its size and darkness. The plane lies at a tenth of the depth (`SHADOW_FOCUS`), so a plane under the ridge still casts on the floor. | The shadow atlas, 2048 × 2048, `Depth32Float`: the hall's map at the top (2048 × 1018, `HALL_SHADOW_HEIGHT`); below it, from the left, the plane's levels (1024², 256², 64², 16², 4²), each in a border of 3 cleared texels (`PLANE_SHADOW_PAD`) into which the blur of a level reaches past the box the plane is drawn in |
| 2 scene | `paper`, `hall`, the ghost (the entry points `vs_ghost` and `fs_ghost` of `paper`), then `lines` (six vertices per line instance): `vs_main`, `fs_main` | Front to back, so that the depth test spares the costly pixels of what is hidden: the plane, then the workbench in its setting, then the hall; lit and shadowed, in linear light times `EXPOSURE`; then the ghost, blended by its opacity and tested against the depth but not writing it, lifted toward the camera so it shows over paper it lies on; then the overlay lines, tested against the depth but not writing it, blended by their coverage | The scene target (`SceneColour`): `Rgba16Float`, which holds the light; or, where the GPU cannot render to it, `Rgba8UnormSrgb`, which holds the colours the display shows (the scene shaders then apply tone mapping and vignette themselves, see `scene_colour` in `frame.wesl`). 4× multisampled at `Quality::High` where supported and resolved at the end of the pass; depth `Depth32Float`, reversed (cleared to 0, compare `Greater`), not stored. The size is the output's, reduced by the resolution cap and, at `Quality::Low`, to three quarters. |
| 3 present | `present`: `vs_main`, then `fs_main` (into a window or an image) or `fs_encoded` (into a scene texture); `fs_copy` and `fs_copy_encoded` for a scene target that holds display colours; one triangle over the screen | Tone mapping and vignette (or the plain copy), then the egui panels (not into a scene texture) | The output: the window's surface format, or `Rgba8UnormSrgb` (`Renderer::IMAGE_FORMAT`) for images, both viewed as sRGB so the hardware applies the sRGB curve; or `Rgba8Unorm` for a scene texture, as egui-wgpu samples it, where `fs_encoded` applies the curve because WebGL2 cannot view such a texture as sRGB |

Bind groups:

| Group, binding | WGSL name, file | Content | Used by |
| --- | --- | --- | --- |
| 0, 0 | `frame`, `frame.wesl` | Uniform `Frame`: `view_proj`, `light_view_proj` (world to the plane's shadow map), `plane_model` (plane frame to world), `camera_position`, `sun_direction`, `viewport` (width, height, 1/width, 1/height in pixels), `paper` (x: shown thickness, y: width of the darkened band beside a layer, `cover_band` in `mesh/vertex.rs`; metres), `hall_light_view_proj` (world to the hall's shadow map), `shadow` (half the side of the plane's map, a texel of its finest level, the side of a texel of the hall's map on the floor, unused; metres), `plane_centre` and `plane_half` (the axis-aligned box around the plane in the world), `lamp` (the workbench lamp's position, and its strength: 1 in `Setting::Workbench`, else 0), the ghost's pose and colours, `quality` (x, y: the comparisons along one side of the square a shadow is filtered over, for the plane's shadow and the hall's; z: 1 if the scene target holds display colours), and last `motions`, the rigid motion of each panel of one paper mesh (see [Paper that moves](#paper-that-moves)). Rust: `FrameUniform` and `FrameBlock` in `renderer/frame.rs`. The plane's mesh, the ghost's mesh and everything else each have their own buffer and bind group. | shadows, scene, overlay |
| 1, 0 | `shadow_map`, `light.wesl` | The shadow atlas, `texture_depth_2d`. One texture for all maps, and one uniform block per shader: see [One block and one texture per shader](#one-block-and-one-texture-per-shader). | scene |
| 1, 1 | `shadow_sampler`, `light.wesl` | Comparison sampler for it | scene |
| 0, 0 | `hdr`, `present.wesl` | The resolved HDR texture | present |
| 0, 1 | `hdr_sampler`, `present.wesl` | Linear filter, which scales the scene up when the resolution cap made it smaller | present |

### One block and one texture per shader

Every scene shader reads one uniform block (`Frame`) and one texture (the shadow atlas), and the renderer must keep it so. On a desktop OpenGL 3.3 context, wgpu 30 leaves every uniform block and every sampler of a shader at binding 0: its OpenGL backend expects naga to write the bindings into the GLSL when the driver has `GL_ARB_compute_shader`, and naga writes them only for GLSL 4.20 and later. A second block then reads the first block's buffer, and a second texture the first one's. This is the cause of "each shadow map read in place of the other" with two depth textures, and it is why the panels' motions are a member of `Frame` and the plane's shadow levels lie in the one atlas. WebGL2 and OpenGL ES are not affected (there wgpu sets the bindings by name), but `WGPU_BACKEND=gl` on a Linux desktop is, and the tests run there.

## Quality levels

`Quality::Low` is a cheaper picture of the same look. It drops exactly this:

| | `Quality::High` | `Quality::Low` |
| --- | --- | --- |
| Pixels of the scene | The output's, up to the resolution cap | Three quarters of the width and of the height (the interface stays sharp) |
| Multisampling | 4× where the GPU supports it | None |
| Comparisons per shadow | 3 × 3 per level, two levels for the plane's shadow | 2 × 2, so the soft edges are a little narrower |

Everything else is the same at both levels: the light, the haze, the shadows' shape, the paper. A test compares the two pictures part by part. On an Intel UHD 630 at 1280×800 the low quality takes about 5 ms per frame against about 11 ms, and the fold screen 12 ms against 26 ms (the integrated GPU varies by a millisecond or two between runs); on a GeForce GTX 1650 0.5 ms against 1.1 to 1.2 ms. At a phone's 1170×2532 with the resolution cap: 7 to 9 ms against 13 to 18 ms on the Intel, 0.7 to 0.8 ms against 1.3 to 1.7 ms on the GeForce. All numbers per scene are in [the rendering model](../../docs/rendering/model.md#measured-times).

## GPU errors

Nothing the GPU reports after start is a panic. Opening a `Gpu` installs handlers on the device that store the first error; every call that draws returns it as a `RenderError`, once. Device loss is the exception: it stays, and every later call returns it.

A device can be lost while nothing is drawn, as when a driver resets while the window sleeps. `Gpu::on_lost` takes a callback that runs once when the loss is known (at once if it is known already), so the app can wake its window without depending on it here; `Gpu::lost` returns the loss, so the app can skip a frame on a lost device. Firefox stops a page's animation frames once it draws on a destroyed WebGPU device. `Gpu::destroy`, the stand-in for a driver reset in tests, counts the device as lost from the call on and runs the callback at once.

| What comes back | Cause | What the app must do |
| --- | --- | --- |
| `Err(RenderError::OutOfMemory)` | The GPU could not allocate a texture or a buffer | Free what it can (drop scene textures, lower the `Quality`, shrink the picture) and draw again. The frame was not drawn or is incomplete. |
| `Err(RenderError::DeviceLost { reason, message })` | The driver or the browser took the device away (driver update, GPU reset, tab in the background for long) | Drop the `Renderer`, the `Gpu` and every `SceneTexture`, open a new `Gpu` and build them again. Nothing else works on the old device. |
| `Err(RenderError::Rejected)` | The device refused a call: a bug in the renderer or in the caller's arguments | Report it. The renderer stays usable; the next frame is drawn. |
| `Ok(FrameOutcome::Skipped(SkipReason::Occluded))` | The window is hidden or minimised | Nothing; draw again when the window is shown |
| `Ok(FrameOutcome::Skipped(SkipReason::Timeout))` | The window system gave no frame in time | Draw again next frame |
| `Ok(FrameOutcome::Skipped(SkipReason::Outdated))` or `Lost` | The surface no longer fits the window, or is gone | Nothing more: the renderer has configured the surface anew. Request a redraw. |
| `Ok(FrameOutcome::Drawn)` | The frame is on screen | |

Sizes follow one rule, `Gpu::fit`: each side of a window, an image or a scene texture is clamped to 1 and to `Gpu::max_texture_side`. So `render_to_image` with a size the device cannot hold returns a smaller picture (read its `width` and `height`), `create_scene_texture` a smaller texture (`SceneTexture::size`), and no size is an error. A window of size zero keeps its last size.

## Shaders

The files under `shaders/` are [WESL](https://wesl-lang.dev/) modules: WGSL plus `import` statements between files. A file that imports something is `.wesl`; a file that imports nothing stays `.wgsl`. `wesl.toml` next to `Cargo.toml` tells wgsl-analyzer where the modules are, so the editor resolves every imported name.

### Files

| File | What it holds | Imports |
| --- | --- | --- |
| `paper.wesl` | The paper: matt, warm white front, cooler back, darker cut edges; fibre grain, speckle and clouds in paper coordinates. A valley seen from its inside shows a dark groove, and the face inside the fold a shade that deepens as the fold closes and toward the crease; it reaches as far as the flap over the face, at most 4.5 cm, and only where the flap would lie if the fold were pressed flat (D66), so the inner faces of a dart's keel are darker and a fold pressed flat casts no shade beside its flap; a mountain shows a light crest with a fine dark core. Beside the edge of a layer lying on a face the face darkens in a narrow soft band, a contact line that separates stacked layers of the same colour; on rims a fine line marks where layers meet. Light wraps only slightly around the terminator, so faces at different angles to the sun differ, and shines through the sheet, less through each further layer. Also `vs_shadow` for the shadow pass, and the ghost: `vs_ghost` places the mesh with the ghost's pose, `fs_ghost` draws the ghost's fill, shaded a little by the sun so its shape reads, and its outline 1 pixel to each side of every edge and on the cut edges, undoing the tone mapping as overlay lines do. | `constants`, `display`, `frame`, `light`, `noise` |
| `hall.wesl` | The hall: oak parquet, a little less orange than raw oak so it stays calm beside the interface; walnut distance marks (a line every metre across the 6 m lane, wider every 5 m with the distance in seven-segment digits 1.7 m long inside the lane, ending 0.25 m left of its middle: under the line of sight of the app's throw camera, so a phone in portrait shows them, and clear of the plane's shadow; across the hall every 10 m), thin lines along the lane's edges, and the throw line as a pale maple inlay between walnut edges; walls and roof boards painted in the interface's cool pale tones (the D18 grid's grey-green and the paper's white, darkened), so the warm floor and the glulam arches stand out against them; rafters every 1.5 m, skylights, and a window at the far end dimmed to a pale sky; on the floor, soft bright patches where the sun shines through a skylight (`skylight_patch`: the floor point traced toward the sun to the ridge, one patch per bay, beside the lane on the side away from the sun); the workbench's birch table and its cutting mat (deep green, a centimetre grid that is stronger every 5 cm, two 45° lines, a plain border). All patterns are procedural, in world coordinates. Also `vs_shadow` for the hall's shadow map. | `constants`, `frame`, `light`, `noise` |
| `lines.wesl` | Overlay lines as quads one pixel wider than the line on every side, lifted a little toward the camera so fold lines on the paper win the depth test. The fragment measures its distance in pixels to the segment, which gives round caps and a soft edge one pixel wide, and outputs the colour that the present pass turns back into the given one (`pbr_neutral_inverse`, divided by the `vignette`). | `display`, `frame` |
| `present.wesl` | Tone mapping with a soft vignette. The exposure is applied by the scene shaders, not here. `fs_main` leaves the sRGB curve to the output's view; `fs_encoded` applies it, for a scene texture. `fs_copy` and `fs_copy_encoded` copy a scene target that holds display colours already. | `display` |
| `display.wgsl` | From the scene's light to the display: `pbr_neutral` (Khronos PBR Neutral tone mapping), its inverse `pbr_neutral_inverse`, `srgb_encode` (the sRGB curve), and `vignette`. | none |
| `light.wesl` | Shared light. The plane's sun shadow (`sun_visibility`): the penumbra grows with the way from the plane to the receiver, 1.8 cm per metre (`SHADOW_SOFTNESS`), so it is tight on the paper and under a plane that lies, and softer the higher a plane flies: it grows until 18 m behind the plane along the light, a plane 13 m above the floor, where the coarsest of the five levels is reached (33 cm wide at `Quality::High`). The width picks the level of the plane's map whose texels fit it; the shadow is the mean over a square of 3 × 3 comparisons one texel apart (2 × 2 at `Quality::Low`), each filtered over four texels by the sampler, mixed between two levels (`filtered`, `plane_level`, `level_for`). The paper reads each of the two levels at its own point, moved off the paper by texels of that level (`sun_visibility_lifted`, D82). It changes smoothly from pixel to pixel: there is no noise in it. The shadows of arches and purlins (`hall_visibility`): the same square in the hall's map, whose texels are squares of 6.45 cm on the floor (`frame.shadow.z`). A soft dark blob below the plane on surfaces facing up so that its height reads (`contact_shadow`: the plane's outline seen straight up while it is close, an ellipse under its box once it is higher; none in a scene without a plane). Sky and bounce light (`ambient`), the skylights as a line light (`skylight`), the workbench's warm lamp, shining down from a shade (`lamp_light`), haze (`apply_haze`: the far wall, 110 m away, keeps 72 % of its contrast) and the light colours. Each surface tests its shadow a few texels of the map off itself, so the offsets follow the maps' resolution; in the hall's map only the surfaces drawn into it do (`hall.wesl`), so the shadows on the floor and the walls lie where the sun puts them. | `constants`, `frame` |
| `frame.wesl` | The per-frame uniform `Frame` and its binding; it includes the ghost's pose and colours, what the `Quality` sets in the shaders, and the motions of a paper mesh's panels. `scene_colour` and `overlay_colour`: what a scene shader and an overlay shader write, by the kind of the scene target. | `constants`, `display` |
| `noise.wgsl` | Hashes, value noise, `fbm`, and `detail_fade` (fades patterns finer than a pixel). | none |
| `constants.wgsl` | The constants generated from Rust, see below. Generated; do not edit. | none |

### Vertex inputs

| Shader | Location | Name | Type | Rust |
| --- | --- | --- | --- | --- |
| `paper` | 0 | `position` | `vec3<f32>` | `PaperVertex::position`, plane frame, metres |
| | 1 | `normal` | `vec3<f32>` | `PaperVertex::normal` |
| | 2 | `paper` | `vec2<f32>` | `PaperVertex::paper`, paper coordinates in metres |
| | 3 | `edge_distance` | `f32` | On faces: distance to the one panel edge the triangle touches, metres. On rims: 0 to 1 across the rim, from the face along the normal |
| | 4 | `crease` | `f32` | `FoldShading::crease`, in the second vertex buffer: 1 if that edge is a crease that bends, 0 for a sheet edge or a step between layers |
| | 5 | `bend` | `f32` | `FoldShading::bend`: the crease's angle over π: positive where the face is on the outside of the fold (a ridge), negative on the inside (a groove) |
| | 6 | `layers` | `f32` | Layers of paper at this point of the stack, this one included |
| | 7 | `covered` | `f32` | Distance to the nearest layer lying on this face, at most the band `frame.paper.y`; 0 under one |
| | 8 | `surface` | `f32` | `SURFACE_FRONT`, `SURFACE_BACK` or `SURFACE_RIM` |
| | 9 | `panel` | `f32` | `PaperVertex::panel`: the index of the panel whose motion in `frame.motions` moves the vertex, a whole number |
| | 10 | `crevice_distance` | `vec4<f32>` | On faces, for up to four folds that close over the face: the distance from the crease over the reach of its shade, or beyond the sides of the flap over the fade, whichever is larger (`CreviceSlots` in `mesh/crevice.rs`, D66). Slot $k$ belongs to the same fold on every vertex of a face. 0 elsewhere |
| | 11 | `crevice_depth` | `vec4<f32>` | `FoldShading::crevice_depth`: how far each of those folds is closed over the face: 0 open flat, 1 pressed flat; 0 for no fold |
| | 12 | `stack_reach` | `vec2<f32>` | `PaperVertex::stack_reach`: on a face, how far the paper stacked with it reaches behind it (x, its own layer included) and in front of it (y) at that place, as drawn, metres; on a wall (rim, joint, riser) `(-across, across)` with the stack's thickness, so x < 0 marks a wall. The sun's shadow is tested past the side toward the sun, and a wall that faces away from the sun never tests inside its own paper (D82) |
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
| `SURFACE_FRONT`, `SURFACE_BACK`, `SURFACE_RIM` | `f32` | `Surface::code` in `mesh/vertex.rs` | `paper.wesl` |
| `MATERIAL_FLOOR`, `_WALL`, `_CEILING`, `_BEAM`, `_SKYLIGHT`, `_END_WALL`, `_WINDOW`, `_BENCH`, `_MAT` | `i32` | `Material::code` in `hall.rs` | `hall.wesl` |
| `MAT_CENTRE_X`, `MAT_CENTRE_Z`, `MAT_HALF_X`, `MAT_HALF_Z` | `f32` | `BENCH` in `hall.rs` | `hall.wesl` |
| `HALL_START`, `HALL_END`, `HALL_HALF_WIDTH` | `f32` | `HALL` in `paper-geom` | `hall.wesl` |
| `HALL_RIDGE_HEIGHT` | `f32` | `HALL.ridge_height()` | `hall.wesl`, `light.wesl` |
| `SHADOW_DEPTH`, `SHADOW_FOCUS`, `SHADOW_SOFTNESS` | `f32` | Constants in `renderer/shadow.rs` | `light.wesl` |
| `SHADOW_ATLAS_SIZE`, `HALL_SHADOW_HEIGHT`, `PLANE_SHADOW_SIZE`, `PLANE_SHADOW_LEVELS`, `PLANE_SHADOW_LEVEL_STEP`, `PLANE_SHADOW_PAD` | `f32` | Constants in `renderer/shadow.rs`: the atlas and where each map lies in it | `light.wesl` |
| `EXPOSURE` | `f32` | `EXPOSURE` in `renderer/mod.rs` | `hall.wesl`, `paper.wesl`: each scales its output by it |
| `CAMERA_NEAR` | `f32` | `Camera::NEAR` | `lines.wesl`: a line is cut at the near plane before the division, so a line with one end behind the camera shows as far as it is in view |
| `MOTION_ROOM`, `Motion`, `Motions` | `u32`, a struct, an array type | `MOTION_ROOM` in `renderer/frame.rs` | `frame.wesl`, `paper.wesl`. The array's length is written as a number, because wgsl-analyzer 0.11 takes no named constant there |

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
| Unit tests in `mesh/` (most in `mesh/tests.rs`), `camera.rs`, `hall.rs`, `scene.rs`, `renderer/shadow.rs` | The paper mesh (orientation, layers above the first, panels facing down, crease flags and bend signs, the edge distance, layer counts, the darkened band, every plane of the fold corpus, the reused stacking; on every preset pressed flat, no face in the open is shaded by a fold, and the faces under the flaps are; a mirror-symmetric plane gives a mirror-symmetric mesh, checked on every preset and corpus plane whose paper is symmetric; no vertex lies farther from the panels than the exaggerated stacks reach; the layers of every keel touch from wall to wall at factor 1 and 4; every fold between stacks is the real fold grown; the plane of 24 random steps stays within twice the triangles, vertices and time of the mesh before D94, an ignored test for release builds), the camera math, the hall's geometry (every triangle faces outward and stays inside; the workbench is closed boxes), the hall's shadow map (square texels of at most 7 cm on the floor, every corner of the hall inside), the scene types and line patterns |
| `fix_test.rs` | One image test per fault the renderer once had: a packet of several layers that stands on the mat at factor 1 and 4, seen from the side and from above; a turning fold that costs no analysis, no mesh and no buffer after its first frame and draws the picture of a fresh mesh; a line with one end behind the camera; a camera straight above its target; no blob on the floor without a plane; a dropped scene texture; sizes fitted to the device and GPU errors returned as values; a lost device; render targets kept by bytes; the far window whole through a narrow lens. |
| `look_test.rs` | One property of the look per test, measured in small pictures by comparing their parts, so the tests hold on Vulkan and OpenGL: the beams' shadows on the floor; the blob below a plane; a sheet's shadow with the sheet's area and a soft edge a few millimetres wide, which does not change when the sheet turns by 0.02° and which a sheet 14.5 m up still casts; a soft edge that widens with the sheet's height from 0.1 to 4 m; grain, the greyer back and the vignette; sunlight through a single sheet; crease, step and crevice shade on a folded plate, and no shade beyond the strip pressed onto it; a half-open fold that shades the plate as far as its strip reaches and no farther; smoothed edges; haze; a line hidden behind the paper; the numbers on the floor; a new plane that replaces the one drawn before; `Quality::Low` (fewer pixels, fewer comparisons, the same light in every part of the picture); a scene target of 8 bits that shows the picture of one of half floats. The tests of this crate catch all 30 deliberate faults of the renderer review (see `docs/rendering/README.md`). |
| `shadow_reference_test.rs` | The plane's shadow against rays cast on the CPU through the same paper mesh (D83): the classic dart at four times the paper's thickness, level, diving at 60° and rolled by 90°, from the sun's side, the other side, below and above; the renderer draws only the share of the sun the plane lets through (`Renderer::show_plane_shadow_only`). Fails when more than 3.5 % of the paper's pixels or 0.1 % of the floor's disagree (2.8 % and 0.02 % now), or when one view passes its own limit for the paper (1.5 % from the sun's side, 6.5 % from the other side and from below, 6 % from above). Keeps the renderer's picture, the reference and the pixels that disagree in red under `PAPER_RENDER_TEST_IMAGES`. |
| `image_test.rs` | Renders headless and checks the pictures by content, with a tolerance for GPU differences: the dart's lit wing and its shadow; overlay dots on the correct side of the picture (not mirrored) in the exact 8-bit colours they were given; the workbench's dark green mat with its grid under a sheet, and the oak floor in the same place without it; a scene texture that holds the same picture as an image of the scene, within 2 steps of 8 bits, and that egui shows in a panel unchanged; a ghost that covers the floor by about its opacity, has an outline, leaves the real plane alone and leaves no trace once cleared; the low quality, whose picture stays close to the high one's, and the high one unchanged after a switch; a stack of nine layers seen edge-on, which grows with the exaggeration and shows its folds as bands; the classic dart seen from straight above and from straight ahead, turned so that the sun lies in its plane of symmetry, whose silhouette and brightness equal their mirror images (edge pixels aside: they mix paper with a background that is not symmetric). Skips with a message when there is no GPU adapter. Set `PAPER_RENDER_TEST_IMAGES` to a folder to keep the pictures. |
| `shader.rs` | The naga check of every linked shader, the generated constants file, and the linker |
| `module_test.rs` | The modules of `mesh/` and `renderer/` import each other without a cycle |
| `frame_time_test.rs` | Ignored by default. `frame_time` draws three scenes (the plane close up, the hall, the fold screen with a fold half open) 300 times each at both quality levels into an offscreen target and prints the mean time per frame; `paper_change_time` prints what a frame costs while a fold turns and while a hinge slider moves: `cargo test --release -p paper-render frame_time -- --ignored --nocapture` (add `WGPU_BACKEND=gl` for OpenGL; on a laptop with two GPUs, `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.json` or, with OpenGL, `__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json` picks the Intel one) |
| Doc tests | The examples in this README |
| `web-tests/tests/shaders.spec.ts` | Chromium's compiler on every linked shader, on its software adapter. It writes the shaders with `cargo run -p paper-render --example write_shaders -- <folder>`. |
