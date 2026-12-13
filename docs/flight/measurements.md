# Flight: measurements on real paper

This page holds two things. First, the steps for the next round of measurements on a real classic dart and its paper, with drawings and a form to fill in. Second, the record of each round with its evaluation. The model's values are in [flexible-plane.md](flexible-plane.md): the crease stiffness `κ` and the paper's bending stiffness `D` are explained in [D47](flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane), the sources for both in [research 13](../research/13-paper-stiffness.md).

Back to the [flight page](README.md) or the [documentation hub](../README.md).

Terms used on this page:

- **`D`**: how stiff the paper is against bending, per unit width, in N·m. Paper is stiffer along its fibres than across them.
- **`κ`** ("kappa"): how stiff a pressed fold (a crease) is, in N: the torque per radian of turn per metre of fold.
- **Along the long side**: the sheet bends so that its 297 mm side curves; the line of the bend runs parallel to the 210 mm side ([drawing d](#experiment-1-the-hanging-sheet)).
- **Wing fold**: the fold between a wing and its keel wall. **Keel**: the two walls that hang below the wings. **Rear corner K**: the corner of a wing at the tail, where the trailing edge meets the outer edge.

## The paper of the program and the owner's paper

On 2026-12-11 the owner decided that the program assumes a premium paper, as used for origami. His own sheets are, in his words, "likely a fairly cheap economy paper for printing". What follows: the model keeps its `D` of 3.7·10⁻⁴ N·m along the fibres and 1.8·10⁻⁴ N·m across them, which lie in the middle of named brands (3.5 to 4.7 and 1.5 to 2.2·10⁻⁴ N·m, [research 13](../research/13-paper-stiffness.md)); a data sheet's value holds to about ±10 % between laboratories (Fellers 1997, same page). His sheet's `D` serves only to judge the fold stiffness `κ` apart from the paper. In the record below, "the program's paper" means the model's values and "his sheet" means what he measured. The steps ask for the paper's brand, and for a premium sheet too if he has one: that is the paper the program should match.

## Steps for the next round

Seven experiments, most useful first. Each says how long it takes and what it decides. You can do them alone, with two hands; nothing has to be held while you read a number. Do them in this order; 1 and 2 matter most. 6 and 7 are short and can be done on another day. All numbers go into [the form](#the-form) at the end.

### What you need

- The paper you fold with: four fresh sheets from one pack, never folded or rolled. If you have a premium paper (origami or a named brand), two sheets of it too.
- A 1-cent coin: 2.30 g, 16.25 mm across ([ECB](https://www.ecb.europa.eu/euro/coins/common)). Clean and flat.
- A ruler of 30 cm with millimetres.
- A pencil, and the corner of a spare sheet as a set square.
- Two hardcover books of the same size, at least 18 cm from spine to front edge and 2 to 3 cm thick (cookbooks or atlases), and a rubber band that holds them together. A third, heavy book.
- A table with a straight edge.
- The phone, and something to stand it on (a stack of books, a glass). Its self-timer.
- For experiments 5 and 6: a tape measure and three pieces of masking tape.
- For experiment 6: scissors, and a fourth sheet of your folding paper. A stand for the phone at about 1 m height, 2 to 3 m from where you drop.
- For experiment 7: the dart and the two books of experiment 2.

Before you start, note the paper's brand and grade (on the pack), the room's temperature if you know it, and the time.

**Reading a ruler.** Most rulers start their scale a few millimetres from the end. So always read both ends of what you measure on the scale and subtract; never read from the ruler's end. Read with your eye at the height of the point. A photo of the point against the scale, taken straight on from 20 to 30 cm, reads to about 0.3 mm; your eye reads to about 1 mm.

### Experiment 1: the hanging sheet

*15 minutes. Decides the paper's `D` in both directions, and which way its fibres run.*

![The hanging sheet from the side](img/hanging-sheet.svg)

![Which direction of the sheet is along the long side](img/sheet-directions.svg)

Prepare the sheet:

1. Take a fresh sheet. Do not fold, roll or crease it.
2. Write a small **1** in one corner of one face. This is face 1.
3. Near one short edge, mark two short ticks in the margin: 74 mm and 100 mm from that edge, on both long sides of the sheet. These are the lines of direction A.
4. Near one long edge, mark ticks 74 mm and 100 mm from that edge, on both short sides. These are the lines of direction B.

Measure direction A, face 1 up:

5. Lay the sheet on the table, face 1 up, its short edge over the table's edge, the 74 mm ticks exactly on the table's edge. You see: 74 mm of the sheet stick out.
6. Lay the heavy book on the sheet, its edge exactly on the table's edge, across the whole width of the sheet. You see: the part beyond the edge hangs down a little, about the same across its width.
7. Hold the ruler upright against the table's edge, at the middle of the overhang.
8. Read the table top on the scale. Note it.
9. Read the middle of the sheet's free edge on the scale, your eye at its height. Note it.
10. Optional: take a photo of the free edge against the scale, the phone at the edge's height.
11. Lift the book, slide the sheet out to the 100 mm ticks, and do steps 6 to 10 again.

Then the other three cases:

12. Turn the sheet over, face 1 down, and do steps 5 to 11.
13. Turn the sheet by a quarter turn, so that a long edge sticks out (direction B), face 1 up, and do steps 5 to 11 with the ticks of direction B.
14. Turn it over, face 1 down, and do steps 5 to 11 again.
15. If you have a premium paper, do steps 1 to 14 with a sheet of it.

What you should see: one direction droops clearly more than the other. That is the direction across the fibres. With the program's paper (`D` 3.7·10⁻⁴ N·m along the fibres, 1.8·10⁻⁴ N·m across them), 74 mm droop about 7.5 mm along the fibres and 15 mm across them; 100 mm droop about 23.5 mm and 42 mm.

Where these numbers come from: the mesh solved with exact angles ([D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)), a whole sheet of one stiffness per direction, on meshes of 8 to 3 mm: 7.3 to 7.7 mm and 14.7 to 15.0 mm at 74 mm, 23.2 to 24.0 mm and 41.2 to 42.4 mm at 100 mm (the probe `the_programs_sheet_hanging_in_both_directions`). The heavy elastica with the same `D`, which describes a narrow strip, gives 7.9 and 15.7 mm, 25.2 and 45.2 mm. A whole sheet bends as a plate and droops less: 11 % less in the mesh, whose plate is 12.5 % stiffer than its strip, and about 5 % less for real paper ([the record](#the-papers-bending-stiffness)). So a real sheet of the program's paper should land between the two sets of numbers.

Why both faces: paper curls a little, and the mean of both faces cancels most of the curl. Why 100 mm too: a larger drop reads more sharply, and the two overhangs together show whether the root of the sheet turned under the book.

### Experiment 2: the coin on the wing

*30 minutes. Place B, together with experiment 1, picks the fold stiffness `κ`. Place A is what you did on 2026-12-11; it tests how stiff the wing's paper is near the tail.*

![Where the coin lies on the wing](img/coin-places.svg)

![The hold, and what is measured from where to where](img/book-hold.svg)

Fold and mark the dart:

1. Fold a classic dart from a fresh sheet of the same pack, as you did before. Press each fold once with a fingernail.
2. Open the wings to about level, at a right angle to the keel walls.
3. On the left wing (left as seen from behind the tail), measure 106 mm along the wing fold from its rear end toward the nose. Mark the fold there.
4. From that mark, draw a line straight across the wing to its outer edge, the corner of the spare sheet held against the fold as a set square. Mark **E** where the line meets the edge. You see: E lies about 39 mm from the fold.
5. On that line, mark **C** 10 mm in from E.
6. The right wing needs no mark: its place is the rear corner **K**.

Hold the dart:

7. Stand the two books upright on the table, covers facing each other, 1 cm apart, their front edges in line.
8. Hold the dart keel down above the gap, its tail in line with the books' back edges, and lower the keel into the gap.
9. Push the books together and put the rubber band around both. You see: the books hold the keel; you can let go.
10. Measure the height of the wing folds above the books' tops at the tail. Move the dart up or down until it is 25 mm. Note it.
11. Measure the same at the books' front edges. If it differs from the tail by more than 2 mm, tilt the dart until both are 25 mm. Note it. You see: the wings are level and touch nothing.

Measure place A, the rear corner of the right wing:

12. Stand the ruler on the table beside K, scale toward you, 1 to 2 mm from the corner. It must not touch the wing.
13. Set the phone on its stand behind the tail, 20 to 30 cm away, at the height of K, looking at K and the scale. Leave it there for all readings of this place.
14. Take a photo with the self-timer. Read K on the scale and note it: h₀.
15. Lay the coin into the corner K: its rim touches the trailing edge and the outer edge, as drawing a shows. Let go gently.
16. Wait 10 seconds. Take a photo. Read K and note it: h₁. If the coin slid, note where it stopped.
17. Take the coin off. Wait 10 seconds. Take a photo. Read K and note it as the next h₀.
18. Do steps 15 to 17 two more times, three in all.

Measure place B, the point E of the left wing:

19. Move the ruler beside E, 1 to 2 mm outside the edge, and the phone to the height of E.
20. Do steps 14 to 18 with the coin centred on C, reading E.

What you should see: at K the corner drops about 25 to 30 mm and the wing turns by about 30°. At E the edge drops about 6 to 11 mm.

Where these numbers come from: the mesh solved with exact angles ([D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)), the dart between two books as in the steps, `κ` 0.015 N, on meshes of 12, 8, 6 and 4 mm (the probes `the_coin_on_the_wing_by_mesh_paper_hold_and_stretch` and `the_predictions_for_the_coin_between_two_books`):

| Paper | `D` along / across the fibres | Drop of K (place A) | Drop of E (place B) |
|---|---|---|---|
| The program's paper | 3.7 / 1.8·10⁻⁴ N·m | 27.7 / 25.5 / 27.2 / 26.4 mm | 8.5 / 8.2 / 9.3 / 8.4 mm |
| Your sheet by its quarter reading | 1.9 / 1.8·10⁻⁴ N·m | 29.9 (in parts) / 27.7 / 29.8 / 28.6 mm | 9.0 / 8.7 / 10.1 / 9.0 mm |
| Your sheet by its half reading | 3.0 / 1.8·10⁻⁴ N·m | 28.5 / 26.3 / 28.2 / 27.2 mm | 8.6 / 8.4 / 9.5 / 8.6 mm |

The table uses the program's stretch stiffness of the paper, which is a measurement of another paper. Plate theory gives your sheet 0.55 times that from its own bending ([D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)); with it place B lies 0.5 to 0.7 mm higher (your sheet by its quarter reading: 9.5 / 9.2 / 10.8 / 9.5 mm) and place A about 1 mm higher. "In parts" marks a case in which the solver found a balance only with the coin put on in 50 parts.

So place B is predicted at **8.4 to 10.8 mm for your sheet** and 8.2 to 9.9 mm for the program's paper, if the fold is as stiff as the model's. The range has two parts. The mesh: the same case moves by up to 1.4 mm from one mesh to the next, most likely because the books' tops fall between mesh points (the mesh with small angles moves the same way). And the stretch stiffness, 0.5 to 0.7 mm. The range was 8.4 to 10.1 mm before review R23 added the stretch stiffness on 2026-12-12; no reading of place B existed then. A fold three to five times as stiff lowers B to 6.6 and 6.1 mm (program's paper, 4 mm mesh; see [how sharp each experiment is](#how-sharp-each-experiment-is)). This prediction was written down before the measurement and is not adjusted after it.

Why books and not a hand: the model says a pinch by hand moves the result by at most 5 % against the books, so a hand would do, but books leave both hands free for the ruler, the coin and the phone, and their height can be measured and computed. Why 25 mm: a wing that turns by 35° then clears a book of 3 cm. Why two places: K bends mostly the paper of the wing, E bends the fold too (see [how sharp each experiment is](#how-sharp-each-experiment-is)).

The coin closes the fold: it pushes the wing down toward the keel wall, so the angle between wing and wall gets smaller. In a glide, lift does the opposite and opens the fold. A fold may resist closing more than opening (see [opening and closing](#opening-and-closing-the-fold)), so place B measures the fold's stiffness for closing, not the one the flight uses.

### Experiment 3: the coin's friction

*5 minutes. Decides why the coin stayed on a wing that turned by about 30°.*

![The tilt test for the coin's friction](img/tilt-test.svg)

1. Close the heavy book and lay it flat on the table.
2. Lay a sheet of the same paper flat on its cover.
3. Lay the coin flat in the middle of the sheet.
4. Hold the sheet's far edge with one finger, so that the sheet cannot slide, and raise that end of the book slowly. You see: the coin stays, then starts to slide at once.
5. Stop raising the moment it starts to slide, and hold the book there.
6. Read the height H of the raised end of the cover above the table, with the ruler standing on the table. Note it.
7. Do steps 3 to 6 five times, the coin's other face down for the last two.
8. Measure the length B of the cover from the end on the table to the raised end. Note it.

The angle at which the coin slides is `arcsin(H / B)`. The sources found for research give a static friction of 0.20 to 0.29 for a coin on paper, a slide at 11° to 16°.

### Experiment 4: how far the keel stands open

*5 minutes of work, spread over one hour. Decides the rest angle of the folds, which the program's presets need, and how it changes with time.*

![How far the keel stands open](img/keel-opening.svg)

1. Fold a new classic dart from a fresh sheet. Press each fold firmly with a fingernail, once. Note the time.
2. Lay the dart on the table, keel down, and let go. Do not touch it again until step 6.
3. Right away: measure the gap G between the two wing folds at the tail, the ruler held level just above the tail. Note it.
4. Set the phone on the table 30 cm behind the tail, looking straight at it, and take a photo.
5. Do steps 3 and 4 again after 1 minute, after 10 minutes and after 1 hour.
6. Pinch the keel shut between two fingers and take one more photo from behind.

From the photos, the angle between the keel walls and the angle between each wing and its keel wall can be read later. A study of pressed folds in printing paper found that a fold cannot be pressed below about 36° open and opens further with the logarithm of time (Farain, arXiv 1905.09220, in [research 13](../research/13-paper-stiffness.md)).

### Experiment 5: a throw filmed from the side

*20 minutes. Gives the throw speed and the path, to compare with the model's flight of the classic dart.*

![A throw filmed from the side](img/throw-film.svg)

1. Stick two pieces of tape on a wall at shoulder height, about 1 m apart. Measure their distance with the tape measure, to the centimetre. Note it.
2. Set the phone on a stand 3 to 4 m from the wall, at shoulder height, in landscape, looking straight at the wall. You see: both marks in the picture, with room on both sides.
3. Measure the distance from the phone to the wall. Note it.
4. Stand at one side of the picture, 1 m in front of the wall. Measure that distance to the wall. Note it.
5. Start the film, in slow motion if the phone has it.
6. Throw the dart level across the picture, gently, as in your video 2.
7. Measure the height of your hand at the release and the distance from your feet to where the dart touched the floor. Note both.
8. Do steps 5 to 7 three times gently and three times hard.

The marks give the scale of the picture; the distances to the wall correct it for the dart flying nearer to the phone than the marks.

### Experiment 6: ten drops of a blank sheet

*45 minutes. Decides what the model's blank sheet must do: swing back and forth like a feather, or turn over. You said a real sheet goes "back and forth like a feather" and "wouldn't flip over" ([request 74](../REQUESTS.md#r74)); the model's A4 sheet turns over and over ([model.md, 14.12](model.md#1412-fluttering-or-tumbling-of-a-light-sheet)).*

1. Cut one sheet of your folding paper in half across its long side. You see: two A5 sheets.
2. Cut one A5 sheet in half across its long side. You see: two A6 sheets. Keep one A4, one A5 and one A6 sheet, none of them folded or bent.
3. Stick a piece of masking tape on a door frame or a wall at 2.00 m above the floor. Measure the height with the tape measure. Note it.
4. Stand beside the tape. Hold a coin at the height of the tape, where the centre of the sheet will be, and let it fall. Stick a piece of tape on the floor where it lands. You see: a mark on the floor straight below the release.
5. Set the phone on its stand 2 to 3 m to the side, so that the picture holds everything from the tape on the wall to the floor around the mark. Use the normal frame rate.
6. Start the film.
7. Hold the A4 sheet level at the height of the tape, its centre above the floor mark, with two fingers at the middle of each short edge. Let go with both hands at once, without a push. You see: the sheet falls and lands.
8. Count how often the sheet turned over during the fall: once each time the face that was up pointed down. Note the count.
9. Measure the distance from the floor mark to the centre of the sheet where it lies. Note it in cm, and whether it lies off along the sheet's long side or across it.
10. Note whether the sheet bowed during the fall, curved instead of flat.
11. Stop the film. Note the time of the fall: from the film, from the frame where you let go to the frame where the sheet touches the floor; or, without a film, with the phone's stopwatch.
12. Do steps 7 to 11 ten times with the A4 sheet, then ten times with A5 and ten times with A6. Film at least two or three drops of each size; for the others the count, the distance and a stopwatch are enough.
13. Now the same with a stiff board: cut a sheet of something light and stiff to the size of A4 (210 by 297 mm), for example a thin foam sheet, a thin styrofoam plate or thin cardboard. Weigh it on a kitchen scale and note the weight and what it is. You see: a board of the sheet's size that does not bend when you hold it at one edge.
14. Do steps 7 to 11 ten times with the board.
15. Throw the A4 sheet ten times as you would throw a plane: held at the middle of its rear edge, level, pushed forward at about waist to chest height with a medium throw. For each throw note how often it turned over, how far from you it landed in m, and whether it bowed or folded back in the air. Film two or three throws from the side.
16. Do step 15 with the board.

A shorter test of the stiff model's sheet, five minutes: [the drop on edge](blank-sheet.md#what-to-measure). It says whether a sheet that stays flat falls along its own plane as the model's does.

A film from the side of two or three drops is worth more than all the counts: it shows how far each swing goes and how steep the sheet stands at the turn, which the model can be compared with frame by frame. The three sizes show where a sheet changes from swinging to turning over, if it does.

Why the board: computed on 2026-12-11, a sheet that stays flat falls from 2 m without turning over under one change of the air law that the sources support, but thrown at 10 m/s it still turns over once and lands 6 m away. A small sheet of real paper that stays flat does tumble (Li and others, [research 16](../research/16-flight-modes.md)). So the model says that a real A4 sheet keeps from turning over because it bends. The board tests that: if the board turns over in a throw and the paper does not, bending is what the model lacks; if the board does not turn over either, the air law is wrong. Any board will do: with its weight the model flies the same board.

### Experiment 7: a flicked wing

*10 minutes. Decides how much a fold damps: how fast the swing of a wing dies down. The model's paper damping (`PAPER_DAMPING`, `ζ` 0.03) is read second hand from sheets of pine fibre and was never measured on copy paper ([D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)).*

1. Hold the dart of experiment 2 between the two books, as in its steps 7 to 11. You see: the dart stands by itself with its wings level.
2. Set the phone 30 to 50 cm behind the tail, at the height of the wings, looking along the keel. You see: both wing tips in the picture.
3. Set the phone to its highest frame rate (slow motion, 120 or 240 frames per second).
4. Stand the ruler on the book top beside the rear corner K of the right wing, as in step 12 of experiment 2.
5. Start the film.
6. Push K down by about 1 cm against the ruler with a fingertip, hold it there for a second, and pull the finger away sideways, quickly. You see: the wing swings up and down a few times and comes to rest.
7. Stop the film when the wing has rested for a second.
8. Count the swings until the wing rests. Note the count.
9. Do steps 5 to 8 three times on the right wing and three times on the left wing (its rear corner).

The film gives the time of each swing and how much smaller each one is than the one before; the ratio of two following swings gives the damping. With the model's `ζ` of 0.03 alone a swing loses about a sixth per period and falls to a tenth in about 12 swings (**my calculation**); the air of the room damps it further. If the wing rests after two or three swings, a fold damps far more than the model assumes.

### How sharp each experiment is

What separates the fold stiffness `κ` = 0.015 N (the model as built) from 0.025 N (the best value of the sources), against the reading errors. A reading is the difference of two heights, so its error is that of one height times 1.4; the mean of three readings divides it by 1.7. The rows of experiment 2 come from the mesh solved with exact angles ([D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)), the probe `the_predictions_for_the_coin_between_two_books`, on its 4 mm mesh with the program's paper (`D` 3.7 and 1.8·10⁻⁴ N·m); the rows of experiment 1 from the elastica of `the_owners_hanging_sheet` (`crates/paper-flight/src/flex/probe/`). Up to 2026-12-11 the rows of experiment 2 came from the mesh with small angles and a correction for the large turn (place B 10.1 / 8.6 / 7.6 / 7.0 mm, place A 30.9 / 29.8 / 28.8 / 28.2 mm).

| Experiment | Reading | `κ` 0.015 / 0.025 / 0.045 / 0.075 N | Difference 0.015 to 0.025 N | Error of the mean of 3, by eye / photo | Moved by the paper's `D` | Moved by the setup | Moved by the mesh |
|---|---|---|---|---|---|---|---|
| 2, place B | Drop of E | 8.4 / 7.3 / 6.6 / 6.1 mm | 1.0 mm | 0.8 / 0.25 mm | `D` × 0.81: +0.5 mm, × 0.51: +1.5 mm | Book tops 1 mm higher or lower: 0.2 mm | 8 mm: 0.1 to 0.2 mm lower in every row. At `κ` 0.015 N: 8.5 / 8.2 / 9.3 / 8.4 mm at 12 / 8 / 6 / 4 mm |
| 2, place A | Drop of K | 26.4 / 25.9 / 25.4 / 25.1 mm | 0.5 mm | 0.8 / 0.25 mm | `D` × 0.81: +1.7 mm, × 0.51: +4.9 mm | Book tops 1 mm: 0.2 mm; the coin's slide: several mm | 8 mm: 0.9 to 1.0 mm lower in every row. At `κ` 0.015 N: 27.7 / 25.5 / 27.2 / 26.4 mm |
| 1, 74 mm | `D` from the drop | does not depend on `κ` | | 6 % to 15 % of `D` per mm of drop | | 1 mm of overhang: 5.5 % of `D` | |
| 1, 100 mm | `D` from the drop | does not depend on `κ` | | 3 % to 5 % of `D` per mm of drop | | 1 mm of overhang: 4.5 % of `D` | |

What it means:

- Place B still reads `κ` best, but less sharply than the mesh with small angles said: its rows lie 1.0 mm apart, not 1.5 mm. That is four times the error of three photographed readings and 1.3 times that of three readings by eye. The rows for 0.045 and 0.075 N lie 0.4 mm apart.
- **The mesh moves place B by as much as one row of `κ`.** At `κ` 0.015 N the four meshes give 8.2 to 9.3 mm, a spread of 1.0 mm, and the mesh with small angles moves the same way (10.9 / 10.4 / 11.2 / 10.1 mm). The likely cause is where the books' tops fall between the mesh's points; it is not proven. Until a mesh has its points on the books' tops, a reading of B can tell `κ` 0.015 N from 0.045 N, but not from 0.025 N.
- **The paper's stretch stiffness moves place B by 0.5 to 0.7 mm**, more than half a row of `κ`: 8.66 mm becomes 9.24 mm (your sheet, two books, 8 mm mesh) with the stretch stiffness that plate theory gives the sheet from its bending, 0.55 times the program's. Neither value is a measurement of the sheet.
- B also moves with `D` (as `D^−0.26`, against `κ^−0.26` near 0.015 N), so it needs experiment 1: with `D` known to 5 %, `D` moves B by 0.1 mm.
- Place A reads mostly the paper: three times `κ` lowers it by 4 %, half the paper's `D` raises it by 18 %. Its rows of `κ` lie 0.5 mm apart, less than its other uncertainties. It also depends on how easily the paper stretches in its plane, which is not measured ([D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)).
- Experiment 1 gives `D` to about 5 % with photos and both faces; the 100 mm overhang reads twice as sharply as the 74 mm one. A whole sheet reads the stiffness of a plate, which is higher than the strip's `D` ([the record](#the-papers-bending-stiffness)).
- The setup: books 15 cm long instead of 18 cm raise B by 2 % to 4 %. A pinch by hand instead of books raises B by 1 % to 5 % and A by less than 2 %.

### The form

One row per number. Write the value in the last column, with the unit of the row. The first row is an example.

| No. | Experiment | What | Unit | Value |
|---|---|---|---|---|
| e.g. | 1, direction A, 74 mm, face 1 up | table top / free edge on the scale | mm | 12.0 / 21.5 |
| 0.1 | | Paper: brand and grade (on the pack); premium paper too, if measured | text | |
| 0.2 | | Room temperature, date and time | °C, time | |
| 1.1 | 1, direction A, 74 mm, face 1 up | table top / free edge on the scale | mm | |
| 1.2 | 1, direction A, 74 mm, face 1 down | table top / free edge | mm | |
| 1.3 | 1, direction A, 100 mm, face 1 up | table top / free edge | mm | |
| 1.4 | 1, direction A, 100 mm, face 1 down | table top / free edge | mm | |
| 1.5 | 1, direction B, 74 mm, face 1 up | table top / free edge | mm | |
| 1.6 | 1, direction B, 74 mm, face 1 down | table top / free edge | mm | |
| 1.7 | 1, direction B, 100 mm, face 1 up | table top / free edge | mm | |
| 1.8 | 1, direction B, 100 mm, face 1 down | table top / free edge | mm | |
| 1.9 | 1, premium paper | rows 1.1 to 1.8 again, in the same order | mm | |
| 2.1 | 2, hold | wing folds above the book tops at the tail / at the books' front edges | mm | |
| 2.2 | 2, place A, right wing, corner K | h₀ / h₁, first time | mm | |
| 2.3 | 2, place A | h₀ / h₁, second time | mm | |
| 2.4 | 2, place A | h₀ / h₁, third time; last h₀ | mm | |
| 2.5 | 2, place A | did the coin slide? where did it stop? | text | |
| 2.6 | 2, place B, left wing, point E | h₀ / h₁, first time | mm | |
| 2.7 | 2, place B | h₀ / h₁, second time | mm | |
| 2.8 | 2, place B | h₀ / h₁, third time; last h₀ | mm | |
| 2.9 | 2 | anything that moved or touched: a wing on a book, the dart in the books | text | |
| 3.1 | 3 | length B of the cover | mm | |
| 3.2 | 3 | heights H at which the coin slid, five times | mm | |
| 4.1 | 4 | time of folding | time | |
| 4.2 | 4 | gap G right away / after 1 min / 10 min / 1 h | mm | |
| 5.1 | 5 | distance of the two marks / phone to wall / throwing line to wall | m | |
| 5.2 | 5 | per throw: gentle or hard, release height, distance to the landing | m | |
| 6.1 | 6 | height of the tape on the wall | m | |
| 6.2 | 6, A4 | per drop, ten drops: flips / time of the fall / distance from the floor mark, along or across / bowed? | count, s, cm, text | |
| 6.3 | 6, A5 | the same, ten drops | count, s, cm, text | |
| 6.4 | 6, A6 | the same, ten drops | count, s, cm, text | |
| 6.5 | 6, the board | what it is made of, its weight | text, g | |
| 6.6 | 6, the board | per drop, ten drops: flips / time of the fall / distance from the floor mark | count, s, cm | |
| 6.7 | 6, A4 thrown | per throw, ten throws: flips / distance / bowed or folded back? | count, m, text | |
| 6.8 | 6, the board thrown | the same, ten throws | count, m, text | |
| 6.9 | 6 | which drops and throws are filmed | text | |
| 7.1 | 7 | frame rate of the film | frames per s | |
| 7.2 | 7, right wing | swings until it rests, three times | count | |
| 7.3 | 7, left wing | swings until it rests, three times | count | |
| 8.1 | all | photos and films: send them with the form | | |

## 2026-12-11: a first measurement by hand

The owner folded a classic dart from an A4 sheet of copy paper and measured without a mount: the dart held in the hand, a ruler read by eye. The photos and three videos are in his Telegram Saved Messages (messages 307559 to 307571 of 2026-12-11); a copy for this work is in `library/owner/measurement-2026-12-11/`, which is not in git.

**Outcome.** His readings cannot pick the fold stiffness `κ`: in the test he made, `κ` moves the model's drop by about 0.5 mm per row, less than the spread of his readings (5 mm), of the hold (3 mm) and of the paper (1 to 5 mm).

The first evaluation, with the program's mesh with small angles and a correction for the large turn, said that the wing corner of his dart is stiffer than the model's, by about 20 % to 30 % in drop with his sheet's `D`. Solved with exact angles (2026-12-11, [below](#the-coin-with-exact-angles)), the same mesh drops the corner by 24 to 30 mm with his sheet where he read 22 to 27 mm: the two overlap, with the firmest hold more than with the pinch that his photo shows. So most of that gap was the small-angle method, not the paper or the fold. How sure: the coin slid on two of three readings, the hold is not known, and the result depends on how easily the paper stretches in its plane, which is not measured.

### What was measured

| What | Reading |
|---|---|
| Weight of the folded dart on a kitchen scale that shows whole grams | 5 g |
| Dart held at the keel, keel straight down, wings at about 90° to the keel. First wing: the height of the wing's rear corner above the keel's lower edge, without a coin | 5.7 cm |
| The same with a 1-cent coin on that corner, its rim touching both edges ("it almost falls down") | 3 to 3.5 cm |
| Other wing, without a coin | 5.1 to 5.2 cm |
| Other wing, with the coin (the coin slid; the reading is an estimate) | about 3 cm |
| Other wing, bent up to more than 90° first, without a coin | 6.8 cm |
| The same with the coin (the coin stayed) | 4.8 to 5 cm |
| A whole sheet held flat on a table, half of its long side over the edge: drop of the free edge | 9.5 to 10 cm |
| The same with a quarter of the long side over the edge | about 1.5 cm |

The sheet of the hanging test had one fold to its middle, which lay on the table's edge. The first fold of the dart was a little off (marked in the photos).

The owner's words for the coin readings: "back upper corner is about five point seven centimeters away from the keel". The owner confirmed on 2026-12-11 that this is the height of the wing's rear corner above the keel's lower edge. It fits the model's dart: its keel is 57.9 mm deep at the tail, the height of a level wing's corner.

### The weight

A scale reading of 5 g means 4.5 to 5.5 g. An A4 sheet is one sixteenth of a square metre, so 80 g/m² paper weighs 5.0 g per sheet. The paper is ordinary 80 g/m² paper within what the scale can tell (72 to 88 g/m²). The owner's note "weight seems to be lower than 80 g" compared the sheet's weight with the weight of a square metre.

### The paper's bending stiffness

A sheet that is held level at a table's edge and hangs under its own weight is the heavy elastica: with `θ` the angle below the horizontal and `s` the length from the edge,

$$D\,\theta''(s) = -w\,(L - s)\cos\theta, \qquad \theta(0) = 0, \quad \theta'(L) = 0,$$

where `w` = 0.785 N/m² is the weight per area of 80 g/m² paper and `L` the overhang. The drop of the free edge is the integral of `sin θ`. For a small drop this is the beam formula `δ = w L⁴ / (8 D)`; half a sheet hangs too far for it. The solver is `HangingSheet` in `crates/paper-flight/src/flex/probe/sheet.rs`. Its tests check it against the beam formula for a short overhang, and check that the moments balance at every point for half a sheet of soft paper. The table comes from its probe `the_owners_hanging_sheet`, and agrees with the main session's first numbers within 0.1 mm and 2 % in `D`:

| Overhang along the long side | Model, `D` 3.7·10⁻⁴ N·m | Model, `D` 1.8·10⁻⁴ N·m | Measured | `D` that fits | Overhang 3 mm shorter / longer |
|---|---|---|---|---|---|
| 74 mm (a quarter) | 8.0 mm (beam formula 8.1) | 15.9 mm (16.6) | about 15 mm | 1.9·10⁻⁴ N·m (1.7 to 2.2 for 17 to 13 mm) | 1.6 / 2.3·10⁻⁴ N·m |
| 148.5 mm (a half) | 89 mm (129) | 115 mm (265) | 95 to 100 mm | 3.0·10⁻⁴ N·m (2.9 to 3.2) | 2.7 / 3.4·10⁻⁴ N·m |

Both readings bend the sheet along its long side, which is along the fibres for most A4 paper ([research 13](../research/13-paper-stiffness.md)). Both say his sheet is softer than the program's paper there (3.7·10⁻⁴ N·m), but they disagree with each other by a factor of 1.6. The quarter reading is the cleaner one:

- In the half reading, the sheet's fold lay on the table's edge. A crease of `κ` 0.015 N at the root, loaded by the moment of the hanging half, would turn by about 20° (our estimate) unless the fingers pressed it flat, and its rest angle lifts or lowers the sheet by an unknown amount. The fold of the quarter reading lay 74 mm back on the table.
- The overhang enters with the third to fourth power: 3 mm in 74 mm move `D` by 15 % to 18 %.
- Paper curls; one face up does not cancel it.
- A whole sheet bends as a plate, a strip as a strip; the plate reads about 5 % stiffer ([research 13](../research/13-paper-stiffness.md)). The table above turns his drop into `D` with the elastica of a strip, so its `D` is that of a plate and about 5 % above the strip's.
- The program's mesh has the same effect, but larger: its hinges have a Poisson's ratio of 1/3, so its whole sheet is 12.5 % stiffer than the `D` it is given ([D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)). With `D` 1.9·10⁻⁴ N·m the mesh with exact angles drops 13.7 to 13.9 mm at 74 mm (meshes of 2 and 3 mm), where the elastica drops 15.0 mm. That it is inside his reading of 13 to 17 mm says little, because the `D` comes from that reading. Read with the mesh instead of the elastica, his 15 mm mean a `D` of 1.7·10⁻⁴ N·m. The tables of this page keep 1.9·10⁻⁴ N·m, so their wing is 12.5 % stiffer than his sheet read; whether the program's `D` should mean the strip's or the plate's value is an [open question for the owner](next-model.md#open-questions-and-the-experiments-that-answer-them).

What it says: along the long side, his sheet's `D` is about 1.9·10⁻⁴ N·m, with a range of 1.6 to 3.0·10⁻⁴ N·m. That fits an economy paper with long grain (guaranteed at least 2.5·10⁻⁴ N·m along the fibres) or a paper with short grain; experiment 1 of the steps decides which. It does not change the program's paper (see [the owner's decision](#the-paper-of-the-program-and-the-owners-paper)).

### The coin on the wing

**Where the coin lay, in the model.** The wing's rear corner K is the corner of the A4 sheet. It lies 45.0 mm from the wing fold and 8.9 mm behind the fold's rear end; the coin's centre, 8.1 mm from both edges, lies 38.6 mm from the fold (the probe `the_coin_in_the_rear_corner_lies_on_the_wing` checks this against the closed form). The wing is widest, 53.6 mm, at a point 34 mm in front of the tail.

**His readings as turns.** With the keel 57.9 mm deep and K 45.0 mm out, a height `h` of K above the keel's lower edge means the wing lies `arcsin((57.9 mm − h) / 45.0 mm)` below level:

| Wing | Without the coin | With the 1-cent coin | Drop of K | Turn of the wing | The linear drop it stands for |
|---|---|---|---|---|---|
| First | 1° below level | 31° to 38° below | 22 to 27 mm | 29° to 37° | 27 to 37 mm |
| Other (the coin slid) | 8° to 9° below | 38° below | 21 to 22 mm | 29° to 31° | 30 to 31 mm |
| Other, bent up first | 13° above level | 10° to 13° below | 18 to 20 mm | 23° to 26° | 18 to 21 mm |

"The linear drop it stands for" undoes the large turn (see the correction below), so it compares with the model's linear numbers.

**The model's value for his case.** The classic dart right side up, the coin in K, the drop of K against the keel's lower edge, on the probe's 4 mm mesh. Between meshes of 8 mm and 3 mm it changes by 2 % for the firmest hold and by up to 7 % for the books, whose edge falls between mesh points. The preset bends a corner of each wing up by 6° along a line through K's neighbourhood, a crease in the mesh; the photos show no such bend, so the tables use the dart without it (with it, K drops 3 % more). The probe is `the_drop_of_the_rear_corner_in_a_hand` in `crates/paper-flight/src/flex/probe/coin.rs`.

How a hand holds the keel is not known. Photo 307564 shows the thumb and fingers pinching the keel walls just below the wings, somewhere ahead of the tail, the keel's lower part free. The probe computes these holds (program's paper, `κ` 0.015 N):

| Hold | Linear drop of K | Linear turn | Corrected drop of K |
|---|---|---|---|
| Keel walls held from their lower edge up to 2 mm below the wing folds | 38.5 mm | 49° | 28.0 mm |
| The same, up to 10 mm below | 40.8 mm | 52° | 28.9 mm |
| The same, up to 25 mm below | 46.8 mm | 59° | 30.9 mm |
| Only the rear half, up to 10 mm / 25 mm below | 42.9 / 49.4 mm | 54° / 63° | 29.7 / 31.7 mm |
| A pinch 5 to 30 mm below the folds, 40 mm long, at the tail / 30 to 70 mm / 80 to 120 mm in front of it | 48.9 / 48.1 / 47.8 mm | 61° to 62° | 31.6 / 31.3 / 31.2 mm |
| Two upright books, tops 25 mm below the folds, the rear 180 mm (the new steps) | 46.8 mm | 59° | 30.9 mm |

The hold moves the corrected drop by 12 % between the firmest hold and a pinch; where along the keel the pinch sits hardly matters.

**The correction for the large turn.** The model is linear: it gives the drop that a load would cause if the wing stayed level. A real coin's weight stays vertical while the wing turns, so its lever about the fold shortens with the cosine of the angle below level, and K moves on a circle about the fold. If the wing turns as one piece about its fold, the turn `Δ` from a start `φ₀` below level satisfies

$$\Delta = \frac{\delta_\text{lin}}{r}\,\cos(\varphi_0 + \Delta), \qquad \text{drop} = r\,\big(\sin(\varphi_0 + \Delta) - \sin\varphi_0\big),$$

with `δ_lin` the linear drop and `r` = 45.0 mm the distance of K from the fold. The model's loaded wing does turn nearly as one piece at the tail: along the trailing edge the drop grows almost in proportion to the distance from the fold (0, 10.6, 23.2, 35.9 and 46.8 mm at 0, 25, 50, 75 and 100 % of the way to K). The correction is rough beyond that: a wing that turns by 30° and more also stiffens where it must stretch to bend, which a linear model cannot see.

**By `κ` and `D`.** Corrected drop of K from level, in mm, for a pinch (30 to 70 mm in front of the tail) / the firmest hold (walls held up to 2 mm below the folds):

| `κ` | The program's paper | His sheet: 1.9·10⁻⁴ N·m along the long side only | His sheet: 3.0·10⁻⁴ along the long side only | His sheet: both directions × 1.9/3.7 | Both directions × 3.0/3.7 |
|---|---|---|---|---|---|
| 0.015 N (as built) | 31.3 / 28.0 | 33.7 / 30.7 | 32.2 / 28.9 | 36.6 / 34.2 | 33.1 / 30.0 |
| 0.025 N | 29.9 / 26.8 | 32.6 / 29.8 | 30.9 / 27.8 | 35.9 / 33.6 | 31.9 / 29.0 |
| 0.045 N | 28.7 / 25.8 | 31.6 / 28.9 | 29.8 / 26.9 | 35.4 / 33.0 | 31.0 / 28.1 |
| 0.075 N | 28.0 / 25.1 | 31.1 / 28.4 | 29.1 / 26.3 | 35.0 / 32.7 | 30.4 / 27.6 |

His first wing dropped 22 to 27 mm from 1° below level (the model's numbers from 1° are 0.6 mm smaller than from level). Linear, the model's drops are 33 to 73 mm and his 27 to 37 mm.

**What his readings say.**

1. They cannot pick `κ`. In this test three times `κ` lowers the drop by 2.6 mm, five times `κ` by 3.3 mm; the paper's `D` moves it by 1 to 5 mm, the hold by 3 mm, his readings spread by 5 mm. Most of the drop of K is the wing's paper twisting near the tail, not the fold turning.
2. The real corner is stiffer than the model's. With his sheet's `D` and a pinch, the model says 30 to 37 mm against his 22 to 27 mm. Even the program's paper, `κ` 0.075 N and the firmest hold give 25.1 mm, the upper end of his range. With his sheet's `D` no `κ` up to 0.075 N reaches his readings: a pinch gives 31.1 mm at 0.075 N.
3. The wing that was bent up first is stiffer still: from 13° above level the model says 29 to 37 mm, he read 18 to 20 mm. A fold that stiffens as it opens (Pradier et al. 2016, in [flexible-plane.md](flexible-plane.md#how-far-the-paper-bends-checked)) or a wing reshaped by bending it up could do that; the readings cannot tell which.
4. The likely cause of item 2 is the wing's shape. Held at the keel, his wings curve across their width (photo 307564), and a curved sheet resists bending across the curve, as a tape measure does; the model's wings are flat. The large turn, which the correction above only roughly covers, is a second candidate.

### The coin with exact angles

Added 2026-12-11 with [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending). The tables above come from the mesh with small angles and a correction for the large turn. The same mesh solved with exact angles and lengths needs no correction: the dart first settles under its own weight, then under the coin, and the drop of K is the difference. `κ` is 0.015 N. The probe is `the_coin_on_the_wing_by_mesh_paper_hold_and_stretch` in `crates/paper-flight/src/flex/probe/exact_coin.rs`.

Drop of K in mm on meshes of 12 / 8 / 6 / 4 mm:

| Paper (`D` along / across the fibres, 10⁻⁴ N·m) | Firmest hold | Pinch, 30 to 70 mm in front of the tail | Two books |
|---|---|---|---|
| His sheet by the quarter reading (1.9 / 1.8) | 29.2 (in parts) / 25.8 / 26.7 / 25.3 | 30.0 / 28.0 / 29.5 / 28.7 | 29.9 (in parts) / 27.7 / 29.8 / 28.6 |
| His sheet by the half reading (3.0 / 1.8) | 27.6 / 24.2 / 25.1 / 23.8 | 28.6 / 26.6 / 28.0 / 27.4 | 28.5 / 26.3 / 28.2 / 27.2 |
| The program's paper (3.7 / 1.8) | 26.7 / 23.2 / 24.1 / 23.0 | 27.8 / 25.9 / 27.1 / 26.6 | 27.7 / 25.5 / 27.2 / 26.4 |

- His first wing dropped 22 to 27 mm. The reference gives 24 to 30 mm over the holds, both readings of `D`, the stretch stiffness and meshes of 8 to 4 mm. The two overlap, and that is all the comparison says: which hold and which stretch stiffness his test had is not known.
  - With the firmest hold and the program's stretch stiffness the mesh is inside his reading on every mesh from 8 mm down. With the stretch stiffness that plate theory gives his sheet from its bending (0.55 times the program's) it gives 27.1 to 27.9 mm for the quarter reading, above his 27 mm, and 25.6 to 26.3 mm for the half reading.
  - With the pinch that photo 307564 shows it gives 28.0 and 26.6 mm on the 8 mm mesh of its test, one of two inside, and 28.7 and 27.4 mm on the 4 mm mesh. That test fails and is kept as it is, ignored with its numbers. The photo shows fingers that reach the folds; it cannot tell a pinch 5 mm below the folds from a firmer hold.
- The mesh with small angles gives 38 to 59 mm for these cases without the correction and 28 to 34 mm with it.
- "In parts": with the coin put on as one load the solver found no balance in these two cases. With the coin put on in 50 equal parts it finds one. The 12 mm mesh gives way in small jumps on the way (up to 1 mm), and the solver cannot pass a jump with the load in one piece. Numbers of the 12 mm mesh with his sheet therefore depend on how the load is put on, by up to about 0.6 mm; the finer meshes show no jump ([D105, "Where the solver stops"](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)). An earlier version of this line said that the wing does not give way; it does, on the 12 mm mesh.
- The steepest paper of the wing slopes by 40° to 57° in these balances.
- `κ` moves the drop less than the first evaluation said: five times `κ` lowers it by 1.0 mm (his sheet by the quarter reading, two books, 4 mm mesh: 28.6 to 27.7 mm).
- The result depends on the one stiffness that is not measured for his sheet, how easily the paper stretches in its plane: four times the model's value halves the drop with the firmest hold (11.6 to 11.9 mm) and lowers it by about 10 % with a pinch, and 0.55 times it raises the drop by 0.6 to 1.8 mm. The model's value is a tensile measurement of another paper. So the coin at the corner does not decide, and nothing is fitted to it; see [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) for the table.

What changes in the items of "What his readings say" above: item 1 stands. Item 2 is no longer supported: with exact angles the reference's 24 to 30 mm overlaps his 22 to 27 mm, so his readings do not show that the real corner is stiffer than the model's. They do not show that it is as stiff either. Item 4 is supported: the drop depends on the paper's stretch stiffness from the first tenth of the coin's weight on, as it would for a wing that its own weight has already curved, and not for a flat one; the mesh with small angles cannot have that. Item 3, the wing bent up first, is not computed with exact angles.

### Opening and closing the fold

The coin closes the wing fold; lift in a glide opens it. Grey, Scarpa and Schenk (2020) measured that a fold in card resists closing near 90° with 3 to 5 times the stiffness with which it resists opening ([research 13](../research/13-paper-stiffness.md)). Nobody has measured this for a pressed fold in copy paper. The model has one `κ` for both directions, 0.015 N, a value measured for opening. If the closing stiffness is 3 to 5 times that, the coin test needs `κ` 0.045 to 0.075 N, while a glide still needs 0.015 N.

What the probe says for the owner's case (his sheet: 1.9·10⁻⁴ N·m along the long side; a pinch; corrected drop of K):

| `κ` | 0.015 N | 0.025 N | 0.045 N | 0.075 N | His readings |
|---|---|---|---|---|---|
| Drop of K from level | 33.7 mm | 32.6 mm | 31.6 mm | 31.1 mm | 22 to 27 mm |

- His readings support none of the four values. A closing stiffness of 5 times `κ` closes 2.6 mm of the gap of 7 to 12 mm between the model and his readings.
- At K the drop goes with about `κ^−0.14` (linear) and less after the correction for the large turn. So 3 to 5 times `κ` makes K's drop smaller by a factor of 1.19 to 1.25 linear and 1.09 to 1.12 corrected (the program's paper, a pinch), not 1.5 to 1.9 as research 13 estimates from `κ^−0.39`. At place B, held by books, it is a factor of 1.34 to 1.45.
- His readings in degrees: the turns are 29° to 37° (first wing), 29° to 31° (other wing) and 23° to 26° (bent up), with K 45.0 mm from the fold. The 19° to 27° of the first evaluation used 57 mm, the depth of the keel. The model turns the wing by 44° to 49° with his sheet and a pinch at 0.075 to 0.015 N.
- Place B of [experiment 2](#experiment-2-the-coin-on-the-wing) can tell 0.045 N from 0.075 N only with photographed readings and a mesh that does not move it: with exact angles their rows lie 0.4 mm apart, 1.6 times the error of three photographed readings, and the mesh moves B by up to 1.0 mm ([How sharp each experiment is](#how-sharp-each-experiment-is)).
- With exact angles (2026-12-11, two books, his sheet by the quarter reading, 4 mm mesh) the four values of `κ` give 28.6, 28.3, 27.9 and 27.7 mm at K: the fold moves the corner by 1.0 mm in all. At place B, 3 to 5 times `κ` makes the drop smaller by a factor of 1.27 to 1.36 (the program's paper), not 1.34 to 1.45.

Open point, for the flight model round: whether a crease gets a second stiffness for closing, or each case uses the stiffness of the direction it loads. The code keeps one `κ`; this record changes nothing in it ([D85](#d85-the-readings-of-2026-12-11-change-neither-the-crease-stiffness-nor-the-paper)).

**Why the coin stayed.** The sources give a static friction of 0.20 to 0.29 for a coin on paper ([research 13](../research/13-paper-stiffness.md)): a coin should slide at 11° to 16°. His coin stayed once at 23° to 26° of turn and nearly fell at 30° and more. Two explanations were open: the paper under the coin is flatter than the line from the fold to K, or the coin's rim caught on the two edges. The model's loaded wing does not support the first: under the coin its paper slopes as steeply as that line (0.96 of it). So in the model the coin lies on a slope of about 30° and should slide. What could hold it is the rim on the corner's edges, a cup of the paper under the coin that the model's mesh cannot show, or a higher friction than the sources give. Experiment 3 measures the friction.

The first evaluation of this record said six things that this one corrects; they are in the [archive](../archive/measurements-first-evaluation-2026-12-11.md).

### What the photos and videos show besides

- Lying free on a table, the dart's keel stands open by a wide angle; pinched between two fingers it is closed. Both are the same dart.
- Held at the keel, the wings are not flat: they curve a little along their width.
- Video 1, let go without speed at about head height: the dart drops its nose and lands a short way ahead. Video 2, a gentle throw: it rolls from side to side at first, steadies itself and lands in the next room. Video 3, a faster throw: it flies straight out of the picture. The camera was held in the other hand, so no distance or time can be read from them.

## D84: The coin test holds the keel between two books and loads two places

Decided 2026-12-11, after the owner's first measurement by hand. The steps of FX4 (two rulers, five binder clips, two stacks of books, a pin through the wing) are replaced by the [steps of this page](#steps-for-the-next-round): the keel's rear part between two upright books whose tops lie 25 mm below the wing folds; the coin at two places, the rear corner K and the point C on the line 106 mm in front of the tail (the coin lies on C, the height is read at E on the edge beside it); heights read on a ruler standing on the table, photographed.

Why:

- A hand would do. Between the firmest hold and a pinch by hand the corrected drop of K moves by 12 %, and where the pinch sits hardly matters. But a person who measures alone needs both hands for the ruler, the coin and the phone, and books can be measured and computed: their height moves place B by 2 % to 3 % per millimetre.
- 25 mm, not 2 mm: a wing that turns by 35° under the coin then clears a book of 3 cm.
- Two places, because one cannot separate `κ` from `D`. The rear corner, where the owner put the coin, depends on `D` as `D^−0.62` and on `κ` as `κ^−0.16`; it tests the paper. The place B depends on both about alike (`D^−0.38`, `κ^−0.31`), and with `D` from the hanging sheet it picks `κ`: its rows lie 1.5 mm apart. FX4's place, 151 mm in front of the tail, has rows 0.7 mm apart. These are the numbers of the mesh with small angles, on which the decision was taken. With exact angles (2026-12-11) the rear corner goes as `D^−0.27` and `κ^−0.04`, place B as `D^−0.26` and `κ^−0.26`, and B's rows lie 1.0 mm apart ([How sharp each experiment is](#how-sharp-each-experiment-is)); the reasons stand, B is less sharp than was thought. FX4's place is not computed with exact angles.
- The hanging sheet replaces the strip test: no scissors, and a sheet without a fold reads `D` in both directions.

Rejected:

| Alternative | Why not |
|---|---|
| The FX4 mount with rulers and clips | Too much to set up alone; its gain (2 mm instead of 25 mm of free keel wall) lowers place B by 38 %, but the books' hold can be measured and computed as well |
| The keel held by hand, as on 2026-12-11 | Needs a hand during every reading; the hold cannot be measured |
| The dart pinched under a book at a table's edge | The keel would have to lie flat, so the wings stand upright and a coin cannot load them |
| Only the rear corner | It reads the paper, not the fold; three times `κ` moves it by 2.6 mm, less than its other errors |
| A 2-cent coin at B | Twice the signal, but a turn of 20°: the linear model is less fair there |

## D85: The readings of 2026-12-11 change neither the crease stiffness nor the paper

Decided 2026-12-11. `StiffnessParams` stays as it is: `κ` 0.015 N ([D62](flexible-plane.md#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement)), `D` 3.7·10⁻⁴ and 1.8·10⁻⁴ N·m.

Why:

- The coin in the rear corner cannot pick `κ` (see [what his readings say](#the-coin-on-the-wing)).
- His sheet is an economy paper; the owner decided that the program assumes a premium paper ([above](#the-paper-of-the-program-and-the-owners-paper)), and the model's `D` lies in the middle of named brands.
- The readings say the real corner is stiffer than the model's. A larger `κ` would bring the model only 2.6 mm closer; the likely cause, the curved wing, is not a parameter of the paper. Since 2026-12-11 the readings no longer say even that: solved with exact angles, the mesh with the values as they are gives 24 to 30 mm with his sheet where he read 22 to 27 mm, and the two overlap ([the coin with exact angles](#the-coin-with-exact-angles)). So the coin at the corner gives no reason to change a value.

What would change it: place B of [experiment 2](#experiment-2-the-coin-on-the-wing) with `D` from [experiment 1](#experiment-1-the-hanging-sheet). Proposed then, with the `D` of the program's paper: `κ` stays 0.015 N if B reads above 7.8 mm, 0.025 N between 6.9 and 7.8 mm, 0.045 N between 6.3 and 6.9 mm, 0.075 N below 6.3 mm. These bounds lie halfway between the rows of the mesh with exact angles on its 4 mm mesh (changed 2026-12-11; the bounds before, 9.4, 8.1 and 7.3 mm, came from the mesh with small angles). The mesh moves the rows by up to 1.0 mm, as much as the first two bounds lie apart, so a reading within 1 mm of a bound does not yet decide. The bounds also assume the program's stretch stiffness of the paper; with the 0.55 times of it that plate theory gives the owner's sheet, every row lies 0.5 to 0.7 mm higher (added 2026-12-12 after review R23). Both must be settled before a reading near a bound picks a `κ` (the rows are in [How sharp each experiment is](#how-sharp-each-experiment-is); for the `D` that experiment 1 finds, the probe `the_predictions_for_the_coin_between_two_books` gives the rows). The coin closes the fold, so B gives the stiffness for closing; a value above 0.015 N may mean that closing is stiffer than opening, not that the glide needs a stiffer fold ([opening and closing](#opening-and-closing-the-fold)). A change of `κ` changes every flight with bending and step 1's report, so before it lands these must be re-checked: the tables of [How far the paper bends, checked](flexible-plane.md#how-far-the-paper-bends-checked) and of the presets' flights ([What changes](flexible-plane.md#what-changes-in-the-flights-of-the-presets)), the fold-up marks of the throw screen, and the stored values that the flexible flight's tests compare against.
