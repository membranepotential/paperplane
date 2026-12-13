# Try it

A guide to Paperplane for whoever tests it: how to start it, what each screen can do, how to use each feature with the mouse, the keys and a finger, and what to look for. It is ordered by screen: Fold, Shape, Throw, then saving and the rest. A known weakness is named where you meet it, with a link to its row in [WEAKNESSES.md](WEAKNESSES.md#the-list), so that you need not report it again. Report anything else in any form; every remark gets a row in [REQUESTS.md](REQUESTS.md).

Back to the [documentation hub](README.md).

## New since your last test (2026-12-12)

- No bar at the bottom of any screen. The hint now stands under the fold tools, the throw tools stand at the foot of the left panel, and the timeline floats as a card: [the hint](#the-top-row-and-the-hint), [the throw tools](#after-the-landing).
- A point dragged onto a crease or an edge lands there, and a fold line waits for "Fold": [Point to point](#point-to-point).
- "Other folds" (key T) always opens, and says what each fold needs: [Other folds](#other-folds).
- The lists of the top row open right under their button: [the top row](#the-top-row-and-the-hint).
- One key press per row of the step list, also in "Fold it step by step": [the step list](#the-step-list-undo-and-the-crease-pattern).
- "Save to a file" and "Open a file" use the system's file dialog in the native program: [saving](#saving-and-opening-planes).
- A press on the plane throws it; a drag anywhere else turns the view, with the plane in the hand too: [the throw arrow](#the-throw-arrow).
- The blue arc is gone: an arrow at the plane shows the throw, and you drag its shaft for the angle and its head for the strength. The panel shows the same numbers: [the throw arrow](#the-throw-arrow).
- Shift and a drag sideways in the view move through the replay: [after the landing](#after-the-landing).
- Dots on the shaped plane open its folds and turn its bends; "Bend a corner" has the key B; the Shape panel has no step list: [handles](#handles-on-the-plane).
- The tool "Forces" draws arrows for weight, lift and drag on the plane, in flight and in the replay: [Forces](#forces).
- The card after a flight says how far the paper bent at a fold and between folds: [after the landing](#after-the-landing).
- "Paper bends" moved into a small section "Simulation", with a slider for the paper's stiffness: [Simulation](#simulation-paper-bends-stiffness).
- Not in this build yet, and to follow: a visible bend of a bending sheet. It is still drawn flat.

## Start

### Natively

1. In the repository root, run `cargo run --release -p paper-app`. The first build takes a few minutes. A window opens with the plane gallery.
2. To open a plane directly, add options after `--`, for example `-- --plane blank_sheet` or `-- --plane nakamura_lock --step throw`. Every option is in the [paper-app README](../crates/paper-app/README.md#native-program).

### In the browser

1. Check that the build tool is there: `trunk --version` prints a version. If not, install it with `sudo pacman -S trunk`.
2. In the repository root, run `trunk serve --release`. When the build is done it prints its address, `http://127.0.0.1:8080`.
3. Open that address in Chromium or Firefox. The page says "Loading" and then shows the gallery.
4. To see how the browser draws, open the menu (top right) and choose "About Paperplane". A line such as "Draws with WebGPU on NVIDIA GeForce GTX 1650." names the graphics path. If it ends with "without the graphics card", the browser draws on the CPU, and the program says so in a line of its own.

### On a phone

1. Connect the phone to the same network as the computer.
2. On the computer, run `trunk serve --release --address 0.0.0.0`, and find its address with `ip -4 addr show scope global` (for example `192.168.1.10`).
3. On the phone, open `http://<that address>:8080`. The gallery appears in the narrow layout. Over plain `http` the phone draws with WebGL2; that is expected.

Hold the phone upright: Paperplane needs at least 348 by 624 points (or 320 by 684). On its side only the largest phones fit; every other one says "Turn the phone upright: Paperplane needs more room." A window that is too small shows "Make the window larger: Paperplane needs more room." in place of the screens and changes nothing; make it larger and all is back ([D111](interface/README.md#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing)).

### The gallery

The program starts in the gallery. The blank sheet comes first ("Blank A4 sheet"), then eight planes: darts and gliders. A card opens the plane's page: a picture you turn with a drag and zoom with the wheel, five fixed views, the facts, and the sources of the design. Check here whether a plane looks crooked.

- "Open this plane" takes the plane into work, in the Fold step.
- "Fold it step by step" opens it at the bare sheet, with every fold still ahead: press the right arrow key to watch it being folded, one row of the step list per press.
- "Throw it" opens the Throw step.
- The step tabs at the top (1 Fold, 2 Shape, 3 Throw) open the plane on the page in that step.

If the plane in work has changes that are not saved, the program asks first: "Open", "Save mine first" or "Keep mine". The menu entry "Choose a plane" brings you back to the gallery from every step.

## Fold

The Fold step shows the paper on a workbench. The left panel holds the step list and the crease pattern, the right panel the sheet's numbers and the balance drawing. On a phone the panels are one sheet at the bottom, with the tabs "Steps", "Pattern" and "Balance"; tap its grip to open it.

### The top row and the hint

Over the view stands one row of buttons: the tools "Point to point", "Edge to edge", "Two points" and "Advanced" (which holds "Align" and "Free"), the kinds "Valley", "Mountain" and "Crease", then "Other folds" and "Mirror". With a mouse each button shows its key in its upper right corner: 1 to 5 for the tools, V, M and C for the kinds, T for "Other folds". Every button's tip says what it does. On a phone one button holds the tools and one the kinds, each opening a list.

A list opens right under its button. Escape or a press beside it closes it; while it is open the other buttons are off.

Under the row a note says what the tool in force does, for example "Pick a point, then where it lands, or drag it onto an edge or a crease: the paper folds to lay it there." The same place shows the hint: what you are doing, why a line is refused, why a grey button is off (click or tap it to read why). While a list covers the note, the hint stands at the bottom of the view.

Known to look wrong: on a phone with the sheet open, the hint at the bottom of the view covers the lower part of the paper, and the paper's marked points are drawn over its text ([row 150](WEAKNESSES.md#the-list)). It is known; you need not report it.

### Point to point

The fold lays one point onto another. The crease runs halfway between the two points, not through them; for a line through both, use "Two points".

- **Onto a point.** Drag a point onto another marked point. Round marks show the points a fold can use: corners, crease ends, crossings, middles of edges.
- **Onto a crease or an edge.** Drag a point onto a crease or an edge, away from the marks. The point lands on that line under the pointer and slides along it in whole millimetres as you move. Yellow dots on the line mark the places where the fold runs through a corner or the end of a crease; near one, the landing snaps to it. The hint says what lands where, for example "The corner lands on the crease. The fold runs through the end of a crease, marked yellow. Let go to keep the line; “Fold both sides” makes it."
- In both cases letting go only leaves the line waiting with its preview. "Fold" (or "Fold both sides" with Mirror on) or Enter makes it ([D121](interface/README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)).

Example on a blank A4 sheet: drag the lower left corner onto the upper left corner and press Enter. The sheet is folded in half across.

Example with a crease: first crease the centre (see [Two points](#two-points)). Then choose "Point to point" and "Valley", drag the upper left corner onto the centre crease and hold. The crease turns yellow and dots show on it. Move along the crease: at the dot 105 mm below the top the hint names "the end of a crease". Let go: nothing folds yet. Press "Fold both sides": both top corners fold to the crease, the first fold of the classic dart. One undo takes both back.

On a phone the finger covers the point, so a round lens above the finger shows the yellow line, the dots and where the point lands.

### Edge to edge

The fold lays one edge onto another edge or onto a crease. Drag the edge onto the other one. Where several edges lie on each other, the pointer takes the shortest; a second press on the same place takes the next.

Example: after the centre crease, drag the top edge, left of the middle, onto the centre crease. The top left corner folds down along a slanted line, and with Mirror on the right corner too.

### Two points

The fold runs through two points. Click the two points, or drag from one to the other.

Example: choose "Two points" and "Crease", click the middle of the bottom edge and the middle of the top edge, and press "Crease". The sheet gets a guide line down its centre and stays flat.

A point at a measure: click on an edge where no mark is. A card shows the distance along the yellow edge in millimetres, with a slider; click the number and type the value you want, such as 20 or 20,5 mm. On a phone that card covers much of the paper ([row 45](WEAKNESSES.md#the-list)).

### Align

"Align" (key 4, behind "Advanced") is for folds that the three tools above cannot make. You state two facts about the fold line, one per pick, and the program finds the line that fits both. Each pick is one of three:

- **Click a point:** the fold passes through it.
- **Click an edge or a crease:** the fold crosses it at a right angle, so the line folds onto itself.
- **Drag a point onto an edge or a crease** (or a line onto a point): the fold lays what you dragged onto the other.

After the first pick the point or line turns yellow, and the hint says what is fixed and which picks may follow. After the second pick the line waits like any other. The note under the tools says it in one line: "Pick twice: a point the fold passes through, a line it crosses square, or drag a point onto a line."

Example on a blank A4 sheet ([D112](interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)):

1. Switch "Mirror" off. With Mirror on, a fold whose mirror image paper cannot make is refused, and the hint says to switch Mirror off.
2. Press 4. The tool button shows "Align".
3. Click the lower left corner. It turns yellow, and the hint says "The fold goes through this point. One more: …".
4. Drag the lower right corner onto the left edge and let go there. One line waits: the only fold through the first corner that puts the second corner on the left edge, at 45°.
5. Press Enter. The bottom edge lies on the left edge.

When more than one line fits both picks, each shows in pencil, the one nearest the pointer in bold. To try it: undo, crease the diagonal with "Two points" and "Crease" from the lower left to the upper right corner, then press V and 4. Drag the middle of the left edge onto the diagonal crease, then drag the upper left corner onto the right edge. The hint says "2 lines fit both picks." Move the mouse to make one bold, or press 4 for the next; click it or press Enter to take it, then Enter folds. "Cancel" or Escape leaves the choice. On a phone, tap a line to make it bold and tap it again to take it.

Known: with Mirror on, the program in rare cases finds no second fold of a pair although one exists, and says "The program found no single fold that makes …" ([row 139](WEAKNESSES.md#the-list)).

### Free

"Free" (key 5, behind "Advanced") folds along a line you draw: drag across the paper. Its ends snap to marked points, and within 4° the line snaps parallel or square to an edge or a crease; the hint then says "Square to an edge." Hold Alt to draw by hand without snapping.

### Valley, Mountain, Crease and Mirror

- **Valley** (V): the flap comes up toward you. Drawn as blue dashes.
- **Mountain** (M): the flap goes down behind. Drawn red, dash and dot.
- **Crease** (C): fold and unfold again. It leaves a guide line to fold to, and the button says "Crease".
- **Mirror** (on at the start): each fold is made on both sides of the mirror line, as one step and one undo; the button then says "Fold both sides". The mirror line is the long centre line of the sheet; "Set as mirror line" in the right panel moves it onto a crease. A fold along the mirror line, or across it at a right angle, is made once.

### A line that waits

While a line waits, it shows as a fold line with the paper that will move as a pale shape in its new place. The line's row under the top row acts on it:

- "Fold" (or "Fold both sides", "Crease") or Enter makes it. "Cancel" or Escape lets it go.
- "Other side" moves the paper on the other side of the line.
- "Flaps" opens a list when several flaps lie on each other: choose which of them the fold moves, each with its area, such as "Top flap: 12 cm²".
- A fold paper cannot make is refused: the line turns red, the paper in the way is outlined, and the hint says why. Where a line near yours works, it shows grey, and "Use the nearest line that works" moves your line onto it.
- "Turn over" in the left panel turns the paper over, to fold on its underside.

### Other folds

"Other folds" (key T) opens a list of what a fold line can do besides a plain fold: "Plain fold", "Tuck", "Inside reverse fold", "Outside reverse fold" and "Squash". Each entry has a line that says what it does.

- **Without a line**, or with the kind Crease, the list is titled "What a fold line can do". Every entry is grey and says what it needs, for example "Draw a line across a folded tip first." Close the list, draw the line, open it again ([D120](interface/README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs)).
- **With a line that waits**, the list is "What the line does". A move the paper can make for the line can be chosen; a move it cannot make is grey with its reason. Paper that goes under other paper shows as a dashed outline.
- A half-made line stays as it was: pick the first corner of "Point to point", press T, then Escape, and the corner is still chosen.

The moves:

- **Tuck:** the flap slides under the layers above it, as into a pocket.
- **Inside or outside reverse fold:** the tip of a flap folded in two turns in between its layers, or out around them. To try one: fold a blank sheet in half, then draw a slanted line across one corner of the folded edge and choose "Inside reverse fold".
- **Squash:** the flap opens and is pressed flat on the line. To try it, with Mirror off: fold the sheet in half with "Point to point" (lower left corner onto upper left corner, Enter). Press 3, click the middle of the folded edge and the upper left corner, press T and choose "Squash", then Enter. The squash makes two steps, and one undo takes both back.

Where a tip can open at more than one of its folds, yellow dots mark them, and a number beside a dot says how many share it. Point at a dot or press it to see its fold, or press the left and right arrow keys; Enter or "Fold" folds the one shown. To try it, open the file `crates/paper-app/tests/programs/sky-king-nose.paperplane` with "Open a file", switch Mirror off, press 3, click the two ends of the short crease of step 11 (27 mm long), press T and choose "Squash".

Known: a squash shows as two rows of the step list, and the list does not call it a squash ([row 129](WEAKNESSES.md#the-list)). The preview of a reverse fold shows only arrows and dashed outlines ([row 41](WEAKNESSES.md#the-list)). Sink folds are not in the program.

### The step list, undo and the crease pattern

- **The step list** names each step, such as "Valley folds, both sides". A press on a row shows the paper after that step; "Previous", "Next" and the arrow keys walk one row per press, so the two folds of a mirrored pair come and go together. A fold made at an earlier step replaces the later ones; the program asks first, with "Fold here" or "Keep them".
- "Delete this step" takes the step shown out; the later steps are folded again without it. A step can be turned, for example with "Make it a mountain fold". An earlier step's line cannot be changed, only deleted and folded again ([row 39](WEAKNESSES.md#the-list)).
- **Undo and redo** stand at the top right: Ctrl+Z, and Ctrl+Shift+Z or Ctrl+Y.
- **The crease pattern** in the left panel shows every line: blue dashes valley, red dash and dot mountain, grey guide lines and the mirror line, yellow the step shown. Click it to open it large over the view; the wheel or two fingers zoom it, a drag moves it, "Close" or Escape goes back.
- **The sheet panel** says whether the plane is symmetric, or names the fold that has no partner.

## Shape

Press "2 Shape". The plane stands in the hall in its shape, and the left panel (on a phone the tab "Shape") holds a slider for each fold that can open: "Wing angle", "Keel", or "Fold 4" for others. 180° is pressed flat, as folded. The list of the fold steps is in the Fold step only.

- Drag a slider, or reach it with Tab and use the arrow keys. The fold it moves shows in yellow on the plane while you point at it or move it.
- "Both sides alike" is on: the two sides of a mirrored pair share one slider. Switch it off for a plane that is bent on purpose.
- A line above the sliders names the folds that cannot open and why, such as "The folds of steps 2 and 3 stay shut: later folds hold them."
- The balance drawing shows the plane from the side, its centre of mass and where the lift acts, with a verdict such as "The air holds it level: it glides".

### Handles on the plane

Each fold with a slider, and each bend, has a dot on the plane, also on a narrow flap, where it stands near the line: its handle ([D128](interface/README.md#d128-a-dot-by-each-fold-and-bend-of-the-shaped-plane-sets-its-angle)).

- **With a mouse** point near a fold of the plane, such as the root of a wing: its line turns yellow, a dot stands on the paper beside it, an arc runs from where the paper would lie flat to the dot, and a tag says the angle ("90°"). Pointing at a slider shows its handle too.
- **With a finger** the dots show all the time. Put a finger on one. While you drag a slider, every dot moves with its paper.
- **Drag the dot** around the line: the fold opens or closes as you drag, and the slider moves with it. Both wings of a pair move together while "Both sides alike" is on. A bend's dot bends its corner up or down. Undo takes back the whole drag.
- **A press beside the dot** turns the view, as before. While you hold a dot the view stays still. With a mouse a press takes only the dot that shows.
- **Escape while you hold a dot** puts the angle back where it was at the press and lets go; the rest of the drag does nothing, and there is nothing to undo. **Ctrl+Z while you hold a dot** takes the drag back; Ctrl+Shift+Z brings it again.
- **On a phone** neighbouring dots stand at least a finger's width (44 points) apart where their folds are long enough; the two bent corners of the dart have a dot each. A dot always stands on the paper.
- What to look for: the dot stays near the pointer, the value on the tag and the slider agree, a shape the paper refuses stops with the reason in the hint, and while you hold a dot the balance panel says "Let go to see the balance of this shape."

### Bend a corner

Press "Bend a corner", or B. The plane stays as it is. Click two points on the edges of the plane: the corner beyond the line bends. A green dashed line shows on the paper that bends, the hint says what bends, and "Bend" or Enter makes it. A slider such as "Bend 1, both sides" then sets the bend in degrees; "Remove this bend" takes it away. With Mirror off, the wing you mark the line on is the one that bends, and "Flaps" offers the other wing. A click beside the plane says so in the hint ([D114](interface/README.md#d114-a-bend-line-is-marked-on-the-shaped-plane)). B again, or Escape, stops marking the line.

Known: a typed measure on an outer edge needs a press on the plane itself ([row 143](WEAKNESSES.md#the-list)).

## Throw

Press "3 Throw". The plane is in the hand at the throw line of the hall. The left panel is the throw panel, the right panel shows the flight and its record. On a phone they are the tabs "Throw" and "Flight" of the sheet.

### The throw arrow

With the plane in the hand an arrow starts at the plane. It points where the throw goes, and its length shows how strong the throw is ([D118](interface/README.md#d118-an-arrow-at-the-plane-sets-the-throw)).

- Drag the arrow's shaft to turn it: up and down set the angle, to the side the direction.
- Drag the arrow's head along the arrow to make the throw stronger or weaker.
- The panel shows the same speed, angle and direction at all times, and its sliders and number fields set them too, in both ways of throwing. Switching "Set the throw by numbers" changes none of them. By aim and hold the arrow and the panel show a value set by numbers held to the aim's range, and throw that: 80° and 2.5 m/s set by numbers show and throw 60° and the gentlest toss, and are 80° and 2.5 m/s again by numbers.

A ring marks the head when the pointer comes near, and always on a touch screen. The pointer turns into a hand over what you can take. A press anywhere else in the view turns the view, also with the plane in the hand ([D117](interface/README.md#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view)).

### Aim and hold

This is the way to throw at the start.

1. Set the throw with [the arrow](#the-throw-arrow), or leave it as it is.
2. Click the plane: it flies with the arrow's angle and strength.
3. Or press the plane and hold: after a quarter of a second a gauge beside the pointer fills from the arrow's strength on to a hard throw and shows the speed; the arrow grows with it. A hold never throws weaker than the arrow says. Let go to throw. The angle stays the arrow's; nothing about it happens while you hold. Afterwards the arrow keeps the strength you charged, so a click on the plane throws it again.

Escape, the right mouse button, or letting go over the "Cancel" field calls a charged throw off. With the keys: tap Space to throw with the arrow's strength, hold it to charge, let go to throw; the arrow keys move the aim by a degree. With a finger: drag the arrow, then tap the plane, or hold it to charge and lift to throw.

A throw by hand is never exact: the release gets a small error that grows with the strength, and the result card states what was really thrown.

### Set the throw by numbers

Switch on "Set the throw by numbers" in the throw panel. Fields with sliders set "Speed", "Angle", "Direction", "Tilt" and "Bank"; "Throw", Space or a click on the plane throws with exactly these values. [The arrow](#the-throw-arrow) shows speed, angle and direction, and dragging it changes the fields. Type a number and press Enter, for example 7,5 m/s. This is the way for experiments: change one value, throw again, compare.

Under the speed slider a yellow band marks the speeds at which the plane glides, and a line says them in numbers. A red mark "can fold up" shows the slowest speed at which a test throw at the angles set folded the plane up. The program finds it by test throws while you look; meanwhile the panel says "Looking for the speed it can fold up at." and nothing in the panel moves when the mark comes ([D77](interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)).

### In flight

The camera follows the plane. A click on the plane or Space skips to the end; a drag anywhere turns the view. A drag with the right button turns the view, the wheel zooms, and "Follow the plane" (in the panel "Follow") gives the view back to the camera.

### Forces

The tool "Forces" draws three arrows on the plane in flight and in the replay ([D115](interface/README.md#d115-arrows-for-weight-lift-and-drag-show-why-the-plane-flies-as-it-does)). It is off at the start; flip it in any phase.

- "Weight", solid black, from the centre of mass straight down, as long as the plane from nose to tail.
- "Lift", dashed blue, across the plane's path; "Drag", dash-dot red, against its motion. Both start where the air's force acts.
- Each label gives the force in times the plane's weight, such as "Lift 1.0×". A force above three weights is drawn three weights long with a gap in its shaft, and its label keeps the true number.
- Every label stays in sight, clear of the tools, the hint, the panels, the plane and the other labels. Where an arrow runs out of the view or under a tool, its label stands where the arrow leaves the free part of the view.

What to look for: throw the Classic dart at 20 m/s and 5° by numbers, on a desktop and on a phone; all three labels show, the lift's at the edge where its arrow leaves the view. In a calm glide lift and drag together are as long as the weight, and drag divided by lift is the slope of the path. Where lift and drag start beside the centre of mass, the air turns the plane. Right after a hard throw the lift is several weights. In the hand, after the landing and during "Throw it 20 times" no arrows show.

### After the landing

A result card shows distance and time, one sentence of what happened, and one tip. Its buttons:

- "Throw again" puts the plane back into the hand, set up as before, and throws nothing. A click on the plane does the same.
- "Slow-motion replay" plays the flight again.
- "Change the plane" opens the step where the tip can be followed.
- "Hide" takes the card away; "Show the result" brings it back.

The timeline floats as a card at the bottom of the view: a play button and a slider with a mark for each event of the flight. Drag the slider to any moment, or hold Shift and drag sideways anywhere in the view: the width of the view is the whole flight ([D119](interface/README.md#d119-shift-and-a-drag-sideways-scrub-the-flight)). The card says so in a short line; on a touch screen it leaves that line out, and the slider is the way. In the replay, "Slow motion" switches the speed and "Back to the result" closes it.

The tools stand at the foot of the throw panel and stay in place while the panel scrolls; on a phone they stand at the top left of the view. "Repeat the throw" ("Repeat") throws the last throw once more, a little different each time, as a hand does. "Throw it 20 times" ("20 throws") throws twenty with small changes and draws all paths; its card gives the range of distances.

In a narrow desktop window the hint at the top of the view takes two or three lines, so that it shows whole. Known to look wrong: on a phone the mark of the landing spot can show through the hint ([row 149](WEAKNESSES.md#the-list)), and with the sheet open the result card covers the plane ([row 153](WEAKNESSES.md#the-list)).

### Simulation: paper bends, stiffness

The button "Simulation" at the right of the panel's title (on a phone beside "Set the throw by numbers") opens a small section with two controls. It is closed at every start.

- "Paper bends" lets the wings give way under the air ([D73](interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)). It is off at every start. To compare: throw, then with the result still on screen flip the switch and press "Repeat the throw". The same throw flies with the other paper. The card says how far the paper bent at a fold and between the folds, for example "Bending paper: bent up to 4° at a fold, 9° between folds."; a blank sheet, which has no fold, says only "bent up to 68°". The flight panel's "Bent up to" shows the larger of the two numbers, so it agrees with the card. The picture still draws each piece of paper between folds flat. Both papers fold up by the same rule, so where they differ, the paper is the reason. A bending flight in the browser plays at about 28 frames a second ([row 73](WEAKNESSES.md#the-list)).
- "Stiffness" sets how stiff the paper is, from a quarter of copy paper to four times copy paper. When you let go, the program works the plane's bending out anew (natively about a second) and finds the mark "can fold up" again. Softer paper bends further and folds up at slower throws. The session journal writes the stiffness of each throw that is not copy paper, and the kept plane's `paper-cli` call names it (`--stiffness 0.25`), so the throw flies again outside the program.

### What flights to expect

- Flights are shorter and steeper than real ones: a firm throw lasts 2 to 3 seconds ([row 68](WEAKNESSES.md#the-list)).
- The Stable, The Basic and the Heavy-Nosed Plane roll off when released a few degrees crooked ([row 69](WEAKNESSES.md#the-list)).
- A blank sheet flies like a stiff board ([row 27](WEAKNESSES.md#the-list)). Stiff, it can end falling nose first along its own plane, almost straight down. Bending and thrown hard, it can rear up and slide back tail first. With "Paper bends" on, its card says how far the paper bent, but it is drawn flat: the picture moves the sheet as one flat piece. The reasons are in [blank-sheet.md](flight/blank-sheet.md).

## Saving and opening planes

The menu (≡ at the top right) holds the saving entries; the design is in [saving.md](interface/saving.md).

- **"Save as a copy"** puts the plane on your shelf "My planes". A dialog asks for its name: type it and press Enter, or Escape to cancel. An empty name or a name already on the shelf is refused with a sentence under the field. A notice says "Added “…” to My planes." The first "Save" of a new plane does the same.
- **"Save"** or Ctrl+S saves a saved plane again without asking. The top bar shows the plane's name, with ", changed" while it has unsaved changes. "Rename" renames it.
- **The plane in work is kept by itself.** Close the window or the tab and start again: the plane and the step are back. Natively, "Quit Paperplane" (the last entry of the menu) does the same, and with unsaved changes it says first what is kept.
- **In the gallery**, "My planes" shows each saved plane with a picture. Its page has "Rename", "Duplicate", "Save to a file" and "Delete".
- **"Save to a file"** writes a `.paperplane` file that you can send to someone. Natively it opens the system's save dialog, which proposes the plane's name and starts in `Documents/Paperplane` if that folder exists, else in `Documents`. Choose a folder and save: the notice says "Wrote “…” to the folder …". "Cancel" writes nothing. In the browser the file is a download.
- **"Open a file"** in the gallery opens a plane file again. Natively it opens the system's open dialog, which shows `.paperplane` and `.ron` files. The plane goes onto "My planes" and opens in the Fold step. You can also drop the file onto the window. In the browser it opens the browser's file picker.

Where no dialog can be shown, the program says "Paperplane could not open a file dialog here, so it wrote “…” to the folder …" and offers "Show the folder" ([D127](interface/saving.md#d127-natively-a-plane-file-goes-through-the-systems-file-dialog)).

Known: two windows or tabs share one plane in work, so save a plane before you close a second window ([row 84](WEAKNESSES.md#the-list)).

## Other

### The menu

The menu holds "Choose a plane", the saving entries, "Session log", "About Paperplane", and natively "Quit Paperplane". On a desktop its button shows the name of the plane in work.

### The planes

The gallery holds the blank sheet and eight planes: Classic dart, Nakamura lock, The Stable, The Basic, Heavy-Nosed Plane, The Champ, Suzanne and Front Four. `cargo run -p paper-app -- --planes` lists their names for `--plane`.

The Zero Fighter, Takuo Toda's plane, is no plane of the gallery yet ([row 146](WEAKNESSES.md#the-list)). Open its fold program with `cargo run --release -p paper-app -- --program crates/paper-fold/tests/corpus/zero_fighter.ron` and walk through its steps in the step list. Its nose lock is an approximation ([row 147](WEAKNESSES.md#the-list), [zero-fighter.md](folding/zero-fighter.md)).

A plane's crease pattern can be written as a FOLD file, which origami programs read: `cargo run --release -p paper-cli -- --preset classic_dart --export-fold dart.fold`.

### The session log

Paperplane keeps a log of each session on your machine: what you did and what the program answered. Nothing is sent anywhere. The menu entry "Session log" says where it is; how to read one is in [session-log.md](architecture/session-log.md).

- Natively: one folder per session in `~/.local/state/paperplane/sessions/`; "Show the folder" opens it. To point us to a moment, give the time of day or what you did ("the third throw").
- In the browser: the log stays in the tab until you close it. "Download the session log" saves it as one file.
- Switch it off: start with `--journal off`, or set `PAPERPLANE_JOURNAL=off`.

### Measure your own paper

The bending model is checked against real paper: a sheet over a table's edge and a coin on a dart's wing, with household things. The steps and a form are in [measurements.md](flight/measurements.md).

### What to tell us

- Where you did not know what to do next, on the fold screen above all.
- Whether a mirrored fold does what you expect.
- Whether a flight looks right next to a real plane of the same kind, thrown the same way.
- Anything that looks wrong, is cut off, or is too small to hit on a phone; and the frame rate on your machine.

## A walk-through of ten minutes

Fold the classic dart from a blank sheet by dragging, shape it, throw it, save it to a file and open it again. Leave "Mirror" on.

1. In the gallery, open "Blank A4 sheet" and press "Open this plane". The Fold step shows the flat sheet.
2. Press 3 and C ("Two points", "Crease"). Click the middle of the bottom edge, then the middle of the top edge, and press "Crease". A guide line runs down the centre.
3. Press 1 and V ("Point to point", "Valley"). Drag the upper left corner onto the centre crease, 105 mm below the top, where the hint names "the end of a crease". Let go: the line waits with its preview.
4. Press "Fold both sides". Both top corners lie on the crease; the step list has a row "Valley folds, both sides".
5. Drag the lower end of the new slanted left edge onto the centre crease, a little below the middle of the crease, where the landing snaps to a yellow dot. Let go, then press "Fold both sides". The slanted edges lie on the crease.
6. Press 3 ("Two points"), click the bottom and the top end of the centre crease, and press "Fold". The plane is folded in half.
7. Press 2 ("Edge to edge"). Drag the long slanted edge of the upper wing onto the folded centre edge at the bottom, and press "Fold both sides". One wing folds to the front, the other to the back. The step list now has five rows.
8. Press "2 Shape". Set "Wing angle" to 90°: the wings stand level.
9. Press "Bend a corner". Click a point on the rear edge of one wing about 4 cm from its outer corner, then a point on the outer edge about 1.5 cm in front of that corner. Press "Bend", then set "Bend 1, both sides" to 4°. The rear corners of both wings bend up.
10. Press "3 Throw". Drag the head of the arrow at the plane a little longer, then click the plane. The dart flies, and the result card shows distance and time.
11. Open the menu and choose "Save to a file". In the system's dialog choose a folder and save. The notice says "Wrote “…” to the folder …".
12. Open the menu and choose "Choose a plane", then press "Open a file" in the gallery and choose the file you saved. If the program asks about unsaved changes, press "Open". The dart goes onto "My planes" and opens in the Fold step, with its five rows.
