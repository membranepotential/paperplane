# Interface: the fold gesture

**A design that is not built.** Written 2026-12-13 for [request 180](../REQUESTS.md#r180). Step [B3](../ROADMAP.md#step-b3) of the roadmap builds it, after the stored moves of step [B2](../ROADMAP.md#step-b2) ([D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps)). Until then the fold screen has five line tools, as [the interface page](README.md#folding-by-hand) describes them.

Today the player first chooses a tool that is named for how a line is constructed ("Point to point", "Edge to edge", "Two points", "Align", "Free"), and then acts on the paper. A folder does not think of constructions. A folder takes paper and lays it somewhere, or folds along a line that is there. The owner's test showed the gap: clicks on two points folded the sheet across where he expected a crease through them ([weakness 13](../WEAKNESSES.md#w13)), he did not understand "Align" ([request 180](../REQUESTS.md#r180)), and he asked for "a tool" for dragging a corner to the crease ([request 173](../REQUESTS.md#r173)).

In this design the default screen has no line tools. What the pointer does says what is meant:

- **A drag lays paper.** Press a corner or an edge, carry it, and let go on a corner, a crease or an edge. The fold is the one that lays the taken part there.
- **Two taps draw a line.** Tap two points: the fold runs through both.

![The three pairs of the drag, and the line by two taps](figures/gesture-pairs.svg)

The outcome in short:

- The top row holds five buttons: "Valley", "Mountain", "Crease", "Other folds" and "Mirror". The tool buttons and "Advanced" leave it.
- The five line tools of today ("Point to point", "Edge to edge", "Two points", "Align", "Free", keys 1 to 5) move into an optional row under the top row, the **row of line tools**. It is off by default; the setting "Line tools" in the menu of the top bar shows it. It is for trying out folds and for every fold line the gesture does not offer, so that every line the engine can build stays reachable from the screen ([the row of line tools](#the-row-of-line-tools)).
- A fold made by a drag or by two taps waits with its preview until "Fold" makes it, as every line does today ([D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)).
- Tuck, reverse fold and squash stay one small choice at the line that waits, in "Other folds" ([D120](README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs)). New: the button carries a yellow mark when the line can make more than a plain fold.
- One gesture and one press of "Fold" make one move of [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps): one row of the step list, one undo.
- The left panel shows every value of the fold in a block "This fold". The buttons in the view are second handles on these values ([request 181](../REQUESTS.md#r181)).
- Of the 107 steps of the eight presets and the Zero Fighter, the drag makes 56 and two taps make 49. The last two are the Zero Fighter's squash, which this design reaches on paper and no test has proven. No step needs the row of line tools. [Coverage](#5-coverage) lists every step.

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

**Decision.** The Fold step has no line tools on its default screen. A drag that starts on a marked point or on a line of the paper carries that part, and the target it is let go on fixes the fold line. Two taps on points fix the fold line through them. Both leave a line that waits, and "Fold" makes it one move of [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps). The kinds, "Other folds", "Mirror" and the line's row stay as they are. Two of the four constructions of "Align" become landing dots of the drag and of the taps. The line tools of today, "Align" and "Free" among them, stay in an optional row that a setting shows, off by default (the owner's answer of 2026-12-13, [section 8](#8-the-owners-answers)).

**Why.**

- **The pointer's act already says which of the two is meant.** Carrying means "this paper goes there". Tapping two points means "the line goes here". A tool button that has to be chosen first adds nothing but the chance to be in the wrong mode. That mode error is [weakness 13](../WEAKNESSES.md#w13): with "Point to point" in force, two clicks folded the sheet across.
- **It is how the books say it.** Their verbs are "fold the corner to the centre line", "fold the edge to the edge", "fold in half", "fold along the crease" ([books](../research/15-books.md)). The first three are a drag with a target. The fourth is a line that is there.
- **It is less on the screen, not more.** The owner asked that the folding aids add little UI ([request 134](../REQUESTS.md#r134)) and does not like the drop-down of "Advanced" ([request 161](../REQUESTS.md#r161)). Five buttons, one drop-down and five keys leave the default screen; nothing comes in their place in the top row.
- **Nothing the engine can fold is lost.** The owner: "Its important that we can express a wide range (ideally all) of folds/moves." The gesture covers every step of the nine planes; the row of line tools keeps the rest of what the engine builds on the screen, for whoever turns it on.
- **It keeps what works.** The corner carried onto a crease, with its dots, its words and the line that waits, is [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) as built and reviewed. This design gives the same drag to edges and removes the tool around it.

**What it rests on.**

- The owner's words in requests [173](../REQUESTS.md#r173), [180](../REQUESTS.md#r180) and [181](../REQUESTS.md#r181), the record of his test in [weakness 13](../WEAKNESSES.md#w13), and his answers to this design's three questions ([section 8](#8-the-owners-answers)).
- Review R36 of [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it): letting go must not fold. On a phone, 40 % of the places where a drag ended folded at once.
- The count in [Coverage](#5-coverage): read from the program files and counted twice, the second time against a list of the stored lines that a script printed; nothing was folded.

**Cost.**

- A drag that starts on the paper no longer turns the view. The view turns with a drag beside the paper, as on a touch screen today.
- A click on a point, then a click where it lands, no longer lays the point there: two taps mean a line. Laying is always a drag.
- A free line at any angle, and the constructions O6 and O7 of [D108](../folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each), have no gesture. They are made in the row of line tools, which the player must turn on first ([the row of line tools](#the-row-of-line-tools)).

The rest of this page is the design: [the gesture in the player's words](#1-the-gesture-in-the-players-words), [the storyboard](#2-the-storyboard), [the rules](#3-the-rules-behind-it), [what goes and what stays](#4-what-goes-and-what-stays), [the coverage](#5-coverage), [the alternatives and the weak points](#6-alternatives-that-were-rejected-and-what-stays-weak), [the build plan](#7-the-build-plan-for-step-b3) and [the owner's answers](#8-the-owners-answers).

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

The pictures are schematic drawings of the design, made by `figures/gesture-figures.py`, and not screenshots of the program. What they show as new on the screen is intended: the top row without tool buttons, the row of line tools behind its setting, the hint's sentences, the yellow landing dots of the taps, the yellow mark on "Other folds" and the block "This fold" in the left panel. The look of the app stays as it is: the hall, the paper, the panels, the colours and the type are the program's own, and where a drawing differs from them, the program is right.

The fold lines and landings in the pictures are computed for an A4 sheet. The red labels are remarks on the picture and are not part of the screen. The words of the hints are proposals.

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

Without the tools, the top row should fit a phone 390 points wide in one line, without the two list buttons of today. The build measures this ([round 4](#7-the-build-plan-for-step-b3)). The row of line tools, where it is turned on, takes a line under it. The lens of [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) stays.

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

| Part of the screen | What becomes of it | Why |
|---|---|---|
| "Point to point", key 1 | Leaves the top row for the row of line tools. Its act merges into the drag: point on point, point on line | It is the drag of [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) |
| A click, then a click, to lay a point | Goes from the default screen; "Point to point" in the row of line tools keeps it | Two taps mean a line through both points. This was the mode error of [weakness 13](../WEAKNESSES.md#w13) |
| "Edge to edge", key 2 | Leaves the top row for the row of line tools. Its act merges into the drag: line on line | The same act with another taken part |
| "Two points", key 3 | Leaves the top row for the row of line tools. Its act becomes the line by taps, without a button | The taps are free once laying is always a drag |
| "Free", key 5, and Alt for a free hand | Leaves the top row for the row of line tools. `LineSpec::Free` stays in the engine and in files; the squash uses it | Every line across the paper meets two edges, so two taps at measures give it, and they can be repeated. No preset has a free line |
| "Align", key 4 | Leaves the top row for the row of line tools, the only place where it is a tool | The owner did not understand it. O5 is a landing dot of the drag (built). O4 is a dot of the line by taps. O6, O7 and the other pairs of [D108](../folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each) stay in the row: none of the nine planes uses them, and the owner wants them reachable |
| The chooser of "Align" (lines in pencil, key 4 for the next) | Stays with "Align" in the row, and for "Choose the line again" of a stored step | The dots take its place in the gesture. A stored step can still lose its line after an edit ([D112](README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)) |
| "Advanced" and its list | Goes | "Align" and "Free" are buttons of the row of line tools, so nothing is left behind it ([request 161](../REQUESTS.md#r161)) |
| The keys 1 to 5 | Act only while the row of line tools shows | A key must not choose a tool that the screen does not show |
| "Valley", "Mountain", "Crease", keys V, M, C | Stay | |
| "Other folds", key T, and its list | Stays ([D120](README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs)). Gets the yellow mark and the squash from a drag | It was rebuilt on 2026-12-12 after the owner's word, and it works with every line |
| "Mirror" | Stays, and becomes a value of each move as well | [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps) stores it per move |
| The line's row: "Fold", "Cancel", "Other side", "Flaps", "Use the nearest line that works" | Stays ([D88](README.md#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)) | |
| The note under the top row | Stays, with one text: "Drag a corner or an edge to where it should lie. Or tap two points: the fold runs through both." | One gesture set, so one note |
| The measure card in the view | Stays as a second handle. Its fields are rows of "This fold" | [Request 181](../REQUESTS.md#r181) |
| The lens on a phone, the landing dots, the words of [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) | Stay | |
| Turning the view by a drag on the paper | Goes. A drag beside the paper turns it | A folded packet has edges all over; a drag on the paper now means the paper |

### The row of line tools

The gesture makes every step of the nine planes, but not every line the engine can build. The row of line tools keeps the rest on the screen: the owner wants "a wide range (ideally all) of folds/moves" expressible, and finds the tools "useful for debugging/trying out specific folds or designs". It is off by default, so a new player never meets it.

![The row of line tools under the top row, shown by the setting in the menu, with Align chosen](figures/gesture-line-tools.svg)

- **The setting.** The menu of the top bar gets the entry "Line tools", with a check mark while it is on. It is off at the start. It belongs to the program, not to a plane: it is not saved in a plane's file and changes no plane. Whether it is kept from one start of the program to the next is left to the build: the program has no stored settings yet, and this setting does not need the first.
- **The row.** It stands under the top row, centred like it, and holds the five tools of today with their names and keys: "Point to point" 1, "Edge to edge" 2, "Two points" 3, "Align" 4, "Free" 5. With a mouse each button shows its key in its upper right corner, as the top row does today. The hint, the line's row and the cards move down by the row's height while it shows. Turning the setting on or off is an act in the menu, never a side effect of folding, so nothing moves under the pointer ([D92](README.md#d92-nothing-moves-under-the-pointer)).
- **On a phone.** The row takes one line under the top row, with short names ("Point", "Edge", "2 points", "Align", "Free"); the tip of each button gives the full name. The build measures it at 390 and 320 points wide; where it does not fit in one line, it takes two. The camera frames the paper below it, as below the top row today.
- **The keys 1 to 5 while it is hidden.** They do nothing. A key that chose a tool the screen does not show would put the screen in a mode the player cannot see, which is the error of [weakness 13](../WEAKNESSES.md#w13).
- **A tool and the gesture.** While the row shows, no tool is chosen at first, and the drag and the taps work as on the default screen. A press on a tool, or its key, chooses it: its button is dark, the hint starts with its name, and every press on the paper goes to that tool, exactly as on today's screen. The drag and the taps then do nothing. A second press on the chosen tool, its key again, or Escape while no line waits, lets the tool go, and the paper answers the gesture again. The tool stays chosen after "Fold", so a series of folds with one tool needs one choice. Hiding the row lets the tool go too; a line that waits stays.
- **What it makes.** A line from a tool is a line that waits, like the line of a gesture: "Fold" makes it one move, with the kind, "Other folds", "Flaps" and "Mirror" as for any line, and the block "This fold" shows it.
- **What it reaches.** The five tools store the five kinds of line of the engine: "Two points" `Through`, "Point to point" `PointOnto`, "Edge to edge" `EdgeOnto`, "Align" `Aligned` with every pair of [D108](../folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each), "Free" `Free`. So every fold line the engine can build has a way on the screen. The gesture does not offer `Free`, the pairs of "Align" other than the fold through a marked point (O5) and the fold square to a line (O4), a point at a measure carried onto a line, and a click-then-click laying of a point. Unit kinds that the engine has and no tool reaches, such as a squash opened at a place the dots do not offer, stay a matter of "Other folds" ([weakness 145](../WEAKNESSES.md#w145)).

## 5. Coverage

Every step of the eight presets (`crates/paper-fold/presets/`) and of the Zero Fighter (`crates/paper-fold/tests/corpus/zero_fighter.ron`), by the way this design makes it. Steps are numbered from 0 as in the files. The second step of a mirrored pair counts in the column of the first: with "Mirror" on, one gesture makes both.

| Plane | Steps | Drag | Drag, with a typed number | Two taps | Two taps, with a typed number | Not proven |
|---|---|---|---|---|---|---|
| Classic dart | 8 | 0 to 7 | | | | |
| Nakamura lock | 11 | 0, 1, 2, 5, 6, 8 | | 3, 7 | 4, 9, 10 | |
| The Stable | 10 | 0, 1, 2, 7 | 4, 5 | 3, 6 | 8, 9 | |
| The Basic | 6 | 0 to 5 | | | | |
| Heavy-Nosed Plane | 11 | 0 to 5, 7, 8 | | | 6, 9, 10 | |
| The Champ | 13 | 10 | | 3 to 9 | 0, 1, 2, 11, 12 | |
| Suzanne | 10 | 0 to 4, 7 | | 5, 6 | 8, 9 | |
| Front Four | 9 | 0, 1, 2, 4 | | 3 | 5 to 8 | |
| Zero Fighter | 29 | 0 to 3, 6 to 11, 15 | | 4, 5, 12, 13, 14, 17, 20 to 22, 24 to 26 | 16, 23, 27, 28 | 18, 19 |
| **All** | **107** | **54** | **2** | **26** | **23** | **2** |

What the counts say:

- **The drag makes 56 of 107 steps.** These are the steps that a book words as "fold this to that": centre creases, corners and edges to the centre line, folds in half, the wings of the dart and of The Basic, and the top of Suzanne folded down through the crossing of its diagonals.
- **Two taps make 49.** 26 of them run through two marked points or along something that is there: a crease made before, or the edge of a flap (the roof of the Nakamura lock, the roll of The Champ, the refolds of the Zero Fighter). 23 are lines that the book gives by a measure or by eye ("about two centimetres from the centre line").
- **A number is typed for 25 steps.** No gesture can know a number that only the book knows. Most of these lines need one number, because the dot "square" gives the second point. Four gestures need two: the slanted wing folds of the Nakamura lock and of the Heavy-Nosed Plane (steps 9 and 10 of each), the slanted side folds of The Champ (0, 1), and the first roll of The Champ (2). The first roll runs square to the centre line, but at that step the sheet has no line it could be square to, so both taps are measured along the slanted side folds: 12.93 mm, where the book says 12.7 mm (half an inch) down the sheet.
- **No step needs "Align".** Today three do, all in the Zero Fighter: steps 10 and 11 (now a drag with a dot) and step 22 (now two taps with the dot "square").
- **Two steps are not proven**: the squash of the Zero Fighter's nose. Today's screen offers another squash there ([weakness 145](../WEAKNESSES.md#w145)). The squash from a drag names the folded edge, which is one of the two things that differ; the flaps are the other.
- With "Mirror" on, a mirrored pair is one gesture. If every stored pair of the presets is made as one mirrored move, their 78 steps are 56 gestures. [D130](../folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps) checked this for the dart's three pairs; the other pairs are not checked here.

What the table rests on, and where it could be wrong:

- It is read from the files and from [the Zero Fighter's list of clicks](../folding/zero-fighter.md#fold-it-by-hand-on-the-fold-screen), and was counted a second time on 2026-12-13 against a list of every stored line that a script printed from the files. The second count moved one step (Suzanne's step 4, see below). No fold was run.
- A drag fixes the stored line or one that is equal to it: where the file stores `Through` and the drag makes `PointOnto` (the folds in half, laid corner on corner), the line is the same. Two lines by taps through places where edges cross (Nakamura lock 7, The Stable 6) come out 0.04 and 0.08 mm from the stored line, which the file rounds to a tenth of a millimetre.
- Three steps fold through two places where edges of different layers cross (Nakamura lock 7, The Stable 6, Zero Fighter 14). The Zero Fighter's test presses such places today; for the two presets this is assumed.
- Five steps of the Zero Fighter count with the two dots of the taps (16, 17, 22, 27, 28). Without the dots, 16, 27 and 28 need two typed numbers as today, and 17 and 22 are made through two marked points.
- Suzanne's step 4 is a drag: the edge of the right flap above the crossing of the diagonals, laid on the edge of the left flap below it. After steps 2 and 3 these edges lie along the two diagonal creases, and the crossing ends both pieces. The first count made it two taps with the dot "square" on a side, which does not work: at that step the side edges end 87 mm up and the centre crease does not exist yet, so no line of the paper crosses the fold at a right angle. Two taps make it only with a typed number for the second point.
- Every step in the columns of two taps with a number whose line is square to an edge or a crease counts with the dot "square". Without it, each needs a second number.

## 6. Alternatives that were rejected, and what stays weak

### Rejected

| Alternative | Why not |
|---|---|
| A second tool "Line" beside the drag, as the roadmap's sentence for this design says | Two modes again, and with them the error of [weakness 13](../WEAKNESSES.md#w13). Once laying is always a drag, taps are free to mean a line. The owner chose no buttons ([section 8](#8-the-owners-answers)) |
| The line tools removed for good | The owner wants them as an option, for trying out folds and so that every line the engine builds stays reachable ([section 8](#8-the-owners-answers)) |
| The five tools with better names | The names would still be constructions. The owner's proposal and his test both speak of paper that is taken |
| Folding when the drag is let go, with undo as the way back | Review R36 measured it: 40 % of the ends of a drag on a phone folded at once, with flaps the player did not choose ([D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)) |
| Buttons at the line in the 3D view, near the pointer | The owner prefers this in general and not now, while much below can change ([request 181](../REQUESTS.md#r181)). Each would be a second handle on a row of "This fold", so it can come later without a new design |
| "Align" kept in the top row, or behind "Advanced" | A tool that its one tester did not understand, for constructions that no plane uses. The owner: "not have it in the on-screen folding tools". It lives in the row of line tools |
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
5. **O6, O7 and a free line have no gesture.** They are made in the row of line tools, which is off by default, so a player who needs one must know the setting. Files that hold them open, show and fold.
6. **The row of line tools brings the mode back** for whoever turns it on: with a tool chosen, a drag on the paper is that tool's, not the gesture's. The dark button and the hint's first words say which tool holds the paper, and the row is off unless the player asked for it.
7. **A point at a measure cannot be carried.** "Fold the point 3 cm from the corner onto the crease" needs a crease there first, or "Point to point" in the row of line tools.
8. **The squash from a drag is not proven**, and the Zero Fighter's squash stays open ([weakness 145](../WEAKNESSES.md#w145)).
9. **The preview of a reverse fold** is still arrows and dashed outlines ([weakness 41](../WEAKNESSES.md#w41)).
10. **A dot and a marked point at one place**: the marked point takes the pointer ([weakness 154](../WEAKNESSES.md#w154)). Unchanged.
11. **On a phone the block "This fold" is in the sheet**, which covers the paper while it is open, as the measure card does today ([weakness 45](../WEAKNESSES.md#w45)).
12. **The line of an earlier move cannot be changed** ([weakness 39](../WEAKNESSES.md#w39)). The block shows it and does not edit it.
13. **Nothing here ran.** The pictures are drawings, the hints are proposals, and the widths on a phone are estimates.
14. **The first roll of The Champ needs two measured taps** of 12.93 mm along the slanted side folds, a number that is in no book ([coverage](#5-coverage)).

## 7. The build plan for step B3

Step [B3](../ROADMAP.md#step-b3) starts when the moves of step [B2](../ROADMAP.md#step-b2) are on `main`. Each round leaves a screen that works, so each can be merged alone. The tools stay in the top row until round 4, which moves them into the row of line tools.

| Round | What is built | What a test proves | Files (in `crates/paper-app/src/fold_stage/` unless said) |
|---|---|---|---|
| 1. The drag | The types first: the taken part, the target, and one pure function from a pair and the pointer's place to a line. Edges are carried like points, in the first tool. A drag on the paper no longer turns the view | Each pair of [the table](#the-pairs-of-the-drag) stores the line the table names. The dart from a blank sheet by five drags and five presses of "Fold" has the preset's packet after every move. A drag let go beside every target changes nothing. A drag beside the paper turns the view, one on the paper never | `gesture.rs`, `carry.rs`, `pick.rs`, `folding.rs`, `folding/input.rs`, `folding/wording.rs`, `text.rs`, `tests/carrying.rs` |
| 2. The line by taps | Two taps in the first tool: through two points, along a line tapped twice, the two dots (O4). A tap, then a tap, no longer lays a point | The roof and the wings of the Nakamura lock, the roll of The Champ and the wings of Front Four, made by taps, have the presets' packets. A line with the dot "square" is stored as `Aligned` and follows an edit of an earlier step. A tap on the bare paper starts nothing | `gesture.rs`, `align.rs` (the pair of O4), `folding/measure_card.rs`, `text.rs`, a new test file |
| 3. One gesture, one move | `propose::Move` becomes `UnitKind`. The line that waits is a `paper_fold::Move`, previewed by `fold_move`. The yellow mark on "Other folds" and its hint. The squash from a folded edge carried onto a line | A mirrored squash is one row and one undo. The mark shows exactly when the engine accepts a second unit kind. The squash from a drag gives the packet of the squash from its hinge. A test tries the Zero Fighter's item 18 and says whether [weakness 145](../WEAKNESSES.md#w145) is closed | `propose.rs`, `move_list.rs`, `folding/tool_row.rs`, `folding/spines.rs`, `steps.rs`, `reopen.rs`, `tests/moves.rs`, `tests/zero_fighter.rs` |
| 4. The tools move to their row, the panel comes | The five tools leave the top row for the row of line tools; "Advanced" goes. The setting "Line tools" in the menu of the top bar, off at the start. The keys 1 to 5 act only while the row shows; a chosen tool takes the presses on the paper until it is let go. The block "This fold". The one note | No control of the top row, the line's row or the panel moves when a line comes, changes or goes ([D92](README.md#d92-nothing-moves-under-the-pointer)), in the windows of the stored pictures, with the row hidden and shown. Each row of "This fold" sets the same value as its button in the view. The top row, and the row of line tools, fit a phone 390 and 320 points wide, measured. With the row hidden, the keys 1 to 5 change nothing. The Zero Fighter's list of clicks passes twice for every item that passes today: as it is, with the row shown, and rewritten without tools | `mod.rs` (`FoldTool`), `tools.rs`, `folding/tool_row.rs`, `folding/aligning.rs`, `panels.rs`, `crates/paper-app/src/core/chrome.rs` (the menu), `snapshots/`, `crates/paper-app/README.md` |
| 5. Review and the owner's test | A review of what a player sees, on a desktop and on a phone, and the fix round after it | The roadmap's mark for step [B3](../ROADMAP.md#step-b3): a first-time player folds the classic dart by gestures alone | |

The main session owns the pages that change with it: [the interface page](README.md) ([D88](README.md#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view), [D89](README.md#d89-tucks-and-reverse-folds-are-reached-from-a-button-that-is-always-there), [D112](README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments), [D120](README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs), [D121](README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) and "Folding by hand"), `docs/TRY-IT.md` (the Fold part, rewritten in place), `docs/WEAKNESSES.md` (rows 13, 145) and [the Zero Fighter's list of clicks](../folding/zero-fighter.md#fold-it-by-hand-on-the-fold-screen). When a round is built, its part of this page moves to the interface page.

## 8. The owner's answers

The design asked the owner three questions. He answered them on 2026-12-13, and this page holds the answers.

| Question | The owner's answer | What the page says now |
|---|---|---|
| No tool buttons at all, or a button "Line" for the two taps? | "If we can do without the tool buttons lets leave them out. Or maybe make it a setting to show them optionally... I think they might be useful for debugging/trying out specific folds or designs" | No tool buttons on the default screen, and no button "Line". The five tools of today stay in [the row of line tools](#the-row-of-line-tools), off by default, shown by a setting |
| May "Align" go from the screen, with its two rarest constructions? | "Thats an expressibility thing, again might be useful to have it in an optional toolbar, but not have it in the on-screen folding tools. Its important that we can express a wide range (ideally all) of folds/moves. We already established that expressing all moves is impossible, but maybe we can get sufficiently general" | "Align" leaves the top row and lives in the row of line tools. Its two constructions that planes use are dots of the gesture; the others, and the free line, stay reachable in the row |
| Letting go: does the line wait, or does the paper fold at once? | "up to you, we can wait" | The line waits, as built after review R36. The owner's test of step [B3](../ROADMAP.md#step-b3) is the place to try the other way |

On the pictures the owner said: "they look good and sensible, I just worry because they look different than the app... but I think thats on purpose". It is: the [storyboard](#2-the-storyboard) says which of the differences are intended.

No question is open that blocks step [B3](../ROADMAP.md#step-b3).
