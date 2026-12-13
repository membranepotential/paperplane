# Interface: the fold gesture

**A design that is not built.** Written 2026-12-13 for [request 180](../REQUESTS.md#r180). Step [B3](../ROADMAP.md#step-b3) of the roadmap builds it, after the stored moves of step [B2](../ROADMAP.md#step-b2) ([D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps)). Until then the fold screen has five line tools, as [the interface page](README.md#folding-by-hand) describes them.

Today the player first chooses a tool that is named for how a line is constructed ("Point to point", "Edge to edge", "Two points", "Align", "Free"), and then acts on the paper. A folder does not think of constructions. A folder takes paper and lays it somewhere, or folds along a line that is there. The owner's test showed the gap: clicks on two points folded the sheet across where he expected a crease through them ([weakness 13](../WEAKNESSES.md#w13)), he did not understand "Align" ([request 180](../REQUESTS.md#r180)), and he asked for "a tool" for dragging a corner to the crease ([request 173](../REQUESTS.md#r173)).

This design has no line tools. What the pointer does says what is meant:

- **A drag lays paper.** Press a corner or an edge, carry it, and let go on a corner, a crease or an edge. The fold is the one that lays the taken part there.
- **Two taps draw a line.** Tap two points: the fold runs through both.

![The three pairs of the drag, and the line by two taps](figures/gesture-pairs.svg)

The outcome in short:

- The top row holds five buttons: "Valley", "Mountain", "Crease", "Other folds" and "Mirror". The four tool buttons, "Advanced" and the keys 1 to 5 leave the screen; a setting shows them again as an optional row of line tools (owner, 2026-12-13, see [what goes and what stays](#4-what-goes-and-what-stays)).
- A fold made by a drag or by two taps waits with its preview until "Fold" makes it, as every line does today ([D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)).
- Tuck, reverse fold and squash stay one small choice at the line that waits, in "Other folds" ([D120](README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs)). New: the button carries a yellow mark when the line can make more than a plain fold.
- One gesture and one press of "Fold" make one move of [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps): one row of the step list, one undo.
- The left panel shows every value of the fold in a block "This fold". The buttons in the view are second handles on these values ([request 181](../REQUESTS.md#r181)).
- Of the 107 steps of the eight presets and the Zero Fighter, the drag makes 55 and two taps make 50. The last two are the Zero Fighter's squash, which this design reaches on paper and no test has proven. No step needs "Align". [Coverage](#5-coverage) lists every step.

Decisions on this page:

- [D132: A drag lays paper on a target and two taps draw a line](#d132-a-drag-lays-paper-on-a-target-and-two-taps-draw-a-line)

Related: the fold screen as it is ([folding by hand](README.md#folding-by-hand), [D88](README.md#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view), [D89](README.md#d89-tucks-and-reverse-folds-are-reached-from-a-button-that-is-always-there), [D112](README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments), [D113](README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which), [D120](README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs), [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)), what the fold screen decides for the player ([D27](../folding/README.md#d27-what-the-fold-screen-decides-for-the-player)), fold lines from landmarks ([D7](../folding/README.md#d7-fold-lines-are-defined-by-landmarks)) and from two alignments ([aligned lines](../folding/aligned-lines.md), [D108](../folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each)), the stored moves ([moves](../folding/moves.md), [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps)), mirrored folds ([D19](../folding/README.md#d19-mirrored-folds-are-defined-on-the-sheet)). Research: [books](../research/15-books.md), [folding](../research/03-folding.md), [prior art](../research/09-prior-art.md).
Back to the [interface page](README.md) or the [docs index](../README.md).

## Terms

These come on top of the terms of the [interface page](README.md) and of [aligned lines](../folding/aligned-lines.md#terms).

| Term | Meaning |
|---|---|
| **Marked point** | A point that the paper shows with a round mark: a corner, the end of a crease, a crossing of creases, the middle of an edge or of a crease. These are the landmarks of [D7](../folding/README.md#d7-fold-lines-are-defined-by-landmarks). The hint says "the corner" for a corner of the paper and "the point" for the others. |
| **Line of the paper** | An edge or a crease, as a piece between two marked points. An edge is an edge of the sheet or a folded edge. |
| **Drag** (new meaning) | The fold gesture: a marked point or a line of the paper is pressed, carried and let go. |
| **Taken part** (new) | What the drag carries: a marked point or a line of the paper. |
| **Target** (new) | What the taken part is let go on: a marked point or a line of the paper. |
| **Line by taps** (new) | The fold line through two points that the player tapped. It is the second way to give a line. |
| **Landing dot** | A yellow dot on a line of the paper. It marks a place where a carried point snaps to ([D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)), or where the second tap of a line snaps to. |
| **Line that waits** | A fold line that is chosen and previewed and not folded yet. Unchanged. |
| **Kind** | Valley, Mountain or Crease, the three buttons of the top row. Unchanged. |
| **Unit kind** (new) | What the line makes of its flap: a plain fold, a tuck, an inside reverse fold, an outside reverse fold or a squash. The list "What the line does" offers them. In the code this is `propose::Move` today; it becomes `UnitKind`, because `Move` is the name of the stored move of [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps). |
| **Move**, **unit** | What the player makes in one act, and what it makes on one side of the mirror line ([D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps)). |

## D132: A drag lays paper on a target and two taps draw a line

**Decision.** The Fold step has no line tools. A drag that starts on a marked point or on a line of the paper carries that part, and the target it is let go on fixes the fold line. Two taps on points fix the fold line through them. Both leave a line that waits, and "Fold" makes it one move of [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps). The kinds, "Other folds", "Mirror" and the line's row stay as they are. "Align" goes as a tool: three of its four constructions become landing dots of the drag and of the taps.

**Why.**

- **The pointer's act already says which of the two is meant.** Carrying means "this paper goes there". Tapping two points means "the line goes here". A tool button that has to be chosen first adds nothing but the chance to be in the wrong mode. That mode error is [weakness 13](../WEAKNESSES.md#w13): with "Point to point" in force, two clicks folded the sheet across.
- **It is how the books say it.** Their verbs are "fold the corner to the centre line", "fold the edge to the edge", "fold in half", "fold along the crease" ([books](../research/15-books.md)). The first three are a drag with a target. The fourth is a line that is there.
- **It is less on the screen, not more.** The owner asked that the folding aids add little UI ([request 134](../REQUESTS.md#r134)) and does not like the drop-down of "Advanced" ([request 161](../REQUESTS.md#r161)). Five buttons, one drop-down and five keys go; nothing comes in their place in the top row.
- **It keeps what works.** The corner carried onto a crease, with its dots, its words and the line that waits, is [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) as built and reviewed. This design gives the same drag to edges and removes the tool around it.

**What it rests on.**

- The owner's words in requests [173](../REQUESTS.md#r173), [180](../REQUESTS.md#r180) and [181](../REQUESTS.md#r181) and the record of his test in [weakness 13](../WEAKNESSES.md#w13).
- Review R36 of [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it): letting go must not fold. On a phone, 40 % of the places where a drag ended folded at once.
- The count in [Coverage](#5-coverage): read from the program files, not run.

**Cost.**

- A drag that starts on the paper no longer turns the view. The view turns with a drag beside the paper, as on a touch screen today.
- A click on a point, then a click where it lands, no longer lays the point there: two taps mean a line. Laying is always a drag.
- A free line at any angle, and the constructions O6 and O7 of [D108](../folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each), have no way on the screen ([what goes](#4-what-goes-and-what-stays)).

The rest of this page is the design: [the gesture in the player's words](#1-the-gesture-in-the-players-words), [the storyboard](#2-the-storyboard), [the rules](#3-the-rules-behind-it), [what goes and what stays](#4-what-goes-and-what-stays), [the coverage](#5-coverage), [the alternatives and the weak points](#6-alternatives-that-were-rejected-and-what-stays-weak), [the build plan](#7-the-build-plan-for-step-b3) and [the questions for the owner](#8-questions-for-the-owner).

## 1. The gesture in the player's words

**Laying paper (the drag).**

| | With a mouse | With a finger |
|---|---|---|
| What I take | I move over the paper. The corner or the edge that a press would take lights up yellow. I press it. | I put my finger on a corner or an edge. It lights up yellow, and a round lens above my finger shows what my finger hides. |
| Where I put it | I drag. A corner, a crease or an edge that comes near the pointer lights up: I can lay my paper there. | The same. The lens shows the target and its dots. |
| What I see while I carry it | The fold line in the dashes of its kind. The paper that would move, pale grey, in its new place. An arrow from where I took it to where it lands. With "Mirror" on, the same on the other side. Under the top row, one sentence in a folder's words: "The corner lands on the crease. The fold runs through the end of the crease." | The same. The grey paper lies around the lens. |
| A corner on a crease or an edge | The corner slides along the line with my pointer. Yellow dots on the line mark where a hand would stop. Near a dot, the corner snaps to it. | The same. |
| When I let go on a target | Nothing is folded yet. The line waits with its preview, and a row of buttons appears under the hint: "Fold", "Cancel", "Other side", "Flaps". "Fold" or Enter makes the fold. | The same. I tap "Fold". |
| When I let go beside every target | Nothing happens. The paper is as it was. | The same. |
| How I cancel | Escape while I drag, or I let go beside every target. "Cancel" or Escape for a line that waits. A new drag or tap replaces a line that waits. | I let go beside every target, or drag off the paper. "Cancel" for a line that waits. A second finger ends the drag. |
| How I turn the view | I drag beside the paper. | One finger beside the paper turns the view, two fingers move and zoom it, as today. |

**Drawing a line (two taps).**

| | With a mouse | With a finger |
|---|---|---|
| What I do | I click a point. It gets a yellow ring, and the hint says "Now click a second point: the fold runs through both. To lay this point somewhere, drag it." I click the second point. | The same with taps. The hint says "tap". |
| Which points | A marked point. Or any place on an edge or a crease: the point then sits at whole millimetres along it, and I can type its distance in the panel. | The same. |
| Along a crease | I click the same crease twice: the fold runs along it. The same for the edge of a flap that lies on other paper. | The same. |
| What I see | After the first click, the line follows my pointer from the first point. On the line under the pointer, a yellow dot marks where the fold would leave an edge at a right angle. After the second click the line waits, like the line of a drag. | After the first tap only the ring. After the second the line waits. |
| Which part moves | The smaller part. "Other side" turns that. | The same. |
| How I cancel | Escape, or a click beside the paper. | A tap beside the paper, or "Cancel". |

**After the line waits**, for both: "Valley", "Mountain" and "Crease" change its kind. "Other folds" changes what it makes of its flap. "Flaps" chooses the layers. "Mirror" says whether the other side is folded with it. The left panel shows all of this as values ([what the panel shows](#what-the-panel-shows)).

## 2. The storyboard

The pictures are drawings of the design, made by `figures/gesture-figures.py`. They are not pictures of the program. The fold lines and landings in them are computed for an A4 sheet. The red labels are remarks on the picture and are not part of the screen. The words of the hints are proposals.

### The classic dart from a blank sheet

Five gestures and five presses of "Fold" make the five moves of the dart ([a move, in one example](../folding/moves.md#a-move-in-one-example)).

**Move 1, the centre crease.** "Crease" is chosen. The left edge is carried onto the right edge. A crease moves no paper, so the preview is the line and an arrow.

![Dart, move 1: the left edge is carried onto the right edge, with Crease chosen](figures/gesture-dart-1.svg)

Two taps on the middles of the top and the bottom edge make the same crease.

**Move 2, both top corners.** "Valley" is chosen. A top corner is carried onto the centre crease. It snaps to the dot where the fold runs through the end of the crease. "Mirror" is on, so the other corner is previewed with it.

![Dart, move 2: a top corner is carried onto the centre crease, and the other side follows](figures/gesture-dart-2.svg)

The top edge carried onto the centre crease makes the same fold.

**Move 3, both slanted edges.** The slanted edge is carried onto the centre crease and let go. The picture shows the line that waits: the line's row is there, and the panel shows the fold.

![Dart, move 3: the slanted edge was laid on the centre crease; the line waits for Fold](figures/gesture-dart-3.svg)

**Move 4, in half.** A bottom corner is carried onto the other bottom corner. The fold runs along the mirror line, so it is made once, also with "Mirror" on.

![Dart, move 4: a bottom corner is carried onto the other bottom corner, which folds the plane in half](figures/gesture-dart-4.svg)

Two taps on the centre crease make the same fold.

**Move 5, both wings.** The slanted edge of the packet is carried onto the centre fold. The halves lie on each other, so the mirror image is the wing underneath, folded the other way ([D19](../folding/README.md#d19-mirrored-folds-are-defined-on-the-sheet)).

![Dart, move 5: the slanted edge was laid on the centre fold; both wings fold with one press](figures/gesture-dart-5.svg)

### A fold that needs the line by taps

A wing fold "40 mm from the centre fold" has no target to lay paper on. The first tap takes a point on the bottom edge, and 40 mm is typed in the panel. The second tap takes the dot straight across.

![A line by two taps: a wing fold 40 mm from the centre fold](figures/gesture-line.svg)

### A reverse fold

Two taps draw a line across the corner of a sheet folded in half. "Other folds" carries a yellow mark, because this line can make more than a plain fold. The list is the one of today.

![A reverse fold: a line by two taps across a folded corner, then a choice from Other folds](figures/gesture-reverse.svg)

### A squash

Two taps draw the hinge. "Squash" is chosen from "Other folds". The line waits, and "Fold" makes one move with one row, "Squash" ([D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps)).

![A squash: the hinge by two taps, Squash chosen from Other folds; the line waits](figures/gesture-squash.svg)

### A mirrored fold

One corner is carried onto the mark where two creases cross. With "Mirror" on, the other corner is previewed and folded by the same press. These are steps 5 and 6 of the Nakamura lock.

![A mirrored fold: one corner carried onto a mark, the other side made by the same press](figures/gesture-mirror.svg)

### The phone

Without the tools, the top row should fit a phone 390 points wide in one line, without the two list buttons of today. The build measures this ([round 4](#7-the-build-plan-for-step-b3)). The lens of [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) stays.

![The phone layout: the top row in one line, the hint, the lens over the finger](figures/gesture-phone.svg)

## 3. The rules behind it

### What can be taken

- **A marked point**, within the snap distance of today (12 points with a mouse, 20 with a finger).
- **A line of the paper**: an edge or a crease, where no marked point is nearer. Where edges lie on each other, the shortest is taken, and a second press at the same place takes the next, as today.
- **Nothing else.** A press on the face of the paper, away from marked points and lines, takes nothing, and the hint says "Take the paper at a corner or an edge." A point at a measure along an edge cannot be carried; it can be tapped.

A press that does not move is a tap. A press that moves is a drag. The slack between them is the one of today (`gesture::CLICK_SLACK`).

### The pairs of the drag

| Taken | Target | What is left to choose | The fold | Stored as ([D7](../folding/README.md#d7-fold-lines-are-defined-by-landmarks), [D108](../folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each)) |
|---|---|---|---|---|
| Point | Marked point | Nothing | Lays the point on the point. The line lies halfway between them. | `PointOnto` |
| Point | Line of the paper | Where on the line the point lands | The pointer chooses the place. The point slides in whole millimetres and snaps to the landing dots. | On a dot `Aligned` with "the point onto the line" and "through the marked point"; between dots `PointOnto` with the point at its measure. Both as [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) stores them. |
| Line | Line of the paper | Nothing | Lays the taken piece along the target piece. The line halves the angle between them, or lies halfway between two parallel ones. | `EdgeOnto` |
| Line | Marked point | Not offered | | |

A line is not laid on a point: one freedom would be left, and the pointer rests on the point and cannot choose. To bring an edge to a point, the player takes the middle of the edge, which is a marked point.

Under the pointer a marked point wins over a line while a point is carried, as today. While a line is carried, only lines are targets.

### The landing dots of a carried point

A point on a line leaves one freedom. The dots mark the places where a hand would stop:

- **The fold runs through a marked point** (a corner, a crease end, a crossing). This is the construction O5 of [D108](../folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each), and it is built ([D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)). The dart's corner fold is such a place.
- **No other dots.** The middles of edges give none, as today.

Between the dots the point lands under the pointer. The panel shows its distance along the line as a number that can be typed.

### The line by taps

| Taps | The fold line | Stored as |
|---|---|---|
| Two marked points, or points at a measure | Through both | `Through` |
| Two taps on one crease, or on one edge that lies on other paper | Along it | `Through` its two ends |
| A point, then the dot "square" on a line | Through the point, at a right angle to a line of the paper | `Aligned` with "through the point" and "the line onto itself" (O4) |

After the first tap of a point P, a line of the paper under the pointer shows at most two dots:

- where the fold from P would cross that line at a right angle;
- where the fold from P leaves P's own edge at a right angle, if P lies on an edge or a crease.

So "parallel to the centre fold, 40 mm from it" is one typed number and one dot, also where the far edge is slanted. Today the Zero Fighter's list of clicks asks the player to type 6.0104 mm for such a line ([its item 16](../folding/zero-fighter.md#fold-it-by-hand-on-the-fold-screen)).

A tap on the face of the paper, away from every line, takes nothing. So a stray tap starts no line.

### Several lines, or none

- **A point on a point** has one line.
- **A point on a line** has a line for every place of the target. The pointer's place chooses, and the dots are the special ones. There is no list of candidates and no key for "the next line", as "Align" has today.
- **A line on a line**: two lines halve the angle between two crossing lines. A piece of an edge has two ends, so the engine takes the line that lays the taken piece on the target piece (`EdgeOnto`), as "Edge to edge" does today.
- **No line**: two points at one place of the packet, or two lines that lie on each other, are no target for each other. They do not light up.
- **A line that the paper refuses** is shown as today: the preview turns red, the paper in the way is outlined, the hint says why, and "Use the nearest line that works" offers the nearest one.

### Valley and mountain, the flaps, the side

- **The kind** is the one chosen in the top row, Valley at the start. While a line waits, a press on another kind changes that line.
- **The side that moves** is the side of the taken part. For a line by taps it is the smaller side. "Other side" turns it.
- **The flaps** are suggested as today (as many as the engine accepts), and "Flaps" lists every choice the engine accepts.

Nothing in these three rules is new. They are [D27](../folding/README.md#d27-what-the-fold-screen-decides-for-the-player) and the [rules for all tools](README.md#folding-by-hand).

### Mirror

"Mirror" stays a switch in the top row, on at the start. It says how the next fold is made. The answer to the question that [the moves design left open](../folding/moves.md#what-the-one-fold-gesture-needs-from-this-type): it is both a switch and a value of each move.

- With "Mirror" on, a fold off the mirror line becomes a mirrored move, and the preview shows both sides while the paper is carried.
- A fold along the mirror line, or across it at a right angle, is made once.
- The block "This fold" shows the value as "Sides: Both sides" or "This side only". For a move that is made, the same row changes it, which replaces `Mirrored(u)` by `Single(u)` or back ([D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps)).
- Where the paper is not symmetric, the refusal and its words stay as they are.

### Tuck, reverse fold and squash

These are a small choice after the gesture. Where the flap lands is the same for a plain fold and for a reverse fold; only the order of the layers differs, and a pointer on a flat picture cannot show that. So the gesture gives the line, and the list gives the unit kind.

- **"Other folds" stays in the top row**, always on, with the list of [D120](README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs) and its key T.
- **New: the mark.** When a line waits and the engine accepts another unit kind than the plain fold for it, the button carries a yellow mark, and the hint ends with what the line can also be: "This line can also be an inside reverse fold: “Other folds”." The screen asks the engine about each unit kind once per line already ([D56](README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills)).
- **New: a refused plain fold names the way out on its button.** Where the plain fold is refused and one other unit kind works, the mark is there too, and the hint keeps today's sentence ("A tuck works here: …"). The line is never changed to another unit kind by itself ([D56](README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills)).
- **New: the squash can take its place from the drag.** A folded edge carried onto a crease or an edge through one of its ends is, read plainly, a fold along the line between them. Read as a squash, the target is the hinge and the taken edge is the folded edge where the flap opens. For this pair the entry "Squash" reads "The flap opens: its folded edge lands on the line." and stores the hinge and the place to open (`Squash::spine`). The dots of [D113](README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which) for a tip that opens at several folds are then not needed. This reading follows from [D109](../folding/fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has) (the first step of a squash is a reverse fold on the line halfway between the folded edge and the hinge); no test has tried it.
- A line by taps makes a squash as today: the line is the hinge.

### How a result is one move

| The gesture gives | In the stored move ([D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps)) |
|---|---|
| The line: a pair of the drag, or two taps | `LineSpec`, as the tables above say |
| The kind | `Step::Crease`, or the `Direction` of a fold, a tuck or a squash |
| The unit kind | `Unit::Step` with a fold, a tuck or a reverse fold, or `Unit::Squash` with the hinge |
| The flaps | `FlapChoice` |
| The place where a tip opens, if chosen | `spine` |
| "Mirror" | `Move::Mirrored(unit)` or `Move::Single(unit)` |

The preview is one call of `fold_move`. "Fold" appends the move. The step list gets one row, and one undo takes it back, also for a mirrored squash, which is four steps of the engine.

### What the panel shows

The left panel "Steps" gets a block "This fold" under the list (on a phone in the tab "Steps" of the sheet). It shows the line that waits. For a row of the list that is selected, it shows that move.

| Row | Shows | Can be set there |
|---|---|---|
| Takes, Lays it on (a drag) | "the corner", "the centre crease" | The distance along the target, as a number, where the point lies between dots |
| Line, Point 1, Point 2 (taps) | "through 2 points", each point as a mark or a distance | Each distance |
| Kind | Valley, Mountain, Crease | Yes |
| Does | The unit kind, with the list and the reasons of "Other folds" | Yes |
| Opens at | The place where a tip opens, where there are several | Yes |
| Flaps | The choice, with the list of "Flaps" | Yes |
| Sides | Both sides, This side only | Yes |
| Moves | The taken part, the other part | Yes |

Every button of the view sets a value that this block holds: "Other side" is "Moves", "Flaps" is "Flaps", "Other folds" is "Does", the kinds are "Kind", "Mirror" is "Sides". No value lives in the view alone ([request 181](../REQUESTS.md#r181)). The block keeps its height, with empty rows while no line waits, so that nothing in the panel moves ([D92](README.md#d92-nothing-moves-under-the-pointer)). For a move that is made, the first build shows the rows and lets the player change "Sides" and what the list offers today (turn, delete, choose again). Changing the line of an earlier move stays [weakness 39](../WEAKNESSES.md#w39).

## 4. What goes and what stays

**Changed on 2026-12-13 by the owner's answers.** The line tools do not go for good: they leave the screen and come back by a setting.

- **Off by default.** The fold screen shows no tool buttons; the drag and the two taps are the way to fold.
- **A setting "Line tools" shows an optional row** with the tools of today: "Point to point", "Edge to edge", "Two points", "Align" and "Free", with their keys 1 to 5. The owner: "they might be useful for debugging/trying out specific folds or designs."
- **"Align" lives in that row only.** It keeps every fold line the engine can build reachable from the screen (the constructions O6 and O7 among them), without a place among the everyday tools. The owner: "It's important that we can express a wide range (ideally all) of folds/moves. We already established that expressing all moves is impossible, but maybe we can get sufficiently general."
- A fold made with a line tool is a move like any other and waits for "Fold" as a line does.

Where the table below says "goes" for a line tool, "Align", "Free" or the keys 1 to 5, read: leaves the default screen, stays in the optional row.

| Part of the screen | What becomes of it | Why |
|---|---|---|
| "Point to point", key 1 | Merges into the drag: point on point, point on line | It is the drag of [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) |
| A click, then a click, to lay a point | Goes | Two taps mean a line through both points. This was the mode error of [weakness 13](../WEAKNESSES.md#w13) |
| "Edge to edge", key 2 | Merges into the drag: line on line | The same act with another taken part |
| "Two points", key 3 | Becomes the line by taps, without a button | The taps are free once laying is always a drag |
| "Free", key 5, and Alt for a free hand | Goes from the screen. `LineSpec::Free` stays in the engine and in files; the squash uses it | Every line across the paper meets two edges, so two taps at measures give it, and they can be repeated. No preset has a free line |
| "Align", key 4 | Goes as a tool | The owner did not understand it. O5 is a landing dot of the drag (built). O4 is a dot of the line by taps. O6 and O7 get no way on the screen: none of the nine planes uses them |
| The chooser of "Align" (lines in pencil, key 4 for the next) | Goes for new folds. Stays for "Choose the line again" of a stored step | The dots take its place. A stored step can still lose its line after an edit ([D112](README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)) |
| "Advanced" and its list | Goes | Nothing is left behind it ([request 161](../REQUESTS.md#r161)) |
| The keys 1 to 5 | Go | No tools |
| "Valley", "Mountain", "Crease", keys V, M, C | Stay | |
| "Other folds", key T, and its list | Stays ([D120](README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs)). Gets the yellow mark and the squash from a drag | It was rebuilt on 2026-12-12 after the owner's word, and it works with every line |
| "Mirror" | Stays, and becomes a value of each move as well | [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps) stores it per move |
| The line's row: "Fold", "Cancel", "Other side", "Flaps", "Use the nearest line that works" | Stays ([D88](README.md#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)) | |
| The note under the top row | Stays, with one text: "Drag a corner or an edge to where it should lie. Or tap two points: the fold runs through both." | One gesture set, so one note |
| The measure card in the view | Stays as a second handle. Its fields are rows of "This fold" | [Request 181](../REQUESTS.md#r181) |
| The lens on a phone, the landing dots, the words of [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) | Stay | |
| Turning the view by a drag on the paper | Goes. A drag beside the paper turns it | A folded packet has edges all over; a drag on the paper now means the paper |

## 5. Coverage

Every step of the eight presets (`crates/paper-fold/presets/`) and of the Zero Fighter (`crates/paper-fold/tests/corpus/zero_fighter.ron`), by the way this design makes it. Steps are numbered from 0 as in the files.

| Plane | Steps | Drag | Drag, with a typed number | Two taps | Two taps, with a typed number | Not proven |
|---|---|---|---|---|---|---|
| Classic dart | 8 | 0 to 7 | | | | |
| Nakamura lock | 11 | 0, 1, 2, 5, 6, 8 | | 3, 7 | 4, 9, 10 | |
| The Stable | 10 | 0, 1, 2, 7 | 4, 5 | 3, 6 | 8, 9 | |
| The Basic | 6 | 0 to 5 | | | | |
| Heavy-Nosed Plane | 11 | 0 to 5, 7, 8 | | | 6, 9, 10 | |
| The Champ | 13 | 10 | | 3 to 9 | 0, 1, 2, 11, 12 | |
| Suzanne | 10 | 0, 1, 2, 3, 7 | | 4, 5, 6 | 8, 9 | |
| Front Four | 9 | 0, 1, 2, 4 | | 3 | 5 to 8 | |
| Zero Fighter | 29 | 0 to 3, 6 to 11, 15 | | 4, 5, 12, 13, 14, 17, 20 to 22, 24 to 26 | 16, 23, 27, 28 | 18, 19 |
| **All** | **107** | **53** | **2** | **27** | **23** | **2** |

What the counts say:

- **The drag makes 55 of 107 steps.** These are the steps that a book words as "fold this to that": centre creases, corners and edges to the centre line, folds in half, the wings of the dart and of The Basic.
- **Two taps make 50.** 27 of them fold along something that is there: a crease made before, or the edge of a flap (the roof of the Nakamura lock, the roll of The Champ, the refolds of the Zero Fighter). 23 are lines that the book gives by a measure or by eye ("about two centimetres from the centre line"); they need one typed number each.
- **A number is typed for 25 steps.** No gesture can know a number that only the book knows.
- **No step needs "Align".** Today three do, all in the Zero Fighter: steps 10 and 11 (now a drag with a dot) and step 22 (now two taps with the dot "square").
- **Two steps are not proven**: the squash of the Zero Fighter's nose. Today's screen offers another squash there ([weakness 145](../WEAKNESSES.md#w145)). The squash from a drag names the folded edge, which is one of the two things that differ; the flaps are the other.
- With "Mirror" on, a mirrored pair is one gesture. If every stored pair of the presets is made as one mirrored move, their 78 steps are 56 gestures. [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps) checked this for the dart's three pairs; the other pairs are not checked here.

What the table rests on, and where it could be wrong:

- It is read from the files and from [the Zero Fighter's list of clicks](../folding/zero-fighter.md#fold-it-by-hand-on-the-fold-screen). Nothing was run.
- Three steps fold through two places where edges of different layers cross (Nakamura lock 7, The Stable 6, Zero Fighter 14). The Zero Fighter's test presses such places today; for the two presets this is assumed.
- Five steps of the Zero Fighter count with the two dots of the taps (16, 17, 22, 27, 28). Without the dots, 16, 27 and 28 need two typed numbers as today, and 17 and 22 are made through two marked points.
- Suzanne's step 4 counts as two taps (the crossing of the diagonals, then the dot "square" on a side). A drag makes it too: the crease above the crossing laid on the other crease below it.

## 6. Alternatives that were rejected, and what stays weak

### Rejected

| Alternative | Why not |
|---|---|
| A second tool "Line" beside the drag, as the roadmap's sentence for this design says | Two modes again, and with them the error of [weakness 13](../WEAKNESSES.md#w13). Once laying is always a drag, taps are free to mean a line. This is the nearest alternative; [question 1](#8-questions-for-the-owner) asks the owner |
| The five tools with better names | The names would still be constructions. The owner's proposal and his test both speak of paper that is taken |
| Folding when the drag is let go, with undo as the way back | Review R36 measured it: 40 % of the ends of a drag on a phone folded at once, with flaps the player did not choose ([D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)) |
| Buttons at the line in the 3D view, near the pointer | The owner prefers this in general and not now, while much below can change ([request 181](../REQUESTS.md#r181)). Each would be a second handle on a row of "This fold", so it can come later without a new design |
| "Align" kept behind a button for experts | A tool that its one tester did not understand, for two constructions that no plane uses |
| Tuck, reverse fold and squash as kinds in the top row | A kind is chosen before the line, and whether a tuck works depends on the line ([D56](README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills)) |
| A reverse fold chosen by the gesture alone, such as pushing a tip inward | The tip lands at the same place as in a plain fold. Only the layer order differs, and the pointer cannot show it |
| A line laid on a point | One freedom is left and the pointer cannot choose it. The middle of the edge, carried as a point, makes the usual case |
| Landing dots for O7 (the corner slides along its own edge) | On a plane the place is nearly always the end of that edge on the target, which is a marked point already |
| Two taps on the bare paper for a free line | A stray tap would start a line, and a line drawn by eye cannot be repeated |

### What stays weak

1. **The drag makes half of the steps, not all.** The other half is lines along creases and lines by a measure. The line by taps is as plain as it can be, and it is still the less natural act.
2. **Nothing on the paper says "tap".** The note under the top row says it, and the hint after the first tap. A first fold shown to a new player is still open ([weakness 13](../WEAKNESSES.md#w13)).
3. **Taking an edge on a folded packet.** Edges lie close together and on each other. A mouse sees what a press would take before the press; a finger does not, and has the lens only once it is down.
4. **The view no longer turns by a drag on the paper.** On a desktop this changes a habit. Whether the right mouse button should turn the view from anywhere, as on the throw screen ([D91](README.md#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)), is for the build to try.
5. **O6 and O7 have no way on the screen**, and a free line has none. Files that hold them open, show and fold.
6. **A point at a measure cannot be carried.** "Fold the point 3 cm from the corner onto the crease" needs a crease there first.
7. **The squash from a drag is not proven**, and the Zero Fighter's squash stays open ([weakness 145](../WEAKNESSES.md#w145)).
8. **The preview of a reverse fold** is still arrows and dashed outlines ([weakness 41](../WEAKNESSES.md#w41)).
9. **A dot and a marked point at one place**: the marked point takes the pointer ([weakness 154](../WEAKNESSES.md#w154)). Unchanged.
10. **On a phone the block "This fold" is in the sheet**, which covers the paper while it is open, as the measure card does today ([weakness 45](../WEAKNESSES.md#w45)).
11. **The line of an earlier move cannot be changed** ([weakness 39](../WEAKNESSES.md#w39)). The block shows it and does not edit it.
12. **Nothing here ran.** The pictures are drawings, the hints are proposals, and the widths on a phone are estimates.

## 7. The build plan for step B3

Step [B3](../ROADMAP.md#step-b3) starts when the moves of step [B2](../ROADMAP.md#step-b2) are on `main`. Each round leaves a screen that works, so each can be merged alone. The tools stay until round 4.

| Round | What is built | What a test proves | Files (in `crates/paper-app/src/fold_stage/` unless said) |
|---|---|---|---|
| 1. The drag | The types first: the taken part, the target, and one pure function from a pair and the pointer's place to a line. Edges are carried like points, in the first tool. A drag on the paper no longer turns the view | Each pair of [the table](#the-pairs-of-the-drag) stores the line the table names. The dart from a blank sheet by five drags and five presses of "Fold" has the preset's packet after every move. A drag let go beside every target changes nothing. A drag beside the paper turns the view, one on the paper never | `gesture.rs`, `carry.rs`, `pick.rs`, `folding.rs`, `folding/input.rs`, `folding/wording.rs`, `text.rs`, `tests/carrying.rs` |
| 2. The line by taps | Two taps in the first tool: through two points, along a line tapped twice, the two dots (O4). A tap, then a tap, no longer lays a point | The roof and the wings of the Nakamura lock, the roll of The Champ and the wings of Front Four, made by taps, have the presets' packets. A line with the dot "square" is stored as `Aligned` and follows an edit of an earlier step. A tap on the bare paper starts nothing | `gesture.rs`, `align.rs` (the pair of O4), `folding/measure_card.rs`, `text.rs`, a new test file |
| 3. One gesture, one move | `propose::Move` becomes `UnitKind`. The line that waits is a `paper_fold::Move`, previewed by `fold_move`. The yellow mark on "Other folds" and its hint. The squash from a folded edge carried onto a line | A mirrored squash is one row and one undo. The mark shows exactly when the engine accepts a second unit kind. The squash from a drag gives the packet of the squash from its hinge. A test tries the Zero Fighter's item 18 and says whether [weakness 145](../WEAKNESSES.md#w145) is closed | `propose.rs`, `move_list.rs`, `folding/tool_row.rs`, `folding/spines.rs`, `steps.rs`, `reopen.rs`, `tests/moves.rs`, `tests/zero_fighter.rs` |
| 4. The tools go, the panel comes | The tool buttons, "Advanced", the keys 1 to 5 and "Align" as a tool are removed; what "Choose the line again" needs of `align.rs` stays. The block "This fold". The one note | No control of the top row, the line's row or the panel moves when a line comes, changes or goes ([D92](README.md#d92-nothing-moves-under-the-pointer)), in the windows of the stored pictures. Each row of "This fold" sets the same value as its button in the view. The top row fits a phone 390 and 320 points wide, measured. The Zero Fighter's list of clicks, rewritten without tools, passes for every item that passes today | `mod.rs` (`FoldTool`), `tools.rs`, `folding/tool_row.rs`, `folding/aligning.rs`, `align.rs`, `panels.rs`, `snapshots/`, `crates/paper-app/README.md` |
| 5. Review and the owner's test | A review of what a player sees, on a desktop and on a phone, and the fix round after it | The roadmap's mark for step [B3](../ROADMAP.md#step-b3): a first-time player folds the classic dart by gestures alone | |

The main session owns the pages that change with it: [the interface page](README.md) ([D88](README.md#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view), [D89](README.md#d89-tucks-and-reverse-folds-are-reached-from-a-button-that-is-always-there), [D112](README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments), [D120](README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs), [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) and "Folding by hand"), `docs/TRY-IT.md` (the Fold part, rewritten in place), `docs/WEAKNESSES.md` (rows 13, 145) and [the Zero Fighter's list of clicks](../folding/zero-fighter.md#fold-it-by-hand-on-the-fold-screen). When a round is built, its part of this page moves to the interface page.

## 8. Questions for the owner

**Answered by the owner on 2026-12-13.**

1. No tool buttons on the default screen; a setting shows them as an optional row ([above](#4-what-goes-and-what-stays)).
2. "Align" stays, in that optional row, for the sake of what the screen can express.
3. The line waits after letting go (left to Claude; the owner tries the other way in his test of step [B3](../ROADMAP.md#step-b3)).

The questions as they were asked:

The design stands without the answers: each question has the choice this page takes.

1. **No tool buttons at all, or a button "Line" for the two taps?** This page takes no buttons: a drag lays paper, two taps draw a line. The roadmap's sentence had a second tool. With a button "Line" the taps would work only while it is chosen, and a tap in the other mode would have to say so. Recommended: no buttons. If the owner wants the button, only the top row and the note change.
2. **May "Align" go from the screen, with its two rarest constructions?** This page says yes. Of the four constructions of [request 134](../REQUESTS.md#r134), the two that a plane uses become dots (a fold through a corner, a fold square to an edge). The other two (two points onto two lines at once; a point onto a line with the fold square to another line) stay in the engine and in files and get no way on the screen. Recommended: yes. If one is wanted later, it comes as one more kind of dot, not as a tool.
3. **Letting go: does the line wait, or does the paper fold at once?** This page keeps the line that waits, as built after review R36. Folding at once is one press less per fold and was the first version; on a phone it folded by accident. Recommended: wait. The owner's test of step [B3](../ROADMAP.md#step-b3) is the place to try the other way again.
