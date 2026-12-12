# Try it

How to start the program and what to try first. For the owner and for anyone who tests it. State: 2026-12-12, after bundles 10 and 11: new in the evening build are the corner bend marked on the shaped plane and five smaller points of the fold and throw screens (item 7.6); the Zero Fighter's fold program can be opened (item 7.7); the fold tools "Align" and "Squash" and the choice where a tip opens came the same day (item 7.4), with the fixes of their two fix rounds; before them came bundle 5 with the throw loop, the rule for reverse folds, and the message for a window that is too small. The list of what is known to be weak is at the end, so that you do not report what is already known.

Back to the [documentation hub](README.md). Report what you find in any form; every remark gets a row in [REQUESTS.md](REQUESTS.md).

## Start it

### As a native program

1. In the repository root, run `cargo run --release -p paper-app`. The first build takes a few minutes. A window opens with the plane gallery.
2. To open a plane directly, add options after `--`, for example `cargo run --release -p paper-app -- --plane blank_sheet` or `-- --plane nakamura_lock --step throw`. All options: [paper-app README](../crates/paper-app/README.md#native-program).

### In the browser on this computer

1. Check that the build tool is there: `trunk --version` prints a version. If not, install it with `sudo pacman -S trunk`.
2. In the repository root, run `trunk serve --release`. When the build is done it prints the address it serves on, `http://127.0.0.1:8080`.
3. Open `http://127.0.0.1:8080` in Chromium or Firefox. The page says "Loading" and then shows the gallery.
4. To see which graphics path the browser took, open the menu (top right) and choose "About Paperplane". A line such as "Draws with WebGPU on NVIDIA GeForce GTX 1650." names the path and the graphics adapter. If it ends with "without the graphics card", the browser draws on the CPU; the program then also shows a warning line by itself.

### On a phone

1. Connect the phone to the same network as the computer.
2. On the computer, run `trunk serve --release --address 0.0.0.0`.
3. Find the computer's address with `ip -4 addr show scope global` (for example `192.168.1.10`).
4. On the phone, open `http://<that address>:8080`. The gallery appears in the narrow layout. Hold the phone upright: Paperplane needs at least 348 by 624 points (or 320 by 684), as on an iPhone 17 or a phone of similar size. On its side a phone fits in the browser only if it is 828 points wide inside its notch and at least 388 high, which of today's iPhones only the Pro Max size reaches, and only with Safari's bar collapsed; every other phone on its side says "Turn the phone upright". On a smaller screen it shows one sentence that says what to do instead.

Over plain `http` from another device a browser offers no WebGPU, so the phone uses WebGL2. That is expected.

## The session log

Paperplane keeps a log of each session on your machine: what you did and what the program answered. Nothing is sent anywhere. The menu entry "Session log" says where it is. How to read one: [architecture/session-log.md](architecture/session-log.md).

- Native program: one folder per session in `~/.local/state/paperplane/sessions/`; "Show the folder" opens it. To point us to a moment, give the time of day ("about 14:30") or what you did ("the third throw"). The newest 30 sessions stay.
- Browser and phone: the log stays in the tab until you close it. "Download the session log" saves one file; send that file. On a phone the file is in Downloads (Android) or in the Files app (iPhone).
- Switch it off: start with `--journal off`, or set `PAPERPLANE_JOURNAL=off`.

## A first round, ten minutes

1. **Gallery.** Click a plane's card. Its page opens with a picture you can turn, five fixed views, its facts and its fold steps. Check here whether a plane looks crooked. New on 2026-12-11: the large button "Open this plane" takes the plane into work, and the step tabs at the top (Fold, Shape, Throw) now open the plane on the page, not the one you had before. If your plane has changes that are not saved, the program asks first and offers "Save mine first".
2. **Watch a plane being folded.** On the plane's page press "Fold it step by step". In the Fold step, select rows in the "Steps" list or use the arrow keys to walk through the folds.
3. **Fold your own.** Open "Blank A4 sheet" from the gallery.
   1. With the tool "Point to point", drag a corner of the sheet onto another point. Round marks show the points a fold can use. While you drag, the fold line and the paper that will move are shown. The tools stand as buttons at the top of the view, and a note under them says what the tool in force does: in "Point to point" the crease runs halfway between the two points, not through them. For a line through both points, use "Two points".
   2. Let go on a mark, then press "Fold" or Enter. Escape lets go of the line. With "Mirror" on, a fold on one side is made on the other side too, as one step.
   3. Try "Edge to edge" (drag an edge onto another edge or crease), "Two points" (click two marks), and "Free" behind the button "Advanced". The keys 1 to 5 choose the tool (with a mouse each button shows its key in its corner), V, M and C the kind of line ("Valley", "Mountain", "Crease"); every button's tip names its key. Enter folds also right after you pressed a tool button with the mouse.
   4. For a fold at a measure, such as 20 mm from an edge: with "Two points", click on an edge where no mark is. A card shows the distance in millimetres; type the number you want.
   5. "Turn over" shows the paper from the other side. When a fold could move different flaps, a list offers them by size.
   6. Try a fold that paper cannot do, for example through a thick stack of layers. The program refuses and says why at the place.
   7. Use undo and redo (top right), and delete a step in the list.
   8. Tucks and reverse folds (button new on 2026-12-11, named "Other folds" since 2026-12-12): the button "Other folds" stands in the top row from the start. It is grey while no line waits, and its tip says why. Draw a line as for a fold, then press the button or the key T. The list "What the line does" offers a tuck (the flap slides under the layers above it) and an inside or outside reverse fold (the tip of a flap folded in two turns in between its layers, or around them). A move that paper cannot make for this line is grey and says why. Paper that goes under other paper is previewed as a dashed outline. To try a reverse fold: fold a blank sheet in half, then draw a slanted line across one corner of the folded edge.
   9. New on 2026-12-11, the crease pattern large: click the small "Crease pattern". It opens over the view; the wheel or two fingers zoom it, a drag moves it, "Close" or Escape goes back. It shows the pattern and changes nothing; undo and redo still work behind it.
4. **Shape.** Press "2 Shape". Move the sliders to open the wings and the keel. Bend a corner of the trailing edge up with "Bend a corner". New on 2026-12-11: point at a slider, drag it or reach it with Tab, and the plane shows the fold it moves in yellow (the sliders of bent corners show nothing yet).
5. **Throw.** Press "3 Throw".
   1. Aim and hold: press on the hall where the throw should go and hold to charge; move to correct the aim, let go to throw. A pointer that only moves over the hall aims nothing. Escape or the right mouse button cancels. A drag with the right button turns the view, the wheel zooms. A throw by hand is never exact: the card states what was really thrown.
   2. "Set the throw by numbers" in the throw panel: set speed and angles, press "Throw".
   3. After the landing, read the result card. "Throw again" puts the plane back into the hand and throws nothing. "Repeat the throw" in the tool row ("Repeat" on a phone) throws the last throw once more, a little different each time, as a hand repeats a throw. Try "Slow-motion replay" and "Throw it 20 times" too.
   4. New on 2026-12-11: a red mark "can fold up" on the speed slider. It is the slowest speed at which a test throw at the set angle folded the plane up. The program finds it by test throws in the background; meanwhile a line of the throw panel says "Looking for the speed it can fold up at." Nothing in the panel moves when the line goes or the mark comes. Only The Basic and The Stable have such a mark. A throw in the first second after a plane enters the Throw step waits with "One moment" and then flies.
6. **Save your plane.** New on 2026-12-10; naming new on 2026-12-11.
   1. With a plane open, choose "Save as a copy" in the menu (≡ at the top right); the first "Save" of a plane that is not saved yet does the same. A dialog asks for the name, with one filled in and selected: type a name and press Enter, or Escape to cancel. An empty name, or one that a saved plane has already, is refused with a sentence under the field. A line under the top bar says "Added … to My planes.", and the top bar shows the plane's name.
   2. Fold something more. The name gets ", changed". "Save" in the menu, or Ctrl+S, saves it without asking again.
   3. "Rename" in the menu of the Fold, Shape and Throw steps renames the saved plane you work on, as on its page.
   4. Close the window or the browser tab and start again. The plane and the step you were on are back. Natively, "Quit Paperplane" does the same: it is the last entry of the menu and a button on the start screen. With unsaved changes it first says that Paperplane keeps them for the next start; "Quit" confirms. The window's close button keeps the plane too and asks nothing. The browser has no quit button.
   5. In the gallery, "My planes" shows each saved plane with a picture. Its page has Rename, Duplicate, "Save to a file" and Delete.
   6. "Save to a file" writes a `.paperplane` file: natively into the folder `Documents/Paperplane` (the notice offers "Show the folder"), in the browser as a download. "Open a file" in the gallery opens one again; natively you can also drop the file onto the window.
7. **New on 2026-12-12.**
   1. Make the window very small: narrower than 320 points, or lower than 300. One sentence replaces the screens: "Make the window larger: Paperplane needs more room." Make it larger again: the screen is back as it was, with your plane. Try it in the middle of a drag: the drag ends and nothing is folded or thrown.
   2. A reverse fold now reads from the paper where the tip opens, so one line gives one fold. Where paper cannot do it, the refusal says why and marks the paper: "The marked flap holds the tip shut. Unfold it first." or "This tip can open at more than one of its folds. Choose another line, or fewer flaps." Planes folded before fold as before.
   3. In a very narrow throw panel (a phone 320 points wide) the switch "Set the throw by numbers" reads "By numbers", so that it fits beside "Paper bends".
   4. **Align and squash.** With a mouse and keyboard; a test in the repository does these steps through the screen (`the_try_it_steps_of_align_and_squash_work_as_written`).
      1. Open "Blank A4 sheet" and switch "Mirror" off (the right end of the top row): the folds here are of one side. With Mirror on, a fold whose mirror image paper cannot make is refused, and the hint says to switch Mirror off.
      2. Press 4 (or "Advanced", then "Align"). Each button of the top row shows its key in its upper right corner.
      3. Click the lower left corner. It turns yellow, and the hint line says what follows. Drag the lower right corner onto the left edge and let go there. One fold line waits: through the first corner, with the second corner landing on the left edge. Press Enter to fold.
      4. Press Ctrl+Z to unfold it. Press 3 ("Two points") and C ("Crease"), click the lower left and the upper right corner, and press Enter: the diagonal is creased. Press V and 4 to fold with "Align" again.
      5. Drag the middle of the left edge onto the diagonal crease, then drag the upper left corner onto the right edge. Two lines fit both picks; they show in pencil, and the hint says so. Move the mouse to make one bold, or press 4 for the next; click it or press Enter to take it, then Enter folds. "Cancel" or Escape leaves the choice.
      6. Press Ctrl+Z twice. Press 1 ("Point to point"), drag the lower left corner onto the upper left corner and press Enter: the sheet is folded in half. Press 3, click the middle of the folded edge and the upper left corner. Press T ("Other folds") and choose "Squash": the flap opens and is pressed flat on the line. Enter makes two steps, and one Ctrl+Z takes both back.
      7. A tip that opens at more than one of its folds: choose "Open a file" in the gallery and open `crates/paper-app/tests/programs/sky-king-nose.paperplane` from the repository, the Sky King before its squash. Switch "Mirror" off again if it is on. Press 3 and click the two ends of the crease of step 11 (a short line, 27 mm long), press T and choose "Squash". Yellow dots mark the three folds it can open at; two of them share a dot, which shows a 2. Point at a dot or press on it to see its fold (a second press on a dot of two shows the other), or press the arrow keys; Enter or "Fold" folds the one shown.
      8. Fixed since bundle 9, and worth a try: with "Mirror" on, a pair made with "Align" now gets its second fold from a search of its own; a reverse-fold step that no longer fits after an edit of an earlier step says that its fold moved and offers "Choose the place again"; on a phone held on its side and in a low window the list "What the line does" lies in columns, shows all five entries and no longer scrolls (while it is open it may cover the row of the line's buttons; Escape or a press outside closes it).
      9. Still known in these tools: with "Mirror" on, the program in rare cases finds no second fold although one exists, and then says "The program found no single fold that makes…" (weakness 139); a squash is two rows of the step list, and after an edit that moves its hinge the first row can read "reverse fold" (weakness 129).
   5. **The crease pattern as a file**, from a terminal: `cargo run --release -p paper-cli -- --preset classic_dart --export-fold dart.fold` writes the dart's crease pattern in the FOLD format, which origami programs read.
   6. **New in the evening build** (bundle 10).
      1. Open "Classic dart" and press "2 Shape", then "Bend a corner". The plane stays in its shape and the view does not move. Click two points on the edges of one wing near its rear corner: a green dashed line shows on the plane, the corner beyond it is shown bent, and the hint line says what bends. "Bend" makes it.
      2. Switch "Mirror" off and mark the same line on the left wing, then on the right wing: the wing you mark it on is the one that bends, and the green line lies only there. "Flaps" offers the other wing. With "Mirror" on, the mirror line shows on the plane while you lay the line.
      3. A click beside the plane says so in the hint line. Known: a typed measure (press on an edge between two marks) is taken only by a press on the plane itself.
      4. Open a plane with a keel, for example "Suzanne", press "2 Shape", open the keel with its slider and set it back to where it was. The name no longer gets ", changed".
      5. In the Fold step, click or tap a grey button, for example "Other folds" before a line waits. The hint line says why the button is off, until your next press or key. On a phone this is the only way to read the reason.
      6. Open "The Basic", press "3 Throw", switch "Set the throw by numbers" on, leave "Paper bends" off, set the speed to 25 m/s and throw. The plane folds up in the air; it now lies on the floor folded up, and the replay ends with it folded up. In the air stiff paper is still drawn unbent, so the fold appears in one step.
      7. On the Throw step of the "Classic dart", read the line under the speed slider: where a plane loops only above the slider's top it now reads "Up to 25.0 m/s it does not loop." and names no speed that cannot be set.
   7. **The Zero Fighter**, Takuo Toda's record plane of 29.2 s, folded from A5 ([folding/zero-fighter.md](folding/zero-fighter.md)).
      1. Run `cargo run --release -p paper-app -- --program crates/paper-fold/tests/corpus/zero_fighter.ron`. The folded plane opens in the Fold step. Select rows of the list "Steps" from the top to watch the book's twelve steps, 29 folds of the program. The panel says "Not symmetric: fold 17 has no partner"; that is true, the nose lock lies to one side.
      2. Press "2 Shape" to see the wings and the two fins opened, then "3 Throw". The line under the speed slider says that it glides when thrown at 4.0 to 10.6 m/s. This program has no bend at the rear of the wings, so it glides faster and steeper (6.3 m/s, 3.0 m forward for each metre it sinks) than the trimmed plane.
      3. The trimmed plane, as a plane of the gallery, is not on `main` (weakness 146). A preview program made from its branch on 2026-12-12 is `target/preview/paperplane-zero-fighter` in the repository folder of the machine it was built on; start it and choose "The Zero Fighter". In the model it glides 3.9 m forward for each metre it sinks, at about 4 m/s.
      4. Known: the nose lock is an approximation of the book's step 9.2 (weakness 147), the plane is drawn with a thick roll at its nose (62 layers), and three steps of the click list on the Zero Fighter page cannot be made by hand on the fold screen yet (weakness 145).
8. **A classic dart by hand**, if you want a full test of the fold screen: fold the sheet in half along its length and open it again (a "Crease" along the centre line), fold both top corners to the centre line, fold the new slanted edges to the centre line, fold the plane in half, fold each wing down. A test in the repository does exactly this through the screen and gets the same plane as the preset.

## What we would like to hear

- Is folding by dragging points clear without an explanation? Where did you not know what to do next?
- Does a mirrored fold do what you expect, also for wing folds on a plane that is already folded in half?
- Is "aim and hold" fun? Is the charge too fast or too slow?
- Do the flights look right? A real plane to compare with helps most: fold a Nakamura lock or The Basic from paper, throw it, and say what differs.
- Anything that looks wrong, is cut off, or is too small to hit on the phone.
- Frame rate, fan noise, CPU and GPU load on your machine and in your browsers.

## Compare stiff and bending paper

In the Throw step, switch on "Paper bends" (top right of the throw panel; on a phone in the Throw tab, beside "Set the throw by numbers"). After a moment the wings give way under the air. A throw can fold the plane up with either paper; the mark "can fold up" on the speed slider says from which speed on. Throw, then, with the result still on screen, flip the switch and press "Repeat the throw" in the tool row: the same throw flies with the other paper. The card says how far the paper bent. The switch is off at every start.

Both papers fold up by the same rule: a part turns more than 45° at its fold for longer than 0.04 s. So where the two differ, the paper is the reason, not the rule.

What we would like to hear: which of the two flies more like your real planes, and for which plane the difference surprised you.

## Measure how far a paper dart bends

The throw screen can fly a plane whose paper bends. Nobody has measured how far a real paper dart gives way, so the model is checked against your dart: a sheet hanging over a table's edge measures the paper's own stiffness, and a 1-cent coin on the wing of a classic dart, its keel held between two upright books, measures how far the wing gives. It needs only household things: coins, a ruler, two books, a rubber band and a phone.

The steps for the next round, with drawings and a form to fill in, and the evaluation of the readings of 2026-12-11 are in [measurements.md](flight/measurements.md).

## Known to be weak on 2026-12-12

Work on these is running or planned; see [STATUS.md](../STATUS.md).

| Area | What |
|---|---|
| Flight | Flights are still shorter than real ones: a firm throw lasts 2 to 2.7 s, and planes come down on a path of 14° to 22° where good paper gliders reach about 11°. A glide often ends 30° to 40° down, because two seconds are not enough to settle. The Basic thrown hard (12 m/s) pitches into the floor after 3.5 m. |
| Flight | The Stable, The Basic and the Heavy-Nosed Plane roll over or turn away when released a few degrees crooked. The model says why (the keel pushes sideways ahead of the centre of mass); whether real ones do the same is not known: a throw of a real one would tell. Record throws (Suzanne's 69 m) are out of reach: they need the paper to flex. |
| Fold screen | An earlier step's line cannot be changed, only deleted and folded again. The old bottom bar still stands under the view, with the hint line only. "Bend a corner" now keeps the plane in its shape: the bend line is marked on the plane. With "Mirror" off the wing you mark the line on bends; the green line shows which, and "Flaps" offers the other wing. |
| Fold screen on a phone | A screen below the smallest size (for a finger the sizes run from 320 by 684 to 828 by 388 points) shows one sentence in place of the screens ([D111](interface/README.md#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing)); on its side only the largest phones fit. A tap on a grey button puts its reason in the hint line, since a finger does not show the tip. |
| Look | Beside a crease that is pressed flat, a whole triangle of the paper is shaded dark, also where no layer lies on it. While a fold turns, the turning flap is drawn thicker by itself and meets the pile only when it lies flat. New on 2026-12-12: folded layers hang on each other at their creases, so the keel's walls touch and wings are drawn as one surface; a groove shows along the centre crease, which thick folded paper has, but it is as wide at the tail as at the nose (real paper: narrow at the tail, wide at the nose). |
| Throw screen | No force arrows, in flight or in the replay: they are designed ([D115](interface/README.md#d115-arrows-for-weight-lift-and-drag-show-why-the-plane-flies-as-it-does)), not built. A click on "Throw it" within 0.3 s of opening a plane still waits up to half a second in the browser. The mark "can fold up" takes up to half a minute to find (The Stable); the program stays usable meanwhile. On a slow machine one frame in a plane's first second on the Throw step can wait for up to half a second. |
| Tucks and reverse folds | Left out for now: sink folds. A squash shows as two rows of the step list, and the list does not call it a squash; deleting its second row leaves the flap opened. A reverse fold cannot be opened in the Shape step. No plane with winglets or tip fins can get an elevator: the fold engine refuses a bend that ends on an opened fold. The preview of a reverse fold shows only arrows and dashed outlines. A fold line that runs a hair (under a hundredth of a millimetre) beside an older guide line is refused and the program offers the guide line itself. |
| Saving | Where Paperplane does not keep the plane in work (a start with `--plane` or `--step`), the window's close button asks nothing and unsaved changes are lost; "Quit Paperplane" asks. A first save that the store refuses closes the name dialog and the typed name is gone. Two tabs or windows on the same planes share one "plane in work": the next start opens the plane of the one that wrote last, so save a plane before you close a second window. Two changes of the same plane at the same instant in two windows can lose one of them. |
| Tests | The browser test of a throw by aim and hold holds the press by the clock and can fail on a loaded machine though the program is right. Some tests of bundle 4 show less than their names say. |
| Session log | A session of the browser keeps the files of the last 100 throws and refusals only. |
| Not built | Story mode, sound, Steam. |
| Bending paper | In the browser a bending flight plays slower than a stiff one (about 28 frames a second). The air does not see a tab that bends, so the trim change from that (about 0.9° at 20 m/s) is missing. Bending flights overstate the bending by 10 % to 20 % against the model the coin measurement checks. The 45° at which a plane counts as folded up is a limit of the model, not a measured value. The Heavy-Nosed plane's sideways path cannot be trusted with either paper. In the browser, the first time a plane enters the Throw step one frame takes 0.3 to 0.5 s, because the rule for folding up needs the bending model. The mark "can fold up" is found for the angle that is set, by test throws 1 m/s apart; a throw with a larger error than usual, or in a range narrower than 1 m/s, can fold up below it, and the mark then goes down. Whether The Basic with bending paper folds up where a real one does (from 17 m/s thrown 45° up; at 10 m/s, 10° up, only when thrown 3° crooked) is doubtful: its ending changes with small changes of the throw. |
| Shadows and fold shade | The shadow of a plane that turns high in the hall (above 3 m) changes its darkness from frame to frame. While a flap that was pressed flat opens, the shade under it stays for the first 0.3°. A face keeps the shade of at most four folds that close onto it. |
