# Rendering and look

How the simulator looks and how the renderer is built.

This page holds the decisions and their reasons. [model.md](model.md) describes the renderer as it is now, in the order a frame is made, with the equations and figures.

Decisions on this page:

- [D14: Stylized papercraft](#d14-stylized-papercraft)
- [D15: Forward renderer within WebGL2 limits](#d15-forward-renderer-within-webgl2-limits)
- [D31: A flat stack stands on its lowest face](#d31-a-flat-stack-stands-on-its-lowest-face)
- [D32: Panels move on the GPU](#d32-panels-move-on-the-gpu)
- [D33: Soft shadows from levels of the shadow map, without noise](#d33-soft-shadows-from-levels-of-the-shadow-map-without-noise)
- [D34: GPU errors are values](#d34-gpu-errors-are-values)
- [D35: Low quality is the same look](#d35-low-quality-is-the-same-look)
- [D53: The window holds the GPU in one state](#d53-the-window-holds-the-gpu-in-one-state)

Related: the choice of wgpu is [architecture, D2](../architecture/README.md#d2-own-renderer-on-wgpu). The mesh is built from the `PlaneGeometry` of [folding, D9](../folding/README.md#d9-shaping-opens-folds-to-hinge-angles). The crate is `paper-render`.
Research: [technology](../research/05-technology.md).
Back to the [docs index](../README.md).

## D14: Stylized papercraft

The mood is cozy but technical: a quiet workshop and a large timber hall, few elements, each drawn with care. Shapes are simplified, while light and materials behave realistically: soft diffuse sunlight, matt surfaces, visible paper grain, clear creases. The place should invite trying things out.

| Element | Look |
|---|---|
| Paper | Warm white, slightly different tint on the back. Fine fibre grain. Creases as thin darker lines with a lighter ridge. Stacked layers visible at the edges. |
| Light | One soft key light from above and to the side, like a skylight. Shadows with clean soft edges: the plane's shadow has the plane's shape, tight where the plane is near the surface and softer under a plane in flight. Faces of the paper that look down get a cool, bright fill, so the paper stays white seen from below. Light passes weakly through single layers. |
| Fold screen | A wooden workbench in the same hall, with a cutting mat and its grid as the work surface. The sheet lies on it. Fold lines and landmarks are drawn as pencil lines. |
| Hall | A long timber hall, about 120 m, so that a record flight fits. Curved wooden beams carry the roof. Skylights along the ridge let in diffuse sunlight. A thin haze: the far wall keeps three quarters of its contrast. Parquet floor with inlaid distance marks every metre. Warm wood tones, no clutter. |
| Flight aids | A thin ribbon behind the plane. On request: arrows for lift, drag and weight, and markers for the centre of mass and centre of pressure. |
| Interface | Few panels, paper-coloured, one accent colour. Numbers in a monospaced font. Usable by touch on a phone screen. |

The flight aids are the "blueprint" idea from the earlier options, kept as a switch. They make the physics visible, which serves the goal of learning from the project.

## D15: Forward renderer within WebGL2 limits

A forward renderer with four passes per frame:

| Pass | Draws | Notes |
|---|---|---|
| 1. Shadow | Plane and hall from the light's view into a depth texture | One directional light, one shadow map |
| 2. Scene | Hall, table, paper into an HDR colour target with 4× multisampling | Paper uses its own shader |
| 3. Overlay | Trail, arrows, fold lines, landmarks | Lines as thin quads, drawn after the scene |
| 4. Present | Tone mapping to the screen, then the egui panels | |

Limits we keep, so that the WebGL2 fallback works ([why it is needed](../research/05-technology.md)): no compute shaders, no storage buffers, one colour target per pass.

### The paper mesh

`paper-render` builds the mesh from `PlaneGeometry`:

- Each panel becomes two faces, front and back, offset by half the paper thickness along the normal from its layer height.
- Each crease becomes a short rounded strip that joins the two panels. This is where the thickness becomes visible.
- Each vertex carries its paper coordinates. The shader uses them for grain and for anything printed on the sheet, so a pattern on the paper stays continuous across folds.
- Thickness is exaggerated by an adjustable factor for display. At true scale, 0.1 mm is invisible.

### The paper shader

- Diffuse light with wrap-around, so faces turned away from the light do not go black. This imitates light scattering inside the paper.
- A translucency term: a face lit from behind glows faintly. It is divided by the number of layers at that point, so thick stacks look denser.
- Grain from procedural noise in paper coordinates. No texture files.
- Crease darkening near panel edges that are creases.
- Darkening between close layers as a cheap stand-in for ambient occlusion.

### Fold animation

A fold step is animated by rotating the flap about the fold line from 0° to 180° with easing. In the first version the flap is rigid. The later milestone "bending paper while folding" replaces the rigid flap with a spring mesh for display only; see [folding, D5](../folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top).

## Cameras

| Stage | Camera |
|---|---|
| Fold | Orbit around the sheet. Flipping the paper over is a camera move, not a fold step. |
| Aiming | Behind the thrower's shoulder |
| Flying | Chase camera, side-on tracking camera, or free orbit |
| Landed | Slow orbit around the landing point, then replay with a time slider |

The orbit camera that the player turns (`OrbitCamera`) shows a picture in every state it can reach, wherever its target is (added 2026-12-10, after the random player turned it to NaN). The eye stays 5 cm above the floor and from 80° below to 85° above the target; a zoom chooses a distance from 0.1 to 40 m. Near the floor the eye is lifted. A target below the floor may need more than 85°: then the eye also stands back, as far as 85° needs to clear the floor. Such a target is no fault: the throw screen's following camera aims below a landed plane, so that the plane shows above the middle, and the player's own view turns about that point. So the eye never stands straight above the target, where a picture has no "up". A turn or zoom by a value that is no number changes nothing. `OrbitCamera::right` and `up` give the axes of its picture without dividing by a length that can be zero.

## Headless rendering

The renderer can draw into an image instead of a window. This serves three purposes: image tests, preview pictures of saved planes, and letting a coding agent look at what it built.

## D31: A flat stack stands on its lowest face

Layers that lie on each other are drawn thicker than they are (the exaggeration factor), so they must move apart. The rule that says from where: a stack that lies flat grows upward from the lower face of its lowest layer; a stack that stands upright, like a dart's keel, grows to both sides from the height of the plane frame's origin; a tilted stack lies between the two by its tilt.

Why: the Fold step puts a flat packet on the mat. `paper-fold` centres the layer heights on the packet's middle, and the old rule spread the stack from the origin's height, so the lower half of a folded packet lay under the mat, more so at a larger factor. With the new rule the lowest face does not move with the factor. The renderer exports `DrawnPile` (bottom and top of the drawn pile above the origin), and the app places the packet by it. The upright rule is kept because it keeps symmetric planes symmetric.

Rejected: lifting the packet in the app by half the pile. The app would repeat the renderer's rule for the exaggerated heights, and the two would drift apart.

## D32: Panels move on the GPU

Each vertex of the paper names its panel, and the vertex shader moves it with that panel's rigid motion. While a fold turns or a hinge moves, the renderer writes the motions and rebuilds, in place, only the joints between panels that turned against each other. It analyses the layers again only when the panels themselves change.

Why: a turning fold rebuilt the whole mesh every frame, 21 ms for The Champ. Now a frame costs 1 ms.

The motions are part of the frame uniform, 256 per mesh. Not a texture and not a second uniform block: on a desktop OpenGL 3.3 context wgpu 30 leaves every block and every texture of a shader at binding 0, so a shader can read one of each (details in the crate README). Storage buffers are ruled out by D15.

## D33: Soft shadows from levels of the shadow map, without noise

The plane's shadow map is drawn at three sizes. A shadow reads the size whose texels are as wide as its penumbra, over a small fixed square of comparisons, and mixes two sizes. The penumbra grows with the distance from the plane to the surface.

Why: the old filter spread 16 comparisons over a wide disc and turned the pattern per pixel to hide the gaps. That gave a grainy smudge on the floor. A fixed square one texel apart has no gaps, so it needs no noise, and a coarser level makes it wider at the same cost. The cost of drawing the plane three times into the map is small beside the scene pass.

Also decided here: the map's size and position move in steps of its texels, so the shadow's edge stays still while the plane turns a little; and the plane lies near the light's end of the map's depth range, so a plane under the ridge (15 m) still casts on the floor.

Rejected: a blurred coverage mask in a second texture with mipmaps. It needs a second texture in the scene shaders, which the OpenGL limit above forbids.

## D34: GPU errors are values

After start, nothing the GPU reports makes the renderer panic. Every call that draws returns a typed error that keeps the cause: out of memory, device lost, or a rejected call. A window frame that could not be drawn says why (hidden window, timeout, surface outdated or lost). Sizes that the device cannot hold are fitted to it by one rule instead of failing. The table of what the app does on each is in the crate README.

Why: a lost device or a full GPU memory happens on phones and in browsers in normal use (a tab in the background, a driver reset). The app can only react if it gets the cause.

## D35: Low quality is the same look

`Quality::Low` draws fewer pixels (three quarters of each side), no multisampling, and a smaller square of comparisons per shadow. Nothing else differs; it keeps the haze, which costs one exponential per pixel.

Why: the old low quality replaced the soft shadows by a stipple of 4 comparisons and dropped the haze, so the game looked different on a phone. A test now compares the two pictures part by part.

## D53: The window holds the GPU in one state

The window keeps one value for where it stands with the GPU, `faults::Link`: connecting, connected, waiting for the browser to give a lost WebGL context back, or given up. Only the connected state holds the device, the surface, the renderer and the gallery's textures, so code that draws on a lost or not yet restored GPU cannot be written. A WebGL context lost drops them at once. A lost device wakes the window through a callback the renderer takes (`Gpu::on_lost`), so the window reconnects without input; the renderer does not know the window. A surface taken away twice before a frame is drawn counts as lost and reconnects. Twice in a row the window connects anew; the third loss without a frame in between gives up and tells the player.

Why: the state was spread over three places (the shell's running GPU, a reconnect count, a page flag for the WebGL context), and the review R5 found a draw with dead WebGL objects, a lost surface that never reconnected, and a device lost while idle that waited for input. A test visits every state the rules can reach and checks that each sequence ends drawing, reconnecting within a bound, or given up.

## Tests of the look

The renderer review planted 30 deliberate faults (a shadow removed, the haze off, the paper's back tinted like its front, and so on) and found that the tests missed 17. `look_test.rs` now measures each of these properties in a small picture. Rerun on the fixed renderer, the tests catch all 30 on Vulkan, and the 17 that were missed also on OpenGL (the other 13 were not rerun there).
