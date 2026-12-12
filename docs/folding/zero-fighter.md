# Folding: the Zero Fighter, step by step

Takuo Toda's Zero Fighter flew 29.2 s in 2010, the time-aloft record ([records](../research/01-records.md#time-aloft)). Its twelve steps are published in Toda and Dewar, *Out of This World Paper Airplanes Kit* (Tuttle, 2018), with pictures and without numbers. This page says how the fold program folds it from an A5 sheet, which lengths are read from the pictures, what flight we expected of it and what the model flew, and how to fold it by hand on the fold screen. Written 2026-12-12.

- The program is `crates/paper-fold/tests/corpus/zero_fighter.ron`, a program of the fold program corpus: 29 steps, every line made by a tool of the fold screen. It is not in the gallery yet: the gallery preset, with its trim bends, is on the branch `zero-fighter-gallery` and waits there, because the renderer's mesh tests, the flight model's sideways and slider checks and the app's stored pictures fail with a ninth preset (see "Not merged" below).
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

## What the model flew

Measured 2026-12-12 on the branch `zero-fighter-gallery`, with the program as a preset and its trim bends (2° up, from the rear end of the wing fold to the front end of the fin's fold), after the expectation above was written; all from 1.8 m.

| Flight | Glide ratio | Speed | Sink | Time aloft | Distance |
|---|---|---|---|---|---|
| Trimmed glide (the handling values) | 3.86 | 4.07 m/s | 1.02 m/s | | |
| `paper-cli`, released in its glide (4.07 m/s, 14.5° down, nose 7.2° up) | 3.86 | | 1.03 m/s | 1.75 s | 6.94 m |
| `paper-cli`, a toss (5 m/s, 10° up) | | | | 1.99 s | 7.18 m, glided |
| `paper-cli`, a firm throw (9 m/s, 10° up) | | | | 3.74 s | 13.58 m, stalled once and recovered |
| Throw screen (test harness, with the bending paper), in its glide | 3.80 | | | 1.76 s | 6.85 m |
| Throw screen, a toss (5 m/s, 10° up) | | | | 2.05 s | 7.55 m, glided |
| Throw screen, a firm throw (9 m/s, 10° up) | | | | 3.78 s | 14.01 m, stalled once and recovered |

Every number lies inside the expectation; nothing contradicts it. The model calls the plane balanced (centre of mass at 39.3 % of the length, neutral point at 39.1 %), says it takes 2.9 to 5.9 m/s, and that a small error of the release dies down. Released 3° off at 10 and 15 m/s, faster than it takes, it lands 31 % and 19 % of its distance beside the line. Without the bend it glides at 6.3 m/s with a glide ratio of 3.00, which is outside the expectation: the up-bend is needed.

## Fold it by hand on the fold screen

The test `the_zero_fighter_folds_by_its_list_of_clicks` (`crates/paper-app/src/fold_stage/tests/zero_fighter.rs`) does items 3 to 18 through the screen and gets the corpus program's paper after each (2026-12-12). The test starts from a bare A5 sheet that it opens itself. **The screen refuses item 19**, the tuck of step 9.2: the list of moves offers a tuck only for the flaps that a plain fold on the line can move, and a plain valley fold there moves all flaps or none, so "Flaps" stays off, and a tuck of all flaps has nothing above it. The engine folds the step; the screen cannot yet. Items 20 to 27 are written from the program and not tried on the screen.

A measured point: press on an edge where no mark is. The card shows the distance from the mark where the yellow line starts, and the measure counts from the nearest mark on that edge, not from the corner of the paper. The numbers below are for the marks the screen shows at that moment.

With a mouse and a keyboard. The keys: 1 "Point to point", 2 "Edge to edge", 3 "Two points", 4 "Align"; V valley, M mountain, C crease; T opens "Other folds"; Enter folds the line that waits. "Other side" makes the other part of the paper move. After each step, compare the view with the step's picture in the book. The plane is mirror-symmetric, but every line is folded on its own: the pairs of the program are two steps each.

1. Open a bare A5 sheet. **Not possible yet on this branch**: the gallery offers a blank A4 sheet only. With the gallery preset (branch `zero-fighter-gallery`): open the page of "The Zero Fighter" and press "Fold it step by step"; a fold made there replaces the book's steps.
2. Switch "Mirror" off (the right end of the top row).
3. Centre line: press 3 and C, click the middle of the bottom edge and the middle of the top edge, press Enter.
4. Line 1, left: press 2 and V, drag the left half of the bottom edge onto the centre crease, press Enter.
5. Line 1, right: drag the right half of the bottom edge onto the centre crease, press Enter.
6. Middle of the sheet: press 1 and C, drag the middle of the top edge onto the nose point at the bottom, press Enter.
7. First halving mark: press 3 and C, click the middle of the left edge between the corner flap and the crease of step 6 (89.5 mm up), then the same point on the right edge, press Enter.
8. Line 2: press V, click the middle of the left edge between the corner flap and the crease of step 7 (81.75 mm up), then the same point on the right edge. The part below moves; press Enter. The nose point now points up.
9. Lines 3: press 2 and C, drag the left half of the bottom edge onto the centre crease, press Enter; drag the right half onto the centre crease, press Enter.
10. Lines 4: drag the left half of the bottom edge onto the left crease of line 3, press Enter; the right half onto the right crease of line 3, press Enter.
11. Line 5, left: press 4 and V. Click the end of the left line 3 on the left edge. Drag the lower left corner onto the left crease of line 4. If two lines show, take the one that lands the corner on the sheet. Press Enter.
12. Line 5, right: the same on the right side.
13. Refold lines 3: press 3, click the bottom middle point and the end of the left line 3 on the left edge, press Enter; then the bottom middle point and the end of the right line 3 on the right edge, press Enter.
14. Line 6: click the two points where the edges of the loose tip at the top meet the folded edges of the corner flaps of lines 5. Press "Flaps" and choose the tip alone, then press Enter: the tip folds down.
15. Step 7, fold in half away from you: press M, click the top end of the centre crease and the nose point at the bottom. If the left half moves, press "Other side": the right half goes behind. Press Enter.
16. Line 7: press C. Press on the keel (the right edge) near the nose where no mark is; the card shows a distance: type 12 (mm from the nose). Press on the slanted nose edge where no mark is and type 16.971 (12 mm × √2: the edge runs at 45°). Press Enter.
17. Line 8: press 3 (C is still on). Press on the nose edge halfway between the nose and line 7, between the two marks there, and type 8.485 (6 mm × √2, from the nose). Press on the tail edge (the top edge) about 10 mm from the keel and type 6. Press Enter. The middle of a folded edge is no mark, so "Align" cannot take it.
18. Step 9.1, the squash: press V. Click the end of line 7 on the keel. Press on the nose edge about 3 mm below the mark that lies 7.75 mm above line 7, and type 10.96 (7.75 mm × √2): the card counts from that mark, and the point lands on the end of line 7, which is no mark. Press T and choose "Squash". If yellow dots mark several places where the nose can open, choose the dot on the keel. Press Enter. The nose is now a small diamond on line 7; the list shows two steps.
19. Step 9.2: click the bottom corner and the top corner of the diamond. If the keel side moves, press "Other side". Press "Flaps" and choose the top flap alone, then press T and choose "Tuck". Press Enter. **Refused today:** "Flaps" stays off and "Tuck" says "No layers lie above this flap here." The engine folds the step.
20. Step 9.3: press M, click the left and the right corner of the diamond (the two ends of line 7). The half below moves; press Enter.
21. Line 10: press 4 and C. Click the top corner of the lock, then the crease of line 7 along the top of the lock. Press Enter.
22. Line 11: press 3. Click the end of line 10 on the tail edge (the top edge). Press on the keel near the tail where no mark is and type 12 (mm from the tail corner). Press Enter.
23. The rudder: click the same two points again, press T, choose "Inside reverse fold" and press Enter.
24. The upper wing: press V, click the two ends of the crease of line 10 (at the lock and at the tail). If the keel moves, press "Other side". Press "Flaps" and choose the top flap alone. Press Enter.
25. The lower wing: press M, click the same two points, "Other side" if the keel moves, press Enter.
26. The fins: click the trailing edge (the top edge) near the wing tip where no mark is and type 6 (mm from the tip corner); click the slanted leading edge near the tip and type 8.485 (6 mm × √2). The fin moves. Press "Flaps" and choose the top flap alone, press Enter. Then press M, draw the same line again and press Enter: the lower wing's fin goes behind.
27. Press "2 Shape". Open the two wing folds to 90° and the two fins to 90°. The gallery preset also bends the rear of each wing up by 2°, from the rear end of the wing fold to the front end of the fin's fold.

## Not merged

The gallery preset (branch `zero-fighter-gallery`, 2026-12-12) folds, shapes and flies as above, but with it 16 tests fail that iterate over every preset:

- `paper-render` mesh tests (six): a fold pressed flat opens, a fold lies 1 mm off, a face in the open is shaded as a fold, a stack reaches 5.6 mm past its test point, a followed mesh differs from one built afresh at step 27, and the keel's layers are not measured. The renderer has not met a squashed nose lock and a reversed rudder before.
- `paper-flight`: a clean throw drifts 1.85 mm sideways in half a second (the lock lies to one side); the wing sliders move the loads with a jump at 63° to 64°; three structure tests and `paper-cli` count eight presets; the generalisation page lacks the plane's row.
- `paper-app`: two stored pictures of the gallery and a shell test that looks for the ninth card's name below the window.

The counts, the row and the pictures are routine; the renderer's six and the flight model's two are open work in code this round did not own.

