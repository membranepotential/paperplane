# The renderer: from a folded plane to a picture

How the program turns a folded plane, a pose and a camera into the pixels of one frame: the geometry it builds, the passes it draws, and the equations it shades with. The page follows the order in which a frame is made.

This page describes what the code does and names the place in the code next to each formula and constant. It holds no decisions. The reasons are in the decisions on [Rendering and look](README.md):

- [D14: Stylized papercraft](README.md#d14-stylized-papercraft): the look.
- [D15: Forward renderer within WebGL2 limits](README.md#d15-forward-renderer-within-webgl2-limits): the passes and the limits.
- [D31: A flat stack stands on its lowest face](README.md#d31-a-flat-stack-stands-on-its-lowest-face): the exaggerated thickness.
- [D32: Panels move on the GPU](README.md#d32-panels-move-on-the-gpu): turning folds.
- [D33: Soft shadows from levels of the shadow map, without noise](README.md#d33-soft-shadows-from-levels-of-the-shadow-map-without-noise): the shadow filter.
- [D34: GPU errors are values](README.md#d34-gpu-errors-are-values): errors.
- [D35: Low quality is the same look](README.md#d35-low-quality-is-the-same-look): the quality levels.
- [D94: A panel rests on the paper under it](README.md#d94-a-panel-rests-on-the-paper-under-it): steps and risers.
- [D102: Stacks hang on each other at their creases](README.md#d102-stacks-hang-on-each-other-at-their-creases): how the stacks of a plane meet.

Related pages: the crate's reference, [paper-render/README.md](../../crates/paper-render/README.md), lists modules, bind groups and vertex inputs. [Folding](../folding/README.md) defines the panels the renderer draws. [Flight, Frames](../flight/README.md#frames) defines the plane frame and the world frame. [Architecture, Tests](../architecture/README.md#tests) lists the kinds of tests. [Research: technology](../research/05-technology.md) holds the facts about wgpu and the browsers. Outside facts on this page carry a link in [Sources](#sources).

All paths in code references are relative to `crates/paper-render/` unless they start with another crate's name.

## Contents

1. [Symbols and terms](#symbols-and-terms)
2. [Overview](#overview)
3. [Input: the scene](#input-the-scene)
4. [The paper mesh](#the-paper-mesh)
5. [Folding on screen](#folding-on-screen)
6. [Cameras](#cameras)
7. [The passes of a frame](#the-passes-of-a-frame)
8. [Shadows](#shadows)
9. [Light and material](#light-and-material)
10. [Overlay: lines and the ghost](#overlay-lines-and-the-ghost)
11. [From light to the display](#from-light-to-the-display)
12. [Errors and limits](#errors-and-limits)
13. [Cost](#cost)
14. [Tests](#tests)
15. [What the renderer leaves out, and where it is weak](#what-the-renderer-leaves-out-and-where-it-is-weak)
16. [Sources](#sources)

## Symbols and terms

Lengths are in metres and angles in radians unless a unit is given. The CPU computes in 64-bit floats (`glam::DVec3`, `DMat4`) and hands the GPU 32-bit floats.

| Term | Meaning | Name in the code |
|---|---|---|
| Panel | A flat, convex piece of the folded sheet with one normal. The renderer's unit of geometry. | `paper_fold::Panel` |
| Face | One of the two sides of a panel as drawn: the panel's outline moved half the shown thickness along the normal, or against it. | `Surface::Face` |
| Rim | The wall along an edge of the sheet, between the two faces. | `Surface::Rim`, `rim` |
| Cap | A half-round rim on a crease edge that has no partner panel. | `rim` with `EdgeKind::Crease` |
| Joint | The curved strip of paper that connects two panels across a crease. | `joint` |
| Stack | Panels that lie on each other: parallel panels that overlap or meet at a crease. | `lifts` |
| Layer | One panel of a stack, counted at a point of a face. | `PaperVertex::layers` |
| Shown thickness | The paper's thickness times the exaggeration factor. | `Shown`, `Frame.paper.x` |
| Plane frame | The frame of the folded plane: +x to the nose, +y up, +z to the right wing. | `PlaneGeometry` |
| World frame | The hall: +X down the hall, +Y up, +Z to the thrower's right, floor at Y = 0. | `Pose` |
| Key light | The one directional light, standing in for sunlight through the skylights. The code calls it the sun. | `sun_direction`, `SUN_COLOUR` |
| Plane's map, hall's map | The two shadow maps: depth pictures seen from the key light, one fitted to the plane, one around the whole hall. | `light_view_proj`, `hall_light_view_proj` |
| Shadow atlas | The one depth texture that holds both maps. | `SHADOW_ATLAS_SIZE` |
| Level | One of three copies of the plane's map, each with texels four times larger than the one before. | `PLANE_SHADOW_LEVELS` |
| Texel | One element of a texture. | |
| Penumbra | The soft edge of a shadow. | |
| Scene colour target | The texture the scene pass draws into. | `Targets::hdr`, `SceneColour` |
| Output | Where the finished frame goes: the window, an image, or a scene texture. | `Output` |
| Frame uniform | The block of per-frame values every shader reads. | `FrameUniform`, `Frame` |
| Motion | The rigid motion of one panel from where its vertices were built to where it lies now. | `PaperMesh::motions` |

| Symbol | Meaning | Value or source |
|---|---|---|
| $R_P, \mathbf{p}_P$ | Rotation and position of the plane's pose | `Pose` |
| $t$ | Thickness of the paper | `Paper::thickness` |
| $k$ | Exaggeration factor, $k \ge 1$ | `Exaggeration` |
| $h$ | Half the shown thickness, $h = k\,t/2$ | `Shown::half` |
| $\beta$ | Width of the darkened band beside a layer, $\beta = 0.0012 + 4\,k\,t$ | `Shown::band` |
| $\mathbf{n}$ | Unit normal of a surface | |
| $\mathbf{l}$ | Unit vector toward the key light, $(-0.566,\ 0.707,\ -0.424)$ | `sun_direction` |
| $L$ | Number of layers at a point | `PaperVertex::layers` |
| $\mathbf{e}, \mathbf{T}$ | Eye and target of the camera | `Camera` |
| $d, \psi, \varphi$ | Distance, yaw and pitch of the orbit camera | `OrbitCamera` |
| $z_n$ | Distance of the near plane, 0.01 | `Camera::NEAR` |
| $e$ | Half the side of the plane's map | `plane_shadow_box` |
| $\tau_\ell$ | Width of a texel of level $\ell$ of the plane's map, $\tau_\ell = 4^\ell\,\tau_0$ | `Frame.shadow.y` is $\tau_0$ |
| $\tau_h$ | The side of a texel of the hall's map on the floor | `hall_texel`, `Frame.shadow.z` |
| $S$ | Comparisons along one side of the shadow filter: 3 or 2 | `Quality::shadow_filter` |
| $V_P, V_H$ | Share of the key light that the plane, and the hall's beams, let through: 1 lit, 0 shadowed | `sun_visibility`, `hall_visibility` |
| $X$ | Exposure, 0.62 | `EXPOSURE` |
| $\operatorname{mix}(a, b, w)$ | $a\,(1-w) + b\,w$ | WGSL `mix` |
| $\operatorname{ss}(a, b, x)$ | Smooth step: with $u = \operatorname{clamp}\!\left(\frac{x-a}{b-a}, 0, 1\right)$, the value $u^2(3-2u)$ | WGSL `smoothstep` |
| $(x)^+$ | $\max(x, 0)$ | |

## Overview

The renderer is a forward renderer: it draws each object once and computes its final colour while drawing it. It records three passes per frame. A pass is one run of draw calls into one set of textures. Figure 1 shows who does what and how often.

```mermaid
flowchart LR
  subgraph app["paper-app on the CPU"]
    A1["Screen chooses camera, pose and lines"]
    A2["Scene"]
    A1 --> A2
  end
  subgraph cpu["paper-render on the CPU"]
    R1["Stacking analysis<br/>when panels or layers change"]
    R2["Paper mesh<br/>when panels or layers change"]
    R3["Panel motions<br/>when the paper changes"]
    R4["Frame uniform and line instances<br/>every frame"]
    R1 --> R2 --> R3
  end
  subgraph gpu["GPU"]
    G0["Hall mesh and bench mesh<br/>built once"]
    G1["Pass 1 shadows"]
    G2["Pass 2 scene"]
    G3["Pass 3 present"]
    G1 --> G2 --> G3
  end
  A2 --> R1
  A2 --> R4
  R3 --> G1
  R4 --> G1
  G0 --> G1
```

*Figure 1. The work of one frame. The app builds a `Scene` of plain data. The renderer turns the plane's panels into a mesh only when they change, and sends the GPU a small block of values every frame.*

The renderer keeps within what WebGL2 can do: no compute shaders, no storage buffers, one colour target per pass. It opens every device with those limits, also on a desktop GPU, so that one code path runs everywhere (`Gpu::open` in `src/gpu.rs`, `Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits())`). The limit preset sets `max_storage_buffers_per_shader_stage` to 0, `max_uniform_buffer_binding_size` to 16 KiB and all compute limits to 0 [\[S1\]](#sources). The only limits taken from the adapter are the largest texture sides.

## Input: the scene

### What it does and why

The renderer has no knowledge of folding, flight or the interface. The app hands it a `Scene` per frame, and the renderer draws exactly that. This keeps the renderer testable with hand-made scenes and lets the same call draw the window, a screenshot and the small pictures of the gallery.

| Type | Fields | Meaning |
|---|---|---|
| `Scene` | `camera`, `plane`, `overlay` | One frame's content. `plane` is optional: a scene without a plane shows the empty hall. |
| `PlacedPlane` | `geometry`, `pose`, `exaggeration` | The folded plane, where it is, and how thick its paper is drawn. |
| `PlaneGeometry` | panels, paper | From `paper-fold`. Each `Panel` has an outline in the plane frame, the same corners on the flat sheet (`paper_points`), a unit normal and a rank in the flat packet. |
| `Pose` | `rotation`, `translation` | Plane frame to world frame: rotate, then move. |
| `Camera` | `eye`, `target`, `fov_y` | A perspective camera with +Y as up. |
| `OverlayLine` | `from`, `to`, `colour`, `width` | A straight line in the world, with a width in pixels of the output. |
| `ViewRect` | `min`, `max` | The part of the picture the camera's view is fitted into. An argument of the draw call, not a field of `Scene`. |

All of these are in `src/scene.rs` and `src/camera.rs`.

### The pose

A point $\mathbf{x}_p$ in the plane frame lies in the world at

$$\mathbf{x}_w = R_P\,\mathbf{x}_p + \mathbf{p}_P \tag{1}$$

*The pose rotates a point of the plane and then moves it.* The renderer normalises the quaternion and builds the matrix `plane_model` from it (`FrameUniform::new` in `src/renderer/frame.rs`). In flight the app sets $R_P$ to the body's orientation and $\mathbf{p}_P$ so that the centre of mass lands on the simulated position (`pose` in `paper-app/src/throw_stage/flight.rs`).

### What the app decides and what the renderer decides

| Decided by the app | Decided by the renderer |
|---|---|
| Camera, pose, which plane | The light, the hall, the materials |
| The exaggeration factor: 4 for every picture (`EXAGGERATION` in `paper-app/src/screen.rs`) | How the factor moves the layers ([The paper mesh](#the-paper-mesh)) |
| The overlay lines: fold lines, arrows, the flight trail, each as straight pieces with a colour and a width | How a line becomes pixels ([Overlay](#overlay-lines-and-the-ghost)) |
| The setting: `Setting::Workbench` while the packet lies flat in the Fold step, else `Setting::Hall` (`setting` in `paper-app/src/core/scene.rs`) | What the workbench looks like |
| The quality level and the cap on pixels per point | What a level changes ([The passes of a frame](#what-changes-with-the-quality-level-and-the-graphics-api)) |
| When a frame is drawn | What became of the frame ([Errors and limits](#errors-and-limits)) |

The flight trail is nothing special to the renderer. The app keeps the last 240 points of the flight and of 3 earlier flights (`TRAIL_POINTS`, `EARLIER_TRAILS` in `paper-app/src/throw_stage/mod.rs`) and sends each as a chain of `OverlayLine`s.

Two parts of the picture do not come from the renderer's scene shaders: the interface, and the marks and the fold preview on the paper. egui paints both on top (`paint_on_view` in `paper-app/src/core/scene.rs`). The renderer has a translucent ghost of a plane (`Renderer::set_ghost`), but the app does not call it.

### Limits of the input

- `Exaggeration::new` refuses factors below 1 and values that are not finite.
- A scene holds one plane. The gallery draws one picture per plane.
- The setting and the ghost are state of the `Renderer`, not fields of `Scene`: they hold until changed.

Tests: `exaggeration_rejects_thinner_than_real` in `src/scene.rs`; the app's contract with the renderer in `paper-app/src/core/tests.rs`.

## The paper mesh

### What it does and why

A `PlaneGeometry` describes paper without thickness. Drawn like that, a folded stack would be a flat sheet and its edges would vanish when seen from the side. `src/mesh/pile.rs` therefore builds a closed body: two faces per panel, walls along the sheet's edges, and curved strips around the folds. It also draws the paper thicker than it is, by the factor $k$, so that layers can be told apart at the size of a screen. Figure 2 shows the effect on a stack.

![A stack of layers in section, at its real thickness and with the thickness exaggerated](figures/layers-exaggeration.svg)

*Figure 2. A stack in section. (a) At its real thickness three layers are 0.3 mm high together. (b) With $k = 4$ every layer is four times as thick. The lowest face stays where it is; each layer above moves up by the extra thickness of the paper below it. (c) An upright stack, such as a dart's keel, grows to both sides of the plane through the origin of the plane frame.*

### Stacks and lifts

Two panels belong to one stack if they are parallel and one overlaps the other within 32 paper thicknesses along the normal, or if they are parallel and meet at a crease (`stacks`, `all_covers`, `STACK_REACH_LAYERS`). Layers closer than $t/4$ count as one level, at the middle of their heights, so the result is the same in a mirror image. Each stack has one normal $\mathbf{n}_s$, turned so that $\mathbf{n}_s \cdot \mathbf{Y} \ge 0$. The height of a panel is $q = \mathbf{n}_s \cdot \mathbf{x}$ for any corner $\mathbf{x}$ of its outline: the distance of its middle plane from the plane through the origin of the plane frame.

Every panel of a stack moves along $\mathbf{n}_s$ by its lift. Let $q_{\min}$ and $q_{\max}$ be the lowest and highest height in the stack, and $P(a, b)$ the amount of paper between the heights $a < b$, that is, how much of that range the layers fill at the real thickness (`Spread::paper_between`). The stack grows from one height, its anchor $a$:

$$a = q_0 + \left(q_{\min} - \tfrac{t}{2} - q_0\right)\,(\mathbf{n}_s \cdot \mathbf{Y}), \qquad q_0 = \operatorname{clamp}(0,\ q_{\min},\ q_{\max}) \tag{2}$$

*A flat stack ($\mathbf{n}_s \cdot \mathbf{Y} = 1$) is anchored at its lowest face; an upright stack ($\mathbf{n}_s \cdot \mathbf{Y} = 0$) at the height of the frame's origin; a leaning one in between.*

$$\operatorname{lift}(q) = \operatorname{sign}(q - a)\ (k - 1)\ P\big(\min(q, a),\ \max(q, a)\big) \tag{3}$$

*A layer moves away from the anchor by $k-1$ times the paper that lies between the anchor and its middle.* The paper is so scaled by $k$ about the anchor, while empty gaps between layers keep their width. Layers that touched still touch. In Figure 2 (b) the three lifts are $3 \cdot 0.5\,t$, $3 \cdot 1.5\,t$ and $3 \cdot 2.5\,t$.

Equation (2) holds for a stack that hangs on no other. Stacks joined by creases form a graph; in each connected part the stack with the fewest creases to the farthest stack (then the larger area, then the first) hangs on none, and every other stack $S$ hangs on the stack $S'$ through which a breadth-first walk from there reaches it (`Hanging`). Such a stack grows from its outer face on the side of $S'$:

$$a = \begin{cases} q_{\max} + \tfrac{t}{2} & S' \text{ lies above } S \text{ along } \mathbf{n}_s \\ q_{\min} - \tfrac{t}{2} & \text{otherwise} \end{cases} \tag{3a}$$

*That face stays the same face while $S$ turns about its creases* (`Anchor::Face`). After it has spread, $S$ moves as a whole. Let $M$ be its creases to $S'$, each from panel $p$ of $S'$ to panel $q$ of $S$, with the middles $\mathbf{e}_p$, $\mathbf{e}_q$ of the crease's part on each, the axis $\mathbf{u}$ along the crease and $\Pi_\perp\mathbf{v} = \mathbf{v} - (\mathbf{u}\cdot\mathbf{v})\,\mathbf{u}$:

$$\boldsymbol{\lambda}_q = \boldsymbol{\lambda}^{\text{own}}_q + \frac{1}{|M|} \sum_{(p, q') \in M} \Big(\boldsymbol{\lambda}_p - (k - 1)\,\Pi_\perp(\mathbf{e}_p - \mathbf{e}_{q'}) - \boldsymbol{\lambda}^{\text{own}}_{q'}\Big) \tag{3b}$$

*$\boldsymbol{\lambda}^{\text{own}}$ is the lift of equation (3) along $\mathbf{n}_s$. Each crease asks that across it the drawn ends lie $k$ times as far apart as the real ends: the drawn fold is the real fold grown by $k$ about its axis. The stack takes the mean.* The stacks are handled in the order of the walk, so $\boldsymbol{\lambda}_p$ is known. Every panel moves by one vector, so the rigid motions of [Folding on screen](#folding-on-screen) stay exact.

Code: `Spread::new`, `Spread::lift`, `Hanging`, `lifts`.

For a packet that lies flat, `DrawnPile::of` gives the drawn pile's lowest and highest face:

$$\text{bottom} = q_{\min} + \operatorname{lift}(q_{\min}) - h, \qquad \text{top} = q_{\max} + \operatorname{lift}(q_{\max}) + h \tag{4}$$

*The bottom equals the real bottom $q_{\min} - t/2$; the top lies $k$ times the real height above it.* The app uses `bottom` to stand the packet on the cutting mat with a clearance of 0.3 mm and `top` to place marks on the paper (`Bench::new` in `paper-app/src/fold_stage/bench.rs`).

Figure 3, a reference picture, shows the result: a packet on the mat, its layers readable as steps.

![The Fold step: a packet of a dart on the cutting mat](../../crates/paper-app/src/fold_stage/snapshots/steps-desktop.png)

*Figure 3. A reference picture of the app, at half size. Look at the edges where one layer ends on another: each is a step with a dark band beside it. The round marks and the grey lines on the paper are painted by egui, not by the renderer.*

### Faces, rims, caps and joints

Figure 4 shows how one panel becomes triangles.

![How one panel becomes faces, rims, caps and joints](figures/panel-mesh.svg)

*Figure 4. Left: a panel as a fan of triangles around the mean of its corners. Each fan triangle belongs to one edge and carries that edge's values. Right: the three ways an edge is closed, in section.*

**Faces** (`faces_of`). Let the panel have corners $\mathbf{q}_0 \dots \mathbf{q}_{m-1}$, centre $\mathbf{c} = \frac{1}{m}\sum \mathbf{q}_i$, normal $\mathbf{n}$ and lift vector $\boldsymbol{\lambda} = \operatorname{lift}(q)\,\mathbf{n}_s$. A vertex with the weights $(w_0, w_1, w_2)$ in the fan triangle of edge $i$ lies at

$$\mathbf{x} = w_0\,\mathbf{c} + w_1\,\mathbf{q}_i + w_2\,\mathbf{q}_{i+1} + \boldsymbol{\lambda} + \sigma\,h\,\mathbf{n}, \qquad \sigma = \pm 1 \tag{5}$$

*The face along the normal ($\sigma = 1$) and the face against it ($\sigma = -1$) are the panel's outline moved by the lift and by half the shown thickness.* Its normal is $\sigma\,\mathbf{n}$. Its paper coordinates are the same weights applied to the corners on the flat sheet, so the grain stays in place on the paper across folds.

A fan triangle is cut into pieces where other layers of the same stack begin (`pieces`), so that every piece has one layer count. The cuts run along the outlines of the covering panels and along those outlines widened by $\beta$.

**Rims** (`rim`). A sheet edge gets a flat wall between the two faces, with the outward direction $\mathbf{o}$ of the edge as its normal. $\mathbf{o}$ lies in the panel's plane, at right angles to the edge, pointing out.

**Caps** (`rim`). A crease edge, or a part of one, that no other panel continues gets a half-round wall of 4 segments (`CAP_SEGMENTS`). For $a = 0, \tfrac14, \dots, 1$ the wall passes through the edge point plus $h\,(\mathbf{n}\cos\pi a + \mathbf{o}\sin\pi a)$, and that direction is also the normal.

**Joints** (`joint`). Where two panels A and B meet at a crease, each side of the paper gets a curved strip from the face of A to the face of B that shows the same side. In section the strip is a cubic Bézier curve with the control points

$$\mathbf{p}_0 = \mathbf{a} + h\,\mathbf{n}_A', \quad \mathbf{p}_1 = \mathbf{p}_0 + \rho\,\mathbf{o}_A, \quad \mathbf{p}_2 = \mathbf{p}_3 + \rho\,\mathbf{o}_B, \quad \mathbf{p}_3 = \mathbf{b} + h\,\mathbf{n}_B' \tag{6}$$

$$\rho = \lVert \mathbf{p}_3 - \mathbf{p}_0 \rVert \left(\tfrac13 + \tfrac{\theta}{3\pi}\right), \qquad \theta = \arccos\big(\mathbf{o}_A \cdot (-\mathbf{o}_B)\big)$$

*The curve leaves A straight out across its edge and enters B the same way; its handles grow from a third of the gap for paper that goes straight on ($\theta = 0$) to two thirds for a fold pressed flat ($\theta = \pi$), which gives nearly a half circle.* Here $\mathbf{a}$ and $\mathbf{b}$ are the lifted edge points of A and B, $\mathbf{n}_A'$ and $\mathbf{n}_B'$ the face normals of the side in question, and $\mathbf{o}_A$, $\mathbf{o}_B$ the outward directions. The curve has 6 segments (`JOINT_SEGMENTS`). Its normals are the curve's tangent crossed with the crease direction, turned to point away from the middle of the paper. A wall closes each end of the joint. If the far face lies behind the direction in which the curve leaves, a straight strip closes the gap.

### Steps

A panel is one flat piece at the height of its thickest place. Only a stack whose anchor lies inside its paper steps, such as a keel that grows from the plane of symmetry; a stack that grows from an outer face (a pile on the mat, a hanging wing) keeps its panels flat, and a layer closes what is missing under it from outside. In a stack that steps, where layers between a panel and the anchor end, the panel's paper steps toward the anchor onto the next layer that still lies there (`Sag::offset`). Let the levels of the stack on the anchor's side of the panel be $\ell_1, \ell_2, \dots$, nearest first, each with its paper $P_j$ between the panel and the anchor; the levels beyond the anchor count too. At a piece of a face, a level is present if one of its layers lies on the piece (from the panel's covers). Levels farther away than the covers reach, 32 paper thicknesses, are left out: the panel neither steps over them nor onto them. Let $m$ be the farthest present level:

$$s = \sigma_a\,k \sum_{j < m,\ \ell_j \text{ absent}} P_j, \qquad \sigma_a = \operatorname{sign}\big(\mathbf{n} \cdot \mathbf{n}_s\,(a - q)\big) \tag{5a}$$

*The piece steps toward the anchor by the drawn paper of the levels missing under it, down to the farthest level that lies there; with no level present it does not step.* Within the strip $\beta$ wide beside each part of an edge that has a crease partner, $s = 0$ (`held_strip`), so the joint stays as it was; $\beta = 1.2\ \text{mm} + 4tk$ (`Shown::band`), 1.6 and 2.8 mm for 0.1 mm paper at $k = 1$ and 4, 1.64 and 2.96 mm for The Champ's 0.11 mm.

A layer rests on the layers between it and the anchor as they are drawn (`piece_steps`). The steps are worked out from the anchor outward; for each such layer $j$ present at the piece, with drawn depth $d_j$ over the piece (the least where its own pieces differ), and $A_j$ the paper of the absent levels between the panel and $j$,

$$|s| \le d_j + k\,A_j \tag{5b}$$

*so no layer passes another, whatever holds one back.* Equation (5) adds $s\,\mathbf{n}$ to every vertex of the piece. A step is constant over a piece, because the pieces are cut where the layers lying on the face change, and in a stack that steps also along the strips of the panel and of the layers on it.

**Risers.** Where two pieces share a stretch of their sides (a seam, `shared_sides`) and the piece beside lies lower along $\mathbf{n}$, two triangles per face side close the step. On the face along $\mathbf{n}$ the riser faces the lower piece; on the other face it faces this one. A riser is lit like a rim: it has no shade of a fold and counts as in the open. The seams' ends are weights on the piece's side, so no corner is added to a piece.

**Rims** follow the steps of the pieces along their edge (`edge_steps`, `rim_parts`).

### What a vertex holds

One vertex is 25 floats, 100 bytes, in two vertex buffers ([D76](README.md#d76-what-a-turning-fold-changes-lies-in-a-vertex-buffer-of-its-own)): what stays while a fold turns, 19 floats (`PaperVertex`), and what the fold's angle sets, 6 floats (`FoldShading`, marked *shading* below). The mesh is a plain triangle list without an index buffer.

| Field | Meaning | Used for |
|---|---|---|
| `position`, `normal` | In the plane frame, where the panel lay when the mesh was built | Geometry, light |
| `paper` | The point on the flat sheet, in metres | Grain |
| `edge_distance` | On a face: distance to the edge of this fan triangle, 0 on the edge and $d_i w_0$ inside, where $d_i$ is the distance from the centre to edge $i$. On a rim: 0 at one face, 1 at the other. | Crease lines, the seam on rims |
| `crease` (shading) | 1 if that edge is a crease, else 0 | Crease lines |
| `bend` (shading) | How far the paper turns at that crease, seen from this face: $\pm\,\theta/\pi$, positive for a ridge, negative for a groove | Crease lines |
| `layers` | $L$: how many layers lie at this place, this one included | Light that shines through |
| `stack_reach` | On a face $(d_b, d_a)$: how far the paper stacked with it reaches behind it, its own layer included, and in front of it at this place, as drawn. On a wall (rim, joint, riser) $(-d, d)$ with the thickness $d$ of its stack | The shadow offset, equation (25) |
| `covered` | Distance to the edge of the nearest layer lying on this face, at most $\beta$; 0 under such a layer | The step shade |
| `surface` | 0 front of the sheet, 1 back, 2 rim | Tint |
| `panel` | Index of the panel that carries this vertex | The motion, see [Folding on screen](#folding-on-screen) |
| `crevice_distance`, `crevice_depth` (shading) | For up to four folds that close over this face: $\delta_k$ and $q_k$ of equation (30); 0 for no fold | The shade inside a fold |

`edge_bend` sets `crease` and `bend` per edge. The angle is $\theta = \arccos(-\mathbf{o}_{\text{this}} \cdot \mathbf{o}_{\text{other}})$: 0 where the paper goes straight on, $\pi$ where it folds back on itself. An edge with $\theta < 0.02$ whose partner lies more than $t/2$ higher or lower is no crease: it is one flat layer stepping over the edge of the layer below (`FLAT_ANGLE`).

### Limits of the mesh

- A fan triangle has the crease values of one edge only. So the crease line follows the fan triangle's edge, while the shade inside a fold has values of its own that follow the crease over the whole face (equation (30)).
- Panels are flat. Curved paper is drawn as the panels `paper-fold` hands over.
- A stack is found among parallel panels only. Two panels that are almost parallel are two stacks, each with its own anchor.
- A piece can step deeper than every piece beside it, a pit ([D94](README.md#d94-a-panel-rests-on-the-paper-under-it), open).
- Within $\beta$ of a crease with a partner, a panel does not step. Below a wing, a keel's wall stands there where the paper folded in elsewhere along the crease puts it, and a riser leads to where it touches the other wall.
- The exaggeration moves layers apart, so a drawn plane is up to $k$ times thicker than the simulated one. The flight model uses the real thickness.

Tests in `src/mesh/tests.rs` and `src/mesh/stack.rs`: `exaggeration_spreads_the_stack_so_layers_touch_without_crossing`, `a_flat_packet_stands_on_its_lowest_face_and_grows_upward`, `a_stack_spreads_from_its_bottom_the_more_the_flatter_it_lies`, `the_layers_of_every_keel_touch_from_wall_to_wall`, `every_fold_between_stacks_is_the_real_fold_grown`, `every_face_reaches_the_outsides_of_its_stack_where_it_lies`, `a_plane_of_many_steps_stays_within_the_bounds_of_its_breaking_test` (ignored; release builds), `a_fold_is_a_crease_with_a_joint_instead_of_two_caps`, `the_layer_count_follows_the_folded_strips`, `every_triangle_has_area_and_turns_toward_its_normals`, `a_symmetric_plane_gives_a_symmetric_mesh`, `every_plane_of_the_corpus_gives_a_sound_mesh`. In pictures: `a_stack_of_layers_grows_with_the_exaggeration_and_shows_its_layers` in `src/image_test.rs`.

## Folding on screen

### What it does and why

While a fold turns, the app hands the renderer a new `PlaneGeometry` every frame: the same panels, one group of them turned about the hinge by the angle of that frame (`turned` in `paper-app/src/fold_stage/folding.rs`; 0.4 s per fold, eased with $s^2(3-2s)$, the angle kept between 1° and 179°). Building the mesh anew for each of these frames took 21 ms for a plane of 64 panels ([D32](README.md#d32-panels-move-on-the-gpu)). The renderer instead keeps the vertices and tells the GPU how each panel moved. Figure 5 shows the idea.

![A turning flap in section: the placement when the mesh was built, the placement now, and the motion between them](figures/turning-flap.svg)

*Figure 5. A flap turns about its hinge. Its vertices stay in the vertex buffer where the flap lay when the mesh was built (grey). The vertex shader applies the flap's motion to each of them (blue). Only the joint at the hinge changes shape; the CPU makes it anew.*

### The motion of a panel

A panel's placement is a frame in its plane: an origin $\mathbf{o}$ (with the lift added) and the matrix $A = [\mathbf{u}\ \mathbf{v}\ \mathbf{n}]$ of two directions in the plane and the normal (`Placement`). Let $(\mathbf{o}_0, A_0)$ be the placement when the mesh was built and $(\mathbf{o}, A)$ the placement in this frame. The motion between them is

$$R = A\,A_0^{\mathsf T}, \qquad \mathbf{s} = \mathbf{o} - R\,\mathbf{o}_0 \tag{7}$$

*$R$ turns the built frame into the frame of now, and $\mathbf{s}$ moves the built origin to the origin of now.* (`Placement::motion_to`.) The vertex shader applies it to position and normal, and then the pose and the camera (`placed` and `vs_main` in `shaders/paper.wesl`):

$$\mathbf{x}_{\text{clip}} = M_{\text{view-proj}}\ M_{\text{plane}}\ \begin{pmatrix} R_i\,\mathbf{x} + \mathbf{s}_i \\ 1 \end{pmatrix}, \qquad i = \texttt{panel} \tag{8}$$

*A vertex is first moved with its panel, then placed in the world, then projected.* The shadow pass uses the same motion with the light's matrix (`vs_shadow`).

The motions are rows of 3 × 4 floats, 48 bytes each, stored behind the frame uniform in the same uniform block. There is room for 256 (`MOTION_ROOM`): 496 bytes of frame values plus 256 × 48 bytes are 12 784 bytes, below the 16 384 bytes that WebGL2 guarantees for a uniform block [\[S2\]](#sources).

### What the CPU still does

Figure 6 shows what the renderer does with the plane of each frame.

```mermaid
flowchart TD
  Q1{"Same geometry and exaggeration<br/>as in the frame before"}
  Q1 -- yes --> K["Nothing to do"]
  Q1 -- no --> Q2{"Stacking still fits"}
  Q2 -- no --> B["Analyse the stacking and build the mesh<br/>write every vertex"]
  Q2 -- yes --> F["PaperMesh follow<br/>new motions, changed joints, fold shading"]
  F --> Q3{"A joint outgrew its room"}
  Q3 -- yes --> B2["Build the mesh with the kept stacking<br/>write every vertex"]
  Q3 -- no --> Q4{"At most 256 panels"}
  Q4 -- yes --> W1["Write the changed joints, the fold shading<br/>of their faces, and the motions"]
  Q4 -- no --> W2["Move every vertex on the CPU<br/>write every vertex"]
```

*Figure 6. What `PaperCache::update` in `src/renderer/paper.rs` does with the plane of a frame. A turning fold takes the path to the lower left: no analysis, no new mesh, no new buffer.*

The stacking is the slow part of the mesh: which edges are creases of which other panel, which panels cover which, and how the faces are cut (`Stacking::analyse`). It stays valid while the panels are the same on the flat sheet and cover each other in the same way (`Stacking::fits`).

`PaperMesh::follow` then does three things:

1. It computes the motion of every panel by equation (7).
2. For each joint whose two panels moved against each other, it builds the joint anew by equation (6) and writes it into the same place in the vertex list. A joint keeps room for 144 vertices (`JOINT_VERTICES`), its largest form; the rest is padding, triangles without area. The joint is stored in the built frame of its first panel and moves with that panel's motion.
3. It rewrites the second buffer, `FoldShading` (`crease`, `bend`, `crevice_depth`), on the faces of those panels, because the crease line and the shade show how far the fold is open. The distances of the shade (`crevice_distance`) are measured on the flat paper and stay; only a face with more than four folds closing over it can give its slots to other folds as they turn (equation (30)), and then `follow` writes that face's distances anew.

A plane with more than 256 panels gets every vertex moved on the CPU and written whole (`PaperMesh::moved_vertices`), with one identity motion.

### Limits of moving panels

- A new fold step changes the panels and needs the full analysis: about 45 ms for a plane of 64 panels on its first frame, of which 21 ms analyse the layers and 20 ms build the mesh ([Cost](#cost)). Before the cuts of `cut_along` were sped up, the analysis took 40 to 46 ms and the first frame 65 ms.
- The turning flap is a stack of its own while it is not parallel to the pile. It hangs on the pile at its crease (equation (3b)), so it meets the pile at every angle.
- `Stacking::fits` checks that the stacks it knows still hold: every layer lying on a panel is tilted against it by at most 0.3° (`MAX_TILT`), and each of its corners lies, seen from that panel, within half the darkened band (`Shown::band`) of where it lay. A plane that bends in flight moves its loose layers against each other by a tenth of a millimetre and tilts them by 0.087° at most (The Champ, throws at 15 and 28 m/s), well inside. A flap that opens from pressed flat leaves its stack at 0.3°: until then the darkening beside its edge and the layer count under it stay as when it lay flat. With the corners alone (half the band is 1.4 to 1.6 mm in the app), that lasted up to 1.2° (Suzanne) to 4.0° (Front Four), and the band visibly stayed on the panel below. With the former limit of 1 nm, a bending Champ had its layers analysed anew in every frame (22 ms a frame instead of 4). A new stack that forms when two separate parts come to lie on each other is not noticed: that place misses the step shade and the layer count until the stacking is analysed again.

Tests: `a_turning_fold_moves_panels_and_patches_only_its_joints` in `src/mesh/tests.rs` compares the moved mesh with one built from scratch, surface against surface, within 2 µm. It also counts what each frame writes: of the fixed part of the vertices only whole joints, and of the shading only the faces of the panels that turned. `a_turning_fold_costs_no_analysis_and_no_buffer_after_its_first_frame` in `src/fix_test.rs` holds the three counters of `Renderer::paper_work` at zero and the bytes a frame uploads below an eighth of the mesh's (The Champ: 9 %). Counts, not times, so the tests hold on a loaded machine.

## Cameras

### What it does and why

The renderer takes a `Camera` as plain data: eye, target and vertical field of view. Which camera a screen uses is the app's choice. The renderer offers one camera that input can drive, the `OrbitCamera`, and the mathematics from world to pixel that the app also needs for finding what the pointer touches.

### The orbit camera

The orbit camera circles a target at a distance. Figure 7 shows its parameters.

![The orbit camera from above and from the side, with yaw, pitch, distance and the floor clearance](figures/orbit-camera.svg)

*Figure 7. Left, from above: at yaw 0 the eye stands behind the target and looks down the hall; a positive yaw moves it toward +Z. Right, from the side: the pitch lifts the eye above the target.*

$$\mathbf{e} = \mathbf{T} + d \begin{pmatrix} -\cos\varphi'\cos\psi \\ \sin\varphi' \\ \cos\varphi'\sin\psi \end{pmatrix}, \qquad \varphi' = \max\!\left(\varphi,\ \arcsin\operatorname{clamp}\!\left(\frac{0.05 - T_y}{d},\,-1,\,1\right)\right) \tag{9}$$

*The eye lies on a sphere of radius $d$ around the target, and is lifted just enough to stay 0.05 m above the floor.* (`OrbitCamera::eye` in `src/camera.rs`.) The lift is computed, not stored, so the stored pitch comes back when the camera moves away from the floor.

| Parameter | Limits | Code |
|---|---|---|
| Yaw $\psi$ | Wrapped to $[0, 2\pi)$ | `OrbitCamera::orbit` |
| Pitch $\varphi$ | $-80°$ to $85°$ | `MIN_PITCH`, `MAX_PITCH` |
| Distance $d$ | 0.1 m to 40 m; `zoom` multiplies it | `MIN_DISTANCE`, `MAX_DISTANCE` |
| Eye height | At least 0.05 m above Y = 0 | `FLOOR_CLEARANCE` |
| Field of view | 50° by default; the app sets 40° | `OrbitCamera::new`, `FIELD_OF_VIEW` in `paper-app/src/view.rs` |

The app does not store an orbit camera. It stores what a screen asks for and what the player changed, and builds the orbit camera from both each frame (`ViewOffset::orbit_camera` in `paper-app/src/view.rs`). A screen asks for a subject, a sphere of radius $r$, and the app picks the distance at which the sphere just fits the narrower side of the view:

$$d = \text{room} \cdot \frac{r}{\sin\alpha}, \qquad \alpha = \min\!\left(\tfrac{\text{fov}_y}{2},\ \arctan\!\big(a \tan\tfrac{\text{fov}_y}{2}\big)\right) \tag{10}$$

*$\alpha$ is half the angle of view across the narrower side of a view $a$ times as wide as high; `room` above 1 leaves space around the subject.* (`Orbit::framing`.) A drag turns the view by 0.008 rad per point, and the player's zoom stays between 0.25 and 6 times that distance.

### Other cameras of the app

| Camera | Where | How it is placed |
|---|---|---|
| Fold step, packet flat | `paper-app/src/fold_stage/folding.rs` | Orbit at yaw 0°, pitch 58° over the cutting mat |
| Throw step, following the plane | `Follow` in `paper-app/src/throw_stage/camera.rs` | Stands 55° to the side of the flight direction and 14° above the plane (up to 40° for a plane that flies high or dives), at 16 radii of the plane, between 1.2 m and 6 m. Eye and look point follow with springs (rates 5 and 18 per second). At rest: 24° above, 11 radii. The eye is kept inside the hall. |
| Throw step, the player's own view | `OwnView` in the same file | An orbit camera the player drives |
| Start of the Throw step | `paper-app/src/core/scene.rs` | Eye $(-2, 1.6, 0)$, target $(6, 1.2, 0)$ |

A camera that looks at the flight from the side with a fixed eye exists only in the test screen (`side_camera` in `paper-app/src/probe.rs`).

### From world to clip space

Clip space is the space the GPU cuts triangles in before it divides by $w$. Three matrices take a world point there:

$$\mathbf{x}_{\text{clip}} = F\ P\ V\ \mathbf{x}_w \tag{11}$$

**The view matrix** $V$ (`Camera::view`) takes the world to the camera's frame: right-handed, looking along $-z$. With the forward direction $\mathbf{f} = \frac{\mathbf{T}-\mathbf{e}}{\lVert\mathbf{T}-\mathbf{e}\rVert}$, the side $\mathbf{s} = \frac{\mathbf{f}\times\mathbf{u}_0}{\lVert\mathbf{f}\times\mathbf{u}_0\rVert}$ and the up direction $\mathbf{u} = \mathbf{s}\times\mathbf{f}$:

$$V = \begin{pmatrix} \mathbf{s}^{\mathsf T} & -\mathbf{s}\cdot\mathbf{e} \\ \mathbf{u}^{\mathsf T} & -\mathbf{u}\cdot\mathbf{e} \\ -\mathbf{f}^{\mathsf T} & \mathbf{f}\cdot\mathbf{e} \\ \mathbf{0}^{\mathsf T} & 1 \end{pmatrix} \tag{12}$$

*The rows are the camera's side, up and backward directions; the last column moves the eye to the origin.* The reference up vector $\mathbf{u}_0$ is +Y. If the camera looks straight up or down ($\lVert\mathbf{f}\times\mathbf{Y}\rVert^2 < 10^{-12}$), $\mathbf{u}_0$ is +X, so the way down the hall is at the top of the picture. If eye and target coincide, the camera looks along +X.

**The projection matrix** $P$ (`Camera::projection`, glam's `perspective_infinite_reverse` [\[S3\]](#sources)). With $g = \cot(\text{fov}_y/2)$ and the aspect ratio $a$ (width over height):

$$P = \begin{pmatrix} g/a & 0 & 0 & 0 \\ 0 & g & 0 & 0 \\ 0 & 0 & 0 & z_n \\ 0 & 0 & -1 & 0 \end{pmatrix}, \qquad \text{depth} = \frac{z_{\text{clip}}}{w_{\text{clip}}} = \frac{z_n}{\zeta} \tag{13}$$

*A point at the distance $\zeta$ in front of the eye gets $w = \zeta$ and the depth $z_n/\zeta$: 1 on the near plane, falling toward 0 at infinity.* There is no far plane. Figure 8 shows the volume.

![The view volume with reversed depth, and the view rectangle inside the picture](figures/view-volume.svg)

*Figure 8. Left: the view volume starts at the near plane, 1 cm in front of the eye, and has no far end. Depth runs backward, from 1 near to 0 far. Right: the view rectangle. The scene fills the picture; the camera's target lands in the middle of the dashed part.*

This order is called reversed depth. A float has most of its precision near 0, and the mapping $z_n/\zeta$ crowds far points near 0, so the two effects cancel and the 110 m of the hall keep enough depth steps with a near plane at 1 cm [\[S4\]](#sources). The depth texture is `Depth32Float`, the scene pass clears it to 0 and keeps the fragment with the greater depth (`DEPTH_FORMAT` and `create_pipelines` in `src/renderer/pipelines.rs`, `scene_pass` in `src/renderer/mod.rs`).

**The fit matrix** $F$ (`ViewRect::fit`). Panels of the interface cover part of the picture. The app passes the free part as a `ViewRect` with the corners $\mathbf{m}$ (top left) and $\mathbf{M}$ (bottom right), as fractions of the picture from its top left corner. The projection uses the rectangle's aspect ratio $a = a_{\text{picture}}\,\frac{M_x - m_x}{M_y - m_y}$, and $F$ shrinks and moves the result into the rectangle:

$$F = \begin{pmatrix} M_x - m_x & 0 & 0 & m_x + M_x - 1 \\ 0 & M_y - m_y & 0 & 1 - (m_y + M_y) \\ 0 & 0 & 1 & 0 \\ 0 & 0 & 0 & 1 \end{pmatrix} \tag{14}$$

*Scale by the rectangle's size, then move the centre to the rectangle's centre in clip coordinates.* The scene is not cut at the rectangle; it continues behind the panels.

### From a pointer position to a ray

Picking, finding what the pointer touches, is the app's work. The renderer supplies the matrix. For a pointer at $(p_x, p_y)$ points in a window of $W \times H$ points (`Projection::ray` in `paper-app/src/screen.rs`):

$$x = \frac{2p_x}{W} - 1, \quad y = 1 - \frac{2p_y}{H}, \qquad \mathbf{r}(\delta) = \operatorname{dehom}\!\big((F P V)^{-1}\,(x, y, \delta, 1)^{\mathsf T}\big) \tag{15}$$

*The pointer becomes a point in clip coordinates; the inverse matrix takes it back to the world, once on the near plane ($\delta = 1$) and once at depth $\delta = 0.5$, which is 2 cm in front of the eye.* $\operatorname{dehom}$ divides by the fourth component. The ray starts at $\mathbf{r}(1)$ and runs along $\mathbf{r}(0.5) - \mathbf{r}(1)$. The app intersects it with a plane (`Ray::hit_plane`). It uses the camera of the frame on screen, which is the picture the player aims at.

The other direction is `Camera::to_ndc_in`: a world point to $(x, y, \text{depth})$, or `None` if $w \le z_n$, that is, if the point lies behind the near plane.

### Limits of the cameras

- The view matrix handles a camera that looks straight up or down, but a caller that derives a side direction itself from $\mathbf{f}\times\mathbf{Y}$ does not get that help. Equation (9) can put the eye straight above the target: when the target lies below the floor and $d$ is small, the clamp gives $\varphi' = 90°$.
- The pitch limits are not symmetric and stop 5° short of straight down.
- The near plane is fixed at 1 cm. Paper closer to the eye than that is cut.

Tests in `src/camera.rs`: `zero_yaw_and_pitch_looks_down_the_hall`, `pitch_and_distance_are_clamped`, `the_eye_stays_above_the_floor`, `the_target_projects_to_the_centre_with_reversed_depth`, `a_view_rect_moves_the_target_to_its_centre_and_keeps_its_aspect`, `up_and_right_in_the_world_are_up_and_right_on_screen`. In pictures: `a_camera_straight_above_its_target_sees_the_scene` and `the_far_window_shows_whole_through_a_narrow_lens` in `src/fix_test.rs`.

## The passes of a frame

### What it does and why

`Renderer::draw` in `src/renderer/mod.rs` records three passes into one command buffer and submits it. Figure 9 shows them with their targets.

```mermaid
flowchart TD
  P1["Pass 1 shadows<br/>hall beams, bench, then the paper five times<br/>depth only"]
  AT["Shadow atlas<br/>2048 by 2048, Depth32Float"]
  P2["Pass 2 scene<br/>paper, bench, hall, ghost, lines"]
  MS["Colour and depth with 4 samples<br/>not stored"]
  HDR["Scene colour target<br/>Rgba16Float or Rgba8UnormSrgb, 1 sample"]
  P3["Pass 3 present<br/>one triangle over the picture, then egui"]
  OUT["Output<br/>window, image or scene texture"]
  P1 --> AT --> P2
  P2 --> MS --> HDR
  HDR --> P3 --> OUT
```

*Figure 9. The three passes. The scene pass reads the shadow atlas; the present pass reads the scene colour target. With one sample per pixel the scene pass draws into the scene colour target directly.*

| Pass | Draws, in order | Target | Depth test |
|---|---|---|---|
| 1 shadows (`shadow_pass`) | The hall's arches and purlins, the bench in the workbench setting, into the hall's map. Then the paper into each of the five levels of the plane's map. No fragment shader. | Shadow atlas, cleared to 1 and stored | Standard depth: nearer to the light wins (`Less`) |
| 2 scene (`scene_pass`) | Paper, bench, hall. Then the ghost and the overlay lines, blended, without writing depth. | Scene colour target, cleared to $(0.6, 0.57, 0.52)$; depth cleared to 0, not stored | Reversed depth: `Greater` for what is opaque, `GreaterEqual` for ghost and lines |
| 3 present (`present_pass`) | One triangle that covers the picture: vignette, tone mapping, the sRGB curve. Then the interface (`egui_wgpu`). | The output, cleared to black | None |

The opaque things are drawn front to back, paper first. The hall fills the picture, so its expensive fragment shader runs only where nothing covers it.

[D15](README.md#d15-forward-renderer-within-webgl2-limits) lists four passes, with the overlay as its own. The code draws the overlay at the end of the scene pass, which saves a pass and lets the lines be multisampled with the scene.

### Multisampling

Multisampling stores several samples per pixel and averages them, which smooths the edges of triangles. At `Quality::High` the scene pass draws into a colour texture and a depth texture with 4 samples per pixel if the adapter can resolve the colour format and supports 4 samples for both (`SceneColour::max_samples`, `SCENE_SAMPLES`). The averaging, called the resolve, happens at the end of the pass into the scene colour target. The multisampled colour and the depth are discarded, not stored. On a tile-based GPU, as in phones, a multisampled target that is resolved in its own pass and not stored need not be written to memory at all [\[S5\]](#sources).

### The size of the scene

The scene may have fewer pixels than the output. For an output of $w \times h$ pixels with $\pi$ pixels per point of the interface (`Renderer::scene_size`):

$$w_s = \max\!\big(\operatorname{round}(c\,w),\ 1\big), \quad h_s = \max\!\big(\operatorname{round}(c\,h),\ 1\big), \qquad c = \min\!\left(\frac{\pi_{\max}}{\pi},\ 1\right) q \tag{16}$$

*The scene is drawn with at most $\pi_{\max}$ pixels per point, times the quality's scale $q$.* $\pi_{\max}$ is 2 by default (`DEFAULT_MAX_PIXELS_PER_POINT`), $q$ is 1 at High and 0.75 at Low. The present pass scales the scene up with a linear filter; the interface keeps the full resolution. A frame without an interface, such as a scene texture, counts as 1 pixel per point.

### What changes with the quality level and the graphics API

The app chooses `Quality::Low` on a software renderer and `Quality::High` otherwise (`Graphics::quality` in `paper-app/src/graphics.rs`), and switches to Low after the GPU ran out of memory.

| | `Quality::High` | `Quality::Low` |
|---|---|---|
| Scene size | Full, up to the cap | Three quarters of width and height |
| Samples per pixel | 4 where supported | 1 |
| Shadow filter | 3 × 3 comparisons | 2 × 2 comparisons |
| Light, haze, paper, shadow shape | The same | The same |

The second axis is the format of the scene colour target, which the adapter decides once (`SceneColour::of`). Figure 10 shows what follows from it.

```mermaid
flowchart TD
  A{"Can the adapter draw into<br/>Rgba16Float and read it"}
  A -- yes --> L["SceneColour Light<br/>target holds linear light"]
  A -- no --> D["SceneColour Display<br/>target holds display colours, 8 bits"]
  L --> L2["Scene shaders write light times exposure"]
  L2 --> L3["Present pass applies vignette and tone mapping"]
  D --> D2["Scene shaders apply vignette and tone mapping"]
  D2 --> D3["Present pass copies"]
```

*Figure 10. Where the tone mapping happens. With a float target it happens once per output pixel in the present pass. Without one it happens in every scene shader, so that the 8 bits hold the finished colour.*

| | WebGPU, Vulkan, Metal, DX12 | WebGL2, OpenGL |
|---|---|---|
| Scene colour target | `Rgba16Float` | `Rgba16Float` where the context can draw into float textures, else `Rgba8UnormSrgb`. WebGL2 needs the extension `EXT_color_buffer_float` for that [\[S6\]](#sources). |
| sRGB curve of a scene texture | The shader applies it (`fs_encoded`) | The same. The scene texture is `Rgba8Unorm` because wgpu's WebGL and GLES backends cannot view a texture in another format [\[S7\]](#sources). |
| Uniform block | 12 784 bytes | The same; the guaranteed size is 16 384 bytes [\[S2\]](#sources) |
| Shadow atlas side | 2048 | The same; the guaranteed largest texture side is 2048 [\[S2\]](#sources) |
| Blocks and textures per shader | One uniform block and at most one texture | The same. On OpenGL 3.3, wgpu 30 gives every block and every texture of a shader binding 0, see the crate's README, [One block and one texture per shader](../../crates/paper-render/README.md#one-block-and-one-texture-per-shader). |
| Reading pixels back | Native only | Not in the browser: pictures stay on the GPU as scene textures |

In the browser `BackendChoice::Auto` prefers WebGPU and falls back to WebGL2 if WebGPU's best adapter is a CPU renderer (`Gpu::with_window` in `src/gpu.rs`).

### Limits of the passes

- With `SceneColour::Light` the resolve averages light, before the tone mapping. An edge between a very bright and a dark surface, such as a beam against a skylight, is smoothed less than an edge between two mid tones, because the bright sample outweighs the others. This follows from the order of the steps; no test measures it.
- With `SceneColour::Display` the scene target has 8 bits per channel and clips at display white before the resolve.
- The scene and the interface share the present pass, so the interface cannot be drawn without the scene.

Tests: `low_is_a_cheaper_picture_of_the_same_look`, `an_8_bit_scene_target_shows_the_same_picture`, `the_edge_of_the_paper_is_smoothed` in `src/look_test.rs`; `the_low_quality_draws_the_same_scene` in `src/image_test.rs`.

## Shadows

### What it does and why

The key light casts two kinds of shadow: the plane's, which must be sharp enough to show the plane's outline from a few millimetres to 15 m above the floor, and the shadows of the hall's arches and purlins, which are far away and soft. Both use a shadow map: a depth picture drawn from the light, in which a point is in shadow if something nearer to the light was drawn at its place. One map cannot serve both, since the hall is 120 m long and the plane 0.3 m. So there are two maps in one texture, the shadow atlas (Figure 11).

![The layout of the shadow atlas](figures/shadow-atlas.svg)

*Figure 11. The shadow atlas. The hall's map fills the top, 2048 × 1018 texels. The plane's map is drawn five times below it, each level with a quarter of the side of the one before and a border of 3 cleared texels.*

The key light's direction is fixed: $\mathbf{l} = \frac{(-0.8,\ 1,\ -0.6)}{\lVert\cdot\rVert}$, 45° above the horizon, from behind the thrower and from the left (`sun_direction` in `src/renderer/shadow.rs`).

### The plane's map

The map is an orthographic box along the light, fitted to the plane (Figure 12).

![The box of the plane's shadow map: from the side along the light, and seen along the light](figures/shadow-frustum.svg)

*Figure 12. Left: the box is 40 m deep and the plane lies near its start, at depth 0.1, so everything that can receive the plane's shadow is inside. Right: across the light the box is a square around the ball that holds the plane, a third of the radius wider, and its middle sits on a grid of the coarsest level's texels that moves with the plane.*

**The size** (`plane_shadow_box`). Let $r$ be the radius of the ball around the plane's box (`Bounds::radius`).

$$w = \max\!\big(\tfrac43\,r,\ 10^{-3}\big), \qquad \Delta = \frac{2^{\lfloor \log_2 w \rfloor}}{8}, \qquad e = \left\lceil \frac{w}{\Delta} \right\rceil \Delta \tag{17}$$

*The half side $e$ is the wanted half side $w$, rounded up to one of eight sizes per doubling.* $r$ belongs to the plane's shape, not its pose. A fold that turns changes $r$ a little, but $e$ stays, so the texels keep their size. The margin $\tfrac43 = \frac{4}{4-1}$ comes from the coarsest level, which has 4 texels per side (`PLANE_SHADOW_MARGIN`): equation (18) moves the focus away from the plane's middle by up to half of one of them along each axis, $\tau_4/2 = e/4$, and the plane must stay inside: $r + e/4 \le e$. The texels are $\tau_\ell = 2e / (1024 / 4^\ell)$ wide, $\ell = 0, \dots, 4$: for a plane with $r = 0.16$ m, $e = 0.219$ m and $\tau_0 = 0.43$ mm, $\tau_1 = 1.7$ mm, $\tau_2 = 6.8$ mm, $\tau_3 = 27$ mm, $\tau_4 = 109$ mm.

**The position.** The focus $\mathbf{c}_f$ is the middle $\mathbf{c}$ of the plane's box in the world, moved onto a grid of the coarsest level's texels that starts at the origin $\mathbf{o}$ of the plane frame in the world ([D75](README.md#d75-the-planes-shadow-map-moves-with-the-plane)). With the two directions $\mathbf{a}_1, \mathbf{a}_2$ across the light:

$$\mathbf{c}_f = \mathbf{c} - \sum_{j=1}^{2} \mathbf{a}_j \left( ((\mathbf{c} - \mathbf{o})\cdot\mathbf{a}_j \bmod \tau_4) - \tfrac{\tau_4}{2} \right) \tag{18}$$

*The grid moves with the plane, so a plane that flies keeps its place on the texels of every level and its shadow keeps its size and darkness. The focus moves against the plane only in steps of one texel of the coarsest level, when a turning fold moves the middle of the box that far.* On a grid fixed in the hall, a plane 5 m up changed the darkness of its shadow by up to 28 % between two frames 5 mm apart; now by 0.05 %.

**The matrix** (`light_view_projection`). The light's eye is $\mathbf{c}_f + 4\,\mathbf{l}$ (4 m toward the light: `SHADOW_DEPTH` 40 m times `SHADOW_FOCUS` 0.1), looking at $\mathbf{c}_f$ with +X as up. With $V_L$ built like equation (12):

$$M_L = O\,V_L, \qquad O = \begin{pmatrix} 1/e & 0 & 0 & 0 \\ 0 & 1/e & 0 & 0 \\ 0 & 0 & -1/40 & 0 \\ 0 & 0 & 0 & 1 \end{pmatrix} \tag{19}$$

*Across the light, $\pm e$ maps to $\pm 1$; along the light, the depth runs from 0 at the light's eye to 1 at 40 m behind it.* A world point reads the map at $uv = (0.5 + 0.5x,\ 0.5 - 0.5y)$ with the depth $z$ (`map_point` in `shaders/light.wesl`).

The paper is drawn into the five levels with the same matrix and five viewports (`shadow_pass`, `PlaneShadowLevel`): sides 1024, 256, 64, 16 and 4 texels. Each level's part of the atlas is its side plus a border of 3 texels on every side (`PLANE_SHADOW_PAD`), which is cleared to the far depth and never drawn into; the parts start at x = 0, 1030, 1292, 1362 and 1384, at row 1018. The border gives the blur of a level room beyond the box the plane is drawn in: the coarsest level is only 4 texels wide, and a plane fills it nearly to its edge. Without the border, a point just outside the map counted as lit while one just inside was half in shadow, and the shadow of a plane 9 m up was cut off along a straight line. Reading the next level is not the risk: `in_atlas` keeps every comparison half a texel inside its own part.

### The hall's map

The hall's map is fixed (`HallShadow::new`, [D67](README.md#d67-the-halls-shadow-map-lies-on-the-floor)). It projects each point along the light onto the floor, so the map's axes are the floor's and its texels are square on the floor:

$$\begin{pmatrix} u \\ v \\ h \end{pmatrix} = \begin{pmatrix} x - \frac{l_x}{l_y}\,y \\[2pt] z - \frac{l_z}{l_y}\,y \\[2pt] \mathbf{x} \cdot \mathbf{l} \end{pmatrix} \tag{19a}$$

*$(u, v)$ is where the light through the point meets the floor, and $h$ how far the point lies toward the light.* This is an oblique parallel projection: the light's rays are its lines of sight. The corners of the hall's box, from $(-9, 0, -15)$ to $(111, 15, 15)$, give its range on the floor, $u$ from $-9$ to $123$ m and $v$ from $-15$ to $24$ m. One texel side fits both into the hall's part of the atlas, 2048 × 1018 texels:

$$\tau_h = \max\!\left(\frac{132\ \text{m}}{2048},\ \frac{39\ \text{m}}{1018}\right) = 6.45\ \text{cm} \tag{19b}$$

*The hall's length decides the texel.* The map is centred on the range, and $h$ is mapped to depths from 0 to 1 over the range of the corners. Only the arches and purlins are drawn into it (`casters` in `src/hall.rs`), and the bench in the workbench setting. The pass draws it again every frame: that costs little and saves clearing only the plane's part of the atlas.

Before 2026-12-10 the map looked at the hall from the light, with +X as up, which put the hall's 115 m on the map's 1024 rows: texels of 1.6 cm across the hall and 11.2 cm along it, seen from the light, which fall on the floor as 1.9 cm by 13.6 cm (`the_hall_map_has_square_texels_on_the_floor` on the old code). Shadow maps are usually fitted to what the camera sees, as in cascaded shadow maps [\[S14\]](#sources); the hall does not move, so one map for the whole of it is simpler and never moves its texels.

### The soft filter

A single comparison against the map gives a hard, stair-stepped edge. The renderer averages several comparisons, which is called percentage-closer filtering [\[S8\]](#sources). The sampler is a comparison sampler with linear filtering (`shadow_sampler` in `Renderer::new`): each lookup compares the four nearest texels with the given depth and returns the mix of the four results. WebGPU allows this filtering but leaves its exact result to the implementation [\[S9\]](#sources). Figure 13 shows the pattern.

![The sample pattern of the shadow filter at both quality levels, and the same pattern in the levels of the map](figures/shadow-filter.svg)

*Figure 13. Left and middle: the comparisons lie one texel apart around the point, so they leave no gaps, and the result changes smoothly as the point moves. Right: the pattern never grows. A wider penumbra reads a coarser level, where the same pattern covers a larger area.*

In a part of the atlas with $N$ texels per side (`filtered` in `shaders/light.wesl`):

$$\Phi(uv, z) = \frac{1}{S^2} \sum_{i=0}^{S-1} \sum_{j=0}^{S-1} C\!\left(uv + \frac{(i,\ j) - \frac{S-1}{2}}{N},\ z\right) \tag{20}$$

*The mean of $S \times S$ comparisons one texel apart, centred on the point.* $C$ is one filtered comparison: 1 where the point is nearer to the light than the map, 0 where it is behind. Every lookup is clamped half a texel inside its part of the atlas, so it never reads a neighbour (`in_atlas`). Because each comparison mixes four texels, the texels that count form a square $S + 1$ across whose rim fades out.

**The width of the penumbra** stands in for the size of the light without a search for the blocker. It grows with the distance between the plane and the receiver along the light (`sun_visibility`):

$$b = 40\,(z - 0.1)^+, \qquad W = 0.018\,b \tag{21}$$

*$b$ is how far the receiver lies behind the middle of the plane, in metres; the penumbra is 1.8 cm wide per metre of that distance.* (`SHADOW_SOFTNESS`.) On the paper itself $W$ is a fraction of a millimetre; one metre behind the plane it is 1.8 cm. The levels limit how wide it can get, see [Limits](#limits-of-the-shadows).

**The level** is the one whose filter is as wide as the penumbra (`level_for`):

$$\ell = \operatorname{clamp}\!\left(\log_4 \max\!\left(\frac{W}{S\,\tau_0},\ 1\right),\ 0,\ 4\right) \tag{22}$$

$$V_P = \operatorname{mix}\!\big(\Phi_{\lfloor\ell\rfloor},\ \Phi_{\min(\lfloor\ell\rfloor + 1,\ 4)},\ \ell - \lfloor\ell\rfloor\big) \tag{23}$$

*The shadow is read in the two levels beside $\ell$ and mixed, so the width changes without a step.* A point with a depth outside $[0, 1]$, or outside the coarser level's part of the atlas, border included, is lit: $V_P = 1$.

This is the penumbra estimate of percentage-closer soft shadows [\[S13\]](#sources), $W = w_{\text{light}}\,(d_{\text{receiver}} - d_{\text{blocker}}) / d_{\text{blocker}}$, simplified for a light at infinity: the blocker's distance is the plane's middle, known from the box, so there is no blocker search, and the width grows linearly with $b$. Instead of a filter kernel that grows with $W$, the kernel stays $S \times S$ and the level grows. The widest filter, at level 4, is $W_{\max} = 256\,S\,\tau_0$: for the dart ($\tau_0 = 0.43$ mm) 33 cm at High and 22 cm at Low, reached $b = 18$ m and 12 m behind the plane, a plane 13 m and 8.6 m above the floor.

**The hall's shadow** uses the same filter in the hall's map, with $S$ from the quality level, and never goes fully dark (`hall_visibility`, `HALL_SHADOW_STRENGTH`):

$$V_H = 1 - 0.55\,\big(1 - \Phi_H\big) \tag{24}$$

*The beams take at most 55 % of the key light.*

Figure 14, a reference picture, shows the plane's shadow under a plane held over the floor.

![The Shape step: a dart over the parquet with its shadow](../../crates/paper-app/src/fold_stage/snapshots/shape-desktop.png)

*Figure 14. A reference picture of the app, at half size. The shadow on the floor has the dart's outline with a soft edge, because the dart hangs above the floor. The inner faces of the keel are shaded, and the face that looks down is lit by the fill light.*

### Bias and offsets

A surface compared against its own depth in the map shadows itself in a pattern of stripes, because the map stores one depth per texel. Two measures prevent that (Figure 15).

![Where a surface tests its shadow, and the bias of the map, in section](figures/shadow-offsets.svg)

*Figure 15. (a) A surface of the hall tests a point a few texels off itself along its normal. (b) The paper tests a point on the light's side of its own stack, then off it by texels of the level it reads ([D82](README.md#d82-the-paper-tests-its-shadow-across-its-stack-and-off-it-by-the-levels-texels)). (c) The map stores each depth a little farther from the light, the more the steeper the caster stands to the light.*

**In the map.** Both shadow pipelines use a depth bias of 0 constant and 1.5 slope-scaled (`paper_shadow`, `hall_shadow` in `create_pipelines`). The GPU adds 1.5 times the depth slope of the triangle per texel to each stored depth. Both pipelines draw front and back faces.

**At the receiver.** The offsets are multiples of a texel, so they follow the maps' resolution:

| Receiver | Point tested in the plane's map | Point tested in the hall's map | Code |
|---|---|---|---|
| Beams, bench, mat | $\mathbf{x} + 2\,\tau_0\,\mathbf{n}$ | $\mathbf{x} + 1.5\,\tau_h\,\mathbf{n}$ | `fs_main` in `shaders/hall.wesl` |
| Floor, walls, roof | $\mathbf{x} + 2\,\tau_0\,\mathbf{n}$ | $\mathbf{x}$ | `fs_main` in `shaders/hall.wesl` |
| Paper | $\mathbf{x} + d\,\mathbf{n}' + \tau_k\,(2\,\mathbf{n}' + \mathbf{l})$ in level $k$ | $\mathbf{x}$ | `fs_main` in `shaders/paper.wesl` |

$$\mathbf{n}' = \operatorname{sign}(\mathbf{n}\cdot\mathbf{l})\,\mathbf{n}, \qquad d = \begin{cases} d_a & \mathbf{n}\cdot\mathbf{l} \ge 0 \\ d_b & \text{otherwise} \end{cases} \tag{25}$$

*$\mathbf{n}'$ is the face's normal turned toward the light. $d_b$ and $d_a$ are how far the paper stacked with the surface reaches behind it, its own layer included, and in front of it, as drawn at the place of the face's piece: the layers that lie there count where they are drawn, with the steps of their pieces over this piece, the far one where those differ (`stack_reach`, from `Sag::reach`); $d_a$ is 0 on the outside of a stack. Walls (rims, joints, risers), whose normal runs along their stack or out of it, take the thickness $d$ of their layers; one that faces away from the light moves along $\mathbf{n}' = \mathbf{n} - 2\,(\mathbf{n}\cdot\mathbf{l})\,\mathbf{l}$, its normal mirrored about the light, by $d$, off its own paper and toward the light's side of its stack. $\tau_k$ is a texel of the level $k$ that is read; the two levels that a soft shadow mixes are each read at their own point.* Only what is drawn into the hall's map can shadow itself in it, so the floor, the walls and the roof test their own point: an offset there only moved the shadows away from what casts them. With $1.5\,\tau_h = 17$ cm before [D67](README.md#d67-the-halls-shadow-map-lies-on-the-floor), the shadow of an arch's post on the wall began well beside the post. The paper needs the step across its stack because light shines through it: a face that looks away from the light must not count its own stack as a blocker. Its step off the paper grows with the level, because the filter of level $k$ compares depths up to two of its texels away, and on a coarse level the paper's own surface lies at depths that differ by more than $2\,\tau_0$ within that reach ([D82](README.md#d82-the-paper-tests-its-shadow-across-its-stack-and-off-it-by-the-levels-texels)). Surfaces of the hall that face away from the light skip both lookups.

### The blob under the plane

A shadow from a light at 45° lands beside the plane, not below it, so it does not show how high the plane is. The hall's shader therefore darkens upward-facing surfaces straight below the plane (`contact_shadow` in `shaders/light.wesl`). With the plane's world box, middle $\mathbf{c}$ and half size $\mathbf{H}$, and a point $\mathbf{x}$ below it:

$$g = (c_y - H_y - x_y)^+, \qquad \rho = 0.004 + 0.2\,g, \qquad \kappa = \operatorname{ss}\!\left(0.2,\ 0.8,\ \frac{\rho}{\max(H_x, H_z, 0.01)}\right)$$

$$B = \frac{0.45}{1 + g/0.6}\ \operatorname{mix}(B_{\text{outline}},\ B_{\text{ellipse}},\ \kappa)\ \operatorname{ss}(0.5,\ 0.8,\ n_y) \tag{26}$$

*$g$ is the gap between the point and the plane's underside; the blob fades to half its strength at a gap of 0.6 m and changes from the plane's outline to an ellipse as the gap grows.* $B_{\text{outline}}$ looks straight up: it lifts the point to the plane's height and asks the plane's map whether the plane lies there, as the difference of two lookups at the depths just before and just behind the plane's height range. $B_{\text{ellipse}} = 1 - \operatorname{ss}\!\big(0.2,\ 1,\ \lVert (x_x - c_x,\ x_z - c_z) / (0.7\,(H_x, H_z) + \rho) \rVert\big)$. The surface's diffuse colour is multiplied by $1 - B$. There is no blob in a scene without a plane.

### Limits of the shadows

- The penumbra depends only on the distance behind the plane's middle, not on which part of the plane blocks the light. A long plane seen end-on from the light has one width for nose and tail.
- The penumbra stops growing at the coarsest level, at $W_{\max} = 256\,S\,\tau_0$: for the dart 33 cm at High, under a plane 13 m up; at Low 22 cm, under a plane 8.6 m up. Higher, it stays at that width. A plane larger than the dart has coarser texels and reaches it later.
- Measured on a flat A4 sheet over the floor (`the_soft_edge_of_a_shadow_grows_with_height`, the middle 60 % of the soft edge, the pixels between 20 % and 80 % deep, at High; the same on Vulkan and OpenGL):

  | Sheet above the floor | 0.1 m | 0.5 m | 1 m | 2 m | 4 m |
  |---|---|---|---|---|---|
  | $W$ of equation (21), the whole penumbra | 2.5 mm | 13 mm | 25 mm | 51 mm | 102 mm |
  | Measured, five levels | 1.6 mm | 9.6 mm | 17.6 mm | 38.6 mm | 55.4 mm |
  | Measured, three levels (before 2026-12-10) | 1.8 mm | 10.4 mm | 15.9 mm | 16.5 mm | 15.2 mm |

  The middle 60 % of a linear edge would be 0.6 $W$; at 4 m the two soft edges of the 21 cm sheet begin to meet, so less is measured.
- The hall's map has texels of 6.45 cm on the floor. A point that moves 1 m up a wall moves 1 m on the floor along the light, so on the walls the texels are about as large.
- The filter's width in equation (20) assumes that a comparison sampler mixes four texels. An implementation that filters otherwise gives a slightly narrower or wider edge.
- The paper receives the hall's shadow without an offset.
- Only the plane, the beams and the bench cast shadows. The paper does not shadow itself in fine detail at the real thickness: the offset $s$ skips its own stack.

Tests in `src/look_test.rs`: `the_beams_of_the_hall_shade_the_floor` (the darkest part of a strip of floor is below 0.6 of the brightest), `a_plane_in_flight_darkens_the_floor_straight_below_it` (the blob takes between 7 % and 40 %), `the_shadow_of_a_sheet_has_its_shape_and_a_narrow_soft_edge` (the shadow's area within 10 % of the sheet's, a soft edge of 3 to 25 mm, at most 12 pixels change when the sheet turns by 0.02°, and a sheet 14.5 m up still casts), `the_soft_edge_of_a_shadow_grows_with_height` (under 4 mm at 10 cm, at least 1.25 times wider at each of 0.5, 1, 2 and 4 m than at the height before, and 2.5 times wider at 4 m than at 1 m). In `src/renderer/shadow.rs`: `the_hall_map_has_square_texels_on_the_floor` (equal steps along and across the hall, at most 7 cm). `a_scene_without_a_plane_has_no_blob_on_the_floor` in `src/fix_test.rs`.

## Light and material

### What it does and why

The look is matte paper in a daylit hall ([D14](README.md#d14-stylized-papercraft)). Paper has no highlight, so its colour does not depend on where the eye is. What makes paper read as paper is in the shader: light that shines through a single sheet, a fine grain, lines at the creases, and darkness where layers lie close.

Figure 16 shows the directions that enter the paper's colour.

![The vectors of the paper's shading at a point on the lit face and at a point on the face that looks away](figures/shading-vectors.svg)

*Figure 16. At P the face looks toward the key light: the light counts with the cosine of the angle $\theta$. At P′ the face looks away: it gets the share of the light that came through the layers.*

### The paper's colour

All of this is `fs_main` in `shaders/paper.wesl`. The colour written for a fragment is

$$\mathbf{C} = X \cdot \operatorname{haze}\!\big(\boldsymbol{\rho} \odot \mathbf{E}\big) \tag{27}$$

*The surface colour $\boldsymbol{\rho}$ times the arriving light $\mathbf{E}$, per colour channel, then haze, then the exposure.*

**The arriving light:**

$$\mathbf{E} = \mathbf{E}_K\ V_P\,V_H\ (D + T)\ (0.4 + 0.6\,O)\ +\ (\mathbf{E}_F + \mathbf{E}_S + \mathbf{E}_\Lambda)\ O \tag{28}$$

*The key light, cut by the two shadows and partly by the occlusion, plus the fill light, the skylight and the lamp, cut fully by the occlusion.*

| Symbol | Term | Formula | Code |
|---|---|---|---|
| $\mathbf{E}_K$ | Key light colour | $(1.45,\ 1.36,\ 1.2)$ | `SUN_COLOUR` |
| $D$ | Diffuse, wrapped | $\left(\dfrac{\mathbf{n}\cdot\mathbf{l} + 0.05}{1.05}\right)^+$ | `WRAP` |
| $T$ | Light that came through | $0.32 \cdot 0.3^{\,(L-1)^+}\ (-\mathbf{n}\cdot\mathbf{l})^+$ | `THROUGH`, `TRANSMIT` |
| $\mathbf{E}_F$ | Fill | $\operatorname{mix}\!\big((0.64, 0.67, 0.72),\ (0.3, 0.33, 0.37),\ \tfrac{n_y + 1}{2}\big)$ | `UNDER_FILL`, `SKY_COLOUR` |
| $\mathbf{E}_S$ | Skylight | $(3.6,\ 3.8,\ 4.2)\ \dfrac{(\mathbf{n}\cdot\hat{\mathbf{r}})^+}{\max(\lVert\mathbf{r}\rVert,\ 0.5)}$, with $\mathbf{r} = (0,\ 14.5 - x_y,\ -x_z)$ | `skylight` |
| $\mathbf{E}_\Lambda$ | Lamp, workbench only | $(0.5,\ 0.34,\ 0.19)\ \operatorname{ss}(0.2,\ 0.75,\ \hat{\lambda}_y)\ \dfrac{(\mathbf{n}\cdot\hat{\boldsymbol{\lambda}})^+}{\max(\lVert\boldsymbol{\lambda}\rVert,\ 0.1)^2}$, with $\boldsymbol{\lambda}$ from the point to the lamp at $(-3.85,\ 1.6,\ -0.4)$ | `lamp_light` |

Each term in words:

- **Diffuse, wrapped.** Plain diffuse light is the cosine $\mathbf{n}\cdot\mathbf{l}$. Wrap lighting adds a small constant and rescales, so the light reaches a little past the line where the surface turns away [\[S10\]](#sources). The wrap is 0.05: small, so that faces at different angles still differ.
- **Light that came through.** A face that looks away from the key light gets 32 % of it through one sheet, and 30 % of that for each further layer. Two layers pass 9.6 %, three 2.9 %. The same shadows apply, tested beyond the stack by equation (25).
- **Fill.** Light from all around: on a face that looks down, the pale light the floor and walls send back; on a face that looks up, the sky's.
- **Skylight.** The skylights along the ridge count as one line of light at $z = 0$, 14.5 m high. A line source falls off with the distance, not its square.
- **Lamp.** A point light in a shade over the workbench: full straight below, none sideways, falling off with the square of the distance. Its strength is 0 in the hall.

**The occlusion** $O$ darkens places that light reaches badly. It is not computed from the geometry around the point but from three values the mesh hands over:

$$O = \big(1 - 0.6\,\sigma_{\text{step}}^2\big)\,\big(1 - 0.5\,\sigma_{\text{crevice}}\big)\,\big(1 - 0.3\,\sigma_{\text{seam}}\big) \tag{29}$$

$$\sigma_{\text{step}} = 1 - \operatorname{ss}(0,\ \beta + \varepsilon,\ \texttt{covered})$$

$$\sigma_{\text{crevice}} = \max_k\ q_k\,\big(1 - \operatorname{ss}(0,\ 1,\ \delta_k)\big)$$

*The step shade darkens a face beside the edge of a layer lying on it, over the band $\beta$. The crevice shade darkens a face inside a fold that closes over it, the more the nearer the crease and the further the fold is closed, see equation (30). The seam shade draws a fine line on a rim where the faces of stacked layers meet.* $\varepsilon$ is the change of `covered` over one pixel, which keeps the band from flickering when it is thinner than a pixel. $\sigma_{\text{seam}}$ is $1 - \operatorname{ss}(0,\ 0.2 + \varepsilon',\ \min(a, 1-a))$ on rims, with $a$ the fraction across the rim, and 0 on faces. The key light takes only 60 % of the occlusion, since direct light reaches into corners that fill light does not.

**The shade inside a fold** (`ClosingFold` and `CreviceSlots` in `src/mesh/crevice.rs`, [D66](README.md#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face)). For each crease $k$ of a panel where the paper turns back over this face, with the fold closed by $q_k = \theta_k / \pi$, let $P_k$ be the panel on the other side, mirrored across the crease on the paper: where it would lie on this face if the fold were pressed flat. With $\mathbf{p}$ the point on the paper:

$$\delta_k = \max\!\left(\frac{\operatorname{dist}(\mathbf{p},\ \text{crease}_k)}{R_k},\ \frac{\operatorname{out}(\mathbf{p},\ P_k)}{0.002\ \text{m}}\right), \qquad R_k = \min\!\big(0.045\ \text{m},\ \max_{\mathbf{q} \in P_k} \operatorname{dist}(\mathbf{q},\ \text{crease}_k)\big) \tag{30}$$

*The shade reaches from the crease as far as the panel over the face does, at most 45 mm, and fades within 2 mm beyond that panel's sides.* $\operatorname{dist}$ is the distance to the crease's line and $\operatorname{out}$ how far a point lies outside a convex polygon, measured as the largest distance beyond one of its sides' lines (0 inside); off a corner this is less than the straight distance to the corner. Both are measured on the paper, where folding changes no length, so the mesh works $\delta_k$ out once, when it is built, and while the fold turns only $q_k$ changes (`PaperMesh::follow` writes it into `FoldShading`, [D76](README.md#d76-what-a-turning-fold-changes-lies-in-a-vertex-buffer-of-its-own)). The mesh cuts the faces along $P_k$ and along $P_k$ grown by 2 mm, so that the two terms are linear across each piece; within the 2 mm fade off a corner of $P_k$, $\operatorname{out}$ bends along the corner's bisector where the mesh has no cut, so there the interpolated shade departs a little from equation (30). A face has room for four such folds (`CREVICE_ROOM`); with more, it keeps first those whose shade shows, the folds not pressed flat, the most closed first, then those pressed flat, then those that open away from it (`CreviceSlots::choose`). Each fold keeps its slot on every vertex of the face. Pressed flat, the shaded part of a face lies under the flap, where no one sees it; the flap's edge then darkens the face beside it by the step shade, as any layer's edge does.

Before 2026-12-10 the shade was $\texttt{crease}\,(-\texttt{bend})^+\,(1 - \operatorname{ss}(0, 0.045, \texttt{edge\_distance}))$, with the values of the one edge each fan triangle touches. On a panel beside a crease pressed flat, the fan triangle at the crease was shaded out to the panel's centre: a dark wedge beside the flap (Figure 16b).

![Before and after: The Basic pressed flat, seen from above](figures/crevice-wedge.png)

*Figure 16b. The Basic and Front Four pressed flat on the mat, before (left of each pair) and after [D66](README.md#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face). Before, a dark wedge stood beside the flap; after, the faces beside a flap are as light as the rest, apart from the narrow step shade at the flap's edge.*

**The surface colour:**

$$\boldsymbol{\rho} = \mathbf{c}_{\text{tint}}\ (1 + G)\ \operatorname{mix}(1,\ K,\ \texttt{crease}) \tag{30}$$

*A tint per side, times the grain $G$, times the crease line $K$ on faces whose edge is a crease.* The tints are $(0.84, 0.81, 0.75)$ for the front of the sheet, $(0.80, 0.80, 0.775)$ for the back, a little cooler and greyer, and $(0.70, 0.67, 0.61)$ for rims (`FRONT_TINT`, `BACK_TINT`, `RIM_TINT`).

**The grain** (`grain`) is three layers of noise in paper coordinates $\mathbf{u}$ (metres on the flat sheet):

$$G = 0.05\,\tilde{N}\big(\mathbf{u} \odot (1100, 2600)\big)\,\phi_{1/1100} + 0.035\,\tilde{N}(4200\,\mathbf{u})\,\phi_{1/4200} + 0.045\,\tilde{N}(60\,\mathbf{u})\,\phi_{1/60} \tag{31}$$

*Fibres along the paper's machine direction, a fine speckle, and slow clouds.* $\tilde{N} = \operatorname{fbm} - 0.5$, where `fbm` is four octaves of value noise, each with 2.03 times the frequency and half the weight of the one before (`shaders/noise.wgsl`). $\phi_p = 1 - \operatorname{ss}(0.5,\ 2,\ f/p)$ fades a pattern of period $p$ out when the pixel's footprint $f$ on the paper approaches it (`detail_fade`), so fine grain does not shimmer in the distance. Because $\mathbf{u}$ belongs to the sheet, the grain runs on across folds. The grain is too fine to see in the half-size reference pictures on this page; the test `paper_has_grain_a_greyer_back_and_the_picture_a_vignette` measures it.

**The crease line** (`crease_shade`). With the distance $\delta$ to the crease, the width $w_c = 0.9$ mm (`CREASE_WIDTH`), the pixel's blur $\varepsilon$ and $m = \lvert\texttt{bend}\rvert$:

$$K = \begin{cases} 1 - (0.12 + 0.22\,m)\,\big(1 - \operatorname{ss}(0,\ w_c + \varepsilon,\ \delta)\big) & \text{groove } (\texttt{bend} < 0) \\[4pt] \big(1 - (0.08 + 0.1\,m)\,\text{core}\big)\,\big(1 + 0.07\,m\,\text{crest}\big) & \text{ridge } (\texttt{bend} \ge 0) \end{cases} \tag{32}$$

*A groove holds a dark line. A ridge has a fine dark core, where the fibres broke, with a slightly lighter crest beside it. A crease that lies flat ($m = 0$) leaves only a faint line.* Here $\text{core} = 1 - \operatorname{ss}(0,\ 0.35\,w_c + \varepsilon,\ \delta)$ and $\text{crest} = \operatorname{ss}(0.3\,w_c,\ w_c,\ \delta)\,\big(1 - \operatorname{ss}(w_c,\ 2.4\,w_c + \varepsilon,\ \delta)\big)$.

### The hall

The hall is one mesh built once (`src/hall.rs`): a floor, walls 4 m high, a roof that is half an ellipse rising to 15 m, arches every 6 m, six purlins, skylights along the ridge and a window in the far wall. It is 120 m long (X from −9 to 111) and 30 m wide. All patterns are procedural, computed in the fragment shader from world coordinates (`shaders/hall.wesl`): parquet, distance marks every metre with numbers every 5 m, the throw line, painted boards, and in the workbench setting a birch table with a green cutting mat that has a centimetre grid.

Its light (`fs_main` in `shaders/hall.wesl`):

$$\mathbf{E} = \mathbf{E}_K\,(\mathbf{n}\cdot\mathbf{l})^+\ V_P\,V_H\ (1 + 0.8\,\Pi)\ +\ (\mathbf{E}_A + \mathbf{E}_S)\,\Gamma + \mathbf{E}_\Lambda \tag{33}$$

$$\mathbf{C} = X \cdot \operatorname{haze}\!\big(\boldsymbol{\rho} \odot \mathbf{E}\,(1 - B) + \mathbf{E}_{\text{sheen}} + \mathbf{E}_{\text{emitted}}\big) \tag{34}$$

*Plain diffuse key light with both shadows, ambient light and skylight cut near the corners, the lamp; the blob under the plane darkens the diffuse part; a sheen and the glow of the glass are added.*

| Symbol | Term | Formula | Code |
|---|---|---|---|
| $\Pi$ | Sunlit patch, floor only | 1 where the ray from the floor point toward the light passes a skylight, with an edge 0.6 m wide; 0 on other materials | `skylight_patch` |
| $\mathbf{E}_A$ | Ambient | $\operatorname{mix}\!\big((0.16, 0.11, 0.07),\ (0.3, 0.33, 0.37),\ \tfrac{n_y+1}{2}\big)$ | `ambient` |
| $\Gamma$ | Corner shade | $\operatorname{mix}(0.55,\ 1,\ \operatorname{ss}(0,\ 2.5,\ \gamma))$, with $\gamma$ the distance to the nearest wall plus 0.6 times the height | `corner_shade` |
| $\mathbf{E}_{\text{sheen}}$ | Sheen of the varnish | $0.06\,\varsigma\,\big((\mathbf{n}\cdot\mathbf{h})^+\big)^{40}\,(3.6, 3.8, 4.2)$, with $\mathbf{h}$ halfway between the directions to the eye and to the ridge; $\varsigma$ is 1 on the floor, 0.4 on the mat, 0 elsewhere | `fs_main` |
| $\mathbf{E}_{\text{emitted}}$ | Glass | Skylights emit about $(3.4, 3.6, 4.0)$; the far window 0.22 of that | `glazing` |

The sheen is the only term in the renderer that depends on the eye.

### Haze

$$\operatorname{haze}(\mathbf{C}) = \operatorname{mix}\!\big(\mathbf{C},\ (0.78, 0.74, 0.68),\ 1 - e^{-0.003\,\lVert\mathbf{x} - \mathbf{e}\rVert}\big) \tag{35}$$

*A colour fades toward the haze colour with the distance to the eye.* (`apply_haze` in `shaders/light.wesl`.) At 110 m a colour keeps $e^{-0.33} = 0.72$ of itself.

### Limits of the shading

- There is one directional light and no light bounced between objects. The fill and the ambient terms are constants that depend only on the normal's height.
- The occlusion comes from three mesh values, not from the scene. Paper near the floor or near the bench is not darkened by them; only the blob does that, and only on the hall's surfaces.
- The paper has no highlight and no sheen.
- The crevice shade knows only the panel across each crease, not the flap beyond it: a flap made of several panels shades the face only as far as its first panel reaches.

Tests in `src/look_test.rs`: `paper_has_grain_a_greyer_back_and_the_picture_a_vignette`, `sunlight_shines_through_a_single_sheet` (a single sheet seen from below is more than 1.2 times brighter in the light than in shadow), `folded_layers_show_a_crease_a_step_and_a_crevice` (beyond the strip pressed onto the plate, from 3.7 mm on, the plate keeps more than 0.95 of a flat sheet's light; it kept 0.64 with the wedge), `a_half_open_fold_shades_the_face_inside_it_as_far_as_its_flap` (with the plate's strip standing up, the plate within its 5 mm keeps less than 0.92 of a sheet's light, beyond 7 mm more than 0.97), `haze_takes_contrast_from_the_far_end`, `the_numbers_on_the_floor_differ`. In `src/image_test.rs`: `the_dart_is_drawn_lit_and_casts_a_shadow`, `the_workbench_shows_the_packet_on_a_green_mat`, `a_symmetric_plane_looks_symmetric_from_above_and_ahead`.

## Overlay: lines and the ghost

### What it does and why

Fold lines, arrows and the flight trail are lines in the world that must keep their width in pixels at any distance, and show the interface's colours exactly, untouched by light and tone mapping. They are drawn at the end of the scene pass, tested against the scene's depth so that paper hides a line behind it.

### A line of constant width

Each `OverlayLine` is one instance of a quad of 6 vertices; there is no vertex buffer for the quad's shape (`LineInstance`, `vs_main` in `shaders/lines.wesl`). Figure 17 shows how the quad is placed.

![How an overlay line gets its width in pixels: the quad around the segment, and the coverage across the line](figures/line-width.svg)

*Figure 17. Left: the vertex shader projects both ends, then builds the quad on screen, one pixel wider than the line on every side. Right: the fragment shader fades the line out over one pixel at its edge.*

Let $\mathbf{a}$ and $\mathbf{b}$ be the two ends in clip space and $\mathbf{v} = \tfrac12 (w_s, h_s)$ the pixels per unit of normalised device coordinates.

$$\mathbf{g} = \left(\frac{\mathbf{b}_{xy}}{b_w} - \frac{\mathbf{a}_{xy}}{a_w}\right) \odot \mathbf{v}, \qquad \hat{\mathbf{g}} = \frac{\mathbf{g}}{\lVert\mathbf{g}\rVert}, \qquad \hat{\mathbf{g}}_\perp = (-\hat{g}_y,\ \hat{g}_x) \tag{36}$$

$$\mathbf{c}_{xy}' = \mathbf{c}_{xy} + \frac{\pm\rho\,\hat{\mathbf{g}} \pm \rho\,\hat{\mathbf{g}}_\perp}{\mathbf{v}}\ c_w, \qquad \rho = \frac{w}{2} + 1 \tag{37}$$

*$\mathbf{g}$ is the segment on screen in pixels. Each corner $\mathbf{c}$ (one of the two ends) moves by $\rho$ pixels along and across the segment; multiplying by $c_w$ undoes the division the GPU does afterwards.* $w$ is the line's width in pixels of the scene, which is the width the app gave times $w_s / w_{\text{output}}$ (`width_scale` in `Renderer::draw`).

An end behind the camera has no place on screen. The shader cuts the segment where it crosses $w = z_n$ before it divides, and drops a line that lies wholly behind.

The fragment shader measures the distance $\delta$ in pixels from the pixel to the segment, with the ends as round caps:

$$\text{alpha} = \operatorname{clamp}\!\left(\frac{w}{2} + \frac12 - \delta,\ 0,\ 1\right) \tag{38}$$

*Full inside the line, fading over one pixel centred on its edge.* The place of the pixel along and across the segment must vary linearly on screen. The vertex shader therefore passes it times $w_{\text{clip}}$, with $w_{\text{clip}}$ beside it, and the fragment shader divides. The shading language of WebGL2 has only perspective-correct and flat interpolation [\[S11\]](#sources).

**Depth.** The line's clip $z$ is multiplied by 1.002 (`DEPTH_LIFT`). With reversed depth this moves the line 0.2 % of its distance toward the eye, so a fold line on the paper wins the depth test. The pipeline tests with `GreaterEqual` and writes no depth.

**Colour.** A line's colour is linear RGB, converted from the interface's sRGB colours by `Colour::from_srgb8`. It must come out of the present pass unchanged. With a scene target that holds light, the shader writes the light that the present pass maps to that colour (`overlay_colour` in `shaders/frame.wesl`):

$$\mathbf{C}_{\text{line}} = \frac{\operatorname{tone}^{-1}(\mathbf{c})}{\operatorname{vignette}} \tag{39}$$

*The inverse of the tone mapping, divided by the vignette at that pixel.* (`pbr_neutral_inverse` in `shaders/display.wgsl`.) With a target that holds display colours it writes $\mathbf{c}$ itself.

**Dashes** are made on the CPU. `OverlayLine::with_pattern` cuts a line into solid pieces so that it starts and ends with a full dash: with a dash length $\ell_d$ and a pattern whose period is $p$ dashes long ($p = 1.6$ for dashed, $1.8$ for dash-dot), the number of repeats is $\max\!\big(\operatorname{round}((\ell/\ell_d - 1)/p),\ 1\big)$ and the unit length is $\ell / (\text{repeats} \cdot p + 1)$. The app chooses $\ell_d$ from the line's length on screen and stops at 256 dashes per line (`overlay_lines` in `paper-app/src/core/scene.rs`).

Figure 18, a reference picture, shows lines in use.

![The Throw step after a landing: the trail of the flight over the floor](../../crates/paper-app/src/throw_stage/snapshots/landed-desktop.png)

*Figure 18. A reference picture of the app, at half size. The trail of the flight is a chain of overlay lines: it keeps its width from near to far and passes behind nothing but the plane.*

### The ghost

`Renderer::set_ghost` shows a second plane as a translucent shape with an outline (`vs_ghost`, `fs_ghost` in `shaders/paper.wesl`). It uses the paper's mesh and motions, lifts the depth like a line, and draws the outline where `edge_distance` is within one pixel of an edge and on rims. Its fill is shaded by $1 - 0.15\,(1 - \lvert\mathbf{n}\cdot\mathbf{l}\rvert)$. The app does not use it: it paints the fold preview with egui.

### Limits of the overlay

- Lines are blended into the scene before the tone mapping when the target holds light. The middle of a line has exactly its colour; the half-covered pixels at its edge are a mix made in light, not in display colours, and can look a little lighter or darker than a mix on the display would.
- `width_scale` uses the ratio of the widths only. Equation (16) rounds width and height separately, so the two ratios can differ by a fraction of a pixel.
- Bright saturated colours lie beyond what the tone mapping can show; such a line comes out as the brightest colour of the same hue.
- A line has no joins. A chain of lines shows round caps at every point.

Tests: `overlay_dots_show_their_colour_exactly_and_on_the_correct_side`, `a_ghost_shows_translucent_until_cleared` in `src/image_test.rs`; `a_line_behind_the_paper_is_hidden` in `src/look_test.rs`; `a_line_that_ends_behind_the_camera_is_drawn` in `src/fix_test.rs`; the dash tests in `src/scene.rs`.

## From light to the display

### What it does and why

The scene shaders compute light, with values far above 1 at the skylights. A display shows values from 0 to 1 through the sRGB curve. Four steps go from one to the other.

**1. Exposure.** Every scene shader multiplies its light by $X = 0.62$ before it writes (`EXPOSURE`). Doing it there, not in the present pass, means that an 8-bit target clips only what the tone mapping would compress anyway.

**2. Vignette** (`vignette` in `shaders/display.wgsl`). With $uv$ from 0 to 1 across the picture:

$$\operatorname{vignette}(uv) = 1 - 0.35\,\lVert uv - (0.5, 0.5) \rVert^2 \tag{40}$$

*The picture darkens toward the corners, to 0.825 in a corner.*

**3. Tone mapping** (`pbr_neutral`). The renderer uses the Khronos PBR Neutral tone mapper [\[S12\]](#sources). For a colour $\mathbf{c}$ with $x = \min(c_r, c_g, c_b)$:

$$\mathbf{c}_1 = \mathbf{c} - f, \qquad f = \begin{cases} x - 6.25\,x^2 & x < 0.08 \\ 0.04 & \text{else} \end{cases} \tag{41}$$

$$p = \max(\mathbf{c}_1), \qquad p_n = 1 - \frac{0.24^2}{p - 0.52}, \qquad g = \frac{1}{0.15\,(p - p_n) + 1}$$

$$\operatorname{tone}(\mathbf{c}) = \begin{cases} \mathbf{c}_1 & p < 0.76 \\[2pt] g\,\dfrac{p_n}{p}\,\mathbf{c}_1 + (1 - g)\,p_n & \text{else} \end{cases} \tag{42}$$

*Below a peak of 0.76 the colour passes unchanged, apart from a small offset. Above, the peak is compressed toward 1 and the colour moves toward white.* Figure 19 shows the curve.

![The tone curve for a grey value: straight up to 0.8, compressed toward 1 above](figures/tone-curve.svg)

*Figure 19. The tone curve for grey. Paper in the key light lies on the straight part, so paper white stays paper white. Only the skylights and the brightest patches are compressed.*

**4. The sRGB curve.** A display expects values encoded with the sRGB curve. The window's surface and images use an sRGB format, which applies the curve when a value is written (`WindowSurface` in `src/gpu.rs`, `IMAGE_FORMAT`). A scene texture is `Rgba8Unorm`, so the shader applies the curve itself (`srgb_encode`, entry points `fs_encoded` and `fs_copy_encoded` in `shaders/present.wesl`):

$$\operatorname{srgb}(c) = \begin{cases} 12.92\,c & c \le 0.0031308 \\ 1.055\,c^{1/2.4} - 0.055 & \text{else} \end{cases} \tag{43}$$

### Colour spaces

| Where | What the numbers mean |
|---|---|
| `Colour`, shader constants, `Rgba16Float` scene target | Linear light, sRGB primaries, not limited to 1 |
| `Rgba8UnormSrgb` scene target (`SceneColour::Display`) | Display colours after tone mapping; the format stores them with the sRGB curve and returns them linear |
| Window surface, images | sRGB, encoded by the format |
| Scene texture (`Rgba8Unorm`) | sRGB, encoded by the shader |
| Interface colours of the app | sRGB bytes; `Colour::from_srgb8` makes them linear |

### Limits of the display step

- The exposure and the light colours are constants. There is no adaptation to the scene.
- The output is standard dynamic range sRGB. There is no wide-gamut or HDR output.

Tests: `paper_has_grain_a_greyer_back_and_the_picture_a_vignette` (a corner is 0.75 to 0.93 of the middle), `an_8_bit_scene_target_shows_the_same_picture` in `src/look_test.rs`; `a_scene_texture_holds_the_picture_and_egui_shows_it` in `src/image_test.rs` (a scene texture equals the image within 2 steps of 255); `srgb_white_and_black_are_linear_white_and_black` in `src/scene.rs`.

## Errors and limits

### What it does and why

A GPU can run out of memory, lose its device, or refuse a command, and a window can have no frame to draw into. wgpu's default is to panic on such errors. The renderer catches them and returns values, so the app can react ([D34](README.md#d34-gpu-errors-are-values)).

### The values

`Renderer::render_to_surface` returns `Result<FrameOutcome, RenderError>` (`src/gpu.rs`, `src/renderer/mod.rs`).

| Value | Meaning |
|---|---|
| `FrameOutcome::Drawn` | The frame is on its way to the screen. |
| `FrameOutcome::Skipped(SkipReason::Occluded)` | The window is hidden. |
| `Skipped(Timeout)` | The surface gave no frame in time. |
| `Skipped(Outdated)` | The surface no longer fits the window; the renderer has configured it anew. |
| `Skipped(Lost)` | The surface was taken away; the renderer has configured it anew. |
| `RenderError::OutOfMemory` | The GPU could not allocate. |
| `RenderError::DeviceLost` | The device is gone. Everything made on it is dead. This error stays. |
| `RenderError::Rejected` | The GPU refused a command (a validation or internal error). |

`Gpu::open` installs two callbacks on the device: one keeps the first uncaptured error until `Gpu::check` takes it, one records a lost device. `draw` returns at once on a lost device. `Gpu::on_lost` takes a callback that runs once when the loss is known, so the app can wake its window while it sleeps; `Gpu::lost` returns the loss, so the app skips the frame on a lost device.

### How the app reacts

One pure rule, `react` in `paper-app/src/graphics/faults.rs`, maps the result and a short record of the frames before to a reaction (Figure 20).

```mermaid
flowchart TD
  R{"Result of the frame"}
  R -- Drawn --> REST["Rest until something asks for a frame"]
  R -- Occluded --> REST
  R -- "Timeout or Outdated" --> AGAIN["Draw again<br/>at most 3 times in a row"]
  R -- "Surface lost" --> L1{"Second time since the last drawn frame"}
  L1 -- no --> AGAIN
  L1 -- yes --> RECON["Connect to the GPU anew<br/>give up after 2 tries without a drawn frame"]
  R -- "Device lost" --> RECON
  R -- "Out of memory" --> M1{"First time"}
  M1 -- yes --> LIGHT["Lighten<br/>Quality Low, 1 pixel per point, free the pictures"]
  M1 -- no --> TELL["Tell the player and draw again"]
  R -- Rejected --> REP["Report once on the console and go on"]
```

*Figure 20. The app's reactions. Every path is bounded: no fault makes the app draw without end, rest while its surface is gone, or reconnect without end. Where the window stands with the GPU is one value, `Link` in the same file ([D53](README.md#d53-the-window-holds-the-gpu-in-one-state)).*

### Device limits and sizes

| Limit | Value | Where |
|---|---|---|
| Side of any texture | 1 to `max_texture_dimension_2d` of the adapter; `Gpu::fit` clamps every requested size to it | `src/gpu.rs` |
| Shadow atlas | 2048 × 2048, the side WebGL2 guarantees [\[S2\]](#sources) | `SHADOW_ATLAS_SIZE` |
| Uniform block | 12 784 bytes of at most 16 384 | `FrameBlock` |
| Panels moved by the GPU | 256; more are moved on the CPU | `MOTION_ROOM` |
| Scene pixels per point | 2 by default, 1 after running out of memory | `set_max_pixels_per_point` |
| Render targets kept for pictures | 64 MiB besides the ones in use, the longest unused freed first; a window keeps the targets of its one size | `PICTURE_TARGET_BUDGET`, `KeptTargets::select` |
| Side of a gallery picture | At most 2048 pixels; after running out of memory half the size, up to twice | `MAX_SIDE`, `MOST_HALVINGS` in `paper-app/src/pictures.rs` |

The memory of one set of render targets, for a scene of $w_s \times h_s$ pixels with $m$ samples and $b$ bytes per colour pixel (8 for `Rgba16Float`, 4 for `Rgba8UnormSrgb`), is

$$\text{bytes} = w_s\,h_s\,\big(b\,m' + 4\,m\big), \qquad m' = \begin{cases} m + 1 & m > 1 \\ 1 & m = 1 \end{cases} \tag{44}$$

*The multisampled colour, the resolved colour, and the depth.* (`create_targets`.) At 1280 × 800 that is 54.7 MiB at High with a float target and 4 samples, and 6.6 MiB at Low (960 × 600, 1 sample).

### When a frame is drawn

The window does not draw in a loop. It draws when something asks: an input event, a timer a frame asked for, an animation that wants the next frame, a picture that was rendered, a new connection to the GPU, a lost device, or a retry after a frame the GPU did not draw (`Cause`, `Frames::after_frame` in `paper-app/src/frames.rs`). After the last frame it sleeps. The surface presents with vertical sync (`PresentMode::AutoVsync`). The pictures of the gallery are drawn one per frame after the window's frame, into scene textures (`Renderer::render_to_texture`).

Tests: `sizes_are_fitted_and_gpu_errors_come_back_as_values`, `a_lost_device_is_an_error_and_stays_one`, `targets_are_kept_by_bytes_and_a_window_keeps_one_size`, `a_dropped_scene_texture_is_freed` in `src/fix_test.rs`; the wake tests in `src/gpu.rs`; the table test `the_reactions_to_each_outcome` and the test of every reachable state in `paper-app/src/graphics/faults.rs`; `paper-app/tests/gpu_faults.rs` on a real GPU; the browser tests in `web-tests/tests/gpu-faults.spec.ts`.

## Cost

### Draw calls

| Pass | Draw calls with a plane in the hall | More |
|---|---|---|
| Shadows | 6: the hall's beams, the paper five times | +1 for the bench in the workbench setting |
| Scene | 3: paper, hall, lines (all lines are one instanced call) | +1 for the bench, +1 for a ghost; none for lines if there are none |
| Present | 1, plus egui's | |

That is 8 draw calls for the scene, 10 at the workbench, whatever the plane.

### What is written per frame

| Data | Size | When |
|---|---|---|
| Frame uniform | 496 bytes, once per block in use: one for the hall and lines, one for the paper, one for a ghost | Every frame |
| Line instances | 48 bytes per line | Every frame |
| Panel motions | 48 bytes per panel | When the plane's geometry changed |
| Joints | The changed joints, 76 bytes per vertex | While a fold turns |
| Fold shading | The faces of the panels that turned, 24 bytes per vertex | While a fold turns |
| Whole paper mesh | 100 bytes per vertex, in two buffers | When panels or layers change |
| egui's meshes and textures | As egui decides | Every frame |

The hall's mesh, the bench's mesh, the shadow sampler and all pipelines are made once. `Renderer::set_quality` rebuilds the pipelines and drops the render targets.

### Measured times

Frame times of the renderer alone, in release builds, measured on 2026-12-10 by the ignored test `frame_time` in `src/frame_time_test.rs`, which renders three scenes: *close*, the dart on the mat; *hall*, a plane in flight seen down the hall; *fold*, the fold screen: the Classic Dart's packet on the mat with its last fold half open, the mat and the workbench around it. Vulkan, High / Low, in ms per frame:

| Scene | GeForce GTX 1650, 1280 × 800 | GeForce, 1170 × 2532 | Intel UHD 630, 1280 × 800 | Intel, 1170 × 2532 |
|---|---|---|---|---|
| close | 1.19 / 0.51 | 1.72 / 0.83 | 11.6 / 5.3 | 18.3 / 8.9 |
| hall | 1.08 / 0.54 | 1.27 / 0.68 | 11.3 / 5.6 | 13.2 / 6.9 |
| fold | 2.38 / 1.03 | 4.15 / 1.82 | 25.9 / 11.6 | 46.2 / 20.4 |

1170 × 2532 is a phone at 3 pixels per point, capped at 2. On OpenGL the GeForce is within 0.1 ms of these, and the Intel 10 to 20 % faster at High. The five levels of the plane's map and the hall's map on the floor ([D33](README.md#d33-soft-shadows-from-levels-of-the-shadow-map-without-noise), [D66](README.md#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face), [D67](README.md#d67-the-halls-shadow-map-lies-on-the-floor)) changed none of these by more than the 7 % by which two runs differ on this machine; before them the same test gave, for example, hall 1.08 / 0.54 and fold 2.33 / 1.00 on the GeForce and hall 10.9 / 5.3 and fold 26.0 / 11.4 on the Intel.

| Change of the paper, The Champ, 64 panels, GeForce GTX 1650 | Time per frame |
|---|---|
| A fold turning, mesh built anew each frame (before [D32](README.md#d32-panels-move-on-the-gpu)) | 21 ms mean, 33 ms worst |
| A fold turning, panels moved on the GPU | 0.8 to 1.2 ms, 1.8 ms worst ([D66](README.md#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face) had made it 7 to 9 ms until [D76](README.md#d76-what-a-turning-fold-changes-lies-in-a-vertex-buffer-of-its-own)) |
| Of that, `PaperMesh::follow` alone | 0.4 to 0.6 ms; it writes 2016 joint vertices whole and the shading of 26 400, 0.77 MB |
| The hinge slider of the Shape step | 0.9 to 1.5 ms (10 ms before [D32](README.md#d32-panels-move-on-the-gpu); 6 to 8 ms with [D66](README.md#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face) until [D76](README.md#d76-what-a-turning-fold-changes-lies-in-a-vertex-buffer-of-its-own)) |
| A new fold step: full analysis on its first frame | about 45 ms (analysis 21 ms, mesh 20 ms) |

The times of the second table were measured on 2026-12-10 on a machine loaded by other work (load average 30 to 60), each build run three times in turn with a build from before [D66](README.md#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face), which gave 1.0 to 1.3 ms for the turning fold and 0.9 to 1.7 ms for the slider in the same runs. On OpenGL the same runs vary too much under such load to rank the builds by a few milliseconds.

Commands: `cargo test --release -p paper-render frame_time -- --ignored --nocapture` and `cargo test --release -p paper-render --lib paper_change_time -- --ignored --nocapture`.

The hall's fragment shader is the largest cost per pixel: it runs for every pixel the paper does not cover, with two filtered shadow lookups (up to 18 comparisons for the plane's map and 9 for the hall's at High), procedural patterns and the blob.

## Tests

The renderer's tests do not compare a picture with a stored one. They render small pictures and compare parts of one picture, or two pictures, with each other, so they hold on any GPU. Stored reference pictures exist one level up, in the app.

| Kind | Where | What it checks |
|---|---|---|
| Geometry | `src/mesh/`, `src/hall.rs`, `src/camera.rs`, `src/scene.rs`, `src/renderer/` | The mesh, the lifts, the shade inside folds pressed flat, the cameras, the hall's shadow map, dashes, colours, without a GPU |
| Look | `src/look_test.rs` | 18 tests on pictures of 480 × 270: each effect on this page is measured as a ratio or a count between parts of a picture. [Tests of the look](README.md#tests-of-the-look) describes how planted faults showed that these tests fail when an effect is broken. |
| Pictures | `src/image_test.rs` | The dart is lit and casts a shadow, overlay colours are exact, a symmetric plane looks symmetric, a scene texture equals the image, Low draws the same scene. `PAPER_RENDER_TEST_IMAGES=<folder>` keeps the pictures. |
| Faults that were fixed | `src/fix_test.rs` | One test per fault that reached a picture or a frame once |
| Frame times | `src/frame_time_test.rs` | Ignored by default; prints the numbers in [Cost](#cost) |
| Shaders | `src/shader.rs` | `naga_accepts_every_linked_shader`, `constants_file_matches_rust` (the WGSL constants are generated from the Rust constants), `every_shader_file_is_a_module` |
| Reference pictures of the app | `paper-app/src/golden.rs`, the `snapshots` folders | Each screen at half size beside a text file of what it shows. The 3D part is compared loosely: a mean difference of at most 2 of 255 per channel, and at most 0.5 % of the pixels changed by more than 48. The interface's panels are compared strictly, in blocks of 8 × 8 pixels. Update with `PAPERPLANE_UPDATE_SNAPSHOTS=1 cargo test -p paper-app`. |
| Shader lint | `tools/lint-shaders` | Three checks: `wgsl-analyzer` on every shader file, naga through the shader tests, and Chromium's WebGPU compiler through a browser test (`web-tests/tests/shaders.spec.ts`) |

The gallery's pictures are scene textures, so the gallery's reference picture (Figure 21) also covers that path.

![A plane's page in the gallery](../../crates/paper-app/src/gallery/snapshots/plane-desktop.png)

*Figure 21. A reference picture of the app, at half size. The plane's picture is a scene texture: the same three passes, drawn into a texture that egui shows.*

## What the renderer leaves out, and where it is weak

**Left out:**

- Light bounced between objects, and occlusion computed from the scene. Constants and three mesh values stand in.
- Highlights on paper, and reflections anywhere but the floor's sheen.
- Shadows from more than one light. The lamp and the skylight cast none.
- Self-shadowing of the paper in fine detail: the shadow offset skips the paper's own stack.
- Motion blur, depth of field, bloom.
- Curved paper beyond what the panels describe, and paper that deforms in the air.
- Transparency other than the ghost and the lines. Nothing is sorted by depth.
- HDR and wide-gamut output.

**Weak:**

- **The shade inside a fold sees one panel.** Equation (30) takes the panel across the crease as the flap. A flap of several panels shades the face only as far as the first reaches, and a fold whose partner panel is a narrow sliver gets a narrow shade. Fixed on 2026-12-10: the dark wedge beside a crease pressed flat ([D66](README.md#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face)).
- **The hall's shadows are 6.45 cm texels.** The beams' shadows are soft enough to hide them, but a thin purlin's shadow far from the camera is blurred more than its penumbra asks. Fixed on 2026-12-10: texels of 1.6 cm by 11.2 cm ([D67](README.md#d67-the-halls-shadow-map-lies-on-the-floor)).
- **The widest penumbra is limited** by the coarsest level: 33 cm for the dart at High, under a plane 13 m up; 22 cm at Low, under a plane 8.6 m up. Fixed on 2026-12-10: it stopped at 1.9 cm, under a plane 0.75 m up ([D33](README.md#d33-soft-shadows-from-levels-of-the-shadow-map-without-noise)).
- **The coarsest levels are tiny.** The level of 4 × 4 texels holds the whole plane in a few texels, so a high plane's shadow is a soft blot whose shape is only roughly the plane's. That is what a penumbra of 30 cm does to a plane of 30 cm anyway.
- **Edges against very bright surfaces** are smoothed less, since the samples are averaged before the tone mapping.
- **The blob is a stand-in.** It fades with the gap by a fixed rule, slower than the sky the plane really hides would.
- **A new fold step costs about 45 ms** on its first frame for a plane of 64 panels: the stacking is analysed (21 ms) and the mesh built (20 ms) on the CPU.

## Sources

Outside facts on this page, checked on 2026-12-10.

| | Fact | Source |
|---|---|---|
| S1 | wgpu's `Limits::downlevel_webgl2_defaults`: no storage buffers, no compute, uniform binding of 16 KiB, textures of 2048 | Source of `wgpu-types` 30.0.2, `src/limits.rs`; [wgpu-types on docs.rs](https://docs.rs/wgpu-types/latest/src/wgpu_types/limits.rs.html) |
| S2 | OpenGL ES 3.0, the base of WebGL2, guarantees `GL_MAX_TEXTURE_SIZE` ≥ 2048, `GL_MAX_UNIFORM_BLOCK_SIZE` ≥ 16384, `GL_MAX_SAMPLES` ≥ 4 | [Khronos, glGet reference for OpenGL ES 3.0](https://registry.khronos.org/OpenGL-Refpages/es3.0/html/glGet.xhtml) |
| S3 | The matrices of `perspective_infinite_reverse`, `orthographic` and `look_at_mat4` | Source of `glam` 0.34.3, `src/camera/camera_impl.rs`; [glam on docs.rs](https://docs.rs/glam/latest/glam/) |
| S4 | Reversed depth with float depth spreads precision evenly; a far plane at infinity costs little | [Nathan Reed, Depth Precision Visualized](https://www.reedbeta.com/blog/depth-precision-visualized/) |
| S5 | A tile-based GPU can resolve a multisampled target without writing it to memory when it is not stored | [Vulkan Guide, Tile Based Rendering Best Practices](https://docs.vulkan.org/guide/latest/tile_based_rendering_best_practices.html) |
| S6 | In WebGL2, `EXT_color_buffer_float` makes `RGBA16F` a format one can draw into | [Khronos WebGL extension registry, EXT_color_buffer_float](https://registry.khronos.org/webgl/extensions/EXT_color_buffer_float/) |
| S7 | wgpu's WebGL and GLES backends do not support views of a texture in another format (`DownlevelFlags::VIEW_FORMATS`) | Source of `wgpu-types` 30.0.2, `src/limits.rs` |
| S8 | Percentage-closer filtering: filter the results of the depth comparisons, not the depths | [Reeves, Salesin, Cook: Rendering Antialiased Shadows with Depth Maps, 1987](https://graphics.pixar.com/library/ShadowMaps) |
| S9 | "Comparison samplers may use filtering, but the sampling results will be implementation-dependent and may differ from the normal filtering rules." That each lookup mixes exactly four comparisons is therefore usual, not guaranteed. | [MDN, GPUDevice.createSampler](https://developer.mozilla.org/en-US/docs/Web/API/GPUDevice/createSampler) |
| S10 | Wrap lighting: $\max(0, (\mathbf{n}\cdot\mathbf{l} + w)/(1 + w))$ | [Green, Real-Time Approximations to Subsurface Scattering, GPU Gems, chapter 16](https://developer.nvidia.com/gpugems/gpugems/part-iii-materials/chapter-16-real-time-approximations-subsurface-scattering) |
| S11 | OpenGL ES 3.0 supports the interpolation qualifiers `smooth` and `flat`; `noperspective` needs this extension. **Unverified** for WebGL2 itself: no source found that says whether a browser offers the extension. | [NV_shader_noperspective_interpolation](https://registry.khronos.org/OpenGL/extensions/NV/NV_shader_noperspective_interpolation.txt) |
| S12 | The Khronos PBR Neutral tone mapper: offset $x - x^2/0.16$ below 0.08, compression from 0.76, desaturation 0.15 | [Khronos, PBR Neutral specification](https://github.com/KhronosGroup/ToneMapping/blob/main/PBR_Neutral/README.md) |
| S13 | Percentage-closer soft shadows: a blocker search, the penumbra width $w_{\text{penumbra}} = (d_{\text{receiver}} - d_{\text{blocker}})\,w_{\text{light}} / d_{\text{blocker}}$ from parallel planes, then percentage-closer filtering over a kernel of that width | [Fernando, Percentage-Closer Soft Shadows, NVIDIA, 2005](https://developer.download.nvidia.com/shaderlibrary/docs/shadow_PCSS.pdf) |
| S14 | Fitting a shadow map's projection to the view, its near and far planes to the scene, and moving it in texel-sized steps so that edges do not shimmer | [Microsoft, Common Techniques to Improve Shadow Depth Maps](https://learn.microsoft.com/en-us/windows/win32/dxtecharts/common-techniques-to-improve-shadow-depth-maps) |

The sRGB curve in equation (43) is the standard one of IEC 61966-2-1; it is stated from memory, without a link.
