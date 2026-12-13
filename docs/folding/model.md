# Folding: the model, with its mathematics and algorithms

This page explains how the program gets from a blank sheet and a list of fold steps to a flat packet, and from the packet to a 3D plane. It follows the order in which the computation runs. Each section says what is computed and why, gives the mathematics or the algorithm, names the limits, and ends with the place in the code and the tests.

The reasons behind the design are in the decision records of [folding](README.md): [D5](README.md#d5-step-by-step-folds-with-physical-behaviour-on-top), [D6](README.md#d6-the-fold-program-is-the-only-stored-state), [D7](README.md#d7-fold-lines-are-defined-by-landmarks), [D8](README.md#d8-the-fold-operation-enforces-the-rules), [D9](README.md#d9-shaping-opens-folds-to-hinge-angles), [D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet) and [D27](README.md#d27-what-the-fold-screen-decides-for-the-player), and for tucks and reverse folds in [D43](tucks-and-reverse-folds.md#d43-a-tuck-lands-against-the-paper-it-hangs-on) to [D45](tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows). This page describes what the code does and does not repeat them.

Research: [folding mathematics](../research/03-folding.md), [paper](../research/04-paper.md), [structure of folded paper](../research/07-paper-structure.md), [plane designs](../research/08-planes-and-throws.md), [prior art](../research/09-prior-art.md). Outside sources are listed in [Sources](#sources).
Back to the [docs index](../README.md).

Contents:

1. [The pipeline](#1-the-pipeline)
2. [Symbols and terms](#2-symbols-and-terms)
3. [Geometry in the plane](#3-geometry-in-the-plane)
4. [The fold program](#4-the-fold-program)
5. [The packet](#5-the-packet)
6. [From a line construction to a line](#6-from-a-line-construction-to-a-line)
7. [One fold step](#7-one-fold-step)
8. [What stays true after every step](#8-what-stays-true-after-every-step)
9. [Creases, valley and mountain, and the two sides of the paper](#9-creases-valley-and-mountain-and-the-two-sides-of-the-paper)
10. [Mirrored folds and symmetry](#10-mirrored-folds-and-symmetry)
11. [Shaping: from the packet to the plane](#11-shaping-from-the-packet-to-the-plane)
12. [Tucks and reverse folds](#12-tucks-and-reverse-folds)
13. [Thickness and crease springs](#13-thickness-and-crease-springs)
14. [Presets and the corpus](#14-presets-and-the-corpus)
15. [Property tests and the fuzz test](#15-property-tests-and-the-fuzz-test)
16. [Running times and limits](#16-running-times-and-limits)
17. [What step-by-step folds cannot express](#17-what-step-by-step-folds-cannot-express)
18. [Sources](#sources)

## 1. The pipeline

The program stores one thing: the fold program, a text. Everything else is computed from it by three pure functions, as diagram A shows. Each of them either returns its result or refuses with a typed reason. No function repairs its input, and none returns a half-built result.

```mermaid
flowchart LR
    text["RON text"] -->|parse_program| program["FoldProgram"]
    program -->|fold| packet["Packet"]
    packet -->|shape| plane["PlaneGeometry"]
    plane --> flight["paper-flight"]
    plane --> render["paper-render"]
    text -. ParseError .-> stop["refused with a reason"]
    program -. FoldFailure .-> stop
    packet -. ShapeError .-> stop
```

*Diagram A. The pipeline. `build` is `fold` followed by `shape`.*

| Function | Input | Output | Refusal |
|---|---|---|---|
| `parse_program` | text | `FoldProgram`, checked by `FoldProgram::validate` | `ParseError` |
| `fold` | `FoldProgram` | `Packet`: the flat-folded paper | `FoldFailure::Paper`, `FoldFailure::Step { step, error: FoldError }` |
| `shape` | `Packet`, `Shape` | `PlaneGeometry`: flat panels in 3D | `ShapeError` |

Code: [`preset.rs`](../../crates/paper-fold/src/preset.rs) (`parse_program`), [`step.rs`](../../crates/paper-fold/src/step.rs) (`fold`, `fold_step`, `preview_step`, `build`), [`shape/mod.rs`](../../crates/paper-fold/src/shape/mod.rs) (`shape`). The geometry they rest on is the crate [`paper-geom`](../../crates/paper-geom/src/lib.rs).

### The worked example

One plane runs through the whole page: the classic dart, the preset [`classic_dart.ron`](../../crates/paper-fold/presets/classic_dart.ron). It is folded from A4 paper (0.210 m by 0.297 m, 80 g/m², 0.1 mm thick) in eight steps. All its numbers on this page are output of the engine, not hand calculations. The dart has folds only; [section 12](#12-tucks-and-reverse-folds) takes a second plane, the Zip Dart, for tucks and reverse folds.

How to get them: [`figures/dump.rs`](figures/dump.rs) is a small program that calls the public API of `paper-fold` and prints what it gets as JSON. [`figures/make_figures.py`](figures/make_figures.py) draws the figures of this page from that JSON. `dump.rs` does not build against `main` (checked 2026-12-12 with the commands below: 7 errors). Since [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) (2026-12-11) `Step::Reverse` has a `spine` field and `FoldError::NoSpine` has three fields, and the program still writes the old ones; since [D108](aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each) a line can be `LineSpec::Aligned`, which its `match` on the line constructions does not cover. The figures and `data.json` are from before [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers); figure 21 says what changed.

```sh
cp docs/folding/figures/dump.rs crates/paper-fold/examples/model_dump.rs
cargo run -p paper-fold --example model_dump > docs/folding/figures/data.json
rm crates/paper-fold/examples/model_dump.rs
cd docs/folding/figures && uv run make_figures.py
```

Coordinates on this page are in millimetres where a text says so, and in metres in code and formulas. The origin of the sheet is its bottom left corner, `x` runs along the 210 mm side and `y` along the 297 mm side. The nose of the dart is the top centre, (105, 297).

## 2. Symbols and terms

The terms are those of the code and of ["Terms" in the folding page](README.md#terms). Each concept has one name on this page.

| Term | Meaning | In the code |
|---|---|---|
| Sheet | The unfolded rectangle of paper. | `Paper`, `SheetSize` |
| Paper coordinates | 2D coordinates on the sheet, in metres. | `PaperPoint` |
| Packet | The flat-folded paper after some steps. It lies in a plane. | `Packet` |
| Packet coordinates | 2D coordinates in the plane of the packet. Before the first step they equal the paper coordinates. | `DVec2` |
| Facet | A region of the sheet that is never bent: a convex polygon bounded by creases and sheet edges. | `Facet` |
| Placement | The rigid motion that puts a facet from the sheet onto the packet. | `Facet::placement` |
| Layer order | The order of the facets from the bottom of the packet to the top. | order of `Packet::facets` |
| Step | One entry of the fold program: a crease step, or a step that moves paper: a fold, a tuck or a reverse fold. "Fold step" means any of the three where the text does not name one. | `Step::Crease`, `Step::Fold`, `Step::Tuck`, `Step::Reverse` |
| Tuck | A step whose flap lands right on or right under the paper it hangs on, in a pocket. | `Step::Tuck` |
| Reverse fold | A step that turns the two halves of a flap folded onto itself opposite ways: the tip goes between the layers (inside) or around them (outside). | `Step::Reverse`, `ReverseWay` |
| Half | Moved paper that turns over as one piece: all of it for a fold or tuck, one side of the opening for a reverse fold. | `Half` (private) |
| Spine | The folds inside the flap of a reverse fold that lie on one straight line, run to its fold line and join its two sides ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)). | |
| Line construction | How a step defines its line from points of the paper. | `LineSpec` |
| Landmark | A point that a line construction can use: a corner, an end or crossing of creases, or a middle between two of these. | `Landmark` |
| Piece | A facet after the cut along a line, or one of its two parts. A left piece lies on the left of the line. | `Piece` |
| Flap | A set of left pieces that can only move together. | `Flap` |
| Crease | A segment on the sheet where the paper is folded: valley or mountain. | `Crease`, `CreasePiece` |
| Guide | A segment that a crease step marks on the sheet. The paper is flat there. | `CreaseKind::Guide` |
| Hinge | A fold step that the shape opens to an angle below 180°. | `HingeAngle` |
| Bend | A turn along a new line that was never pressed flat. | `Bend` |
| Joint | A hinge or a bend: something that turns a set of facets about a line. | `Joint` (private) |
| Panel | A facet, or a part of a facet cut by a bend, as a flat polygon in 3D. | `Panel` |
| Plane frame | The coordinates of the finished plane: `+x` nose, `+y` up, `+z` right wing, metres. | `PlaneGeometry` |
| Mirror line | The line of the sheet across which folds are mirrored. | `MirrorLine` |
| Partner | The fold whose crease on the sheet is the mirror image of another fold's crease. | `partner`, `Symmetry::pairs` |

| Symbol | Meaning |
|---|---|
| $p$, $p'$ | Points in paper coordinates. |
| $x$ | A point in packet coordinates. |
| $\ell = (q, d)$ | A directed line through the point $q$ with unit direction $d$. |
| $n$ | The left normal of a line: $d$ turned by $+90^\circ$. |
| $s(p)$ | Signed distance of $p$ from a line, positive on the left. |
| $R_\ell$ | The reflection across the line $\ell$. |
| $T_i(p) = A_i\,p + b_i$ | The placement of facet $i$: $A_i$ is an orthogonal 2×2 matrix, $b_i$ a translation. |
| $F_i$ | The outline of facet $i$ in paper coordinates. |
| $t$ | Thickness of one layer of paper. |
| $\varepsilon_L = 10^{-9}$ m | Length tolerance (`LENGTH_EPS`). |
| $\varepsilon_A = 10^{-12}$ m² | Area tolerance (`AREA_EPS`). |
| $\delta = 10^{-5}$ m | The finest detail a fold can make (`FINEST_DETAIL`). |
| $k$ | Number of layers that bend at a fold line. |
| $\alpha$ | Hinge angle: how far a fold is folded. 180° is pressed flat, 0° is fully opened. |
| $\theta = 180^\circ - \alpha$ | Turn angle: how far a flap turns back from the flat packet. |
| $h_i$ | Height of the middle of facet $i$ above the middle plane of the flat packet. |
| $M_j$ | The rigid motion in 3D of joint $j$. |
| $W$ | The motion from the packet frame to the plane frame. |
| $m$ | The mirror line on the sheet. |
| $\sigma$ | The packet symmetry: how the packet maps onto itself when the sheet is mirrored. |

## 3. Geometry in the plane

All folding happens in 2D with four types of the crate `paper-geom`: a point (`DVec2`), a directed line (`Line2`), a convex polygon (`ConvexPolygon`) and a rigid motion (`Isometry2`). The crate has no notion of paper. All numbers are `f64`.

### 3.1 Directed lines and sides

A fold line needs a direction, because the paper on its **left** is the paper that moves. `Line2` stores a point $q$ and a unit direction $d$. The left normal and the signed distance are

$$
n = \begin{pmatrix} -d_y \\ d_x \end{pmatrix}, \qquad s(p) = n \cdot (p - q). \tag{1}
$$

In words: $s(p)$ is how far $p$ lies to the left of the line; a negative value means right.

`Line2::side` sorts a point into three classes: `Left` if $s > \varepsilon_L$, `Right` if $s < -\varepsilon_L$, and `On` otherwise. Every decision of the engine about "which side" goes through this one test.

![A sheet cut by a directed line into a left and a right part](figures/split.svg)

*Figure 1. The sheet cut by the line of step 1 of the dart. See: the arrow gives the direction; the green part lies on its left, where $s > 0$; the two cut points are new corners of both parts.*

`Line2::param(p)` $= d \cdot (p - q)$ is the position of a point along the line, and `Line2::at(τ)` $= q + \tau d$ is its inverse. Three constructors build a line: `new(q, d)` normalises $d$, `through(a, b)` runs from $a$ to $b$, and `bisector(moving, target)` is the fold line that lays one point on another (see [section 6](#6-from-a-line-construction-to-a-line)). Each returns `None` if the direction is shorter than $\varepsilon_L$ or not finite.

### 3.2 Reflection across a line

A fold mirrors paper across the fold line. The mirror image of a point is the point moved by twice its distance toward the line:

$$
R_\ell(p) = p - 2\,s(p)\,n. \tag{2}
$$

In words: go from $p$ to the line along the normal, and the same distance again.

![The reflection of a point across a line](figures/reflection.svg)

*Figure 2. The top left corner of the sheet mirrored across the line of step 1. See: $p$ and its image $p'$ lie on one normal of the line, at the same distance $s$ on both sides.*

**Matrix form.** Insert (1) into (2): $R_\ell(p) = p - 2\,n n^\top (p - q) = (I - 2\,n n^\top)\,p + 2\,n n^\top q$. The vectors $d$ and $n$ are an orthonormal basis, so $d d^\top + n n^\top = I$, and with it

$$
R_\ell(p) = A\,p + b, \qquad A = 2\,d d^\top - I = \begin{pmatrix} d_x^2 - d_y^2 & 2 d_x d_y \\ 2 d_x d_y & d_y^2 - d_x^2 \end{pmatrix}, \qquad b = q - A\,q. \tag{3}
$$

In words: the matrix depends only on the direction of the line; the translation is chosen so that the point $q$ of the line stays where it is.

For a line at angle $\varphi$ to the `x` axis, $A = \begin{pmatrix} \cos 2\varphi & \sin 2\varphi \\ \sin 2\varphi & -\cos 2\varphi \end{pmatrix}$. `Isometry2::reflection` computes exactly (3).

*Dart, step 1.* The line runs through $q = (0.07875, 0.27075)$ with $d = (0.7071, 0.7071)$, so $\varphi = 45^\circ$:

$$
A = \begin{pmatrix} 0 & 1 \\ 1 & 0 \end{pmatrix}, \qquad b = \begin{pmatrix} -0.192 \\ 0.192 \end{pmatrix}, \qquad R(p) = \begin{pmatrix} p_y - 0.192 \\ p_x + 0.192 \end{pmatrix}.
$$

The top left corner $(0, 0.297)$ lands on $(0.105, 0.192)$, on the centre line of the sheet, as figure 2 shows.

**A reflection keeps all distances.** $A$ is symmetric and $A^2 = (2 d d^\top - I)^2 = 4\,d d^\top d d^\top - 4\,d d^\top + I = I$, because $d^\top d = 1$. So $A^\top A = I$, and for any two points

$$
\lVert R_\ell(p) - R_\ell(p') \rVert = \lVert A\,(p - p') \rVert = \lVert p - p' \rVert. \tag{4}
$$

In words: mirrored paper is neither stretched nor compressed. Its determinant is $\det A = -(d_x^2 + d_y^2)^2 = -1$: a reflection turns the paper over.

### 3.3 Rigid motions

A facet that was folded several times was mirrored several times. `Isometry2` holds the result as one motion $T(p) = A\,p + b$ with $A^\top A = I$. Three operations are all the engine needs:

$$
(T_2 \circ T_1)(p) = A_2 A_1\,p + (A_2 b_1 + b_2), \qquad T^{-1}(x) = A^\top x - A^\top b, \qquad \text{mirrored} \iff \det A < 0. \tag{5}
$$

In words: `then` applies one motion after another, `inverse` goes back from the packet to the sheet, and `is_mirrored` tells whether the facet lies with its back up.

A motion built from an even number of reflections is a rotation or a translation, and the facet lies front up. From an odd number it is a reflection or a glide reflection, and the facet lies back up.

*Dart, after step 3.* The corner flap of step 1 was mirrored by steps 1 and 3. Its placement is $R_3 \circ R_1$ with

$$
A = \begin{pmatrix} 0.7071 & -0.7071 \\ 0.7071 & 0.7071 \end{pmatrix}, \qquad b = \begin{pmatrix} 0.24076 \\ 0.01274 \end{pmatrix}, \qquad \det A = +1.
$$

That is a rotation by 45° about the nose (105, 297): the two fold lines meet at the nose at an angle of 22.5°, and two reflections across lines that meet at an angle $\gamma$ give a rotation by $2\gamma$.

### 3.4 Convex polygons

Every facet is a convex polygon, because it results from cutting a rectangle with straight lines. `ConvexPolygon` holds the corners in counter-clockwise order. `ConvexPolygon::new` refuses its input with a `PolygonError` unless all of this holds:

- at least 3 corners remain after corners closer than $\varepsilon_L$ to their neighbour are merged (`TooFewVertices`);
- the area is at least $\varepsilon_A$ (`NoArea`; clockwise input is turned round);
- every corner turns left or goes straight (`NotConvex`): for consecutive corners $a, b, c$, $(b - a) \times (c - b) \ge -\varepsilon_L\,(\lVert b - a \rVert + \lVert c - b \rVert)$.

Because the constructor checks, a `ConvexPolygon` that exists is valid, and no later code tests for degenerate polygons.

**Area and centroid** use the shoelace formula over the edges $(a_i, a_{i+1})$, with the 2D cross product $a \times b = a_x b_y - a_y b_x$:

$$
\text{area} = \frac{1}{2} \sum_i a_i \times a_{i+1}, \qquad \text{centroid} = \frac{1}{6\,\text{area}} \sum_i (a_i + a_{i+1})\,(a_i \times a_{i+1}). \tag{6}
$$

In words: the sum of the signed areas of the triangles between the origin and each edge.

**Split** (`ConvexPolygon::split`) cuts a polygon by a directed line into a left and a right part. This is the cut of a fold.

1. Walk the edges $(a, b)$ in order. Take $s_a = s(a)$ and $s_b = s(b)$ and their sides.
2. Put $a$ into the left part unless it is `Right`, and into the right part unless it is `Left`. A corner that is `On` goes into both.
3. If $a$ and $b$ lie strictly on opposite sides, the edge crosses the line at
   $$
   c = a + (b - a)\,\frac{s_a}{s_a - s_b}, \tag{7}
   $$
   and $c$ goes into both parts.
4. Build each part with `ConvexPolygon::new`. A part that it refuses, with fewer than 3 corners or an area below $\varepsilon_A$, does not exist: `Split { left, right }` holds `None` for it.

In words for (7): the cut point divides the edge in the ratio of the two distances from the line.

A line along an edge, or one that only touches a corner, leaves one part and `None` for the other. Figure 1 shows the split of step 1: the sheet falls into a triangle of 55.1 cm² and a pentagon of 568.6 cm².

**The other operations:**

| Operation | What it computes | How |
|---|---|---|
| `contains(p)` | Is $p$ inside or on the boundary? | $p$ lies left of every edge, up to $\varepsilon_L$. |
| `intersection(other)` | The common part of two polygons. | Clip one polygon by the left side of each edge of the other, with `split`. |
| `overlaps(other)` | Do they share area? | The intersection exists, so it has an area of at least $\varepsilon_A$. Polygons that only touch do not overlap. |
| `line_interval(line)` | The stretch of a line inside the polygon, as two positions along the line. | Clip the line by each edge; `None` if less than $\varepsilon_L$ remains. |
| `triangles()` | Triangles that cover the polygon. | A fan from the first corner: $(a_0, a_i, a_{i+1})$. A convex polygon needs no more. |
| `transformed(T)` | The polygon moved by $T$. | Apply $T$ to every corner; reverse the order if $T$ is mirrored, so that it stays counter-clockwise. |

### 3.5 Tolerances

Floating-point numbers make "on the line" and "the same point" a matter of tolerance. The engine has few tolerances, each with one purpose.

| Name | Value | Where | Purpose |
|---|---|---|---|
| `LENGTH_EPS` ($\varepsilon_L$) | $10^{-9}$ m | `paper-geom` | Two points are the same; a point lies on a line (`Side::On`). A nanometre is far below anything paper can show and far above rounding errors of coordinates of a metre ($\approx 10^{-16}$ m). |
| `AREA_EPS` ($\varepsilon_A$) | $10^{-12}$ m² | `paper-geom` | A polygon smaller than a square micrometre does not exist. `split` drops such parts. |
| `FINEST_DETAIL` ($\delta$) | $10^{-5}$ m | `detail.rs` | The finest detail a fold can make: a hundredth of a millimetre, a tenth of the thickness of copy paper. A point of a construction this close to a corner means the corner, and no fold cuts off a piece narrower than this. The two tolerances above decide wrongly on smaller pieces. |
| `THROUGH_CORNER` | $\varepsilon_L / 10$ | `detail.rs` | A line this close to a corner passes through it. Lines built from landmarks pass their corners up to rounding, far below this. |
| `PARALLEL_SINE` | $10^{-9}$ | `construction.rs` | Two lines are parallel if the sine of their angle is below this: the two edges of an `EdgeOnto`, and two creases on one line (`motion.rs`). |
| `SHARED_EDGE_GAP` | $2\varepsilon_L$ | `joined.rs` | The rectangles on the sheet of two facets that may share an edge lie at most this far apart. A prefilter: a shared edge puts them less than $\varepsilon_L$ apart, the rest is room for rounding. |
| `MAX_FREE_DISTANCE` | $10^{4}$ m | `program.rs` | The point of a free line lies at most this far from the origin. |
| `MIN_FLAP_WIDTH_IN_RADII` | 3 | `rules.rs` | A flap must reach three bend radii past the fold line ([rule `TooThick`](#74-the-rules)). An estimate. |
| `ANGLE_EPS` | $10^{-9}$ rad | `mirror.rs` | Two angles of a shape are equal. |
| `PANEL_TOLERANCE` | $10^{-7}$ m | `geometry.rs` | A panel is planar, convex and unstretched up to this. |
| `MIN_GAP_IN_THICKNESSES` | 0.5 | `shape/collide.rs` | Two sheets collide if they come closer than half a thickness. |
| `EDGE_MARGIN_IN_THICKNESSES` | 2 | `shape/collide.rs` | The collision check ignores a strip of two thicknesses along every edge, where paper meets at creases. |

Two literal numbers have no name: `ConvexPolygon::line_interval` treats a line as parallel to an edge below a rate of $10^{-12}$, and `Panel::new` refuses an area vector shorter than $10^{-12}$ m².

### 3.6 Quantities with units

Three types keep units apart. Files hold the unit people use; the code holds SI units or the file unit, whichever round-trips exactly.

| Type | Stored as | In files | Note |
|---|---|---|---|
| `Angle` | degrees | degrees | Stored in degrees so that an angle read from a file is exactly the number written. `radians()` converts on use. |
| `Grammage` | kg/m² | g/m² | `try_from_gsm` refuses values that are not positive and finite. |
| `Thickness` | metres | millimetres | The same check. |

Code: [`line.rs`](../../crates/paper-geom/src/line.rs), [`isometry.rs`](../../crates/paper-geom/src/isometry.rs), [`polygon.rs`](../../crates/paper-geom/src/polygon.rs), [`units.rs`](../../crates/paper-geom/src/units.rs), tolerances in [`lib.rs`](../../crates/paper-geom/src/lib.rs).
Tests: unit tests beside each type, for example `reflection_matches_line_reflect`, `inverse_undoes`, `bisector_maps_moving_onto_target`, `split_through_two_corners_gives_two_triangles`. Four property tests draw random polygons and lines: `split_keeps_the_area`, `split_parts_lie_on_their_side`, `line_interval_matches_split`, `intersection_is_no_larger_than_either`.

## 4. The fold program

The fold program is the only thing the player's work consists of, and the only thing a file holds ([D6](README.md#d6-the-fold-program-is-the-only-stored-state)). It says what to do, not what results: a sheet, steps, a shape and a mirror line. The packet and the plane are recomputed whenever they are needed. For the dart that takes 0.13 ms for the folds and 0.14 ms for the shape ([section 16](#16-running-times-and-limits)), so there is no second copy that could disagree with the first. Diagram B shows what is stored and what each function derives.

```mermaid
flowchart TB
    subgraph stored["Stored: the fold program"]
        paper["paper: size, grammage, thickness"]
        steps["steps: Crease, Fold, Tuck or Reverse"]
        shapeNode["shape: hinges, bends, orientation"]
        mirror["mirror line"]
    end
    subgraph packetBox["Derived by fold: the packet"]
        facets["facets, bottom to top: outline, placement, moved_by"]
        records["one record per step: guides or crease pieces"]
    end
    subgraph queries["Derived from the packet on every query"]
        pattern["crease pattern and landmarks"]
        flapList["flaps of a line"]
        thickest["thickest place"]
        foldFile["FOLD file"]
        pairs["pairs and symmetry"]
    end
    subgraph planeBox["Derived by shape: the plane"]
        panels["panels: corners in 3D, paper points, normal, stack rank"]
        mass["mass and edge kinds"]
    end
    stored --> packetBox
    packetBox --> queries
    packetBox --> planeBox
    shapeNode --> planeBox
```

*Diagram B. What is stored and what is derived. Nothing in the three lower boxes is written to a file.*

### 4.1 The parts of a program

| Part | Type | Content |
|---|---|---|
| `paper` | `Paper` | `size` (width, height in metres), `grammage`, `thickness`. |
| `steps` | `Vec<Step>` | `Crease(line)`: fold and unfold again. `Fold { line, direction, flaps }`: fold flaps by 180° and press them flat, on top of everything or under it. `Tuck { line, direction, flaps }`: the same into a pocket. `Reverse { line, way, flaps, spine }`: reverse the tip of a flap folded onto itself, `Inside` or `Outside`; `spine` names by a point of the paper where the tip opens, and is needed only where the paper leaves more than one place ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers); a file may leave it out) ([section 12](#12-tucks-and-reverse-folds)). |
| `shape` | `Shape` | `hinges`: which fold steps are opened to which angle. `bends`: turns along new lines. `orientation`: where nose and up are. |
| `mirror` | `MirrorLine` | `LongCentreLine` (the default, not written to the file) or `Through(a, b)`. |

A step names its line by a construction, `LineSpec`, with points in **paper** coordinates ([D7](README.md#d7-fold-lines-are-defined-by-landmarks)):

| `LineSpec` | Meaning | Huzita–Justin axiom |
|---|---|---|
| `Through(a, b)` | The line through two points, directed from $a$ to $b$. | 1 |
| `PointOnto { moving, target }` | The fold that lays one point on another. | 2 |
| `EdgeOnto { moving, target }` | The fold that lays one edge on the line of another. Each edge is given by two points. | 3 |
| `Free { point, direction }` | A point in **packet** coordinates and an angle. No construction; for tests and tools. | none |

The seven Huzita–Justin axioms list the ways to define one fold from given points and lines [\[Huzita–Justin axioms\]](#sources). The engine builds the first three.

The direction of a fold is `Valley` (the flap comes up toward the viewer and lands on top) or `Mountain` (it goes down and lands underneath). The flap choice is `All` or `Only([indices])`, with the indices of the list that `flaps` returns ([section 7.2](#72-the-flap-search)).

### 4.2 What `validate` checks

`FoldProgram::validate` checks what can be checked without folding. Whether a step is possible depends on the steps before it, so that is found by folding.

| Check | Error |
|---|---|
| Each side of the sheet lies in 0.02 to 2 m, the grammage in 10 to 2000 g/m², the thickness in 0.01 to 5 mm (`Paper::validate`). | `ProgramError::Paper` |
| Steps, hinges and bends together are at most 1000 (`FoldProgram::MAX_ITEMS`). | `TooLong` |
| Every point of a line construction lies on the sheet; a free line has a point within $10^4$ m and a finite angle (`LineSpec::validate`). | `Step`, `Bend`, `Orientation`, `MirrorLine` |
| Hinge angles, bend angles, pitch and roll are finite numbers. | `HingeAngle`, `BendAngle`, `Orientation` |
| The two points of the mirror line differ. | `NoMirrorLine` |

The range of the angles (0° to 180°) is checked by `shape`, which also knows whether the step of a hinge is a fold.

### 4.3 The text format

A program is written in RON, a text format that mirrors Rust's data syntax. This is the head of the dart, with its first two steps:

```ron
(
    paper: (
        size: (width: 0.21, height: 0.297),
        grammage: 80.0,
        thickness: 0.1,
    ),
    steps: [
        Crease(Through(((0.105, 0.0)), ((0.105, 0.297)))),
        Fold(
            line: EdgeOnto(
                moving: (((0.105, 0.297)), ((0.0, 0.297))),
                target: (((0.105, 0.297)), ((0.105, 0.0))),
            ),
            direction: Valley,
            flaps: All,
        ),
        // six more steps
    ],
    shape: (
        hinges: [(step: 6, angle: 90.0), (step: 7, angle: 90.0)],
        // bends and orientation
    ),
)
```

`parse_program` reads the text with `ron::from_str` and then calls `validate`. A file that parses but breaks a rule is refused with the same typed error as a program built in memory.

**The round trip is exact.** A program written as text and read back is equal to the program before, field by field. `Angle` therefore stores degrees, so that an angle such as 12° comes back exactly. For the dart the dump reports `ron_round_trip: true` (the program read back from `ron::to_string` equals the original).

Editing keeps hinges with their folds: `insert_step`, `remove_step`, `replace_step` and `truncate_steps` renumber the hinges of the shape when steps move, and drop the hinge of a removed step.

Code: [`program.rs`](../../crates/paper-fold/src/program.rs), [`paper.rs`](../../crates/paper-fold/src/paper.rs), [`preset.rs`](../../crates/paper-fold/src/preset.rs).
Tests: the corpus has 12 files that must fail to parse, each with its expected error ([section 14](#14-presets-and-the-corpus)). The fuzz test writes every program it builds as text, reads it back and requires the same packet ([section 15](#15-property-tests-and-the-fuzz-test)). `an_angle_reads_back_from_its_degrees` checks the angle.

## 5. The packet

The packet is the flat-folded paper after some steps. It answers three questions: which part of the sheet lies where, in which order the layers lie, and which creases the steps made.

| Field | Content |
|---|---|
| `paper` | The sheet. |
| `facets` | The facets, **bottom to top**. The position in this list is the layer order. |
| `steps` | One record per step applied: `Crease { guides }`, or `Fold { crease, motion }` for every step that moves paper. Its length is the position of the next step. |

Each facet has three fields:

| Field | Content |
|---|---|
| `outline` ($F_i$) | A convex polygon in paper coordinates. |
| `placement` ($T_i$) | The motion from paper coordinates to packet coordinates. Mirrored if the facet lies back up. |
| `moved_by` | The positions of the fold steps that moved this paper, oldest first. Shaping uses it to find the facets that open with a fold. |

The unfolded sheet is one facet with the outline of the sheet, the identity as placement and an empty `moved_by` (`Packet::unfolded`).

*Dart, after step 3.* Five facets, bottom to top:

| Position | Area | Lies | `moved_by` | Placement |
|---|---|---|---|---|
| 0 | 435.49 cm² | front up | `[]` | identity |
| 1 | 22.83 cm² | back up | `[1]` | $R_1$ |
| 2 | 55.12 cm² | back up | `[2]` | $R_2$ |
| 3 | 32.29 cm² | front up | `[1, 3]` | $R_3 \circ R_1$, the rotation of [section 3.3](#33-rigid-motions) |
| 4 | 77.96 cm² | back up | `[3]` | $R_3$ |

The areas add up to 623.7 cm², the area of the sheet.

### Stored and derived

The packet stores only what cannot be found again: the facets and the record of each step. Everything else is derived from these on every query, so it cannot go stale.

| Query | Result | Derived from |
|---|---|---|
| `Packet::locate(p)` | Where a point of the sheet lies on the packet: $T_i(p)$ for the first facet whose outline contains $p$. | facets |
| `Packet::layers_at(x, from)` | The layers at a point of the packet, nearest to the viewer first, each with the side it shows. | facets, layer order |
| `Packet::creases()` | The crease pattern: all creases and guides as segments on the sheet. | facets and guides ([section 9](#9-creases-valley-and-mountain-and-the-two-sides-of-the-paper)) |
| `Packet::landmarks()` | The points a line construction can use. | crease pattern |
| `flaps(packet, line)` | The flaps on the left of a line. | facets ([section 7.2](#72-the-flap-search)) |
| `Packet::thickest_place()` | The most layers at one place, and where. | facets (`pile.rs`) |
| `Packet::to_fold_json()` | The crease pattern as a FOLD file. | crease pattern |

The record `Fold { crease, motion }` holds the crease of a fold, tuck or reverse fold on the sheet **as it was made**, a list of `CreasePiece { from, to, valley }`, and its motion: `Fold(direction)`, `Tuck(direction)` or `Reverse(way)`. Mirrored folds judge symmetry by these ([section 10](#10-mirrored-folds-and-symmetry), [section 12.6](#126-mirrored-moves)). Shaping does not use them: it finds a crease again from the facets, so that later folds carry it along ([section 11](#11-shaping-from-the-packet-to-the-plane)).

A place on the paper in an error or a result is a `Location { facet, on_sheet }`, where `on_sheet` is a `Mark`: a point or a segment in paper coordinates. `Location::on_packet` gives the same place on the packet.

Code: [`packet.rs`](../../crates/paper-fold/src/packet.rs), [`place.rs`](../../crates/paper-fold/src/place.rs), [`pile.rs`](../../crates/paper-fold/src/pile.rs); `Packet::creases` and `Packet::landmarks` in [`crease_pattern.rs`](../../crates/paper-fold/src/crease_pattern.rs), `Packet::to_fold_json` in [`fold_file.rs`](../../crates/paper-fold/src/fold_file.rs).

## 6. From a line construction to a line

A step names its line by points of the **sheet**. The fold happens on the **packet**. This section says how the engine gets from one to the other, and what it does when a line passes a corner at a hair's breadth.

### 6.1 Landmarks

Landmarks are the points that a player can build a line from. `Packet::landmarks` derives them from the crease pattern: first the corners of the sheet, the ends of creases and guides, and their crossings; then the middle between every two neighbours of these along an edge of the sheet or along a crease.

![The landmarks of the sheet and the four line constructions](figures/landmarks.svg)

*Figure 3. Left: the 13 landmarks of the dart's sheet after step 0, the crease along the centre line. See: 4 corners, 2 ends of the crease, 6 middles on the edge, 1 middle on the crease. Right: the four constructions. The green side is the left of the line, the side that moves.*

A landmark is only an offer. A `LineSpec` stores plain points of the sheet, and any point of the sheet is allowed.

### 6.2 The constructed line

`constructed_line(paper, facets, spec)` gives the line exactly as the construction defines it.

1. Check the construction with `LineSpec::validate`. A failure is `FoldError::LineUndefined`.
2. For each point of the sheet: if a corner of a facet lies within $\delta$ of it, take that corner instead (`snapped`). Then find where the point lies on the packet (`Packet::locate`).
3. Build the line from the points on the packet:

| Construction | Line on the packet |
|---|---|
| `Through(a, b)` | Through $x_a$ and $x_b$, directed from $x_a$ to $x_b$. |
| `PointOnto { moving, target }` | The perpendicular bisector of the two points, equation (8). |
| `EdgeOnto { moving, target }` | A bisector of the two lines, equation (9). |
| `Free { point, direction }` | Through `point` at the angle `direction` from `+x`. The point is in packet coordinates and is used as it is. |

Step 2 exists because a coordinate in a file has few decimals. The dart's wing fold names the point (0, 43.51) mm; the corner it means lies at $297 - 105 / \tan 22.5^\circ = 43.508$ mm. The point is 2 µm beside the corner, and a line through it would cut a sliver off there.

**Point onto point.** With the moving point $x_m$ and the target $x_t$ on the packet:

$$
q = \frac{x_m + x_t}{2}, \qquad d \parallel (x_t - x_m)^\perp, \qquad v^\perp = \begin{pmatrix} -v_y \\ v_x \end{pmatrix}. \tag{8}
$$

In words: the line through the middle of the two points, at a right angle to their connection, directed so that the moving point lies on its left. Its reflection swaps the two points.

**Edge onto edge.** Let $u$ and $v$ be the unit directions of the moving and of the target edge, and $c$ the point where their lines cross. The reflection across a line through $c$ with unit direction $a$ maps a direction $w$ to $2\,(a \cdot w)\,a - w$. For $a = (u + v) / \lVert u + v \rVert$ this gives, with $\lVert u + v \rVert^2 = 2\,(1 + u \cdot v)$:

$$
2\,\frac{(u + v) \cdot u}{\lVert u + v \rVert^2}\,(u + v) - u = (u + v) - u = v. \tag{9}
$$

In words: the fold along $u + v$ lays the point at distance $\tau$ along the moving line on the point at distance $\tau$ along the target line. The fold along $u - v$ lays it on the point at $-\tau$, on the other side of the crossing.

Both bisectors lay line on line. `edge_onto` takes the one that lays the **middle of the moving edge** on the side of the crossing where the **middle of the target edge** lies: $u + v$ if the two middles lie the same way from $c$ along their lines, else $u - v$. Three special cases:

- The lines are parallel ($\lvert u \times v \rvert < 10^{-9}$): the fold line runs halfway between them, parallel to both.
- A middle lies on the crossing (within $\varepsilon_L$): both bisectors fit equally, and the construction is refused as `LineUndefined`.
- The lines are almost parallel: the crossing lies far away, and a mirror across a line that starts there is exact to nanometres only. So the line is stored with the point nearest to the middle of the moving edge, computed without the crossing.

At the end the line is turned round if needed, so that the moving edge lies on its left.

*Dart, step 1.* The moving edge is the left half of the top edge, from (105, 297) to (0, 297): $u = (-1, 0)$. The target is the centre line downward: $v = (0, -1)$. They cross at the nose. Both middles lie on the positive side, so the fold runs along $u + v$, at 45°, through the nose. Stored with the point nearest to the middle of the moving edge, and turned so that the moving edge is on the left, it is the line of figures 1 and 2: $q = (78.75, 270.75)$ mm, $d = (0.7071, 0.7071)$. Figure 3 shows the other bisector as a dotted line: it would fold the top edge onto the centre line above the sheet.

### 6.3 Lines that pass a corner closely

A constructed line often passes a corner of some layer at a few micrometres: the sides of A4 are in the ratio $\sqrt{2}$ only up to a millimetre, so corners that meet on an exact sheet lie some micrometres apart. Cutting there would make a facet narrower than the tolerances of the geometry can handle. The engine therefore moves such a line onto the corners, or refuses it.

`near_corners` collects the corners that a line goes through or passes too closely:

- a corner of a facet that the line **crosses**, at less than $\delta$: a cut would put a new corner right beside it;
- any corner at less than $\varepsilon_L$: it counts as lying on the line.

A near corner is *grazed* if the line passes it at more than `THROUGH_CORNER`. If no corner is grazed, the line stays as constructed. Else `onto_near_corners` moves it:

1. Take the two outermost near corners along the line. If they lie more than $\delta$ apart, the moved line runs through both. Else it runs through that one place in the direction of the constructed line.
2. Accept the moved line $\ell'$ only if a fold along it stays within $\delta$ of a fold along the constructed line $\ell$ over the whole packet:
   $$
   \max_{c\,\in\,\text{corners of the packet}} \tfrac{1}{2}\,\lVert R_\ell(c) - R_{\ell'}(c) \rVert < \delta. \tag{10}
   $$
3. Refuse the moved line if it still grazes a corner.

In words for (10): the two folds put every corner of the packet at most two hundredths of a millimetre apart. The two images differ by a rigid motion, so the largest difference is at a corner. Figure 4 shows a line that passes this test.

![A line that passes two corners at 4 micrometres is moved onto them](figures/snap.svg)

*Figure 4. A constructed line passes 4 µm above one corner and 4 µm below another, 210 mm apart. See: the moved line runs through both corners and stays inside the band of ±10 µm, so it is accepted. The numbers are those of the test `a_line_is_moved_onto_corners_only_if_it_stays_where_it_was_asked_for`.*

A refused line is the error `Sliver { at, instead }`. `at` is the corner that the line passes too closely. `instead` is the nearest line that the same step can take: the constructed line moved, without turning, onto that corner; `None` if that line is refused too. The fold screen offers `instead` to the player.

After the move, `require_wide_parts` checks the cut itself: both parts of every facet that the line crosses must be at least $\delta$ wide, measured across their narrowest direction (`narrowest_width`). A line through a corner at a very small angle to an edge fails, and so does one that crosses a pointed corner near its tip. That is a `Sliver` as well.

**Guide lines** ([D71](README.md#d71-a-fold-line-keeps-a-hundredth-of-a-millimetre-from-guide-lines), added 2026-12-10). A guide line that a crease step left lies inside a facet, so the corners above do not see it. A fold line that crosses it at a tiny angle leaves a face of the crease pattern a few micrometres wide, and there the crease and the guide line pass for one line: the fuzz test found a face 4.4 µm wide and a broken Maekawa count. So the rule of the finest detail also holds for the faces of the crease pattern, the facets divided by the guide lines (`split_by_guides`):

- the ends and crossings of guide lines are near corners as well, and a line that passes them closely is moved onto them by the steps above;
- after the move, both parts of every face that the line crosses must be at least $\delta$ wide.

A line that fails the second test beside a guide line is the error `NearGuide { guide, at, instead }`: `guide` is the step that left the guide line, `at` the place, `instead` the guide line itself, directed like the constructed line, if the step can fold along it. Elsewhere it is `Sliver`. The flap numbering ignores guide lines, and bends do not count them: a bend never enters the crease pattern.

**Which layers count.** A crease step marks every layer it crosses, so all layers count (`cut_all`). A fold creases only the paper it moves, so only the corners of the moved facets count (`cut_for`): a layer that stays gets no crease, and the line may pass its corners as closely as it likes. The line of a fold therefore depends on the flap choice. `preview_step` returns it as `ResolvedLine { constructed, line, snapped_to }`.

None of the eight steps of the dart is moved: each line passes its corners up to rounding.

Code: `constructed_line`, `edge_onto`, `snapped` in [`construction.rs`](../../crates/paper-fold/src/construction.rs); `resolve_line` in [`step.rs`](../../crates/paper-fold/src/step.rs); `near_corners`, `onto_near_corners`, `strays`, `require_wide_parts` in [`detail.rs`](../../crates/paper-fold/src/detail.rs); `cut_for`, `cut_all` in [`cut.rs`](../../crates/paper-fold/src/cut.rs); landmarks in [`crease_pattern.rs`](../../crates/paper-fold/src/crease_pattern.rs); `GuideLine` in [`guide.rs`](../../crates/paper-fold/src/guide.rs).
Tests in [`tests/folding.rs`](../../crates/paper-fold/tests/folding.rs): `a_line_right_beside_a_corner_goes_through_it`, `a_line_is_moved_onto_corners_only_if_it_stays_where_it_was_asked_for`, `point_onto_lands_within_two_hundredths_of_a_millimetre`, `rule_the_fold_must_not_cut_off_a_sliver`, `a_fold_a_hair_beside_a_guide_line_is_moved_onto_it`, `rule_the_fold_must_not_run_a_hair_beside_a_guide_line`, `a_fold_beside_a_guide_line_is_offered_the_guide_line`, `a_bend_may_run_beside_a_guide_line`, `the_classic_dart_folds_from_landmarks_alone`; `edges_that_are_almost_parallel_fold_onto_each_other_exactly` in [`src/tests.rs`](../../crates/paper-fold/src/tests.rs). The fuzz check `check_fold_line` finds the folded line again from the result and requires every corner within 0.02 mm of the place the constructed line puts it.

## 7. One fold step

`fold_step(packet, step)` is one pure function ([D8](README.md#d8-the-fold-operation-enforces-the-rules)). It returns a new, valid packet or the reason why the step is impossible. `preview_step` is the same function with the details: the line it used, the flaps it offered, the pieces that move, and the packet after the step. The fold screen calls `preview_step` to show a fold before the player commits it. Diagram C shows the whole step with every refusal; the sections below follow it from top to bottom.

```mermaid
flowchart TD
    start(["packet and step"]) --> construct["construct the line"]
    construct -->|"points coincide or lie off the sheet"| eUndefined["LineUndefined"]
    construct --> cut["move the line onto near corners and cut every facet it crosses"]
    cut --> groups["group the left pieces into flaps"]
    groups -->|"no paper on the left"| eMisses["LineMissesPaper"]
    groups --> choose["take the flaps of the flap choice"]
    choose -->|"index beyond the list"| eNoSuch["NoSuchFlap"]
    choose -->|"empty list"| eNone["NoFlapChosen"]
    choose --> sliver{"line grazes a corner or cuts a piece narrower than 0.01 mm"}
    sliver -->|yes| eSliver["Sliver, or NearGuide beside a guide line"]
    sliver -->|no| some{"some paper moves and some stays"}
    some -->|no| eMisses
    some -->|yes| count{"more than 2000 parts"}
    count -->|yes| eMany["TooManyFacets"]
    count -->|no| tear{"a moving part is joined to a staying part away from the line"}
    tear -->|yes| eTear["WouldTear"]
    tear -->|no| blocked{"staying paper lies in the way of the flap"}
    blocked -->|yes| eBlocked["Blocked"]
    blocked -->|no| thick{"flap narrower than three bend radii"}
    thick -->|yes| eThick["TooThick"]
    thick -->|no| move["mirror the moving parts, reverse their order, put them on top or at the bottom"]
    move --> done(["new packet with one more step record"])
```

*Diagram C. A fold step with its refusals, in the order in which the code checks them. A tuck and a reverse fold run the same diagram with three changes: the move puts their paper between layers, the blocked rule lets a flap pass its roof, and two more refusals come in, `NoSpine` and `PassesThrough` ([section 12.5](#125-no-paper-through-paper) gives their place in the order).*

### 7.1 Cutting

`cut(facets, line)` splits every facet that the line crosses. For each facet:

1. Bring the line into the paper coordinates of the facet: $q' = T_i^{-1}(q)$, $d' = A_i^\top d$.
2. Split the outline $F_i$ with `ConvexPolygon::split`. A facet that the line misses stays whole.
3. Decide the side of each piece on the **packet**: the piece is a left piece if $s(T_i(\text{centroid})) > 0$. A mirrored placement swaps left and right on the sheet, so the side cannot be read off the split on the sheet.

The pieces keep the layer order, and the two parts of one facet sit next to each other. A crease step stops here; see [section 9.1](#91-crease-steps).

### 7.2 The flap search

A fold cannot move one piece and leave its neighbour, if the two are the same paper away from the fold line. `flap_groups` therefore groups the left pieces into flaps:

1. Find every two left pieces that share an edge **on the sheet** (`joined_pairs`).
2. Join two such pieces into one group unless their shared edge lies **on the fold line** in the packet (`lies_on`). A join on the fold line is a hinge: the two pieces can part there.
3. The groups are the connected sets (union-find). Order them by their topmost piece, the top of the packet first.

`flaps(packet, line)` returns the groups as lists of facet positions. `FlapChoice::Only([0, 1])` names them by position in this list; `All` takes every group. The list does not depend on the choice: it is found on the line moved onto the near corners of **all** layers (`numbering_line`), so the same construction offers the same flaps whichever of them the fold then takes. Figure 5 shows the flaps of one line of the dart.

![The four flaps of the wing fold of the dart](figures/flaps.svg)

*Figure 5. Step 6 of the dart, the first wing fold. Left: the packet, folded in half, with the fold line. Right: the same paper on the sheet. See: the coloured pieces lie on the left of the line; pieces of one colour are joined along edges that do not lie on the line (pink), so they form one flap. The line offers four flaps; the step takes flaps 0 and 1, the upper half.*

*Dart.* Step 5, the fold in half, already has two flaps: `[[0, 4], [1, 3]]`. Flap `[1, 3]` is the corner flap of steps 1 and 3. Its only join to the rest is the crease of step 1, and step 3 laid that crease exactly on the centre line, the fold line of step 5. So it is a flap of its own, and with `All` it moves along. Step 6 then finds four flaps, two per half, and takes the two of the upper half with `Only([0, 1])`. After it, step 7 finds only the two flaps of the lower half and takes them with `All`.

### 7.3 The player's choice

`choose` turns the flap choice into the set of moving pieces. Then two things are tidied up:

- `require_a_fold`: some paper must move and some must stay. Moving all the paper would only turn the packet over.
- `settle` undoes the cut where it is not needed: a facet whose left piece stays is kept whole, so that only folded paper gets a crease.

The result is a list of **parts** (`Part`): each is a facet or a piece of one, with the flag `moving`.

### 7.4 The rules

A fold is legal if it passes every rule. Each rule has a geometric test and an error that says what is wrong and where.

![Six folds that the rules refuse](figures/rules.svg)

*Figure 6. One refused fold per rule. See: each picture shows the paper, the fold line as a pink arrow, the paper that would move in green, and the reason for the refusal in orange. `LineMissesPaper`, `Blocked`, `TooThick` and the two slivers are programs of the test corpus (`tests/corpus/refuse_*.ron`); the tear is the test `a_partial_flap_would_tear`.*

| Rule | Geometric test | Error | Function |
|---|---|---|---|
| The line must be defined. | Two points of the construction coincide or lie off the sheet; the two edges of an `EdgeOnto` are the same line, or a middle lies on their crossing; a free line is out of range. | `LineUndefined` | `constructed_line` |
| The fold must move some paper and leave some. | No piece lies on the left of the line, or the chosen pieces are all the pieces. Paper on the right is not required: a flap folded along the line can be folded back. | `LineMissesPaper` | `choose`, `require_a_fold` |
| The chosen flaps must exist. | An index beyond the list of flaps; an empty list. | `NoSuchFlap { index }`, `NoFlapChosen` | `choose` |
| The fold must not cut off a sliver. | [Section 6.3](#63-lines-that-pass-a-corner-closely): the line grazes a corner of a moved facet and cannot be moved onto it, or a part of a cut facet, or of a face of the crease pattern, is narrower than $\delta$. | `Sliver { at, instead }`, `NearGuide { guide, at, instead }` | `cut_for` |
| The packet must not get too many facets. | The fold would leave more than 2000 parts (`Packet::MAX_FACETS`). | `TooManyFacets { facets }` | `require_few_facets` |
| The flap must be free. | A moving part and a staying part share an edge on the sheet, and that edge does not lie on the fold line. | `WouldTear { at, held_by }` | `check_tear` |
| The flap must not be blocked. | See below. | `Blocked { by, at }` | `check_blocked` |
| The fold must not be too thick. | See below. | `TooThick { layers, at }` | `check_thickness` |
| A reverse fold needs a tip that opens at one place between its layers. | Reverse folds only, [section 12.3](#123-the-spine-and-the-halves-of-a-reverse-fold). | `NoSpine { at, why, candidates }` | `Tip`, `Ways::fold` |
| No paper may pass through paper. | Tucks and reverse folds only, [section 12.5](#125-no-paper-through-paper). | `PassesThrough { by, at }` | `Plan::new`, `passes_through` |

**Free.** The flap search already keeps pieces together that are joined away from the line, so a step with a flap choice does not trip this rule. It guards `move_parts` against a set of parts that is not made of whole flaps. Its test builds such a set by hand; no program of the corpus is refused as `WouldTear`.

**Blocked.** A valley fold lifts the flap toward the viewer and swings it over the line. Paper that stays and lies **above** a moving part, over the same place, is in its way. For a mountain fold the same holds for paper **below**. The test, for every moving part $m$ and every staying part $s$:

- $s$ reaches over the line: one of its corners has $s(c) > \varepsilon_L$. Only such paper can lie on the flap. A fold of all flaps leaves none.
- $s$ lies on the path: its position is above $m$ (valley) or below $m$ (mountain).
- The outlines of $s$ and $m$ on the packet overlap (`stack::overlap`: two convex polygons lie apart exactly if an edge of one has the other polygon on its outer side).

The error names the facet in the way and a point of the flap under it: the centroid of the common part. In figure 6 the lower layer of a sheet folded in half is asked to come up through the upper layer.

**Too thick.** Paper does not fold with a sharp edge; a stack of $k$ layers bends around a radius of about $k\,t$. A flap that does not reach past that bend cannot be pressed flat. The test:

1. Each moving part with an edge on the fold line covers an interval of the line. $k$ is the largest number of these intervals over one place: the layers that bend on each other there.
2. $w$ is the largest distance of any corner of the moving parts from the line.
3. The fold is refused if
   $$
   w < 3\,k\,t. \tag{11}
   $$

In words: the flap must reach at least three bend radii past the line. The factor 3 is an estimate ([open points](README.md#open-points)). The width is the farthest reach of any moving paper past the line, also of paper that bends elsewhere along the line: a deep stack of narrow layers passes if other moving paper reaches far. The exact rule would ask, at each place along the line, that the moving paper joined to the stack there reaches that far at that place; it is written down in the doc comment of `check_thickness` and not built, because a version that asked it of every layer refused ordinary folds that catch a thin corner of an inner layer. In figure 6 a strip of 5 mm of card 2 mm thick would need 6 mm.

### 7.5 Moving the flap

`move_parts` applies the fold to the parts that passed the rules. With $R_\ell$ the reflection across the fold line and $j$ the position of the step in the program:

$$
T_i \leftarrow R_\ell \circ T_i \qquad \text{for every moving part } i. \tag{12}
$$

In words: the placement of a moving part gets one more reflection. In the code this is `placement.then(&mirror)`. The part also gets $j$ as one more entry of its `moved_by`.

For a fold, the layer order changes in one way only; a tuck and a reverse fold put their paper elsewhere, by equation (28) of [section 12.2](#122-where-the-halves-land). Let $S$ be the staying parts in their order and $P = (p_1, \dots, p_r)$ the moving parts in theirs, bottom to top:

$$
\text{valley:}\quad S,\; p_r, \dots, p_1 \qquad\qquad \text{mountain:}\quad p_r, \dots, p_1,\; S. \tag{13}
$$

In words: the flap is turned over as a whole, so the order of its layers reverses; a valley fold puts it on top of everything, a mountain fold under everything. Figure 7 shows both changes, (12) and (13), for one step of the dart.

![Step 3 of the dart before and after, with the layer order](figures/fold-step.svg)

*Figure 7. Step 3 of the dart. See: the two pieces left of the line (green) are mirrored across it; in the stack on the right they come out on top, in reversed order, and each has one more entry in `moved_by`. Blue facets lie front up, ochre ones back up: a moved piece changes colour.*

Last, the step is recorded: `crease_of` lists every edge on the sheet where a moving part is joined to a staying part, each with the flag `valley` ([section 9.2](#92-valley-and-mountain)), from the direction in which that moving part turns. The new packet has one more `StepRecord::Fold { crease, motion }`.

### 7.6 The dart, step by step

Figure 8 shows the eight steps of the dart, and the table below gives the numbers of each.

![The eight steps of the classic dart](figures/dart-steps.svg)

*Figure 8. Upper row: the packet before each step with the line of the step; the green paper lies on the left of the arrow and moves. Lower row: the packet after the step.*

| Step | Kind | Line on the packet: point (mm), direction | Angle | Flaps offered | Facets | Most layers | Landmarks |
|---|---|---|---|---|---|---|---|
| 0 | crease, `Through` | (105, 0), (0, 1) | 90° | | 1 | 1 | 13 |
| 1 | valley, `EdgeOnto`, `All` | (78.75, 270.75), (0.7071, 0.7071) | 45° | `[[0]]` | 2 | 2 | 16 |
| 2 | valley, `EdgeOnto`, `All` | (131.25, 270.75), (0.7071, −0.7071) | −45° | `[[0]]` | 3 | 2 | 19 |
| 3 | valley, `EdgeOnto`, `All` | (78.75, 233.63), (0.3827, 0.9239) | 67.5° | `[[0, 1]]` | 5 | 4 | 25 |
| 4 | valley, `EdgeOnto`, `All` | (131.25, 233.63), (0.3827, −0.9239) | −67.5° | `[[0, 2]]` | 7 | 4 | 31 |
| 5 | valley, `Through`, `All` | (105, 0), (0, 1) | 90° | `[[0, 4], [1, 3]]` | 8 | 8 | 31 |
| 6 | valley, `EdgeOnto`, `Only([0, 1])` | (131.25, 165.03), (0.1951, −0.9808) | −78.75° | `[[4, 7], [5, 6], [0, 3], [1, 2]]` | 12 | 12 | 43 |
| 7 | mountain, `EdgeOnto`, `All` | the line of step 6 | −78.75° | `[[0, 3], [1, 2]]` | 16 | 16 | 55 |

The line of steps 3 and 4 runs from the nose to the side of the sheet at $y = 43.51$ mm, at 22.5° to the centre line. The line of steps 6 and 7 runs through the nose at 11.25° to the centre fold. The folded dart has 16 facets, and at its thickest place, (111.96, 227) mm on the packet, all 16 lie on each other: 1.6 mm of paper.

Code: `preview_step`, `fold_step`, `move_parts` in [`step.rs`](../../crates/paper-fold/src/step.rs); `check_tear`, `check_blocked`, `check_thickness` in [`rules.rs`](../../crates/paper-fold/src/rules.rs); `cut` in [`piece.rs`](../../crates/paper-fold/src/piece.rs); `flap_groups`, `choose`, `settle` in [`cut.rs`](../../crates/paper-fold/src/cut.rs); `joined_pairs` in [`joined.rs`](../../crates/paper-fold/src/joined.rs); `overlap` in [`overlap.rs`](../../crates/paper-fold/src/overlap.rs).
Tests: [`tests/folding.rs`](../../crates/paper-fold/tests/folding.rs) has one test per rule and per construction; the corpus has 11 programs that a fold must refuse with a given error at a given step ([section 14](#14-presets-and-the-corpus)).

## 8. What stays true after every step

A packet that the engine returns is a flat folding of the sheet. That gives a list of facts that hold after every legal step. The engine does not enforce them one by one: they follow from how a step works. The tests check them from the outside, as a guard against a bug in a step.

| Fact | Why it holds | How the tests check it |
|---|---|---|
| The facets cover the sheet: $\sum_i \text{area}(F_i) = \text{width} \cdot \text{height}$. | A step only splits outlines, and a split keeps the area. | Sum within $10^{-9}$ m². |
| No crease is torn: two facets that share an edge on the sheet place it alike, $T_i(p) = T_j(p)$ on the shared edge. | A moving and a staying part are joined only on the fold line, and $R_\ell$ leaves the points of $\ell$ where they are. | `torn_crease`: both ends of every shared edge within $10^{-9}$ m. |
| Distances on the paper do not grow: $\lVert x(p) - x(p') \rVert \le \lVert p - p' \rVert$, with equality inside one facet. | Every placement is an isometry, equation (4), and the placements agree on shared edges. So the straight segment from $p$ to $p'$ on the sheet becomes a chain of segments of the same total length on the packet, and the direct distance is no longer than the chain. | Follows from the two facts above. In 3D, `Panel::new` checks every edge length against the paper (`PanelError::Stretched`). |
| The mass is the mass of the sheet. | Every panel has mass `grammage × area`, equation (27). | Sum within $10^{-12}$ kg. |
| Maekawa's and Kawasaki's conditions hold at every inner corner of the crease pattern. | Both are necessary for any flat folding. | `flat_foldability_violation`, see below. |
| The layers lie in an order that paper can lie in. | For a fold: the blocked rule and the order of equation (13). For a tuck or reverse fold: the order of equation (28), checked by `passes_through` ([section 12.5](#125-no-paper-through-paper)). | `layer_order_fault` in the fuzz test, which shares no code with the rules ([section 15](#15-property-tests-and-the-fuzz-test)). |

### Two theorems on flat folds

Both theorems speak about one **inner vertex** of a crease pattern: a point inside the sheet where creases meet. Both assume that the paper around the vertex is folded flat along all these creases and no others.

**Maekawa's theorem.** At such a vertex, the number of valley creases $V$ and of mountain creases $M$ differ by two [\[Maekawa's theorem\]](#sources):

$$
\lvert V - M \rvert = 2. \tag{14}
$$

A sketch of the reason: cut the folded paper with a small circle around the vertex. Seen edge-on, the cut is a closed line that turns back by 180° at every crease, one way at a valley and the other way at a mountain. A closed line that does not cross itself turns by 360° in total, so $180^\circ\,(V - M) = \pm 360^\circ$. One consequence: the number of creases at an inner vertex is even.

**Kawasaki's theorem.** Let $\theta_1, \dots, \theta_{2n}$ be the angles between consecutive creases around the vertex. Then the angles taken alternately add up to a half turn [\[Kawasaki's theorem\]](#sources):

$$
\theta_1 + \theta_3 + \dots + \theta_{2n-1} = \theta_2 + \theta_4 + \dots + \theta_{2n} = 180^\circ. \tag{15}
$$

A sketch of the reason: walk around the vertex on the folded paper. At every crease the direction of the walk reverses, so the sectors are walked alternately forward and backward. The walk ends where it began, so the alternating sum $\theta_1 - \theta_2 + \theta_3 - \dots$ is zero. All angles together are 360°, so each half is 180°.

Figure 9 shows both conditions at one vertex. For a single vertex, condition (15) is also sufficient: such a pattern can be folded flat. For a pattern with several vertices the two conditions at every vertex are necessary but not sufficient, and deciding whether a given crease pattern folds flat is NP-complete (Bern and Hayes) [\[Kawasaki's theorem\]](#sources). The engine never has to decide that question: it builds the folding step by step and knows the layer order at every moment.

![Maekawa and Kawasaki at a vertex with four creases](figures/kawasaki.svg)

*Figure 9. A vertex of the preset The Basic with four creases. See: three valleys and one mountain, $V - M = 2$; the green angles and the orange angles each add up to 180°.*

**The dart has no inner vertex.** All 15 of its creases meet at the nose, which lies on the edge of the sheet. There the paper does not go all the way round, and neither theorem applies: the nose has 9 valley and 6 mountain creases, a difference of 3. The other presets have 2 to 48 inner vertices each, and the theorems hold at all of them.

**The test.** `flat_foldability_violation` collects the inner vertices of `Packet::creases()`: ends of valley and mountain creases more than $10^{-7}$ m from every edge of the sheet. Guides are left out, because the paper is flat there. At each vertex it sorts the creases by angle, requires $\lvert M - V \rvert = 2$, and requires the sum of every second sector to equal $\pi$ within $10^{-6}$ rad. A point where a straight crease is merely divided, for example by a guide that crosses it, has two creases of one kind at 180°: it passes both checks.

Code of the checks: [`src/tests.rs`](../../crates/paper-fold/src/tests.rs) (`flat_foldability_violation`, `torn_crease`, and the property test `folding_keeps_the_paper_whole`), [`src/tests/fuzz.rs`](../../crates/paper-fold/src/tests/fuzz.rs) (`check_packet`).

## 9. Creases, valley and mountain, and the two sides of the paper

### 9.1 Crease steps

A crease step folds and unfolds again. It leaves a guide line and changes nothing else: no facet is cut, moved or reordered. Its use is to make landmarks. Step 0 of the dart marks the centre line, and steps 1 to 4 fold edges onto it.

`crease(packet, pieces, line)`:

1. The line needs paper on both sides (`require_paper_on_both_sides`), else `LineMissesPaper`. A line along an edge marks nothing.
2. For every facet whose **inside** the line crosses, take the stretch of the line inside the facet (`line_interval`) and bring its two ends back to the sheet with $T_i^{-1}$.
3. Record the segments as `StepRecord::Crease { guides }`.

A crease step uses `cut_all`: the sliver rule looks at every layer, because the line marks every layer it crosses.

On a folded packet one crease step can leave several guide segments on the sheet, one per layer, and they need not lie on one line of the sheet.

### 9.2 Valley and mountain

The words "valley" and "mountain" describe a crease as seen from one side of the paper. A valley closes toward the viewer, a mountain away. The same crease is a valley from one side and a mountain from the other, as figure 10 shows.

![Valley and mountain folds in section, from both sides](figures/valley-mountain.svg)

*Figure 10. One fold of a card 5 mm thick, in section. Upper row: seen from above; a valley fold puts the flap on top, a mountain fold underneath. Lower row: the same paper turned over. See: the blue edge marks the front of the paper; turned over, each fold reads as the other kind.*

The engine has to keep three views apart:

| Where | "Valley" means | In the code |
|---|---|---|
| A fold step | Seen from **above the packet**: the flap comes toward the viewer and lands on top. | `Direction` |
| The crease pattern | Seen on the **front of the sheet**, the side that faces up before the first fold. | `CreaseKind`, `CreasePiece::valley` |
| The fold screen | Seen from the side the player looks at, above or below the packet. | view state, see below |

**From a step to the sheet.** A valley fold over paper that lies front up is a valley on the sheet. Over paper that lies back up, the front of the sheet faces away from the viewer, and the same fold is a mountain on the sheet. For each piece of the crease, with the staying facet $i$:

$$
\text{valley on the sheet} = (\text{direction} = \text{Valley}) \oplus (\det A_i < 0). \tag{16}
$$

In words: the kind flips once for every layer that lies back up. $\oplus$ is "exactly one of the two". For a reverse fold, "direction" is the direction in which the half of that piece turns ([section 12.4](#124-creases-kawasaki-and-the-angle-rule)).

This is why the two wing folds of the dart, a valley and a mountain on the packet, leave the same kinds on the two halves of the sheet (figure 11): the outer layer of the upper half lies back up when step 6 folds it, so the valley fold is a mountain on the sheet there, like the mountain fold of step 7 through the outer layer of the lower half, which lies front up. The layers inside each half lie alternately back up and front up, and so do the kinds of their creases.

**From the facets to the pattern.** `Packet::creases()` does not use the records. It finds every edge that two facets share on the sheet and derives the kind from the facets alone (`fold_assignment`), for facets $a$ and $b$:

- the same placement: the paper is flat there (`Flat`; a bend cut such a facet in two);
- else the two facets lie on each other, and the crease is a **valley** if $b$ lies above $a$ and $a$ lies front up, or $b$ lies below $a$ and $a$ lies back up; else a **mountain**.

In words: if $b$ lies on the side that the front of $a$ faces, the front closes up: a valley.

![The crease pattern of the classic dart](figures/dart-crease-pattern.svg)

*Figure 11. The crease pattern of the folded dart: 9 valley and 6 mountain creases, as seen on the front of the sheet. See: the label at the end of each crease names the step that folded it; steps 3, 4, 6 and 7 crossed paper that was folded before, so each left several creases, and their kinds alternate from layer to layer. The numbers in the facets are their positions in the packet.*

### 9.3 Turning the paper over

Turning the paper over is not a step and not part of the engine. A fold that moves all the paper is refused (`LineMissesPaper`). The fold screen keeps the side as a state of the view ([D27](README.md#d27-what-the-fold-screen-decides-for-the-player)): while the player looks at the packet from below, a pick means the layer on top from there, and "valley" means what the player sees, so the stored step has the other direction. The engine helps with one query: `Packet::layers_at(x, ViewFrom::Below)` lists the layers at a point as seen from below, each with the side of the paper it shows. The stored program is the same whichever side it was folded from.

### 9.4 The crease pattern as a file

`Packet::to_fold_json()` writes the crease pattern in the FOLD format, version 1.2, a JSON format for crease patterns that Origami Simulator and other tools read [\[FOLD specification\]](#sources).

| Field | Content |
|---|---|
| `file_spec`, `frame_unit` | `1.2`, `"m"` |
| `file_classes`, `frame_classes`, `frame_attributes` | `singleModel`, `creasePattern`, `2D` |
| `vertices_coords` | The corners on the sheet, $[x, y]$ in metres. |
| `edges_vertices` | Two vertex numbers per edge. |
| `edges_assignment` | `B` (edge of the sheet), `M`, `V`, `F` (flat: a guide). |
| `edges_foldAngle` | 0 for `B` and `F`, $+180$ for `V`, $-180$ for `M`. The format counts valley folds positive. |
| `faces_vertices` | The corners of each facet, counter-clockwise. |

The file of the dart has 20 vertices, 35 edges (20 on the edge of the sheet, 9 `V`, 6 `M`) and 16 faces. The file holds the crease pattern only, not the layer order.

Code: `crease`, `crease_of` in [`step.rs`](../../crates/paper-fold/src/step.rs); `Packet::layers_at` in [`packet.rs`](../../crates/paper-fold/src/packet.rs); `Packet::creases`, `fold_assignment` and the pattern in [`crease_pattern.rs`](../../crates/paper-fold/src/crease_pattern.rs); [`fold_file.rs`](../../crates/paper-fold/src/fold_file.rs).
Tests: [`tests/folding.rs`](../../crates/paper-fold/tests/folding.rs) for crease steps and the pattern; the property test requires as many edge assignments as edges in the FOLD file.

## 10. Mirrored folds and symmetry

A paper plane is symmetric, and a player folds it in pairs: left corner, right corner. The engine can find the second fold of a pair from the first, and can tell whether a whole program is symmetric ([D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet)). Everything is defined **on the sheet**: the partner of a fold is the fold whose crease on the sheet is the mirror image of the first fold's crease.

### 10.1 The mirror line

`FoldProgram::mirror` names the mirror line $m$ on the sheet. `LongCentreLine`, the default, is the centre line along the longer side: for A4 the line $x = 105$ mm. `Through(a, b)` is a line the player chose. `MirrorLine::on_paper` gives the `Line2`.

### 10.2 When a fold needs no partner

A fold whose crease is its own mirror image is made once. `alone(crease, m)` tests whether the mirror image of every piece of the crease lies on the crease again, within $\delta$:

- all pieces lie on $m$: `NoPartner::OnMirrorLine`. Step 5 of the dart, the fold in half, is this case.
- else: `NoPartner::OwnMirrorImage`. The crease crosses $m$ at a right angle, or it goes through both halves of a sheet that is folded in half along $m$.

### 10.3 The partner of a fold

`partner(packet, mirror, step)` returns the partner step for the packet **after** the step. It needs the packet symmetry $\sigma$: how the packet maps onto itself when the sheet is mirrored. With $R_m$ the reflection of the sheet, facet 0 placed by $T_0$, and facet $j$ the one that holds the mirror image of facet 0:

$$
\sigma = T_j \circ R_m \circ T_0^{-1}. \tag{17}
$$

In words: go from the packet back to the sheet, mirror the sheet, and go to the packet again.

$\sigma$ has two possible forms, and they give two kinds of pairs. Figure 12 shows one pair of each kind.

| The paper | $\sigma$ | The partner |
|---|---|---|
| lies open across $m$ | a reflection of the packet | folds along the **mirrored line**, in the **same** direction. |
| is folded in half along $m$ | the identity: the two halves lie on each other | folds along the **same line**, through the flaps of the **other half**, in the **opposite** direction. |

![Mirrored pairs on the open sheet and on the sheet folded in half](figures/mirror-pair.svg)

*Figure 12. (a) Steps 1 and 2 of the dart: the paper lies open, the creases are mirror images. (b) Steps 6 and 7 on the sheet: mirror images again. (c) The same two steps on the packet, which is folded in half: one line for both, a valley through the upper half and a mountain through the lower half.*

The partner is built in three parts (`Made::partner`):

1. **Line.** The construction is mirrored point by point with $R_m$ (`mirrored`). If $\sigma$ is a reflection, a `Through(a, b)` is also turned round to `Through(b', a')`, so that the moving side stays on the left. A free line is mapped with $\sigma$.
2. **Direction.** The same if $\sigma$ is a reflection, the opposite if it is the identity.
3. **Flaps.** Those flaps of the mirrored line that hold exactly the mirror image of the paper that the first fold moved.

Then the crease that the partner would make is compared with the mirror image of the first crease (`same_crease`: every piece of one begins, ends and has its middle on the other, both are equally long, and the kinds on the sheet agree).

*Dart.* `partner` gives for step 1 the step 2 of the file, and for step 3 the step 4. For step 6 it gives the same `EdgeOnto` with mirrored points, direction `Mountain` and flaps `All`: step 7. For step 5 it gives `NoPartner::OnMirrorLine`.

### 10.4 Refusals

| `NoPartner` | Meaning |
|---|---|
| `OnMirrorLine`, `OwnMirrorImage` | The fold is symmetric alone (`needs_none()` is true). |
| `PacketNotSymmetric { at }` | An earlier fold has no partner and is not its own mirror image, so the mirror image of a fold is no fold of this packet. `at` is a stretch of that earlier crease. |
| `NoSuchFlaps` | No choice of flaps moves the mirror image of the moved paper and nothing else. |
| `NotAMirrorImage` | No single fold makes the mirror image of the crease: neither the mirrored construction nor the line through the image, made either way, and the search saw the crease of each. The first fold moved paper that the image crosses. |
| `NoneFound` | The search found no fold that makes the mirror image, but it skipped one whose crease it could not see (a refused cut, a tip that opens in more than one way), or the partner it chose folded another crease. One fold may still make it. |
| `NoMirrorLine` | The two points of the mirror line coincide. |
| `Refused(FoldError)` | The step itself is refused. |

`fold_pair(packet, mirror, step)` makes a step and its partner as one operation. It returns the partner and the packet after both, or `PairError::First`, `NoPartner` or `Partner`, which says which of the two failed.

### 10.5 When a program is symmetric

`symmetry(program)` folds the program and judges it on the sheet. A program is symmetric if all three hold:

1. Every fold has a partner, or its crease is its own mirror image. `pair_up` goes through the recorded creases in order and pairs each with the first later crease that equals its mirror image, is folded the same way as seen on the sheet, and was made by the same kind of move ([section 12.6](#126-mirrored-moves)).
2. The shape opens the two folds of a pair to the same angle, within $10^{-9}$ rad, or opens neither.
3. Every bend has a partner with the same angle, or is its own mirror image.

Crease steps and the axis of the plane are not judged. The result is `Symmetry { pairs, bend_pairs, broken }`; `broken` names the first thing in the way: `Asymmetry::Step`, `Hinges` or `Bend`.

A packet is judged by the same rule: it is symmetric exactly when the program that folded it is. Comparing the facets on the packet would judge otherwise, because a line moved onto a corner ([section 6.3](#63-lines-that-pass-a-corner-closely)) can leave the two halves some micrometres apart where their creases on the sheet are exact mirror images.

*Dart.* `symmetry` reports the pairs (1, 2), (3, 4) and (6, 7), the bend pair (0, 1), and no asymmetry.

Code: [`mirror.rs`](../../crates/paper-fold/src/mirror.rs).
Tests: [`tests/mirroring.rs`](../../crates/paper-fold/tests/mirroring.rs); the fuzz test `a_pair_of_folds_leaves_the_program_symmetric` makes 1000 random programs out of pairs and requires each to be symmetric; the corpus states for every program that builds whether it must be symmetric.

## 11. Shaping: from the packet to the plane

The packet is flat. A plane is not: its wings are opened, and its trailing edges are bent. `shape(packet, shape)` opens the packet into a 3D plane ([D9](README.md#d9-shaping-opens-folds-to-hinge-angles)). It moves facets as rigid plates: every facet stays flat, and paper turns only about straight lines.

### 11.1 What a shape says

| Part | Content |
|---|---|
| `hinges` | `HingeAngle { step, angle }`: the fold of this step is opened to the hinge angle $\alpha$. 180° is pressed flat, as folded; 0° is fully opened. A fold without a hinge stays at 180°. |
| `bends` | `Bend { line, direction, angle, flaps }`: a turn along a new line, by an angle from 0° (not bent) to 180°. Line and flaps as for a fold step. |
| `orientation` | `axis`: a line on the flat packet from the tail toward the nose; its first point becomes the origin. `up`: where up is. |

The turn angle of a hinge is how far its flap turns back from the flat packet:

$$
\theta = 180^\circ - \alpha. \tag{18}
$$

In words: a fold at 180° does not turn at all, and a hinge at 90° turns its flap by a quarter turn. $\theta$ is also the angle between the flap and the paper it hangs on. A bend turns by its own angle. Figure 13 shows one fold at four hinge angles.

![A hinge in section at several angles](figures/hinge-section.svg)

*Figure 13. One valley fold of a card, in section and to scale, at four hinge angles. See: the flap turns about one fixed line, the crease at the height of the upper face of the paper it hangs on; so the flap never starts inside that paper, whatever the angle.*

### 11.2 The states of a fold in the shape

The shape treats the fold of a step in one of three ways, by its hinge angle. Diagram D shows them and the refusals; the algorithm follows in the next section.

```mermaid
stateDiagram-v2
    [*] --> Pressed : fold step as it lies in the packet
    Pressed --> Joint : hinge angle above 0 and below 180
    Pressed --> Unfolded : hinge angle 0
    Joint --> Refused : Locked or LaidFlat or Collides
    Unfolded --> Refused : Locked or Collides
    Joint --> [*] : flap turned about its crease
    Unfolded --> [*] : flap mirrored back on the flat packet
    Pressed --> [*] : no hinge or 180 degrees so it stays as folded
```

*Diagram D. What the shape does with the fold of one step.*

A crease step has no fold to open: a hinge that names one is refused as `NotAFold`. A tuck opens like a fold; a reverse fold is always `Locked` ([section 12.7](#127-shaping)).

### 11.3 The algorithm

1. **Check the hinges** (`opened_hinges`): the step exists and is a fold (`NotAFold`), is named once (`DuplicateHinge`), and its angle lies in 0° to 180° (`HingeAngleOutOfRange`). Hinges at 180° are left out.
2. **Cut the bends** (`cut_bends`): each bend cuts the flat packet as a fold along its line would, with the same flap search and the same rules for line, flaps and slivers, but nothing moves. A refusal is `ShapeError::Bend { bend, error }`; an angle out of range is `BendAngleOutOfRange`.
3. **Find the plane frame** (`plane_frame`, [section 11.8](#118-the-plane-frame)).
4. **Unfold the folds opened to exactly 0°**, the latest first, on the flat packet (`Lay::unfolded`). The flap is mirrored back across its crease, loses the step from `moved_by`, and comes to lie beside the crease: on top of the paper there if it was folded on top, else under it. The blocked rule of [section 7.4](#74-the-rules) applies; a failure is `Collides`. After this, such a fold is no joint: the paper is flat there.
5. **Find the turn of every other hinge** (`hinge_turn`, [section 11.4](#114-finding-a-hinge-again)).
6. **Collect the joints**: the hinges and the bends. Each joint has the set of facets it turns, its **members**: for a hinge the facets with the step in `moved_by`, for a bend the parts on the left of its line. Any two joints must be **nested or apart**: one set lies inside the other, or they share nothing. Else two joints would each turn a part of the other's flap, and the paper would tear: `Locked` for two hinges, `BendCrosses` for a bend.
7. **Sort the joints, inner first**: fewer members first; of two joints with the same members, the later one.
8. **Check for folds that are held shut** (`pressed_creases`, `wrapped_by`): a crease inside the members that is folded into a crease outside them cannot leave it. `Locked` for a hinge, `BendCollides` for a bend.
9. **Compute the layer heights** (`levels_of_parts`, [section 11.6](#116-layer-heights)).
10. **Compute the motion of each joint** (`motion`, [section 11.5](#115-a-joint-as-a-rigid-motion)).
11. **Compose the motions** per rigid body and place every corner ([section 11.5](#115-a-joint-as-a-rigid-motion)).
12. **Build the panels** (`Panel::new`), which checks each of them.
13. **Check for collisions** between bodies ([section 11.9](#119-collisions)).

**When every facet turns.** Each opened fold turns its flap and leaves the rest in place. If the flaps of the opened folds cover the whole sheet, as when the crease of each of two folds lies in the flap of the other, no paper stays where it was. Which paper ended up where then depended on the order of unfolding, and the plane as a whole jumped, by up to 0.69 m in a program of the fuzz test. So one facet, the **anchor**, keeps its place in the packet frame (`anchor` in `shape/frame.rs`): of the facets that the fewest folds and bends moved, the lowest in the packet as folded. (Changed 2026-12-10, after review R8: the first version counted the hinges that the shape lists. A hinge at 180° turns nothing, and the fold screen takes it out of the list, so the anchor changed when a slider reached 180° and the plane jumped there.) The anchor depends on the folds and bends of the program only, not on the list of hinges or their angles, so the plane moves with its angles as its paper does, through 0° and through 180°. Paper that no fold and no bend moved stays in place anyway; that holds for every preset, and every preset and corpus plane shapes bit-identically with the anchor. Tests in [`tests/shaping.rs`](../../crates/paper-fold/tests/shaping.rs): `a_hinge_taken_out_at_180_degrees_leaves_the_plane_in_place`, `no_slider_makes_the_plane_jump`.

### 11.4 Finding a hinge again

A hinge names a step, not a line: later folds may have carried the crease of that step somewhere else. `hinge_turn` finds it on the packet as it lies:

1. The crease is every edge on the sheet where a facet that the step moved (the step is in `moved_by`) meets a facet it did not move. Place each edge on the packet.
2. All these edges must lie on **one line** of the packet. If a later fold crossed the crease and bent it, the fold cannot open as a hinge: `Locked { step, by }`, where `by` is the earliest later fold that moved a part of the paper at the crease and not all of it.
3. At each edge the two facets must lie on the **same side** of the line, one on the other. If they lie side by side, a later fold along the same line folded the flap back: `LaidFlat`.
4. All edges must agree on the side of the flap (`left`) and on whether the flap lies above the paper it hangs on (`rises`). Else a later fold folded the crease onto itself: `Locked`.

The result is `Turn { line, left, rises, angle }`. `rises` says which way the flap opens: a flap that lies on top opens toward the viewer.

*Dart.* Opening the corner fold of step 1 to 90° is refused as `Locked { step: 1, by: Some(6) }`: the wing fold of step 6 crossed its crease.

### 11.5 A joint as a rigid motion

The packet frame has the packet in the plane $z = 0$ and the viewer at $+z$. A joint turns its members about a line of the packet, lifted to a height $h$. With the line $(q, d)$ of the joint:

$$
M = \mathrm{Trans}(c)\;\mathrm{Rot}(a, \theta)\;\mathrm{Trans}(-c), \qquad c = \begin{pmatrix} q_x \\ q_y \\ h \end{pmatrix}, \qquad a = \pm \begin{pmatrix} d_x \\ d_y \\ 0 \end{pmatrix}. \tag{19}
$$

In words: move the axis to the origin, turn, and move back. Points on the axis stay where they are.

The rotation by $\theta$ about a unit axis $a$ is, for any vector $v$ (Rodrigues' formula):

$$
\mathrm{Rot}(a, \theta)\,v = v \cos\theta + (a \times v) \sin\theta + a\,(a \cdot v)\,(1 - \cos\theta). \tag{20}
$$

In words: the part of $v$ along the axis stays, the part across it turns by $\theta$. The code builds the same rotation as the unit quaternion $(\cos\tfrac{\theta}{2},\; a \sin\tfrac{\theta}{2})$ with `DQuat::from_axis_angle`.

**The sign of the axis.** A turn about $+d$ moves points on the left of the line toward $+z$: for the left normal $n$, $d \times n = (0, 0, 1)$. So the axis is $+d$ if the flap lies on the left and rises, or lies on the right and drops; else it is $-d$ (`sign` in `motion`).

**The height of the axis** (`axis_height`). The axis lies on the face of the staying paper that the flap opens away from: on the **upper** face for a flap that rises, on the **lower** face for one that drops. Where the flap hangs on several facets at different heights, the axis takes the outermost one, so the flap never starts inside the paper it hangs on. With the facets $r$ on which the flap hangs along the line (`roots`):

$$
h = \max_r \left( h_r + \tfrac{t}{2} \right) \text{ if the flap rises}, \qquad h = \min_r \left( h_r - \tfrac{t}{2} \right) \text{ if it drops}. \tag{21}
$$

**Composition.** Facets with the same set of joints form one rigid body. The pose of a body with the joints $j_1, \dots, j_r$, sorted inner first, is

$$
P = M_{j_r} \cdots M_{j_2}\, M_{j_1}, \tag{22}
$$

In words: the innermost joint acts first on a point, then each outer joint in turn. Every $M_j$ is defined on the **flat** packet, with its axis where it lies there.

Why this order is right: a hand opens the outer fold first and then turns the inner flap about its crease, which the outer fold has carried along. The carried axis is the old axis moved by $M_{\text{outer}}$, and a turn about a moved axis is the old turn conjugated by the motion:

$$
\underbrace{\left( M_{\text{outer}}\, M_{\text{inner}}\, M_{\text{outer}}^{-1} \right)}_{\text{turn about the carried axis}} M_{\text{outer}} = M_{\text{outer}}\, M_{\text{inner}}. \tag{23}
$$

In words: "outer first, then inner about the carried crease" is the same motion as "inner first about the crease in the flat packet, then outer". The second form needs only axes of the flat packet, so (22) uses it.

The order matters only for nested joints. Two joints that are apart turn different bodies. Figure 14 shows two nested joints; figure 15 shows the two wing joints of the dart, which are apart.

![Two nested joints: the inner flap turns first](figures/hinge-compose.svg)

*Figure 14. A strip of card with three folds, in section and to scale. Middle: the inner joint turns facet 3 about the upper face of facet 1. Bottom: the outer joint then turns facets 1 and 3 together about the upper face of facet 0, and carries the inner joint along. Facets that turn together keep their heights from the flat packet.*

*Dart.* The shape of the preset has four joints: the hinges of steps 6 and 7 at 90°, and one bend of 6° on each wing. The two hinges are apart; each bend is nested in one wing. So there are five bodies: the keel (no joint), two wings (one hinge each), and two bent corners (bend first, then the hinge of their wing). Both wing folds lie on the line through $q = (131.25, 165.03)$ mm with $d = (0.1951, -0.9808)$:

| Joint | Flap | `left` | `rises` | Axis $a$ | Height $h$ | $\theta$ |
|---|---|---|---|---|---|---|
| step 6 | facets 12 to 15, on top | no | yes | $-d$ | $+0.40$ mm, the upper face of facet 11 | 90° |
| step 7 | facets 0 to 3, at the bottom | no | no | $+d$ | $-0.40$ mm, the lower face of facet 4 | 90° |

![The wing root of the dart in section](figures/dart-root.svg)

*Figure 15. The dart with level wings, cut across near the nose. See: the eight layers of the keel stay as in the flat packet; each wing has turned by 90° about a line on the outer face of the keel, so its four layers start 0.4 mm from the middle of the keel and keep their order.*

### 11.6 Layer heights

In the flat packet all facets lie in one plane, but paper has thickness. Every facet gets one height, so that no two facets share a place. `levels_of_parts` gives each facet two counts:

- `below`: the number of facets in the longest pile under it, where each facet of the pile lies on the one before (their outlines overlap);
- `above`: the same over it.

The middle of the paper of facet $i$ lies at

$$
h_i = \frac{\text{below}_i - \text{above}_i}{2}\;t \tag{24}
$$

above the middle plane of the packet; its faces lie at $h_i \pm t/2$. In words: a facet in the middle of its pile lies at height zero, and the pile grows by $t/2$ to each side per layer.

Figure 16 shows the counts and the heights for two stacks. The counts are found by relaxation over the pairs "facet $u$ lies on facet $l$": `below` of $u$ is at least `below` of $l$ plus one, and `above` of $l$ at least `above` of $u$ plus one, repeated until nothing changes.

![Layer heights of a stack](figures/layer-heights.svg)

*Figure 16. (a) Four facets of card. Facet 2 lies on facet 0 only, but it has one facet below and none above, so it lies at $+t/2$: half a thickness above the face of facet 0. (b) The 16 layers of the flat dart at its thickest place: heights from −0.75 mm to +0.75 mm.*

Three consequences:

- Two facets that overlap differ in height by at least $t$: `below` grows by at least one from the lower to the upper.
- A packet folded the same way on both sides gets mirrored heights, so the two wings of a symmetric plane come out as mirror images. This is why the height is counted from the middle and not from the bottom.
- A facet has **one** height, although the pile under it may differ from place to place. It rests on the highest pile under it and hovers over the rest (figure 16a). The price is some tenths of a millimetre; the gain is one panel per facet ([Thickness](README.md#thickness)).

`below` is the `stack_rank` of the panel. The parts into which a bend cuts a facet share the level of the facet: the paper goes on across a bend line.

### 11.7 Bends

A bend is a joint along a line that was never a fold. It is cut on the flat packet ([step 2](#113-the-algorithm)), with its flap on the left of its line. A valley bend lifts the flap toward the viewer (`rises`), a mountain bend lowers it. Its turn angle is the bend angle itself, and its motion is equation (19) like that of a hinge. Figure 17 shows a bend in section. A bend goes with its paper: when a fold is unfolded at 0°, the bend line is carried along, and on paper that was turned over it bends the other way, seen from above (`BendCut::carried`).

![A bend in section, and the bends of the dart](figures/bend.svg)

*Figure 17. (a) A valley bend of 20° in thick card. The axis lies on the upper face, so the middle surfaces of the two parts stand a little apart at the bend line: by $t \sin(\theta) / 2$ along the paper. (b) The dart from above with its two bends of 6°.*

*Dart.* Each wing has one bend along the line from the rear end of the wing fold to the point 20 mm ahead of the rear corner of the wing tip. It cuts a triangle of 4.59 cm² off one facet, so the plane has 18 panels from 16 facets. The corner of the tip lies 18.3 mm from the bend line and rises by $18.3\,\text{mm} \cdot \sin 6^\circ = 1.9$ mm. The two bends are written as a valley and a mountain, because the two wings lie on opposite sides of the flat packet.

### 11.8 The plane frame

The plane frame has `+x` toward the nose, `+y` up and `+z` toward the right wing. `plane_frame` builds it from the axis line $(q_a, d_a)$ of the orientation on the flat packet, with left normal $n_a$:

| `up` | Nose | Up |
|---|---|---|
| `TowardViewer` | $(d_a, 0)$ | $+z$ of the packet |
| `AwayFromViewer` | $(d_a, 0)$ | $-z$ of the packet |
| `LeftOfAxis` | $(d_a, 0)$ | $(n_a, 0)$ |
| `RightOfAxis` | $(d_a, 0)$ | $-(n_a, 0)$ |
| `Turned { pitch, roll }` | $(d_a, 0) \cos\beta + \hat z \sin\beta$ | $u_\beta \cos\rho + (n_a, 0) \sin\rho$, with $u_\beta = \hat z \cos\beta - (d_a, 0) \sin\beta$ |

Here $\beta$ is the pitch and $\rho$ the roll. With the unit vectors `nose` and `up` and $\text{right} = \text{nose} \times \text{up}$:

$$
W(v) = \begin{pmatrix} \text{nose}^\top \\ \text{up}^\top \\ \text{right}^\top \end{pmatrix} \left( v - \begin{pmatrix} q_a \\ 0 \end{pmatrix} \right). \tag{25}
$$

In words: the rows of the rotation are the plane axes written in packet coordinates, and the first point of the axis becomes the origin.

A corner $x$ of facet $i$ on the flat packet, at its height $h_i$, lands at

$$
W\!\left( P_{\text{body}(i)} \begin{pmatrix} x \\ h_i \end{pmatrix} \right). \tag{26}
$$

In words: lift the corner to its layer, turn it with its body, and express it in the plane frame.

*Dart.* The axis runs from the middle of the wing fold, (134.54, 148.5) mm on the sheet, to the nose, and `up` is `RightOfAxis`: on the packet the keel lies left of the wing fold, and it has to hang below the wings. So nose $= (-0.1951, 0.9808, 0)$, up $= (0.9808, 0.1951, 0)$ and right $= (0, 0, -1)$: the right wing points away from the viewer of the packet. The nose lies at $x = +151.41$ mm.

### 11.9 Collisions

Turning rigid plates can push paper through paper. Two checks find that, both only if the plane has more than one body:

- **At each crease:** a crease stays in place while its flap turns. Paper that lies on the flap right beside the crease is in the way at any angle. The check takes a point just beside the crease on the flap (a margin of one thickness) and looks for a facet outside the flap that covers it on the side the flap opens to, and that no joint of its own has moved away.
- **Between sheets** (`find_collision`): each facet, made smaller by a margin of $2t$ on every side, is a sheet in space. Two sheets of different bodies collide if one passes through the other or they come closer than $t/2$.

A collision is `Collides { step, at }` or `BendCollides { bend, at }`. The joint to blame is the innermost one that turns one of the two bodies and not the other; `at` is a place on the other paper.

### 11.10 The result: `PlaneGeometry`

`PlaneGeometry` is all that the flight model and the renderer get. It holds the paper and a list of panels, in the order of the facets of the packet as folded.

| A panel has | Content |
|---|---|
| `outline()` | Its corners in the plane frame, in metres, at the middle of the paper's thickness; counter-clockwise seen from where the normal points. |
| `paper_points()` | The same corners in paper coordinates: where on the sheet the panel comes from. |
| `normal()` | A unit vector across the panel. Layers stack in this direction. |
| `stack_rank()` | `below` of equation (24): of two panels that overlap in the flat packet, the one with the higher rank lies above. |
| `facing()` | The side of the paper that faces along the normal, `Front` or `Back`, from the sense in which the paper points turn. |
| `area()`, `centroid()`, `triangles()` | Derived from the outline. |

`Panel::new` refuses a panel that breaks one of these, each within `PANEL_TOLERANCE` $= 10^{-7}$ m: at least three corners (`CornerCount`), an area (`NoArea`), all corners in one plane (`NotPlanar`), convex (`NotConvex`), and every edge as long in space as on the paper (`Stretched`). `shape` turns such a refusal into `ShapeError::Panel`, an internal error: no input should reach it.

The plane itself offers the mass and the kind of each edge:

$$
\text{mass of a panel} = \text{grammage} \cdot \text{area}, \qquad \text{mass of the plane} = \sum_{\text{panels}} \text{grammage} \cdot \text{area}. \tag{27}
$$

In words: the paper has the same mass per area everywhere, and the panels cover the sheet once. `edge_kind` tells for each edge of a panel whether it is an edge of the sheet (`SheetEdge`) or a crease (`Crease`), from the paper points (`Paper::on_sheet_edge`). Figure 18 shows the panels of the dart.

![The shaped dart from above, from the side and from the front](figures/dart-views.svg)

*Figure 18. The classic dart as the flight model gets it. See: 8 wing panels, 8 keel panels and the 2 bent corners; the wings are level, the keel hangs below.*

*Dart.* 18 panels, mass 4.9896 g, equal to the mass of the sheet ($0.08\ \text{kg/m}^2 \cdot 0.21\ \text{m} \cdot 0.297\ \text{m}$). The plane is 311.7 mm long ($x$ from −160.3 to +151.4 mm), has a span of 107.9 mm and a keel 57.9 mm deep at the tail. The centre of area of the panels, which is the centre of mass, lies at (−11.95, −6.99, 0) mm: 52 % of the length behind the nose. The layers of each wing lie at $y = 0.05, 0.15, 0.25, 0.35$ mm.

Code: [`shape/`](../../crates/paper-fold/src/shape/mod.rs): `mod.rs` (`shape`), `unfold.rs` (hinges, folds opened flat, bends carried along), `bend.rs`, `turn.rs` (the crease and turn of a fold, roots, axis heights), `joint.rs` (the order of the joints, wrapped flaps, rigid bodies), `pressed.rs` (pressed creases), `stack.rs` (layer heights), `collide.rs`, `frame.rs` (anchor, plane frame), `error.rs` (`ShapeError`); [`geometry.rs`](../../crates/paper-fold/src/geometry.rs).
Tests: [`tests/shaping.rs`](../../crates/paper-fold/tests/shaping.rs) (25 tests on hinges, bends, heights, refusals); unit tests in `shape/stack.rs` (`overlapping_facets_lie_a_thickness_apart`, `a_stack_is_the_same_from_both_sides`), `collide.rs` and `geometry.rs`; six corpus programs whose shape must be refused; the checks of the fuzz test on every shape that builds ([section 15](#15-property-tests-and-the-fuzz-test)).

## 12. Tucks and reverse folds

A fold step lays its flap on top of the packet or under it. Two more moves put paper **between** layers: the **tuck** lays a flap into a pocket, and the **reverse fold** pushes the tip of a flap that is folded onto itself in between its two layers or wraps it around them. Both use the geometry of a fold unchanged: the moved paper is mirrored across the line, equation (12). They differ only in where the moved paper lands in the layer order, and that brings three new things: a rule for the new order, a check that no paper passes through paper, and, for the reverse fold, an angle condition. This section derives all three and runs them on a second worked example, the Zip Dart.

The decisions are [D43](tucks-and-reverse-folds.md#d43-a-tuck-lands-against-the-paper-it-hangs-on) to [D45](tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows). The code is in [`motion.rs`](../../crates/paper-fold/src/motion.rs) (where moved paper lands) and [`layers.rs`](../../crates/paper-fold/src/layers.rs) (the check against paper through paper); `move_parts` in [`step.rs`](../../crates/paper-fold/src/step.rs) calls both.

### 12.1 The moves as geometry

Every step that moves paper is one of three motions (`Motion` in the code):

| Step | Motion | The moved paper |
|---|---|---|
| `Fold { line, direction, flaps }` | `Fold(direction)` | one half, lands outside |
| `Tuck { line, direction, flaps }` | `Tuck(direction)` | one half, lands against its paper |
| `Reverse { line, way, flaps, spine }` | `Reverse(way)` | two halves, each lands against its paper, turning opposite ways |

The terms of the table:

- **Half**: moved paper that turns over as one piece (`Half`). A fold and a tuck have one half, all the moved paper. A reverse fold has two.
- **The paper a half hangs on**: the staying pieces that share an edge on the sheet with the half, along the fold line (`hangs_on`). The new crease runs between the two.
- **Lands outside**: the half ends on top of all paper (valley) or under all of it (mountain), as equation (13) says.
- **Lands against its paper**: the half ends right on the paper it hangs on (valley) or right under it (mountain). The staying paper that lay on that paper stays on top of the half: it is the **roof** of the pocket.
- **Spine**: the folds inside the moved paper of a reverse fold that lie on one straight line, run to the fold line and join the two halves. The moved paper lies in two layers along it. The halves of a reverse fold are the paper below and the paper above the place where the tip opens.

The flap search, the flap choice, the cut and the sliver rule are those of a fold ([section 7](#7-one-fold-step)). Every moved piece $i$ gets the placement $R_\ell \circ T_i$ of equation (12), whatever the motion. So a tuck puts its flap exactly where a fold of the same flap puts it, and a reverse fold puts its tip exactly where a fold of the whole tip puts it. Only the layer order differs.

A reverse fold turns its two halves opposite ways ([D44](tucks-and-reverse-folds.md#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways)); the **lower half** is the paper below the place where the tip opens ([section 12.3](#123-the-spine-and-the-halves-of-a-reverse-fold)):

| `way` | Lower half turns | Upper half turns |
|---|---|---|
| `Inside` | valley: up, right onto its own layer | mountain: down, right under its own layer |
| `Outside` | mountain: down, right under its own layer | valley: up, right onto its own layer |

### 12.2 Where the halves land

**The rule.** For each half $h$ the engine first finds the set $A_h$ of staying pieces that lie **above** it after the step. Then it builds the order from the bottom up (`Plan::order`). Let $S_k$ be the staying pieces that lie above exactly $k$ halves, each group in its old order, and $\overleftarrow{H}$ a half with its order reversed. With the lower half $H_1$ and, for a reverse fold, the upper half $H_2$:

$$
\text{fold, tuck:}\quad S_0,\ \overleftarrow{H_1},\ S_1 \qquad\qquad \text{reverse fold:}\quad S_0,\ \overleftarrow{H_1},\ S_1,\ \overleftarrow{H_2},\ S_2. \tag{28}
$$

In words: the staying paper below every half, the lower half turned over, the staying paper between the halves, the upper half turned over, the staying paper above every half.

**The sets above each half.** Let $P$ be the paper a half hangs on. The **pile** is the relation "piece $b$ lies on piece $a$": $b$ comes after $a$ in the order, and their outlines on the packet share area (`Piles`, built only from staying pieces). Let ${\uparrow}P$ be the staying pieces that a chain of the pile leads to upward from $P$, and ${\downarrow}P$ those it leads to downward. Then, with $S$ all staying pieces (`seen_from`):

$$
A_h = \begin{cases}
\varnothing & \text{outside, valley} \\
S & \text{outside, mountain} \\
\{\, s \in {\uparrow}P : s \notin P \cup {\downarrow}P \,\} & \text{against, valley} \\
S \setminus \{\, s \in {\downarrow}P : s \notin P \cup {\uparrow}P \,\} & \text{against, mountain.}
\end{cases} \tag{29}
$$

In words: a valley half that lands against its paper has above it exactly what lay above that paper in the pile; a mountain half has above it everything except what lay below that paper. With the first two cases, (28) gives back equation (13): a plain fold lands where it always did. Pieces that are neither above nor below $P$ in the pile are joined to it by no chain of overlaps; their place says nothing physical. A plain fold and a tuck put a valley half above them and a mountain half below them. A reverse fold cannot: its two halves turn opposite ways, so that rule would put such a piece between the halves, and an inside reverse fold beside paper it does not touch was refused. Both halves of a reverse fold therefore put such a piece where the rule puts it for the lower half ([D44](tucks-and-reverse-folds.md#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways), corrected 2026-12-10). "Above in the pile" is read over layers: staying facets that are joined flat, directly or through other staying facets, are one piece of flat paper (`layers::lie_flat`, `Piles` in `motion.rs`).

**Why this order is one that paper can take.** ${\uparrow}P$ is closed upward: whatever lies on a piece of ${\uparrow}P$ lies above $P$ too. A piece in both ${\uparrow}P$ and ${\downarrow}P$ would make the pile run in a circle, which an order cannot hold, so the cases of (29) cut the staying pieces into a part closed upward ($A_h$) and a part closed downward. Splitting the staying pieces at such a boundary never puts a piece under one that it lay on. The doc comment of `motion.rs` states this proof; [section 12.5](#125-no-paper-through-paper) checks the result anyway.

**The two halves of a reverse fold must agree.** The upper half lies on the lower one, so whatever stays above the upper half must stay above the lower half too:

$$
A_{H_2} \subseteq A_{H_1}. \tag{30}
$$

If a staying piece lies in $A_{H_2}$ and not in $A_{H_1}$, the two halves would have to land on both sides of it, and one of them would pass through it. `Plan::new` refuses the step as `PassesThrough`, naming that piece and its centroid. The fuzz test found such a case, kept as `tests/fuzz_findings/reverse_halves_on_both_sides.ron`: a spine along a sliver at the edge of the sheet.

**The roof does not block.** The blocked rule of [section 7.4](#74-the-rules) runs once per half, with one change: a staying piece that keeps its side of the half does not block it (`Plan::passes`). A half that rises passes under the pieces of $A_h$; one that drops passes over the pieces outside $A_h$. That is how a tuck slides under its roof, where a fold of the same flap is `Blocked`. The thickness rule runs once over all moved pieces, as for a fold.

![A tuck in section, compared with a fold of the same flap](figures/tuck.svg)

*Figure 19. A tuck in section, from the engine's packets: an A4 sheet whose top 97 mm are folded down (the roof), cut along $x = 105$ mm. See: a valley tuck along $y = 80$ mm puts the flap between the sheet and the roof; a fold along the same line puts it on top of the roof. The flap lies at 80 to 160 mm in both. The bottom row is a mountain tuck into the pocket of a top folded behind. Half loops are folded creases; layers are drawn 18 points apart.*

*Tuck.* In figure 19 the flap hangs on the sheet ($P$ = the sheet), and the roof lies on the sheet, so $A_h$ = {roof}. Equation (28) gives sheet, flap, roof. The fold of the same flap has $A_h = \varnothing$ and gives sheet, roof, flap.

*Reverse fold.* Take A4 folded in half along its long centre line: $L$ (the left half of the sheet) at the bottom, $U$ on it. The fold line crosses the spine at $V = (105, 200)$ mm. Its moved paper is the tip of both layers; the spine of the tip cuts it into the lower half $l$ (part of $L$) and the upper half $u$ (part of $U$). Each hangs on its own layer: $P_l = \{L\}$, $P_u = \{U\}$, and $U$ lies on $L$.

| Move | $A_l$ | $A_u$ | Order by (28), bottom to top |
|---|---|---|---|
| Inside: $l$ valley, $u$ mountain | $\{U\}$ | $\{U\}$ | $L,\ l,\ u,\ U$ |
| Outside: $l$ mountain, $u$ valley | $\{L, U\}$ | $\varnothing$ | $l,\ L,\ U,\ u$ |
| Fold of the whole tip, valley | $\varnothing$ | | $L,\ U,\ u,\ l$ |

These are the orders the engine returns; figure 20 shows them in section.

![Reverse folds in section](figures/reverse-sections.svg)

*Figure 20. The four layers of a reverse fold in section, from the engine's packets: A4 folded in half, cut along $x = 60$ mm of the packet. See: inside, the tip $l, u$ lies between the bodies $L$ and $U$, and its two layers are joined by the spine of the tip at $y = 200$ mm; a fold of the same tip puts it on top, turned over as a whole; outside, $l$ lies under $L$ and $u$ on $U$.*

### 12.3 The spine and the halves of a reverse fold

Since [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) the engine reads the halves from the paper as it lies (`Tip` in `motion.rs`). It does not read the order of the steps that folded it, nor the order in which the pile lists two facets that share no area. The tip opens at one place between its layers, like a book: the paper below that place is the lower half, the paper above it the upper half, and the two are joined only by folds on one straight line that runs to the fold line, the spine. A crease inside the moved paper is **folded** if its two facets lie on the same side of the crease's line on the packet, that is, on each other.

1. Each folded crease inside the moved paper that ends on the fold line with one end only is a candidate for the place where the tip opens. A crease with both ends on the fold line runs along it: that is the fold, not a spine.
2. For a candidate, join the moved pieces along every shared edge except the folded edges on the line of that crease (union-find, `components`). The two pieces of the crease must then lie in different groups; if not, the tip is joined elsewhere too, and the crease opens nothing.
3. The lower half is the group under the crease and every group that lies under a piece of it; the upper half is the group on the crease and every group that lies on a piece of it. A group in neither lies loose in the opening and may go with either side. A group that would have to go with both sides holds the tip shut.
4. Each half must hang on staying paper along the fold line (`hangs_on` not empty). A half that is joined to nothing that stays is no layer of a flap that hangs on the packet.
5. If the paper leaves more than one way (several candidates, or a loose layer), the other rules of a step decide (`Ways::fold`): a place folds if exactly one of its ways folds, and the step folds if the places that fold all give the same paper. Otherwise the step is refused as `NoSpine { at, why, candidates }`, with a point of the sheet on the spine of each place; a step that names one of them as its `spine` opens the tip there.

`why` says what `at` names: `NoFold` (no fold of the tip runs to the line and opens it), `Several`, `HeldShut`, `LooseLayer` or `SideNotHeld`. [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) gives each reason with its example.

The halves may hold several facets each: a tip creased before, or a half with a corner folded in. Each half turns as one piece.

![Three moved papers that the rule of the spine before D110 refused as NoSpine](figures/no-spine.svg)

*Figure 21 (drawn before [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers); `dump.rs` does not build against `main`, so the picture stands as it was). Three moved papers that the rule before [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) refused as `NoSpine`; green is the moved paper, the orange mark is `at`. See: on one layer there is no spine at all; a line beside the spine of a sheet folded in half moves two strips that are joined nowhere; on a sheet folded in half twice the moved corner holds two spines, and `at` names the second, (130, 150) to (210, 150) mm on the sheet. By [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) the first two are still refused as `NoSpine` (`a_flap_without_a_spine_cannot_be_reversed`). The third step is no `NoSpine` any more: the corner opens at the outer fold, and the step as drawn (inside, at 45°) is refused as `PassesThrough` (`the_corner_of_a_sheet_folded_in_half_twice_is_reversed`).*

### 12.4 Creases, Kawasaki and the angle rule

**The crease of a move.** `crease_of` lists every edge where a moved piece meets a staying piece, as for a fold, but takes the direction of the half that the moved piece belongs to. Equation (16) then gives the kind on the sheet. A reverse fold so leaves two new creases, one per half.

**The two new creases are mirror images in the spine.** Where the flap is folded onto itself, half $B$ lies on half $A$. On the sheet, the spine is a line $\sigma$, and a point $p$ of $A$ lies on the packet where its mirror image $R_\sigma(p)$ of $B$ lies:

$$
T_B = T_A \circ R_\sigma \quad\Longrightarrow\quad T_B^{-1}(\ell) = R_\sigma\!\left(T_A^{-1}(\ell)\right). \tag{31}
$$

In words: the fold line $\ell$ on the packet makes the crease $T_A^{-1}(\ell)$ on $A$ and the crease $T_B^{-1}(\ell)$ on $B$, and the second is the mirror image of the first in the spine, whatever the line.

**The four creases at $V$.** On the sheet, four creases meet at the point $V$ where the line crosses the spine: the spine of the body (the part of the spine that stays), the crease on $A$, the spine of the tip, and the crease on $B$. Let $\theta$ be the angle at $V$ between the spine of the tip and the fold line where it runs across the flap. By (31) both new creases make the angle $\theta$ with the spine of the tip, one on each side, so the four sectors around $V$ are

$$
\theta,\quad \theta,\quad 180^\circ - \theta,\quad 180^\circ - \theta, \qquad \theta + (180^\circ - \theta) = 180^\circ. \tag{32}
$$

In words: the alternate sectors add up to 180° for every $\theta$, so Kawasaki's condition (15) holds at $V$ whatever the line.

**The kinds of the four creases.** Write $\kappa$ for the kind of the spine before the step, seen on the front of the sheet.

- *Spine of the body*: its two facets stay, so it keeps $\kappa$.
- *Spine of the tip*: both its facets turn over, and the order rule (28) keeps the upper half above the lower one. By the rule of [section 9.2](#92-valley-and-mountain) a crease is a valley if the upper facet lies on the side that the front of the lower facet faces. Turning both facets over flips the side the front faces and keeps which one is upper, so the kind flips: $\neg\kappa$.
- *The two new creases*: by (16), the kind is the direction of the half, flipped if the staying layer lies back up. The two layers face opposite ways (by (31) one placement is the other times a reflection) and the two halves turn opposite ways, so the two flips cancel: **both new creases have the same kind**, $\nu$.

Which kind? Let $L$ be the layer the lower half hangs on and $U$ the layer on it. The spine joins them and $U$ lies above $L$, so by the rule of section 9.2 the spine is a valley exactly if $L$ lies front up. By (16) the crease on $L$ is a valley exactly if the lower half turns valley and $L$ lies front up, or turns mountain and $L$ lies back up. Inside, the lower half turns valley, so $\nu = \kappa$; outside it turns mountain, so $\nu = \neg\kappa$. Both assignments satisfy Maekawa's condition (14), three creases of one kind and one of the other:

$$
\text{inside: } \nu = \kappa \;\;(\text{three } \kappa,\ \text{one } \neg\kappa), \qquad \text{outside: } \nu = \neg\kappa \;\;(\text{three } \neg\kappa,\ \text{one } \kappa). \tag{33}
$$

The engine agrees. For the sheet folded in half with a valley spine ($\kappa$ = valley), the creases at $V$ come out as:

| Move | Spine of the body | Spine of the tip | New creases | $V - M$ |
|---|---|---|---|---|
| Inside, $\theta = 45^\circ$ | valley | mountain | valley, valley | $3 - 1 = 2$ |
| Outside, $\theta = 135^\circ$ | valley | mountain | mountain, mountain | $1 - 3 = -2$ |

**The angle rule from big-little-big.** Kawasaki and Maekawa allow both ways at every angle. A third necessary condition decides, the **big-little-big lemma**: if a run of equal consecutive sectors at a vertex is smaller than the sectors on both sides of it, then among the creases that bound the run the numbers of mountains and valleys are equal or differ by one [\[Big-little-big lemma\]](#sources). A sketch of the reason for a run of one sector (ours): if both creases of a small sector had the same kind, both of its larger neighbours would fold onto the same side of it, and each, being wider, would have to pass through the crease of the other.

- For $\theta < 90^\circ$ the small run is $\theta, \theta$, bounded by the crease on $A$, the spine of the tip and the crease on $B$. These three must not all have one kind, so $\nu \ne \neg\kappa$: the move must be **inside**.
- For $\theta > 90^\circ$ the small run is $180^\circ - \theta, 180^\circ - \theta$, bounded by the two new creases and the spine of the body. So $\nu \ne \kappa$: the move must be **outside**.
- For $\theta = 90^\circ$ all four sectors are equal and no run is smaller than its neighbours: both ways are allowed.

$$
\text{inside needs } \theta \le 90^\circ, \qquad \text{outside needs } \theta \ge 90^\circ. \tag{34}
$$

The engine does not test (34) as such: the wrong way puts paper through paper, and [section 12.5](#125-no-paper-through-paper) finds it. Folded in half as above, an inside reverse fold at $\theta = 135^\circ$ is refused as `PassesThrough` at the spine of the body, (105, 0) to (105, 200) mm on the sheet: the tip would reach out through it. An outside one at $\theta = 45^\circ$ is refused at the spine of the tip, (105, 200) to (105, 297) mm: the body would reach out through it. At $\theta = 90^\circ$ both ways fold.

![The vertex of a reverse fold: angles and crease kinds](figures/reverse-vertex.svg)

*Figure 22. The four creases at $V$ from the engine's crease patterns, inside at $\theta = 45^\circ$ and outside at $\theta = 135^\circ$. See: the sectors $\theta, \theta, 180^\circ - \theta, 180^\circ - \theta$; three creases of one kind and one of the other; the bold arcs mark the run of small sectors, whose three bounding creases are not all of one kind.*

### 12.5 No paper through paper

A plain fold cannot put paper through paper: its flap lands outside, and the blocked rule keeps its way free. A move that lands inside the packet can, for example by tucking a flap past the closed end of its pocket. So after every tuck and reverse fold, `passes_through` checks the new order with the conditions of a flat folding.

It works on **seams**: two facets joined on the sheet, as they lie on the packet. A seam is **folded** if both facets lie on the same side of the line of their shared edge (a crease folded flat), and **flat** if they lie on opposite sides (paper that goes straight on). The four conditions, as `layers.rs` states and tests them, with positions in the order from the bottom:

1. **A seam holds no paper that runs across it.** For a seam with layers at positions $a < b$, no facet at a position between $a$ and $b$ may reach to both sides of the seam's line, across the stretch of the seam. This holds for a folded seam and, since 2026-12-10, for a flat one, where two facets joined on the sheet lie side by side: paper between them would pass through the sheet. Before that a tuck next to a flat seam was accepted.
2. **Two folded seams on one line nest or lie apart.** If two folded seams $(a, b)$ and $(c, d)$ share a stretch of one line and both lie on the same side of it, then not $a < c < b < d$ and not $c < a < d < b$.
3. **A flat seam on the line of a folded one does not enter it.** If a flat seam shares a stretch with a folded seam $(a, b)$, its facet on the folded seam's side must not lie between $a$ and $b$: the paper would go on past the loop.
4. **Two flat seams on one line do not cross.** If two flat seams share a stretch, the facet that lies lower on the left must lie lower on the right too.

Only conditions that involve a moved facet are checked: the staying paper kept its order, which was legal before. Two tolerances belong to the check: a corner within $\delta / 100 = 0.1$ µm of a seam's line lies on it (`ON_THE_LINE`), and two stretches that share less than $\delta / 10 = 1$ µm only touch (`TOUCH`).

![The four conditions on the layer order, each broken](figures/layer-conditions.svg)

*Figure 23. Each condition broken, in section. Sketches, not engine output: layers seen edge-on, a half loop is a folded crease, orange is the paper that passes through paper.*

The conditions are the ones that make a layering of a flat folding "uncrossed" in Eppstein's paper: an uncreased layer cannot lie between two layers that meet in a crease (conditions 1 and 3), two pairs of layers meeting in the same crease cannot alternate (condition 2), and two uncreased layers must keep their order across a crease (condition 4) [\[Eppstein\]](#sources). The research note calls them taco-tortilla, taco-taco and tortilla-tortilla, after Flat-Folder ([research: prior art](../research/09-prior-art.md#3-folding-software-and-the-layer-order)). The fuzz test checks the same conditions with code of its own (`layer_order_fault`, [section 15](#15-property-tests-and-the-fuzz-test)).

**The two new errors.**

| Error | Meaning | `by` and `at` | Where |
|---|---|---|---|
| `PassesThrough { by, at }` | The new order breaks condition 1 to 4, or (30). | `by`: the facet of the packet before the step whose paper passes through. `at`: a stretch of the seam it passes through, on the sheet; for (30) the centroid of the piece between the halves. | `passes_through`, `Plan::new` |
| `NoSpine { at, why, candidates }` | The tip of a reverse fold does not open at one place between its layers ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)): it opens nowhere, in more than one way, or not where the step names. | `at`: a point of the paper that shows `why`, for `Several` the spine of the second candidate. `candidates`: a point of the sheet on the spine of each place where the tip can open. | `Tip`, `Ways::fold`, `halves` |

*Tuck too far.* The roof of figure 19 ends at its crease, $y = 200$ mm. A fold along $y = 120$ mm of flap 1, the sheet below the line, is `Blocked { by: 1 }`: the roof lies on it. A tuck of the same flap slides under the roof, but its flap would reach from 120 to 240 mm, past the crease of the roof. Condition 1 refuses it: `PassesThrough { by: 0, at }` with `at` the crease of the roof, (0, 200) to (210, 200) mm.

**The order of the checks in `move_parts`.** For every motion: the tear rule; the halves (`NoSpine`); the plan of equations (28) to (30) (`PassesThrough`); the blocked rule per half; the thickness rule; then the move, and for a tuck or reverse fold the four conditions on the result (`PassesThrough`). The record of the step is `StepRecord::Fold { crease, motion }`: the crease as in [section 5](#5-the-packet), and the motion, which mirrored folds compare ([section 12.6](#126-mirrored-moves)).

### 12.6 Mirrored moves

The partner of a move is found as in [section 10.3](#103-the-partner-of-a-fold), with two changes ([D45](tucks-and-reverse-folds.md#mirrored-folds-d19)):

- **Direction.** A tuck takes the direction of its partner as a fold does: the same if $\sigma$ is a reflection, the opposite if it is the identity. A reverse fold has no direction; inside and outside look the same from either side of the paper, so it keeps its way in both cases (`Motion::turned_over`).
- **Kind.** `pair_up` pairs two creases only if their steps are the same kind of move (`Motion::same_kind`): a tuck is no partner of a fold with the same crease, because the two lie differently in the layers.

A reverse fold of a tail whose spine lies on the mirror line is its own mirror image: by (31) its two creases are mirror images in the spine. It is made once (`OwnMirrorImage`).

### 12.7 Shaping

**A reverse fold never opens.** A hinge on a reverse fold is refused as `Locked { step, by }` at every angle below 180°; `by` is `None`, or the earliest later fold that moved part of the paper at the crease. In the code, `hinge_turn` finds the crease of the step and requires that the flap lies on one side of the paper it hangs on along the whole crease ([section 11.4](#114-finding-a-hinge-again)). The two halves break that: one landed on its layer and one under it. The reason on paper: the two halves stay joined along the spine of the tip, but a hinge would turn them about the same line in opposite directions, and the spine of the tip would tear. Opening the tip of a closed keel needs the keel's spine to open too, and the four creases at $V$ to move together: for a vertex of four creases folded rigidly, one fold angle fixes the other three [\[Foschi, Hull and Ku\]](#sources). One hinge angle per step cannot say that.

For the same reason the spine of the body cannot open while the reverse fold is closed. Its crease is no longer on one line: `Locked { step, by: Some(reverse fold) }`.

**A tuck opens like a fold.** Its flap turns about its crease, as in [section 11.5](#115-a-joint-as-a-rigid-motion). As for every hinge, the engine checks the shape a hinge gives and not the way there: a tuck opened to 90° stands up past the edge of its roof and is accepted; a tuck opened to 0° is unfolded on the flat packet like a fold, which the roof blocks, and is refused as `Collides`. A tuck under no roof is a fold.

**A fin.** A tail made by a reverse fold is part of the keel: its panels lie in the plane of the keel, between the keel's layers (inside) or around them (outside). The tip is mirrored across the fold line $\ell$. A reflection across a line at angle $\alpha$ maps a direction at angle $\varphi$ to one at $2\alpha - \varphi$, so the spine of the tip turns by twice the angle between the spine and the line:

$$
\text{turn of the spine of the tip} = 2\theta. \tag{35}
$$

In words: a line at 45° to the spine makes the fin stand at a right angle to the keel; a line at 30° makes it lean back by 30° from upright. The engine gives, for the tip of A4 folded in half:

| $\theta$ | 20° | 45° | 60° | 90° | 120° | 135° | 160° |
|---|---|---|---|---|---|---|---|
| way | inside | inside | inside | both | outside | outside | outside |
| turn of the tip's spine | 40° | 90° | 120° | 180° | 240° | 270° | 320° |

(The dump measures the angle between the two directions, which is $360^\circ - 2\theta$ for $\theta > 90^\circ$: 120°, 90°, 40°.)

![A fin made by an inside reverse fold at 30 degrees](figures/fin.svg)

*Figure 24. An inside reverse fold at $\theta = 30^\circ$ on A4 folded in half, from the engine's packet. See: the spine of the tip turns by $2\theta = 60^\circ$. Shaped flat, the engine places the spine of the tip at 60.0000° to the spine of the keel; a hinge on the reverse fold is `Locked { step: 1, by: None }`, one on the fold in half `Locked { step: 0, by: Some(1) }`.*

### 12.8 The Zip Dart

The Zip Dart of Fold'N Fly is the worked example of this section, as the classic dart is of the rest of the page. Its program is the corpus file [`zip_dart.ron`](../../crates/paper-fold/tests/corpus/zip_dart.ron), on A4. It starts with a waterbomb base, which needs two reverse folds, and tucks its side edges under the diamond. The mini-wings of the source's last step are left out. All numbers are output of the engine, from the dump of [section 1](#the-worked-example).

![The twelve steps of the Zip Dart](figures/zip-dart-steps.svg)

*Figure 25. The packet before each of the twelve steps, with the line of the step; the green paper lies on the left of the arrow and moves. Under each packet: the facets and the most layers at one place after the step.*

| Step | Kind | Line on the packet: point (mm), direction | Flaps offered | Facets | Most layers |
|---|---|---|---|---|---|
| 0 | crease | (0, 87), (0.7071, 0.7071) | `[[0]]` | 1 | 1 |
| 1 | crease | (210, 87), (−0.7071, 0.7071) | `[[0]]` | 1 | 1 |
| 2 | fold, valley, `All` | (0, 192), (1, 0) | `[[0]]` | 2 | 2 |
| 3 | reverse, inside, `All` | (0, 87), (0.7071, 0.7071) | `[[0, 1]]` | 4 | 4 |
| 4 | reverse, inside, `All` | (105, 192), (0.7071, −0.7071) | `[[0, 3]]` | 6 | 4 |
| 5 | fold, valley, `Only([0])` | (157.5, 139.5), (−0.7071, −0.7071) | `[[4, 5], [0, 1]]` | 8 | 6 |
| 6 | fold, valley, `Only([0])` | (52.5, 139.5), (−0.7071, 0.7071) | `[[3, 5], [0, 2]]` | 10 | 6 |
| 7 | tuck, valley, `All` | (157.5, 87), (0, −1) | `[[0, 1]]` | 12 | 6 |
| 8 | tuck, valley, `All` | (52.5, 0), (0, 1) | `[[0, 4]]` | 14 | 6 |
| 9 | fold, mountain, `All` | (105, 0), (0, 1) | `[[7, 9, 12, 13], [0, 1, 2, 3]]` | 16 | 12 |
| 10 | fold, valley, `Only([0, 1])` | (105, 192), (0.1355, −0.9908) | four flaps | 24 | 18 |
| 11 | fold, mountain, `All` | (105, 192), (0.1355, −0.9908) | `[[4, 5, 6, 7], [0, 1, 2, 3]]` | 32 | 24 |

**The waterbomb base, steps 2 to 4.** Step 2 folds the top square down in front along $y = 192$ mm, the line through the crossing of its two diagonals. The packet is then two layers above that line, a flap folded onto itself whose spine is the new crease. Steps 3 and 4 reverse each side inside along a diagonal: the moved paper is a corner of both layers, its spine is the crease of step 2, and $\theta = 45^\circ$, so the inside way is the one that (34) allows. After step 4 the vertex at (105, 192) mm has six creases, 4 valleys and 2 mountains, with sectors 45°, 90°, 45°, 45°, 90°, 45°: Maekawa and Kawasaki hold. `partner` gives step 4 as the partner of step 3: a reverse fold, inside, along the mirrored diagonal.

**The tucks, steps 7 and 8.** Steps 5 and 6 fold the top layer of each side corner up to the nose. Then each outer edge turns in along $x = 157.5$ and $x = 52.5$ mm, a quarter of the width from the edge. The diamond of steps 5 and 6 lies on the body that these edges hang on, so a tuck slides each edge under the diamond: the diamond is the roof. `partner` gives step 8 as the partner of step 7: a tuck, valley.

**The plane.** Folded in half (step 9) and with both wings folded down along the line from the nose to the centre of the tail (steps 10 and 11), the Zip Dart has 32 facets, 24 layers at its thickest place and 42 creases, 25 valleys and 17 mountains. At all 11 inner vertices Maekawa and Kawasaki hold; the nose collects 16 creases, 9 valleys and 7 mountains. `symmetry` reports the pairs (3, 4), (5, 6), (7, 8) and (10, 11) and no asymmetry. Shaped with level wings it has 32 panels and a mass of 4.9896 g; it is 197.3 mm long with a span of 91.0 mm and a keel 26.0 mm deep, and its centre of mass lies 45.2 % of the length behind the nose (the corpus expects 42 % to 48 %). A hinge on step 3 is `Locked { step: 3, by: Some(6) }`: the engine names step 6, the earliest later fold that moved a part of the paper at the crease; a reverse fold could not open anyway. The program reads back from its text exactly.

![The crease pattern of the Zip Dart](figures/zip-dart-crease-pattern.svg)

*Figure 26. The crease pattern of the folded Zip Dart, as seen on the front of the sheet. See: the waterbomb base and the wing folds meet at the nose (105, 192) mm; the orange circles are the 11 inner vertices, among them the four vertices of the tucks at $x = 52.5$ and $157.5$ mm.*

![The shaped Zip Dart in three views](figures/zip-dart-views.svg)

*Figure 27. The Zip Dart as the flight model gets it, with both wings at 90°: from above, from the side and from the front.*

Code: `Motion` in [`program.rs`](../../crates/paper-fold/src/program.rs); `halves`, `Tip`, `Ways`, `Plan`, `seen_from`, `Piles` in [`motion.rs`](../../crates/paper-fold/src/motion.rs); `passes_through`, `conflict` in [`layers.rs`](../../crates/paper-fold/src/layers.rs); `move_parts` in [`step.rs`](../../crates/paper-fold/src/step.rs); `check_blocked` in [`rules.rs`](../../crates/paper-fold/src/rules.rs); `crease_of` in [`step.rs`](../../crates/paper-fold/src/step.rs); `pair_up` in [`mirror.rs`](../../crates/paper-fold/src/mirror.rs).
Tests: [`src/tests/moves.rs`](../../crates/paper-fold/src/tests/moves.rs) has a test for each rule, among them `a_tuck_passes_the_roof_that_blocks_a_fold`, `an_inside_reverse_fold_puts_the_tip_between_the_layers`, `an_outside_reverse_fold_wraps_the_tip_around_the_layers`, `a_reverse_fold_turns_the_tip_by_twice_the_angle_of_its_line`, `a_reverse_fold_the_wrong_way_for_its_angle_passes_through_paper`, `a_flap_without_a_spine_cannot_be_reversed`, `a_reverse_fold_cannot_open_and_holds_its_spine_shut` and `the_partner_of_a_reverse_fold_is_a_reverse_fold_the_same_way`; [`src/tests/spine.rs`](../../crates/paper-fold/src/tests/spine.rs) tests the rule of [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers); every packet they make also passes the checks of the fuzz test. The corpus has the Zip Dart. The property test and the fuzz test draw tucks and reverse folds ([section 15](#15-property-tests-and-the-fuzz-test)).

## 13. Thickness and crease springs

**Thickness** enters the fold model at four places, all described above:

| Where | What thickness does |
|---|---|
| Rule `TooThick`, equation (11) | A flap must reach $3\,k\,t$ past the fold line. |
| Layer heights, equation (24) | Overlapping facets lie at least $t$ apart. |
| Axis height, equation (21) | A flap turns about a face of the paper it hangs on, not about its middle. |
| Collisions | Sheets may not come closer than $t/2$; margins of $2t$ at the edges. |

Not modelled: the rounded strip of paper at a crease that joins two heights has no mass and no area of its own (the renderer draws it), and the small sideways shift of the outer layers in a thick fold is ignored ([Thickness](README.md#thickness)). A stack of $k$ loose layers is $k$ times as stiff in bending as one layer, not $k^3$ times ([research: stacked layers](../research/07-paper-structure.md#stacked-layers)); that matters for the flight model, not here.

**Crease springs are not part of the fold model.** `paper-fold` has no spring, no rest angle and no torque. A hinge angle is a number that the shape sets, and the plane that `shape` returns is rigid. The planned law is in [Crease springs](README.md#crease-springs). What is built of it lives in the flight crate: the structural model of `paper-flight` has a parameter `crease_stiffness` (0.015 N, torque per radian per metre of crease in one layer), described in [flight, D17](../flight/README.md#d17-structural-stiffness-in-two-steps). The measured values behind that number are in [research: moment-angle law](../research/07-paper-structure.md#moment-angle-law).

## 14. Presets and the corpus

**Presets** are fold programs stored as files in `crates/paper-fold/presets/`. `Preset` in [`preset.rs`](../../crates/paper-fold/src/preset.rs) registers each with one line: file, kind, name, description. The table shows what the engine makes of each, from the dump of [section 1](#the-worked-example). Sources and the reading of each fold sequence are in [Preset planes](README.md#preset-planes) and in the head comment of each file.

| Preset | Steps | Folds | Facets | Panels | Most layers | Pairs of folds | Centre of mass behind the nose |
|---|---|---|---|---|---|---|---|
| Classic dart | 8 | 7 | 16 | 18 | 16 | 3 | 52 % |
| The Basic | 6 | 5 | 8 | 10 | 8 | 2 | 53 % |
| The Stable | 10 | 9 | 28 | 30 | 24 | 3 | 43 % |
| Nakamura lock | 11 | 9 | 28 | 30 | 24 | 3 | 42 % |
| Suzanne | 10 | 8 | 32 | 34 | 32 | 3 | 41 % |
| Front Four | 9 | 8 | 30 | 30 | 20 | 2 | 31 % |
| Heavy-Nosed Plane | 11 | 10 | 50 | 54 | 40 | 3 | 35 % |
| The Champ | 13 | 13 | 64 | 68 | 54 | 2 | 33 % |

All eight are symmetric by the rule of [section 10.5](#105-when-a-program-is-symmetric). Seven have two trim bends, hence two panels more than facets (Heavy-Nosed and The Champ: four more, because a bend there crosses two facets). The centre of mass is measured from the foremost to the rearmost corner of the plane.

**The corpus** is the set of presets plus the programs in `crates/paper-fold/tests/corpus/`. The file `manifest.ron` there has one entry per program that says what it must do:

| Expectation | Programs | Meaning |
|---|---|---|
| `Builds(folds, symmetric, centre_of_mass)` | 45 | The program folds and shapes; the number of folds, the symmetry and the range of the centre of mass are as stated. |
| `ParseFails(error)` | 12 | The text is refused when it is read. |
| `FoldFails(step, error)` | 11 | The fold refuses this step with this error. |
| `ShapeFails(error)` | 6 | The program folds; the shape is refused with this error. |

Two tests in [`tests/corpus.rs`](../../crates/paper-fold/tests/corpus.rs) run it: `every_program_is_in_the_manifest` fails if a file has no entry, and `every_program_meets_its_expectation` checks each entry. For a program that builds, the symmetry is checked twice: by `symmetry` on the sheet, and by `is_mirror_symmetric` on the finished plane in 3D, with code of its own. The refused folds of figure 6 are corpus programs. One program that builds needs the moves of section 12: the Zip Dart (`zip_dart.ron`, [section 12.8](#128-the-zip-dart)), expected to build with 10 folds, symmetric, with its centre of mass between 42 % and 48 % of the length behind the nose. No preset uses a tuck or a reverse fold.

## 15. Property tests and the fuzz test

Example tests show that the engine does what was thought of. Random tests look for what was not thought of. Both kinds rest on the facts of [section 8](#8-what-stays-true-after-every-step): whatever the engine accepts must be a piece of paper that is whole, flat and in a possible order.

**The property test** `folding_keeps_the_paper_whole` ([`src/tests.rs`](../../crates/paper-fold/src/tests.rs)) draws 64 sequences of 1 to 7 free lines, each a crease, fold, tuck or reverse fold (in the ratio 3 : 10 : 3 : 4), keeps the legal steps, and runs every check of the fuzz test's `check_packet` on the packet after each step (the area, no torn crease, Maekawa and Kawasaki, the layer order, the recorded crease). On the last packet it also checks the mass of the flat shape, that the last fold opens to 90° with the same mass, the edge count of the FOLD file, and that the program reads back from its text unchanged.

**The fuzz test** ([`src/tests/fuzz.rs`](../../crates/paper-fold/src/tests/fuzz.rs)) builds programs the way a player does. It draws lines through landmarks (`Through`, `PointOnto`, `EdgeOnto`), along creases, through corners and freely, with flap choices that are often wrong, on five papers from A4 copy paper to card 0.4 mm thick. Each step is a crease, fold, tuck or reverse fold, in the ratio 1 : 6 : 2 : 2 (`motion_draw`). After every legal step it draws a shape with hinge angles, bends and an orientation. Every step may be illegal and every shape impossible; the engine must then refuse with an error and never panic.

| After | Check | Function |
|---|---|---|
| every legal step | Area within $10^{-9}$ m², no torn crease, Maekawa and Kawasaki. | `check_packet` |
| every legal step | The layer order is possible, see below. | `layer_order_fault` |
| every legal step | The paper was folded along the line the step asks for: every corner within 0.02 mm. | `check_fold_line` |
| every shape that builds | Every panel is valid; area within $10^{-9}$ m², mass within $10^{-12}$ kg. | `check_plane` |
| every shape that builds | Panels joined on the sheet meet in space, up to twice the height of the pile. | `loose_seam` |
| every shape that builds | No two panels in one place, none through another. Works on sample points and shares no code with the collision check of the engine. | `overlapping_panels` |
| every flat shape | A facet that lies on another has its panel at least a thickness higher. | `flat_height_fault` |
| every shape that builds | A quarter of a degree more on a hinge moves no corner by more than the turn explains. | `check_shape` |
| every program | The legal steps pass `validate`; written as text and read back, the program folds to the same packet. | `check_program` |

**The layer order check** tests the conditions on the layers of a flat folding at every crease and for every two creases on one stretch of the packet. They are the conditions that Flat-Folder calls taco-tortilla, taco-taco and tortilla-tortilla ([research: folding software and the layer order](../research/09-prior-art.md#3-folding-software-and-the-layer-order)):

- paper that runs across a folded crease does not lie between its two layers;
- two folded creases on the same side nest or lie apart;
- flat paper that crosses the line of a folded crease does not lie between its layers;
- two flat pieces of paper that cross the same line do not cross each other.

The check is [`src/tests/layering.rs`](../../crates/paper-fold/src/tests/layering.rs) and works from the pointwise definition of a flat folding [\[Akitaya, Demaine and Ku\]](#sources): it walks along every edge of every facet, cuts the edge where outlines meet it, takes a short cross-section of the packet in the middle of each piece, and tests every two points of paper that land there. A point on a flat crease counts as paper that reaches to both sides, so the conditions also hold where two facets are joined flat.

Where an outline ends near the middle of a cross-section but not at it, the cross-section cannot tell whether that paper meets there. The check now takes a shorter cross-section, down to 10 nm either side, then the places at a quarter and three quarters of the piece. A piece that no cross-section can read is a fault of its own, so no crease stays untested. One case stays out: a facet that lies wholly within 10 nm of the middle, the tip of a thin wedge, is a point at this resolution and is left out at that place; the cross-sections of its own edges, where it is wider, test it. Tests: `the_check_of_the_layer_order_sees_a_crease_beside_an_edge` and the finding `crease_beside_a_wedge_tip_seed27.ron`.

**The recorded crease check** (`recorded_crease_fault`) compares the crease that the last step recorded with the crease pattern, which the engine finds anew from the layers: every piece of the record lies on a crease of the pattern, of the kind the record says. Mirrored folds compare the records, so a wrong kind there would pair the wrong steps.

The layer order check uses the facet order only and shares no code with the blocked rule, the move of [section 7.5](#75-moving-the-flap), or `passes_through` of [section 12.5](#125-no-paper-through-paper), which applies the same conditions inside the engine.

**Runs.** The short run, `random_programs_keep_the_paper_whole`, is part of `cargo test`: 150 programs of up to 12 rounds. The long run is `cargo test -p paper-fold --release -- --ignored`: 20,000 programs of up to 14 rounds. `PAPER_FOLD_FUZZ_SEED` sets the seed. Two more runs target one question each: `a_pair_of_folds_leaves_the_program_symmetric` ([section 10](#10-mirrored-folds-and-symmetry)) and `a_bend_leaves_one_height_per_facet`, which adds bends of 0.001° and requires the parts of a facet to stay together within 0.01 thicknesses.

**Findings stay fixed.** A program that failed is saved in `crates/paper-fold/tests/fuzz_findings/` and replayed by `fuzz_findings_stay_fixed`; one of them, `reverse_halves_on_both_sides.ron`, is the case of equation (30). Each check has a test that shows it can fail, for example `the_check_of_the_layer_order_finds_a_wrong_order`.

## 16. Running times and limits

The fold screen asks the engine for a preview whenever the line that the player drags changes, so one fold step and one shape must be fast. Two limits keep every query short, whatever a file holds:

| Limit | Value | Refusal |
|---|---|---|
| Steps, hinges and bends of a program | 1000 (`FoldProgram::MAX_ITEMS`) | `ProgramError::TooLong` |
| Facets of a packet | 2000 (`Packet::MAX_FACETS`) | `FoldError::TooManyFacets` |

The facet limit is far above what paper holds: the presets have 8 to 64 facets, and random folds of A4 come to a stop near 1,600 facets, where every further fold is too thick ([Running times and limits](README.md#running-times-and-limits)).

Measured on 2026-12-10 on a desktop machine, release build, with `cargo test -p paper-fold --release --test timing -- --ignored --nocapture`:

| Program | Facets | `fold`, all steps | `shape` |
|---|---|---|---|
| Classic dart, 8 steps | 16 | 0.13 ms | 0.14 ms |
| Random program, seed 11, 23 steps | 1,077 | 40 ms | 16 ms |
| Random program, seed 9, 24 steps | 1,242 | 72 ms | 36 ms |
| Random program, seed 10, 28 steps | 1,416 | 63 ms | 34 ms |

The shape of the dart is the preset shape with its hinges and bends; the shape of the random programs is the flat shape.

How the cost grows:

- **A fold step** cuts every facet once and finds the joined pieces by a sweep over their bounding boxes on the sheet (`for_touching`), where facets lie side by side and few boxes touch. The blocked rule looks only at staying paper that reaches over the line. The cost grows about in step with the number of facets.
- **The layer heights** compare every facet with every facet below it. In a pile, where every facet lies on every other, nothing less would do. This is the part of `shape` that grows with the square of the number of facets; the facet limit bounds it.
- **The crease pattern** and the landmarks are found with a grid over the vertices (`VertexGrid`), in time about in step with their number.

Tests: [`tests/timing.rs`](../../crates/paper-fold/tests/timing.rs): `every_facet_is_one_panel`, `the_crease_pattern_of_a_fine_grid_is_found_fast` (a grid of 80 by 80 creases in under 20 s in any build), `long_programs_fold_and_shape_fast` (the table above; each flat shape in under 1 s). The corpus run has a time budget of 20 s.

## 17. What step-by-step folds cannot express

The model has one operation, with three places to put its result: mirror some paper across one straight line, and lay it on top or underneath (a fold), into the pocket against the paper it hangs on (a tuck), or, for the two halves of a flap folded onto itself, against their own layers in opposite directions (a reverse fold). The fold alone is the **simple fold** of Arkin et al.: rotate a portion of the paper about one crease by ±180° [\[When Can You Fold a Map?\]](#sources). A reverse fold is no simple fold: its two new creases and the spine of the tip move together, and no sequence of simple folds reaches its result, because a simple fold along one of the new creases alone tears. The engine makes it as one step, [section 12](#12-tucks-and-reverse-folds). Paper planes are mostly folded with these three moves; much of origami is not ([research: folding mathematics](../research/03-folding.md)).

| Fold | What it needs | Why the model cannot express it |
|---|---|---|
| **Open sink**: a point is pushed into the paper and the paper around it opened. | Paper that leaves the flat packet and comes back in another shape. | A step mirrors facets across one line; a sink turns paper through itself, so no mirror of facets gives it ([D44, what stays out](tucks-and-reverse-folds.md#what-stays-out)). The squash fold is no step of its own, but two steps that the engine builds: an inside reverse fold and a fold ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)). |
| **Crimp** as one step. | Two reverse folds at once. | Not needed: a crimp is two reverse folds, and a program can make it as two steps. |
| **Reverse fold that opens a tip at two places at once**, each with its own two sides. | One step turns two sides. | A tip with several places to open is reversed at the one that the step names ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)); where the paper does not decide and the step names none, it is refused as `NoSpine` ([section 12.3](#123-the-spine-and-the-halves-of-a-reverse-fold)). The player reverses the others in further steps. |
| **A reverse fold opened partly**, or a keel opened with a reverse fold in it. | Four creases at one vertex that turn together. | A hinge opens one step about one line; a reverse fold is always `Locked` ([section 12.7](#127-shaping)). |
| **Tuck into another pocket**, for example between two layers higher up. | A place in the layers that the step names. | A tuck lands against the paper it hangs on, with no parameter. No plane of the research needs another pocket. |
| **Curved crease**. | Paper that bends beside the crease. | A facet is a flat polygon with straight edges, placed by a rigid motion. Two flat pieces of paper that meet at an angle meet along the line where their planes cross, and that line is straight. So paper folded along a curve cannot be flat on both sides of it: it forms curved surfaces whose shape the crease determines [\[Dias et al.\]](#sources). The model has no curved surface. |
| **A dihedral that varies along a wing**, a twisted wing. | A facet that bends. | For the same reason: every facet is flat and has one pose. One hinge angle per fold is all a shape can say. A second bend line along the wing can stand in for a curve ([open points](README.md#open-points)). |
| **Tape, glue, a cut**. | Layers joined or parted. | Left out by decision; a cut would break the invariant that the facets are one piece of paper. |

The state of the fold screen and the list of what stays out are in ["What step-by-step folds cannot do (yet)"](README.md#what-step-by-step-folds-cannot-do-yet).

Two limits lie inside every move:

- **Blocked means blocked at 180°.** The blocked rule looks at the packet before and after the fold, not at the path between. It assumes that a flap that is free in the flat packet can swing over the line without meeting paper on the way. The same holds for a tuck: the engine does not follow the flap into its pocket, and a hinge that opens a tucked flap is judged by where the flap ends, not by the way out under its roof.
- **Too thick is one number.** Equation (11) compares the widest reach of the flap with the bend radius of its thickest place. It does not look at each layer of the flap.

## Sources

Facts from outside the project. Each was checked against the page named on 2026-12-10, except where an entry says "unverified".

- **Kawasaki's theorem**, the single-vertex condition, its sufficiency for one vertex, and the NP-completeness of flat foldability (Bern and Hayes): Wikipedia, [Kawasaki's theorem](https://en.wikipedia.org/wiki/Kawasaki%27s_theorem). The research note cites the same page.
- **Maekawa's theorem**, the statement and the even number of creases: Wikipedia, [Maekawa's theorem](https://en.wikipedia.org/wiki/Maekawa%27s_theorem). The page states the theorem "at every vertex" and does not say that it means inner vertices; the nose of the dart shows that it does not hold on the edge. The sketch of the reason in [section 8](#two-theorems-on-flat-folds) is ours; the page gives no proof. **Unverified** against a second source.
- **Huzita–Justin axioms**, their numbering and the two bisectors of axiom 3: Wikipedia, [Huzita–Justin axioms](https://en.wikipedia.org/wiki/Huzita%E2%80%93Justin_axioms).
- **FOLD specification**, version 1.2: fields, the letters of `edges_assignment`, the sign of `edges_foldAngle` (positive for valley), `frame_unit` `"m"`, counter-clockwise faces: [FOLD specification](https://edemaine.github.io/fold/doc/spec.html).
- **When Can You Fold a Map?** Arkin, Bender, Demaine, Demaine, Mitchell, Sethia, Skiena: the simple fold as a rotation of a portion of paper about a crease by ±180°: [arXiv cs/0011026](https://arxiv.org/abs/cs/0011026).
- **Dias et al.**, "Geometric Mechanics of Curved Crease Origami", Physical Review Letters 109, 114301 (2012): with isometric deformation, the paper on either side of a curved crease is a developable surface set by the crease: [accepted manuscript](https://link.aps.org/accepted/10.1103/PhysRevLett.109.114301). **Unverified** beyond the abstract-level statement; the argument with the two planes in [section 17](#17-what-step-by-step-folds-cannot-express) is elementary and does not depend on it.
- **Fold sequence of the dart**: Fold'N Fly, [Basic Dart](https://www.foldnfly.com/1.html). The head comment of the preset file names this page; the page was not read again for this document. **Unverified** here.
- **Big-little-big lemma**: for a run of equal consecutive sectors that is smaller than the sectors on both sides of it, the mountain and valley creases bounding the run are equal in number or differ by one: Wikipedia, [Big-little-big lemma](https://en.wikipedia.org/wiki/Big-little-big_lemma). The page credits it, after Demaine and O'Rourke, *Geometric Folding Algorithms* (Cambridge University Press, 2007, lemmas 12.2.5 and 12.2.8), to T. Kawasaki, "On the relation between mountain-creases and valley-creases of a flat origami" (1989) and J. Justin, "Towards a mathematical theory of origami" (1994). The two original papers and the book were not read for this document; the sketch of the reason in [section 12.4](#124-creases-kawasaki-and-the-angle-rule) is ours and **unverified**. The derivation of the angle rule from the lemma is ours; the engine folds every case of the test `a_reverse_fold_turns_the_tip_by_twice_the_angle_of_its_line` (20° to 90° inside, 90° to 160° outside) and refuses the wrong way at 45° and 135°.
- **Eppstein**, D., "A Parameterized Algorithm for Flat Folding", CCCG 2023, [arXiv:2306.11939](https://arxiv.org/abs/2306.11939), section 2.1: the conditions under which a layering of a flat folding is uncrossed (an uncreased layer between two creased layers, two creased pairs that alternate, two uncreased layers that cross), and that a folding exists exactly if such a layering does. The paper does not use the names taco-taco and taco-tortilla; those come from Flat-Folder, as the research note says.
- **Foschi, Hull and Ku**, "Explicit kinematic equations for degree-4 rigid origami vertices, Euclidean and non-Euclidean", Physical Review E (2022), [arXiv:2206.12691](https://arxiv.org/abs/2206.12691), cited by [D45](tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows) for the statement that the fold angles of a rigid vertex of four creases depend on each other. Checked at the level of the abstract only, which speaks of "folding angle relationships" at such vertices; the statement of one degree of freedom is **unverified** here.
- **Akitaya, Demaine and Ku**, "Computing Flat-Folded States", OSME 2024, [paper page](https://erikdemaine.org/papers/FlatFolder_OSME2024/), sections 3.1 and 3.2: the noncrossing conditions of a flat folding, stated for points of the paper (taco-tortilla, tortilla-tortilla, taco-taco). The design record of tucks and reverse folds and the head comment of `layering.rs` name these sections. Verified: the reviewer of round R8 read sections 3.1 and 3.2 on 2026-12-10, and they state the conditions as the check uses them.
- **Fold sequence of the Zip Dart**: Fold'N Fly, [Zip Dart](https://www.foldnfly.com/23.html). The head comment of the corpus file names this page and quotes it; the page was not read for this document. **Unverified** here.
- Rodrigues' rotation formula, the shoelace formula and the properties of reflections are standard mathematics and are derived or stated without a source.
