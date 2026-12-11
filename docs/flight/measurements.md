# Flight: measurements on real paper

What the owner measured on a real classic dart and on a sheet of his paper, and what it says about the model's paper. The model's values are in [flexible-plane.md](flexible-plane.md) (the crease stiffness `κ` and the paper's bending stiffness `D`, section "D47"); the steps that page proposes for a sharper measurement are in its section "The owner's measurement".

Back to the [flight page](README.md) or the [documentation hub](../README.md).

## 2026-12-11: a first measurement by hand

The owner folded a classic dart from an A4 sheet of copy paper and measured without the mount of the written steps: the dart held in the hand, a ruler read by eye. The photos and three videos are in his Telegram Saved Messages (messages 307559 to 307571 of 2026-12-11); a copy for this work is in `target/owner-test/experiment/`, which is not in git.

### What was measured

| What | Reading |
|---|---|
| Weight of the folded dart on a kitchen scale that shows whole grams | 5 g |
| Dart held at the keel, keel straight down, wings at about 90° to the keel. First wing: the wing's corner at the tail, without a coin | 5.7 cm |
| The same with a 1-cent coin on that corner, its rim touching both edges ("it almost falls down") | 3 to 3.5 cm |
| Other wing, without a coin | 5.1 to 5.2 cm |
| Other wing, with the coin (the coin slid; the reading is an estimate) | about 3 cm |
| Other wing, bent up to more than 90° first, without a coin | 6.8 cm |
| The same with the coin (the coin stayed) | 4.8 to 5 cm |
| A whole sheet held flat on a table, half of its long side over the edge: drop of the free edge | 9.5 to 10 cm |
| The same with a quarter of the long side over the edge | about 1.5 cm |

The sheet of the hanging test had one fold to its middle, which lay on the table's edge. The first fold of the dart was a little off (marked in the photos).

The owner's words for the coin readings: "back upper corner is about five point seven centimeters away from the keel". We read this as the height of the wing's tail corner above the lower edge of the keel, for three reasons: the keel of this dart is about 58 mm deep at the tail, which is the reading with level wings; a wing bent upward reads more (6.8 cm); and the readings with the coin then give slopes at which a coin begins to slide. **This reading of his words is ours and is not confirmed by him yet.**

### The weight

A scale reading of 5 g means 4.5 to 5.5 g. An A4 sheet is one sixteenth of a square metre, so 80 g/m² paper weighs 5.0 g per sheet. The paper is ordinary 80 g/m² paper within what the scale can tell (72 to 88 g/m²). The owner's note "weight seems to be lower than 80 g" compared the sheet's weight with the weight of a square metre.

### The paper's bending stiffness

A sheet that is held level at a table's edge and hangs under its own weight is the heavy elastica: with `θ` the angle below the horizontal and `s` the length from the edge,

$$D\,\theta''(s) = -w\,(L - s)\cos\theta, \qquad \theta(0) = 0, \quad \theta'(L) = 0,$$

where `w` = 0.785 N/m² is the weight per area of 80 g/m² paper and `L` the overhang. The drop of the free edge is the integral of `sin θ`. For a small drop this is the beam formula `δ = w L⁴ / (8 D)` of the strip test; half a sheet hangs too far for it (the formula gives 129 mm where the full equation gives 89 mm). Solved numerically (a shooting method, script kept in `target/owner-test/elastica.py`):

| Overhang along the long side | Model, `D` 3.7·10⁻⁴ N·m | Model, `D` 1.8·10⁻⁴ N·m | Measured | `D` that fits |
|---|---|---|---|---|
| 74 mm (a quarter) | 8.0 mm | 16.0 mm | about 15 mm | 1.9·10⁻⁴ N·m (1.7 to 2.2 for 17 to 13 mm) |
| 148.5 mm (a half) | 89 mm | 115 mm | 95 to 100 mm | 3.0·10⁻⁴ N·m (2.9 to 3.2) |

Both readings bend the sheet along its long side, where the model uses its stiffer value, 3.7·10⁻⁴ N·m (taken from data sheets, never measured for this project). Both say the owner's paper is softer than that, but they disagree with each other by a factor of 1.6, more than their reading errors explain. Likely reasons: the overhang was not measured to the millimetre (it enters with the third to fourth power: 3 mm in 74 mm are 12 % to 17 %), the paper's own curl adds a fixed slope that counts most for the short overhang, and the sheet was held by a hand, not by a straight edge.

What it says: along the long side, this paper's `D` lies between 1.9 and 3.0·10⁻⁴ N·m, so the model's paper is too stiff in that direction by a factor of 1.2 to 1.9. It does not say whether the fibres of this sheet run along the short side (then the model's two values would only be swapped) or whether the paper is softer in both directions. A repeat in both directions decides it (below).

### The coin on the wing

With our reading of the numbers, and the wing 57 mm wide at the tail:

| Wing | Without the coin | With the 1-cent coin (2.30 g) | Drop of the corner | Turn of the wing |
|---|---|---|---|---|
| First | level | 27° below level (24° to 29°) | 22 to 27 mm | 27° |
| Other | 6° below level | 29° below level | about 21 mm | 23° |
| Other, bent up first | 10° above level | 9° below level | 18 to 20 mm | 19° |

So a 1-cent coin on the tail corner turns a wing of this dart by 19° to 27°. A coin of metal on paper begins to slide at about such a slope, which fits "it almost falls down" and "the coin slides".

The model has no number for exactly this case yet. The nearest one it has computed: the coin 34 mm in front of the tail, the keel clamped between rulers, `κ` 0.015 N as built: a drop of 20 mm and a turn of 21° (table "The sharpest measurement the model can justify"). The owner's coin lay further back and the dart was held by a hand, both of which make a wing turn more; his paper is softer than the model's, which does the same. So at first sight the dart is not softer than the model, and may be stiffer at the fold. A turn of 20° and more is beyond the range in which the model is linear, so this is a comparison of sizes, not a fit.

### What is still to do

1. The model's value for the owner's case: the coin on the tail corner, the keel held along its lower part, with `D` as measured.
2. The hanging test again, in both directions, with the overhang to the millimetre (steps given to the owner on 2026-12-11).
3. Simpler steps for the coin test, close to what the owner did by himself, with drawings; the steps of FX4 need two rulers, five clips and two stacks of books.
4. Data from other sources for `D` of 80 g/m² copy paper in N·m, and for how far a free dart's keel opens.

### What the photos and videos show besides

- Lying free on a table, the dart's keel stands open by a wide angle; pinched between two fingers it is closed. Both are the same dart.
- Held at the keel, the wings are not flat: they curve a little along their width.
- Video 1, let go without speed at about head height: the dart drops its nose and lands a short way ahead. Video 2, a gentle throw: it rolls from side to side at first, steadies itself and lands in the next room. Video 3, a faster throw: it flies straight out of the picture. The camera was held in the other hand, so no distance or time can be read from them.
