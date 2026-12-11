# Weaknesses, ranked

Every known weakness of the program on `main`, one row each, ranked by importance and by how feasible a fix is. The rule that asks for this list and the scales are in [the plan, "How the plan chooses its work"](ROADMAP.md#how-the-plan-chooses-its-work) ([request 125](REQUESTS.md)): **importance** 1 = wrong or broken in normal use, 2 = visible in normal use but the program still does its job, 3 = rare cases or only a reader of the code; **feasibility** A = one round of one agent with a known cause, B = several rounds or an unknown cause, C = needs a new method or a measurement that does not exist.

Compiled on 2026-12-11 against `main` at 7b953c0 by a read of the requests log, the reviews, the known limits in the docs and the code. A row leaves the list when its fix is on `main` and checked; a new weakness gets a row when it is found. The fix rounds take their order from this list.

Sources are abbreviated: "row N" is a row of [REQUESTS.md](REQUESTS.md); R13 to R16, H7, P1, M1, L1, L2, F2 to F4, T2, T4, P4d, G4, G5, FX4, W4, W5, S6, Z, RF-fold, RF-app, RF-flight2 are reports of reviews and rounds in `.claude/reports/` (not in git; finding numbers after "#"); "A1 #n" is a finding of the docs audit of 2026-12-11; "limit N" is known limit N of [flight, D13](flight/README.md); TRY-IT is [TRY-IT.md](TRY-IT.md), "Known to be weak". "In work" means a running round will close the row.

## Counts

107 rows (105 when compiled, three added since: rows 106 to 108; row 1, the two halls, left the list with bundle 3 on 2026-12-11; the numbers of the other rows stay).

| Rank | 1A | 1B | 1C | 2A | 2B | 2C | 3A | 3B | 3C |
|---|---|---|---|---|---|---|---|---|---|
| Rows | 5 | 0 | 1 | 20 | 21 | 11 | 20 | 20 | 9 |

| Area | Rows | of them rank 1 | rank 2 |
|---|---|---|---|
| throw screen | 20 | 4 | 13 |
| flight model | 16 | 0 | 7 |
| fold screen | 14 | 0 | 14 |
| tests and tools | 12 | 0 | 0 |
| gallery and saving | 11 | 1 | 5 |
| look | 10 | 0 | 6 |
| bending | 9 | 1 | 5 |
| browser | 5 | 0 | 2 |
| docs | 5 | 0 | 0 |
| fold engine | 5 | 0 | 0 |

No row is 1B: every rank-1 row either has a known cause and a round (1A) or needs a new method (1C). Most 1A and 2A rows are already in work or planned in step 2 of the roadmap.

## The list

| # | Weakness | What one sees | Area | Sources | Importance | Feasibility | State | For a C: what turns it into a B |
|---|---|---|---|---|---|---|---|---|
| **1A** | | | | | | | | |
| 2 | The step tabs open the plane opened before, not the plane on the page; no main button there | The owner picked The Basic, pressed Throw and got the blank sheet; "Fold it step by step" and "Throw it" hard to find | gallery and saving | row 90 | 1: opens the wrong plane | A: cause confirmed in the log (11:50:32) | in work: round "plane page and saving" | |
| 3 | "Throw again" does not reset; the loop set up, fly, timeline, repeat is unclear | "when I click throw again it doesn't reset it"; reset by a click in the scene is hard to find; no button to repeat the last throw roughly | throw screen | rows 83, 84 | 1: a main control does not do what it says | A: one round, the screen's own code | planned: step 2, round "throw loop" (starts when bundle 3 is merged) | |
| 4 | No zoom and no turning of the camera on the throw screen | "zoom doesn't seem to work here"; no way to rotate the view | throw screen | row 86 | 1: zoom does not work | A | planned: round "throw loop" | |
| 5 | Parts of the throw panel move under the pointer | "the panel somehow jumps around my mouse" while typing the tilt | throw screen | row 87; L1 (five places left); D80 "Limits"; F2 | 1: clicks land on the wrong control | A: the places are listed in L1 | partly fixed (L1, D80: the scan's line and the row of marks); the rest planned: round "throw loop", the rule goes into `docs/interface/` | |
| 6 | The speed slider offers speeds at which the bending model does not converge | A bending dart at 30.5 m/s bends 85° and flies a chaotic path ("very chaotic curve"); at 27 m/s the landing moves 1.1 m with the step size | throw screen | row 80; H7 (a), (c); R16; STATUS `Now` | 1: the owner saw an artefact as a flight | A: cap the slider (`range::SPEED`, 2 to 35 m/s) and aim and hold (`Strength::Hard`, 27 m/s) at 25 m/s, as H7 proposes | planned: round "throw loop" (STATUS `Now`: "the speed's upper end 25 m/s") | |
| **2A** | | | | | | | | |
| 7 | Saving does not ask for a name | Every saved plane is "My plane" | gallery and saving | row 92 | 2 | A | in work: round "plane page and saving" | |
| 8 | Rename only on a saved plane's page | No rename in the normal view | gallery and saving | row 93 | 2 | A | in work: round "plane page and saving" | |
| 9 | No quit button | "Need a button to quit out of course" | gallery and saving | row 91 | 2: the window can still be closed | A | in work: round "plane page and saving" | |
| 10 | Enter does not make the fold | Folding needs a click on "Fold" | fold screen | row 96 | 2 | A | in work: round "fold screen tools" | |
| 11 | The tools sit in a bottom bar | The owner does not like the bar; wants free buttons over the view, labels switchable later | fold screen | row 99 | 2 | A | in work: round "fold screen tools" | |
| 12 | Reverse fold and tuck are hard to find | "How can I make the more advanced reverse and tuck folds? That's a part I didn't see"; edge to edge found late | fold screen | rows 97, 98 | 2: the moves exist, behind "Plain fold" | A | in work: round "fold screen tools" | |
| 13 | What a drag does is unclear | Point to point folded the sheet across where the owner expected a crease; 24 refused lines in two minutes, most "No flaps on the other side match this fold" | fold screen | rows 95, 110 | 2: the owner got there, slowly | A | in work: round "fold screen tools" (the tool says what a drag does; the refusals are read); tutorial: step 7 | |
| 14 | The crease pattern cannot be magnified | Small pattern in a corner | fold screen | row 100 | 2 | A | in work: round "fold screen tools"; editing folds in the pattern is an idea only | |
| 15 | "Bend a corner" works on the flat packet in the Shape step | Hard to imagine where the bend goes | fold screen | row 103 | 2 | A | in work: round "fold screen tools" | |
| 16 | "Balanced" reads as weight only | "I would have thought that balanced only refers to the center of gravity" | fold screen | row 104 | 2 | A: wording | in work: round "fold screen tools" | |
| 17 | The plane does not show which fold a slider moves | The owner thought "Keel" and "Wing angle" were hard coded | fold screen | row 102 | 2 | A | in work: round "fold screen tools" | |
| 18 | The blue ballistic arc is too short | "the blue line just goes straight to the bottom", hard to aim | throw screen | row 81 | 2 | A | planned: round "throw loop" | |
| 19 | The mark "can fold up" comes and goes without a word | "sometimes it shows up, sometimes it doesn't. That looks like a bug" | throw screen | row 88; D77 | 2: correct by D77, but unexplained | A: wording or a line | planned: round "throw loop" | |
| 20 | "No speed makes it glide" for a plane that glided 17 m | The line means a steady glide | throw screen | row 89 | 2 | A: wording | planned: round "throw loop" | |
| 21 | After a hit on the roof or a beam the plane slides through the hall | The rest animation slides it up to 0.3 m outward, through the side wall or an arch | throw screen | R16 #1; STATUS `Now` | 2: visible after a roof hit, common with the arched roof | A: fix named (beams like walls, no outward slide) | planned: round "throw loop" (STATUS `Now`) | |
| 22 | The card says "Hit the ceiling." or "Hit the wall." for hits ahead of the throw line | The hall has no ceiling; the event list names the surface, the card does not | throw screen | R16 #2; H7 "Texts" | 2 | A: `panels.rs` passes the obstacle only for hits behind the line | planned: round "throw loop" (STATUS `Now`) | |
| 23 | The camera can leave the hall near the eaves | The plane sits at the top edge of the frame after a roof hit; the eye can sit above the roof or in an arch | throw screen | R16 #4; H7 "Camera" | 2 | A: the camera's box ignores the roof's shape | planned: round "throw loop" (STATUS `Now`) | |
| 24 | A stiff plane that folds up is drawn unfolded | The card says "Folded up in the air", the picture shows the plane whole | throw screen | TRY-IT throw row; R13 "Guide and docs"; D73 "Why the stiff card names no bend"; W5 follow-up | 2 | A: `Simulation::shape` is `None` for a watched stiff flight; W5 names the accessor to add | **not planned** | |
| 25 | Opening a keel and setting it back still shows "changed" | On the Nakamura lock and Suzanne the name gets ", changed" though nothing changed | fold screen | TRY-IT saving row; T4 "Limit" (the found nose turns by more than 0.1°, the axis is rewritten as `Free`) | 2 | A: cause known (`with_its_nose_found`, `fold_stage/shaping.rs`) | **not planned** | |
| 26 | The mirror line shows only in the crease pattern | With "Mirror" on, the paper shows no line | fold screen | row 26 ("Weak") | 2 | A | **not planned** | |
| **1C** | | | | | | | | |
| 27 | A blank sheet flies like a stiff board | Released, it slides, stalls and tumbles end over end, 10.4 m in 5.5 s; "a real paper would bend and flutter", "wouldn't flip over"; "Paper bends" shows "bent up to 0.0°" | bending | rows 74, 75; limit 7; `docs/flight/model.md` 14.12; `docs/flight/flexible-plane.md` "What the model covers": "Large bending inside one panel" left out; research 16; R15 #4, #6, #7 | 1: the simplest object of the program falls wrong | C: a sheet is one part and the bending model turns parts only at folds; the stiff sheet's mode sits on a border that at least six uncertain numbers flip (R15 #4); linear modes about a glide shape the sheet does not have (R15 #7) | both experiment rounds are done (see "Breaking weaknesses"): the dropped sheet is fixed by one sourced force term (planned: the flight model's first slice); the thrown sheet stays open | The owner's ten drops (measurements, experiment 6); R15's E7 (the chord sum in `aero/strip.rs` on `flat-sheet` and `weighted-plate`); a replay of the owner's logged sheet throw in the real model; full Newton statics of a sheet at 12, 8, 6 mm (bending experiments) |
| **2B** | | | | | | | | |
| 28 | The keel's two walls stand 0.7 mm apart | A gap of 2.4 mm in the middle of the keel at four times the thickness, also behind the nose where only two layers lie | look | row 105; P1 "Remark 105"; ROADMAP step 2; STATUS `Now` | 2 | B: needs heights per region of a stack in `paper-fold`, which changes every preset's mesh | planned: step 2, round "layers that meet" (after bundle 3) | |
| 29 | Wing and keel overlap at the tail; paper through paper at the nose | A lip of about 0.8 mm at the T of the tail | look | row 106; P1 "Remark 106" | 2 | B: wing and keel stacks are lifted apart without each other; the lift must spread through the crease graph | planned: round "layers that meet" | |
| 30 | With bending paper The Basic folds up on a slow toss | 5 m/s, 45° up: folds 1.51 s after release at 3.6 m/s and 4 times its weight, a part bends 55°; stiff paper holds; the bend does not grow steadily with speed | bending | row 65; R13 #1 "Physics doubt"; STATUS `Next` 4; TRY-IT bending row; W4; W5 | 2: only with the switch on; not proven wrong | B: cause unknown | planned: step 3 and slice 4c (R15 #9: the first design had no target for it) | |
| 31 | "Exact values" is unclear; no throw controls in the view | "it is also unclear what exact values does"; sidebar sliders "not very intuitive"; wants a direction ball and a power slider in the scene | throw screen | row 85 | 2 | B: needs a design | planned: round "throw loop" | |
| 32 | A climbing dart looks as if it speeds up | The physics was checked right on 38 throws; the picture misleads | throw screen | row 78 | 2 | B: cause "most likely the camera's own movement", not proven | planned: round "throw loop" | |
| 33 | No lift and drag arrows | No force arrows, in flight or in the replay; `docs/rendering/README.md` D14 describes them as if built | throw screen | row 82; TRY-IT throw row; A1 #54 | 2 | B: design plus `paper-render` | planned: step 2, round "flight insight" | |
| 34 | A wide dart stalls near 29°, measured about 40° | Lift 0.91, 0.85, 0.91 of the measured at 5°, 15°, 20°; greatest 1.07 against 1.36 | flight model | limit 5; `model.md` 13, 14.2; research 14; ignored test `validation.rs:381`; R15 #9, #10 | 2 | B: the measured law exists, but the first design's change failed review (it moves the dart's vortex lift forward) | planned: step 3, slice 4b | |
| 35 | The browser builds the bending model on a plane's first visit and blocks a frame | One frame of 0.3 to 1.0 s on entering the Throw step, also with the switch off; a click on "Throw it" within 0.3 s waits up to half a second | browser | D73 "Limits"; TRY-IT throw and bending rows; W5; R13 #3 (native); R15 #12 | 2 | B: needs work off the frame (no second thread in the browser) or a cheaper build; shares `throw_stage/flight/bending.rs` with the throw loop | planned: slice 4e | |
| 36 | The scan for "can fold up" takes up to 30 s | The Stable with stiff paper: half a minute until its mark stands; the screen does not sleep | throw screen | D77 "Limits"; D80; L1; F2; STATUS `Next` 5 | 2 | B: no way met all three conditions of D80; row 53 allows giving up exact replay where it costs, which would allow a thread | named in STATUS `Next` 5, no round | |
| 37 | With bending paper the tips and the yellow speed lines describe stiff paper | The bending Basic loops at 10 to 14 m/s while the line says it glides; a bending card shows no tip | throw screen | R13 #4; D77 "Bending paper"; `flexible-plane.md` "Open decisions" (report on the stiff shape) | 2 | B: needs a fixed point of bending and trim | **not planned** | |
| 106 | The follow camera looks hectic | It follows every small move of the plane; a tester and the owner named it (the owner also saw the camera seem to speed up, row 85) | throw screen | row 129; row 85 | 2 | B: several algorithms to try on recorded throws, with a measure and three suspected causes in [research page 17](research/17-camera.md) | planned: "Later" in the plan, a camera round after the throw loop; low priority by the owner's word | |
| 38 | The lift jumps 10 % to 22 % when a wing-angle slider passes a threshold | "The player meets it when a shaping slider crosses the threshold" | flight model | `flexible-plane.md` "Findings in the flight model" | 2 | B: measured before D55 and not again; D13's slider row (at most 0.10 per degree after D55) suggests it may be gone | **not planned** | |
| 39 | An earlier step's line cannot be changed | Only delete the step and fold again | fold screen | row 2; TRY-IT fold row; row 100 (editing in the pattern: idea) | 2 | B: later steps hang on landmarks of earlier ones (D7); needs a design | **not planned** | |
| 40 | The Shape step does not show the stiffness check | No sag warning, no readout while a slider moves; `docs/folding/README.md` and `docs/interface/README.md` describe one | fold screen | rows 15, 30; A1 #29, #50 | 2 | B | **not planned** | |
| 41 | The preview of a reverse fold shows only arrows and dashed outlines | Hard to see what the fold will do | fold screen | TRY-IT tucks row; STATUS `Next` 3 | 2 | B: needs a design | named in STATUS `Next` 3, no round | |
| 42 | The Heavy-Nosed plane's sideways path cannot be trusted | With either paper | flight model | TRY-IT bending row; FX4 "What stays weak" | 2: a gallery plane | B: cause not stated | **not planned** | |
| 43 | Suzanne's wing fold ends 19 mm too high at the tail | 72.5 % of the tail instead of Collins's 54 % | gallery and saving | row 112; research 15; ROADMAP step 5 | 2 | B: wants a real Suzanne folded once to confirm 57 mm | planned: step 5 | |
| 44 | The Stable and the Heavy-Nosed plane differ from their sources' photos | Seen from above, wing tips too long; the nose point does not stand out | gallery and saving | row 31 | 2 | B | **not planned** | |
| 45 | On a phone the card for a typed measure covers much of the paper | | fold screen | TRY-IT fold row | 2 | B: cause not analysed | **not planned** | |
| 46 | A part bent beyond 45° several times does not count as folded up | Throw 25: 84.9° peak, crossed 45° eight times for at most 30.5 ms each, no "folded up" | bending | row 80 ("Open: why a plane bent by 83.6° did not count"); H7 (b); R15 #9 | 2 | B: a design question (add up swings or not); tied to row 51 | **not planned** | |
| 47 | A turning flap is drawn thicker and meets the pile only when flat | Every fold animation | look | TRY-IT look row; `docs/rendering/model.md` "Weak" | 2 | B | **not planned** | |
| **3A** | | | | | | | | |
| 48 | The hall's cross-check test catches only flights that end in mid-air | Deleting the purlins or the arches from `contact()` still passes | tests and tools | R16 #3; STATUS `Now` ("a case per beam") | 3 | A | planned: round "throw loop" (STATUS `Now`) | |
| 49 | `FlightClass` is chosen with `matches!` | A new `Obstacle` would be classed as Glide or Dive silently | flight model | R16 #5; STATUS `Now` | 3 | A | planned: round "throw loop" (STATUS `Now`) | |
| 50 | The shadow reference test has one limit over 12 views | A whole small face wrong in one view stays green; skips without a GPU | tests and tools | R14 #1; STATUS `Now` | 3 | A: a limit per view | planned: round "layers that meet" (STATUS `Now`) | |
| 51 | Rims and joint walls facing away from the sun test a point inside their own paper | Thin rims may lose part of their light in close-ups (not seen) | look | R14 #2; STATUS `Now` | 3 | A | planned: round "layers that meet" (STATUS `Now`) | |
| 52 | The stored pictures of `paper-app` are from before D82 | Part of the snapshot tolerance is used up | tests and tools | R14 #6; P1 "Stored pictures"; STATUS `Now` | 3 | A | planned: STATUS `Now` (follow-up of bundle 2) | |
| 53 | `model.md` 14.4 computes ground effect with a misprinted factor | | docs | research 14; `model.md` 14.4 ("not recomputed with these") | 3 | A | planned: slice 4b | |
| 54 | The assert message in `validation.rs` says Ng measured 1.35 | It is 1.36 near 37° | tests and tools | STATUS `Now` | 3 | A | named in STATUS `Now` | |
| 55 | Doc pages that still describe an old state | Folding README: no tuck tool, "no undo stack", a sag warning, crease springs "later"; interface README: a "Stiffness" panel, fold on release, a setting for the animation, labels; rendering pages: force arrows, "deforms in the air" left out, paths; READMEs of `paper-app` and `paper-render`; `session-log.md` sample in format 4 | docs | A1 #14 to #38, #43 to #63 (open part); STATUS `Now` (docs line) | 3 | A | planned: after the running rounds merge (STATUS `Now`) | |
| 56 | `flexible-plane.md` still gives the ruler steps | "Open decisions" and the top name rulers and a strip test, replaced by D84 | docs | M1 "Follow-ups"; `flexible-plane.md` line 875 | 3 | A | not in a round | |
| 57 | The anchor `m4-depth` in `ROADMAP.md` is kept for old links | | docs | STATUS `Now` | 3 | A | named in STATUS `Now` | |
| 58 | Code leftovers across crates | Bare `usize` indices in the fold engine's interface; `overlap::Bounds` beside `paper-render`'s `Box2`; per-scene state in `Renderer`; the shadow-level rule written twice; helpers written several times; no cycle test for `paper-fold` | tests and tools | STATUS `Next` 5; F4-fold; F4-render; R15-refactorings | 3 | A each (B for the newtypes: an interface change) | named in STATUS `Next` 5, no round | |
| 59 | `geometry.rs` has a bare `1e-12` that is `AREA_EPS` | | fold engine | F4-fold "Leftovers" (frozen file, main session only) | 3 | A | not planned | |
| 60 | A speed slider without marks keeps an empty row | Only a player's own plane without "rears up" | throw screen | L1 "What is still weak" | 3 | A | not planned | |
| 61 | Saving: small gaps left after P4d | A swap between the type check and the open can block; Hangul fillers pass the name rule; a store error in "Save to a file" or Rename gets the wrong sentence | gallery and saving | P4d "Still weak or open" | 3 | A | not planned | |
| 62 | Six merged rounds were never reviewed | G3, P2, A4, E4, B6, D3 | tests and tools | ROADMAP step 7 | 3 | A | planned: step 7 | |
| 63 | Rust 1.95, no `rust-toolchain.toml` | | tests and tools | row 66 | 3 | A | planned: step 7 | |
| 64 | CI has never run | No Windows build and no licence check on GitHub | tests and tools | row 37; STATUS `Next` | 3 | A once a remote exists | waits for the owner (row 37) | |
| 65 | The About panel grows for 4 frames after it opens | A click then misses its button | gallery and saving | L2 "Still weak"; STATUS `Now` | 3 | A | in work: round "plane page and saving" | |
| 66 | The session log's slider labels are one change behind | | tests and tools | L2 task 3b; STATUS `Done` (bundle 1), `Now` | 3 | A | in work: round "fold screen tools" | |
| 67 | TRY-IT and the rendering model disagree about the dark triangle beside a pressed crease | TRY-IT: "a whole triangle of the paper is shaded dark, also where no layer lies on it"; `rendering/model.md` "Weak": "Fixed on 2026-12-10 ... (D66)" | docs | TRY-IT look row; `docs/rendering/model.md` "Weak" | 3 | A: check which is true | not planned | |
| **2C** | | | | | | | | |
| 68 | Flights are shorter and steeper than real ones | A firm throw lasts 2 to 2.7 s, glides at 14° to 22° (good gliders about 11°); glide ratio 2.5 to 4.2; The Basic stays up half as long as its source; The Basic at 12 m/s pitches into the floor after 3.5 m | flight model | TRY-IT flight row; limit 9; `model.md` 15 "Glide ratio", "Flight times"; `flexible-plane.md` "What bending cannot explain" | 2 | C: "out of reach for any flat-plate model" (D29); camber is the first candidate and its size is unknown | **not planned** | The owner's filmed throw (experiment 5) of a known plane; a photo of a dart's wing section in flight or in the hand to size its camber; then a camber term tested against the Nihon plane |
| 69 | Three presets roll off when released a few degrees crooked | The Stable, The Basic, Heavy-Nosed pass 30° of bank within 1.5 s; four more drift when thrown too hard | flight model | limits 4, 8; TRY-IT flight row; row 18; `model.md` 15 "The roll-off"; `flexible-plane.md` "What bending cannot explain" | 2 | C: "None of the omitted effects explains the gap with numbers" | **not planned** | A filmed release of a real Stable with a known bank, or the yaw moment of a folded plane in a small sideslip (`model.md` 15) |
| 70 | Paper is flat between its folds | No camber or curl; the owner's wings curve across their width and his wing corner is 20 % to 30 % stiffer than the model's | flight model | `model.md` 14.3; `measurements.md` "What his readings say" 4; M1; P1 (photo 307564); R15 #8 | 2: 1 % of camber is a quarter of the dart's glide lift | C: a `Panel` is flat by construction | partly: slice 4c (bending inside a part) | A photo of the wing's section lying free and in the hand; experiment 2 at place B with `D` from experiment 1 |
| 71 | With bending on, darts look and fly the same; the owner finds plane and folds too stiff | The same throw: 8.06 m bending, 8.03 m stiff; "I don't see difference" | bending | row 75; `flexible-plane.md` "Measured in the build"; R15 closing; `measurements.md` D85 | 2 | C: the evidence disagrees: the owner sees too stiff, his coin reading says the real corner is stiffer than the model; his readings cannot pick `κ`; a closing stiffness is unmeasured for copy paper | waits for the owner (experiments 1, 2, 7) | Experiment 1 (hanging sheet, both directions) and experiment 2 at place B with photos; experiment 7 for the damping |
| 72 | Bending flights from 27 m/s depend on how often the air's loads are renewed, and on the 12 mm mesh | Throw 25: peak bend 85° when the lattice loads are renewed every 4 steps, 71° every step, whatever the integration step; 53° on an 8 mm mesh. Past 45° the linear modes are shapes paper cannot take | bending | H7 (a), (c); F-bend, question 4 (it corrects H7: the step is not the cause) | 2 (1 until row 6 caps the slider) | A for the two causes found (renew every step, +47 % cost; build the mesh at 8 mm), which bring 27 m/s within 1 % of the limit; B for the shapes past 45° | planned: the flight model's first slice (numerics), after the design page | |
| 107 | The air sees every surface as a clean thin plate | A folded front edge is round and 0.2 to 1 mm thick, layers end in steps, the keel is a body with a blunt rear: none is in the model. The one measured whole plane has four times a clean plate's least drag; whether a blunt front edge changes how the force moves with the angle (which decides the glide of a flat sheet) is unknown | flight model | row 131; `docs/flight/model.md` 14.5, 14.6; research 16 "My conclusion" | 2: sign and size unknown | C: no measurement to set a correction by | planned as measurements only: a folded-front section in the flow simulation, front-edge thickness noted in the corpus, the owner's sheet with 0 to 14 folds (ROADMAP step 5) | |
| 108 | A hard throw's distance near 25 m/s swings by metres within 1 m/s | The dart with eight bending shapes lands at 6.96, 15.52 and 14.26 m at 24.5, 25 and 25.5 m/s; one shape against eight differ by 13 % at 25 m/s since the force on a turning plate (D103). The largest turn of a part agrees within 1.7 % between 8 and 16 shapes, so the shapes have converged and the flight path has not. Whether a real hard throw is that sensitive is not known | bending | review R20 (`.claude/reports/r20-flight-review.md`, item 6); `flexible-plane.md` D46 | 2 | C: no measurement of hard throws; the owner's experiment 5 films them | the check becomes 8 against 16 shapes on the part turn (fix round of the flight slices) | |
| 73 | A bending flight in the browser plays at about 28 frames a second | 0.6 s per second of flight against a budget of 0.2 s | browser | D73 "Measured"; ROADMAP step 3.6; TRY-IT bending row; `flexible-plane.md` "Cost"; row 59 | 2 | C: needs a cheaper air model; the bending itself costs 0.074 to 0.090 s (measured in Node, not in a tab) | planned: slice 4e | Profile a bending flight in a browser tab to find where the other 0.5 s go |
| 74 | The shadow of a plane high in the hall flickers | Turned 0.5° per frame its darkness changes by 6 % at 3 m, 21 % at 5 m, 40 % at 9 m | look | TRY-IT shadows row; `docs/rendering/README.md` D75 "Still open"; G5 "Weak or open" | 2 | C: needs a coverage level; D33 rejected the second texture WebGL2 forbids | **not planned** | An experiment (my proposal) whether coverage fits into the existing shadow texture |
| 75 | A real dart's keel stands open when it lies free; ours is shut | | look | row 105 (second part); P1; `measurements.md` photos; ROADMAP step 5 | 2 | C: the rest angle is unmeasured | waits for the owner (experiment 4), then step 5 | Experiment 4 (how far the keel opens with time) |
| 76 | The turn-over and the fold animation move a rigid flap | No page turn from a corner | look | rows 9, 101; ROADMAP "Later"; A1 #55 | 2 | C: needs a spring mesh while folding | ROADMAP "Later" only, no step | After 4c: test whether its mesh can drive a turning flap |
| **3B** | | | | | | | | |
| 77 | The phugoid of a plate balanced near the quarter chord is 54 % long | | flight model | limit 1; ignored test `validation.rs:183` | 3 | B | not planned | |
| 78 | Fast spin with little forward speed uses one blend of lattices | | flight model | limit 6 | 3 | B | not planned | |
| 79 | A new stack that forms while shaping or bending is not noticed | That place misses the step shade and the layer count; a fold that closes onto a layer is never noticed | look | F4-render; G5; R14 #4; `rendering/model.md` "Limits of moving panels" | 3 | B | not planned | |
| 80 | Shade under an opening flap stays for 0.3°; a face keeps the shade of four folds at most | | look | TRY-IT shadows row; G4 | 3 | B | not planned | |
| 81 | `stack_reach` is the largest thickness over the whole panel | A face away from the sun moves up to 3.2 mm past its paper; slivers where wing meets keel | look | R14 #3 | 3 | B | not planned (round "layers that meet" owns `pile.rs`) | |
| 82 | The flight's 12 mm mesh bends 10 % to 20 % too far | 8 mm fails two checks of D46 | bending | D70; TRY-IT bending row; FX4; R15 rank 5 | 3 | B | not planned | |
| 83 | Contact with the hall is tested at the panels' corners only | An edge can touch the curved roof a little before a corner | flight model | H7 "What is weak" | 3 | B | not planned | |
| 84 | Two windows share one plane in work | The next start opens the plane of the window that wrote last; two changes at the same instant can lose one | gallery and saving | TRY-IT saving row; `docs/interface/saving.md` D52 | 3 | B | not planned | |
| 85 | Browser tests are fragile on a loaded machine | Firefox passes only on a quiet machine; `gallery.spec.ts:49` takes 51 s with software rendering and fails under load | tests and tools | STATUS `Open questions`, `Done` (bundle 1) | 3 | B | not planned | |
| 86 | The random player tests the native frame budget only | `STEP_TIME` is a fixed guess; a browser step costs six times as much | tests and tools | D80 "Limits"; L1 | 3 | B | not planned | |
| 87 | Slow frames | 27 slow frames in the owner's first session, longest 108 ms; a throw in a plane's first second can wait up to half a second on a slow machine | throw screen | row 109; TRY-IT throw row; D77 "Limits" | 3 | B | not planned | |
| 88 | The mark "can fold up" can be undercut | Steps of 1 m/s miss a narrower range; by aim the mark is for the angle rounded to 5° | throw screen | D77 "Limits"; TRY-IT bending row; F2 | 3: none of the gallery is that narrow | B | not planned (by design) | |
| 89 | The owner has not tried the browser build; the interface's share of a browser frame is unmeasured | | browser | rows 62, 109; ROADMAP step 7 | 3 | B | planned: step 7 | |
| 90 | The browser's session log keeps the last 100 throws and refusals only | | browser | TRY-IT session log row | 3 | B | not planned | |
| 91 | A lost GPU: the cause is not logged; the wait for a WebGL context has no time limit | | browser | S6 "Open" | 3 | B | not planned | |
| 92 | `check_thickness` takes its width from any moving part | A narrow thick stack passes beside a wide flap | fold engine | T2 finding 8; STATUS `Next` 3 | 3 | B: needs the connected flap | named in STATUS `Next` 3, no round | |
| 93 | `paper-flight` still has long modules and two top-level import cycles | `sim/mod.rs` 673 lines, `surface.rs` 799, `report.rs` 776; `module_test` reads `use` lines as text | tests and tools | RF-flight2 "Still weak" | 3 | B: the cycles change the public interface | not planned | |
| 94 | Suzanne's dihedral varies along the wing; the preset has one hinge angle | | gallery and saving | `docs/folding/README.md` "Open points"; ROADMAP step 5 | 3 | B | planned: step 5 | |
| 95 | No ground effect | | flight model | `docs/flight/README.md` "What the model leaves out"; `model.md` 14.4 | 3: below 1 % of distance | B: needs a formula with a source | ROADMAP "Later" only | |
| 96 | The layer check leaves out facets thinner than 20 nm; `levels_of_parts` compares every pair | | fold engine | T4 "What stays weak"; RF-fold | 3 | B | not planned | |
| **3C** | | | | | | | | |
| 97 | The air does not see bending inside a chord | A tab pressed flat and a lengthwise bend are invisible to the air; about 0.9° of trim at 20 m/s missing | bending | D60, D69; TRY-IT bending row; FX4; R15 #2 | 3: hard throws | C: two couplings made a mode grow (FX3, FX4); needs a lattice with panel edges on creases | in work: "bending experiments" (STATUS `Now`) | That experiment |
| 98 | The borders between flight modes of a plate lie wrong; no bounding | Glides where Li's plates bound; `weighted-plate` glides at 4.7 against 3.1 to 3.6 | flight model | limit 2; ignored tests `validation.rs:258`, `:272`; research 16; R15 #9 | 3 (2 once the weighted sheet is a player's plane, step 5) | C | in work: step 3 "air experiments"; slice 4b | The air experiments with a lift that follows with a delay (R15 rank 3) |
| 99 | A tumbling plate falls on a path 1° flatter than Andersen's | 23.3° against 24.4° to 37.1° | flight model | limit 7; ignored test `validation.rs:337` | 3 | C: decided not to tune toward plates at Re 800 | not planned (stays) | none needed |
| 100 | Record throws are out of reach | Suzanne at 20 m/s lands after 15 m against 69.14 m | flight model | limit 10; `model.md` 15 | 3 | C | partly: slice 4c | Fly Suzanne at 20 m/s with bending after 4c |
| 101 | The fold-up limits 45° and 0.04 s are estimates | | bending | D49; D21 (`FOLD_TIME`); TRY-IT bending row; FX4 | 3 | C | waits for the owner | Experiment 7 (flicked wing); the overload check of `flexible-plane.md` (rest angle after a hard throw) |
| 102 | The threshold of `TooThick` is untested on paper | | fold engine | `docs/folding/README.md` "Open points" | 3 | C | not planned | "A small experiment with real paper" (folding README) |
| 103 | The Zip Dart does not fly as folded | Tail-heavy; not in the gallery | gallery and saving | row 68; Z | 3 | C | waits for a real one | A real Zip Dart folded as the corpus does and thrown |
| 104 | Moves left out: reverse fold of a flap with two spines, partial opening of a reverse fold, squash and sink folds; no tape, no cuts | The Zero Fighter, Sky King and a taped Suzanne cannot be folded | fold engine | `docs/folding/README.md` "What stays out"; `tucks-and-reverse-folds.md`; TRY-IT tucks row; ROADMAP step 6 | 3: no gallery plane needs them | C: a new fold operation | planned: the decision of step 6 | |
| 105 | Uneven folds and moving air are not modelled | Presets are exact mirror images; the hand error tilts the release only | flight model | `model.md` 14.9, 14.10; ROADMAP "Later" (wind) | 3: by design | C | ROADMAP "Later" (wind) | |

Not counted as weaknesses, because they are wanted features with a place in the plan: flick throw (row 54), a first-fold tutorial (row 95), story mode (row 28), wind tunnel view (rows 22, 42), FOLD import, wind and an outdoor scene, sound, Steam (rows 29, 38), hosting (row 36), versions of a plane (row 94), Very Easy and Javelin, the weighted sheet as a plane.

## Ranks 1 and 2 that no step of the plan covers

Rows of rank 1 and 2 that no step of [the plan](ROADMAP.md) and no line of `STATUS.md` covered on 2026-12-11. The rounds below take up the A rows; the B and C rows are open.

| # | Rank | Weakness | Note |
|---|---|---|---|
| 24 | 2A | A stiff plane that folds up is drawn unfolded | Needs an accessor in `paper-flight`, then `throw_stage/` |
| 25 | 2A | Keel set back still shows "changed" | `fold_stage/shaping.rs`, owned now by "fold screen tools" |
| 26 | 2A | Mirror line only in the crease pattern | `fold_stage/` |
| 37 | 2B | Tips and speed lines describe stiff paper while bending is on | Closest: slice 4f, which says only "trim of the presets again" |
| 38 | 2B | Lift jump at a wing-angle threshold | First a re-measure after D55 |
| 39 | 2B | An earlier step's line cannot be changed | Row 100's "adjust folds in the crease pattern" is an idea |
| 40 | 2B | The Shape step shows no stiffness check | Rows 15 and 30 are "Partly"; the docs describe it as built |
| 42 | 2B | Heavy-Nosed sideways path untrusted | |
| 44 | 2B | The Stable and Heavy-Nosed differ from their photos | Step 5 covers Suzanne only |
| 45 | 2B | Phone measure card covers the paper | |
| 46 | 2B | Repeated swings beyond 45° never count as folded up | R15 #9 noted that the design has no target for row 80 |
| 47 | 2B | Turning flap drawn thicker | |
| 68 | 2C | Flights shorter and steeper than real | Step 3's targets keep "the presets that fly well"; none asks for longer glides |
| 69 | 2C | Three presets roll off | No step names it |
| 70 | 2C | Paper flat between folds (camber) | Slice 4c covers bending under load, not a curl at rest |
| 74 | 2C | Shadow of a high plane flickers | |
| 76 | 2C | Rigid flap in the fold animation | "Later" only, no step |

Covered only by a line of STATUS `Next` and by no round: #36 (scan of 30 s), #41 (reverse-fold preview).

## Breaking weaknesses of a model or method

Each paragraph names what more work on the same approach is unlikely to remove, the evidence, and the other approach that the sources name.

**Flight model: a rigid body with separate rules per effect (D10, D11).**
- *Blank sheet (row 27).* R15 #4: the stiff sheet sits on a border where at least six uncertain numbers each flip its mode (a lift that follows with a delay of 1 to 2 chords, Munk's moment, the force `m22 ω v`, the centre of pressure, the release angle). Tuning one of them to make the sheet flutter is fitting, by the plan's rule 1. The first design's chord sum (D95) also stopped plates from tumbling that must tumble (R15 #1).
- *Glide and float (row 68).* D29 and `model.md` 15: no flat-plate model reaches The Basic's 4 s; camber is "the only effect that raises lift and L/D together". The rules cannot produce it because a `Panel` is flat (row 70).
- *Roll-off (row 69).* `model.md` 15: every derivative matches published values within 8 %, and no omitted effect explains the divergence with numbers.
- *Too many fitted rules (row 71).* R15 #10: D95 added about seven fitted numbers and removed one rule.
- *Other approaches named.* An offline reference: the free-wake vortex prototype in `tools/flow-proto/` and flow simulations of stiff shapes with an existing solver, as tables the fast rules are fitted to (rows 67, 71, research 11). Air with memory: one lag state per strip, or a shed wake (R15 rank 3; the wake would run natively only). A camber term (`model.md` 14.3).
- *Thin evidence.* No free-flight measurement of a folded plane with known shape, trim and throw exists (`model.md` 13, 15). For roll-off and glide the model "cannot be shown to be right or wrong".

**What the air experiments of 2026-12-11 added** (report F-air, `.claude/reports/f2-air-experiments.md`; runs in the real model, three key rows rerun by the main session):
- One change to the air law passed the cases it was not chosen on and adds no fitted constant: the added-mass force `−ω × p` at factor 1 without Munk's moment (Li and others 2022, equations 4.7 and 4.8). With it a stiff A4 sheet dropped from 2 m with release errors does not turn over in 120 drops and lands within 1 m (the model on `main`: 24 turn-overs, 29 landings beyond 1 m). Li's four plates, the border between fluttering and tumbling for plates without ends, and seven of eight presets keep their class.
- What no setting fixed without breaking those cases: the stiff sheet thrown at 10 m/s still turns over once and lands 6.3 m away. The first design's sum along the chord is refuted in the real model too.
- A warning for the approach as a whole: the model's tumbling plate descends at about 9° to 13° below the horizon where Andersen and others (2005) measured 35.8° on thicker plates in water. A wake with memory is the likely missing part; a filmed drop of a small stiff card in air would test it.
- The reading: what keeps a real A4 sheet from turning over in a throw is most likely that it bends. The owner's experiment 6 (sheet against a stiff board of the same size, [measurements](flight/measurements.md)) decides between "bending is missing" and "the air law is wrong".

**Bending model: the rigid body plus at most 8 linear modes about the stiff shape, a 12 mm spring mesh (D46, D47).**
- *What it cannot reach.* Large bending inside one part: a sheet is one part (rows 27, 71). Modes are taken about a glide shape the sheet does not have (R15 #7). Linear modes add bends in two directions at no cost, which paper cannot do without stretching (R15 #7). Hard throws from 27 m/s do not converge (H7). R15 #3: the kept-factor Newton iteration diverges on a strip of the mesh.
- *The air coupling.* Coupling the air to bending inside a chord made a mode grow from 6 to 17 m/s three times (FX3, W3, FX4 D69). R15 #2: the first design restated the coupling FX3 measured as unstable.
- *The coin test.* The real wing is curved and stiffer at the corner, and a flat-facet mesh cannot hold a curve (M1, R15 #8).
- *Other approaches, R15's ranking of where compute buys realism.* (1) A fourth-order energy that couples the modes, 16 to 24 modes for planes without folds: an extension of the same method. (2) A lattice fine enough for bending air, with panel edges on the creases. (3) Air with memory. (4) The mesh stepped directly in time with implicit steps and full Newton for planes without folds: "the only way to bends far above 30°", a second code path, native only, and it breaks exact replay. (5) An 8 mm mesh. The "bending experiments" round tests full Newton, the lattice on creases and a sheet that bends far.
- *Thin evidence.* R15's ranking is the reviewer's estimate ("nothing measured"). No measurement of a paper plane bending in flight exists (`flexible-plane.md`). The owner's coin readings contradict his impression that the paper is too stiff (row 71).

**What the bending experiments of 2026-12-11 added** (report F-bend, `.claude/reports/f3-bending-experiments.md`; runs in the real model on an experiments branch; outputs in `library/scripts/next-model/bending-experiments/`):
- *A reference exists now.* The mesh solved with exact angles (Newton with a new tangent each step) matches the elastica within 2 to 4 % at 6 mm and gives the owner's coin 26 to 30 mm (he read 22 to 27 mm; the linear mesh gave 31 to 34). The first design's solver fails in every row.
- *Linear modes* leave a 10 % band at 0.6° of slope and are 28 to 130 % too soft beyond; they bend a sheet into a dome, which paper cannot take (it needs stretching).
- *Modes with a fourth-order coupling* (the review's first rank; no new constant) remove the dome and fit the native budget with 16 modes, but they failed their breaking test: within 10 % of the reference only up to 2.5° to 5° of slope, and 20 to 47 % too stiff from 10° to 57°. Better than linear modes, not accurate for large bends.
- *The mesh stepped in time* is accurate in shape but costs 0.7 to 2 s per second of flight at 30 mm and 33 to 113 s at 12 mm, against a budget of 0.15 to 0.25 s; and no air load per triangle exists.
- *The air on bending inside a chord:* a finer lattice with panel edges on the creases gives a tab's hinge moment the right sign, but the speed at which a mode starts to grow falls with every refinement (14.5, 7, 4, 2 m/s). That is an artefact, so the air must not see such bending yet.
- *The thrown sheet:* with coupled modes it bends at most 10° and flies like the stiff one. No model on the table can say whether bending keeps a real sheet from turning over, because none lets a bent chord change the air's pitching moment. The smallest experiment that can: a section of the sheet in the vertical plane with a chord that bends and thin-aerofoil air on it. The owner's experiment 6 (sheet against board, filmed from the side) is the measurement.
- *Hard throws:* see row 72.

**Fold engine: rigid flat facets with one height per facet, folds as mirrors of facets.**
- *Heights.* One height per facet keeps the keel's walls 0.7 mm apart along the whole keel (row 28). `paper-render` cannot close the gap: "each panel is one plane with one lift" (P1). The renderer's separate lifts per stack cause the overlap at the tail (row 29).
- *Moves.* A squash or sink fold "opens a flap into a new shape, which no mirror of facets gives". A reverse fold cannot open, because one hinge per step cannot express four coupled creases (`tucks-and-reverse-folds.md`). Suzanne's varying dihedral needs a second bend line (`docs/folding/README.md`, "Open points").
- *Other approaches named.* Heights per region of a stack, with stacks that share a crease lifted together (ROADMAP step 2, P1's proposal to split a facet where the layers under it end). The squash fold as a new operation (step 6).
- *Thin evidence.* The first version cut facets wherever the layer count changed and blew up to 221,810 panels in 42 s for 24 steps (`docs/folding/README.md`, "Thickness"). The per-region proposal must show it avoids that growth. It is untested.

**Renderer: a forward renderer kept within WebGL2 limits, flat panels, thickness exaggerated per stack (D15, D35).**
- *Shadows.* The flicker of a high plane's shadow (row 74) needs a coverage level. D33 rejected the second texture that it needs, because of the WebGL2 limit. More tuning of the depth levels did not remove it (G5: still 6 % to 40 %).
- *Exaggerated thickness.* Lifting each stack about its own anchor makes the turning flap thick (row 47) and the T at the tail (row 29). P1 proposes spreading lifts through the crease graph.
- *Bent paper.* The display moves "panels as flat pieces" (`flexible-plane.md`, "Open decisions"). Once slice 4c bends paper inside a part, flat panels cannot show it; the option named there is "a curved mesh of the paper".
- *Thin evidence.* No pictures yet of a sheet bent inside a part. The flicker numbers come from one test plane at three heights.

## The next fix rounds

Ordered by rank. No two rounds own a file. Rounds 1 to 3 can run at once; round 4 follows the merge of "fold screen tools"; round 5 runs last because it edits the doc pages the other rounds touch.

| Order | Round | Rows | Owns | Model class |
|---|---|---|---|---|
| 1 | **Throw loop** (already planned; starts when bundle 3 is merged) | 1A: 3, 4, 5, 6. 2A: 18 to 23. 2B: 31, 32. 3A: 48. With the accessor of round 2 merged: 24 | `crates/paper-app/src/throw_stage/` (all), `web-tests/tests/throw.spec.ts`, the rule's paragraph in `docs/interface/README.md` | Needs design: `implementer-high` (Opus) |
| 2 | **Flight small fixes** (after bundle 3, which changes `sim/` types) | 2A: 24 (the accessor for the watched shape). 2B: 38 (re-measure the lift jump after D55, then decide). 3A: 49, 54 | `crates/paper-flight/src/sim/mod.rs`, `crates/paper-flight/src/report.rs`, `crates/paper-flight/tests/validation.rs`, `crates/paper-flight/tests/shaping.rs` | Routine and clearly specified: `implementer` (row 38 may turn up design work: report, do not fix) |
| 3 | **Layers that meet** (already planned; after bundle 3) | 2B: 28, 29. 3A: 50, 51. 3B: 81 | `crates/paper-fold/src/shape/stack.rs` (layer heights), `crates/paper-render/src/mesh/pile.rs`, `crates/paper-render/src/shadow_reference_test.rs`, the paper and light shaders of `paper-render` | Needs design: `implementer-high` |
| 4 | **Fold screen follow-ups** (after "fold screen tools" is merged) | 2A: 25, 26. 2B: 41, 45, 47 (if it can be done without touching `pile.rs`; otherwise in round 3) | `crates/paper-app/src/fold_stage/` | Mixed; 41 needs a design: `implementer-high` |
| 5 | **Docs after the rounds** | 3A: 55, 56, 57, 67 | `docs/folding/README.md`, `docs/interface/`, `docs/rendering/`, `docs/architecture/session-log.md`, `docs/flight/flexible-plane.md`, `crates/paper-app/README.md`, `crates/paper-render/README.md` | Routine: Sonnet |
| 6 | **Small engine items** (optional, rank 3) | 3A: 58 (2D box type in `paper-geom`, cycle test for `paper-fold`). 3B: 92 | `crates/paper-fold/src/rules.rs`, `crates/paper-fold/src/overlap.rs`, a new box module in `crates/paper-geom/src/`, `crates/paper-render/src/mesh/flat.rs` | Routine: `implementer` |

The 1C row and the 2C rows do not fit a fix round. They need measurements or experiments first:
- The running "air experiments" and "bending experiments" cover rows 27, 72, 97 and 98.
- The owner's experiments 1, 2 (place B), 4, 5, 6 and 7 from `docs/flight/measurements.md` cover rows 27, 68, 70, 71, 75 and 101.
- Rows 69 (roll-off) and 74 (shadow flicker) have no experiment anywhere yet. Rows 35 and 73 wait for slice 4e. Row 36 needs the owner's word on exact replay for the scan (row 53).
