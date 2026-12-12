root = '/home/felix/Documents/paperplane/.claude/worktrees/agent-a9b92b8927be8c542/'
def edit(p, pairs):
    s = open(root + p).read()
    for a, b in pairs:
        assert s.count(a) == 1, (p, a[:80])
        s = s.replace(a, b)
    open(root + p, 'w').write(s)

new = open('/tmp/claude-1000/s/054169613518/scratchpad/d117-119.md').read().rstrip() + "\n\n"

edit('docs/interface/README.md', [
    # The new decisions after D116.
    ("## The three steps\n\nThe player moves through three steps.", new + "## The three steps\n\nThe player moves through three steps."),
    # D90
    ("A still press on the hall does the same, as before; Space throws, as before:",
     "A click on the plane does the same (changed 2026-12-13, [D117](#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view): it was a still press anywhere on the hall); Space throws, as before:"),
    ("- The throw controls in the scene that the owner asked for (request 85: a ball with three directions and a slider for the strength, in the hall) are not built. The exact values are set in the panel; the arc and the plane in the hand show them in the hall.",
     "- The throw controls in the scene that the owner asked for (request 85: a ball with three directions and a slider for the strength, in the hall) are built as one arrow at the plane instead ([D118](#d118-an-arrow-at-the-plane-sets-the-throw), 2026-12-13). Tilt and bank are still set in the panel only."),
    ("- For 0.35 s after \"Throw again\" a press on the hall starts no throw,",
     "- For 0.35 s after \"Throw again\" a press on the plane starts no throw,"),
    # D91
    ("- a drag with the main button or one finger turns it wherever that button does not aim: in flight, after a landing, in the replay, and with the exact values;",
     "- a drag with the main button or one finger turns it in every phase wherever its press takes neither the plane nor the throw arrow (changed 2026-12-13, [D117](#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view): by aim and hold a press anywhere on the hall aimed), and without Shift ([D119](#d119-shift-and-a-drag-sideways-scrub-the-flight));"),
    ("when the plane goes back into the hand (\"Throw again\" or a still press on the hall),",
     "when the plane goes back into the hand (\"Throw again\" or a click on the plane),"),
    ("**Aim and hold in a turned view.** With the plane in the hand the right button, the wheel and a pinch turn and zoom the view, and the aim does not turn with it. A press aims by its place in the view, not by the place of the hall under the pointer: across the view is the direction, up the view the angle, as with the screen's camera (`settings::aim::at`). The arc in the hall shows where the throw goes.",
     "**Aiming in a turned view.** The throw arrow ([D118](#d118-an-arrow-at-the-plane-sets-the-throw)) stands in the hall, so it turns with the view: a drag of its shaft keeps the point held under the pointer in any view. (Changed 2026-12-13: a press aimed by its place in the view, `settings::aim::at`, which is gone.)"),
    ("**On a touch screen** one finger turns the view wherever it does not aim: in flight, after a landing, in the replay, and with the exact values. Two fingers zoom and move it in every phase.",
     "**On a touch screen** one finger turns the view wherever it takes neither the plane nor the arrow, in every phase. Two fingers zoom and move it in every phase."),
    ("- On a touch screen the view cannot be turned by aim and hold with the plane in the hand: one finger aims, and two fingers zoom and move. A gesture for it is left to the camera's round (research page 17, \"camera\"). Until then the player turns the view with the exact values, or after the throw.",
     "- (Gone 2026-12-13 with [D117](#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view): one finger turns the view with the plane in the hand too.)"),
    # Throwing section
    ("- **Aim and hold** (the default, set by the owner on 2026-12-09; it works like the cue in a billiards game). A press on the hall aims: where the pointer or the finger presses, up and down set the angle above the horizon, left and right the direction across the hall, and while it is held the aim follows it. A pointer that only moves over the hall aims nothing (changed 2026-12-11 after review R21: the aim followed the hovering mouse, so its way to a button changed the throw). Pressing starts the throw and holding charges it: a gauge beside the pointer fills from a gentle toss to a hard throw in about 1.2 s and stays full. Letting go throws. The drawn arc and the plane in the hand follow the aim and the charge the whole time, so the player sees the throw before it happens.",
     "- **Aim and hold** (the default, set by the owner on 2026-12-09). An arrow at the plane in the hand shows the throw: where it goes and how strong it is ([D118](#d118-an-arrow-at-the-plane-sets-the-throw)). A drag of its shaft sets the angle above the horizon and the direction across the hall, a drag of its head the strength; the panel reads out all three. A press on the plane throws ([D117](#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view)): a short press with the arrow's strength, a longer one charges, and a gauge beside the pointer fills from a gentle toss to a hard throw in about 1.2 s and stays full. Letting go throws. The arrow and the plane in the hand follow the aim and the charge the whole time, so the player sees the throw before it happens. (Changed 2026-12-13: a press anywhere on the hall aimed at its place and charged at once.)"),
    ("  - Touch: put a finger on the view, drag to aim, hold to charge, lift to throw. The gauge sits above the finger. The hint line says all three: \"Drag to aim, hold to charge, lift to throw.\"",
     "  - Touch: drag the arrow to aim, then tap the plane, or hold it to charge and lift to throw. The gauge sits above the finger. The hint says: \"Drag the arrow, then tap or hold the plane.\""),
    ("  - Keyboard: hold Space to charge with the last aim, release to throw. Arrow keys move the aim.",
     "  - Keyboard: Space works as a press on the plane: a tap throws with the arrow's strength, a hold charges, release throws. Arrow keys move the aim."),
    ("  - The hint line says where the fields are: \"Set the throw at the left, ...\" beside a wide view, \"Set the throw in the Throw tab, ...\" where the panels are one sheet (a narrow or low window), \"Set the throw, then press Throw.\" on a touch screen.",
     "  - The arrow at the plane shows the speed, angle and direction of the fields, and a drag of it sets them ([D118](#d118-an-arrow-at-the-plane-sets-the-throw)); a click on the plane throws them, as \"Throw\" and Space do. The hint says where the fields are: \"Set the throw at the left or drag the arrow, ...\" beside a wide view, \"Drag the arrow or set the throw in the Throw tab, ...\" where the panels are one sheet (a narrow or low window), \"Drag the arrow, then tap the plane.\" on a touch screen."),
    ("- In both modes a drawn arc previews the path without air forces, the path of a heavy ball thrown the same way, down to the floor or to the walls and the roof (request 81; until 2026-12-11 it ended after 4 m).",
     "- In both modes the arrow at the plane previews the throw (changed 2026-12-13, [D118](#d118-an-arrow-at-the-plane-sets-the-throw): a drawn arc showed the path of a heavy ball thrown the same way, a path the plane never flies)."),
    ("After a landing a drag in the view turns it; a still press or \"Throw again\" puts the plane back into the hand, Space or \"Repeat the throw\" throws.",
     "After a landing a drag in the view turns it, and Shift with a drag sideways moves the moment of the flight shown ([D119](#d119-shift-and-a-drag-sideways-scrub-the-flight)); a click on the plane or \"Throw again\" puts the plane back into the hand, Space or \"Repeat the throw\" throws."),
])

edit('docs/README.md', [
    ("| [D116](interface/README.md#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats) | No bar at the bottom; the hint stands under the tools and the timeline floats | [interface/](interface/README.md) |\n",
     "| [D116](interface/README.md#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats) | No bar at the bottom; the hint stands under the tools and the timeline floats | [interface/](interface/README.md) |\n"
     "| [D117](interface/README.md#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view) | A press on the plane throws and a press beside it turns the view | [interface/](interface/README.md) |\n"
     "| [D118](interface/README.md#d118-an-arrow-at-the-plane-sets-the-throw) | An arrow at the plane sets the throw | [interface/](interface/README.md) |\n"
     "| [D119](interface/README.md#d119-shift-and-a-drag-sideways-scrub-the-flight) | Shift and a drag sideways scrub the flight | [interface/](interface/README.md) |\n"),
    ("D86 to D92, D111 to D116 |", "D86 to D92, D111 to D119 |"),
])

edit('crates/paper-app/README.md', [
    ("| `scene.lines` | Lines in the world, each with a pen of `ui::pen`: fold lines, the outline of a facet in the way, the throw arc, the trail, force arrows.",
     "| `scene.lines` | Lines in the world, each with a pen of `ui::pen`: fold lines, the outline of a facet in the way, the throw arrow, the trail, force arrows."),
    ("| Trail, throw arc, force arrows | `scene.lines`: `polyline` and `arrow`. |",
     "| Trail, throw arrow, force arrows | `scene.lines`: `polyline` and `arrow`. |"),
    ("| `Aiming`, hand open | by aim and hold: a press on the view, or Space | `Aiming`, charging; a press that is up again in the same frame throws the gentlest toss (`Flying`) |\n| `Aiming`, hand open | with exact values: Space or \"Throw\" | `Flying`; before the bending model is there, `Aiming`, waiting |",
     "| `Aiming`, hand open | a drag of the arrow's head or shaft (`arrow::dragged`) | `Aiming`, hand open, with the strength or the angle the arrow then shows (D118) |\n| `Aiming`, hand open | by aim and hold: a press on the plane (`throw-plane`), or Space | `Aiming`, charging; a press that is up again in the same frame throws with the arrow's strength (`Flying`) |\n| `Aiming`, hand open | with exact values: a click on the plane, Space or \"Throw\" | `Flying`; before the bending model is there, `Aiming`, waiting |"),
    ("| `Aiming`, charging | let go over the hall | `Flying`, with the charge the gauge showed; before the bending model is there, `Aiming`, waiting |",
     "| `Aiming`, charging | let go over the hall | `Flying`: within `SHORT_PRESS` with the arrow's strength, later with the charge the gauge showed; before the bending model is there, `Aiming`, waiting |"),
    ("| `Flying` | a click, Space, \"Throw\" or \"Skip to the end\" | `Flying`, at full speed to the end |",
     "| `Flying` | a click on the plane, Space, \"Throw\" or \"Skip to the end\" | `Flying`, at full speed to the end |"),
    ("| `Landed`, `SeriesDone` | a press that comes up again without moving | `Aiming`, hand open |",
     "| `Landed` | a click on the plane | `Aiming`, hand open |"),
    ("draw the charge gauge while charging; build the scene and the camera.",
     "draw the charge gauge while charging and the handles of the plane and the arrow (`hud::handles`); build the scene and the camera."),
    ("| `throw_stage/scene.rs` | The 3D view: the plane, the trail, the arc, earlier throws, the camera. |",
     "| `throw_stage/scene.rs` | The 3D view: the plane, the trail, the throw arrow, earlier throws, the camera. |\n| `throw_stage/arrow.rs` | The throw arrow (D118): its ends in the hall, what a press takes (`Targets`, `Grip`), and the arrow a drag of its head or shaft sets (`dragged`). |"),
    ("| `throw_stage/panels.rs`, `hud.rs`, `balance.rs`, `record.rs` | The panels and cards, the charge gauge and the cancel field, the balance drawing, the flight record. |",
     "| `throw_stage/panels.rs`, `hud.rs`, `balance.rs`, `record.rs` | The panels and cards, the charge gauge, the cancel field and the handles of the arrow, the balance drawing, the flight record. |"),
    ("In the Throw step the right button turns it in every phase, the main button only where it does not aim: in flight, after a landing, in the replay and with the exact values ([D91](../../docs/interface/README.md#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)).",
     "In the Throw step the right button turns it in every phase, the main button wherever its press takes neither the plane nor the throw arrow ([D117](../../docs/interface/README.md#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view)); a drag of the arrow's shaft sets the angle and direction, of its head the strength ([D118](../../docs/interface/README.md#d118-an-arrow-at-the-plane-sets-the-throw))."),
    ("| One finger | Turns the view. In the Throw step with aim and hold and the plane in the hand it aims instead. |",
     "| One finger | Turns the view. In the Throw step a finger on the plane throws, and one on the arrow sets it, as the mouse does. |"),
    ("| Press and hold | In the Throw step (\"Aim and hold\"): the press aims (up and down: the angle above the horizon; left and right: the direction across the hall) and starts the charge, the pointer moves the aim while it is held, letting go throws. A pointer that only moves over the hall aims nothing. | |",
     "| Click, press and hold | In the Throw step, on the plane: a click throws with the arrow's angle and strength; a longer press charges from the gentlest toss, letting go throws (D117). In flight a click on the plane skips to the landing, after it puts the plane back into the hand. | |"),
    ("| Space | In the Throw step: hold to charge, let go to throw; the arrow keys aim. | |",
     "| Space | In the Throw step: a tap throws with the arrow's strength, a hold charges, let go to throw; the arrow keys aim. | |"),
    ("| `throw-exact`, `throw-bends` | The switches \"Set the throw by numbers\" and \"Paper bends\" (D73). |",
     "| `throw-exact`, `throw-bends` | The switches \"Set the throw by numbers\" and \"Paper bends\" (D73). |\n| `throw-plane`, `throw-arrow-head`, `throw-arrow-shaft` | Where a press takes the plane (in every phase with one plane) and, with the plane in the open hand, the head and the middle of the shaft of the throw arrow (D117, D118). |"),
])
