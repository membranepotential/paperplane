# Interface

How the screens are laid out, how they look, how the player folds and throws, and how the program words what it says.

Decision on this page:

- [D18: One notebook-style interface for all screens](#d18-one-notebook-style-interface-for-all-screens)
- [D37: A floating card is never cut; the sheet makes room](#d37-a-floating-card-is-never-cut-the-sheet-makes-room)
- [D56: A fold line makes a fold, a tuck or a reverse fold, from a list the engine fills](#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills)
- [D57: Paper that goes under paper is previewed as a dashed outline, without ghost](#d57-paper-that-goes-under-paper-is-previewed-as-a-dashed-outline-without-ghost)
- [D73: A switch "Paper bends", off at the start, flies the same throw stiff or bending](#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)
- [D77: The mark "can fold up" is the slowest speed a test throw folds up at](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)
- [D80: What the scan shows moves nothing, and the random player's frames last as long as their steps](#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps)
- [D86: A plane's page has one main action, and its step tabs open the plane shown](#d86-a-planes-page-has-one-main-action-and-its-step-tabs-open-the-plane-shown)
- [D88: The fold tools are free buttons at the top of the view](#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)
- [D89: Tucks and reverse folds are reached from a button that is always there](#d89-tucks-and-reverse-folds-are-reached-from-a-button-that-is-always-there)
- [D90: "Throw again" puts the plane back into the hand, "Repeat the throw" throws it once more, and the timeline stays](#d90-throw-again-puts-the-plane-back-into-the-hand-repeat-the-throw-throws-it-once-more-and-the-timeline-stays)
- [D91: The throw screen turns and zooms its own view, the right button in every phase](#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)
- [D92: Nothing moves under the pointer](#d92-nothing-moves-under-the-pointer)
- [D111: Below the smallest size one message replaces the screens, and changes nothing](#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing)
- [D112: One tool "Align" makes every other fold line from two alignments](#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)
- [D113: The squash fold is a move of the list, and a tip that opens at several folds asks which](#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)
- [D114: A bend line is marked on the shaped plane](#d114-a-bend-line-is-marked-on-the-shaped-plane)
- [D115: Arrows for weight, lift and drag show why the plane flies as it does](#d115-arrows-for-weight-lift-and-drag-show-why-the-plane-flies-as-it-does) (not built)
- [D116: No bar at the bottom; the hint stands under the tools and the timeline floats](#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats)
- [D117: A press on the plane throws and a press beside it turns the view](#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view)
- [D118: An arrow at the plane sets the throw](#d118-an-arrow-at-the-plane-sets-the-throw)
- [D119: Shift and a drag sideways scrub the flight](#d119-shift-and-a-drag-sideways-scrub-the-flight)
- [D120: "Other folds" opens without a line and says what each fold needs](#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs)
- [D121: A point dragged onto an edge or a crease lands on it](#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)

Saving and loading planes has its own page: [saving.md](saving.md) (D50 to D52, D87, D127).

Related: the look of the 3D scene is [rendering, D14](../rendering/README.md#d14-stylized-papercraft). The fold gestures produce the fold lines of [folding, D7](../folding/README.md#d7-fold-lines-are-defined-by-landmarks). The application state is in [architecture](../architecture/README.md#application-state). The code is in `crates/paper-app/src/ui/`.
Research: [prior art](../research/09-prior-art.md).
Back to the [docs index](../README.md).

## D18: One notebook-style interface for all screens

**Decision.** The interface looks like the engineer's notebook that lies next to the workbench: panels of pale graph paper, dark ink, and the line conventions of origami diagrams. One theme, one set of widgets and one vocabulary serve every screen, on a desktop and on a phone.

**Why.**

- The 3D scene is warm: timber, sunlight, white paper. A cool, quiet paper tone for the panels separates the tools from the scene, and it reads as "technical" without a dark dashboard.
- The subject has its own drawing language. Origami diagrams draw a valley fold as a dashed line and a mountain fold as a dash-dot line. Flight tests are plotted on graph paper. The interface uses these instead of inventing decoration.
- Three workstreams build interface parts in parallel. Without one written design they would produce three styles.

**Rejected.** egui's default dark theme (reads as a debug tool). A second, playful style for the start screen (two styles to maintain). Icons without labels (a new player cannot guess what "point onto point" looks like).

## D37: A floating card is never cut; the sheet makes room

**Decision.** (Added 2026-12-10, after the random player found cards cut by the top bar and by the sheet.) A card that floats over the 3D view (`widgets::overlay` and `overlay_of_width`: the result of a flight, the replay card, the measure card of a fold line, a refused fold) shows whole, with every control of it. Each card tells the shell how high it is, with its margin of 16 points (`widgets::take_card_height`); the free rows of the fold screen tell it how high they are with the fields of the measure card below them (`widgets::need_view_height`, D88). While a card shows, the sheet that is pulled up from the bottom opens only so far that the view keeps that height (`Layout::new`, `card_height`); its body scrolls in the rest, and its grip and tabs stay where they are. Without a card the open sheet still leaves the view at least one control high (`Metrics::control_height`), also under a notice of several lines below the top bar, so that the sheet's grip keeps a target a finger high and the plane stays in sight. (Added 2026-12-10, after the random player met a saving notice above an open sheet on a screen of 320 by 480 points: the view was 33 points high or gone.)

**Why.** On a phone held upright the open sheet leaves only a strip of view above it: on the phone of 320 by 480 points this rule was made for, now below the smallest size of [D111](#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing), it was 51 points high. A card with one button of 44 points and its frame needs more than such a strip, so no rule inside the view can show it whole. Something else has to give way, and the sheet already scrolls.

**Rejected.** A card that scrolls inside the view: in a view this low it cuts its buttons wherever it is scrolled to. Closing the sheet when a card appears: it takes away what the player opened, and the card is cut again when they open it once more. A card that reaches over the sheet: it covers the sheet's grip and tabs, so the player can neither close the sheet nor switch its tab.

**Limits.** The sheet gets no lower than closed, so a window with no room for the card above a closed sheet still cuts it. A phone on its side keeps its view as it is: its sheet hangs beside the view. The view grows in the frame after the card was measured; egui shows a new card first in that frame. When the card goes, the sheet opens to its full height again at once.

## D56: A fold line makes a fold, a tuck or a reverse fold, from a list the engine fills

**Decision.** (Added 2026-12-10.) What a fold line does with its flap is a choice of the line, made after the line is drawn, like its side and its flaps. A line starts as a plain fold. A button in the top row opens the list "What the line does" with four moves: "Plain fold", "Tuck", "Inside reverse fold" and "Outside reverse fold". Under each name a few words say what the move does ("The flap slides under the layers above it, as into a pocket."; for a mountain line "The flap slides between its paper and the layers behind it."). The screen asks the engine about each move by folding a copy of the packet (`propose::moves`): a move the engine refuses for this line is greyed out, and its words say why ("Needs a flap folded in two, the line across its fold."). Two answers are the screen's own reading of the engine: a tuck under no layers lands where the plain fold lands, so it is greyed out as "No layers lie above this flap here." (for a mountain line, which tucks the flap behind its paper: "No layers lie behind the paper of this flap here."); and a reverse fold that the engine refuses as paper through paper while the other way folds says "This line makes only the outside one." The ghost follows the move under the pointer.

- The button is "Other folds" in the top row, there whether a line waits or not ([D89](#d89-tucks-and-reverse-folds-are-reached-from-a-button-that-is-always-there), [D113](#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)). (Changed 2026-12-11: it was named after the move, "More" on a phone, and showed only while a line waited; the flaps have their own button in the line's row everywhere. Changed 2026-12-12: "Tuck, reverse" became "Other folds" with the squash in the list.)
- Valley and mountain stay the direction of the line. A tuck goes either way; a reverse fold has no direction, so a press on Valley or Mountain makes it a plain fold again, and Crease makes it a plain fold too.
- When the plain fold of a line is refused and a tuck works, or a reverse fold is refused and the other way works, the reason on the hint line ends with "A tuck works here: press “Other folds” and choose it." The quotes mark the label of the button.
- Every new line starts as a plain fold: a tuck is the exception, and a move kept from the last line would surprise.

**Why.** The brief asked for one workflow: a line by two landmarks, then the choice of direction and flaps. A tuck or a reverse fold differs from a fold only in where the flap ends, so it is one more choice of the line, made where the others are made. Asking the engine instead of restating its rules (D43, D44) keeps one source of truth: the list cannot offer what the engine refuses. The words under each name are where a player first meets the two moves, so they explain them without the words "roof" or "spine".

**Rejected.** Two more tools beside "Point to point" and the others: a tuck is no way to choose a line. Two more kinds beside Valley, Mountain and Crease: the kind is set before the line is drawn, and whether a tuck works depends on the line. Hiding the moves that do not work: the player would not learn that they exist, or why they are not offered here.

**Limits.** The list asks the engine five times (one answer per move, plus the line itself), the first time a line waits; the answers are kept while the line, the kind and "Mirror" stay. On the Zip Dart, with "Mirror" on, the line and its moves take 0.2 ms at its reverse folds, 1.5 ms at its tucks and 5.4 ms at its wings (16 facets), in a release build on a desktop (`propose::tests::the_list_of_moves_is_fast`). A phone in the browser is several times slower, so about one frame once per new line, and nothing while the line rests. The move list is built in `fold_stage/move_list.rs` from kit parts; its entry with a second line of small text is a candidate for the kit.

## D57: Paper that goes under paper is previewed as a dashed outline, without ghost

**Decision.** (Added 2026-12-10.) The ghost of a fold lies over the picture, so it cannot show a flap under other paper. For a tuck or a reverse fold the ghost fills only the moved paper that stays in sight: each moved layer with every staying layer nearer to the eye cut away, in convex pieces. Every part of the moved paper that ends under paper that stays is outlined dashed in `pencil`, the convention of a technical drawing for a hidden edge. The arrows from the flap to where it lands stay. So an inside reverse fold, whose tips end wholly between the layers, shows no ghost, only the dashed tips and the arrows (stored picture `reverse-desktop.png`). The hint line says so: "A tuck. Not folded yet. Dashed: under other paper." A refusal of a tuck or a reverse fold is shown like every refusal, at the place the engine names (`FoldError::PassesThrough` and `NoSpine` carry a `Location`): a red segment or cross there, the reason on the hint line first ([D40](../folding/README.md#d40-a-plane-that-does-not-fold-says-so-first)), and a card beside the paper where the hint line is too short.

**Why.** The renderer draws the ghost flat over the scene and the fold lines over the ghost. A faithful preview would need the ghost drawn between the layers, which the renderer does not offer. A dashed outline is the honest hint: it says where the flap ends without claiming to show it.

**Rejected.** The ghost over all the moved paper, with the dashed outline on top: tried first. The tips of a reverse fold then looked exactly like a plain fold, and their dashed outline lay on the ghost's own edge, where nobody could see it.

**Limits.** A hidden part counts as shown if any moved layer nearer to the eye overlaps it; a part only half covered by such a layer is not outlined. The paper is cut per step: with "Mirror" on, the partner's paper does not cut the first fold's ghost. A tuck whose flap meets the paper above only along an edge, as on the Zip Dart, hides nothing and shows no dashes, which is true of the engine's paper.

## D73: A switch "Paper bends", off at the start, flies the same throw stiff or bending

**Decision.** (Added 2026-12-10, request 48; one rule of folding up since W5, [D68](../flight/flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending).) The throw panel has a switch "Paper bends". Off, a throw flies one rigid body (`Simulation::stiff_watched`): its path is that of `Simulation::new` bit for bit, while the bending model watches it beside the flight. On, it flies the flexible plane of [D46 to D49](../flight/flexible-plane.md) (`Simulation::flexible`): the paper bends under the air load and the air sees the bent plane. Both fold up by one rule: when a part of the bending model turns more than 45° against its fold line for 40 ms. So what differs between the two is the paper alone. The switch is off at the start of every session and is not saved.

- **One place chooses.** `Stepper::new` in `throw_stage/flight.rs` chooses how a throw flies, for the player's throws and for the test throws of the mark "can fold up":

  | Bending model of the plane | Switch off | Switch on |
  |---|---|---|
  | Worked out | `stiff_watched`, folds up by D49 | `flexible`, folds up by D49 |
  | Still being worked out | The throw waits in the hand, and the hint line says so; it flies once the model is there ([D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)) | The same |
  | Refused, or no stiffness to build it from | `Simulation::new`: rigid, never folds up | The same, and the switch says so in red |

  The stiffness check of D17 and D21 (`CheckedFlight`, 30°) no longer decides a throw on this screen: it folded 26 of 80 preset throws where the watched flight folds 16 (D68), so a comparison of the two papers would have shown fold-ups of two models. `CheckedFlight` stays for the report, the command line and the corpus.
- **Why a throw waits for the model.** Flying with the older check until the model arrives would give the same throw two rules, depending on when it was thrown. Natively the model runs on its own thread from the moment the plane is worked out (often while the player still looks at it), so a throw rarely waits; in the browser the screen builds it in the frame after one that says "One moment", and a throw made before then builds it in its own frame. Natively a throw made in the first second of a visit waits in the hand until the screen takes the model, and the hint line says "One moment: working out how this plane bends. Then it flies.", with either paper (corrected by [D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at): until then the frame of such a throw waited for the thread, up to 716 ms).
- **Place.** On a desktop it stands at the right of the panel's title "Throw", above "Set the throw by numbers"; in the sheet of a phone, which has no title, beside "Set the throw by numbers" in the Throw tab; a sheet too narrow for both in one row, such as one 296 points wide, says "By numbers" there. It takes no row of its own, so the speed, the angle and the balance stay in sight in a window 800 points high.
- **Words.** Its tooltip says what it does: "The wings give way under the air." (Until D77 it went on "Thrown too hard, the plane folds up.", which is untrue of the six planes of the gallery that hold at every speed, and of The Basic tossed 45° up.) While the bending model is worked out it says "Working out how this paper bends." With the switch off the browser says "Working out when this plane folds up." before the frame that builds the model; natively nothing is said, because no frame waits and a line shown for 0.75 s would move the controls under it. Once the model is there the line goes; what the switch does is its tooltip ([D92](#d92-nothing-moves-under-the-pointer)). A plane without a bending model says "How this plane bends cannot be worked out, so it flies stiff and never folds up." in red, with the switch off or on.
- **What the card says.** The full result card says which paper flew: "Stiff paper." or "Bending paper: a part bent up to 21° at its fold." A flight of bending paper whose bend at the release could not be found ([D61](../flight/flexible-plane.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)) adds "It left the hand unbent: its bend at the release could not be worked out." (Nakamura lock at 30 m/s is one). The short card of a small view names only bending paper. The flight panel has the readout "Bent up to" while bending paper flies, and in the replay up to the moment shown. The card of "Throw it 20 times" says "Bending paper. 3 of 20 folded up." or "Stiff paper. None folded up." A part that went beyond 45° without folding up shows as the event "Strained by … times its weight" in the flight panel, for either paper.
- **Why the stiff card names no bend.** The watched flight knows how far stiff paper would have bent (`Simulation::watched_shape`), but stiff paper flies unbent, and "would bend up to 14°" on its card would blur what the switch compares. The card stays "Stiff paper."; the event "Strained" says when the limit was passed, and a plane that folds up shows it in the picture.
- **The mark "can fold up".** The red mark on the gauge and the speed slider comes from one scan for both papers, whose test throws fly as a throw of that paper flies (`Stepper::new`), so the marks of the two papers differ only because the paper differs. What the mark is and how it is found is [D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at). (Until D77 a halving search with flights of one second found a speed at which a part turned beyond 45°; review R13 found the stiff Basic folding up 17 times in a series of 20 at 13 m/s while that mark stood at 17.2 m/s.)
- **The same throw the other way.** "Repeat the throw" after the switch was flipped, while the result of a flight or its replay shows, throws exactly the values of that flight, the error of the arm included, so the player compares one throw flown stiff and flown bending. The next "Repeat the throw" is the ordinary repeat. "Throw it 20 times" on the card of a series after the switch was flipped throws the same twenty throws again ([D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)). "Throw again" throws nothing: it puts the plane back into the hand ([D90](#d90-throw-again-puts-the-plane-back-into-the-hand-repeat-the-throw-throws-it-once-more-and-the-timeline-stays); changed 2026-12-11 after review R21: until D90 "Throw again" was the button that threw, and this text still named it).
- **The picture.** Bending paper is drawn bent in flight, in the replay, and at rest after the landing as the flight left it. A plane that folded up shows as it was at that moment. Stiff paper flies and is drawn unbent, but a stiff plane that folds up ends in the shape the bending model that watched it had then (`Simulation::watched_plane`, D68): from the end of its flight on, at rest, and at the end of the replay. (Changed 2026-12-12: until then it was drawn unbent there too, while its card said "Folded up in the air".)
- **The session journal** writes the paper of each throw (`"paper": "bending"`), the largest turn of its landing (`"bent"`, degrees), and the `paper-cli` call with `--bending` in the kept plane.

**Why off at the start.** The bending model is new: its numbers rest on one measurement still owed (a coin on a dart's wing, [flexible plane](../flight/flexible-plane.md)), and the trim of the presets (W5) was made for stiff paper. A player who did not ask for it gets the flight the rest of the program is tuned for. Off at every start, and not saved, keeps one comparison simple: the owner flips it, throws again, and flips it back.

**Why the bending is worked out beside the frames.** `FlexModel::new` takes 0.1 to 1.5 s natively for the planes of the gallery, and 0.6 to 1.0 s for the Classic dart in the browser (measured below). Every throw needs it since W5 (D68). Natively it runs on a thread of its own, started once the plane's stiffness is known: while the player rests on another screen, or in the second frame of the Throw step. The first frame after 1.0 s of frames takes it, and nothing takes it earlier ([D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at); until then the frame at 0.75 s took it, and a throw before then took it at once, waiting up to 716 ms). The time is counted in the frames' own seconds and the moment does not depend on the thread, so a session replays to the same states (D64). The browser has no second thread: it works the model out in the frame after the one that says "One moment", which blocks that frame. The state is typed (`flight::Bendable`: not asked, being worked out, known or refused), never a flag beside an optional model.

**Measured** on 2026-12-10, GTX 1650, with a load average of 34 from other work (times on an idle machine are about half). Natively with `cargo test --release -p paper-app --lib the_bending_of_the_gallery_planes_is_printed -- --ignored --nocapture` and `the_cost_of_drawing_a_bent_plane`; in the browser with `web-tests/tests/throw-bending.spec.ts`, which writes its numbers into the test's annotations.

| What | Native | Browser (Chromium, Classic dart) |
|---|---|---|
| Working out how the plane bends (`FlexModel::new`) | 182 ms (The Basic) to 1541 ms (Nakamura lock), on its own thread | One frame of 600 to 970 ms over two runs, on WebGPU, WebGL2, the phone profile and the software adapter |
| The scan for the mark "can fold up" | See [D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at) | See [D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at). Entering the Throw step with the switch off: one frame of 300 to 470 ms that builds the model, then the scan's frames |
| A bending flight | 0.08 to 0.26 s per second of flight (once 0.34), against 0.04 to 0.19 for stiff paper | Frames of 34 to 38 ms against 19 to 22 ms for stiff paper on the graphics card profiles (28 against 10 ms in software): the flight plays at about 28 frames a second |
| Drawing the bent plane (renderer), measured again on 2026-12-11 after F4-render | Classic dart 1.3 ms per frame (worst 3.0 ms) against 0.4 ms unchanged; The Champ 6.7 ms (worst 25 ms) against 0.7 ms; The Basic 1.3 against 0.6 ms. Before F4-render: the Champ 189 ms (worst 436 ms) | not measured apart |
| `FlexModel::bent` per frame | 0.01 to 0.03 ms | |

The browser is slower than the budget of 0.2 s per second of flight: a bending flight there costs about 0.6 s per second of flight, and the flight plays at about half the frame rate. It is shown anyway, slower, rather than hidden: the flight stays the same flight, and nothing waits on it. Natively the renderer analyses the layers of a bent plane anew only once a layer has tilted by 0.3° (F4-render); a bending Champ costs it 6.7 ms a frame, at worst 25 ms. Until F4-render every frame analysed them anew, 189 ms a frame for the Champ, about 5 frames a second.

**Rejected.** A switch that is saved with the plane or the settings: a player would forget it is on, and every later throw would differ from the stiff flights the tips and the trim were made for. Hiding the switch in the browser: it works there, only its first preparation blocks a frame. A repeat with a new error of the arm right after the switch was flipped: the two flights would differ by more than the paper. Flying stiff paper with the older check until the bending model is there (W5): one throw could fold up or not by the moment it was thrown. Keeping `CheckedFlight` for a plane without a bending model: a second rule on the screen for a case no plane of the gallery has.

**Limits.** In the browser the frame after the switch blocks for the bending model, 0.6 to 1.0 s for the Classic dart, and a bending flight plays at about half the frame rate. Natively a frame of a bending Champ costs the renderer up to 25 ms. What the mark "can fold up" promises, and what not, is in [D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at). Since W5 the browser builds the bending model on the first visit of every plane, also with the switch off. A replay shows the shape at the kept state at or before the moment shown, 5 ms apart.

## D77: The mark "can fold up" is the slowest speed a test throw folds up at

**Decision.** (Added 2026-12-11, after review R13.) The screen never states a limit of folding up that the plane's own throws contradict.

- **The mark.** The red mark "can fold up" on the gauge and the speed slider is the slowest speed of the slider at which a throw at the angles that are set folded the plane up, in a test throw or a throw of the player's. Below it every test throw held. It exists for each paper ([D73](#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)) and each set of release angles: the exact fields as they stand, or by aim and hold the aim's angle rounded to 5° ("The mark "can fold up" is for 45° up.").
- **The scan** (`throw_stage/flight/fold_search.rs`). Each speed gets three test throws: exact, and with the arm's error at its usual size to the right and to the left (`settings::usually_off`: path and wings turned the same way by half the bound of `release_error` at that charge). They fly as a throw of that paper flies (`Stepper::new`), to their end or for 2.5 s. First at the top of the slider, 25 m/s (35 m/s until the throw loop round, see [Throwing](#throwing)): if all three hold, the scan ends without a mark. Otherwise it goes up from 2 m/s in steps of 0.5 m/s and ends at the first speed at which one folds up: that speed is the mark. Until a speed folds the plane up the scan goes up 1 m/s at a time, then tries the 0.5 m/s between that speed and the last that held. A frame without a flight either starts one test throw (`Stepper::new`, 1 to 6 ms natively) or runs 100 physics steps of one (2.5 to 4.7 ms natively on a quiet machine, about six times that in the browser), and asks for the next frame until the scan ends. While it runs, a line of the panel says "Looking for the speed it can fold up at.", so a slider without a mark does not read as "never folds up"; where it stands is in [D80](#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps). A scan left for other angles goes on from where it was when the player comes back; an airframe keeps the scans of 32 cases. Until a scan ends there is no mark, so it states nothing.
- **A throw that folds up.** A throw of the player's, or of a series, that folds the plane up lowers the mark of its angles and paper to its speed. If the scan had ended without a mark, it scans again from 2 m/s up to that speed; if it runs, it tries the speeds between its last that held and that throw 0.5 m/s apart.
- **The card of a fold-up** says what happened: "Folded up in the air 1.5 s after the release, at 3.6 m/s." (the time of the fold and the speed then), or "Folded up as it left the hand.". Which part folded has no name a player knows, so it is left out. If the mark of the throw's angles and paper is known and no faster than the throw, the card adds "It can fold up from 5.0 m/s on. Every slower test throw held." It shows no tip: the report's tip after a fold-up is "Throw it slower, below …" with a speed of the stiff plane's handling.
- **Bending paper.** The report works its tips out from the plane's stiff handling: the speeds it glides at, its balance and its turn. A card of bending paper, and of a series of it, therefore shows no tip. The two lines under the speed slider are scoped to stiff paper while the switch is on ("Yellow: with stiff paper it glides when thrown at … to … m/s. Above … it rears up or loops."; "With stiff paper, a small error of the release dies down."). The line under the switch says only what holds for every plane: "The wings give way under the air."
- **The bending model is taken at a moment the frames set.** Natively it is worked out on its own thread, and the first frame after 1.0 s of the Throw step's frames takes it; nothing takes it earlier, a throw neither. A throw made before then waits in the hand, the hint line says "One moment: working out how this plane bends. Then it flies.", with the switch off or on, and the throw flies when the model is taken; Escape calls it off. If the work still runs then, that one frame waits for the rest.
- **The card of a series.** "Throw it 20 times" after a flip of the switch throws the same twenty the other way; without a flip it throws twenty new throws of the throw that is set up. "Throw again" puts the plane back into the hand, as on the card of a flight ([D90](#d90-throw-again-puts-the-plane-back-into-the-hand-repeat-the-throw-throws-it-once-more-and-the-timeline-stays); until the round "throw loop" it threw the twenty again).
- **The flight panel** shows the list of a flight's events below its readouts, so "Bent up to" stays in sight in a replay at 1280 by 800.

**Why.** R13 swept every plane of the gallery with both papers, 10°, 30° and 45° up, every 0.5 m/s from 2 to 35 m/s, and found the old mark contradicted. Three findings decide the design:

- The arm's error decides. The stiff Basic folds up from 8.5 m/s at 10° up with the usual error, from 22.5 m/s without it. The old search threw only exact throws, so its mark stood at 17.2 m/s while 17 of 20 throws of a series at 13 m/s folded up.
- Folding up is not one range of speeds. The bending Basic folds up at 5.0 to 5.5 m/s 45° up, holds from 6 to 15.5 m/s, and folds up again from 16 m/s; at 10° up it folds at 10 to 10.5 m/s and from 14.5 m/s. A search by halving assumes one range and misses the lower one. The mark is therefore the slowest speed at which it can fold up, worded "can", not a limit above which it does.
- Folding up can come late. The bending Basic tossed at 5 m/s 45° up climbs, stalls and folds up in the dive 1.51 s after the release; the old test throws flew one second. Over the sweep the latest fold-up of a test throw came at 1.58 s, 99 in 100 within 0.63 s; 2.5 s leaves room and cuts the long glides short.

At the top of the slider the release load is five times or more the load of any dive from a slow toss (ten times at the old top of 35 m/s), and over the sweep every case that folds up at some speed folds up at 35 m/s (9 of 48 cases: The Basic with both papers, The Stable with stiff paper). With the top at 25 m/s every mark of the table below stayed where it was (checked on 2026-12-11 at 10°, 30° and 45° up with both papers). A plane that holds at the top is not scanned further: for six of the eight planes a full scan would cost up to about a million physics steps, minutes of frames in the browser, for a mark that does not exist.

**Cost**, measured on 2026-12-11 natively in release with `cargo test --release -p paper-app --lib the_mark_holds_over_the_sweep -- --ignored --nocapture` (one case after another; load average 4 to 43 from other work). On a quiet machine (load average 2 to 5) a step of a test throw costs 25 to 47 µs and the longest single step took 0.38 ms; starting a test throw costs 0.9 to 6.3 ms. A frame of the scan does one of the two, so about 4 ms natively. No frame waits for a thread.

| Plane and paper | Mark at 10°, 30°, 45° up | Test throws | Frames natively | At 60 frames a second | Scan per frame natively, mean (slowest) |
|---|---|---|---|---|---|
| Six planes with both papers, The Stable with bending paper | none | 3 | 16 to 153 (at the top of 25 m/s up to 153, see below) | 0.3 to 2.6 s | 5 to 10 ms (at most 31 ms under load) |
| The Basic, stiff | 9.5, 9.0, 11.0 m/s | 27 to 36 | 940 to 1,269 | 16 to 21 s | 9 to 10 ms (51 ms) |
| The Basic, bending | 10.0, 9.5, 5.0 m/s | 14 to 33 | 381 to 1,064 | 6 to 18 s | 3 ms (9 ms) |
| The Stable, stiff | 17.0, 17.5, 18.0 m/s | 50 to 57 | 1,739 to 1,946 | 29 to 32 s | 7 to 20 ms (70 ms under load average 43) |

Since the top is 25 m/s the three test throws of a plane that holds there fly the full 2.5 s more often: measured natively on 2026-12-11, the Classic dart takes 153 frames at 10°, 30° and 45° up with both papers, the Nakamura lock 139 to 153, the most three test throws can take (51 frames each); at the old top many ended sooner. On entering the Throw step the screen takes the bending model after its first second of frames, so the Classic dart's first visit comes to rest after 211 frames natively, against 116 at the old top: the mark comes about 1.6 s later at 60 frames a second. In software rendering the same visit drew 150 to 153 frames in 65.8 to 91.9 s (load average 5 to 21), so the browser tests' wait for rest is now 140 s, a third of their 420 s timeout (`web-tests/playwright.config.ts`; it was 80 s).

The means above 4 ms include the work of the plane's throw speeds, which the scan did in every frame when this was measured; it now does it only when it starts a test throw. Measured in the browser (Chromium, WebGL2, `PAPERPLANE_MEASURE=1` and the test "The Stable's mark can fold up costs the browser this much" in `web-tests/tests/throw-bending.spec.ts`, load average 11): The Stable, stiff paper, 10° up, takes 29.5 s and 1,745 frames from entering the Throw step until its mark stands, with frames of 14.4 ms on average, drawing included. The longest frame, 389 ms, is very likely the one that works out the bending model on entering (D73 measured 300 to 970 ms for it); the measurement does not tell the frames apart. With 25 steps a frame in the browser it took 149 s and 6,870 frames, and a plane that holds kept a software-drawn page from resting for over 80 s, so the browser runs 100 steps a frame too.

Against the first form of D77 (every 0.5 m/s, 400 steps a frame) the scan makes about half the test throws, and its frames are about a quarter as long and about twice as many. One mark changed: the stiff Basic 10° up, from 8.5 to 9.5 m/s. With the usual error it folds up at 8.5, holds at 9.0 and folds up from 9.5 m/s; the steps of 1 m/s try 8.0 and 9.0. Its exact throws fold up only from 22.5 m/s, and a throw that folds up at 8.5 lowers the mark.

**Rejected.**

- Test throws with the arm's largest error as well: the stiff Basic folds up at 2 m/s 45° up only with an error at its bound, and holds from 2.5 to 8.5 m/s; such a mark would warn of every gentle toss. It would also cost two more test throws per speed. A hand throw that folds up below the mark lowers it instead.
- A band of the speeds that fold up: it needs the whole slider scanned for every plane that folds, and a slider with several red stretches says less than one sentence with "can".
- The scan on a thread: its result changes what the screen shows, and a session must replay to the same states (D64).
- A mark for every degree of the aim: each move of the pointer would start a new scan.
- A throw that takes the model at once, waiting for the thread (D73 until now): it froze its frame for up to 716 ms on a plane's first visit.
- Taking the model in whichever frame finds its work done (D77 at first): the same input then gives another session when the thread finishes at another moment, so no session with an early throw replays exactly (D64).
- Steps of 2 m/s before the first fold-up: they pass over The Basic's range of 5.0 to 5.5 m/s 45° up with bending paper.
- A budget of time per frame instead of steps: the scan would then end in another frame on another machine, and the mark with it (D64).

**Limits.**

- Between two speeds of the scan, and with an error larger than the usual one, a throw can fold up below the mark; the mark then goes down to it. By aim and hold the mark is that of the aim's angle rounded to 5°.
- That a plane which holds at the top of the slider holds at every speed is true of the gallery, not proven for every plane a player folds. A throw that contradicts it starts the scan.
- Natively the frame that takes the bending model waits for its thread if the work is not done after 1.0 s of frames: for the Nakamura lock on a loaded machine (1.5 s measured) about half a second, at most the rest of the work. The hint line already says "One moment" then.
- Between two speeds of the coarse scan below the first fold-up, a narrower range of speeds that folds up than 1 m/s can be missed; none of the gallery is that narrow.
- The scan is long for a plane that folds up: natively up to about 1,950 frames, half a minute at 60 frames a second, for The Stable; in the browser about half a minute (see the cost, and in [D80](#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps) why it stays that long). Meanwhile the screen does not sleep. The random player's check that a screen comes to rest counts the frames of a running scan apart, up to the most one scan can take (`throw_stage::MOST_SCAN_FRAMES`: 204 test throws of at most 52 frames).

## D80: What the scan shows moves nothing, and the random player's frames last as long as their steps

**Decision.** (Added 2026-12-11, round L1.) A line or a mark that the scan of [D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at) brings or takes away moves no control and no other text of the throw panel. The owner's rule from his test: the interface does not shift under interactive elements.

- **The scan's line** "Looking for the speed it can fold up at." stands in a place that keeps its height (`panels::note_in_place`): the place is as high as the tallest of the texts it can show at the panel's width, also when it shows none.
  - In both ways to throw the place under the speeds shows the scan's line, then the paper and angle the mark is for (""Can fold up" is for this paper, 10° up."), or, when no test throw folded the plane up, "No test throw 10° up folded it up.". A plane that cannot bend leaves the place empty. The mark comes and goes with the angle and the paper, and the owner took that for a bug (request 88); until 2026-12-11 the exact values showed the scan's line only, in the place of the release error's line.
  - With the exact values the release error's line ("A small error of the release dies down." and its kin) stands at the end of the panel, under the sliders of direction, tilt and bank. A panel 800 points high has no line to spare above the balance.
- **The row of the marks' names** under the speed slider is there before the first mark (`widgets::Names::OneRowKept`). Two names that would run into each other move aside in the row instead of one going a row lower. Before, the row came with the first mark: when the scan found the stiff Basic's mark while the player typed a speed or a tilt, the panel below the slider moved down by a row, about 23 points. Other scales keep `Names::Stacked`.
- **The random player's frames** of "Throw it 20 times" take the time of their physics steps: after a frame that ran `steps` steps of a series, the window comes back `steps` × 50 µs later (`random_play::STEP_TIME`, the upper end of the 25 to 47 µs a step costs natively; at least one frame of 1/60 s). Before, every frame took 1/60 s, so `series_budget` raised the steps per frame by half each frame up to its top, 6,400 steps, and on a loaded machine such a frame passed 1 s of processor time and was reported as `SlowFrame` although the real program never gets there. Now the budget settles at 600 steps, 30 ms. The time comes from what the frame did, not from a clock, so a seed gives the same run on every machine.
- **The scan keeps its length**, up to half a minute for The Stable with stiff paper.

**Why.**

- A control that moves while the player reaches for it, or a field that moves while he types into it, takes the wrong click. The scan ends at a moment the player does not choose, so its changes must not move anything.
- A place of fixed height is simpler and surer than a line that appears only where there is room: the height comes from the texts themselves, so a longer wording or a narrower panel cannot break it.
- The real program's budget grows only while frames come within 20 ms, and a step costs at least 25 µs, so it never reaches 6,400 steps. A random player that gave every frame 1/60 s tested a program that does not exist.
- To shorten the scan below 10 s, three conditions had to hold together: the marks stay as they are, sessions replay exactly ([D64](../architecture/logging.md#d64-the-input-record-holds-every-call-into-the-core)), and no frame costs more than a scan frame costs now. The measurement (native, release, one case after another) shows no way that meets all three:

| Plane, paper, angle up | Frames | Test throws | Mark |
|---|---|---|---|
| The Stable, stiff, 10° | 1,739 | 52 (8 flown the full 2.5 s, 2 folded up, 42 landed earlier); 170,843 steps | 17.0 m/s |
| The Stable, stiff, 30° / 45° | 1,933 / 1,946 | 54 / 55 | 17.5 / 18.0 m/s |
| The Basic, stiff, 10° / 30° / 45° | 940 / 951 / 1,269 | 29 / 27 / 33 | 9.5 / 9.0 / 11.0 m/s |
| The Basic, bending, 10° / 30° / 45° | 1,064 / 951 / 381 | 30 / 28 / 14 | 10.0 / 9.5 / 5.0 m/s |
| Every other plane and paper | 16 to 153 | 3 | none |

Most of The Stable's frames are steps of test throws that hold. The ways to save them each break a condition:

- More steps per frame: the slowest scan frame now costs about 100 steps plus the start of a test throw, about 11 ms; at most about 1.3 times as many steps fit in that, not the three times that 10 s needs.
- Ending a test throw early once it "surely holds": no criterion was found that keeps every mark; 2.5 s is there because a fold-up came as late as 1.58 s (D77).
- Skipping the left error throw where the right one held: with stiff paper the two mirror each other to 1e-7 m, but with bending paper they differ by metres (the bending Classic dart at 35 m/s: 2.5 s against 1.04 s of flight), because the bending model is not symmetric. A skip would rest on a symmetry that is not proven.
- Error throws only near the speed that folds up: stiff paper gives no margin to tell how near.
- Work on a thread or by time per frame: it breaks exact replay (D64, D77).

**Rejected.**

- The scan's line on its own row that appears only while the scan runs (D77 until now): at 1280 by 800 it pushed the last row of the throw panel out of sight.
- One row of names kept for every scale: the gauges of the flight panel never change their marks, and a row under each costs height there.
- A random player that measures its frames by the clock: the same seed would then run differently on another machine.

**Limits.**

- The other parts of the throw panel that came and went are fixed by [D92](#d92-nothing-moves-under-the-pointer).
- Three names close together in one row can still be moved aside so far that a name no longer stands under its tick; the gallery's planes have two marks at most.
- `STEP_TIME` is a fixed guess of the native cost; in the browser a step costs about six times as much, so the random player tests the native budget only.

## D86: A plane's page has one main action, and its step tabs open the plane shown

**Decision.** (Added 2026-12-11, request 90.) A plane's page in the gallery has one large button at the top of its actions, "Open this plane". It takes the plane shown into work and opens the Fold step with every fold made. Under it, two smaller buttons: "Fold it step by step" opens the same plane at its bare sheet, and "Throw it" opens it in the Throw step. While a page is open, the step tabs in the top bar mean the plane on the page, too: "Throw" there opens the shown plane in the Throw step, and the tab is off if that plane cannot fly.

- **Unsaved work is never lost silently** ([D52](saving.md#d52-the-plane-in-work-is-kept-by-itself)). Each of the three buttons and each tab replaces the plane in work. If that plane has unsaved changes, the program asks first, with both names: "“My plane” has changes to its folds and its shape that are not saved. If you open “Classic dart” now, they are lost." The answers are "Open", "Save mine first" and "Keep mine". "Save mine first" saves the plane in work (asking for its name on a first save, [D87](saving.md#d87-saving-asks-for-a-name-and-quitting-says-what-is-kept)) and then opens the chosen plane.
- **The plane in work itself.** On the page of the plane that is in work, unchanged, the buttons and tabs open it again as the page shows it: "Open this plane" with every fold made, "Fold it step by step" at the bare sheet. Nothing is lost, so nothing is asked; a special case that only moved to the step would make the same button do two things.
- **Test names.** `gallery-open` for the main button; `gallery-fold` and `gallery-throw` stay for the other two; `replace-plane-confirm`, `replace-plane-save` and `replace-plane-cancel` for the answers.

**Why.** The owner pressed "Throw" in the top bar on the page of the Classic dart with a blank sheet in work, and the Throw step opened with the blank sheet (request 90). The tabs acted on the plane in work, which the page hides. On the page the player looks at one plane, so every control there means that plane. A page with two filled buttons of the same weight did not say which one to take ("Still unintuitive", the same request); one main button does, and its name says that the plane becomes the plane in work, which is what the question afterwards talks about.

**Rejected.**

- Step tabs that stay on the plane in work while a page is open: the cause of request 90.
- Hiding the step tabs on a page: the top bar would change its shape between the grid and a page, and the player would lose the shortest way to the Throw step.
- "Fold it" or "Use this plane" as the main button: "Fold it" is mixed up with "Fold it step by step", and "use" says nothing about what happens to the plane in work.
- The old question "Replace the plane you changed?" with "Replace" and "Keep mine": it named neither plane and offered no way to keep the changes and still open the other plane.

## D88: The fold tools are free buttons at the top of the view

**Decision.** (Added 2026-12-11, owner's request, row 99 of the requests.) The tools of the Fold and the Shape step are free buttons over the 3D view: each an icon drawn in the theme's line weight with its label under it, on a small paper backing of its own, with no bar or card around the row. They stand at the top centre of the view in three bands, each at a place that follows from the view alone:

- **The top row**: in the Fold step the three basic tools and "Advanced" with the other two ([D112](#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)), Valley, Mountain and Crease, "Other folds" ([D89](#d89-tucks-and-reverse-folds-are-reached-from-a-button-that-is-always-there), [D113](#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)) and "Mirror"; in the Shape step "Bend a corner" and "Mirror". Where the tools and kinds do not fit in one line of the view, as on a phone, one button opens a list of the tools and one a list of the kinds; each shows the name in force and is as wide as the longest name. Where even that does not fit, the row flows into a second line, as text does.
- **A note under it** says what the tool does in the words of the action (row 95): "Pick a point, then where it should land: the paper folds so that the first lands on the second." It keeps the height of the longest note of the screen, so nothing under it moves when the tool changes.
- **The line's row under the note**, while a line waits. In the Fold step "Fold", "Cancel", "Other side", "Flaps" and "Use the nearest line that works", always these five in these places; in the Shape step "Bend", "Cancel", "Other side" and "Flaps". A button that does not apply to this line is off in its place, and its tip says why ("Only one flap lies on this side of the line."). "Use the nearest line that works" is on for a refused line the engine offers a nearest line for. "Flaps" opens a list, in both steps. The row's places are kept while no line waits.

Every button of a row has one place and one width, the width of its longest label ("Fold", "Fold both sides", "Crease" and the others for the button that folds), and a row stands centred on all its places, those of off buttons too. So nothing in a row moves when a tool or kind is chosen, a line comes, is turned, refused or made a crease, or a bend line comes and goes (row 87). A button that is off takes the press, shows its reason, and does nothing: the paper under it gets neither the press nor a drag. Its reason is its tip, and a click or tap on it also puts the reason into the hint line: a finger does not rest on a button, so on a touch screen the tip never shows (added 2026-12-12, weakness row 115). The screen keeps which button was pressed, not the sentence, and shows that button's present tip while the button is still off, until the next press of the pointer or of a key. A refusal or a problem keeps its place in the hint line: the tip never replaces it. The buttons of a refused line say that the hint line gives the reason.

While a list of the rows is open, every other free button is off in its place. It takes the press, which closes the list, and does nothing else, and Enter folds nothing. So no button acts on the line behind a list: "Fold" cannot skip the question about later steps, and "Other side" or "Mirror" cannot change the line under the list. A list closes when what it chose from goes away: when its own button turns off (the line has one flap left), when the large crease pattern opens, a step changes or undo acts.

The camera frames the paper in the part of the view below the bands (`fold_stage::tools::framed_between`, which counts the bands in steps of 8 points so that the text's rounding to pixels does not move the camera), and the cards (the measures, the reason of a refusal) keep to that part too: no card lies over a free button. A list opens right under its button, inside the view, and may lie over the note and the line's row, whose buttons are off while a list is open; it never covers its button or the row it stands in above it. (Changed 2026-12-12, request 161: the lists kept to the part below the rows too, so the list of "Advanced" opened below the place of the line's row, about 130 points under its button in the owner's window, also while no line waited and the row was empty. The test `fold_stage::tests::aligning::a_list_opens_at_its_button` presses each list button of the top row in five windows and compares the rectangles.) Where that part holds no field of the measure card, the card does not show, and the points of the line still move by hand; at or above the smallest size of D111 it always holds every field. The hint line stands in the place of the note ([D116](#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats)); there is no bar at the bottom. While a list lies over the note, the hint stands at the bottom of the view. Labels are on; the widget takes a parameter that turns them off, ready for a setting (`widgets::Labels`). Every button's tip names its key, and with a mouse the buttons of the top row show it in their upper right corner (D112): 1 to 5 choose a tool, V, M and C a kind, T opens the list of moves, Enter folds, Escape cancels, Ctrl+Z and Ctrl+Shift+Z undo and redo. A button pressed with the pointer gives the keys back, so Enter after a press on a tool folds the line that then waits. The keys do nothing while a field or a slider has the focus. While the crease pattern lies large over the view (row 100), the keys of the step wait: Enter folds no line the pattern hides, and the keys of the tools, the kinds, the moves and the walk do nothing. Escape closes the pattern. Undo and redo (Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y and the buttons in the top bar) and Ctrl+S act as everywhere; undo, as always, also drops the line that waits. Undo acts behind the pattern because the pattern shows the steps it changes: the player sees the crease go or come back.

**Why.** The owner asked for buttons with icons and labels in the scene rather than a bar, at the top or the bottom of the view. The top it is, on every screen: when the sheet of an upright phone opens, the bottom of the view moves up and the sheet's grip reaches into it; the top never moves, so the rows stand still while the player points at them ([D80](#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps)). The Fold camera looks down from the near end of the sheet, so the top of the view showed only the mat, and the lists open downward into it. The same buttons in the same places for every line let the hand learn where "Fold" is.

**Rejected.**

- The bottom of the view: it moves with the sheet on an upright phone, and the grip's target reaches 28 points into it.
- The bottom bar as it was: the owner does not like it. The bar stayed with the hint line only until 2026-12-13, when it went ([D116](#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats)).
- A row whose buttons change with the state, as the tool row did ("Fold" in the place of "Point to point"): a second click landed on the tool that took the button's place (finding 9 of the second review). The line's row has a place of its own.
- A row of only the buttons that apply, each as wide as its label now, as the rows were at first: a row centred on fewer or narrower buttons moved the others under the pointer (finding 1 of the review R17). A button that comes and goes, such as one per flap, is a list under one button instead.
- Labels only in the tips: the owner wants them always on now.

**Limits.** Where the view is too low for all three bands with a third of it left below them, or with too little room below them for the measure card of the line that waits, the note gives way first. A button that still does not fit whole above the reach of the sheet's grip is left out; Enter and Escape still work. On every screen at or above the smallest size of [D111](#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing) no button is left out and the measure card shows every field: the rows ask the shell for a view as high as the top row, the line's row and the card's fields together, and the sheet pulled up from the bottom leaves the view that high ([D37](#d37-a-floating-card-is-never-cut-the-sheet-makes-room)). Where the view is lower than twice the card with its sliders, the card shows its fields without the sliders, side by side where the view is wide enough. Below the smallest size the screens do not show. Where the note gives way, the hint line stands at the bottom of the view (D116).

## D89: Tucks and reverse folds are reached from a button that is always there

**Decision.** (Added 2026-12-11, rows 97 and 98.) Every kind of fold has a way that shows on the screen. Point to point, edge to edge, two points and free were the four tools (align joined them as the fifth, [D112](#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)); valley, mountain and crease the kinds. The tuck and the two reverse folds stay what [D56](#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills) made them, moves of a line that waits, and are reached from a button in the top row that is always there: "Tuck, reverse", since 2026-12-12 "Other folds" ([D113](#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)). While no line waits it is off, and its tip says why and what the moves are: "Choose a fold line first. This then makes it a tuck, which slides the flap under the layers above it, a reverse fold, which turns the tip of a flap folded in two inside out, or a squash, which opens a flap and presses it flat." For a crease it is off with "A crease makes no tuck, reverse fold or squash. Choose Valley or Mountain." Once a line waits it opens the list "What the line does", which says for each move whether this line makes it and why not (D56). Its key is T. (Changed 2026-12-12 by [D120](#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs): the button is never off.)

**Why.** The owner did not find the reverse folds: the button of the list showed only while a line waited, and it was named after the move the line made ("Plain fold"), which does not read as the way to a tuck. A tuck or a reverse fold needs a line, and whether it works depends on the line, so it cannot be a tool of its own; but its button can be in sight from the start and say what it waits for.

**Rejected.**

- Tools of their own beside the four: a tuck is no way to choose a line, and the engine decides per line whether it works (D56).
- Four buttons for the four moves in the top row: about 920 points with the tools and kinds, wider than the 720 points of the view on a desktop.
- The button named after the move the line makes: the owner read "Plain fold" as a state, not as the way to the other moves.
- Hiding the button while no line waits: a control that is not there cannot tell the player that it exists.

## D90: "Throw again" puts the plane back into the hand, "Repeat the throw" throws it once more, and the timeline stays

**Decision.** (Added 2026-12-11, round "throw loop", requests 83 and 84.) The loop of the throw screen is the owner's: set up the throw, see it fly, go back and forth in its timeline, put the plane back, throw again.

- **"Throw again"** on the card of a flight or of a series puts the plane back into the hand, set up as the last throw was: the arrow and the exact fields keep what the player set, in both ways of throwing; the error of the arm moves neither (changed 2026-12-13, [D118](#d118-an-arrow-at-the-plane-sets-the-throw): after a throw by aim and hold the exact fields held the values the hand threw, a second copy of the throw that made the arrow jump when the player switched to the exact values). The player then throws it as it is, or changes it first. It throws nothing. A click on the plane does the same (changed 2026-12-13, [D117](#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view): it was a still press anywhere on the hall); Space throws, as before: at once with the exact values, by charging with aim and hold.
- **"Repeat the throw"** stands among the tools right after "Throw it 20 times" ([D116](#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats)). It throws the last throw once more as a hand repeats a throw: changed by the scatter of one throw of "Throw it 20 times" (`settings::scattered`, up to 5 % in speed, 3° in direction and angle, 2° in tilt, 4° in bank). Right after the switch "Paper bends" was flipped, with the flight's result or replay on screen, it throws the values of that flight exactly, the other way ([D73](#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)).
- **The last throw** (changed 2026-12-11 after review R21) is one value, what the player set and not what flew (`phase::SetThrow`): by aim and hold the aim and the strength the gauge showed at the release, before the error of the arm; with the exact values the fields as they stood at the press. The session keeps it from a launch until the next throw starts: a throw, a release, a repeat, which keeps it as it is, or "Throw it 20 times", whose throw becomes the last throw. Nothing else changes it: not a field, not a moved aim, not a press that was called off, not the pointer, not the switch between the two ways to throw. "Repeat the throw" reads only this value, so repeats do not add up their changes: a test lands, presses "Throw again" and "Repeat the throw" thirty times, with a mouse and with a finger, by aim and hold and with the exact values, and every repeat is a scatter of the first throw. (R21 found the repeat reading the aim of the hovering pointer and the fields, so the mouse's way from the card to the tool row changed the throw, and a repeat after "Throw again" threw another strength.)
- **When "Repeat the throw" is on** is derived from the last throw (`Phase::to_repeat`): with the plane in the open hand, a result, a replay or a series' result, if there is a last throw. Before the first throw it is there and off, so nothing moves when it turns on. During a flight, a series and a charge it is off.
- **A repeat is not an exact throw** (`phase::ThrowOrigin`): a flight knows whether the player threw it or a repeat did, and which throw was set. The card of a repeat of exact values does not call them exact.
- **The timeline** of a landed flight stands in a strip across the bottom of the view, in the result as in the replay, at the same place, on a desktop and on a phone (changed 2026-12-13, D116; it was the right half of the tool row on a desktop and the replay's alone on a phone). Its play button and its slider open the replay. Before the first landing, in flight and during a series there is none.
- The session log needs no new event: a repeat is logged as the throw it is (`Thrown`, with its values), and the press as `Pressed { control: "throw-repeat" }`.

**Why.** The owner pressed "Throw again" to reset and got a new flight at once ("when I click throw again it doesn't reset it"); the reset was a click on the hall, "hard to find". He asked for a button "that reproduces the last throw. Not exactly, but approximately", at the same place as "Throw it 20 times", and for the timeline "always shown after the throw". One measure of a repeated throw, the series', keeps one answer to "how different is a throw I try to repeat".

**Rejected.**

- "Throw again" throwing at once, as before: it is what the owner could not reset with.
- A repeat with the arm's error of aim and hold (`release_error`) instead of the series' scatter: two different measures of the same hand, and the exact values would have none.
- "Repeat the throw" on the card: it is wanted from the hand too, and the card goes when the plane is back in the hand.
- A second row for the timeline: the shell gave each screen one tool row (shared code), and a row more takes height from the view on every screen. Since D116 the timeline floats over the view instead.
- The timeline on a phone in place of the tools: it would hide "Throw" and "Repeat the throw".

**Limits.**

- The timeline shows the last landed flight only; with the plane back in the hand it is gone until the next landing.
- The throw controls in the scene that the owner asked for (request 85: a ball with three directions and a slider for the strength, in the hall) are built as one arrow at the plane instead ([D118](#d118-an-arrow-at-the-plane-sets-the-throw), 2026-12-13). Tilt and bank are still set in the panel only.

## D91: The throw screen turns and zooms its own view, the right button in every phase

**Decision.** (Added 2026-12-11, round "throw loop", request 86.) The throw screen places every camera itself, the player's own view too (`camera::OwnView` with the shell's `ViewOffset` measure; `CameraRequest::Set`, `Pointer::Screen`). It reads the input itself (`controls::Steer`):

- a drag with the right button turns the view in every phase, also with the plane in the hand by aim and hold, and throws nothing;
- a drag with the main button or one finger turns it in every phase wherever its press takes neither the plane nor the throw arrow (changed 2026-12-13, [D117](#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view): by aim and hold a press anywhere on the hall aimed), and without Shift ([D119](#d119-shift-and-a-drag-sideways-scrub-the-flight));
- the wheel, a pinch on a touchpad and two fingers zoom in every phase; two fingers also move the view;
- one tool among the tools of the screen ([D116](#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats)) gives the screen's camera back. It is named by what that camera does in the phase (`Phase::follows_a_plane`): "Follow the plane" where it follows a plane, in flight, after a landing and in the replay; "Reset the view" where it stands still, with the plane in the hand, during "Throw it 20 times" and on its result. (Changed 2026-12-11 after review R21: in a replay the tool row said "Reset the view" and the replay's card "Follow the plane" for the same action.) Where the tool stands is in [D92](#d92-nothing-moves-under-the-pointer).

The first change hands the view to the player, from the picture on screen, in the same frame. A right press while a throw is charged still calls it off, as before.

**When the player's own view ends** (added 2026-12-11 after review R21). It ends, and the screen's camera takes over, when a flight starts (a throw, a release, "Repeat the throw"), when the plane goes back into the hand ("Throw again" or a click on the plane), when "Throw it 20 times" starts, when a throw is refused, and when the player presses the tool above. A landing and the replay keep it: the view the player turned in flight shows the landing, the result and the replay of that flight. A throw that waits for the bending model keeps it until the flight starts.

**Aiming in a turned view.** The throw arrow ([D118](#d118-an-arrow-at-the-plane-sets-the-throw)) stands in the hall, so it turns with the view: a drag of its shaft keeps the point held under the pointer in any view. (Changed 2026-12-13: a press aimed by its place in the view, `settings::aim::at`, which is gone.)

**On a touch screen** one finger turns the view wherever it takes neither the plane nor the arrow, in every phase. Two fingers zoom and move it in every phase.

**Why.** The shell's orbit camera turns with any button on the view; with aim and hold the main button aims, so the screen had to give the whole pointer to the throw, and the view could neither turn nor zoom with the plane in the hand ("zoom doesn't seem to work here"). The owner asked for the right button.

**Rejected.**

- The shell's orbit camera with a filter for the right button: `core/scene.rs` is shared by every screen, and the other screens turn with any button on purpose.
- Turning with the main button while aiming, with a key held: a hidden gesture, and the main button is the throw.

**Limits.**

- The player's view is not kept inside the hall; zoomed out far it can look through a wall, as the other screens' orbit camera can.
- (Gone 2026-12-13 with [D117](#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view): one finger turns the view with the plane in the hand too.)

## D92: Nothing moves under the pointer

**Decision.** (Added 2026-12-11, round "throw loop", request 87.) The rule of [Layout](#layout) ("Nothing moves under the pointer") holds on the throw screen:

- **Lines that change with the paper** keep the place of their longest reading: the speeds' line and the release error's line read "with stiff paper" with bending paper (`panels::note_in_place`, as [D80](#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps)).
- **Under the switch "Paper bends"** no line comes or goes when it is flipped: what the switch does ("The wings give way under the air.") is its tooltip. A line shows only while the bending model is worked out where the player waits for it, and for a plane that cannot bend.
- **A throw that cannot start** says why in the hint line only, in red. The panel's own line under the angle moved the balance and the fields below it while the pointer was on "Throw".
- **"Bent up to"** in the flight panel is there for every flight of bending paper, with "–" before it bends, so the list of events under it stays where it is in the replay.
- **The tools** (changed 2026-12-11 after review R21; since 2026-12-13 at the foot of the throw panel or on the view, [D116](#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats)). Every tool has its place in every phase and is off while it has nothing to do (`panels::tools`, `panels::tool_lines`):
  - "Throw", where the panels are one sheet and the exact values are set, off during a series;
  - one place for "Throw it 20 times", "Skip to the end" and "Stop", as wide as the widest;
  - "Repeat the throw";
  - "Show the result", in the windows whose result card can be taken away (a part of the view above the timeline lower than 420 points, or too narrow for the full card with its margins, as between the side panels of a window 720 points wide), on only while the card is away;
  - the way back to the screen's camera ([D91](#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)), in a place as wide as the wider of its two names, on only while the view is the player's.

  Until then the last two came and went, so "Follow" moved under the finger when "Result" went. On the view of a phone the tools have short words ("20 throws", "Repeat", "Result", "Follow").
- **Where they stand.** Beside the panels they stand at the foot of the throw panel, which does not scroll (`widgets::panel_with_foot`), in lines as wide as the panel, so they stay in place whatever the panel shows or scrolls. They use the full words where these take no more lines than the short ones ("20 throws", "Repeat"), which a side panel needs. Where the panels are one sheet they stand on the view, at its upper left corner, without a card behind them, and flow into as many lines as the view's width needs, in every phase the same lines, so the places do not change with the phase. (Until 2026-12-13 they stood in the shell's tool row of one line, and the tools of the view went onto the view where the row was too narrow; R21 found the row scrolling without a bar on a phone 320 points wide.)
- **The replay** keeps the tools where they stand. Its card has "Back to the result" and the switch "Slow motion"; the timeline is the strip at the bottom of the view (D116).
- **A press after the screen became another** (added 2026-12-11 after review R21). The tool at the shared place changes with the phase, and the buttons of a card stand where other buttons stood. So for 0.35 s after the screen became another, and in no case before a pointer button that was down in that time is up, the screen takes no press: "Throw", the tools of the row, the buttons of the cards and the timeline are drawn off, and a press on the hall does nothing. "Another" is another phase, or the result's card taken away or put back (`phase::Face`). The rule is in one place: the session says whether the screen takes presses (`Session::takes_presses`, `throw_stage::SWAP_GUARD`), and every control of a phase is drawn through `panels::Presses`. The keys are taken all the time. egui does not hand out the system's double-click interval, so the time is one constant. (R21: a double click on "Skip to the end" started a series, one on "Back to the result" left the Throw step, and one on "Throw again" threw.)

Tests compare the rectangles of the controls before and after: the switch on a desktop and on phones 390 and 320 points wide (at 320 the line of the speeds takes a row more with bending paper), the bending model coming, a refused throw, and the tools through every phase with the player's own view and the card taken away. A test double-clicks every control that makes the screen another, in four windows, and compares the result with that of one click.

**Why.** The owner: "When I try to select the tilt via the number field, the panel somehow jumps around my mouse", and "a general rule to not shift the interface with interactive elements". A place of fixed height is the simplest way to keep it, as D80 found.

**Rejected.**

- A place for the line under "Paper bends" kept for its longest reading, as for the other lines: two lines more above the balance, which a window 800 points high has not.
- Scrolling the panel back to the control under the pointer after a change: the control still moves on screen.

**Limits.**

- By aim and hold a window 800 points high shows the balance drawing and its verdict without scrolling, but not the readout "Glides at" under them, which the reserved lines push below the edge; the player scrolls the panel for it. With the exact values it fits, since the release error's line stands at the end of the panel ([D80](#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps)).
- The bending model, when it comes in the first second of a visit, takes away the line "Working out how this paper bends." if the switch was turned on before: that moves the panel once, without the player's doing.
- The switch between the two ways to throw changes what stands under it: that is what it is for.
- For 0.35 s after "Throw again" a press on the plane starts no throw, and a button held through that time must be let go and pressed again. "Stop" is off for the first 0.35 s of "Throw it 20 times"; a series that is done by then cannot be stopped.
- Where the tools stand on the view, they cover its upper left corner, one or two lines of 44 points. With the sheet open the view can be only as high as the result's card and the timeline (the phone 320 points wide; the one of 390 points under the warning of a software renderer). There they cover the card's upper part; closing the sheet, or taking the card away, frees both.
- Whether the result's card can be taken away follows the size of the view. So on an upright phone 390 points wide "Show the result" has a place while the sheet is open and none while it is closed. The way back to the screen's camera stands after it and moves when the sheet opens or closes, while the finger is on the sheet's grip.

## D111: Below the smallest size one message replaces the screens, and changes nothing

**Decision.** (Added 2026-12-11, owner's request: "Iphone 17 and similar is good enough. If the phone or window are too small just give an error message"; for a window the message is transient. Measured anew 2026-12-12, after the review R28.) Paperplane has a smallest size for each kind of controls, in points of the part of the screen inside the safe area: `ui::room::FOR_A_FINGER` for the 44-point controls of a touch screen and `FOR_A_MOUSE` for the others. `Smallest::of` picks the one for the controls the widgets use (`Metrics`: a finger's once the platform says so or a touch was seen). Each is a list of sizes, a staircase that trades width for height, and a screen is large enough if it holds one of them:

| For a finger | For a mouse |
|---|---|
| 828 by 388 points | 828 by 300 points |
| 788 by 448 | 788 by 348 |
| 596 by 500 | 596 by 388 |
| 468 by 572 | 476 by 436 |
| 348 by 624 | 348 by 488 |
| 320 by 684 | 320 by 536 |

(Changed 2026-12-12 with [D113](#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which): "Other folds" is shorter than "Tuck, reverse", so two sizes for each kind of control became narrower, 616 to 596 and 356 to 348 points wide; below them the measure card is what no longer fits. Since [D116](#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats) took the bar at the bottom away, 2026-12-13, the fold screen fits 72 to 112 points lower than these sizes, but the throw screen does not yet: at 828 by 276 points for a finger its tools cover the result card. So the sizes stay as they were, larger than the fold screen needs, and `a_size_4_points_smaller_leaves_a_control_out` is ignored until both screens are measured anew.) Each size is the least on the 4-point grid of D18 at which the Fold and Shape steps show every control whole, measured with the limit off. Since the fix round of 2026-12-12 the survey also opens the list of the advanced tools, shows the lines of a pair, opens "What the line does" and takes the squash, and shows the dots of a tip that opens at several folds; a control counts as cut when a panel or the window cuts it (`Control::is_cut`). The list "What the line does" shows its five entries with their second lines where they fit. Where the view is too low for that, each entry is one line, its name, and the hint line says the second line of the entry under the pointer, or else of the move the line makes. Where the view is too low for the names in one column, they stand in columns, as many rows as the view holds under the title, read down the first column and then the next; the arrow keys go through them in that order, left and right to the next column. The columns open to the right of "Other folds" and to the left only as far as the view needs, and while the list is open it may cover the line's row, "Fold" and "Cancel" included: the player's next act is to take an entry or to leave the list, and Escape or a press beside it closes it without acting on what lies under it. The list never covers its button or the top bar and never leaves the view. Every smallest size shows all five names without a scroll, each entry 44 points high for a finger (changed 2026-12-12, fix round F32: a phone on its side showed one and a half entries; `fold_stage::tests::room::the_moves_show_whole_where_they_fit`, whose `MOVES_COLUMNS` names the sizes with two columns, since D116 only the two on a phone's side, and `survey`, a grid of 40 points from 320 to 880 for both kinds of controls, then refined to 4 points at each step of the staircase). Only the width of the narrowest is a choice: no phone in use is narrower than 320 points, and the fold screen would fit a little narrower. The finger needs 88 to 148 points more height than the mouse at the same width, so the two lists stay apart.

`TooSmall::of` is the one function that says whether a size is enough; the shell asks it in every frame, from the frame's size, and stores nothing. On a screen below every size of its list the shell shows, in place of everything else, the whole window as paper with one sentence in the middle. The sentence depends on the platform's pointer, not on the controls: a phone or tablet is a screen whose main pointer is coarse (a browser's `(pointer: coarse)`, `FrameInput::touch`); a laptop with a touch screen has a fine pointer, and is a window even after a tap.

- a fine pointer, or the native program: "Make the window larger: Paperplane needs more room.";
- a coarse pointer, a screen wider than high whose long side is at least the least height of an upright size (572 points for a finger): "Turn the phone upright: Paperplane needs more room.";
- a coarse pointer otherwise: "Paperplane needs a larger screen or window." It holds for a small phone and for a narrow pane of a tablet alike.

What is known of a phone on its side is its size now. What it keeps when it is turned is not known: the safe area moves from the sides to the top and bottom, and a browser's bars change. So the shell does not work out the upright size by swapping the sides and insets; it says "turn it upright" only where the long side is high enough, and it never says that the screen itself is too small.

The sentence is centred, each line in the middle, and wrapped at the narrowest width that needs no more lines than the width of a card: the lines come out about as long as each other, and no word stands alone on the last.

The message has no control and changes nothing. What the shell shows is one type, `Shown`: the screens with their layout, or the message. While the message shows, no screen, panel, menu, dialog or key reaches the program's state: the plane in work, the open step and its tab, an open menu or dialog and what was typed into it, the line that waits, a selection and the open sheet stay as they were, and so does the keyboard's focus, which the shell gives back to its control. No picture is rendered or freed, no plane is worked out for flight, and a notice's time stands still: it wakes no frame, so the program draws nothing until something happens, and the notice shows for the time it had left when the screens come back. A throw in flight waits: the Throw step counts the flight's time in the frames it runs, and it does not run behind the message. The plane in work is still kept on disk (D52), and closing the window keeps it and closes, as anywhere; only where it cannot be kept does the question before quitting show, over the message ([D87](saving.md#d87-saving-asks-for-a-name-and-quitting-says-what-is-kept)), since only the player can say whether to quit without it. When the screen is large enough again, the next frame shows the screens exactly as they were. Only a press that went on behind the message ends there: the screens saw neither its release nor its cancel, so in their first frame every gesture ends as a window that lost the focus ends it (a drag of a line, a turn of the view, a throw being charged) and chooses nothing. The window itself has no minimum size. The session log writes `too_small` (with `why`: `window`, `on_its_side` or `screen`) when the message shows and `large_enough` when it goes, one line each ([logging](../architecture/logging.md)); the sizes of the frames are in the record, so a replay meets the message in the same frames.

To reach these sizes, the fold screen gives up the note over its rows before the measure card, the card shows its fields side by side without sliders where the view is low, the rows ask the shell for a view that holds them and the card (D37), and the layout keeps its side panels only from 540 points of height (it was 480); a window from 720 to 827 points wide and 480 to 539 high now has the sheet beside the view, and every control shows.

The page sets `interactive-widget=resizes-visual` in its viewport: an on-screen keyboard then covers the page and does not shrink the canvas, which keeps the size of the layout viewport. Safari on iOS lets the keyboard cover the page anyway, and so does Chrome on Android by default since Chrome 108; Firefox on Android shrank the page in 2022. A keyboard of about 300 points that shrank the canvas would turn a name dialog on a phone of 390 by 844 points into the message.

**Why.** Below these sizes the fold screen cannot show every control whole: its rows take two lines each, the card with the measures of a line loses a field, or the sheet pulled up leaves it no room. A screen that leaves out controls lets the player start what they cannot finish. One plain sentence says what to do instead, and a window that grows back loses nothing. Phones held upright fit: the iPhone 17 (402 by 874 points, 62 and 34 points of insets at the top and bottom) and a phone of 390 by 844. On its side an iPhone 17 keeps about 750 by 382 points inside its insets of 62 points left and right and 20 at the bottom, less under Safari's bar; it needs 828 by 388 and gets "Turn the phone upright". Of today's iPhones only the Pro Max size (956 points long, so about 832 wide on its side) reaches 828 points, and then only with Safari's bar collapsed. So a phone on its side shows the screens in a browser only in that case.

**Rests on.** The fold screen needs the most room of all screens. At each size of both lists the other screens show whole too: the gallery, a plane's page, the plane's menu, the dialog of "Save as a copy", About and the Throw step with every control inside the window (`core::too_small_tests::every_screen_shows_whole_at_each_smallest_size`), a plane's page with its picture and fixed views (`gallery::tests`), and the Throw step with Throw in sight, the result card and the gauge (`throw_stage::tests::layout`, which also has the least window with side panels, 720 by 540). Between two sizes of a list the staircase asks for the higher one, so it is stricter than the fold screen there, never looser; where a larger screen places the panels another way (wider than high, or from 720 points with side panels), the tests check that form too. The safe-area figures are from [Use Your Loaf: iPhone 17 screen sizes](https://useyourloaf.com/blog/iphone-17-screen-sizes/) and [iPhone 16 screen sizes](https://useyourloaf.com/blog/iphone-16-screen-sizes/). Safari's height on its side is worked out from them with a bar of about 40 points, as Safari's bar takes upright on an iPhone 17 Pro; no source measures it on its side, so that figure is unverified. The keyboard rests on [Chrome's viewport resize behavior](https://developer.chrome.com/blog/viewport-resize-behavior), [MDN on the viewport meta element](https://developer.mozilla.org/en-US/docs/Web/HTML/Guides/Viewport_meta_element), [web.dev on viewport units](https://web.dev/blog/viewport-units) and [WebKit bug 259770](https://bugs.webkit.org/show_bug.cgi?id=259770).

**The test that breaks it.** `fold_stage::tests::room::every_control_shows_at_each_smallest_size` shows every control of the Fold and Shape steps whole in their fullest states (a line that waits, a line with two points at a measure, a bend line, the sheet open and closed) at each size of both lists, where a larger screen places the panels another way, and on four phones. `a_size_4_points_smaller_leaves_a_control_out` runs the same survey with the limit off 4 points below each size and 4 points narrower (but for the chosen width of 320) and finds a control left out or cut: a size larger than it must be fails it. `ui::room::tests` holds the windows the review R28 measured as fitting, every window from 720 to 827 by 480 to 539 points with a mouse, and the sentence for each kind of screen. `core::too_small_tests` shrinks the window below the size in the gallery, on a plane's page, with the menu and the About panel open, with the sheet open and during a flight, gives it 30 seconds and input of every kind there, and grows it back: the state is the same while the message shows, and every control and the focus are back as they were; a notice behind the message wakes no frame. `fold_stage::tests::room` lets a drag go behind the message, presses behind it, and turns a phone with a finger down: no line is chosen and the view turns again. The random player plays on two windows below the size and checks that the message shows alone (`MessageNotAlone`). Playwright cannot open an on-screen keyboard ([its emulation](https://playwright.dev/docs/emulation) has none), so no browser test covers it.

**Rejected.**

- A minimum size set on the window: the browser and a phone cannot keep a page from getting smaller, and a desktop window that refuses to shrink hides part of itself on a small monitor. The message works everywhere.
- Letting a flight go on behind the message: the player would miss its end, and the result card would wait for a flight they did not see.
- One list for both kinds of controls: the finger's would show the message to windows where everything fits, such as 640 by 480 points with a mouse.
- Telling a phone by a touch seen: a laptop's touch screen would be told to turn the phone, and a tablet's pane to give up.
- Swapping the sides and insets to say whether a phone fits upright: neither the insets nor a browser's bars stay as they are when it turns.

**Limits.** The message reads whole in a window of 200 by 150 points; in a lower one its first lines show. The sizes are measured on the fold screen in the states above, and the other screens are checked at the sizes, not between them; a new control in a row or a card can raise a size, and the tests above then fail. A session log of format 5 recorded on a screen that is now below the smallest size, such as 320 by 568 points, replays with the message from its first frame, and its replay differs from there on. Firefox on Android shrinking the canvas for its keyboard is from 2022 and not checked on a device since.

## D112: One tool "Align" makes every other fold line from two alignments

**Decision.** (Added 2026-12-12, round "fold tools": every fold the engine has gets a way on the screen, rows 97 and 98 of the requests.) A fold line has two freedoms. The tool "Align" takes them one action at a time, each action one alignment of [D108](../folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each):

The note under the tools says it in one line: "Pick twice: a point the fold passes through, a line it crosses square, or drag a point onto a line."

- click a point: the fold goes through it;
- click an edge or a crease: the fold crosses it at a right angle and lays it onto itself;
- drag a point onto an edge or a crease, or an edge or a crease onto a point: what is dragged moves and lands on the other.

Two actions fix the line. The pair comes from the engine: of the `readings` of the points and lines the two actions picked, the one whose two alignments are what the actions said. Two actions that give no reading are a pair the engine's type refuses (two points on the fold, two lines each onto itself, one point or line in both); the screen never builds such a pair. The second action then starts over as the first, and the hint says what it fixed. Two points on the fold are the tool "Two points".

- **After the first action** the feature it took is marked in `marker` yellow, and the hint line says what is fixed and what may follow, naming only the actions that pair with it: "The fold goes through this point. One more: click an edge or a crease, or drag a point onto one."
- **After the second action** `candidate_lines` gives the lines of the pair, at most three. Each is drawn in pencil. The one nearest the pointer is the strong one: it is drawn as a fold line with its ghost, the preview every waiting line has (`propose`). A click or Enter takes it; the key 4 makes the next one strong. A finger has no hover, so a tap makes the line nearest it strong, and a tap on the strong one takes it. The hint says "2 lines fit both picks. Click the one you want, or press 4 for the next and Enter." (on a touch screen: "Tap one to make it bold, then tap it again to take it."). While the lines show, the line's row is there with "Cancel" alone on, where it stays when a line is taken, so nothing moves under the pointer (D92); "Cancel" and Escape leave the choice, and a press on a point or a line away from the lines starts a new line, as it does while a line waits. One line, such as every line of O4 and O7, waits at once. A pair with a point or line that is dragged (O5, O6, O7) names the feature that moves, so its candidates are taken as the engine gives them: the dragged part of the paper moves, also where it is the larger part. Only O4, a point on the fold and a line onto itself, says nothing about which side moves: the engine gives the two sides of its line as two candidates, and the screen takes the one with the smaller side moving, as for "Two points".
- **A line taken waits like any other.** Valley, Mountain and Crease, "Other side", "Flaps", "Mirror", the list of moves, "Fold", Enter and Escape act on it. "Other side" makes the other feature move (for O4, the other end of the line laid onto itself stays). The step stores `LineSpec::Aligned { pair, lands }` from the candidate taken.
- **On layers.** Where layers lie on each other, the feature that moves is named on the paper that moves and the others on paper that stays, as "Point to point" does (`propose::on_the_paper_that_moves`); the landing is taken again from the engine for the pair so named.
- **Refusals** show marks on the paper and one sentence, as the table "What the fold screen calls" in [aligned lines](../folding/aligned-lines.md#what-the-fold-screen-calls) asks:

| Refusal | Marks | Sentence |
|---|---|---|
| `Parallel` | the two lines, red | "These two lines are parallel, so no fold fits both. Choose another line." |
| `Dependent` | the points and lines of the pair, red | "The marked points and lines lie on each other here, so they fix no line. Choose another." Only for a stored step after an edit: the screen takes one point per place of the packet, and it does not take the same line twice in a pair, so a new pair is never `Dependent` |
| `NoLine`, or no candidate | the points and lines of the pair, red | "No fold fits both picks. Choose another point or line." |
| `NoneNear`, after an edit of an earlier step | the step list says why and offers "Choose the line again": it shows the paper before the step, the lines of the pair, and the stored landing and the nearest landing marked | "This line no longer lands where it did. Choose it again, or delete it." |
| `TwoNear`, after an edit | the same; the two lines drawn | "Two lines land where this one did. Choose one again, or delete it." |
| the mirror image refused as `Unaligned`: the search found no fold that makes it ([the cases](../folding/aligned-lines.md)) | the line, red | "The program found no single fold that makes the mirror image of this line: this fold moves the paper it is built on. Switch Mirror off and fold each side by itself." |

A line chosen again replaces only the landing of its step: the pair it stores stays, so the same feature moves, and for O4 the side the stored landing names. The later steps stay. A step that "Mirror" made with its mirror image is chosen again with it. The next step is its mirror image if it stores the mirror image of the step's pair, or if the two pair by their creases, as `paper_fold::symmetry` pairs folds, with the step along one of the lines its pair gives now: so a partner that the engine stored as a line through two points counts too (review R32). It is then replaced by the partner of the line taken, as `paper_fold::fold_pair` folds the two (`align::image_chosen_again`). A partner stored as a line through two points stays as it is where the edit moved the step's crease on the sheet, since no line of the pair then pairs with it. Where the line in bold has no partner, or the two do not fold ("the fold of its mirror image is refused"), the hint says so while it is chosen, and why and what follows: "Its mirror image is not made with it: the paper is not symmetric here. The next step keeps its own line; if it no longer fits, choose it again by itself." Otherwise the next step stays as it is, and if it no longer lands either, the step list offers it on its own.

**The advanced tools.** "Align" and "Free" stand behind one button, "Advanced", after the three basic tools; it opens a small list of the two. While one of them is in force the button is chosen and shows its name and icon. The keys: 1 "Point to point", 2 "Edge to edge", 3 "Two points", 4 "Align", 5 "Free" (Free had 4). A key chooses its tool with the list closed, and the button then shows that tool in force. Where the tools do not fit side by side, as on a phone, the list of the tool button holds all five, the advanced two last.

**Keys on the buttons.** With a mouse every button of the top row that has a key shows it small in its upper right corner: 1, 2, 3, the key of the advanced tool in force, V, M, C and T. Where the tools and kinds are lists, their buttons show the key of what is in force. A touch screen shows no keys.

**Why.** One tool covers the four constructions the engine has (O4 to O7) without asking the player to know them: each action says one thing about the line, in the words of the paper ("through this point", "this edge onto itself", "this corner onto that edge"). Asking `readings` and `candidate_lines` keeps the engine the one source of what a pair is and where its lines lie. The drag says which feature moves, so the screen never has to ask. "Free" goes behind the same button because it, too, is for a player who knows the paper: the three basic tools fold every plane of the gallery. A key that opened the list would hold the line and the keys while it is open (D88), so the first click on the paper would only close it.

**Rejected.**

- A tool per axiom: four more buttons, each needing its axiom explained.
- A second row of tools that opens under the top row: it moves the note and the line's row (D88), or costs height at the smallest sizes of [D111](#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing).
- Opening the list of advanced tools on a key: see Why.
- A hint after one point that offers a second point: two points on the fold are a pair the engine's type refuses.

**Limits.** "Align" takes no point at a measure along an edge: there a click means the edge. So the measure card shows no field for an aligned line. The candidates are worked out once, when the second action ends; the strong one costs one more answer of the engine, kept while it stays strong. Pressing 4 while the candidates show makes the next one strong; it does not choose "Align" anew. A refused pair is marked by its points and lines, not by the place where the engine gave up: `Unaligned` names none.

## D113: The squash fold is a move of the list, and a tip that opens at several folds asks which

**Decision.** (Added 2026-12-12, round "fold tools".)

1. **The squash** is the fifth entry of "What the line does": "Squash", with "The flap opens and is pressed flat on this line." The line that waits is the hinge. Valley lays the upper side of the opened flap over the hinge, Mountain the lower side ([D109](../folding/fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)). The list asks the engine (`squash`) as it asks about the other moves, and greys the entry out with the engine's reason. The preview is what `squash` returns: the ghost of both steps. Taking it adds both steps of `SquashFold` as one edit, so one undo takes both back (the history already holds a mirrored pair as one entry). With "Mirror" on, each step is followed by its mirror image (the reverse fold, its image, the fold, its image), and the step list reads "Inside reverse folds, both sides" and "Valley folds, both sides".
2. **The button of the moves** is "Other folds", key T. "Tuck, reverse" is no longer true with the squash in the list; "Other folds" is shorter, so it fits every size of D111, and says what the list holds besides the plain fold.
3. **Several spines.** Where a reverse fold or a squash is refused as `NoSpine` with `Several`, the line that waits is no dead end. Each place the engine names a spine at is marked on the paper with a `marker` dot; spines at one place of the packet share a dot, and a small number beside it says how many. The line that waits opens at one selected spine, and the view previews it. Everything the player does with the spines changes that one selection: the mouse moving onto a dot selects its first spine; a press or tap on a dot selects its first spine, and a press or tap on the dot that holds the selection selects the next spine there; the arrow keys left and right go through all spines (they do not walk while a line waits). "Fold" or Enter folds the selected spine with `spine: Some(spine)`. A press on the selected spine of a dot that holds it alone folds it too; a press on a dot that holds several never folds, so no spine is folded by the press that selects it. A spine the engine refuses shows the engine's reason at its place, as any refused line does. The step stores the spine chosen. The words: "This tip can open at more than one of its folds. The yellow dots mark them; a number says how many share a dot. Choose one, then Fold." The move stays in the list for such a line: refused only for its spine, it can be chosen.
4. **The other reasons of `NoSpine`** (`NoFold`, `HeldShut`, `LooseLayer`, `SideNotHeld`) keep their sentences. Each sentence that says "marked" has its mark at the place the engine names, on a desktop and a phone.
5. **The step list** shows a squash as its two rows. No mark joins them: that would need the program to know that the two steps belong together, which is the engine's to say (`paper-fold`).
6. **A place that is gone after an edit.** (Added 2026-12-12, fix round F32.) A stored reverse fold or squash whose tip no longer opens at the fold it names, or now opens at several, after an edit of an earlier step, is refused as `NoSpine` with `NoFold` or `Several`. The step list and the hint line then say what happened, not what a new line needs: "This reverse fold opened its tip at a fold that is no longer where it was: an earlier step changed." The first step of a squash, which the list shows as an inside reverse fold of its own (item 5), is named as part of the squash: "This step opens the flap of a squash, at a fold that is no longer where it was: an earlier step changed." Where the tip still opens somewhere, the sentence goes on "Choose the place again, or delete the step." and the row offers "Choose the place again": it shows the paper before the step with the step's line waiting again (for a squash its hinge, with the direction of its fold), as the step stores it: a line built through points, onto a point or an edge, or by "Align" keeps its construction, so that a later edit of an earlier step moves it as before (review R32). The dots of item 3 mark the places where several exist. "Fold" then puts the new steps in place of the old ones, and the later steps stay (`fold_stage::reopen`). Where the tip opens nowhere, it says "Undo that change, or delete the step." The step list recognises a squash's first step by what `squash` stores: an inside reverse fold at a named spine along a free line that starts on the line of the fold after it, or after its mirror image, and runs halfway between that line and an edge or fold of the paper through its start, as the squash's line runs between hinge and spine. This is a recognition, since the program stores the two steps (weakness row 129): it names a squash whose spine an earlier edit moved a reverse fold, and it cannot tell a squash from a reverse fold drawn by hand along such a line. Where "Mirror" made the steps, the program stops before their pairs, so the step list has none there; the engine's partner of the reverse fold, at a spine where its tip opens now, tells whether the next step is its mirror image. With "Mirror" on, the line chosen again is folded with its mirror image and takes the place of the old steps and their images (review R32).

**Why.** The engine makes the squash from a hinge line (D109), and the line that waits is that hinge, so the squash is one more thing a line does (D56), not a tool. Which spine opens is a choice only the player can make: the engine cannot know which fold the player means to open, and naming the spines on the paper turns the refusal into the question.

**Rejected.** A squash tool that asks for the hinge after a flap: the line that waits already is a hinge, and the list already asks the engine per line. Offering the spines in the list of moves: a spine is a place on the paper, and two spines can lie at one place of the packet, so only the preview shows which is meant. The tool key for the spines: it chooses a tool, which drops the line.

**Limits.** What the player loses with a squash as two rows: the list does not say "squash"; deleting the second row leaves the flap opened; making one row the other way turns that step alone, which the engine usually refuses; the Shape step gives neither step a slider ([D109](../folding/fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)). A squash with "Mirror" on asks the engine for the partner of each step; if one partner is refused, the whole squash is refused.

## D114: A bend line is marked on the shaped plane

**Decision.** (Added 2026-12-12, request 103, round "fold screen, rows of rank 2A".)

1. **The plane stays in its shape.** "Bend a corner" no longer lays the plane flat. The plane keeps its shape, its place and the camera, so nothing in the view moves when the button is pressed ([D92](#d92-nothing-moves-under-the-pointer)). The player marks the two points of the bend line on the plane as it stands in the view. The points to take are the ones the flat packet offered: the landmarks, a point every 5 mm along the edges and creases, and a point at a measure on an edge.
2. **From the pointer to the paper.** The screen follows the line of sight from the pointer to the first panel of the shaped plane it meets. That panel's own placing (`orient::Lay`) turns the place into a point of the sheet, and the finished packet turns that into a place of the packet (`Packet::locate`). The other way, a place of the packet is one point of the sheet per layer, so a point to take shows on the plane once per layer. The pointer takes the one nearest to it that the viewer sees: a point hidden behind other paper is not taken, and has no dot (`fold_stage::aim`). The point taken keeps the point of the sheet of that layer, so the line is defined through the layer the player marked it on.
3. **The stored step is the same.** A bend is still a `Bend` whose line runs through two points of the sheet, which lie at two places of the finished packet, with the flaps it bends, as `paper-fold` cuts it. Only where the player points changes. The session journal logs the bend as before, in the shape that settles (`shape_settled`), so the format stays.
4. **The preview is on the plane.** A bend line that the engine takes shows in `valley` green on the paper that bends, and the paper that bends shows as a ghost with the bend made at its first angle, 5°. Once the line waits, the plane shows the bend made too; while a point is still dragged it stays as it was, so that the points lie where the pointer meets the paper. Where the line also crosses paper that does not bend, such as the other wing with "Mirror" off, it is not drawn there, and the hint line says "Only the paper with the green line bends." (changed 2026-12-12, review R34). A refused line shows in red on the plane, and the hint line says why, as before. With "Mirror" on, the mirror line shows on the plane too.
5. **Beside the plane.** A click or tap that meets no paper of the plane says so in the hint line, in red: "That is beside the plane. Click a point on an edge of the plane." It stays until the next press. A drag beside the plane turns the view, as before.
6. **Touch.** While a finger drags a point, the round lens above it shows the edges of the plane that the viewer sees, the points, and the line ([D18](#d18-one-notebook-style-interface-for-all-screens)). The rows and the hint line are the ones of the step at rest, so the smallest sizes of [D111](#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing) do not grow.

**Why.** The owner found it hard to imagine on the flat packet where a bend goes (request 103). The bend line is still defined on the packet, because the engine cuts a bend there ([folding model, section 11](../folding/model.md)): `paper-fold`, saved planes and the format of the journal stay as they are, and only the screen changes.

**Rejected.** A bend defined on the plane as it stands, as a line in space: `paper-fold` would need another kind of bend, and older saved planes a second reading. The flat packet beside the shaped plane: two pictures of one paper in one view, and the owner's point is where the player points.

**Limits.**

- A bend line runs straight on the packet. Where its two points lie on panels that stand at an angle to each other, such as one point on a wing and one on the keel, the line runs on the plane over the fold between them, bent with the paper; the preview shows it so, and the engine takes or refuses it as on the flat packet.
- With "Mirror" off, the wing the player marks the line on bends first: a point the player takes keeps the point of the sheet of the layer the pointer met (`Reach::layer`), the bend's line runs through those points, and the first offer is the fewest flaps that hold that layer. On the dart a line on the left wing stores `Only([0])`, the same line on the right wing `Only([1])`. The green line shows on that wing only, and the hint line says that only the paper with the green line bends. "Flaps" offers every run of flaps the engine bends, so also the other wing; on the dart both wings together are refused, because the two bends would cross. With "Mirror" on, "Flaps" offers the runs from the top, as before. (Changed 2026-12-12, after review R34.)
- A session recorded before this change that marked a bend on the flat packet does not replay the same: the input record replays pointer positions, and from the frame of the first such press they meet the shaped plane, not the packet. The replay check names that frame. [D64](../architecture/logging.md#d64-the-input-record-holds-every-call-into-the-core) promises the same state only on the same build.
- A layer that lies within 1 mm behind the paper the viewer sees counts as seen: the layers of a stack lie a paper's thickness apart, and they share their points on the packet anyway.
- A point at a measure (1 mm steps) is taken less often than on the flat packet. A press must meet the plane: just beside an outer edge it takes none, where the flat packet took one from its whole plane, while the points every 5 mm snap from beside the edge as before. And an edge gets points at a measure only where the packet seen from above shows it and both its ends show in the view (`Picks::measured_at`), so an edge that the view shows but that other paper covers on the packet gets none. The points every 5 mm remain there.
- The pointer takes a point only where the plane can be shaped. A plane the engine refuses to shape shows its flat packet in the Shape step, and the points are marked on that.

## D115: Arrows for weight, lift and drag show why the plane flies as it does

**Not built** (2026-12-12). Step 6 of the [roadmap](../ROADMAP.md), "The interface, second pass", builds it; what the build needs is at the end of this decision. Until then the throw screen draws no force arrows.

**Decision.** (Added 2026-12-12, request 82, weakness row 33; corrected the same day after review R33.) A switch among the tools of the throw view draws three arrows on the plane, in flight and in the replay: its weight, and the force of the air split into lift and drag. They answer the owner's question "why is this plane flying the way it is": in a steady glide lift and drag together are as long as the weight and point against it; where the air's force acts beside the centre of mass, it turns the plane.

- **The three arrows.**

  | Arrow | Where it starts | Direction | Pen | Label |
  |---|---|---|---|---|
  | Weight | The centre of mass | Straight down | `ink`, solid | "Weight 1.0×" |
  | Lift | The point where the air's force acts (below) | The part of the air's force at a right angle to the plane's path through the air | `valley`, dashed | "Lift 1.0×" |
  | Drag | The same point | The part of the air's force along the path, against the plane's motion | `mountain`, dash-dot | "Drag 0.2×" |

  The pens are those of [Colour](#colour) with their dash patterns, so the rule "`valley` and `mountain` always come with their dash pattern" holds without an exception. The throw view draws no fold lines, so a dashed arrow cannot be taken for one, and the dashes tell the three apart without colour, as do the labels and the places: each label names its arrow, the weight alone starts at the centre of mass and points straight down, and drag lies along the trail of the flight while lift stands across it. Lift here is all of the air's force across the path, its sideways part in a turn included.
- **Each arrow starts at its own point; they are not drawn head to tail.** Head to tail, lift would start at the head of the weight and drag at the head of lift, and the arrows would leave the point where the air's force acts, which is what explains how the plane turns. The balance of a steady glide reads from the lengths instead: lift about as long as the weight, and drag divided by lift the slope of the path.
- **Where the air's force acts.** `paper-flight` gives the air's force `F` and its torque `M` about the centre of mass. The arrows of lift and drag start at the point of the force's line of action nearest to the centre of mass, `(F × M) / |F|²`. Its offset from the centre of mass shows the whole torque of the air across the force, pitch damping included: the part that comes from the nose already turning. So the offset says how the turning of the nose changes (it turns faster nose up, or slower), not simply whether the nose rises. A steadily gliding plane has the point at the centre of mass. Two cases have no such point:
  - **The force is near zero**, below 5 % of the weight (at the top of a steep climb): the point would be the quotient of two small numbers. The arrows of lift and drag then start at the centre of mass; at that size they are a few pixels long.
  - **A pure moment is left:** the part of `M` along `F`, which twists the plane about the force's own line (in roll or yaw) and which no point can show. It is not drawn.

  A point further from the centre of mass than the plane's own reach (a strong torque beside a weak force) is drawn at the plane's reach in the same direction, so the arrows stay on the plane.
- **Lengths in units of the weight.** The weight's arrow is as long as the plane is from nose to tail, so it has one length on the screen's scale of the plane, whatever the camera does. Lift and drag are drawn at their ratio to the weight: lift equal to the weight reads as two arrows of equal length. The longest arrow is 3 times the weight's. A force beyond that is drawn at 3 times the weight's length with a gap in its shaft just before the head, and its label keeps its true value ("Lift 4.6×"), so a hard throw's large lift is never cut without notice.
- **Labels as multiples of the weight.** A label gives the force divided by the weight with one decimal: "Lift 1.0×", "Drag 0.2×". The weight's own label, "Weight 1.0×", is the unit the other two are read in. The question is why the plane flies so, and ratios answer it. Millinewtons mean nothing to a player, differ between planes by their paper alone, and would need a reader to divide to compare. The tooltip of the switch says what "×" means: "The forces on the plane, in times its weight." Each label stands at the head of its arrow, in the `TEXT_SMALL` size, in the arrow's colour on a small `paper` tag, so it reads over the hall.
- **In which phases.** The arrows show a moment of a flight the model computed, and nothing else:

  | Phase | Arrows |
  |---|---|
  | In the hand, aiming or charging | None: no flight has been computed, and the hand holds the plane |
  | In flight | At the simulation's present state |
  | After the landing or the fold-up, on the result and while the plane comes to rest | None: the plane falls and slides to rest by `rest.rs`, which is no flight of the model |
  | The replay, before its end | At the kept state at or before the moment shown, 5 ms apart |
  | The replay at its end, where the plane slides to rest | None, as after the landing |
  | "Throw it 20 times", while it runs and on its card | None: the view shows twenty paths, no plane in flight |

  Where there are none, the switch keeps its state and its place; the arrows come back with the next moment of a flight.
- **The switch.** "Forces" is a toggle among the tools of the view ([D91](#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)), left of "Show the result" and the way back to the screen's camera. It is off at the start, and the screen keeps it in `ThrowState` with its other settings between visits of the Throw step. It has its place in every phase and can be flipped in every phase, so it moves no other tool ([D92](#d92-nothing-moves-under-the-pointer)). It stands with the other tools at the foot of the throw panel, or on the view where the panels are one sheet ([D116](#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats)), in every phase the replay included. On the view of a phone the tools may then take a line more. The smallest sizes of [D111](#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing) must not grow: the build checks the replay's card and the tools on the view at each of them.
- **One source of truth.** The arrows show the forces the simulation itself used, computed when a frame draws them, not stored. `paper-flight` gets one pure function of a state: the air's force and torque about the centre of mass for a rigid state of the stiff plane, and for bending paper for a rigid state with its shape. `Simulation::rate` and `flexible_rate` call the same function for the first evaluation of each Runge–Kutta step, so for a kept state it gives, bit for bit, the force with which the step from that state began: the strip loads after the guard on their power, and the force of the turning air of [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others). For bending paper the function renews the changes of the lattice loads from the state and the shape, as the step does. The record of a flight already keeps what it needs: the states, and for bending paper the shape at each. The split into lift and drag along the airspeed is geometry, and lives once in `paper-flight` beside the function. The app computes no air force of its own. The cost is one evaluation of the air loads per drawn frame, a quarter of one of the 2000 physics steps of a second of flight; the build measures it, and keeps a stored value per kept state only if that measurement forbids the function.
- **Bending paper.** With "Paper bends" on, the arrows show the force on the whole bent plane: the sum over all strips that the flexible flight uses.
- **The session journal** writes `forces` with `on: true` or `false` when the player flips the switch, so a session replays to the same picture. The format of the journal grows by this one kind of line; older sessions have none, read as before, and replay with the switch off.

**Why.** Request 82 asks for insight into why a plane flies the way it does. Weight, lift and drag are the three forces a glide is explained with in every textbook, and a point of action beside the centre of mass shows why the plane turns. Reading the forces from the model, not computing them again, keeps the arrows true to the flight shown: a second formula in the app would drift from the model at the first change of `paper-flight`. Computing them from the kept states, not storing them, keeps no second copy that could go stale. Units of the weight make the arrows of a light dart and a heavy glider comparable.

**Rejected.** Arrows head to tail, see above. Arrows per strip or per surface: many arrows hide the three that explain the flight, and a strip's arrow says little alone. Vortices: not in the model's state. Labels in millinewtons: see above. Arrows always on: they cover the plane, and a player who did not ask for them gets the flight as before. The arrow's length on the scale of the hall (newtons to metres): the forces of a paper plane are some tens of millinewtons, and the arrow would be invisible or fill the hall depending on the scale. Colours without dash patterns: they would need an exception to the colour rule. A stored force per kept state: state that can be derived.

**Limits.**

- With "Paper bends" on, the arrows show the sum over the bent plane, not where on it the load lies.
- The model counts the air's resistance to acceleration (added mass) as inertia (`total_inertia`, `motion_rate`), not as a force. In a hard pull-up or a fast change of speed, lift, drag and weight therefore do not add up to the plane's mass times its acceleration; the difference is the added mass at work, which no arrow shows. In a steady glide it is zero.
- The offset of the point of action shows the whole torque of the air, pitch damping included, so it explains how the turning of the nose changes, not simply whether the nose rises. The pure moment along the force is not drawn.
- Lift includes the sideways force of a turn.
- The replay shows the forces at the kept states, 5 ms apart; between two of them it shows the earlier.

**What the build needs**, in this order, each with its test:

1. `paper-flight`: the pure function of a state (and, for bending paper, its shape) and the split into lift and drag, as above; `rate` and `flexible_rate` call it, and what the model computes does not change. Tests: for a stiff, a watched and a bending flight, at chosen kept states, the function equals the force and torque of the first evaluation of the step from that state; in a steady glide of Suzanne, lift, drag and weight add up to less than 2 % of the weight; the whole corpus flies bit for bit as before.
2. `throw_stage/scene.rs`: the three arrows in the phases of the table, with `SceneContent::arrow`, which already draws an arrow as lines in the hall, and their labels as text at the arrows' heads. The renderer needs no change. Measure the function's cost per frame. Tests through the screen's harness: the arrows' lengths in units of the weight's arrow, the cut arrow with its true label, no arrows in the phases that have none.
3. `throw_stage/panels.rs` and `ThrowState`: the toggle among the view tools, off at the start, kept between visits; the tests of D92 and of the smallest sizes of D111 with the toggle in its place, on a desktop and a phone.
4. `journal/`: the line `forces`, a format one higher, and a reader test with a session of the format before.
5. Stored pictures with the arrows on: the replay on a desktop and on a phone, looked at.

## D116: No bar at the bottom; the hint stands under the tools and the timeline floats

**Decision.** (Added 2026-12-13, the owner's test of 2026-12-12, weakness row 11.) The shell draws no bar at the bottom of any step. The view takes its place, down to the bottom of the window's safe area; a sheet pulled up from the bottom stands on the window's bottom edge. What the bar held moves:

- **The hint line** of the Fold and the Shape step stands in the place of the note under the top row ([D88](#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)), on the note's paper backing (`fold_stage::tools::hint`). The note says what the tool does, as before. Where the hint has more to say, its text takes the note's place: the problem of a plane that does not fold ([D40](../folding/README.md#d40-a-plane-that-does-not-fold-says-so-first)), a refused line or bend, what the player is in the middle of ("Now tap the point it folds onto."), the reason of an off button that was pressed, and at rest what the last edit took from the shape, where the walk through the steps stands, that the paper is turned over, the measure of the point under the pointer, and in the Shape step "No fold of this plane opens." What the hint said at rest besides, how to make the gesture of the tool ("Drag a point onto another. Or click one, then the other.", "A blank sheet. Drag an edge onto another edge.", "Drag a slider to open a fold.", "Click a point on an edge. Points lie every 5 mm."), is gone: the note says what to do in the words of the action, in words true for a finger and for a mouse: "pick" and "drag", or "tap" and "click" by the pointer the player uses, never "point at" (fix round F38). So the note of "Edge to edge" and of "Two points" names the drag as well, and the Shape step's note reads "Drag a slider under Shape to open a fold: the fold shows in yellow on the plane.", where "Shape" is the title of the left panel and of the sheet's tab. Where the note has no place, because it gave way in a low view or the large crease pattern lies over the view, the hint stands as one free line at the bottom of the view, two where its text needs them, above the reach of the grip of an upright phone's sheet (`layout::grip_reach`), so that a tap on it does not pull the sheet. So does it while a list opened from the top row covers the note, such as "What the line does", whose entries' second lines the hint then says ([D113](#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)), or "What a fold line can do", which "Other folds" opens also without a line ([D120](#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs)).
- **The tools of the throw screen** ("Throw it 20 times", "Skip to the end" and "Stop" in one place, "Repeat the throw", "Show the result" where the card can be taken away, and the way back to the screen's camera) stand at the foot of the throw panel, which does not scroll, in the order and the places of [D92](#d92-nothing-moves-under-the-pointer). Where the panels are one sheet, which may be closed, they stand on the view at its upper left, with "Throw" first while the exact values are set, and flow into a second line where the view is too narrow for one. Each line takes the pointer over its own width only, so a press on the hall beside a shorter line reaches the hall (fix round F38).
- **The timeline** of a landed flight is a strip of paper across the bottom of the view (`widgets::bottom_strip`), in the result as in the replay, on a desktop as on a phone. The cards of a result, a series and a replay stand above it, in the part of the view the strip leaves (`panels::cards_room`), and each asks the shell for a view as high as itself and the strip together ([D37](#d37-a-floating-card-is-never-cut-the-sheet-makes-room)).
- **The hint of the throw screen** is a free note at the top of the view, below the tools where they stand there. It takes as many lines as its text needs at the view's width, at least two where the panels are one sheet: beside the side panels the view of a window 1024 points wide leaves about 400 points, and at the least window with side panels, 720 points wide, under 300 (fix round F38; `the_hints_fit_beside_the_side_panels`). In a view too low for both, as on a phone with the sheet open, a card reaches up over the hint's place, and the hint gives way.

**Why.** The owner: "So the bottom bar, I don't think we should have it. The throw twenty times and repeat the throw and follow the plane we can have in the left panel, and the timeline [...] as a floating card at the bottom of the screen." On the Fold and the Shape step he called it "another help element", while the line under the tools is "good". Most of what the bar said at rest repeated that line; what it said beyond it (problems, refusals, the measures) is the screen's answer to what the player did and needs a place, so it takes the place the player reads already.

**Rejected.**

- The hint as a line at the bottom of the view: the help the owner did not want, in the same place.
- A second free line under the note for the hint: one band more that the camera frames the paper below, on every window.
- The throw tools in the throw tab of a phone's sheet alone: with the sheet closed they would be out of reach, and "Throw" with them.

**Limits.**

- The hint keeps the note's height, the height of the longest note of the screen, two or three lines. In the Fold step that height also counts the longest help line of a held point ([D121](#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)), which stands in the note's place while the point is held; where it needs more than three lines, as on the narrowest phones, it is cut after three. A longer problem or refusal is cut with an ellipsis; on a desktop the refusal's card says it whole, on a phone the card shows where the hint is cut. The note cannot grow: the line's row stands right under it. On the narrowest phone, 320 by 684 points, the view gives the paper more room than the bar left it, and the card of a long refusal finds no side beside the paper: it covers up to half of it, its middle too, where it covered a seventh before.
- Where the tools stand on the view of a phone, they cover its upper left corner, as the tools of the view did before ([D92](#d92-nothing-moves-under-the-pointer) "Limits"). On a phone on its side at the smallest size for a finger (828 by 388 points) the view is too low for the tools, the hint, the short result card and the timeline: the card stands on the timeline and reaches under the tools' second line and the hint. "Hide" takes it away.
- The smallest sizes of [D111](#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing) were not measured anew: the fold screen would fit 72 to 112 points lower, the throw screen would not.
- On an upright phone the full result card stands on the timeline and reaches up over the middle of the view: at 390 by 844 points it spans 409 to 664 of a view from 60 to 784. A tap for the next throw goes above it or to "Throw again" (`throw_stage::tests::landing`).
- A session log recorded before this decision stores the positions of its presses as they were. A press on the bar's "Throw it 20 times" or on its timeline now lands on the hall, where it starts an aim or turns the view. The replay of such a log leaves the recorded session there and reports the divergence. That is acceptable: the log's events still say what the player did (the convention "Repeatable, not at any price").

## D117: A press on the plane throws and a press beside it turns the view

**Decision.** (Added 2026-12-13, round T4, owner's remark 1, requests 165 and 166.) The throw screen splits presses on the view as the fold and shape screens do ([D88](#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)): what lies under the press takes it, and a drag anywhere else turns the view. The plane takes a press within half the radius on screen of a sphere around it (about the paper's size seen from the hand; `session::PLANE_SHARE`), and at least within half a control of the screen, so half a finger on a touch screen (`arrow::Targets::grip_at`). Where the places of the plane and the arrow overlap, as where the arrow leaves the plane, the head takes a press within its place unless the plane is nearer, and between the plane and the shaft the nearer takes it. What a press with the main button or one finger does:

| Phase | On the plane | Elsewhere in the view |
|---|---|---|
| In the hand, aim and hold | Throws with the arrow's angle ([D118](#d118-an-arrow-at-the-plane-sets-the-throw)). A short press, up within a quarter of a second (`settings::SHORT_PRESS`), throws with the arrow's strength; a longer one charges from the arrow's strength upward to the hardest throw, the gauge and the Cancel field show from then on, and letting go throws | A drag turns the view; a drag of the arrow sets it (D118) |
| In the hand, by numbers | A click throws the numbers, as "Throw" does | A drag turns the view; a drag of the arrow sets it |
| In flight | A click skips to the landing, as the space key and "Skip to the end" do | A drag turns the view; a click does nothing |
| At rest, after a landing | A click puts the plane back into the hand, as "Throw again" does | A drag turns the view; a click does nothing |
| In the replay, a series and its result | Nothing of its own | A drag turns the view |

With the plane in the hand a drag that starts on the plane charges and throws; in flight and at rest only a click is the plane's, and a drag from it turns the view, as a drag beside it does.

The space key works as a press on the plane: a tap throws with the arrow's strength, a hold charges. No press on the plane throws weaker than the arrow says: the arrow grows from its set length without a jump, and with the arrow at the hardest throw a hold changes nothing. (Changed 2026-12-13, review of step A1: a hold began at the gentlest toss, so a press of 0.3 s threw at 3.3 m/s while the arrow said 8.7 m/s. A tap on a phone can last longer than a quarter of a second, and the owner asked not to have to set the throw under the pressure of the charge.) A charged throw is called off as before: Escape, the right button, a second finger, or letting go over the Cancel field or beside the view.

**Why.** The owner: "Clicking on the airplane is one way to throw it." A press anywhere on the hall aimed and charged at once, so the angle was set under the pressure of the charge, and on a touch screen the view could not be turned with the plane in the hand (D91 "Limits"). With the plane as the throw's own target the rest of the view is free for the camera in every phase, for a mouse and a finger alike.

**Rejected.**

- A press anywhere throws and a drag turns: a press that only turns the view would throw at its start.
- A click beside the plane skips the flight or puts the plane back, as before: it is the start of a drag that turns the view, and the tools do both.

**Limits.**

- In flight and at rest the plane can be small and far away; the tools and the space key do the same.

## D118: An arrow at the plane sets the throw

**Decision.** (Added 2026-12-13, round T4, owner's remark 2, requests 167 and 168; weakness row 31.) With the plane in the hand an arrow starts at the plane, points where the throw goes, and is as long as the throw is fast: 6 cm per metre per second (`arrow::LENGTH_PER_SPEED`), from the edge of the plane's sphere. It replaces the arc in the hall, which showed a path without air and so a path the plane never flies. It is drawn over the view, not into the scene: a shaft 3 points wide and a filled head, in ink with a paper edge, so that it reads as an arrow on the floor and the walls at any length (`hud::handles`); the lines of the scene are one or two points wide, and the first arrow drawn with them was hard to see and to take.

- **The shaft** turns the arrow: dragged, the point held stays under the pointer as near as the arrow can reach, in whole degrees of angle and direction.
- **The head** sets the strength: dragged, the arrow grows or shrinks along its line, in steps of 0.1 m/s by numbers and over the charge gauge by aim and hold.
- **The plane** throws (D117).

**The panel stays the complete way to set the throw; the arrow is a second handle on values the panel holds.** The owner, on the design phase: "interactive elements in the 3d scene close to the cursor are easier to use, but for the current design phase ... the flatter more flexible UI that we currently have is better." Everything the arrow sets, the panel sets too, in both ways of throwing: by aim and hold its rows of the speed, the angle and the direction are sliders and number fields as by numbers; while a throw charges they show the strength it has reached and take no input. Both show the same values at all times, from one source of truth. (Changed 2026-12-13, review of step A1: by aim and hold the panel only read the values out, so a player without the arrow could not set them.)

The arrow shows the values the panel shows, read from one place (`ThrowState::arrow`, written by `ThrowState::set_arrow`). Both ways of throwing keep one speed, angle and direction (`ThrowState::speed` and `angles`): by aim and hold the angle and direction are the aim, and the strength is that speed on the plane's charge gauge, so a speed set by numbers below the gauge's gentlest toss shows and throws as that toss. Switching "Set the throw by numbers" therefore changes neither the arrow nor the panel. (Changed 2026-12-13, review of step A1: the two ways kept two copies, and the switch made the arrow jump from 8.7 to 6.0 m/s.) The arrow keys still move the aim by a degree. While a throw charges the arrow grows with the charge, and the charge gauge stands clear of the arrow and the plane. A charged throw leaves the arrow at the strength it threw ([D90](#d90-throw-again-puts-the-plane-back-into-the-hand-repeat-the-throw-throws-it-once-more-and-the-timeline-stays)): a click on the plane and "Throw it 20 times" then throw it again.

The handles take a press within half a control of the screen, a finger on a touch screen. The pointer turns into a hand over them, and a ring shows at the head and on the shaft when the pointer comes near; on a touch screen the ring at the head always shows. They are drawn inside the view only, never under a panel; a handle whose middle lies under the result card takes no press there. The head, the middle of the shaft and the plane are recorded as `throw-arrow-head`, `throw-arrow-shaft` and `throw-plane` for tests; the end of a drag writes an `arrow_set` event to the session log.

**Why.** The owner did not want to adjust the angle under time pressure while charging, and asked for "a vector we can drag around to adjust the angle of the plane", with its head for the strength. One drawn value that the panel also shows can not disagree with it.

**Rejected.**

- A ball with three directions and a slider for the strength in the hall (request 85): two controls for what one arrow shows.
- An arrow that moves its tip to the pointer for direction and length at once: a small slip of the hand would change both.

**Limits.**

- The view of the hand looks along the throw, so the arrow shows shortened; its head moves little on screen when the strength changes. A player who wants the length larger on screen turns the view to the side.
- A head beyond the view's edge cannot be taken; zooming out brings it back.
- Tilt and bank are set by numbers only.

## D119: Shift and a drag sideways scrub the flight

**Decision.** (Added 2026-12-13, round T4, owner's remark 4, request 175.) After a landing and in the replay, holding Shift and dragging sideways anywhere in the view moves the moment the replay shows: the width of the view is the whole flight. The drag does not turn the view. The timeline's card says so in a short line under its slider, "Shift and drag in the view to scrub." (`throw-scrub-hint`). On a touch screen, which has no Shift, the line is left out; the timeline's slider is the way there.

**Why.** The owner asked for a way to scrub "without having to control the button on the timeline directly". Shift and a drag were free in the throw view: no other gesture there uses a modifier, and only the fold screen uses Alt.

**Rejected.** Ctrl and a drag: Ctrl with the wheel zooms.

**Limits.** A finger has no such gesture.

## D120: "Other folds" opens without a line and says what each fold needs

**Decision.** (Added 2026-12-12, request 160.) "Other folds" in the top row of the Fold step is always on, and T always opens its list. With a line that waits, of the kind Valley or Mountain, the list is "What the line does", as [D56](#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills) and [D113](#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which) describe: the engine answers for each move. Without a line, or with the kind Crease, the list is titled "What a fold line can do" and holds the same five entries, each greyed out with one line that says what it needs (`propose::not_yet`, `NotHere::NoLine` and `NotHere::Crease`):

| Entry | Without a line | With the kind Crease |
|---|---|---|
| Plain fold | "Every fold line makes it: draw one on the paper." | "A crease moves no paper. Choose Valley or Mountain." |
| Tuck | "Draw a line across a flap with layers above it first." (for Mountain: "behind it") | the same |
| Inside and outside reverse fold | "Draw a line across a folded tip first." | the same |
| Squash | "Draw a line across a flap folded in two first." | the same |

An entry is offered as soon as what it needs holds: once a line waits, the list asks the engine, and the move it makes can be chosen. The list behaves as every list of the rows ([D88](#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)): Escape or a press beside it closes it, and while it is open the other buttons are off. A line is drawn with the list closed, so the player closes it, draws the line, and opens it again.

**Why.** The owner opened the Classic dart step by step and found "Other folds" grey: "I don't understand how I can use it." A tap on the off button already put its reason into the hint line ([D88](#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view), weakness row 115), but that was not found. A button that opens is found by pressing it, and the list then names the folds and what each waits for, in the place where they will be offered.

**Rejected.** The button off with a longer tip: the owner did not find the reason that was there. Opening the list with every move on and refusing on the paper: a move without a line has nothing to preview, so the first press would always be a refusal.

**Limits.** The list without a line cannot say where on this paper a tuck or a reverse fold would work: the engine answers only for a line. The test is `fold_stage::tests::moves::other_folds_opens_without_a_line_and_says_what_each_needs`.


## D121: A point dragged onto an edge or a crease lands on it

**Decision.** (Added 2026-12-12, request 173; changed 2026-12-13 after review R36: letting go no longer folds.) The drag of "Point to point", the first tool, carries a point the way a hand folds a corner to a crease. This is the **carry** of a point (new term; `fold_stage::carry`). It is no tool of its own and no mode of "Align".

- **Near a marked point** the dragged point lands on it, as before.
- **Near an edge or a crease**, away from marked points, the point lands on that line at the place under the pointer and slides along it as the pointer moves, at whole millimetres from the nearer end of the line, as a measured point does ([D18](#d18-one-notebook-style-interface-for-all-screens), "A point at a measure"). The fold is the one that lays the point there.
- **It snaps** to the places where that fold runs through a corner, a crease end or a crossing of creases: a hand holds paper there. These places are the **landings** of the drag (term of [D108](../folding/aligned-lines.md#terms)); each is a yellow `marker` dot on the line while the point is held over it, and the line is drawn in `marker`. The pointer within the snap distance of a dot (12 points with a mouse, 20 with a finger) takes it, and a dot then marks the corner the fold runs through. The classic dart's first fold is such a place: the corner onto the centre crease, with the fold through the crease's end. The middles of edges and creases give no landings: a hand does not hold paper there, and they would crowd the line.
- **One rule for every line.** Letting go leaves the line waiting with its preview, and "Fold" or Enter makes it, exactly as a line of "Point to point" between two marked points. "Cancel" or Escape lets it go, and "Flaps", "Other side" and "Other folds" apply to it. With "Mirror" on, the same press of "Fold" makes the mirror image too.
- **The help line** says in the folder's words what lands where, then what letting go does: "The corner lands on the crease. The fold runs through the end of a crease, marked yellow. Let go to keep the line; “Fold both sides” makes it." Away from the dots: "… It snaps to the yellow dots. …". It says "the point" for a point that is no corner of the sheet, "the edge" for the sheet's edge, and with "Crease" chosen it speaks of a crease: "The corner would land on the crease. The crease runs through …". No word of the geometry behind it.
- **The preview** is the one of every line: the fold line and the ghost of the paper that moves, with "Mirror" the mirror image too.
- **What is stored.** A point that slid stores `LineSpec::PointOnto` with the plain point of the sheet, as a measured point does. A point that snapped stores `LineSpec::Aligned` with the pair "through the corner" and "the point onto the line", and the landing: the lines of "Align" ([D112](#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)), from the same functions (`align::pair_of`, `align::lines_of`). The session log records the fold as any other (`fold_made`), and a replay of the input makes it again.
- **What stays.** A click on a point, then a click on an edge still takes the point at a measure there, with the measure card. "Two points" keeps the end of its drag on a point at a measure.

**Why.** The owner folded the dart's first step by moving a point at a measure along the centre crease until the line fitted: "what we're doing is we're dragging a point to an edge, right? [...] we drag the point to the crease. I think we should have a tool for that." Of "Align", which could make the fold, he said: "I didn't understand what align does." So the gesture belongs to the drag he made, in the first tool, without a word of its geometry.

Letting go folded at once in the first version of 2026-12-12. Review R36 measured what that did, with a corner of the Classic Dart dragged to a grid of places: on a phone 40 % of all places where the drag ended folded at once, and half of the places where letting go used to cancel now folded, with no Escape to cancel on touch. The fold took the suggested flaps without offering "Flaps". And letting go exactly on the middle of the crease waited while 7 points beside it folded. With the line waiting, every tool that acts on a line acts on it, and one rule holds for every drag.

**Rejected.**

- A tool of its own, or a mode of "Align": the owner did not understand "Align", and a sixth tool is one more to discover. Where the drag ends tells which fold is meant. The set of tools as a whole is reworked later (round S10).
- One fold through the nearest marked point, chosen without the pointer: the nearest marked point of the dart's corner is the middle of the top edge, whose fold halves the left half; and the nearest corner is not always the one meant. The pointer shows the place instead.
- Folding when the drag is let go (the first version): see Why.

**Limits.**

- A landing that lies on a marked point, or within the marked point's reach, is not taken by letting go there: the marked point takes the pointer first, and the line lays the point onto the marked point. Both lines wait, so this is no special case for the player; the lines differ only where the two places differ. On A4 the dart's second fold is such a case: the end of the slanted edge lands 8 µm beside the middle of the centre crease, because the sheet's height is its width times √2 to 0.01 %. Letting go on the middle makes a fold 8 µm off the dart's; letting go a few millimetres beside it, along the line, snaps to the dot.
- The landings are worked out once per point and line held (`Sight::landings`): one question to the engine per corner and crease end of the packet.
- On a phone the lens over the finger shows the line in yellow, the landing dots near the finger, and the place where the point lands. The ghost of the paper that moves lies around it in the view, often outside the lens.
- The tests are `fold_stage::tests::carrying` (the dart from a blank sheet with drags and "Fold" alone, compared with the preset after every step; a drag that ends on a line folds nothing until "Fold", and Escape and "Cancel" let it go; the preview and help line while held, also for "Crease"; the place under the pointer; "Mirror" off), `fold_stage::carry::tests`, and `a_fold_made_by_carrying_a_corner_replays` in `tests/journal_replay.rs`.

## The three steps

The player moves through three steps. The top bar shows them as one control, because they are a real sequence.

On a wide window the top bar also names the plane in work, as "{name}, changed" while it has unsaved changes, with an ellipsis for a name too long for its room. When the window is narrower than about 930 points, the step control moves left of the middle to make room for the name, but never over the title. The narrow top bar of an upright phone shows no name. The menu holds "Save", "Save as a copy", "Save to a file" and, for a saved plane, "Rename"; natively its last entry is "Quit Paperplane". [Saving](saving.md) describes all of it.

| Step | What the player does | Stage in the code |
|---|---|---|
| **Fold** | Folds the flat sheet step by step. | `Stage::Fold`, flat view |
| **Shape** | Opens the folds into a 3D plane: wing angle, keel, bent trailing edge. | `Stage::Fold`, shaped view |
| **Throw** | Sets the throw, flies, reads the result, replays. | `Stage::Throw` |

Going back is always possible and loses nothing. The fold program is the only stored state ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state)), so "Throw" rebuilds the plane from it each time.

## The plane gallery

The program starts with a gallery: every preset plane as a rendered picture with its name, its kind, the number of folds, its mass and one line of description, grouped as darts and gliders, plus a blank sheet. The menu in the top bar opens the same gallery.

Opening a plane from its page replaces the plane in work. A gallery plane as it came can be had again, so that needs no question. A plane the player has changed cannot, so the program asks first, names both planes and what is lost, and offers "Open", "Save mine first" and "Keep mine" ([D86](#d86-a-planes-page-has-one-main-action-and-its-step-tabs-open-the-plane-shown)). Nothing behind the question, the menu or the About panel takes input while it shows, also not in its first frame. The same holds for a question a screen asks, such as the Fold step's before it discards later steps: from the frame it first shows, neither the top bar, nor the sheet's grip and tabs, nor the view behind it take a press.

Choosing a plane opens its page (changed 2026-12-10; before, a card opened the Fold step at once). The page is how a person checks a preset by eye and decides what to do with it:

- a large picture of the plane that turns with a drag and zooms with the wheel or a pinch, and five fixed views: from above, from the side, from the front, from behind, and the flat packet;
- the facts: paper, mass, span, length, number of steps, and whether the plane is symmetric;
- about the design: designer, record, the source of the folding instructions with its address, and what in our reading of the source is uncertain;
- the fold steps to walk through, each with its kind in words and the crease pattern so far;
- one large button "Open this plane", which opens the plane in the Fold step with every fold made, and under it "Fold it step by step" (from the bare sheet) and "Throw it" ([D86](#d86-a-planes-page-has-one-main-action-and-its-step-tabs-open-the-plane-shown)). A plane that does not fold or shape keeps its card and its page, says why, and cannot be thrown.

On a phone the page scrolls: picture first, then the buttons, then the rest.

Natively, `paperplane --program <file>` opens any fold program file the same way.

How the code does it: [The gallery](../../crates/paper-app/README.md#the-gallery) in the README of `paper-app`.

## Layout

On a desktop the 3D view takes the middle. Panels stand at the sides and never cover the sheet or the plane.

```text
Fold and Shape
┌─────────────────────────────────────────────────────────────────────┐
│ Paperplane     [ Fold | Shape | Throw ]        Classic dart ▾  ↶ ↷  │
├──────────────┬─────────────────────────────────────┬────────────────┤
│ Crease       │ (P2P)(E2E)(Two)(Free) (V)(M)(C) (T) │ Sheet          │
│ pattern      │ Pick a point, then where it lands…  │ A4, 80 g/m²    │
│ (drawing)    │   (Fold)(Cancel)(Other side)(Flaps) ├────────────────┤
├──────────────┤           workbench                 │ Balance        │
│ Steps        │                                     │ (drawing)      │
│ 1 Crease     │                                     ├────────────────┤
│ 2 Valley     │                                     │ Stiffness      │
│ 3 Valley     │                                     │                │
└──────────────┴─────────────────────────────────────┴────────────────┘

Throw
┌─────────────────────────────────────────────────────────────────────┐
│ Paperplane     [ Fold | Shape | Throw ]        Classic dart ▾       │
├──────────────┬─────────────────────────────────────┬────────────────┤
│ Throw        │  Throw again, or a click on the …   │ Flight         │
│ [Throw]      │                                     │ distance, time │
│ Speed        │           3D view of the hall       │ speed, angle   │
│ Angle        │                      ┌────────────┐ │ of attack      │
│ Balance      │                      │ result     │ ├────────────────┤
├──────────────┤                      └────────────┘ │ Flight record  │
│ (20 times)   │                                     │ (drawing)      │
│ (Repeat)     │ ▶ ──────●──────────  2.4 s of 5.1 s │                │
└──────────────┴─────────────────────────────────────┴────────────────┘
```

On a phone in portrait the 3D view fills the screen. The top bar keeps the three steps, the screen's own buttons (undo and redo on the fold screen) and a menu. When the cells of the step control get too narrow for "1  Fold", they show "Fold"; the order of the cells still shows the sequence. No bar stands at the bottom ([D116](#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats)): the fold screen has its tools over the view, with the hint under them ([D88](#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)), the throw screen its tools at the upper left of the view and its timeline in a strip at the bottom of it, and on the fold screen a click on the small crease pattern opens it large over the view (row 100; "Close" or Escape goes back; the wheel or two fingers zoom, a drag moves it). The side panels become one sheet that the player pulls up from the bottom, with tabs: Steps, Pattern, Balance on the fold screen; Throw, Flight on the throw screen. The layout switches at a window width of 720 points.

A window lower than 540 points gets the same sheet whatever its width: a phone held sideways (844 by 390 points) has no room for two side panels and a view between them, and neither has a low window up to about 940 points wide. There the sheet is one column that hangs from the top bar at the right, 42 % of the width and at most 320 points; the view takes the rest of the width (524 of 844 points) and keeps its place when the column opens. Every control stays inside the window and is at least 44 points on a touch screen, down to the smallest size. In the sheet a panel has no title of its own, because the tab names it.

Below the smallest size (for a finger 348 by 624 points upright or 828 by 388 on its side, among others; for a mouse less; inside the safe area) one message replaces the screens until the window is large enough again ([D111](#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing)).

A card that floats over the view is never cut: while one shows, the sheet pulled up from the bottom leaves the view as high as the card ([D37](#d37-a-floating-card-is-never-cut-the-sheet-makes-room)).

Text is left-aligned. Numbers in tables are right-aligned.

**Nothing moves under the pointer.** While the pointer is over a control, or a value is being typed, nothing in that panel or row changes its place or its size. A text that may come, go or change keeps a place as high as the tallest it can show, from the start; where there is not room for all of it, the panel scrolls. Tools that take each other's place in a row share one place as wide as the widest, and a tool that is not available is shown off instead of left out. A control may change what stands below it only when that is what it is for, such as the switch between the two ways to throw. The rule was the owner's after his test of 2026-12-11 (request 87); the throw screen follows it as [D92](#d92-nothing-moves-under-the-pointer) says.

### The three drawings

These carry the identity of the interface. Everything around them stays plain.

- **Crease pattern.** The unfolded sheet with every crease made so far, on graph paper. Valley creases are dashed and blue, mountain creases dash-dot and red, guide creases thin and grey. The newest crease is drawn in full ink. Selecting a step highlights its creases; clicking a crease selects its step. This drawing is the plane's blueprint, and the player sees it grow.
- **Balance.** A side view of the shaped plane with two marks: the centre of mass and the centre of pressure at a small angle of attack. Below it, the distance between them as a fraction of the mean chord and one sentence of what the air does to the plane: "The air tips its nose down: it dives", "The air holds it level: it glides", "The air lifts its nose: it stalls or tumbles". It names the air, not the weight: whether the plane is "balanced" read as the centre of mass alone, which a bent corner does not move (request 104). The thresholds come from the flight model, not from the interface.
- **Flight record.** Height against distance on graph paper, drawn while the plane flies. Earlier throws of the same plane stay as thin grey lines, so the player sees whether a change helped.

## Colour

One light theme. The values are named tokens in `ui/theme.rs`; no other file contains a colour.

| Token | Value | Use |
|---|---|---|
| `paper` | `#EDF1E7` | Panel background: pale green-white graph paper |
| `grid` | `#C9D6C2` | Grid lines in the three drawings, panel separators |
| `ink` | `#1F2A2E` | Text, icons, filled primary buttons |
| `pencil` | `#5E6A6B` | Secondary text, guide creases, earlier flights |
| `valley` | `#2B6CB0` | Valley folds; also sliders and links |
| `mountain` | `#B23A27` | Mountain folds; also errors |
| `marker` | `#F2D64B` | Highlighter yellow: the snap target, the selected step, keyboard focus |

Rules:

- `valley` and `mountain` always come with their dash pattern, so the meaning never depends on colour alone.
- `marker` is a fill behind ink, never a text colour.
- A unit test computes the contrast of every text pair (`ink`, `pencil`, `valley`, `mountain` on `paper`; `paper` on `ink`) and fails below 4.5 to 1.
- The 3D view uses the same `valley`, `mountain` and `marker` values for fold previews and snap marks, so the drawing and the sheet agree.

Panels have square corners with a radius of 2 points, like cut paper, and one soft shadow onto the scene. Panels inside panels have no shadow and no border; a `grid` line separates them.

## Type

Two faces from one family, bundled with the program:

| Face | Use |
|---|---|
| B612 Regular and Bold | All text, and every number that stands still while the player reads it: the sheet's size and weight, the value next to a slider, the numbers of a finished flight. B612 was designed for aircraft cockpit displays and stays legible at small sizes. |
| B612 Mono Regular | Only numbers that change by themselves while the player watches: speed, height, distance and time during a flight or a replay. Digits of equal width keep such a number from shifting sideways. A number the player changes with a slider is not one of them: it moves only with the hand. |

Licence: SIL Open Font License 1.1, which allows bundling in a commercial program. The licence text and the copyright notice ("The B612 Project Authors") ship with the font files. "B612" is a trademark of the Eclipse Foundation, so the program names the font only in its credits. Sources: the [font's repository](https://github.com/polarsys/b612) and the [Eclipse project page](https://projects.eclipse.org/node/15845), checked 2026-12-09. The files come from that repository, with its `OFL.txt` next to them.

Sizes in points: 13 body, 11 secondary, 16 panel titles, 28 for the result of a flight. Sentence case everywhere. No text in capitals.

## Folding by hand

The main gesture follows what people do with real paper and what a user study found ([prior art](../research/09-prior-art.md)): take a point and put it onto another point. The rules behind the gestures are decision [D27](../folding/README.md#d27-what-the-fold-screen-decides-for-the-player).

| Tool | Gesture | Fold line ([D7](../folding/README.md#d7-fold-lines-are-defined-by-landmarks)) |
|---|---|---|
| Point to point | Drag a point onto another point. Dragged onto an edge or a crease instead, the point lands on it there ([D121](#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)). | `PointOnto`; snapped to a yellow dot `Aligned` |
| Edge to edge | Drag an edge onto another edge or crease. | `EdgeOnto` |
| Two points | Click two points; the fold runs through both. | `Through` |
| Free | Drag a line across the sheet. | `Free` |

Rules for all four:

- **Snap.** The pointer snaps to a landmark within 12 points on screen (20 for touch). The snap target gets a `marker` dot. Landmarks are sheet corners, crease ends, crease crossings and edge midpoints.
- **A point at a measure.** (Added 2026-12-10.) Where no landmark is near, "Point to point" and "Two points" take a point on the edge or crease right under the pointer, if the player sees that edge. Such a point is chosen by a click, or as the end of a drag that starts on a marked point. Since 2026-12-12 the drag of "Point to point" takes it from farther (the snap distance), and snaps to the places where the fold runs through a corner ([D121](#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)). A drag that starts on an edge or elsewhere on the paper turns the view: a folded packet has edges all over, and turning the view must not catch on them. The edge is drawn in `marker` yellow from the end the measure counts from, and the hint line says the distance: "75.0 mm along the yellow edge." The pointer takes whole millimetres and prefers steps of 5 mm and quarters and thirds of the edge. While the line waits, a card shows each measure with a slider and a number field; the player types a number to set it exactly. The field reads a decimal comma or point and a unit after the number ("50,5", "50 mm"); text that is no number leaves the distance as it was, and the card says so: "“abc” is no number. Type a distance such as 50 or 50,5 mm." A press on the slider gives it the arrow keys, which then move the point along its edge. The card lies in the corner of the view where it hides none of the points.
- **Edges on each other.** Where several edges lie on each other, the pointer takes the shortest. A second press on the same edge takes the next one.
- **A free line snaps square.** Within 4° of parallel or square to an edge, a crease or the mirror line it is made exactly so, and the hint line says "Square to an edge." Alt held keeps the line as drawn and keeps its ends from snapping to landmarks.
- **Preview before commit.** While dragging, the fold line is drawn on the sheet in its dash pattern, and the flap that would move is shown as a ghost in its new place. The fold happens on release. Releasing off a target cancels.
- **Which side moves.** The side the player grabbed moves. For "Two points" and "Free" the smaller side moves; a button flips it.
- **Which flaps move.** By default as many as the engine accepts. When more than one choice is legal, "Flaps" in the line's row ([D88](#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)) opens a list of every choice the engine accepts, in plain words with the area each moves ("Top flap: 12 cm²", "Bottom flap: 10 cm²", "Flaps 2 to 3 from the top"). The ghost follows the choice under the pointer.
- **Refused folds explain themselves.** The preview turns `mountain` red, the facet in the way is outlined, and the hint line says why (see [words](#words)).
- **Turn over.** (Added 2026-12-10.) A button in the steps panel turns the paper over, with an animation. The player then folds on the underside: points mean the layer on top from there, and a valley fold is a valley as the player sees it. The hint line says "The paper is turned over: you see its underside." while it is. Turning over is a state of the view, not a step. (Changed after the second review.) While the paper is turned over, the list of steps says "Turned over: the folds are named as you see them now." and names every fold, and the button that turns one, as the player sees it from below; the crease pattern shows the sheet from its underside. The button shows also for a sheet with no steps, so the player can always turn the paper back.
- **Undo** takes back the last edit of the player, **redo** restores it; both show the paper where the edit was. A plane just opened has nothing to undo, and the button is off. Selecting an earlier step shows the paper as it was then; folding from there discards the later steps after one confirmation.
- **The question about later steps owns the keys.** While it is open, Enter confirms and Escape closes it; the arrow keys do not walk through the steps and Ctrl+Z does not undo. It is a dialog: nothing behind it takes a press or turns the view, also not in the frame it opens in (added 2026-12-10). The lists of the tool row and the measure card are no dialogs: they belong to the line that waits and ask nothing, so the controls and the view around them stay live, and a press beside a list closes it.
- **Fold animation** takes 0.4 s. A setting turns it off. "Fold" stands in the line's row, which goes with the line, so a second click on its place chooses no tool (changed 2026-12-11; the tools took no press while the paper turned); a press on the paper ends the animation and is taken.
- **What the tool does** shows under the tools in the words of the action, for the kind chosen (row 95): "Pick a point, then where it would land: the crease runs halfway between them, not through them." A point-to-point crease, which moves no paper and so has no ghost, shows an arrow from the first point to the second, and its hint adds "For a line through both points, use Two points." 
- **An edit of the steps keeps what it can of the shape.** Deleting or turning a step, or folding anew at an earlier step, keeps the angles and bends that still mean the same paper and drops the rest; an angle goes with its paper to the step that folds it now, and so does "Both sides alike" off. The hint line says what went, counted in the sliders and bends of the Shape step: "Removed 1 angle and 1 bend: the paper changed. Shape it again." Nothing is said if nothing the player sees changed. The message ends with the next change the player makes.
- **One press, one row.** The arrow keys, Previous and Next walk through the rows of the step list, not through the steps of the program: the two folds of a mirrored pair come and go with one press, and both turn at once (changed 2026-12-12, request 159; [D19](../folding/README.md#d19-mirrored-folds-are-defined-on-the-sheet)).
- **A line that waits stays on its paper.** While a fold line waits for its button, the arrow keys do not walk and Previous and Next are off; their tip says "Fold the line shown, or cancel it, before you go to another step." A press on a row of the list still shows that step and drops the line. A walk that goes nowhere does nothing.
- **A step that is not folded** because an earlier one fails is marked "(not folded)" in the list. A press on its row does nothing: there is no paper to show. The hint line names the step that fails first, in every state of the Fold and the Shape step ([D40](../folding/README.md#d40-a-plane-that-does-not-fold-says-so-first)).

Keys: arrow left and right walk through the rows of the step list while no line waits, and go through the spines of a tip that opens at several (D113); Enter folds the line that waits, or takes the strong line of "Align"; Escape closes the large crease pattern, a list or cancels a line; 1 to 5 choose a tool, 4 again makes the next line of "Align" strong; V, M and C a kind, T opens the list of moves, Ctrl+Z and Ctrl+Shift+Z (or Ctrl+Y) undo and redo. Each button's tip names its key. A field, a slider or a control reached with Tab keeps the keys until Escape or a press elsewhere; a button pressed with the pointer gives them back at once (D88). The Shape step reads Enter and Escape the same way, so Enter in an angle's field ends the field and makes no bend.

### Mirrored folds

Requested by the owner on 2026-12-09: a plane is symmetric, so the player needs a way to make the same fold on both sides, for example the two wing folds of a dart or a pair of winglets.

- **The mirror line.** Every sheet has one: the line that the plane's two halves mirror across. It starts as the long centre line of the sheet. The player can move it onto any crease with "Set as mirror line". While "Mirror" is on, it is drawn on the paper as a thin `pencil` dash-dot line, where the layer on top holds it (added 2026-12-10). In the Shape step it is drawn the same way on the plane while a bend line is laid with "Mirror" on (added 2026-12-12, weakness row 26).
- **A free button "Mirror" in the top row, on by default.** With it on, every fold the player makes off the mirror line is followed at once by its partner: the same crease, mirrored on the sheet. The preview shows both ghosts before the player lets go. Both folds are one entry in the list of steps and one undo.
- **What the partner is.** It is defined on the sheet, not on the screen, so it is right in every state of the paper:
  - While the paper lies open across the mirror line (the corner folds of a dart), the partner is the fold along the mirrored line in the same direction.
  - While the paper is folded in half along the mirror line (the wing folds of a dart), the two halves lie on each other. The partner is then the fold along the same line through the other half, in the opposite direction: one wing goes to the front, the other to the back.
- **A fold along the mirror line itself** has no partner and is made once.
- **When the partner is refused** (paper in the way, too thick), neither fold is made, and the hint says which side refuses and why. The player can switch "Mirror" off and fold one side alone.
- **When an earlier fold has no partner**, the paper is not symmetric and no new fold has a mirror image. The hint names that fold by its row ("Step 1 has no mirror image, so the paper is not symmetric. Fold its mirror image first, or switch Mirror off to fold one side only."), and its row in the list says "(no mirror image)".
- **Shaping.** The two folds of a pair share one slider ("Wing angle"), so the plane stays symmetric. A small link button on the slider separates them for a plane that is bent on purpose.
- **The sheet panel says whether the plane is symmetric.** "Symmetric" in `ink`, or "Not symmetric: fold 7 has no partner" in `mountain` red. Selecting the message selects that step.

On a touch screen one finger on the paper folds, one finger beside the paper turns the view, two fingers move and zoom it. While a finger drags a landmark, a round magnified view appears above the finger, because the finger hides the point.

Shaping uses sliders, one per fold that can open, named by what they do on a plane where that is known ("Wing angle", "Keel"), plus "Bend trailing edge up". Each slider shows its value in degrees. The stiffness check of [D17](../flight/README.md#d17-structural-stiffness-in-two-steps) updates while a slider moves. A fold that cannot open, because a later fold holds it or it lies flat under other paper, has no slider; a line above the sliders says which steps these are and why ("The folds of steps 2 and 3 stay shut: later folds hold them."). A shape that the paper refuses because of a bend says to remove the bend first. The balance drawing shows the plane from the side with its centre of mass and the place where the lift acts in the glide, and the verdict of the flight model ("Balanced: should glide"); it is worked out when the pointer is up, not while a slider moves.

On a phone the top row shows one button for the tools and one for the kinds, each opening a list (the tools' list holds all five), then "Other folds" and "Mirror"; the line's row is the same as on a desktop ([D88](#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)). Hints say "Tap" on a touch screen and "Click" with a mouse.

In the Shape step a slider under the pointer, in the hand or with the keys shows its fold in `marker` yellow on the plane (row 102).

### Tucks and reverse folds

The engine's rules are in [folding, D43 to D45 and D110](../folding/tucks-and-reverse-folds.md); the screen's choices are D56 and D57 above.

- **The step list** names them: "Tuck" (a valley tuck as the player sees it) and "Mountain tuck", "Inside reverse fold", "Outside reverse fold"; a mirrored pair reads "Tucks, both sides" or "Inside reverse folds, both sides".
- **Turning a step** makes a tuck the other way ("Make it a mountain tuck") and a reverse fold the other way ("Make it an outside reverse fold"); the partner of a pair is made again by the engine. If the engine does not fold the plane with the step turned, the row says "Made the other way, this step does not fold." and offers no button. Undo, redo, delete and Turn over treat these steps like folds.
- **The Shape step.** A tuck opens like a fold and has its slider. A reverse fold never opens: the line above the sliders says "Step 4 is an inside reverse fold: its tip is caught between the layers, so it stays shut." The fold whose tip a reverse fold turned is held too: "The reverse fold of step 4 holds the fold of step 3 shut."

How the code does it: [The Fold step](../../crates/paper-app/README.md#the-fold-step) and [The Shape step](../../crates/paper-app/README.md#the-shape-step) in the README of `paper-app`.

## Throwing

There are two ways to throw. Both produce the same throw settings (`ThrowParams`), and the player switches between them with one toggle in the throw panel.

- **Aim and hold** (the default, set by the owner on 2026-12-09). An arrow at the plane in the hand shows the throw: where it goes and how strong it is ([D118](#d118-an-arrow-at-the-plane-sets-the-throw)). A drag of its shaft sets the angle above the horizon and the direction across the hall, a drag of its head the strength; the panel shows and sets all three. A press on the plane throws ([D117](#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view)): a short press with the arrow's strength, a longer one charges from the arrow's strength upward, and a gauge beside the pointer fills on to a hard throw at the pace of 1.2 s for the whole gauge and stays full. Letting go throws. The arrow and the plane in the hand follow the aim and the charge the whole time, so the player sees the throw before it happens. (Changed 2026-12-13: a press anywhere on the hall aimed at its place and charged at once.)
  - The gauge has three marks with plain names (toss, firm throw, hard throw) and shows the speed in m/s. Its low end follows the plane: 3 m/s for most planes, and the slowest speed the plane glides at if that is lower, down to 2 m/s, below which no hand throws.
  - The gauge's top, the hard throw, and the top of the exact speed slider are 25 m/s (`settings::FASTEST`). This is a temporary limit (request 80): the bending model does not converge from 27 m/s on, and at 30.5 m/s the Classic dart bent 85°, 75° and 71° at the full, half and quarter step and flew another chaotic path at each; up to 25 m/s its flight is the same at every step size. The slider went to 35 m/s and the gauge to 27 m/s before. Stiff paper flies faster throws well, but one top for both papers keeps the switch "Paper bends" a comparison of the paper alone. Only a record holder throws faster (Blackburn about 26.8 m/s, research note 08). The limit goes when the bending model converges at those speeds ([weaknesses](../WEAKNESSES.md), rows 6 and 46).
  - No hand throws without an error, and a harder throw is less exact: the release gets a small random error in direction and bank that grows with the strength. The bounds are the constants of `release_error` in `crates/paper-app/src/throw_stage/settings.rs`: `DIRECTION` = (0.5°, 4°) and `BANK` = (1°, 6°), each from the gentlest toss to a hard throw. The direction error is one error in all: the direction thrown lies at most that far from the aim, in a random direction around it, so a hard throw is never more than 4° off. The bank error is never less than `LEAST` = a quarter of its bound (0.25° for the gentlest toss): a plane whose error grows then shows it from the release on, where a throw with exactly level wings would fly straight for seconds until the rounding of the arithmetic tipped it over. The nose stays along the path sideways; an error there would need a sixth exact value. The direction thrown stays inside the ranges of the exact fields (direction ±30°, angle −10° to 90°), also for an aim at their edge. The error comes from a seeded generator (the count of throws, the aim and the charge), so the same actions give the same throw. The result card states the values that were really thrown.
  - "Repeat the throw" throws the last throw as the player set it, the aim and the strength, with a new scatter ([D90](#d90-throw-again-puts-the-plane-back-into-the-hand-repeat-the-throw-throws-it-once-more-and-the-timeline-stays)). "Throw it 20 times" throws the throw that is set up: by aim and hold the aim as it stands at the strength of the last throw by aim and hold, or, without one, at the speed in the fields. Neither starts from the values of a throw already made, so the errors do not add up from repeat to repeat. The one exception is the repeat right after the switch "Paper bends" was flipped: it throws the same values the other way ([D73](#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)).
  - Cancel: Escape, the right mouse button, or dragging onto the "Cancel" field that appears while charging. A drag with the right button turns the view ([D91](#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)).
  - Touch: drag the arrow to aim, then tap the plane, or hold it to charge and lift to throw. The gauge sits above the finger. The hint says: "Drag the arrow, then tap or hold the plane."
  - Keyboard: Space works as a press on the plane: a tap throws with the arrow's strength, a hold charges, release throws. Arrow keys move the aim.
- **Exact.** Sliders with number fields for speed, angle above the horizon, direction, tilt of the nose against the flight direction, and bank; one filled button "Throw". This is the mode for experiments: change one value, throw again, compare. After a throw by aim and hold the fields show the values of that throw, so a good throw can be repeated or changed by a small amount.
  - "Throw" while a plane flies does what Space and a click do then: it skips to the end of that flight, which lands in the flight record; the next press throws. This holds in every layout, in the throw panel and among the tools on the view of a phone. During "Throw it 20 times" and the replay the button is off.
  - The arrow at the plane shows the speed, angle and direction of the fields, and a drag of it sets them ([D118](#d118-an-arrow-at-the-plane-sets-the-throw)); a click on the plane throws them, as "Throw" and Space do. The hint says where the fields are: "Set the throw at the left or drag the arrow, ..." beside a wide view, "Drag the arrow or set the throw in the Throw tab, ..." where the panels are one sheet (a narrow or low window), "Drag the arrow, then tap the plane." on a touch screen.
  - Exact means exact: the throw has the values of the fields and no error, and the same values give the same flight. With the bank at 0° a plane whose error grows therefore flies straight longer than it would from a hand.
  - A number typed into a field is taken when the player presses Enter or leaves the field. A number may have a decimal comma or point and a unit after it, such as "7,5 m/s" or "80 g/m2" (`ui::number::typed_number`). The point or comma is always the decimal separator, never one of thousands: the fields take small numbers, so "1.000" is 1. A typed "-0" is 0. A long text scrolls inside the field; the field keeps its width and never reaches out of its panel or card. A number beyond the slider's range becomes the end of the range; text that is no finite number ("nan", "inf", "1e400"), and an emptied field, leave the value as it was. While a field has the focus, Space belongs to it and throws nothing.
  - The panel is ordered by what a player looks at after a throw: speed and angle, then the balance drawing, then direction, tilt and bank, which are set less often. A window 800 points high shows the first three without scrolling.
- In both modes the arrow at the plane previews the throw (changed 2026-12-13, [D118](#d118-an-arrow-at-the-plane-sets-the-throw): a drawn arc showed the path of a heavy ball thrown the same way, a path the plane never flies).
- **Paper bends.** A switch in the throw panel, off at the start of every session, lets the paper bend in flight ([D73](#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)).
- **Flying.** The camera follows the plane from the lit side; the release is shown slowed down (0.3 times for 0.12 s) and eases to real time, because a throw is over quickly. The landed plane comes to rest on the floor. The flight panel shows distance, time, speed and angle of attack; the angle of attack has a small gauge with the stall angle marked.
- **Landed.** A result card shows distance and time in large type, one sentence that names what happened, and one tip. A card of bending paper, and a card of a fold-up, show no tip ([D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)). A plane that folded up as it left the hand never flew, so its card shows no distance and no time. Buttons: "Throw again" (the plane back into the hand, set up as before, [D90](#d90-throw-again-puts-the-plane-back-into-the-hand-repeat-the-throw-throws-it-once-more-and-the-timeline-stays)), "Slow-motion replay", "Change the plane". "Change the plane" opens the step in which the tip can be followed: the Shape step after "Bend the trailing edge up a little.", the Fold step otherwise. After a landing a drag in the view turns it, and Shift with a drag sideways moves the moment of the flight shown ([D119](#d119-shift-and-a-drag-sideways-scrub-the-flight)); a click on the plane or "Throw again" puts the plane back into the hand, Space or "Repeat the throw" throws.
- **What happened.** `paper-flight` names each flight and gives one tip ([D20](../flight/README.md#d20-a-flight-report-from-the-trajectory-and-the-model)); the screen only puts both into words. The tip comes from the plane's own values (balance, the speeds it takes, whether a sideslip grows) and from the throw, so the same class can carry different tips. The classes and the sentences they start from (changed 2026-12-10: the table follows the classes of the flight report):

| Class | Shown as | Tips it can carry |
|---|---|---|
| Glide | "Glided to the floor." | none; "Throw it faster, above 4 m/s." after a throw too slow for the plane |
| Dive | "Dived into the floor." | "Bend the trailing edge up a little." / "Move weight forward: fold more layers into the nose." / "Throw it faster, above 6 m/s." / "Throw it slower, below 9 m/s." / "Throw it flatter." |
| Stall and recovery | "Stalled, then recovered." | "Move weight forward: fold more layers into the nose." / "Throw it slower, below 9 m/s." / "Throw it flatter." / "Throw it faster, above 4 m/s." |
| Stall and drop | "Stalled and dropped." | as above |
| Repeated stalls | "Stalled twice." / "Stalled 3 times." | as above |
| Loop | "Looped." / "Looped twice." | "Move weight forward: fold more layers into the nose." / "Throw it slower, below 9 m/s." / "Throw it flatter." / "Throw it slower." |
| Tumble | "Tumbled 3 times." | "Move weight forward: fold more layers into the nose." / "Throw it slower, below 9 m/s." / "Throw it flatter." |
| Rolled over | "Rolled over to the left." | "The two sides differ: make them alike." / "It needs more fin at the tail." / "Throw it slower, below 9 m/s." / "Throw it straighter." |
| Turned away | "Turned away to the right." A course that went all the way around: "Spiralled down to the right." | as above |
| Hit a wall | "Hit the far wall." / "Hit a side wall." | by cause: as after rolling over when it left the line of the throw, as after a loop when it came back; none when it reached the far wall |
| Hit the roof | "Hit the roof." / "Hit a beam under the roof." | "Throw it flatter." / "Throw it slower, below 9 m/s." |
| Folded up | "Folded up in the air 1.5 s after the release, at 3.6 m/s." / "Folded up as it left the hand." In the most common line of a series: "Folded up in the air." | none: the card cites the mark "can fold up" ([D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)) |

The glide's sentence claims no more than the class: the report names a glide by how the flight ends, so a path that dipped steeply first, as The Basic's does at every speed, is a glide too. The throw panel says that dip in its line about the speeds.

The card names the surface a flight hit by the obstacle the flight met, in front of the throw line as behind it (changed 2026-12-11, review R16: the hall has no ceiling, and the card said "Hit the ceiling." for the roof and for a beam): "Hit a side wall.", "Hit the roof.", "Looped. It hit a side wall." A flight that ended behind the throw line says so as well: "It came down behind the throw line." on the floor, "It hit the wall behind the throw line." at the back wall, "Hit the roof behind the throw line." The series card names the class only, so "Hit the wall." and "Hit the roof." count the throws of one class together.

The card of a plane that folded up adds the mark "can fold up" of the throw's angles and paper, such as "It can fold up from 8.5 m/s on. Every slower test throw held.", once the scan has found it and only if it is no faster than the throw ([D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)). Until D77 it said "Thrown too hard for this plane" and cited a speed from a search that could stand above the throw.

- **The speeds a plane takes.** Where the player sets the strength (the charge gauge, the exact slider), a band marks the speeds this plane takes and a mark shows where it starts to rear up or loop, both computed from the plane. A red mark, "can fold up", shows the slowest speed at which a throw at the angles that are set can fold the plane up, where the gauge or the slider reaches it ([D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)). One line below says the band and the mark of the rearing up in numbers ("Yellow: it glides when thrown at … to … m/s. Above … m/s it rears up or loops."). A plane that goes over the top only above the slider's top, where the slider has no mark of the loop, gets the top named instead: "… Up to 25.0 m/s it does not loop." It may still rear up below that speed: between the band and the loop its path swings up by more than 30°. A second line says what becomes of a small error of the release: it dies down, or it grows. Both lines are worked out for the plane's stiff shape; with the switch "Paper bends" on they say so: "Yellow: with stiff paper it glides when thrown at …", "With stiff paper, a small error of the release dies down." Below the balance drawing the steady flight the plane settles into is named by what the verdict calls it: "Glides at 7.2 m/s, 19° down" for a balanced plane, "Dives at 9.8 m/s, 34° down" for a nose-heavy one, whose steady flight is steeper than 30°.

- **A flat sheet.** A sheet that nobody folded can be thrown, and it tumbles down as a real one does; that is what folding is for. Where the flight report advises a change of the plane's form, the card says instead: "A flat sheet has no heavy nose. Fold it into a plane first."

- **Looking around.** A drag, the wheel or two fingers on the view take it over from the screen's camera, starting from the picture on screen; "Follow the plane" or "Reset the view" among the tools gives it back. The right button turns it in every phase, the main button where it does not aim ([D91](#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)). The view turns about the point the screen's camera looked at, and goes with the plane. The camera that follows a flight looks at a point below the plane, so that the plane shows above the middle; that point is the one of the line of sight nearest the plane, so a turn keeps the plane in the picture. At rest, and after a landing, it may lie below the floor. The eye still stays above the floor: it looks down more steeply, and close in it stands back (added 2026-12-10; see [rendering, Cameras](../rendering/README.md#cameras)).

- **Throw it 20 times.** A second button repeats the throw with small random changes in speed and angles and draws all paths in the flight record. The result is a range, for example "18 to 23 m". A plane that flies well only with a perfect throw shows a wide range. By aim and hold the series repeats the aim at the strength of the last throw. On the card of a series "Throw again" puts the plane back into the hand, and "Throw it 20 times" throws twenty again: after a flip of the switch "Paper bends" the same twenty the other way ([D77](#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)).
- **Replay.** A time slider with a mark for every event of the flight, play and pause, a switch for slow motion, and "Back to the result". Space plays and pauses.

How the code does it: [The Throw step](../../crates/paper-app/README.md#the-throw-step) in the README of `paper-app`.

## Words

- Sentence case. Plain verbs. A button says what it does: "Throw", "Throw again", "Undo fold".
- One name per thing, the same in every panel: fold, crease, flap, sheet, plane, throw, flight. Valley and mountain are explained once, in the tooltip of their switch.
- Numbers carry units: "23.4 m", "3.1 s", "12°". One decimal for metres and seconds. A number that rounds to zero has no sign: "0.0 m" and "0°", never "-0.0 m". Every number the player reads, also in a number field, is written by `ui::number::shown_number`.
- When the program fails in itself (a panic), the player reads one sentence and what to do: "Paperplane stopped because of an error in the program. Reload the page to start again." in the browser, "… Start Paperplane again." natively. The panic's own text goes to the browser's console or to stderr, where a person who reports the fault finds it.
- A refused fold says what is in the way and what to do:

| `FoldError` | Hint line |
|---|---|
| `LineUndefined` | "These two points or edges are the same. Pick two different ones." |
| `LineMissesPaper` | "This line does not cross the paper." |
| `NoSuchFlap`, `NoFlapChosen` | "Choose a flap to fold." |
| `WouldTear` | "This would tear the paper: the flap is joined along the marked edge." |
| `Blocked` | "The marked layer is in the way. Fold it first, or choose more flaps." |
| `TooThick` | "Too many layers to fold this close to the edge." |
| `PassesThrough` (tuck) | "To slide under the layers above, the flap would pass through the marked paper." |
| `PassesThrough` (reverse fold) | "The tip would pass through the marked paper." |
| `NoSpine`, `NoFold` | "A reverse fold needs a flap folded in two, with the line across its fold." |
| `NoSpine`, `Several` | For a line that waits: "This tip can open at more than one of its folds. The yellow dots mark them; a number says how many share a dot. Choose one, then Fold." (D113). For a stored step: "This tip can open at more than one of its folds. Choose another line, or fewer flaps." |
| `NoSpine`, `HeldShut` | "The marked flap holds the tip shut. Unfold it first." |
| `NoSpine`, `LooseLayer` | "The marked layer lies loose inside the tip, and nothing says which side it goes with. Choose another line." |
| `NoSpine`, `SideNotHeld` | "The marked part of the tip hangs on no paper beyond the line, so nothing turns it. Choose another line." |
| `Unaligned`, `Parallel` | "These two lines are parallel, so no fold fits both. Choose another line." (D112) |
| `Unaligned`, `Dependent` | "The marked points and lines lie on each other here, so they fix no line. Choose another." |
| `Unaligned`, `NoLine` | "No fold fits both picks. Choose another point or line." |
| `Unaligned`, `NoneNear` | "This line no longer lands where it did. Choose it again, or delete it." |
| `Unaligned`, `TwoNear` | "Two lines land where this one did. Choose one again, or delete it." |

- An empty state invites the next action. The steps list of a blank sheet reads: "A blank sheet. Drag a corner onto another point to make the first fold."

## Rules for the code

- `crates/paper-app/src/ui/theme.rs` holds every colour, size and spacing value, and applies them to egui once at start.
- `crates/paper-app/src/ui/widgets/` (re-exported by `widgets.rs`) holds the shared parts: panel, panel title, primary button, tool button, labelled slider, number readout, hint line, graph-paper canvas. The screens use these and do not style egui widgets themselves.
- Every control has a text label or a tooltip, and can be reached with the keyboard. Focus is marked with `marker`.
- Touch targets are at least 44 points high on a touch screen.
- Interface text lives in one module per screen as constants, so it can be reviewed in one place.
