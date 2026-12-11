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
- [D66: The shade inside a fold lies where its flap hangs over the face](#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face)
- [D67: The hall's shadow map lies on the floor](#d67-the-halls-shadow-map-lies-on-the-floor)
- [D75: The plane's shadow map moves with the plane](#d75-the-planes-shadow-map-moves-with-the-plane)
- [D76: What a turning fold changes lies in a vertex buffer of its own](#d76-what-a-turning-fold-changes-lies-in-a-vertex-buffer-of-its-own)
- [D82: The paper tests its shadow across its stack and off it by the level's texels](#d82-the-paper-tests-its-shadow-across-its-stack-and-off-it-by-the-levels-texels)
- [D83: The plane's shadow is checked against rays cast on the CPU](#d83-the-planes-shadow-is-checked-against-rays-cast-on-the-cpu)

Related: the choice of wgpu is [architecture, D2](../architecture/README.md#d2-own-renderer-on-wgpu). The mesh is built from the `PlaneGeometry` of [folding, D9](../folding/README.md#d9-shaping-opens-folds-to-hinge-angles). The crate is `paper-render`.
Research: [technology](../research/05-technology.md).
Back to the [docs index](../README.md).

## Where the code lies

The crate is `crates/paper-render`; its [README](../../crates/paper-render/README.md) has the interface, and [model.md](model.md) the renderer in the order a frame is made. Each module states its job in its first doc comment.

| Module | Job |
|---|---|
| `scene`, `camera` | What one frame shows, as plain data; the cameras |
| `mesh/` | The paper mesh from `PlaneGeometry` (D15, D31, D32, D66, D76): `stacking` (the layers, analysed once and kept while they fit), `pile` (lifts, D31), `crevice` (crease line, shade inside folds), `faces`, `edges`, `flat` (plane geometry), `vertex` (what the GPU reads) |
| `hall` | The hall and the workbench: sizes, meshes, materials |
| `renderer/` | The GPU side: `Renderer` and its three passes (`mod.rs`), `shadow` (sun, atlas, levels; D33, D67, D75), `frame` (the uniform block), `paper` (meshes on the GPU and what they cost), `pipelines`, `targets`, `buffers` |
| `shader` | Links `shaders/*.wesl` into WGSL and generates the shared constants from Rust |
| `gpu`, `image` | The device, window surfaces and errors (D34, D53); pictures in memory |

## D14: Stylized papercraft

The mood is cozy but technical: a quiet workshop and a large timber hall, few elements, each drawn with care. Shapes are simplified, while light and materials behave realistically: soft diffuse sunlight, matt surfaces, visible paper grain, clear creases. The place should invite trying things out.

| Element | Look |
|---|---|
| Paper | Warm white, slightly different tint on the back. Fine fibre grain. Creases as thin darker lines with a lighter ridge. Stacked layers visible at the edges. |
| Light | One soft key light from above and to the side, like a skylight. Shadows with clean soft edges: the plane's shadow has the plane's shape, tight where the plane is near the surface and softer under a plane in flight. Faces of the paper that look down get a cool, bright fill, so the paper stays white seen from below. Light passes weakly through single layers. |
| Fold screen | A wooden workbench in the same hall, with a cutting mat and its grid as the work surface. The sheet lies on it. Fold lines and landmarks are drawn as pencil lines. |
| Hall | A long timber hall, 120 m from the back wall 9 m behind the throw line to the far wall, 30 m wide, walls 4 m high under a roof that is half an ellipse up to 15 m, so that a record flight fits. The flight uses the same hall (`HALL` in `paper-geom`, [D93](../flight/README.md#d93-one-hall-for-the-flight-and-the-picture)). Curved wooden beams carry the roof. Skylights along the ridge let in diffuse sunlight. A thin haze: the far wall, 110 m away, keeps about 70 % of its contrast ($e^{-0.003 \cdot 110} = 0.72$). Parquet floor with inlaid distance marks every metre. Warm wood tones, no clutter. |
| Flight aids | A thin ribbon behind the plane. On request: arrows for lift, drag and weight, and markers for the centre of mass and centre of pressure. |
| Interface | Few panels, paper-coloured, one accent colour. Numbers in a monospaced font. Usable by touch on a phone screen. |

The flight aids are the "blueprint" idea from the earlier options, kept as a switch. They make the physics visible, which serves the goal of learning from the project.

## D15: Forward renderer within WebGL2 limits

A forward renderer with three passes per frame:

| Pass | Draws | Notes |
|---|---|---|
| 1. Shadow | The hall's beams and the plane from the light's view into one depth texture | One directional light; the hall's map and the plane's levels share one texture, the shadow atlas |
| 2. Scene | Plane, workbench and hall into an HDR colour target with 4× multisampling, then the overlay: trail, arrows, fold lines, landmarks | Paper uses its own shader; lines are thin quads drawn after the scene |
| 3. Present | Tone mapping to the screen, then the egui panels | |

The plan had the overlay as a pass of its own. It is drawn at the end of the scene pass instead, so that a tiled GPU, as in phones, keeps the multisampled colour and depth on the chip and never writes them to memory.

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

A fold step is animated by rotating the flap about the fold line with easing, from 1° to 179°: the app never draws the flap quite flat on either side (`NEVER_QUITE` in `paper-app`). In the first version the flap is rigid. The later milestone "bending paper while folding" replaces the rigid flap with a spring mesh for display only; see [folding, D5](../folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top).

## Cameras

| Stage | Camera |
|---|---|
| Fold | Orbit around the sheet. Flipping the paper over is a camera move, not a fold step. |
| Aiming | A still view of the plane in the hand |
| Flying | The following camera (`Follow` in `paper-app`): from the thrower's place at first, then 55° around the plane from its tail, to the left of the throw, on springs; or the player's own orbit view (`OwnView`) |
| Landed | The following camera comes to rest on the landed plane; replay with a time slider |

**Known limit: the eye can speed up while the plane slows down on screen** (request 78; changed 2026-12-11 after review R21). The owner saw a climbing dart seem to speed up. Measured for his throw (Classic dart, 20.3 m/s, 28.7° up): the dart's real speed falls from 19.9 to 7.6 m/s in its first 0.68 s. The release slow motion (`RELEASE_PACE` 0.3 until 0.12 s of flight, real time from 0.4 s) raises the speed shown on screen from 6 to 12 m/s meanwhile. The following camera's eye starts at rest at the thrower's place and catches up with the lead that makes up for its springs. In 37 of the 91 frames of the first 2 s in which the dart slows down on screen, the eye speeds up. The stretch that shows is 0.1 s long: the dart slows on screen from 12.0 to 10.7 m/s while the eye speeds up from 13.2 to 14.5 m/s, its peak, so the hall streams past faster than the dart flies. The eye is 1.4 m from the dart at the release, 3.1 m at most while it catches up, and 2.6 m, its follow distance, from 0.6 s of flight on.

A limit that kept the eye from speeding up in those frames was built and removed on the same day. It could not tell an eye that is at its follow distance from one that has to catch up, because at the release the eye is both: beside the plane and at rest. With the limit the eye moved at 0.4 m/s for the first 0.45 s of that throw and then sped up to 15 m/s. In a replay it stood 9 m from the plane after pause and play, and 5 to 6 m after a scrub or after slow motion was switched off; a camera at rest beside a plane at 10 m/s was 37 m behind after 4 s. Rules that allow catching up beyond a set distance, or up to the plane's speed on screen, each failed one of these cases or the throw above. Without a limit the eye stays within 0.15 m of the run-through's 2.6 to 2.7 m in all three replay cases (tests `a_camera_at_rest_beside_a_plane_that_slows_down_catches_up_with_it` and `the_replay_s_camera_stays_with_the_plane_after_a_pause_a_change_of_pace_and_a_scrub`). What also remains: the end of the slow motion doubles the speed on screen within about 0.4 s of the player's time. The camera gets its own round (research page 17, "camera").

The player's own view on the throw screen is the screen's (`OwnView` with the shell's `ViewOffset`), not the shell's orbit camera: the right button turns it in every phase ([interface, D91](../interface/README.md#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)).

The orbit camera that the player turns (`OrbitCamera`) shows a picture in every state it can reach, wherever its target is (added 2026-12-10, after the random player turned it to NaN). The eye stays 5 cm above the floor and from 80° below to 85° above the target; a zoom chooses a distance from 0.1 to 40 m. Near the floor the eye is lifted. A target below the floor may need more than 85°: then the eye also stands back, as far as 85° needs to clear the floor. Such a target is no fault: the throw screen's following camera aims below a landed plane, so that the plane shows above the middle, and the player's own view turns about that point. So the eye never stands straight above the target, where a picture has no "up". A turn or zoom by a value that is no number changes nothing. `OrbitCamera::right` and `up` give the axes of its picture without dividing by a length that can be zero.

## Headless rendering

The renderer can draw into an image instead of a window. This serves three purposes: image tests, preview pictures of saved planes, and letting a coding agent look at what it built.

## D31: A flat stack stands on its lowest face

Layers that lie on each other are drawn thicker than they are (the exaggeration factor), so they must move apart. The rule that says from where: a stack that lies flat grows upward from the lower face of its lowest layer; a stack that stands upright, like a dart's keel, grows to both sides from the height of the plane frame's origin; a tilted stack lies between the two by its tilt.

Why: the Fold step puts a flat packet on the mat. `paper-fold` centres the layer heights on the packet's middle, and the old rule spread the stack from the origin's height, so the lower half of a folded packet lay under the mat, more so at a larger factor. With the new rule the lowest face does not move with the factor. The renderer exports `DrawnPile` (bottom and top of the drawn pile above the origin), and the app places the packet by it. The upright rule is kept because it keeps symmetric planes symmetric.

Rejected: lifting the packet in the app by half the pile. The app would repeat the renderer's rule for the exaggerated heights, and the two would drift apart.

## D32: Panels move on the GPU

Each vertex of the paper names its panel, and the vertex shader moves it with that panel's rigid motion. While a fold turns or a hinge moves, the renderer writes the motions and rebuilds, in place, only the joints between panels that turned against each other. It analyses the layers again only when the panels themselves change.

Why: a turning fold rebuilt the whole mesh every frame, 21 ms for The Champ. Moving the panels on the GPU brought a frame down to 1 ms. The shade inside folds (D66) raised it to 7 to 9 ms, because each frame worked out that shade's distances again for every vertex of the faces beside the fold and wrote those vertices whole; since D76 a frame costs 0.8 to 1.1 ms again (GeForce GTX 1650 machine, The Champ, measured on 2026-12-10 against a build from before D66 in the same runs: 1.0 to 1.3 ms).

The motions are part of the frame uniform, 256 per mesh. Not a texture and not a second uniform block: on a desktop OpenGL 3.3 context wgpu 30 leaves every block and every texture of a shader at binding 0, so a shader can read one of each (details in the crate README). Storage buffers are ruled out by D15.

## D33: Soft shadows from levels of the shadow map, without noise

The plane's shadow map is drawn at five sizes, each with texels four times as wide as the one before. A shadow reads the size whose texels are as wide as its penumbra, over a small fixed square of comparisons, and mixes two sizes. The penumbra grows with the distance from the plane to the surface, 1.8 cm per metre, as in percentage-closer soft shadows ([Fernando 2005](https://developer.download.nvidia.com/shaderlibrary/docs/shadow_PCSS.pdf)), but with the distance known from the plane's map instead of searched for.

Five levels, not three (changed 2026-12-10): with three, the widest filter was reached 1 m behind the plane, so a plane 0.75 m up and one 4 m up cast equally soft shadows. With five, the penumbra grows until 18 m behind the plane along the light, which is a plane 13 m above the floor, nearly the height of the ridge. Each level has a border of 3 texels in the atlas that is cleared and never drawn into, so the blur of a level reaches past the box the plane is drawn in and fades out there. Without it the soft shadow of a plane 9 m up was cut off along a straight line where its blur left the map (`the_soft_edge_of_a_high_shadow_has_no_cut`). Reading the next level is not the reason: the filter keeps its comparisons half a texel inside its own part of the atlas anyway.

Why: the old filter spread 16 comparisons over a wide disc and turned the pattern per pixel to hide the gaps. That gave a grainy smudge on the floor. A fixed square one texel apart has no gaps, so it needs no noise, and a coarser level makes it wider at the same cost. The cost of drawing the plane five times into the map is small beside the scene pass; the levels have 1024², 256², 64², 16² and 4² texels.

Also decided here: the map's size moves in steps, and its position lies on a grid of the coarsest level's texels, which moves with the plane since D75; and the plane lies near the light's end of the map's depth range, so a plane under the ridge (15 m) still casts on the floor.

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

## D66: The shade inside a fold lies where its flap hangs over the face

A face that a fold closes over is shaded inside the fold: the more the nearer the crease and the further the fold is closed. The shade reaches as far from the crease as the panel on the other side of the crease does, at most 4.5 cm, and only over the part of the face that this panel would cover if the fold were pressed flat (its outline on the paper mirrored across the crease). Beyond the panel's sides the shade fades out within 2 mm. The mesh gives each face vertex, for up to four such folds, the distance and how far the fold is closed (`crevice_distance`, `crevice_depth`); the shader takes the deepest.

Why: the shade used the distance to the one edge that each triangle of a face touches, and the faces are fans around the panel's centre. So on a panel beside a crease pressed flat, the whole fan triangle at the crease darkened, out to the panel's centre: a dark wedge beside the flap, where nothing hangs over the face. Now a fold pressed flat shades only the face under its flap, which no one sees, and the edge of the flap casts its own narrow step shade as before. A half-open fold, such as a wing that turns, or a dart's keel, still darkens its inside.

Cost: two more vertex inputs and two more values passed from the vertex to the fragment shader (11 of WebGL2's 15), and the faces are cut along the mirrored outlines, which adds vertices to the paper mesh. The distances on the paper do not change while the fold turns, so the mesh works them out once and a turning fold writes only how far each fold is closed (D76).

Which four folds a face keeps when more close over it (changed 2026-12-10): first those whose shade shows, that is those not pressed flat, the most closed first; then those pressed flat, whose shade lies under their flap; then those that open away from the face. Before, a face kept the four most closed, which preferred folds pressed flat over a half-open fold whose shade is seen. No face of the presets or the corpus has more than four, so no picture changed.

Rejected: shading by the distance to the crease alone. It removes the wedge but leaves a band of shade beside the sides of a triangular flap, as on The Basic's nose.

## D67: The hall's shadow map lies on the floor

The hall's shadow map projects each point along the sun's direction onto the floor, so its two axes are the floor's: a texel is a square of 6.45 cm on the floor. The map covers the box around the hall and its depth is the height along the sun. The surfaces drawn into it, the beams and the workbench, test their shadow 1.5 texels off themselves; the floor and the walls test themselves, since nothing of theirs is drawn into the map.

Why: the map looked at the hall from the sun with the hall's length on the map's 1024 rows and its width on the 2048 columns, so its texels were 1.6 cm across the hall and 11.2 cm along it, seen from the sun, and 1.9 cm by 13.6 cm on the floor. The beams' shadows on the floor and on the walls were coarse along the hall, and the offset of 1.5 texels moved the test point 17 cm off a surface, so the shadow of an arch's post on the wall began a hand's width away from the post. Fitting the map to what the camera sees ([Microsoft, Common Techniques to Improve Shadow Depth Maps](https://learn.microsoft.com/en-us/windows/win32/dxtecharts/common-techniques-to-improve-shadow-depth-maps)) would give finer texels near the camera, but the map would change with every camera move; the hall does not move, so one map for the whole hall is drawn once per frame at a fixed cost and its edges never crawl.

## D75: The plane's shadow map moves with the plane

The focus of the plane's shadow map lies on a grid of the coarsest level's texels that is fixed to the plane, not to the hall: the focus is the middle of the plane's box, moved to the nearest point of that grid (`plane_shadow_box`). The grid's points lie half a texel off the plane's origin, so a plane whose box is centred on its origin has its middle on the middle of a coarsest texel and always darkens that texel. So a plane that flies keeps its place on the texels of every level, and its shadow keeps its size and darkness from frame to frame. While a fold turns, the middle of the box moves against the plane's origin; the map then moves by one coarsest texel when the middle crosses onto the next.

Why: on a grid fixed in the hall, a plane slid across the few texels of the coarse levels that cover it (16 × 16 and 4 × 4 for the whole box). Each texel holds one depth, drawn where the plane covers its middle, so a whole texel of up to 11 cm switched on or off as the plane passed, and the shadow of a plane 3 m or 5 m up changed its darkness by 6 % and 28 % between two frames 5 mm apart. Now it changes by 0.05 % (`the_shadow_of_a_high_plane_keeps_its_darkness_while_the_plane_moves`). The grid itself is kept, with steps of one coarsest texel, so a turning fold does not move the map every frame; the margin of a third of the radius around the plane is the room for that step (half a coarsest texel, a quarter of the half side). The grid of [Microsoft, Common Techniques to Improve Shadow Depth Maps](https://learn.microsoft.com/en-us/windows/win32/dxtecharts/common-techniques-to-improve-shadow-depth-maps) is fixed in the world because there the map covers the view and the casters stand still; here the map covers one caster that moves.

Rejected: building each coarse level from the finer one as the nearest depth over its texels, in a pass that writes `frag_depth`. The shadow's darkness summed over the floor is the number of texels the plane darkens times their area, whichever way a texel is filled. With the nearest depth a texel switches when the plane's outline crosses its edge instead of its middle, which is just as often while the plane slides across fixed texels. It would also cost four more passes.

Still open: a plane that turns changes the texels it covers. Turned about the vertical in steps of 0.5°, which leaves the area of its shadow as it is, the dart changes the darkness of its shadow by up to 6 % between two frames 3 m up, 21 % 5 m up and 40 % 9 m up; on the grid fixed in the hall the steps were of the same size, at other heights. A shadow that stays even then needs a level that holds how much of a texel the plane covers instead of one depth, such as a filtered coverage map, and D33 rejected the second texture that needs. For the same reason, how dark the shadow of a plane under the ridge is depends on how the plane lies on the 4 × 4 texels of the coarsest level: a flat sheet 14.5 m up leaves the floor 0.905 of its light with the grid on the plane, and less than 0.85 where the grid in the hall happened to lie (`the_shadow_of_a_sheet_has_its_shape_and_a_narrow_soft_edge`, whose limit is now 0.95: the shadow must not vanish). A grid with the plane's middle on a texel corner instead made the dart's shadow 13 m up all but vanish (0.963 of the light).

## D76: What a turning fold changes lies in a vertex buffer of its own

The paper's vertices are split into two buffers. `PaperVertex` (68 bytes, 76 since D82) holds what stays while a fold turns: position, normal, paper coordinates, the layer values, the panel, and the distances of the shade inside folds (`crevice_distance`), which are measured on the flat paper. `FoldShading` (24 bytes) holds what the fold's angle sets: the crease line (`crease`, `bend`) and how far each fold is closed over the face (`crevice_depth`). A face gives each fold that closes over it a slot by its edge (`CreviceSlots`), chosen when the mesh is built; the slots change only when a face has more than four such folds and their order changes, and then `PaperMesh::follow` writes that face's distances anew.

Why: since D66 a turning fold worked out the shade's distances again for every vertex of the faces beside it and wrote those vertices whole: 7 to 9 ms of CPU per frame for The Champ, against 1.0 to 1.3 ms before D66. Now a frame writes the joints whole and the shading of those faces: for The Champ's last fold 2016 vertices of 68 bytes and 26 400 of 24 bytes, 0.77 MB, against 2.6 MB. `follow` alone takes 0.4 to 0.6 ms of the frame. The counts are tested, not the times, so the tests hold on a loaded machine: `a_turning_fold_moves_panels_and_patches_only_its_joints` and `a_turning_fold_costs_no_analysis_and_no_buffer_after_its_first_frame`.

Cost: a second vertex buffer per paper mesh and one more `set_vertex_buffer` per draw. The vertex inputs and the shader stay as they were.

## D82: The paper tests its shadow across its stack and off it by the level's texels

A point of the paper tests the plane's shadow map on the sun's side of its own stack. It first moves straight across the paper of its stack that lies toward the sun, along its normal: a surface that looks away from the sun by the reach behind it, its own layer included; a surface that looks toward the sun by the reach in front of it, which is 0 on the outside of a stack. The vertex holds both reaches as drawn, gaps between hovering layers included (`stack_reach`, from `pile::stack_reach`); rims and joints, whose place in the stack the mesh does not keep, take the thickness of their layers both ways. From there it moves off the paper by two texels along the normal turned to the sun and one texel along the light, in texels of the level it reads; the two levels that a soft shadow mixes are each read at their own point (`sun_visibility_lifted` in `light.wesl`). Model: [model.md, Bias and offsets](model.md#bias-and-offsets).

Why: the owner saw "weird shadows" on the wings of a falling dart (request 108) and light through the tip of a keel that should lie in shade (request 107). Before, the point moved along the light by the stack's thickness over the cosine to the light, kept at 0.25 or more, plus two texels of the finest level. Two faults came from that:

- On the far side of the plane, the filter reads a coarser level (a mix of levels 0 and 1, texels up to 1.3 mm), and two finest texels did not clear the paper's own depths within the filter's reach. A diving dart seen from below shaded its own wings in patches of half light: 1398 of 5150 pixels in the check of D83.
- At a thick nose the step along the light was 1 to 2 cm. From the keel's shaded side it passed the wing above the keel, so near the tip the keel tested a point above the wing and came out lit.

A step along the normal by the stack's reach is as long as the stack is thick at every angle, and texels of the level read grow with the filter's reach. The reach counts the gap where a layer hovers over thinner parts of its stack: the two walls of a dart's keel lie 0.7 mm apart behind the tail, and their faces inside the keel would shadow each other if the step counted only the layers at the point. The reach in front matters for a surface inside a stack that shows, such as the rounded folds at the front of a folded leading edge: without it the upper half of each fold tested inside the stack and came out as dark as its lower half (`a_stack_of_layers_grows_with_the_exaggeration_and_shows_its_layers`). The check of D83 dropped from 6.8 % of the paper's pixels to 2.0 % on the same views.

Cost: one more vertex input and one more value passed to the fragment shader (12 of WebGL2's 15), 8 bytes more per `PaperVertex`, and a second `map_point` per shadow lookup. `stack_reach` stays while a fold turns, like the rest of `PaperVertex` (D76); a turning flap leaves its stack within 0.3° (`MAX_TILT`), and the mesh is built anew.

Rejected: a larger step along the light only, scaled to the level. It moves the point by centimetres at grazing light and keeps the jump past the wing.

## D83: The plane's shadow is checked against rays cast on the CPU

A test draws the classic dart at four times the paper's thickness, level, diving at 60° and rolled by 90°, each from the sun's side, from the other side, from below, and from above with its shadow on the floor (`shadow_reference_test.rs`). The renderer draws only the share of the sun the plane lets through, as a grey (`Renderer::show_plane_shadow_only`, test builds only). For each pixel the CPU casts a ray from the camera through the triangles of the same paper mesh and the floor, and from the point it meets a ray toward the sun; that point is in shadow if other paper is in the way. Paper of the point's own stack does not count, because light shines through it. Pixels where paper and floor meet are left out, since a pixel there is a mix. The test fails when more than 3.5 % of the paper's pixels or 0.1 % of the floor's disagree; with D82 they are 2.8 % and 0.02 %.

Why: the owner asked for a ray-cast check that the renderer's shadows are right (request 107). A brute-force reference is plainly right and needs no library: a box around each panel skips most triangles, and the test takes about 40 s unoptimised. The pictures it keeps (`PAPER_RENDER_TEST_IMAGES`) show the pixels that disagree in red, which found the faults of D82.

What still disagrees: thin lines along the edges of shadows, where the filter blurs over two texels and the rays cut sharply, and the texel steps of a shadow cast at a grazing angle. A pixel counts as shadow below half the light, so a soft edge counts on one side only.

## Tests of the look

The renderer review planted 30 deliberate faults (a shadow removed, the haze off, the paper's back tinted like its front, and so on) and found that the tests missed 17. `look_test.rs` now measures each of these properties in a small picture. Rerun on the fixed renderer, the tests catch all 30 on Vulkan, and the 17 that were missed also on OpenGL (the other 13 were not rerun there).
