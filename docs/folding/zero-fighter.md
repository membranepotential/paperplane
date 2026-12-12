# Folding: the Zero Fighter, step by step

Takuo Toda's Zero Fighter flew 29.2 s in 2010, the time-aloft record ([records](../research/01-records.md#time-aloft)). Its twelve steps are published in Toda and Dewar, *Out of This World Paper Airplanes Kit* (Tuttle, 2018), with pictures and without numbers. This page says how the fold program folds it from an A5 sheet, which lengths are read from the pictures, and what flight we expect of it. Written 2026-12-12.

- The program is `crates/paper-fold/tests/corpus/zero_fighter.ron`: 29 steps, every line made by a tool of the fold screen.
- The test `the_zero_fighter_has_the_shape_of_the_books_pictures` (`crates/paper-fold/tests/corpus.rs`) folds it to the end and checks the shape that the book's last pictures show.
- What was read from the pictures, step by step, is in [research: books](../research/15-books.md#the-zero-fighter-the-fold-sequence).

Related: [the squash fold](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has) (D109), [tucks and reverse folds](tucks-and-reverse-folds.md) (D43 to D45, D110), [lines from two alignments](aligned-lines.md) (D108), the fold screen's tools ([D112](../interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments), [D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)).

## Terms

- **Line n**: the fold line that the book numbers n in its pictures.
- **Keel**: the centre fold after step 7, the lower edge of the plane in flight. **Nose**: the end of the keel at the bottom of the sheet.
- **Lock**: the small diamond of paper at the nose that steps 9.1 to 9.3 make.

## The lengths

On A5 (148 × 210 mm, portrait, nose at the bottom edge):

| Line | Where | From |
|---|---|---|
| 1 | each bottom corner onto the centre line | the book's words |
| 2 | 81.75 mm above the bottom edge: a quarter of the way from the corner flaps (74 mm) to the middle (105 mm) | the book's words; its brackets halve twice |
| 3, 4, 5 | 3: the bottom edge onto the centre line; 4: onto line 3; 5: through the end of line 3, the corner onto line 4 | the book's words |
| 6 | through the two places where the folded edges of lines 5 cross the edges of the loose tip, 139.97 mm up | the book's picture, which shows such places; agrees with the picture to 0.3 mm |
| 7 | 12 mm above the nose, at a right angle to the keel | **read from the picture**: brackets set it at half the length of the folded tip, 11.8 mm; about ±1 mm |
| 8 | through the middle of the nose edge below line 7, parallel to the keel (6 mm from it) | the tick in the picture, and the words of step 9.2 |
| 10 | line 8 over the whole plane: the keel is 6 mm deep | the picture of step 10; measured there: 6.5 to 6.9 mm |
| 11 | from the end of line 10 on the tail to the keel 12 mm below the tail | **read from the picture**: two brackets of the keel's depth; about ±2 mm |
| 12 | 6 mm from each wing tip edge, parallel to it | the book's words: "the same width as the fuselage" |

Step 9.2, "lift open the pockets while you fold the free flap over to the right on line 8", is our reading: a tuck of the top flap of the diamond along line 8. Without it the wings cannot be folded on line 10, because the lock then holds paper of both halves across that line. The book pinches the middle of the sheet and the halving marks of step 2; the program makes them as whole guide creases. The paper weight, 80 g/m², is our choice.

## The expected flight

Written 2026-12-12 before the plane was first flown in the model, so that the flights can contradict it.

**The plane.** 2.49 g (A5 of 80 g/m²), 116 mm long, 116 mm between the fins. The wings seen from above cover about 108 cm², so the wing loading is about 2.3 N/m² and the aspect ratio about 1.25: a wing like the Champ's, with less weight on it.

**The trim.** The book bends the rear edges of the wings up and gives no angle. We trim it by the rule of The Champ ([the trim of the presets](../flight/README.md#the-trim-of-the-presets)): a wedge bent up at the rear of both wings, and of the angles in steps of 2°, the one with the best glide ratio.

**What we expect, trimmed:**

| Quantity | Expected | Why |
|---|---|---|
| Balance | balanced, takes a range of speeds | the centre of mass lies at 39 % of the length from the nose (the corpus test) |
| Best glide ratio | 3.0 to 4.5 | the presets of the model reach 2.95 to 4.07 at any trim; this one has the Champ's aspect ratio and more fin |
| Glide speed | 3.0 to 5.0 m/s | wing loading 2.3 N/m² at a lift coefficient of 0.15 to 0.4 |
| Sink | 0.7 to 1.4 m/s | glide speed over glide ratio |
| Time aloft, a toss at the glide speed from 1.8 m | 1.3 to 3 s | 1.8 m over the sink, plus the time to settle into the glide |

**What counts as a contradiction:** no bend between 10° down and 20° up with which the plane is balanced and glides nose first from a toss; a best glide ratio below 2.5 or above 6; a sink below 0.5 m/s, which no paper plane reaches (`SLOWEST_SINK` in `crates/paper-flight/tests/corpus_flights.rs`). Toda's 29.2 s came from a hard throw high into a hall; the model cannot be thrown like a record plane ([D13 of the flight page, known limit 10](../flight/README.md#d13-validation-before-tuning)), so no flight here is compared with the record.

