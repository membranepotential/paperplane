# Rendering and look

How the simulator looks and how the renderer is built.

Decisions on this page:

- [D14: Stylized papercraft](#d14-stylized-papercraft)
- [D15: Forward renderer within WebGL2 limits](#d15-forward-renderer-within-webgl2-limits)

Related: the choice of wgpu is [architecture, D2](../architecture/README.md#d2-own-renderer-on-wgpu). The mesh is built from the `PlaneGeometry` of [folding, D9](../folding/README.md#d9-shaping-opens-folds-to-hinge-angles). The crate is `paper-render`.
Research: [technology](../research/05-technology.md).
Back to the [docs index](../README.md).

## D14: Stylized papercraft

The mood is cozy but technical: a quiet workshop and a large timber hall, few elements, each drawn with care. Shapes are simplified, while light and materials behave realistically: soft diffuse sunlight, matt surfaces, visible paper grain, clear creases. The place should invite trying things out.

| Element | Look |
|---|---|
| Paper | Warm white, slightly different tint on the back. Fine fibre grain. Creases as thin darker lines with a lighter ridge. Stacked layers visible at the edges. |
| Light | One soft key light from above and to the side, like a skylight. Soft shadows. Light passes weakly through single layers. |
| Fold screen | A wooden workbench in the same hall, with a cutting mat and its grid as the work surface. The sheet lies on it. Fold lines and landmarks are drawn as pencil lines. |
| Hall | A long timber hall, about 120 m, so that a record flight fits. Curved wooden beams carry the roof. Skylights along the ridge let in diffuse sunlight, with soft light shafts in the haze. Parquet floor with inlaid distance marks every metre. Warm wood tones, no clutter. |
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

## Headless rendering

The renderer can draw into an image instead of a window. This serves three purposes: image tests, preview pictures of saved planes, and letting a coding agent look at what it built.
