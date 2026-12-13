# Flexible plane: the contracts of the build and the coin test of FX4

Written 2026-12-10 and 2026-12-11 on the page `flexible-plane.md`, moved here on 2026-12-13 when that page went into [model.md, the bending plane](../flight/model.md#the-bending-plane). The bending plane as built is described there; the code is the truth for its interface. The owner's measurements, their steps and their evaluation are on [measurements.md](../flight/measurements.md).

## Contracts

The existing types stay: `PlaneGeometry`, `FlightModel`, `Simulation`, `RigidState`, `Structure`, `StiffnessParams`, `Ending`, `FoldUp`. `Simulation::new` keeps its meaning: a stiff plane.

**`paper-fold` and `PlaneGeometry`: nothing is added.** The mesh needs, per panel, its outline, its paper coordinates and its place in the stack, which `Panel` has. Which panels are joined follows from the paper coordinates. The rest angle of every crease is its angle in the `PlaneGeometry`. One thing is missing and stays missing in the first build: whether a line between two panels was pressed flat (a fold) or only bent (the bend lines of `Shape::bends`). Both count as creases with the stiffness `κ`, as in step 1. If the two are to differ, `PlaneGeometry` has to carry the kind of each joint, see [open decisions](../flight/model.md#choices-of-the-build).

**`paper-flight`, new module `flex`:**

```rust
/// The modes of one plane. Built once, immutable, cheap to share behind an `Arc`.
pub struct FlexModel { /* private */ }

impl FlexModel {
    /// `structure` holds the flight model and the stiffness values of `plane`;
    /// it is kept, so the three cannot be mixed up later.
    pub fn new(plane: &PlaneGeometry, structure: Structure, layers: Layers) -> Result<FlexModel, FlexError>;
    pub fn structure(&self) -> &Structure;
    /// 0 to `MAX_SHAPE_COORDINATES`. Zero: the plane is stiff and flies as `Simulation::new` flies it.
    pub fn coordinates(&self) -> usize;
    /// Frequency of each mode in still air, Hz, ascending, all below `MODE_CAP`.
    pub fn frequencies(&self) -> Vec<f64>;
    /// The shape with no bending.
    pub fn at_rest(&self) -> Shape;
    /// The plane bent by `shape`, in the plane frame of the stiff plane (the frame of the
    /// `PlaneGeometry` it was built from): the same panels in the same order, each moved
    /// as a flat piece. Every panel keeps the invariants of `Panel`.
    pub fn bent(&self, shape: &Shape) -> PlaneGeometry;
    /// How far each part of `structure().parts()` has turned against the paper
    /// across its fold line: a rotation vector, radians, body frame.
    pub fn part_turns(&self, shape: &Shape) -> Vec<DVec3>;
}

/// How the layers of a stack hold together.
pub enum Layers { Loose, Glued }

/// The shape a bending flight starts in (D61; added in FX4).
pub enum ReleaseShape { Balanced, Unsettled }

/// The sizes of the modes of one `FlexModel`, metres, and their rates, m/s.
/// Only a `FlexModel` and a `Simulation` make one, so the length always fits.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shape { /* private: sizes and rates, one each per mode */ }

impl Shape {
    pub fn sizes(&self) -> &[f64];
    pub fn rates(&self) -> &[f64];
}

pub enum FlexError {
    /// A panel is too small or too thin to cut into triangles.
    Mesh { panel: usize },
    /// The mass or the centre of mass of the mesh differs from the flight model's.
    MassMismatch,
    /// The mesh can move in some way other than as a whole without storing
    /// energy, at mesh point `point`: a mechanism, which has no modes.
    Mechanism { point: usize },
}

pub const MAX_SHAPE_COORDINATES: usize = 8;
/// Hz. Modes above are dropped.
pub const MODE_CAP: f64 = 250.0;
/// A part that has turned further than this for `FOLD_TIME` has folded up (D49). 45°.
pub const FOLD_LIMIT: Angle = Angle::from_degrees(45.0);
```

**`paper-flight`, `Simulation`:**

```rust
impl Simulation {
    /// A flight of a plane that bends. With `flex.coordinates() == 0` it is the flight of `Simulation::new`.
    pub fn flexible(flex: Arc<FlexModel>, throw: ThrowParams, environment: Environment, aero: AeroParams)
        -> Result<Simulation, SimulationError>;
    /// A stiff flight whose bending is watched for folding up (D68, FX4).
    pub fn stiff_watched(flex: Arc<FlexModel>, throw: ThrowParams, environment: Environment, aero: AeroParams)
        -> Result<Simulation, SimulationError>;
    /// The bending now. `None` for a stiff flight and a watched one.
    pub fn shape(&self) -> Option<&Shape>;
    /// Whether the flight started in the balance of D61 (FX4). `None` for a stiff flight.
    pub fn release_shape(&self) -> Option<ReleaseShape>;
    /// The moments a part turned beyond `FOLD_LIMIT`, one per stretch (FX4).
    pub fn strains(&self) -> &[Strain];
    /// Advances one step. A flexible flight can end by folding up.
    pub fn advance(&mut self) -> Option<Ending>;
    /// How the flight ended; `None` while the plane is in the air.
    pub fn ending(&self) -> Option<Ending>;
}
```

The code differs from this contract in three things: `frequencies` returns a `Vec`, `bent` works in the plane frame (the frame of the `PlaneGeometry`, which the renderer takes), and `FlexError` has a third case, `Mechanism`. `Simulation::flexible` fails as `Simulation::new` fails, with a `SimulationError`: the flight model inside the `FlexModel` is built already, so a `ModelError` cannot happen there. `ending` is new.

`Simulation::step` keeps returning `Option<Landing>`, for flexible flights as well; a flexible flight that folded up returns `None` from then on. `StiffnessParams::fold_limit` keeps its meaning for the stiffness check: where the beam formulas stop to hold. The flexible flight has its own constant, `flex::FOLD_LIMIT`.

Invariants:

- A `Shape` belongs to one `FlexModel`. Its fields are private and it has no public constructor other than `FlexModel::at_rest`.
- `FlexModel::bent(&at_rest())` is the `PlaneGeometry` it was built from, within 10⁻⁹ m.
- The modes move neither the centre of mass nor the momentum of the plane: `Σ m_i φ_ik` and `Σ m_i X_i × φ_ik` are zero within 10⁻⁹ of their natural scale.

**Renderer.** Nothing new in its interface. `PlacedPlane::geometry` takes the bent `PlaneGeometry` of the frame, and `PaperMesh::follow` brings the mesh to it: the fold animation already moves panels as flat pieces and remakes the joints between them. Where two panels no longer meet exactly, because the paper bends inside them, `follow` remakes the joint in the room it has.

**App.** The throw stage builds the `FlexModel` with the airframe. When "Paper bends" is on it flies `Simulation::flexible` through `PaperFlight::new` and passes `flex.bent(sim.shape())` to the renderer every frame. A recorded flight stores the `Shape` with each sample (16 numbers). The HUD can show the largest of `part_turns`. The report, the handling values and the trim analysis keep using the stiff shape.

## Build plan

The build ran in the workstreams W0 to W5 (2026-12-10). W0 to W4 are built. W5, flying every preset flexible and retrimming the presets for bending, was not done: the presets are trimmed as stiff planes. The plan with its risks is in the [archive](flexible-plane-rounds-2026-12-10.md#build-plan).

## The owner's measurement

**What it is for.** Nobody has measured how far a paper dart gives way. This measurement checks the flexible plane against a real classic dart: a coin on a wing, the drop of the wing read off a scale. It cannot set the crease stiffness `κ` on its own, because the paper's own bending stiffness `D` and the way the dart is held move the result too. Rewritten in FX4: the steps of FX3 put the coin at a place its table did not compute (see [corrections](#what-was-wrong-in-the-version-of-fx3)).

**The steps are on [measurements.md](../flight/measurements.md#steps-for-the-next-round)**, with drawings, and the owner's readings and their evaluation are there too. On 2026-12-11 the household steps of that page ([D84](../flight/measurements.md#d84-the-coin-test-holds-the-keel-between-two-books-and-loads-two-places)) replaced the FX4 steps with two rulers, five binder clips and two stacks of books. What stays here is the model's analysis of the FX4 hold: the keel walls clamped between rulers whose edge lies 2 mm below the wing folds, a coin 151 mm in front of the tail, 10 mm in from the wing's edge, the edge read beside the coin at the point E. It is still the reference for how the hold and the places move the sag, and the new page's numbers come from the same probe.

**The dart.** Its wing fold runs from the nose to the tail edge and is 303 mm long. Half-way along it, 151 mm in front of the tail, the wing is 30 mm wide, measured straight across the fold. The keel is 0 mm deep at the nose and 57.9 mm at the tail; the wing's rear corner lies 45.0 mm from the fold (the probe `the_coin_in_the_rear_corner_lies_on_the_wing`).

**How to read it.** The sag is the height of E without the coin minus the height with it, averaged over the readings of one coin. Divide by the coin's mass: millimetres per gram. The two coins should give the same sag per gram within 10 %; if the 2-cent coin gives clearly more, the dart is not linear at this load. The model's values for exactly these places, rulers 2 mm from the folds (the place B of the new steps lies 45 mm further back, see [measurements.md](../flight/measurements.md#how-sharp-each-experiment-is)) (`the_sag_of_a_wing_under_a_coin` in `crates/paper-lab/src/bending/coin.rs`, mesh edge 4 mm):

| `κ` | Sag per gram | 1-cent coin | 2-cent coin | What it says |
|---|---|---|---|---|
| | above 1.35 mm/g | above 3.1 mm | above 4.1 mm | The real dart is softer than the model with the softest crease of the sources |
| 0.015 N (as built) | 1.23 mm/g | 2.8 mm | 3.8 mm | |
| 0.025 N | 0.98 mm/g | 2.3 mm | 3.0 mm | The best value of the sources |
| 0.045 N | 0.80 mm/g | 1.8 mm | 2.4 mm | The stiffest crease of the sources |
| | below 0.72 mm/g | below 1.7 mm | below 2.2 mm | The real dart is stiffer than any crease of the sources makes the model |

The coin sits on the wing: its centre lies 20.3 mm from the fold and 10.0 mm from the edge, E 30.3 mm from the fold; the probe asserts that the coin's rim lies on the paper and that E lies on the wing's edge. The 2-cent coin turns the wing by 7° at `κ` 0.015 N, where the linear model is still fair.

**How much the hold and the places change it.** `κ` 0.015 N, sag per gram at E:

| Change | Sag per gram | Against the FX4 hold |
|---|---|---|
| None (the FX4 hold) | 1.228 mm/g | |
| Rulers 1 mm / 3 mm / 5 mm from the folds | 1.220 / 1.254 / 1.300 | −0.7 % / +2.1 % / +5.9 % |
| Rulers 10 mm / 15 mm from the folds | 1.414 / 1.562 | +15 % / +27 % |
| Rulers only 25 mm wide | 1.228 | 0 |
| Two binder clips 30 mm wide, no rulers | 1.372 | +12 % |
| Line 3 mm nearer the nose / the tail | 1.157 / 1.301 | −5.8 % / +5.9 % |
| Coin 1 mm further in / out | 1.163 / 1.294 | −5.3 % / +5.4 % |
| Edge read 5 mm toward the nose of E, coin at C | 1.177 | −4.2 % |
| A coin on each wing | 1.226 per wing | −0.2 % |
| `D` × 0.8 / × 1.25 | 1.302 / 1.161 | +6.0 % / −5.5 % |
| Mesh edge 12 mm (the flight's mesh) / 8 / 6 / 4 / 3 mm | 1.528 / 1.376 / 1.299 / 1.228 / 1.234 | +24 % / +12 % / +5.8 % / 0 / +0.5 % |

The rulers sit 2 mm from the folds, not 10 mm as review R11 proposed: there a millimetre off moves the sag by 1.4 %, against 2 % at 10 mm, the sag depends a little more on `κ` and a little less on `D`, and the keel walls, whose give is a separate question, stay out of it (the FX4 steps measured them with the rulers moved to 10 mm). The place of the coin matters most: 5 % per millimetre; reading the edge beside E instead of at it, 0.8 % per millimetre. The table has converged: on a 3 mm mesh it changes by less than 1 % at every `κ` (review R11b found the same on 3 mm and 2.5 mm).

The flight flies a coarser mesh of 12 mm (`MESH_EDGE`), which is softer than the 4 mm mesh of the table: under the coin it sags 24 % more, in the glide the free dart turns its wings about 10 % further (5.0° against 4.5° on a 6 mm mesh), and its first mode is 12.9 Hz against 13.6 Hz on 8 mm and 14.3 Hz on 4 mm (R11b). So if the real dart matches a row of the table, the flights with that `κ` overstate the bending by about 10 % to 20 % and swing about 10 % slower. One factor on `κ` cannot remove this, because the coin and the glide load the mesh differently. FX4 tried the 8 mm mesh for the flight: `FlexModel::new` takes 0.28 to 0.33 s for the dart natively (0.18 to 0.23 s at 12 mm, both on a machine with a load of 27), inside the 0.5 s budget, but two checks of [D46](../flight/model.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) then fail: with 6 modes `heavy_nosed` (glued) loses more than 10 % of its largest part turn, and at 25 m/s one mode flies the dart 14 % shorter than eight. The flight stays at 12 mm until those are understood (see [open decisions](../flight/model.md#choices-of-the-build)). A second try on 2026-12-11 failed the same way and found the owner's hard throws 8 % to 11 % less bent on 8 and 6 mm ([D70](../flight/model.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)).

**What it can decide.** The sag goes with about `κ^−0.39` and `D^−0.26`: three times `κ` lowers it by 35 %. Its uncertainty, for the mean of the six readings of one coin on both wings:

| Source of error | With photos and the strip test | With a ruler read by eye, no strip test |
|---|---|---|
| Reading, ±0.2 mm (photo) or ±0.5 mm (eye) per height, on 3.0 mm | 4 % | 10 % |
| Coin placed within 1 mm, line marked within 1 mm | 4 % | 4 % |
| Edge read within 1 mm of E (the pin hole) | 1 % | 1 % |
| Rulers within 1 mm of their place | 1.5 % | 1.5 % |
| The hold: the model holds every keel point rigidly, real rulers hold by friction at three clips; two clips without rulers sag 12 % more, so we allow 3 % (our estimate) | 3 % | 3 % |
| `D` known within 10 % to 15 % (strip test) or 25 % (data sheets) | 4 % | 6.5 % |
| Total | 8 % | 13 % |
| The same as a factor on `κ` | 1.2 | 1.4 |

Neighbouring rows of the table differ by 20 % to 25 % in sag, about three times the total error with photos. With photos and the strip test the measurement picks one of the three rows, or says the dart lies outside them. With a ruler by eye it says too soft, about right or too stiff, and the neighbouring rows overlap. Neither separates `κ` from `D` without the strip test: the model with `κ` 0.025 N and 20 % softer paper sags 1.05 mm/g, close to `κ` 0.025 N with the paper as built (0.98 mm/g). What no measurement here covers: humidity changes `D` by several per cent, and how hard the creases were pressed changes `κ` and the rest angle; both vary from dart to dart.

**The strip test, worked out.** The new steps hang a whole sheet instead of a strip and read it with the heavy elastica ([measurements.md](../flight/measurements.md#the-papers-bending-stiffness)); the beam formula below is its small-drop limit. A strip held flat at one end sags under its own weight by `δ = w L⁴ / (8 D)`, the beam formula of a cantilever under an even load. `w` is the weight per area: 80 g/m² × 9.81 m/s² = 0.785 N/m², and `L` the length that sticks out. The model's paper (`StiffnessParams`, from data sheets):

| Strip | `D` of the model | `L` | Drop, beam formula | Slope at the end |
|---|---|---|---|---|
| Along the long side of the sheet (along the fibres, `D_MD`) | 3.7·10⁻⁴ N·m | 80 mm | 10.9 mm | 10° |
| Along the short side (across the fibres, `D_CD`) | 1.8·10⁻⁴ N·m | 60 mm | 7.1 mm | 9° |

Read backwards: `D = w L⁴ / (8 δ)`, with `w` scaled by the sheet's weight over 5.0 g. `L` enters to the fourth power, so 1 mm off in 60 mm is 7 % in `D`; measure it to the millimetre. Paper curls; the mean of both faces up cancels most of it. If the short-side strip droops less than the long-side strip, the fibres of this paper run along the short side; note it. The coin test depends mostly on `D_CD`: the wing bends about lines along its fold, which runs 11° from the long side. A strip of 25 mm hangs in the range where its width holds part of the sideways curl flat (Searle's parameter `b²/(R t)` about 50; above 1 a strip behaves more like a plate, [arXiv 2405.13790](https://arxiv.org/pdf/2405.13790), read in the search summary only). With the Poisson ratios of copy paper (0.38 and 0.13, [J. JSEM 2009](https://www.jstage.jst.go.jp/article/jjsem/9/Special_Issue/9_Special_Issue_s86/_pdf)) that makes it at most 5 % stiffer than the beam formula assumes; we neglect it.

**The sharpest measurement the model can justify.** Each candidate with the load that keeps the wing's turn near 7°, and the difference in millimetres between the rows of `κ` 0.015 / 0.025 N and 0.025 / 0.045 N, against a reading error of 0.5 mm by eye:

| Candidate | Load | Sag at `κ` 0.015 N | Difference between rows | Verdict |
|---|---|---|---|---|
| The FX4 steps, 2-cent coin | 3.06 g | 3.8 mm | 0.76 / 0.55 mm | The base |
| The FX4 steps, 1-cent coin | 2.30 g | 2.8 mm | 0.57 / 0.41 mm | Checks that the dart is linear |
| Coins stacked, 1-cent and 2-cent | 5.36 g | 6.6 mm | 1.3 / 1.0 mm | Turns the wing by 12°: beyond the linear model. Rejected |
| A longer lever: line 106 mm in front of the tail, 1-cent coin, edge 39 mm from the fold | 2.30 g | 6.2 mm | 1.1 / 0.8 mm | 1.45 times the difference, but at 9°, and the rows differ by 18 % instead of 20 %: the errors that scale with the sag grow alike |
| Line 34 mm in front of the tail, edge 54 mm from the fold | 2.30 g | 20 mm | | 21°. Rejected |
| A photo against millimetre paper | | | | Reading error 0.2 mm instead of 0.5 mm: the largest single gain |
| Both wings loaded at once | 2 × 3.06 g | 3.8 mm each | 0.76 / 0.55 mm | Same sag per wing, two readings per load, and no twist in the clamp |
| Rulers 10 mm from the folds against 2 mm: the give of the keel walls | 3.06 g | +0.57 mm | | The only hold that separates the keel walls from the crease and wing; an optional FX4 step |
| Right side up, the wing edges on two rulers, a weight hung on the keel | 2.30 g | 3.0 mm | 0.60 / 0.44 mm | No sharper, and harder to hang a weight on a keel |

So the sharpest of the FX4 candidates was the FX4 steps: rulers 2 mm from the folds, the 2-cent coin on both wings, photos read at the pin hole, the strip test. Its difference of 0.76 mm between neighbouring rows stands against a reading error of 0.12 mm for the mean of six photographed readings. The household steps of [D84](../flight/measurements.md#d84-the-coin-test-holds-the-keel-between-two-books-and-loads-two-places) give 1.5 mm between the rows at place B, with a hold whose keel walls are free for 25 mm.

**The crease alone, by hand.** With the coin of mass `m` at `r_coin` from the fold and the sag `s` read at `r_edge`, the wing turns by `θ = s / r_edge` under the moment `m g r_coin`. The fold's stiffness is `m g r_coin r_edge / s` in N·m per radian, and per metre of crease and per layer `κ ≈ m g r_coin r_edge / (s n L)`, with `n` = 4 layers and `L` = 0.303 m. This reads the whole give as crease, and as if the whole fold carried the coin, so it is only a rough lower bound. For the model's 1.23 mm/g it gives 0.004 N, a quarter of the model's 0.015 N. Use the table, not this formula.

**Overload.** If the rest angle of the wing folds or the sag changes by more than a fifth after a hard throw, the folds were overloaded in the throw. The sources report a drifting rest angle as the way paper folds give.

**A filmed throw.** The new steps film a throw from the side against two marks a known distance apart ([measurements.md](../flight/measurements.md#experiment-5-a-throw-filmed-from-the-side)). A film from behind in slow motion (240 frames per second) would add the angle between the wings in the first frames after the release: the model says the wings stand 8° higher than at rest at 10 m/s and 15° higher at 15 m/s; a typical hard throw of an adult is 10 to 15 m/s (our estimate).

### What was wrong in the version of FX3

Review R11 found seven faults in FX3's version of these steps, among them a coin and a reading point at the same mesh point and sags too large by a factor of two. FX4 corrected them; the list is in the [archive](flexible-plane-rounds-2026-12-10.md#what-was-wrong-in-the-version-of-fx3).
