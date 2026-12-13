# Flight: the corpus for the generalisation test

**State on 2026-12-12: the corpus is flown.** The planes, the expectations and the trim rule were written on 2026-12-11, before any plane of the corpus was flown in the flight model. The flights of 2026-12-12 decided the 32 expectations: 22 hits, 8 misses, 2 not decided ([the flights](#the-flights-of-2026-12-12)). A test holds every verdict. This round of [request 128](../REQUESTS.md#r128) changed no constant, trim, band, entry or fold program.

The corpus asks one question: does the flight model hold for planes that played no part in the choice of its constants? It holds 14 fold programs: 4 planes from books and 10 constructions of our own from the classic dart. For each plane it holds what its source says about its flight, as 32 expectations that a test can decide and 5 notes that no test can decide.

Decisions on this page: none.

Related: the [flight page](README.md) with the model's decisions, [model.md](model.md), the [books](../research/15-books.md) (research 15), [measurements.md](measurements.md). Back to the [documentation hub](../README.md).

Where things are:

| What | Where |
|---|---|
| The fold programs | `crates/paper-flight/tests/generalisation/planes/` |
| The expectations and notes, typed | [`expectations.rs`](../../crates/paper-flight/tests/generalisation/expectations.rs), types in [`expectation.rs`](../../crates/paper-flight/tests/generalisation/expectation.rs) |
| The list of planes, the trim rule in code | [`planes.rs`](../../crates/paper-flight/tests/generalisation/planes.rs) |
| The numbers of the fold | [`measure.rs`](../../crates/paper-flight/tests/generalisation/measure.rs) |
| The fold test | [`main.rs`](../../crates/paper-flight/tests/generalisation/main.rs): `cargo test -p paper-flight --test generalisation` |
| The program that flies an entry | [`flight.rs`](../../crates/paper-flight/tests/generalisation/flight.rs) |
| Its proof on the presets | [`seen.rs`](../../crates/paper-flight/tests/generalisation/seen.rs) |
| The flights of the corpus and their recorded verdicts | [`held_out.rs`](../../crates/paper-flight/tests/generalisation/held_out.rs): `cargo test -p paper-flight --test generalisation -- --nocapture the_corpus_flies_as_recorded` |

Terms used on this page:

- **Held out**: neither the plane's numbers nor its flights in the model are looked at while a constant, a trim or a test band is chosen.
- **Seen**: the opposite. A constant, a trim or a test band was chosen with this plane in view.
- **Construction**: a plane of our own, made from a preset by one change. No source describes its flight; physics gives the direction of the change.
- **Expectation**: one statement about the flight of one plane, in the terms of the flight model, with the source and with what counts as a miss.
- **Note**: a statement of a source that no test of the model can decide. It is kept so that nobody turns it into an expectation after the flights.
- **Elevator**: the rear part of each wing, behind a line from the rear end of the wing fold to the wing tip, bent up or down.
- **Trim rule**: the rule, written below, that sets the elevator of a book plane before a test.

## Held out, and what is not

Every constant of the flight model was chosen on flat plates and plain wings from papers. Every trim and every test band for a whole folded plane was chosen on the eight presets. The planes below are therefore **seen**, and no result on them says anything about generalisation:

- the eight presets of `crates/paper-fold/presets/`: `classic_dart`, `nakamura_lock`, `the_stable`, `the_basic`, `heavy_nosed`, `the_champ`, `suzanne`, `front_four`;
- the fold programs of `crates/paper-fold/tests/corpus/`: the flight tests ran on all of them, for robustness bounds only;
- the plates and wings of the papers that the constants were fitted to or checked on: Li et al. 2022, Andersen, Pesavento and Wang 2005, Pomerenk and Ristroph 2025, Torres and Mueller 2004, Mizoguchi 2016, Okamoto and Jinba, Linehan and Mohseni 2019, Ng et al. 2009, Schlüter 2014, Liu and Hsiao 2012;
- the owner's real classic dart, which set the bending model.

The list comes from the survey of 2026-12-11 (report `c1-corpus-survey.md`, section 1), which names the constant and the place for each.

The 14 planes of this corpus are **held out**. Some expectations compare a held-out plane with a preset. The preset then is the yardstick only; the entry is about the held-out plane.

**Since 2026-12-12 their numbers are in view.** The flights of 2026-12-12 put every number of all 14 planes on this page, the book planes at every rise of the trim rule, and in the raw output of that round (`.claude/reports/corpus-flights/`, not in git). They are still held out, because nothing was chosen with them in view. A constant of the model, a trim rule or a band chosen from that date on with these numbers in view makes the planes it was chosen on seen ([rule 5](#the-rule-for-the-test)). That holds in particular for a fix of weaknesses [125](../WEAKNESSES.md#w125) to [127](../WEAKNESSES.md#w127) ([WEAKNESSES.md](../WEAKNESSES.md)).

## The planes

### From books

| Plane | Source | Sheet | What is uncertain |
|---|---|---|---|
| `very_easy` | John M. Collins, *The New World Champion Paper Airplane Book* (2013), chapter 4, "Very Easy", steps 1 to 14 | US Letter, 75 g/m² | The paper weight (not given). The dihedral: 18°, read from the photo (16° to 20°). The dashed lines of two photos lie 5 to 10 mm beside the landmarks of the text; the program follows the text. |
| `javelin` | The same book, chapter 4, "Javelin", steps 1 to 12 | US Letter, 75 g/m² | The paper weight. The dihedral: 15°, read from the photo (13° to 16°). |
| `flying_leaf` | Sam Ita, *Next Generation Paper Airplanes* (2016), chapter "The Flying Leaf", pictures 1 to 10 | A4, 80 g/m² | The sheet: the book gives no size, and its drawings have the proportions of A4. The wing fold: 20 mm from the centre crease, read from the drawing (±3 mm); the book says the wings can be made bigger or smaller. The dihedral: 20° is our choice; the book says "exaggerated" and gives no angle. |
| `icarus` | Takuo Toda and Andrew Dewar, *Out of This World Paper Airplanes Kit* (2018), "Icarus", printed pages 44 and 45, steps 1 to 11 | Kit sheet, 177.8 mm by 241.3 mm, 80 g/m² | The paper weight (not given). Step 4: on the kit sheet the corner stays 1.6 mm short of the point the book names; the kit sheet has printed lines that we do not have. The dihedral: level, from the book's general drawing. The page numbers are derived from the numbering of the e-book's pictures. |

Each program names its source, the landmark of every step and its uncertain points in the comment at its head. The Collins and Ita e-books have no page numbers. Every book plane is folded as its source folds it, with flat wings; the source's "adjust" or "bend up a little" is the work of the [trim rule](#the-trim-rule).

### Constructions from the classic dart

Each is the preset `classic_dart` with one change. The bends of the preset (6° up) stay.

| Planes | The change | The fold shows |
|---|---|---|
| `dart_nose_folded_20`, `dart_nose_folded_40` | The nose folded back over the wings by 20 mm and by 40 mm, before the fold in half | The plane is shorter by the fold. The centre of mass moves 0.14 mm and 1.11 mm toward the tail, the centre of the plan area 0.90 mm and 3.36 mm: the centre of mass leads the centre of the plan area by 39.41 mm and 40.90 mm instead of 38.65 mm. |
| `dart_anhedral_10`, `dart_dihedral_10`, `dart_dihedral_20` | The wings opened to 10° below level, 10° above and 20° above | The same folds and bends; the span shrinks with the cosine of the angle. |
| `dart_wing_wide`, `dart_wing_narrow` | The wing fold moved: it meets the trailing edge 65 mm and 30 mm from the tip instead of 45.9 mm | Plan area 238.7 cm² and 134.8 cm² instead of 182.0 cm²; the keel is shallower and deeper. |
| `dart_keel_corner_10`, `dart_keel_corner_20`, `dart_keel_corner_30` | The rear bottom corner of the keel pushed in between the keel walls with an inside reverse fold, 10, 20 and 30 mm ([request 132](../REQUESTS.md#r132)) | The wings of the dart, unchanged (see below). |

The nose fold does not move weight forward on the plane: the centre of mass stays within about 1 mm. It shortens the wing in front. What changes is the distance between the centre of mass and the wing's area, and that is what the expectations use.

### The pushed-in keel corner has the dart's wings

Two things have to be chosen right, or the plane comes out lopsided or with narrower wings:

1. The preset constructs its wing fold with the rear end of the centre fold as a landmark. That point is the corner that the reverse fold moves, so the same construction after the reverse fold gives another line (a span of 98.5, 88.4 and 77.6 mm instead of 107.9 mm). The programs write the wing fold through two points that do not move.
2. With the corner pushed in, the packet has four flaps along the bend line of the lower wing instead of three. The lower wing is flap 3, not flap 2.

The fold test proves the result on the folded geometry (`the_pushed_in_keel_corner_leaves_the_wings_of_the_dart`, `every_plane_is_its_own_mirror_image`):

- every wing panel, bends included, lies within 0.01 mm of the same panel of the preset;
- the plan area and the span equal the preset's (182.0 cm², 107.9 mm);
- each half is the mirror image of the other within 0.05 mm, and the program is symmetric step by step;
- the keel holds the same area of paper, with its middle further forward.

The centre of mass moves forward by 0.01, 0.04 and 0.12 mm. For the 30 mm corner that is 0.04 % of the length, not the "about 0.2 %" that [request 132](../REQUESTS.md#r132) quotes: that number came from a plane whose wing fold had turned.

### Planes that are not in the corpus

| Plane | Why not |
|---|---|
| The Floater (Collins, chapter 4) | Folded and dropped, for two reasons. Its two rolled bands overlap at the nose; the fold of the second band takes a tip of the first band with it (6 mm by 4 mm), where a folder lays one band over the other, and the halves then differ by 2 mm. And the book's one statement about its flight is about the plane with its up elevator: a straight bend line on this wing ends on the wing fold or on the winglet fold, both opened, and the fold engine refuses a bend that crosses an opened fold. |
| Stretch Lock (Collins, chapter 4) | Not folded. Winglets, so no elevator for the same reason. The book says nothing about its flight that a test could decide. |
| The Relay, The Cadillac (Toda and Dewar) | Not folded. Both have fins at the wing tips, so no elevator. The Relay's statements are all about the bent rear edge of the wing; the Cadillac's chapter says nothing about its flight. |
| The Stag Beetle (Toda and Dewar), Velociraptor (Ita and Frasco) | Not folded. One step of each pulls a hidden flap out from behind; the same flat result needs the book's folds in another order. One or more lines are read from the picture only, and for the Velociraptor a tuck's resting place too. |
| Plesiosaurus (Ita and Frasco) | Dropped. The book leaves the mouth as an open pleat that is not pressed flat; the fold engine folds flat only. |
| The Ladybug (Ita) | Not folded. The book gives no size for its square, and says only that it "flies beautifully". |

## What the fold says

These numbers come from the folded geometry alone: no air, no flight. The presets are listed for comparison. The fold test fails if a row here differs from what the fold gives (`the_table_of_the_page_shows_what_the_fold_says`).

| Plane | Front edge, layers | Front edge, mm | Steps on the upper side | Steps on the lower side | Plan area, cm² | Span, mm | Mass, g | Mass per plan area, g/m² | Centre of mass, % of length from the nose |
|---|---|---|---|---|---|---|---|---|---|
| `classic_dart` | 2 | 0.2 | 1 | 0 | 182.0 | 107.9 | 4.99 | 274 | 52.4 |
| `nakamura_lock` | 2 | 0.2 | 0 | 1 | 174.4 | 132.1 | 4.99 | 286 | 41.6 |
| `the_stable` | 2 | 0.2 | 0 | 1 | 136.0 | 133.4 | 4.52 | 333 | 43.4 |
| `the_basic` | 2 | 0.2 | 1 | 0 | 213.5 | 108.3 | 4.52 | 212 | 52.5 |
| `heavy_nosed` | 2 | 0.2 | 0 | 1 | 131.5 | 131.8 | 4.52 | 344 | 35.4 |
| `the_champ` | 12 | 1.3 | 0 | 2 | 239.3 | 166.0 | 5.43 | 227 | 33.3 |
| `suzanne` | 3 | 0.4 | 0 | 1 | 144.9 | 118.0 | 6.24 | 430 | 41.2 |
| `front_four` | 5 | 0.5 | 0 | 1 | 201.0 | 144.9 | 4.83 | 240 | 31.2 |
| `very_easy` | 4 | 0.4 | 0 | 1 | 161.3 | 139.1 | 4.52 | 280 | 44.5 |
| `javelin` | 4 | 0.4 | 0 | 1 | 162.7 | 108.1 | 4.52 | 278 | 46.2 |
| `flying_leaf` | 2 | 0.2 | 0 | 2 | 325.5 | 161.2 | 4.99 | 153 | 47.4 |
| `icarus` | 4 | 0.4 | 0 | 2 | 114.1 | 119.5 | 3.43 | 301 | 41.6 |
| `dart_nose_folded_20` | 2 | 0.2 | 1 | 0 | 181.2 | 108.7 | 4.99 | 275 | 49.3 |
| `dart_nose_folded_40` | 2 | 0.2 | 1 | 0 | 178.6 | 108.7 | 4.99 | 279 | 46.0 |
| `dart_anhedral_10` | 2 | 0.2 | 1 | 0 | 179.6 | 106.4 | 4.99 | 278 | 52.4 |
| `dart_dihedral_10` | 2 | 0.2 | 1 | 0 | 179.5 | 106.2 | 4.99 | 278 | 52.4 |
| `dart_dihedral_20` | 2 | 0.2 | 1 | 0 | 171.2 | 101.4 | 4.99 | 291 | 52.4 |
| `dart_wing_wide` | 2 | 0.2 | 1 | 0 | 238.7 | 141.3 | 4.99 | 209 | 52.8 |
| `dart_wing_narrow` | 2 | 0.2 | 1 | 0 | 134.8 | 80.3 | 4.99 | 370 | 52.1 |
| `dart_keel_corner_10` | 2 | 0.2 | 1 | 0 | 182.0 | 107.9 | 4.99 | 274 | 52.4 |
| `dart_keel_corner_20` | 2 | 0.2 | 1 | 0 | 182.0 | 107.9 | 4.99 | 274 | 52.4 |
| `dart_keel_corner_30` | 2 | 0.2 | 1 | 0 | 182.0 | 107.9 | 4.99 | 274 | 52.4 |

How each column is measured:

- **Level paper** is every panel tilted less than 60° against level: the wing as seen from above. The keel, fins and winglets are not level paper.
- **Chord line at mid-span**: a cut through the right wing, halfway between the middle of the plane and the wing tip, from the rear edge to the front edge, square to the wing.
- **Front edge**: the number of layers 1 mm behind the front end of that chord line, and that number times the paper thickness. It is the pile that meets the air first, not the height of the folded pile at its thickest place.
- **Steps**: how often the outer layer of one side changes to another part of the sheet along that chord line. A bend and an opened fold are no step. The trailing and leading edges are no step.
- **Plan area**: the level paper as seen from above; paper under other paper counts once. **Span**: its width.
- **Mass**: sheet area times paper weight. **Centre of mass**: of all panels, measured along the plane's axis from the foremost point, as a share of the length. The axis runs along the wing fold.

What the table shows before any flight: the two Collins planes carry their layers under the wing and have a smooth upper side; the classic dart and The Basic have one step on the upper side. The Flying Leaf has its centre of mass at 47.4 % of its length, The Basic at 52.5 %: the weight that Ita says he added to the nose is in the fold.

## Firmness

Every expectation from a source carries the code of the survey for how firm the statement is:

| Code | Meaning | Entries in this batch |
|---|---|---|
| R | a record or a contest with a known thrower | 0 |
| M | a measurement with a stated method | 0 |
| S | a number from a site without a stated method | 0 |
| C | the author's claim in words | 11 |
| H | a hint: our reading of a design remark | 3 |
| P | no source: physics gives the direction (constructions only) | 18 |

No book gives a throw speed, a glide ratio, a distance or an elevator angle for any of these planes. The batch can therefore test the class of a flight and the order between planes, not measured numbers.

## How the words of a source become a test

One table for all planes, written before the flights. It follows the survey of 2026-12-11, section 5.

| Words of the source | Throw | What the model must give |
|---|---|---|
| "glides", "a flat toss", "toss it", "flies well" after a test toss | 5 m/s, level, from 1.8 m | the class glide, or one stall with a recovery; the speeds the plane takes include 4 to 6 m/s |
| "a dart", "built for speed", a distance plane | 9 m/s, 10° up, from 1.8 m | the class glide; the fastest throw it takes is 8 m/s or more; a release error of 3° banks it by less than 30° |
| "not suited to strong throws" | 15 m/s, 10° up, from 1.8 m | a loop, a tumble, repeated stalls or a folded-up plane; the fastest throw it takes is below 10 m/s |
| "stalls and tumbles", balance too far back | none | the verdict tail-heavy; its cure must not get that verdict |
| "A is more of a glider than B", "competes with B" | none | the best glide ratio in that order |
| "faster", "built for speed" against a glider | none | the glide speed in that order |
| "weight added to the nose" | none | the static margin in that order |

The release height of 1.8 m is the default of the flight model; Collins says "shoulder height". The plane is released at its trim angle of attack, or at 5° if it has none, with level wings.

## The trim rule

The books describe planes that were test-flown and adjusted. Collins tells the reader to adjust the Very Easy; Toda and Dewar tell the reader to bend the rear edge of the wing up "a little". No book gives an amount. A test that trimmed each plane toward its expected flight would prove nothing, so the trim follows a rule that is written here, before the flights:

1. Each book plane's program holds two bends at 0°: the elevator, one on each wing, behind the line from the rear end of the wing fold to the point of the wing tip 20 mm ahead of its rear corner. This is the place of the elevator on the presets.
2. The test bends both by the same angle. It tries the rises 0, 0.5, 1.0, … up to 4.0 mm of the rear corner of the wing tip, in this order.
3. It takes the first rise at which the flight model's verdict on the balance is "balanced".
4. If no rise gives that verdict, the plane has no trim by the rule. Every expectation on it that asks for the trimmed plane is then a miss.

The angle for a rise follows from how far the rear corner lies from the bend line:

| Plane | Corner to bend line, mm | Angle for 0.5 mm | Angle for 4 mm |
|---|---|---|---|
| `very_easy` | 22.6 | 1.3° | 10.2° |
| `javelin` | 21.1 | 1.4° | 10.9° |
| `flying_leaf` | 19.5 | 1.5° | 11.9° |
| `icarus` | 18.7 | 1.5° | 12.3° |

`Plane::with_elevator` builds the program for a rise. The fold test checks that every rise of the rule gives a plane that folds, stays its own mirror image, and has both rear corners up by that rise (`the_trim_rule_bends_every_elevator_up`).

Each expectation says which plane it means: **as folded** (the file as it is; for a book plane the elevator at 0°) or **by the rule**. The constructions are always as folded: they keep the 6° of the preset, which is the point of comparing them with it.

## The expectations

### Book planes

| Plane | The source says | Code | Trim | The test asks | A miss is |
|---|---|---|---|---|---|
| `very_easy` | Tossed flat from shoulder height, it glides: the plane to learn to throw and adjust on (Collins, chapter 4, introduction and step 14; the throw in chapter 2) | C | by the rule | class from the toss | any class but a glide or one stall with a recovery |
| `very_easy` | The same | C | by the rule | the speeds it takes | a speed between 4 and 6 m/s that it does not take |
| `very_easy` | A "higher-performance" design, made to compete with the Nakamura lock (introduction) | C | as folded | best glide ratio against `nakamura_lock` | a best glide ratio below the preset's |
| `javelin` | A distance plane, close to a dart (introduction, step 12) | C | by the rule | class from the firm throw | any class but a glide |
| `javelin` | "Built for speed" (step 12) | C | by the rule | fastest throw it takes | below 8 m/s |
| `javelin` | A dart flies straight (introduction) | H | by the rule | bank after a release error of 3° | 30° or more |
| `javelin` | Too much of a dart and not enough of a glider to take the record, which Suzanne took (introduction) | C | as folded | best glide ratio against `suzanne` | not below the preset's |
| `javelin` | Built for speed, where Very Easy is built to glide | H | by the rule | glide speed against `very_easy` | not above it |
| `flying_leaf` | Ita's answer to The Basic, with weight added to the nose (introduction) | C | as folded | static margin against `the_basic` | not above the preset's |
| `flying_leaf` | The Basic stalls and tumbles because its balance lies too far back; this plane is the cure (introduction, with the chapter on The Basic) | H | as folded | verdict on the balance | tail-heavy |
| `icarus` | It "flies well"; the book's test throw is a toss straight forward (page 44; page 26) | C | by the rule | class from the toss | any class but a glide or one stall with a recovery |
| `icarus` | The same | C | by the rule | the speeds it takes | a speed between 4 and 6 m/s that it does not take |
| `icarus` | It is not suited to strong throws (page 44) | C | by the rule | class from the strong throw | a glide, or any class but a loop, a tumble, repeated stalls or a folded-up plane |
| `icarus` | The same | C | by the rule | fastest throw it takes | 10 m/s or more |

### Constructions

All as folded, all against the classic dart or the next smaller step of the same change.

| Planes | Physics says | The test asks | A miss is |
|---|---|---|---|
| Nose folded back by 20 mm, then 40 mm | The fold takes plan area from the front and leaves the centre of mass nearly where it was. So the centre of mass lies further ahead of the point where added lift acts, and the plane balances at a smaller angle of attack. | static margin: dart < 20 mm < 40 mm; trim angle: dart > 20 mm > 40 mm (4 entries) | any pair in the other order or equal |
| Dihedral 10°, 20°; anhedral 10° | A wing tilted up meets the air at a larger angle on the side the plane slips toward, so that side rises and the plane turns back into its path. | sideslip stiffness: anhedral < dart < 10° < 20° (3 entries) | any pair in the other order or equal |
| Dihedral 20° | Tilted wings show less plan area from below and their lift leans inward. | stall speed not below the dart's (1 entry) | a lower stall speed |
| Wide and narrow wing | The weight is the same, so the stall speed goes with one over the square root of the plan area: 0.873 and 1.162 times the dart's. | stall speed ratio 0.80 to 0.95 (wide), 1.08 to 1.25 (narrow) (2 entries) | a ratio outside the band |
| Wide and narrow wing | The same sheet rubs on the air; the drag that comes with lift falls with the square of the span. | best glide ratio: narrow < dart < wide (2 entries) | any pair in the other order or equal |
| Keel corner 10, 20, 30 mm | The wings, the bends and the weight are the dart's; the centre of mass moves 0.12 mm at most. | glide speed within 2 % of the dart's (3 entries) | more than 2 % away |
| Keel corner 10, 20, 30 mm | The corner takes side area from the rear end of the keel, farthest behind the centre of mass, and lays it further forward. | yaw stiffness: dart > 10 mm > 20 mm > 30 mm (3 entries) | any pair in the other order or equal |

Counted by kind: 5 ask for a class or a verdict, 17 for an order between two planes, 10 for a number with a unit (a band of speeds, a bound or a ratio).

### Statements that are no expectations

Five statements are notes in `expectations.rs`, each with the reason:

- Very Easy, "great flights": no throw and no measure.
- Javelin, enough wing area "to float a bit": no measure and no plane to compare with.
- The Flying Leaf, thrown hard with an exaggerated dihedral, "sometimes" a long, slow flight: the source says that the outcome varies and gives no angle.
- The Flying Leaf, wings bigger or smaller: nothing about the plane as the pictures fold it.
- Icarus, fun outdoors and gone if the wind catches it: the test has no wind and one release height.

Two papers hold measured numbers for planes that are presets: Miller 2021 (speeds of five planes, among them the Basic Dart, The Basic and The Stable) and Loh 2022 (distances of the dart and of Suzanne, before and after trimming). They are not in this corpus. The presets are seen, and the model's numbers for them are already in the docs, so nothing about them can be written "before the flights". Neither paper gives a release speed.

## The rule for the test

1. The expectations were written before the flights. The git history shows it: the commit that adds this page holds no flight of these planes.
2. The test flies every plane once per throw of its entries and decides each entry by its typed claim. It reports each entry as a hit, a miss or not decided.
3. **Not decided** is for an entry that asks for a number the model does not give for that plane, such as the glide speed of a plane without a balance. The report says why. Not decided is not a hit.
4. **A miss is reported, never tuned away.** No constant of the model, no trim and no band of an entry is changed to turn a miss into a hit.
5. **No constant is changed with these planes in view.** If one ever is (a plane's flights are looked at while a constant, a trim or a band is chosen), that plane moves to the list of seen planes on this page, with the date and the constant, and its entries no longer count.
6. An entry that is wrong about its source is corrected here with the date and the reason, and the correction is reported beside the result.
7. A change to a fold program after the flights is a new plane: the old result stays in the report.
8. **A moved verdict.** When a later change of the model moves a verdict, the table of 2026-12-12 stays as it is. A new table with the date and the commit of the change goes beside it, with every entry. The same commit updates `RECORDED` in `held_out.rs`. Rule 5 applies: a change chosen with these planes' numbers in view makes them seen, and their entries no longer count.

## The flights of 2026-12-12

**Outcome.** Of the 32 expectations, 22 are hits, 8 are misses and 2 are not decided. The constructions hit 16 of 18. The book planes hit 6 of 14, miss 6 and leave 2 not decided. Five of the six misses of the book planes and both entries that are not decided have one cause: the trim rule stops at the first rise at which the model calls the plane balanced, and there the model gives each book plane a fast, steep glide at the edge of its balance ([below](#the-book-planes-at-the-first-balanced-rise)). No constant, trim, band, entry or fold program was changed.

### How the planes were flown

The program that flies an entry is `flight.rs` in the test folder:

- It builds the plane as folded, or, for the trim rule, the program of each rise in turn until the model calls one balanced.
- It reads the numbers from `FlightModel::handling` with the default air and parameters.
- For a class it throws the plane as the throw screen's stiff paper flies it: through `simulate_paper` with the bending model that `paper-cli` builds, so a plane can fold up. The release is at the trim angle of attack, or at 5° for a plane without one, with level wings and no error. The class is that of `FlightReport::new`.
- The **best glide ratio** is the greatest lift over drag of the polar at 5 m/s, from 0° to the stall angle in steps of 0.5°. 5 m/s is the speed of a toss and of the polars on the [flight page](README.md#what-the-model-can-reach).
- A plane compared with takes the entry's trim if the trim rule can set it, otherwise it is as folded. This matters for entry 8 only: Very Easy is trimmed by the rule there too.

Three choices were written into the program before any plane of the corpus flew:

- **Takes the speeds.** A plane that glides but takes no speed gently has the empty set of speeds: a miss. A plane without a glide has no set: not decided.
- **Fastest throw.** A plane that takes no speed has no fastest throw: not decided.
- **A plane compared with** that the trim rule cannot trim has no number: not decided.

Before the corpus flew, the program decided 19 entries about the presets the way the crate's tests and the flight page give them (`seen.rs`), and it was committed in that state (commit 5a3941c, "freeze"). It was not changed after the corpus flew. What git can show: the freeze commit holds no number and no verdict of a corpus plane. What it cannot show: in that commit the test that flies the corpus was not marked `#[ignore]`, so an unfiltered run of the test program before the commit would have flown the corpus without printing anything; the raw output of the flights was written 10 s after the commit. Those 19 entries did not cover every kind that the corpus uses (review R29). On 2026-12-12, after the flights, `seen.rs` gained 8 entries for the kinds that were missing: the relation "not below" (corpus entries 3 and 22), the stall speed (22 to 24) and the sideslip stiffness (19 to 21), each with a hit and a miss; a ratio outside its band (23, 24, 27 to 29); and a plane that takes speeds, but not the ones asked (2, 12). Their expected verdicts come from the flight page or from `paper-cli`, read before the entries ran. The program decided all 8 as expected, without a change. The trim of a plane compared with (entry 8) can only be shown on the book planes of the corpus, which alone have the rule's elevator; a test of 2026-12-12, after the flights, shows it there. The test `the_corpus_flies_as_recorded` prints the table below and fails if a verdict moves. The tool `print_the_numbers_behind_the_decisions` prints the numbers that this section quotes.

### Every entry

The trim column says which plane was flown. "Elevator up 1.0 mm" means that the rear corners of both wing tips are bent up by 1.0 mm. The codes are those of [Firmness](#firmness).

| # | Plane | Code | Trim | The claim | The model gave | Verdict |
|---|---|---|---|---|---|---|
| 1 | `very_easy` | C | elevator up 1.0 mm | class from 5 m/s, 0° up: Glide or StallAndRecovery | Glide | Hit |
| 2 | `very_easy` | C | elevator up 1.0 mm | takes 4 to 6 m/s | it takes no speed: its path dips by more than 30° even from its level speed | Miss |
| 3 | `very_easy` | C | as folded | best glide ratio not below `nakamura_lock` | 3.45 against 3.73 | Miss |
| 4 | `javelin` | C | elevator up 2.0 mm | class from 9 m/s, 10° up: Glide | Glide | Hit |
| 5 | `javelin` | C | elevator up 2.0 mm | fastest throw it takes from 8 to 60 | it takes no speed: its path dips by more than 30° even from its level speed | NotDecided |
| 6 | `javelin` | H | elevator up 2.0 mm | bank after a release error of 3° from 0 to 29.9 | 6.2° | Hit |
| 7 | `javelin` | C | as folded | best glide ratio below `suzanne` | 3.19 against 3.49 | Hit |
| 8 | `javelin` | H | elevator up 2.0 mm | glide speed above `very_easy` | 7.95 m/s against 8.29 m/s | Miss |
| 9 | `flying_leaf` | C | as folded | static margin above `the_basic` | -11.3 % of the length against -12.4 % of the length | Hit |
| 10 | `flying_leaf` | H | as folded | verdict Balanced or NoseHeavy | Balanced | Hit |
| 11 | `icarus` | C | elevator up 0.5 mm | class from 5 m/s, 0° up: Glide or StallAndRecovery | Dive | Miss |
| 12 | `icarus` | C | elevator up 0.5 mm | takes 4 to 6 m/s | it takes no speed: its path dips by more than 30° even from its level speed | Miss |
| 13 | `icarus` | C | elevator up 0.5 mm | class from 15 m/s, 10° up: Loop or Tumble or RepeatedStalls or FoldedUp | Glide | Miss |
| 14 | `icarus` | C | elevator up 0.5 mm | fastest throw it takes from 0 to 9.99 | it takes no speed: its path dips by more than 30° even from its level speed | NotDecided |
| 15 | `dart_nose_folded_20` | P | as folded | static margin above `classic_dart` | 4.8 % of the length against 4.0 % of the length | Hit |
| 16 | `dart_nose_folded_40` | P | as folded | static margin above `dart_nose_folded_20` | 4.3 % of the length against 4.8 % of the length | Miss |
| 17 | `dart_nose_folded_20` | P | as folded | trim angle below `classic_dart` | 4.8° against 5.0° | Hit |
| 18 | `dart_nose_folded_40` | P | as folded | trim angle below `dart_nose_folded_20` | 5.1° against 4.8° | Miss |
| 19 | `dart_dihedral_10` | P | as folded | sideslip stiffness above `classic_dart` | 3.152e-4 m³ against 2.173e-4 m³ | Hit |
| 20 | `dart_dihedral_20` | P | as folded | sideslip stiffness above `dart_dihedral_10` | 3.216e-4 m³ against 3.152e-4 m³ | Hit |
| 21 | `dart_anhedral_10` | P | as folded | sideslip stiffness below `classic_dart` | 1.266e-4 m³ against 2.173e-4 m³ | Hit |
| 22 | `dart_dihedral_20` | P | as folded | stall speed not below `classic_dart` | 2.24 m/s against 1.94 m/s | Hit |
| 23 | `dart_wing_wide` | P | as folded | stall speed 0.8 to 0.95 times `classic_dart` | 1.67 m/s against 1.94 m/s, ratio 0.861 | Hit |
| 24 | `dart_wing_narrow` | P | as folded | stall speed 1.08 to 1.25 times `classic_dart` | 2.30 m/s against 1.94 m/s, ratio 1.188 | Hit |
| 25 | `dart_wing_wide` | P | as folded | best glide ratio above `classic_dart` | 3.78 against 3.33 | Hit |
| 26 | `dart_wing_narrow` | P | as folded | best glide ratio below `classic_dart` | 2.90 against 3.33 | Hit |
| 27 | `dart_keel_corner_10` | P | as folded | glide speed 0.98 to 1.02 times `classic_dart` | 6.94 m/s against 6.95 m/s, ratio 0.999 | Hit |
| 28 | `dart_keel_corner_20` | P | as folded | glide speed 0.98 to 1.02 times `classic_dart` | 6.93 m/s against 6.95 m/s, ratio 0.998 | Hit |
| 29 | `dart_keel_corner_30` | P | as folded | glide speed 0.98 to 1.02 times `classic_dart` | 6.93 m/s against 6.95 m/s, ratio 0.998 | Hit |
| 30 | `dart_keel_corner_10` | P | as folded | yaw stiffness below `classic_dart` | 1.421e-4 m³ against 1.783e-4 m³ | Hit |
| 31 | `dart_keel_corner_20` | P | as folded | yaw stiffness below `dart_keel_corner_10` | 9.038e-5 m³ against 1.421e-4 m³ | Hit |
| 32 | `dart_keel_corner_30` | P | as folded | yaw stiffness below `dart_keel_corner_20` | 3.492e-5 m³ against 9.038e-5 m³ | Hit |

### Counts

| Entries | Hits | Misses | Not decided |
|---|---|---|---|
| All 32 | 22 | 8 | 2 |
| Book planes, 14 | 6 | 6 | 2 |
| Constructions, 18 | 16 | 2 | 0 |
| A class or a verdict, 5 | 3 | 2 | 0 |
| An order between two planes, 17 | 13 | 4 | 0 |
| A number with a unit, 10 | 6 | 2 | 2 |
| Code C (the author's claim), 11 | 4 | 5 | 2 |
| Code H (a hint), 3 | 2 | 1 | 0 |
| Code P (physics), 18 | 16 | 2 | 0 |

### The misses

Each paragraph says what the source or physics says, what the model did, and what can be said about the cause. "Checked" means that the numbers quoted show it; "guess" means that nobody checked it.

#### The book planes at the first balanced rise

Entries 2, 8, 11, 12 and 13 are misses; entries 5 and 14 are not decided.

**What the sources say.** Collins tells the reader to adjust the Very Easy; Toda and Dewar tell the reader to bend the rear edge of the wing up "a little". No book gives an amount. The trim rule therefore takes the first rise at which the model calls the plane balanced.

**What the model did (checked).** With flat wings the model calls Very Easy, Javelin and Icarus nose-heavy: they balance near 0°, and Very Easy and Javelin have no glide there, Icarus one 73° steep. The rule stops at 1.0 mm for Very Easy, 2.0 mm for Javelin and 0.5 mm for Icarus. There each plane glides 26.5° to 27.9° below the horizon at 8.0 to 9.1 m/s, just inside the 30° that the verdict "balanced" allows. A level throw at its level speed then dips by more than 30° before the plane finds its glide, so the model says that the plane takes no speed. "Takes no speed" means exactly this: the crate tries the level speed only, because the dip is smallest near it, and tries no other speed if that throw is not gentle (`handling/phugoid.rs`, `Response::speed_multiples`). That is the crate's convention, which The Basic shares, and it is the harsher reading: it makes entries 2 and 12 misses, not entries that are not decided. More elevator gives slower, flatter glides and a range of speeds:

| Rise | Very Easy: glide, speeds it takes | Javelin: glide, speeds it takes | Icarus: glide, speeds it takes |
|---|---|---|---|
| 0.5 mm | 10.6 m/s, 41° down; nose-heavy | 12.3 m/s, 54° down; nose-heavy | **9.1 m/s, 27° down; none** |
| 1.0 mm | **8.3 m/s, 28° down; none** | 10.3 m/s, 38° down; nose-heavy | 7.4 m/s, 21° down; 6.1 to 9.6 m/s |
| 2.0 mm | 6.3 m/s, 21° down; 5.2 to 8.2 m/s | **8.0 m/s, 27° down; none** | 5.9 m/s, 18° down; 4.5 to 8.2 m/s |
| 3.0 mm | 5.3 m/s, 19° down; 4.2 to 7.2 m/s | 6.8 m/s, 23° down; 6.7 to 7.4 m/s | 5.2 m/s, 18° down; 4.0 to 7.1 m/s |
| 4.0 mm | 4.8 m/s, 19° down; 3.8 to 6.4 m/s | 6.0 m/s, 21° down; 5.3 to 7.4 m/s | 4.8 m/s, 18° down; 3.8 to 6.5 m/s |

The rise of the rule is in bold. What follows for each entry (checked):

- **2 and 12**, "takes 4 to 6 m/s": at the rise of the rule the plane takes no speed. Very Easy takes the whole band at 4.0 mm (3.8 to 6.4 m/s), Icarus from 3.5 mm on (3.9 to 6.8 m/s); one step lower both start at 4.0 m/s, rounded.
- **11**, Icarus tossed at 5 m/s: its glide is 9.1 m/s fast, and a toss at a little more than half of that dives into the floor after 4.0 m. From 1.0 mm on the same toss is a glide.
- **13**, Icarus thrown at 15 m/s: 1.6 times the speed at which it flies level, and it glides 19.7 m. The stiffness check does not fold it up. From 2.5 mm on the same throw loops, which the entry counts as a hit.
- **8**, Javelin "built for speed" against Very Easy: the rule gives Javelin twice the rise of Very Easy, and more elevator means a slower glide. At the same rise, from 2.0 to 4.0 mm, Javelin glides faster than Very Easy at every rise (8.0 against 6.3 m/s at 2.0 mm).
- **5 and 14**, the fastest throw: the plane takes no speed, so the model gives no fastest throw. At the rises where it takes speeds, Javelin's fastest is 7.4 to 7.6 m/s, below the 8 m/s of entry 5; Icarus' is 6.5 to 9.6 m/s, below the 10 m/s of entry 14.

**The cause.** The rule takes the plane at the edge of its balance, and the model's bound of 30° puts that edge at a glide that is fast and steep (checked). Whether the real planes need 3 mm of rise, an elevator bent by 8° to 9°, before they take a toss, as the model says, is not known. It is a **guess** that the model makes these planes more nose-heavy than real ones; the classic dart needed a bend of 2.1 mm in the model too ([the trim of the presets](README.md#the-trim-of-the-presets)). Measurement 1 below would settle it for the Very Easy: the up-bend after adjusting, and the speeds of its throws.

The flights at every rise are now in view. A trim rule chosen after this page would be chosen with them in view, and by rule 5 the four book planes would then move to the seen planes.

#### Very Easy against the Nakamura lock

Entry 3 is a miss.

**What the source says.** Collins designed the Very Easy as a higher-performance plane to compete with the Nakamura lock. A contest is won on distance or time aloft; the entry asks for the best glide ratio as the number that stands for both.

**What the model did (checked).** Very Easy, as folded, reaches 3.45 at 9.0°; the Nakamura lock reaches 3.73 at 8.5°. The two carry nearly the same lift there (lift coefficient 0.235 and 0.238). The drag of Very Easy is higher (drag coefficient 0.0683 against 0.0636), and the drag that comes with lift is the same (0.0269 against 0.0268 from the lattice). The difference lies in three parts: friction of the level paper (0.0211 against 0.0197), the upright surfaces (0.0094 against 0.0079) and the vortices along the side edges (0.0109 against 0.0091).

**The cause.** The model gives Very Easy more drag that does not come from its lift (checked). Why its level paper rubs more per plan area, and why its upright surfaces cost more, was not checked. A **guess**: its keel is larger for the size of its wing.

#### The nose folded back by 40 mm

Entries 16 and 18 are misses; entries 15 and 17, the 20 mm fold against the dart, are hits.

**What physics says.** The fold takes plan area from the front and leaves the centre of mass nearly where it was. The entries took the centre of the plan area as the place where added lift acts: it moves back by 0.90 mm and 3.36 mm, the centre of mass by 0.14 mm and 1.11 mm. So the expected effect of the 40 mm fold over the 20 mm fold is about 2 mm on a plane 273 mm long.

**What the model did (checked).** The centre of mass leads the neutral point of small angles by 12.5 mm on the dart, 14.1 mm with the 20 mm fold and 11.9 mm with the 40 mm fold (4.0 %, 4.8 % and 4.3 % of the length). The trim angle follows the same order: 5.02°, 4.77° and 5.06°.

**The cause.** The model's neutral point comes from the vortex lattice, not from the centre of the plan area, and for the 40 mm fold it lies 0.6 mm closer to the centre of mass than on the dart (checked). Why it moves forward was not checked. A **guess**: the folded-back flap and the blunter front edge make the lattice put more of the added lift near the front than the plan area does.

### Corrections of entries

None. No entry was found wrong about its source (rule 6). The sources were not read again for this round.

### What the result says about request 128

**In short:** the test shows neither that the model generalises nor that it fails to. Measurement 1 below, a measured flight of an unseen plane, is the first thing that could.

**The constructions: 16 of 18 hits, a check of the code, not of the model.**

- The expected directions are the first-order physics that the model itself is built from. Lift comes from plan area, the drag that comes with lift falls with the span, a tilted wing rolls, and side area behind the centre of mass turns the nose.
- Several hits are close to identities:
  - the stall speed of the wide wing is 0.861 times the dart's, against 0.873 from the formula that set the band;
  - the keel corner leaves the wings untouched, and the glide speed stays within 0.2 %;
  - taking keel area from the rear lowers the yaw stiffness.
- Any correct code of the same physics would hit these entries, whether or not it predicts real paper planes. So 16 of 18 says that the code follows changes of geometry as it means to. It is not evidence that the model predicts held-out planes.
- The nose folds are the only entries where the model's lattice and the entries' plan-area reasoning disagree on the outcome. There the two misses may as well be the entries' crude physics: an effect of about 2 mm, read from the centre of the plan area, not from a lattice.

**Two hits of the constructions come about otherwise than their entries say (checked):**

- **Entry 20 hits through the yaw stiffness, not through the roll.** The sideslip stiffness is the yaw part `N cos α` less the roll part (`handling/mod.rs`, `Handling::sideslip_stiffness`). From 10° to 20° of dihedral:
  - the roll part falls from 1.03e-4 to 0.80e-4 m³;
  - the yaw stiffness `N` rises from 2.13e-4 to 2.42e-4 m³.

  So the sum grows, from 3.15e-4 to 3.22e-4 m³, although the roll that the entry describes shrinks. Entries 19 and 21 do go mostly through the roll part: +0.40e-4 m³ on the dart, +1.03e-4 at 10° of dihedral, −0.41e-4 at 10° of anhedral.
- **Anhedral lowers the stall speed.** This is not an entry, only context. At 10° of anhedral the stall speed is 1.88 m/s against the dart's 1.94 m/s. The argument for entry 22 (tilted wings show less plan area from below) predicts no drop for a wing tilted down either.

**The book planes: 6 of 14 hits, and the hits carry less than the count says.**

- **Entry 10 cannot miss in a way that tells anything.** The model calls The Basic itself balanced, with its centre of mass 12.4 % of the length behind the neutral point (`seen.rs`), so The Basic would pass entry 10 too.
- **Entry 9 hits by 1.1 % of the length.** The static margin is −11.3 % against −12.4 %, with both centres of mass more than 11 % behind their neutral points.
- **Entries 1 and 4 hit on the class "Glide" for steep flights.** The flights end 38° and 36° below the horizon; Very Easy's toss covers 4.28 m. At the same trim, entry 2 says that Very Easy takes no speed.
- All four hits are fair under the readings fixed before the flights, but they are weak.
- **The trim rule.** Seven of the eight other entries depend on it. At a rise of 4.0 mm, beyond the rule, six of the seven would be hits and entry 5 a miss (checked above). That is no result, because the rule was fixed first. The result cannot tell the model's error from the rule's.

**No entry is a measured number.** Every entry has the code C, H or P. So the test says nothing about distances, speeds or glide ratios of real held-out planes.

With 32 entries, a share of hits is a coarse measure, and the shares above belong to this batch only.

## What the test needs that does not exist

- **The roll torque per sideslip as its own value.** The effect of dihedral is inside `Handling::sideslip_stiffness`, together with the yaw torque and the moments of inertia. The dihedral entries use that sum.
- **A fold-only mode of `paper-cli`: built.** `paper-cli --preset <name> --export-fold <path>` (or `--program <file>`) folds the plane and writes its crease pattern as a FOLD file without flying; the path `-` is standard output ([README of `paper-cli`](../../crates/paper-cli/README.md#crease-pattern)). It writes the crease pattern only, not the shaped plane (angles, layer heights, mass), so the table of this round, made with `print_the_table` and `show_one_program`, still needs those tools.
- **Bend angles from outside the file.** `paper-cli` flies a program file as it is. The trim rule changes the angle of two bends; `Plane::with_elevator` does that in Rust.
- **A bend that ends on an opened fold.** The fold engine refuses it. Without it, a plane with winglets or tip fins has no elevator (The Floater, Stretch Lock, The Relay, The Cadillac).
- **Laying one flap over another.** Where the second of two overlapping flaps lies under the tip of the first, a fold of all layers takes that tip along (The Floater).
- **Expectations as data files.** They are a Rust table. A RON file would need `ron` among the dev-dependencies of `paper-flight`.

## What the owner can measure

The books give no numbers. Three measurements would add some; the set-up is that of [measurements.md](measurements.md), experiment 5: two marks 1 m apart on the wall, the phone side-on on a stand, slow motion, the release height and the landing point measured. Before the throws: weigh the plane, find its centre of mass on a needle and thread, photograph it from the front for the dihedral and from the side with a ruler at a wing tip for the elevator.

1. **Very Easy: five gentle level tosses and five firm level throws.** From the film: release speed, glide angle and speed on the straight part, time and distance. This turns Collins' claim into a glide ratio and a range of speeds for a held-out plane. Thrown in one session with the Nakamura lock, it also settles the order between the two.
2. **The classic dart, experiment 5 as written.** A seen plane, but release speeds with distances would turn the numbers of four sources into throws that the model can repeat.
3. **A sheet with its front edge folded over 0, 8, 11 and 14 times by 10 mm, three gentle releases each.** From the film: tumble, swoop, glide or dive, and the glide angle. This repeats the map of Li et al. at paper size and with a thick folded nose.

If only one: the first. It is the only one that gives a number to a plane the model has never seen. The weight, the centre of mass and the photos of the folded Very Easy would also settle three uncertain points of its program: the paper weight, the dihedral and the up-bend after adjusting.
