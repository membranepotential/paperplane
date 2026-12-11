# Flight: the next model, first design of 2026-12-11

Written on 2026-12-11 on a branch and never merged as a current page; put here the same day. It is history: this design was written without a build, and its review found three of its parts not fit to build from (the sum along the chord of D95, the coupling of D98, the solver of D97). Nothing of D95 to D101 is built. The current design is [flight/next-model.md](../flight/next-model.md) (D103 to D107), which rests on runs in the real model.

Back to the [archive](README.md).

This page is the design of step 3 of [the plan from 2026-12-11](../ROADMAP.md#the-plan-from-2026-12-11): what the flight model becomes before slices 4a to 4f build it. It changes no code. Decisions D95 to D101 are made here.

**The outcome.** The air model keeps its vortex lattice and its two flow states, and one plate law per strip replaces five separate rules: the stall angle now also follows the sweep of the leading edge, short plates get their measured force after the stall, and the turning drag and the damping of bending come from one sum along the chord (D95). No added-mass force and no delayed stall is added: the computation shows that neither decides a flight mode (D96). Paper bends inside a part: the mesh of today is solved with exact angles once per plane, the bending patterns are taken about the shape the plane has in its glide, and a blank sheet counts as a plane that bends (D97). The air sees all bending, also along a chord, through the lattice's own answer to each bending pattern, computed once per plane and bounded by the stall (D98). A fold keeps one stiffness until the owner's second coin place says otherwise (D99). The paper's stiffness becomes three optional fields of `paper` in the fold program file (D100). A player sees a blank sheet that bows by centimetres and slides and swings instead of falling as a board, a dart that keeps its lift to about 40° and climbs less out of a throw at 20 m/s, and no change above 0.3 m for a dart thrown at 6 m/s. The flight costs about what it costs today, because no equation is solved in flight; building a plane's bending model takes about twice as long, once per plane. Of the nineteen targets nine fail today and four cannot be run; all are written as tests before the code (D101).

| Question of the roadmap | Answer | Decision |
|---|---|---|
| The air on a thin plate | One plate law per strip; the lattice, the blend, the friction and the added mass stay | [D95](#d95-one-plate-law-per-strip) |
| A sheet that falls as a real one | The stall delay of short plates decides in the model; it is measured and stays. Release errors and bending do the rest | [D96](#d96-no-added-mass-force-and-no-delayed-stall) |
| Gliding where measured plates bound | Not shown wrong: the model's border lies between the two paper flyers measured in air; the glide ratio differs by the Reynolds number | [D96](#gliding-where-measured-plates-bound) |
| Paper that bends inside a part | Exact mesh statics once, bending patterns about the glide shape | [D97](#d97-the-mesh-is-solved-with-exact-angles-and-the-modes-start-from-the-glide-shape) |
| How the bent shape feeds the air | The lattice's answer per bending pattern, bounded by the stall | [D98](#d98-the-air-sees-all-bending-through-the-lattices-answer-to-each-mode) |
| Folds | One stiffness, the rest angle from the shape, hysteresis as damping | [D99](#d99-a-fold-keeps-one-stiffness-until-place-b-is-measured) |
| The paper as data | `stiffness`, `grain`, `crease`, all optional | [D100](#d100-the-papers-stiffness-is-data-of-the-fold-program) |
| Targets and the browser | Nineteen tests before the code; the browser is measured before it is changed | [D101](#d101-the-targets-are-tests-before-the-code) |

## Terms

- **Strip**: one piece of a surface that the air model loads, as in [model.md](../flight/model.md). **Lattice**: the vortex lattice that gives the load of attached flow.
- **Attached share** `f`: the number between 0 and 1 that blends attached and separated flow on a strip (formula (21) of model.md).
- **Stall delay**: how far the middle of that blend lies above 14° on a short plate (table (24) of model.md, minus 5°).
- **Plate law** (new): the one function that gives a strip its attached share, its force after the stall and the place where that force acts.
- **Mode**: one bending pattern of the whole plane with its size as a number; flexible-plane.md calls the sizes shape coordinates.
- **Glide shape** (new): the shape the plane takes under its weight and the air load of its glide.
- **Planar copy** (new): a Python program written for this design that integrates the model's equations for a rectangle moving in a vertical plane, beside the equations of Li and others. It is not the flight model; it stands for it where no build was allowed.
- **`I*`**: the moment of inertia of a plate against that of the air around it, $I^* = 32\,I / (\pi \rho\, c^4)$ per unit span, with $I$ the plate's moment of inertia about its centre, $\rho$ the density of air and $c$ the chord. An A4 sheet of 80 g/m² has 0.19 along its long side and 0.26 along its short side.
- **`ℓ_CM`**: how far the centre of mass lies ahead of mid-chord, as a share of the chord.

What a source measured is marked "measured". What `paper-cli` or the planar copy computes is marked "model" or "planar copy". Everything else is this page's conclusion.

## How the answers were found

- `paper-cli` of the build on `main` flew every case named "model" below.
- The planar copy (`planar.py` and six scripts that call it) holds the strip formulas (9) and (13) to (31) of model.md with a switch for every term, its own vortex lattice of a rectangle, and the law of Li and others (2022, equations 4.7 to 4.15). It reproduces `paper-cli`:

| Case | `paper-cli` | Planar copy |
|---|---|---|
| A4 along 297 mm, level at 2 m/s from 14 m | 5.5 turns in 15.3 s, glide ratio 2.57 | 5.0 turns in 14.3 s, 2.43 |
| `weighted-plate`, 0 folds | 86 turns in 33.3 s, 2.34 | 83 turns in 32.3 s, 2.32 |
| `weighted-plate`, 6 folds | glides, 3.64 | glides, 3.63 |
| `weighted-plate`, 12 folds | glides, 4.68 | glides, 4.92 |

- The scripts are not in the repository. They lie in `target/design/scripts/` of the design round's worktree; the main session decides whether they move to `library/scripts/`.
- The sources were read first-hand where the design rests on them: Andersen, Pesavento and Wang (2005, both papers), Li and others (2022), Eloy and others (2008), the owner's [measurements](../flight/measurements.md).

One correction to [research 16](../research/16-flight-modes.md) came out of the copy. That page says our attached centre of pressure starts at a quarter of the chord where Li measured 0.30. A quarter holds for a plate without ends. The lattice of a rectangle puts it further forward (model):

| Aspect ratio | 0.71 (A4 long way) | 1 | 1.41 (A4 short way) | 3 (`weighted-plate`) | without ends |
|---|---|---|---|---|---|
| Lift slope per radian | 1.07 | 1.46 | 1.93 | 3.13 | 6.28 |
| Attached centre ahead of mid-chord | 0.35 | 0.33 | 0.30 | 0.27 | 0.25 |

Torres and Mueller measured 0.33 for a square at 0° ([research 14](../research/14-dart-aerodynamics.md)). The lattice has it.

## D95: One plate law per strip

**Decision.** A strip keeps two flow states, attached from the lattice and separated from a plate formula, and one plate law sets the attached share, the separated force and where it acts. Four rules of today go into it; six parts of the model stay as they are.

### What the plate law replaces

| Rule of today | In the plate law | Size of the change |
|---|---|---|
| Stall angle by aspect ratio only (table (24)) | The larger of the table's value and a value by the sweep of the sheet's leading edge | The wide dart reaches a lift coefficient of 1.07 near 29° today; measured are 1.36 at 37° (Ng) and 1.66 at 40° (Schlüter). Target: at least 1.25 between 33° and 40° |
| Force after the stall, (16) and (17) | The same formula times $1 + p \sin^2 2\alpha$ for aspect ratios below 1.6 | A square has a normal force coefficient of 0.88 to 0.93 at 40° to 45° today; measured 1.17 to 1.23 (Liu and Hsiao). With $p$ = 0.3 it is 1.14 to 1.21 |
| Turning drag (20) about mid-chord | Gone as a rule: the separated force is summed at three points along the chord, each with its own speed through the paper | At the centre of mass in mid-chord nothing changes. At `ℓ_CM` 0.24 the damping of pitch in separated flow rises by 1.6, to the form Li measured |
| "Strips do not pitch with the bending" ([D60](../flight/flexible-plane.md#d60-strips-do-not-pitch-with-the-bending)) in separated flow | The same three points take the speed and the slope of the bent paper | New: bending along a chord is damped by separated flow ([D98](#d98-the-air-sees-all-bending-through-the-lattices-answer-to-each-mode)) |
| Vortex lift of a side edge at mid-chord (15) | At 0.43 of the chord behind the edge the air comes from | The centre of a square at 10° to 20° lies 0.02 to 0.07 of the chord too far back today; this moves it forward by about 0.025 |

The formulas, for one strip:

$$\alpha_s = \max\big(\alpha_{AR},\ \alpha_\Lambda\big), \qquad \alpha_\Lambda = 32° + 0.6\,(\Lambda - 67°) \ \text{for}\ \Lambda \ge 45°, \ \text{at most}\ 37°$$

$\alpha_s$ is the angle up to which the strip's flow stays attached, $\alpha_{AR}$ the value of table (24) for the aspect ratio of the strip's sheet, and $\Lambda$ the sweep of that sheet's leading edge (0° for an edge across the flight). The table's values lie 4° to 9° below the angle of a rectangle's greatest lift, so $\alpha_\Lambda$ lies 5° below that of a swept edge: measured are the greatest lift at 37° for 67° of sweep (Ng) and lift still rising at 40° for 75° (Schlüter). The line through these two points is this page's choice; slice 4b fits it to both darts.

$$N_\text{sep} = \sum_{i=1}^{3} w_i \, \tfrac{1}{2} \rho\, A\; C_N(\alpha_i)\; |u_i|^2, \qquad C_N(\alpha) = \frac{C_{90} \sin\alpha}{0.56 + 0.44 \sin\alpha}\,\big(1 + p \sin^2 2\alpha\big)$$

$N_\text{sep}$ is the separated force along the paper normal, $A$ the strip's area, $\rho$ the density of air. The three points lie on the chord at the places of a Gauss rule, with weights $w_i$. $u_i$ is the velocity of the air against the paper at point $i$, with the plane's turning and the paper's bending counted, and $\alpha_i$ its angle to the paper. $C_{90}$ is the plate coefficient of formula (17). $p = 0.3 \cdot \min\big(1, \max(0, (1.6 - AR)/0.6)\big)$ raises the force of short plates near 45°. Each point's share of the force acts at that point, moved toward the edge the air comes from as formula (18) says. At 90° and pure turning the sum lies within 3 % of $\rho\, C_{90}\, c^4 w\, \omega |\omega| / 64$, the turning drag (20) of today, with $w$ the strip's width and $\omega$ its turning rate. So the rule (20) falls away, and a plate that turns about its middle hardly notices.

### What stays, and why one law cannot take it

| Part | Why it stays |
|---|---|
| The lattice for attached flow | A wing's ends lower its lift and move its centre forward (table above). A law for a plate without ends cannot know the outline. Li's law is such a law |
| The blend of two flow states (21) to (23) | The lattice has no stall. One number per strip joins the two |
| Rotational lift (19) with its share by aspect ratio | Li's own law has it as a separate term. With the full share the A4 sheet turns 6.5 times in place of 5.0 (planar copy): no mode changes |
| Friction (26) | It follows the Reynolds number, which is why the glide ratio of a paper plate is not Li's ([below](#gliding-where-measured-plates-bound)) |
| Added mass (28) to (30) | It is inertia, not a force law. Its share of 0.48 of the strip value for the A4 sheet flying along its long side is the value of a rectangle of that outline, not a defect |
| The six lattices (9) and the kink rule (27) | They say from where the air comes and what a bent sheet does; no plate law covers them |

### Li's law is not taken over as numbers

Li and others fitted their coefficients (lift 5.2 and 0.95, drag 0.1, 5.0 and 1.9, centre $0.3 - 3.5\alpha^2$) on plates 2.5 cm deep and 0.76 mm thick that nearly spanned a water tunnel, at Reynolds numbers of 2000 to 4000 (measured, their section 3). A paper plane has ends, a thickness of 0.2 % of its chord in place of 3 %, and flies at 10 000 to 100 000. What carries over is the form: the blend at 14° with a width of 6° (ours already), the centre of separated flow (ours already), the turning drag as a sum along the chord (new here).

The five differences of research 16, each switched alone in the planar copy on the A4 sheet (flying along 297 mm, released level at 2 m/s from 14 m; turns after the first second; today: 5.0 turns, tumbling):

| Switch | Result | Decides the mode |
|---|---|---|
| Turning drag with $C_{90}$ = 2.0, or in Li's form with 1.9 | 4.4 turns | no |
| Rotational lift with full share | 6.5 turns | no |
| Added mass of a plate without ends | half a turn, then a dive | unphysical for this outline |
| Force $m_{22}\,\omega\, v$ kept | 1.8 turns; dropped from rest it falls without swinging | see [D96](#d96-no-added-mass-force-and-no-delayed-stall) |
| Force and Munk's moment kept | 2.2 turns, irregular | see D96 |
| All three reductions for the ends off | 3.0 turns | no |
| Strips of the lattices for air from above laid along the chord | 5.6 turns | no |
| **Stall delay off (blend middle at 14° in place of 42°)** | **flutters: 14 reversals, no turn** | **yes** |

**Rejected.**

| Alternative | Why not |
|---|---|
| Li's law per strip in place of the lattice | No ends: the A4 sheet would have a lift slope of 5.2 in place of 1.07, the dart no vortex lift |
| A table of measured coefficients per outline | Measured outlines are rectangles, ellipses and two darts; a folded plane is none of them |
| A stall angle by sweep alone | Rectangles of aspect ratio 0.5 to 1 keep their lift to 34° to 44° without sweep (Torres and Mueller) |
| Keeping (20) and adding a correction for the centre of mass | Two rules for what one sum gives, and the bending would need a third |

## D96: No added-mass force and no delayed stall

**Decision.** The force $m_{22}\,\omega\, v$ and Munk's moment both stay out, as today. No memory of the flow state is added. The stall delay of short plates stays as measured. The blank sheet's target is a drop with a release error, and its look comes from bending.

### Which term decides

The blank A4 sheet flying along its long side has an aspect ratio of 0.71. Table (24) keeps its flow attached to 42°, because rectangles that short keep their lift to 37° and more in a tunnel (measured, Torres and Mueller). In the planar copy that delay alone decides:

| Middle of the blend | 14° | 19° | 24° | 29° | 34° | 42° (today) |
|---|---|---|---|---|---|---|
| A4 along 297 mm | flutters | flutters | tumbles, 13 turns in 24 s | tumbles, 7.5 | tumbles, 6.0 | tumbles, 5.0 |

The reason: while the sheet pitches up, attached lift acts 0.35 of the chord ahead of the middle and keeps acting to 42°, so the nose-up torque lasts through the pitch-up and carries the sheet over. With a stall at 14° to 19° the torque ends early and the sheet swings back.

Li's law itself, with the sheet's values and no change (planar copy): the sheet flutters along its long side (`I*` 0.19) and tumbles along its short side (`I*` 0.26). For plates without ends our model and Li's agree: both flutter up to `I*` 0.20 and tumble at 0.30, with an irregular band at 0.4 to 0.5. Measured borders: 0.2 to 0.3 (Smith 1971), 0.4 (Belmonte and others 1998), fluttering at 0.16 and tumbling at 0.29 (Andersen and others 2005), irregular motion from 0.12 to 0.35 for thin ellipses (a review of 2025, see [sources](#sources)). So for plates without ends the model is right today, and the A4 sheet lies inside the band where measured plates do either.

No measurement of a free rigid plate with an aspect ratio below 2 was found. Whether a rigid A4 board would tumble is open; the model's answer follows from a static measurement and the assumption that the air follows the motion without delay.

### What the sheet does in three dimensions

A sheet released by a hand is never exactly level. `paper-cli`, stiff paper:

| Release | Result (model) |
|---|---|
| Level at rest, from 2 m, no error | Falls flat in 2.1 s at 1.1 m/s, no swing |
| 0.3 m/s, banked 3°, yawed 3°, from 2 m | 3.05 s, slides 2.2 m to the side, two reversals, no turn |
| 2 m/s level, no error, from 14 m | 5.5 turns in a vertical plane, 33 m forward |
| 2 m/s, banked 5°, yawed 5°, from 14 m | 0.8 turns in 13 s, 17 reversals, lands 4 m ahead and 5 m to the side |

The steady tumbling exists only for a release without error. With an error the stiff sheet already slides and swings irregularly. What is still wrong for a player: without an error it falls like a board, with one it slides too far (2.2 m from 2 m of height), and it shows no bending.

### Why no added-mass force

Kirchhoff's equations for a body in ideal fluid have two terms beside the inertia: a force $-\omega \times P$ and a moment $-v \times P$ (Munk's moment), with $P$ the momentum of the air that moves with the body, $v$ the body's velocity and $\omega$ its turning rate. For a plate the force is $m_{22}\,\omega\, v_n$ along the chord, with $m_{22}$ the added mass for motion through the paper and $v_n$ the speed through the paper.

- **Energy.** Only the pair conserves energy in still, ideal air, for any common factor in front of both, because both come from the same momentum. The force alone does not. Li's law keeps the force alone: in the planar copy the energy of sheet and air then rises in single steps, by up to 0.9 mW for the A4 sheet (gravity feeds it 49 mW) and by up to 20 mW for a plate of 14 g with `I*` 1 (gravity: 83 mW). That is the growth our spin tests found.
- **Measurement.** Andersen and others measured the torque on falling plates one to two orders below the ideal value. With Munk's moment in full, Li's law makes a paper plate of `I*` 1.0 and 1.5 flutter (planar copy); the measured plate tumbles (Li, figure 1a).
- **No double count.** In attached flow the lift at the quarter chord already is Munk's moment for small angles: $L \cdot c/4 = \tfrac{\pi}{4} \rho\, U^2 c^2 \sin\alpha$ per unit span, the same as $\tfrac12 m_{22} U^2 \sin 2\alpha$, with $U$ the flight speed. The lattice has it.
- **Sharp edges.** A force along the chord needs suction at an edge. Measured forces on sharp plates are normal to the plate (Schlüter, Liu and Hsiao: drag equals lift times $\tan\alpha$).
- **No mode needs it.** The border between fluttering and tumbling of a plate without ends lies at 0.2 to 0.3 with and without the force, in Li's law and in ours.

So the formulation that conserves energy and shows the measured modes is the one of today: the air's inertia on the left side of the equations, neither quadratic term on the right. The test is the target "energy never rises in still air".

### Why no delayed stall

A real flow needs a few chords of travel to attach or separate. The planar copy got a memory for the attached share: it follows its static value after 2, 4 or 8 chords of travel. The A4 sheet still tumbles (3.9 turns in place of 5.0). The weighted plate still glides from 5 to 6 folds. Only a flow that separates within 1 chord and attaches after 12 makes the sheet irregular; no source supports 12 chords. A term that changes no mode and has no measured constant is not added.

### Gliding where measured plates bound

Research 16 holds two things against the model. Both compare paper in air with plates in water.

**The border.** Li's bounding band from 0.15 to 0.22 is measured in water at `I*` 0.2. For paper in air Li shows four flyers (figure 1): tumbling at `ℓ_CM` 0.08, bounding at 0.14, gliding at 0.24, diving at 0.31. The model on `weighted-plate`: rocking at 0.04 and 0.075, three turn-overs at 0.10, glides after stalls at 0.13 and 0.15, steady from 0.17, a dive from 0.28. The model's border of 0.17 lies between the two measured flyers. Li's own law with the paper plate's values glides from 0.15 on (planar copy). So the border in air is known only to lie between 0.14 and 0.24, and the model is not shown wrong. It is wrong at 0.08, where the measured flyer tumbles and the model rocks; Li's own law gives an irregular mix there.

**The glide ratio.** Without suction at the leading edge the best glide ratio of a flat plate is

$$G_\text{max} = \tfrac12 \sqrt{a / C_f}$$

with $a$ the lift slope per radian and $C_f$ the friction coefficient of both faces. Li's plates: $a$ = 5.2 and a drag of 0.1 at 0°, so 3.7; they measured 3.1 to 3.6. Our `weighted-plate`: $a$ = 3.13 by its aspect ratio of 3 and $C_f$ = 0.035 at a Reynolds number of 10 000, so 4.7. With Li's friction of 0.1 our plate gives 2.8 (planar copy: 2.76). The gap is the Reynolds number and the thickness, not a missing term. No measured glide ratio of a paper plate in air was found; real planes reach about 5.

**What is done.** Nothing in the force model. The handling report gets one more sentence: a plane whose balance lies inside the blend ("balances at 12°, 5° below its stall") is named as one that may rise and stall in turn, because the model's border there is uncertain by 0.05 of the chord. A target holds the four paper flyers.

**Rejected.**

| Alternative | Why not |
|---|---|
| Lower the stall delay of rectangles until the sheet flutters | It is measured, and the square plate's lift to 34° would fall with it |
| Keep $m_{22}\,\omega\, v$ as Li does | Gains energy; changes no border |
| Keep both terms with a factor of 0.05 | Conserves energy, but equals "neither" within the error of every measurement |
| A dynamic-stall state | Tested with 2 to 8 chords: no mode changes |
| Li's friction of 0.1 | Measured on thick plates at a tenth of our Reynolds number; the presets' glide ratios would fall to 2 |

## D97: The mesh is solved with exact angles, and the modes start from the glide shape

**Decision.** The discretisation stays the triangle mesh of [D47](../flight/flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane) with stretch springs and hinge springs, and the flight keeps at most 8 modes ([D46](../flight/flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)). Three things change. The mesh's energy is evaluated with exact angles and lengths, and a static solver finds large deflections. The modes are taken about the glide shape with the stiffness the mesh has there. A sheet without folds is a plane that bends like any other.

### Paper bends inside a part already; what is missing

The mesh covers the whole plane with points 12 mm apart, so its modes bend the paper of a part as well as its folds: 40 % of the energy of the dart's first mode is in paper. Three things hide this today:

- The air does not see bending along a chord (D60, D69). For a flat sheet nothing else exists, so "paper bends" changes little. D98 answers this.
- The report counts the turn of parts against fold lines. A sheet has none: "a part turned up to 0.0°".
- The display moves flat panels. A sheet is one panel.

### Why paper cannot be treated as stiff, in numbers

- A net load of 30 % of the sheet's weight bends a strip of 148 mm by 48 mm ($q L^4 / 8D$ with $q$ = 0.24 N/m², $L$ = 0.1485 m, $D$ = 3.0·10⁻⁴ N·m). A falling sheet has such loads, because the air presses more on its middle than its weight does.
- The first bending pattern of a free A4 sheet lies at 2.7 Hz in vacuum and near 1.8 Hz in air. The sheet swings and turns at 0.5 to 1 Hz. Bending and flight are not separate.
- A paper sheet held at its leading edge in a stream flutters from a speed of $U_c = U^* \sqrt{D/\sigma}\,/L$, with $\sigma$ the mass per area, $L$ the length and $U^*$ a number that Eloy and others measured as 7.4 for a square plate. For an A4 sheet that is about 2 m/s (an estimate: the sheet is heavier against the air than Eloy's plate). A blank sheet moves at 1 to 4 m/s.

So for a blank sheet the bending is as large as the flight, and a rule "no mode may grow" cannot hold for it. A folded plane is stiffer by its layers and folds: the dart's first mode lies at 13 Hz, and bending stays a correction.

### The three changes

**Exact statics.** The hinge energy of the mesh uses the real angle between two triangles and the real edge lengths. A modified Newton iteration finds the static shape under a load: it keeps the factor of the linear stiffness that `FlexModel::new` builds today and repeats the back-substitution 20 to 30 times. This gives what the linear mesh cannot:

- A sheet that hangs over a table's edge by 148 mm sags 95 to 100 mm (elastica), not 159 mm (linear).
- A wing that turns by 30° to 60° under the coin is computed, not corrected by a cosine ([measurements](../flight/measurements.md#the-coin-on-the-wing)).
- A part that curves across its width stiffens against bending along its length, as a tape measure does: bending it then stretches the paper, and the stretch springs resist. The measurement round names this as the likely reason why the real wing corner drops 22 to 27 mm under the coin where the linear mesh says 31 to 34 mm.

**Modes about the glide shape.** The static solver gives the plane's shape under its weight and its glide load. The stiffness is built anew there, once, and the modes come from it. A wing that the glide load has curved is then stiffer in every flight, without any cost in flight. A harder throw curves the wing more; the modes of the glide shape miss that further stiffening. Whether it matters is [experiment E4](#experiments-to-run): if the exact wing turn at 20 m/s lies within 15 % of the linear 20°, nothing more is built. If not, each of the first four modes gets one hardening number $\beta_k$ in its stiffness, $m_k \omega_k^2 (1 + \beta_k q_k^2)$, fitted from two static solves per mode, with $m_k$, $\omega_k$ and $q_k$ the mass, frequency and size of mode $k$.

**A sheet counts.** The report gives the largest bend as a height ("the sheet bowed by up to 34 mm") beside the largest part turn. The display draws the mesh's bent points for a part whose bend exceeds 1 mm (slice 4f).

### Orthotropic stiffness, cost, limits

- **Fibre direction.** As in D47: a hinge whose line makes the angle $\gamma$ with the fibres has $D(\gamma) = D_\text{grain} \sin^2\gamma + D_\text{cross} \cos^2\gamma$. The two values and the direction come from the paper's data (D100).
- **Cost once per plane.** Measured today: 0.19 s native for the dart, 0.65 to 0.75 s in WebAssembly, with one solve at 2.4 ms. Added (estimate from these parts): 20 to 30 solves and one more factor, 0.15 to 0.25 s native, about 0.7 s in the browser. The limit of 1.5 s in the browser is reached, so the browser builds the model off the frame (slice 4e).
- **Cost per step.** Unchanged: 8 numbers, no mesh in flight.
- **Large deflections in flight.** The modes are right to about 20° of slope against the glide shape and rough to 30°. Above 30° the report says so. The fold-up rule at 45° ([D49](../flight/flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches)) stays.
- **Built-in curl.** If the exact solver leaves the coin's drop above 28 mm ([E3](#experiments-to-run)), the real wing's curve is built in by folding, not caused by the load. Then a part needs a curl in the plane's shape; that is a change of the planes (step 5), not of this model.

**Rejected.**

| Alternative | Why not |
|---|---|
| The whole mesh in flight (450 points for a sheet) | Stretch springs force implicit steps; one step costs a solve of 1350 unknowns, 0.3 to 0.6 s per second of flight natively |
| A few modes per part, joined at folds | More numbers than 8 for a plane of ten parts, and the folds' coupling must be rebuilt; the modes of the whole mesh already contain it |
| Plate elements in place of hinge springs | Better on a coarse mesh, but the mesh is solved once, and its known offset of 10 % at 12 mm ([D70](../flight/flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)) is cheaper to remove with 8 mm |
| Modes about the flat, unloaded shape (today) | Misses the stiffening of curved parts, which the coin test points to |
| New modes for every throw | 0.3 s of waiting before each throw natively, 1 to 2 s in the browser |

## D98: The air sees all bending through the lattice's answer to each mode

**Decision.** [D60](../flight/flexible-plane.md#d60-strips-do-not-pitch-with-the-bending) and [D69](../flight/flexible-plane.md#d69-the-air-does-not-see-bending-inside-a-chord) end. For each mode the lattice is solved twice, once per plane: once for the slope the mode gives the paper at every panel, once for the speed it gives. In flight the attached load of bending is a weighted sum of these stored answers, and the separated load is the sum along the chord of D95. Each strip's load is blended by its attached share, so the stall bounds it. The renewal of the air load every fourth step ([D48](../flight/flexible-plane.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)) ends.

### Why FX4 failed

FX4 gave each strip the lift of a bent plate without ends, as if the air followed at once. A mode grew from 7 m/s. Three causes, the first two named in D69:

1. **No ends.** The lift slope of a plate without ends is 6.28 per radian. The dart's wing has an aspect ratio of 0.42 and a tenth of that. Scaled so, FX4's own number was 20.5 to 22 m/s.
2. **Camber loads like a sail.** A sheet bowed upward gets more lift in its middle, which bows it further. This is real: it is why a held sheet flutters at 2 m/s. It is too strong by cause 1.
3. **No bound.** The load grew in proportion to the bend, and the springs resist in proportion too, so above one speed the bend grows without end. Real paper stalls where it stands steeply to the air.

A fourth point is this page's: at 10 Hz, a chord of 0.2 m and 7 m/s the air cannot follow at once. The measure is the reduced frequency $k = \pi f c / U$ = 0.9, with $f$ the frequency; above about 0.2 the lift lags and the air's inertia counts as much as its lift.

### How the new coupling avoids it

| Means | What it does | Source of the physics |
|---|---|---|
| The lattice's own answer | The bending load has the ends, the sweep and the neighbours of the real outline; the tab's hinge moment and the camber's load come from the same matrix as the rigid plane's lift | The vortex lattice of model.md, section 5 |
| Added mass of the air per mode | As today (64 % of the dart's first mode): lowers every frequency and so the reduced frequency | [D46](../flight/flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) |
| Damping by attached flow | The stored answer to a mode's speed; negative work on every mode | Lattice |
| Damping by separated flow | The sum along the chord of D95: $\rho\, C_{90} |u|$ per area and speed | Plate law |
| Damping by the folds | [D99](#d99-a-fold-keeps-one-stiffness-until-place-b-is-measured) | Measured loss of a crease |
| The bound | A strip past its stall angle loses the attached bending load and gets the separated one, which grows no faster than the square of the speed | Plate law |
| Implicit steps | Not needed: no mode above 250 Hz is kept, and the step of 0.5 ms loses 0.1 % of a mode's energy per second at 57 Hz (measured in the build) | — |

A lag of the lift is not built at first. If [E6](#experiments-to-run) shows a mode growing below 15 m/s on the held dart, each mode gets one lag number (the lift of a mode's slope follows after 4 half-chords of travel, Jones's fit of Wagner's function; from memory, to be verified before use).

### What replaces "no mode grows below 30 m/s"

1. The hinge moment of a bent-up edge restores and lies within 30 % of the lattice's value for a rigid flap (as FX4 asked).
2. On the dart held at 5°, no mode grows below 15 m/s, the fastest ordinary throw.
3. Where a mode grows, its size stays bounded: the energy of bending never exceeds the work the air did, and the flight ends by the fold-up rule or goes on with the paper swinging.
4. A sheet of A4 held at its leading edge starts to flutter between 1 and 4 m/s (Eloy: about 2 m/s).

### What a player sees

| Plane | Today | After 4c (expected; none of it is computed yet) |
|---|---|---|
| Blank sheet, dropped level | Falls as a board in 2.1 s from 2 m; with a release error it slides 2.2 m to the side | Bows by centimetres as soon as it moves, rocks, slides less far; the report names the bend |
| Dart at 6 m/s | Lands at 6.7 m; wings turn by 4° | Within 0.3 m of it: the bent-up rear edges are pressed flat by 0.2°, the balance moves by less than 0.3° |
| Dart at 20 m/s | Climbs to 9.7 m, stalls, lands at 13.5 m; wings turn by 20° | Climbs less: the air now feels the rear edges pressed flat by 1.6°, and 1° of such bend moved the balance from 5.0° to 3.9° in the prototype. By how much is not known before the build |

**Rejected.**

| Alternative | Why not |
|---|---|
| Solve the lattice anew every step on the bent shape | 0.32 to 0.87 s per second of flight (measured, flexible-plane.md) |
| Slender-wing theory per station | Right for the dart's wing, wrong for a sheet flying along its short side and for wide planes |
| Keep D60 and add only the tabs | FX4's option (a): a mode grew from 8 m/s, for cause 1 |
| A limit on the bending load by a fixed factor | The stall is the physical limit and is there already |

## D99: A fold keeps one stiffness until place B is measured

**Decision.** In flight a fold has one stiffness, `κ` = 0.015 N, about its rest angle. The rest angle is the angle the plane is shaped to. The loss of a fold enters as damping. A second stiffness for closing is built only if the owner's coin at place B reads below 8.1 mm.

**One stiffness or two.** Lift opens the wing folds and spreads the keel; `κ` 0.015 N is a value for opening (Pradier and others, scaled to 80 g/m²). Closing was measured 3 to 5 times stiffer near 90° on perforated card of 300 g/m² (Grey and others); nobody measured a pressed fold in copy paper. The coin closes the wing fold, so the coin test reads the closing stiffness, and the glide needs the opening one. The owner's reading at the corner K cannot pick either: there the drop goes as $\kappa^{-0.14}$ ([measurements.md](../flight/measurements.md), "Opening and closing the fold").

If place B says closing is stiffer, the model gets it without new modes: the turn of each fold is a fixed sum of the mode sizes, and a spring that acts only while the fold is more closed than its rest angle adds its torque to the modes. Cost: one sum per fold and step. Until then a second number would be a guess that changes flights with negative lift only.

**Rest angle.** The model takes it from the fold program's shape, as today. A pressed fold let go opens to about 36° within seconds and creeps on (measured on printing paper, Farain and others), and the owner's dart lies with its keel wide open. Which angles the presets should have is a matter of the planes (step 5, after experiment 4 of [measurements.md](../flight/measurements.md), how far the keel stands open).

**Hysteresis.** A fold that is turned and turned back loses energy. Grey measured a gap of 0.053 N·m per metre of fold at 90° on card. As a dead band it would leave a plane's wings where the last gust put them, and the balance of the handling report would no longer be one shape. So it enters as damping: the modes' damping of 3 % stays for the paper, and a mode gets more in proportion to the share of its energy that lies in folds. The factor is fitted to one number, how fast a wing that was flicked stops swinging (a video, [for the owner](#for-the-owner-to-decide)); until then 3 % stays for all.

**Which measurement decides.** Place B of experiment 2 in [measurements.md](../flight/measurements.md) with `D` from the hanging sheet: above 9.4 mm one stiffness of 0.015 N; 8.1 to 9.4 mm one stiffness of 0.025 N; below 8.1 mm two stiffnesses, 0.015 N for opening and the value of the row for closing (the thresholds are those of D85 in measurements.md).

**Rejected.**

| Alternative | Why not |
|---|---|
| Two stiffnesses now, closing three times opening | The source is card, not paper; the owner's readings support no value |
| A stiffness that depends on the fold's angle (Pradier's two ranges) | The ranges differ by 1.7; the paper's `D` and the hold move the test more |
| Hysteresis as a dead band | No single balance shape; no measurement of its size for paper |
| A softer fold because "folds look too stiff" (rows 74, 75) | The real wing corner is stiffer than the model's, not softer |

## D100: The paper's stiffness is data of the fold program

**Decision.** `paper` in the fold program file gets three optional fields. A file without them reads and flies as today, bit for bit. A file is written without a field that has its default, so today's files stay as they are on disk.

```ron
paper: (
    size: (width: 0.21, height: 0.297),
    grammage: 80.0,
    thickness: 0.1,
    stiffness: (grain: 0.37, cross: 0.18),
    grain: LongSide,
    crease: 15.0,
),
```

| Field | Meaning | Unit | Range | Default (premium copy paper, 80 g/m²) | Economy copy paper, 80 g/m² | Thin origami paper, 60 g/m² |
|---|---|---|---|---|---|---|
| `grammage` (exists) | Mass per area | g/m² | as today | 80 | 80 | 60 |
| `thickness` (exists) | Thickness | mm | as today | 0.10 | 0.098 | 0.075 |
| `stiffness.grain` | Bending stiffness `D` when the fibres are bent | mN·m | 0.02 to 5 | 0.37 | 0.25 | 0.16 (estimate) |
| `stiffness.cross` | The same across the fibres; at most `grain` | mN·m | 0.01 to 5 | 0.18 | 0.12 | 0.08 (estimate) |
| `grain` | Which side of the sheet the fibres run along | `LongSide`, `ShortSide` | — | `LongSide` | `LongSide` | `LongSide` |
| `crease` | Stiffness `κ` of a pressed fold, per metre of fold and radian | mN | 1 to 100 | 15 | 15 | 8 (estimate) |

- The defaults are today's `StiffnessParams` (3.7·10⁻⁴ and 1.8·10⁻⁴ N·m, 0.015 N). They lie inside the range of named premium brands, 3.5 to 4.7 and 1.5 to 2.2 ([research 13](../research/13-paper-stiffness.md)).
- Economy: the lowest brand of research 13. The owner's sheet read about 1.9·10⁻⁴ along the long side, lower still.
- Origami paper: no measurement was found. The values scale the copy paper by the cube of the thickness for `D` and by its square for `κ`. They are marked as estimates in the file's comment.
- `mN·m` and `mN` keep the numbers readable, as `grammage` and `thickness` do.

**Derived by the flight, not stored:** the stretch stiffness of the mesh ($12 D / t^2$ per direction, with $t$ the thickness); the stiffness of every hinge by its angle to the fibres; the length $D / \kappa$ (25 mm for the default), below which a flap turns at its fold rather than bends; the frequencies of the modes; and, for the report of `paper-cli`, the sag of the paper over a table's edge at 74 mm, so that a player can compare his paper with the file.

**Types.** `Stiffness { grain, cross }` and `Crease` are checked newtypes like `Grammage`; `cross > grain` and values outside the ranges are a `PaperError` at reading. `StiffnessParams` is built from `&Paper` and loses its `Default`; `fold_limit` stays a constant of the model.

**Rejected.**

| Alternative | Why not |
|---|---|
| Young's modulus in place of `D` | A player can measure `D` with a ruler (experiment 1 of [measurements.md](../flight/measurements.md), the hanging sheet); the modulus needs the thickness to the third power |
| A named paper (`Premium`, `Economy`) | Three names cover no real sheet; the numbers can be measured |
| Damping and fold limit as fields | No caller would set them |
| New defaults from one brand (0.42 and 0.19) | Every bending flight would move by 12 % for a difference smaller than the mesh's known offset |

## D101: The targets are tests before the code

**Decision.** Slice 4t writes the nineteen targets as tests, each ignored with the name of the slice that must make it pass. A slice is done when its targets run without `ignore` and pass. The browser is measured before it is changed.

### Targets

"Today" is `paper-cli` of `main` on 2026-12-11 unless a source is named. "Not run" means the tool cannot set the case up without a build.

| Name | Set-up | Expected, with tolerance | Source | Slice | Today |
|---|---|---|---|---|---|
| `sheet_dropped_slides_and_swings` | Blank A4, 0.3 m/s, banked 3°, yawed 3°, from 2 m, bending | Lands after 1.8 to 3.5 s within 1.5 m of the point below the release; at most one turn-over; bows by 10 mm or more | The owner's remark (row 74); to be replaced by his ten drops | 4c | Fails: 2.2 m to the side, bend 0.0 |
| `sheet_dropped_level_does_not_stay_flat` | Blank A4 at rest, level, from 2 m, bending | Largest bend 5 mm or more before the floor | Load of a broadside plate against uniform weight | 4c | Fails: flat |
| `plates_without_ends_flutter_or_tumble` | Rectangle of aspect ratio 20, tilted 10°, dropped; `I*` 0.16 and 0.30 | 0.16 flutters (no turn-over in 20 s), 0.30 tumbles | Andersen and others 2005, table 1 | 4b | Not run; planar copy passes |
| `paper_plate_tumbles_unweighted` | `weighted-plate`, 0 folds, 2 m/s level, 14 m | Tumbles; glide ratio 1.4 to 2.6 | Li, figure 1a | 4b | Passes: 86 turns, 2.34 |
| `paper_plate_mode_map` | `weighted-plate`, folds for `ℓ_CM` 0.08, 0.14, 0.24, 0.31 | Turns over at 0.08; does not glide steadily at 0.14; glides at 0.24; dives at 0.31 | Li, figure 1b to 1e | 4b | Fails at 0.08 (rocks) and 0.14 (glides after two stalls); passes at 0.24 and 0.31 |
| `folded_sheet_glides` | A4, long edge folded over 11 and 12 times by 10 mm, 3 m/s level, 14 m | Glides without a stall; glide ratio 3 to 6 | The owner's test (research 16); no measured ratio | 4b | Passes: 5.4 and 5.3 |
| `dart_lift_to_40_degrees` | Ng's dart (area 0.023 m², sweep 67°) held | Lift coefficient 0.67 ± 0.07 at 15°, 0.89 ± 0.09 at 20°, greatest 1.25 or more between 33° and 40° | Ng; Schlüter (area 0.020 m², 1.62 ± 0.1 at 35°) | 4b | Fails (research 14): 0.57, 0.80, greatest 1.07 near 29° |
| `square_plate_lift` | Square held | 0.40, 0.62, 0.87, 1.19 at 10°, 15°, 20°, 30°, each ± 0.10; greatest at 32° to 38° | Liu and Hsiao; Torres and Mueller | 4b | Passes (model.md): 0.34, 0.55, 0.78, 1.17; 1.19 at 32° |
| `square_plate_force_after_stall` | Square held at 40° and 45° | Normal force coefficient 1.10 to 1.25 | Liu and Hsiao | 4b | Fails: 0.88 to 0.93 |
| `square_plate_centre` | Square held at 10°, 15°, 20° | Centre at 0.23, 0.27, 0.31 of the chord, each ± 0.03 | Torres and Mueller | 4b | Fails: 0.28, 0.32, 0.35 |
| `energy_never_rises_in_still_air` | The 264 corpus flights | The energy guard (33) acts in no step | D96 | 4b | Fails: acts in 4 flights (model.md) |
| `hanging_sheet_small` | Sheet over an edge by 74 mm, `D` 1.9·10⁻⁴ N·m | Sags 15.5 mm ± 3 % | Beam formula; the owner read about 15 mm | 4c | Not run with this `D`; the mesh's beam check passes within 2 % |
| `hanging_sheet_large` | The same by 148.5 mm, `D` 3.0·10⁻⁴ N·m | Sags as the elastica, 95 to 100 mm, ± 3 % | Heavy elastica (measurements.md) | 4c | Fails: linear, 159 mm |
| `coin_at_the_corner` | Classic dart, the owner's sheet, 1-cent coin at K, pinched keel | K drops 22 to 27 mm | The owner, 2026-12-11 | 4c | Fails: 31 to 34 mm (measurements.md) |
| `coin_at_place_b` | The same at place B, between books | Within 10 % of the owner's next reading | The owner's next round | 4d | Not measured yet; model 10.1 mm |
| `held_sheet_flutters` | A4 held at its leading edge in a stream | First growth of a mode between 1 and 4 m/s | Eloy and others 2008 | 4c | Not run |
| `dart_held_no_growth` | Classic dart held at 5° | No mode grows below 15 m/s; the hinge moment of a rear edge restores | D98 | 4c | Passes only because D60 hides the bend (no growth below 35.5 m/s) |
| `presets_still_fly` | Each preset, 6 and 10 m/s, 10° up, nose 5° above the path, stiff | Distance within 15 % of the table below, same class; balance angle within 1°, glide ratio at balance within 0.3 | Today's flights | 4b, again 4f | Passes by definition |
| `bending_flight_cost` | Classic dart, bending, one thread | At most 0.05 s per second of flight on top of stiff, native; at most 0.10 s in WebAssembly under Node | Today's measured cost | 4c | Passes: 0.035 to 0.046 and 0.074 to 0.090 |

The presets today (stiff, 10° up, nose 5° above the path, from 1.8 m):

| Preset | 6 m/s | 10 m/s | Balance, glide ratio there |
|---|---|---|---|
| `classic_dart` | 6.7 m, glide | 12.4 m, glide | 5.0°, 2.5 |
| `front_four` | 1.3 m, one stall | wall behind, one stall | 15.4°, 3.05 |
| `heavy_nosed` | 7.2 m, glide | 11.0 m, glide | 6.3°, 3.2 |
| `nakamura_lock` | 7.6 m, glide | 10.8 m, glide | 5.9°, 3.4 |
| `suzanne` | 6.8 m, glide | 13.6 m, glide | 5.2°, 3.1 |
| `the_basic` | 5.4 m, one stall | 4.2 m, dive | 13.2°, 3.0 |
| `the_champ` | 8.1 m, glide | 9.8 m, one stall | 6.3°, 4.2 |
| `the_stable` | 7.2 m, glide | 10.2 m, glide | 6.4°, 3.2 |

`front_four` and `the_basic` balance at 13° to 15°, inside the blend. The new stall rule and the moved vortex lift will move them most; they are the early sign for slice 4b.

### The browser

**Where the time goes is not known.** The flight model alone, as WebAssembly under Node, costs 0.08 s per second of flight stiff and 0.15 to 0.18 s bending (measured, flexible-plane.md). In Chromium a frame takes 19 to 22 ms stiff and 34 to 38 ms bending, which the interface page sums up as 0.6 s per second of flight against 0.2 s. A frame of 36 ms that keeps pace needs 6 ms of flight model by Node's numbers. So about 9 of the 15 ms that bending adds per frame are not the flight model as measured: drawing the bent plane, building its points, recording the shape, or WebAssembly running slower in a tab than under Node. Even the stiff frame is over 16.7 ms.

**What the design costs.** In flight the bending air of D98 is a sum of stored numbers: about 60 strips times 8 modes times 16 numbers per step, 60 million multiplications per second of flight, 0.02 to 0.05 s native (estimate). Today's renewal with solves every fourth step falls away. So the flight model gets no slower and likely faster. Once per plane the model takes about twice as long (D97).

**So slice 4e measures first.** It splits a bending frame in Chromium into flight model, `FlexModel::bent`, recording and drawing. A cheaper air model for bending is designed only if the flight model is more than half of the added 15 ms. The cheaper model would then be: the bending air renewed every second step, and 4 modes in place of 8 (4 modes carry 0.98 of the dart's bending work, flexible-plane.md).

## The slices

Order: 4t first. Then 4a, 4b and the measurement of 4e side by side. Then 4c, then 4d, then 4f. No two slices that run side by side share a file.

| Slice | What it changes | Owns | Done when | Risk and its early sign |
|---|---|---|---|---|
| **4t** Targets (Sonnet) | The nineteen tests, ignored, with helpers that hold a plate, drop a sheet and read a lift curve | `crates/paper-flight/tests/targets_air.rs`, `targets_bending.rs`, `targets_folds.rs`, `tests/common/targets.rs` | `cargo test -p paper-flight --test targets_air -- --ignored` runs and fails where the table says "fails" | A test that passes today by accident of its tolerance. Sign: it passes with `--ignored` |
| **4a** Paper as data (Opus) | D100 | `crates/paper-fold/src/paper.rs`, `crates/paper-flight/src/structure/input.rs`, `crates/paper-flight/src/sim/paper.rs`, the paper line of `paper-cli`, `docs/folding/README.md` | Every preset reads and writes byte for byte; `tools/check`; a file with economy values bends its dart more | A caller of `StiffnessParams::default()` left over. Sign: a flight that ignores the file's paper |
| **4b** Plate law (Fable) | D95, the report's sentence of D96, the ground-effect text of model.md | `crates/paper-flight/src/aero/`, `src/lattice/span.rs`, `src/polar.rs`, `src/handling/`, `tests/targets_air.rs`, `docs/flight/model.md` | The 4b rows of the table pass; `presets_still_fly` passes; `tools/check` | The presets that balance inside the blend move. Sign: `front_four` or `the_basic` change class in the first run; then the sweep rule is too wide or the vortex lift moved too far |
| **4c** Bending (Fable), in two parts: structure (D97), then air (D98) | Exact statics, modes about the glide shape, the lattice's answer per mode, the report's bend | `crates/paper-flight/src/flex/`, `tests/targets_bending.rs`, `tests/flex_*.rs`, `docs/flight/flexible-plane.md` | The 4c rows pass; the tables of flexible-plane.md are run again | A mode grows below 15 m/s. Sign: [E6](#experiments-to-run) on the held dart, before anything is wired into the flight. Second sign: `FlexModel::new` above 0.5 s native |
| **4d** Folds (Opus) | D99: damping by the folds' share; the one-sided spring if place B asks for it | `crates/paper-flight/src/flex/model.rs` and `motion.rs` after 4c, `tests/targets_folds.rs` | `coin_at_place_b` passes; a flicked wing stops as on the owner's video | No reading from the owner yet. Then 4d ships the damping only |
| **4e** Browser (Opus) | The measurement; building the bending model off the frame; what the measurement finds | `crates/paper-app/src/web.rs`, `frames.rs` and `probe/`; not the flight model | A bending frame in Chromium at most 25 ms, or the split that shows why not | The time lies in drawing. Sign: the split shows less than half in the flight model; then the fix belongs to `paper-render` and its owner |
| **4f** Throw screen (Opus) | Bending by default, the bent mesh drawn, the presets trimmed again | `crates/paper-app/src/throw_stage/` (`flight/`, `record.rs`, `hud.rs`, `settings.rs`), `crates/paper-fold/presets/`, the paper mesh of `paper-render` after the round "plane look" | `presets_still_fly` with bending; the owner's two recorded sessions replay | A preset that flew well stiff flies badly bending. Sign: more than two presets need more than 2° of new bend |

4c reads `aero/strip.rs` of 4b (the sum along the chord) and does not edit it. 4d edits files of 4c and therefore follows it. The interface rounds of step 2 own other files of `throw_stage/`; the session that starts 4f agrees the split with them.

## For the owner to decide

Decided on this page and not open: D95 to D101 as written. Three choices are the owner's.

**1. What a blank sheet should do.** The sources allow both fluttering and tumbling for a sheet of this weight and size, and no one measured a plate this short. The model's stiff sheet tumbles in a plane if released without error and slides and swings with one.

- (a) Keep the measured plate law, and let release errors and bending shape the sheet's fall. Risk: after 4c the sheet may still turn over more often than a real one.
- (b) Lower the stall delay of rectangles until the stiff sheet flutters. The sheet then flutters by construction; the square plate's measured lift to 34° is lost, and with it a target.
- Pick: (a). What decides it is ten drops: an A4 sheet let go level from 2 m, counted how often it turns over, timed, and the landing distance measured; the same for A5 and A6 (halved sheets are stiffer and should turn over more).

**2. Which paper the defaults are.** Row 115 says premium copy paper of 80 g/m².

- (a) Today's values, 0.37 and 0.18 mN·m: inside the range of premium brands; no flight changes.
- (b) One named brand, 0.42 and 0.19: stiffer by 12 %; every bending flight and its stored test values move.
- Pick: (a).

**3. A plane whose paper flutters in a hard throw.** After D98 a mode may grow above 15 m/s.

- (a) The flight goes on while no part turns past 45°, and the report says "the paper fluttered".
- (b) Growth of a mode ends the flight as "folded up".
- Pick: (a): real paper buzzes in a hard throw and flies on.

One measurement beside the next round of measurements.md would fit 4d: a video of a wing flicked with a finger, to count how many swings it makes before it rests.

## Experiments to run

These need a build. None was run for this page.

| | Change | Run | What each outcome means |
|---|---|---|---|
| E1 | In `lattice/span.rs` set the stall delay of the flat sheet to 0°, 5°, 10°, 20° | `paper-cli --plane flat-sheet --speed 2 --pitch 0 --height 14 --stiff` | Flutter up to a blend middle of about 20° and tumbling above confirms the planar copy in the real model. Anything else: the copy misses a term, and D96's argument must be checked again before 4b |
| E2 | Twenty drops of the stiff blank sheet with release errors drawn as [D25](../flight/README.md#d25-what-a-small-error-of-the-release-does) does | Count turn-overs, time and landing distance | The numbers to hold against the owner's ten drops. If the stiff model already matches, the sheet's target moves from 4c to 4b |
| E3 | Newton iteration with exact angles in `flex/probe/coin.rs` | The coin at K with the owner's sheet | 22 to 27 mm: the stiffening by geometry is the cause, D97 holds. Above 28 mm: the real wing's curve is built in; a curl of parts goes to step 5 |
| E4 | The same solver under the air load of 20 m/s | Wing turn against the linear 20° | Within 15 %: no hardening numbers. Outside: the $\beta_k$ of D97 are built |
| E5 | Timers around flight model, `FlexModel::bent`, recording and drawing | A bending flight of the dart in Chromium | Decides what 4e changes |
| E6 | The lattice's answer per mode in `flex/probe/chordwise.rs` and `coupling.rs`, not in the flight | Hinge moment of a rear edge; the speed at which a mode of the held dart grows | Restoring and no growth below 15 m/s: wire it into the flight. Growth below 15 m/s: add the lag of D98 first |

## What stays out

- A flow simulation in the app. The lattice and the plate law stay the air model.
- The wake behind a turning plate, beyond one lag number per mode if E6 asks for it. The vortices a falling sheet sheds, which make a real fall irregular, are not modelled; release errors stand in for them.
- Bends above 30°, crumpling, and layers that touch or part.
- Creep of folds over minutes, and humidity.
- The stiffening of a part by a curl that folding left in it, until E3 says it is needed.
- Li's coefficients as numbers, a second fold stiffness and a dead band of folds (D95, D99).

**What a reference flow simulation would be needed for (request 67).** Four questions that no source and no part of the model can answer, each a run outside the app:

1. The force and torque on a plate of aspect ratio 0.7 that pitches from 0° to 90° at the rate of a falling sheet. This decides whether a stiff A4 board tumbles, and so choice 1.
2. The load on a bent wing of low aspect ratio that swings at a reduced frequency of 0.3 to 1. This checks D98 where the air cannot follow at once.
3. The border between bounding and gliding of a paper plate in air at a Reynolds number of 10 000, which Li's four flyers bracket only between 0.14 and 0.24.
4. Where the vortex lift of a side edge acts, and the stall of a folded dart with its keel open.

A two-dimensional solver answers none of them: all four depend on the ends.

## What stays open

- Whether a real A4 sheet turns over when dropped, and how often (choice 1).
- Whether the exact solver brings the coin's drop to the owner's reading (E3).
- By how much the dart climbs less at 20 m/s (after 4c).
- The closing stiffness of a fold in copy paper (place B).
- Belmonte's border as `I*` 0.4 is quoted from Andersen and others; the definition of his Froude number was not read first-hand.
- The added-mass factors of rectangles (0.58 for a square, 0.76 for 2:1) are still unverified; the scan of Gracey's report in the library did not yield its table.
- Jones's fit of Wagner's function (D98) is from memory.

Sources wanted that are not in `library/`:

- "Influence of aspect ratio on tumbling plates", Journal of Fluid Mechanics (plates of aspect ratio 2 to 10, found by search, not read).
- The review arXiv 2503.22606 on falling plates and ellipses (its numbers are quoted from the search result only).
- Tam, Bush, Robitaille and Kudrolli, "Tumbling dynamics of flexible wings", Physical Review Letters 2010 (the citation is from memory): the only study known to us of falling paper that bends.
- A measured bending stiffness of origami paper, and a measured closing stiffness of a pressed fold in copy paper.
- The loss factor of paper in bending.

In the library but not read in this round: Lamar, NASA TR R-428, for where the vortex lift of a side edge acts; slice 4b reads it before it moves that force.

## Sources

- Li, Goodwill, Wang, Ristroph: "Centre of mass location, flight modes, stability and dynamic modelling of gliders", Journal of Fluid Mechanics 937, A6 (2022), <https://doi.org/10.1017/jfm.2022.89>. In `library/papers/`. Read: sections 2 to 6, figure 1.
- Andersen, Pesavento, Wang: "Unsteady aerodynamics of fluttering and tumbling plates", Journal of Fluid Mechanics 541, 65 to 90 (2005), <https://dragonfly.tam.cornell.edu/publications/2005_JFM_Andersen_Pesavento_Wang_a.pdf>; and "Analysis of transitions between fluttering, tumbling and steady descent of falling cards", the same volume, 91 to 104, <https://doi.org/10.1017/S0022112005005847>. In `library/web/aerodynamics/`.
- Belmonte, Eisenberg, Moses: "From flutter to tumble: inertial drag and Froude similarity in falling paper", Physical Review Letters 81, 345 (1998), <https://doi.org/10.1103/PhysRevLett.81.345>. Abstract only.
- Eloy, Lagrange, Souilliez, Schouveiler: "Aeroelastic instability of cantilevered flexible plates in uniform flow" (2008), <https://arxiv.org/abs/0804.0774>. In `library/web/aerodynamics/`.
- A review of falling plates and ellipses (2025), <https://arxiv.org/abs/2503.22606>, and "Influence of aspect ratio on tumbling plates", <https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/influence-of-aspect-ratio-on-tumbling-plates/2E2591EE1BFB00E2591A246FBDE04D6F>. Search results only.
- The research pages [13](../research/13-paper-stiffness.md), [14](../research/14-dart-aerodynamics.md) and [16](../research/16-flight-modes.md) for Schlüter, Ng, Liu and Hsiao, Torres and Mueller, Pradier, Grey and Farain.
- The pages [model.md](../flight/model.md), [flexible-plane.md](../flight/flexible-plane.md) and [measurements.md](../flight/measurements.md) for every number of the model as it is.
