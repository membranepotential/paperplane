# Research: how a camera follows what it shows (Keren, "Scroll Back")

*Read on 2026-12-11 from the author's own published document, in full, as text. The document has 74 pictures, 61 of them short animations of the games it describes; they are saved with it and were not looked at one by one. Copy in the library: `library/web/simulation-and-rendering/keren-2015-scroll-back-cameras-in-side-scrollers.html` ([inventory](../../library/web-sources.md#simulation-and-rendering)).*

Back to the [docs index](../README.md).

Used by: [the plan, "Later"](../ROADMAP.md#later-wanted-but-in-no-step-yet) (the camera round of [request 129](../REQUESTS.md#r129)), [weakness row 106](../WEAKNESSES.md).

Source: Itay Keren, "Scroll Back: The Theory and Practice of Cameras in Side-Scrollers", a write-up of his talk at the Game Developers Conference 2015 ([the author's document](https://docs.google.com/document/d/1iNSQIyNpVGHeak6isbP6AHdHD50gs8MNXF1GCf08efg/pub), [the same text at Game Developer](https://www.gamedeveloper.com/design/scroll-back-the-theory-and-practice-of-cameras-in-side-scrollers)). Keren made the game Mushroom 11. The article goes through about forty games from 1980 to 2015 and gives each camera technique a name. This page uses his names, in quotes on first use, so that the article stays easy to search.

Nothing on this page is built. The section "What to try" is a proposal for the camera round.

## Outcome

1. **A camera looks hectic when the background changes its speed or direction on screen, not when the subject moves.** The edge of the eye picks up changes of the background's motion at once. The body feels no matching motion, and the two disagree. So the measure of a calm camera is how fast the picture's background moves and how fast that changes. This gives the camera round a number to compare algorithms by, before the owner judges by eye.
2. **The follow camera of the throw screen is of the kind the article calls the most reactive.** In Keren's terms it locks to the plane's position, smooths with a spring, and aims ahead of the plane by its velocity at this instant. It has none of the article's means to keep the camera still: no window, no snap on events, no anchor in the room. The section [the follow camera today](#the-follow-camera-today-in-the-articles-terms) names three inputs that pass every wobble of the plane on to the picture. They are read from the code and not yet measured.
3. **Four techniques carry over to a plane thrown in a hall:** a window the plane moves in before the camera moves, with a slow drift back to the middle; a camera that rests on the room and takes only part of the plane's motion; a view that widens to hold the plane and what it relates to; and a camera move that an event of the flight starts. The section [what carries over](#what-carries-over-to-a-thrown-plane) says how each would look here.
4. **The views the owner and his tester named are, in these terms, three fixed places and one follow view.** A fixed place needs no follow algorithm for the eye, only for the direction of the look. That is why they are cheap and calm.

## What the article says

### Three demands

| Demand | In the article's words | For a plane in flight |
|---|---|---|
| Attention | The camera shows what the player needs to see | The plane large enough to read its attitude, and what tells where it is: the floor, its shadow, the walls |
| Interaction | What the picture does follows from the controls, and the player can predict it | Weak during the flight, because the player does nothing after the release. Strong before it (aiming) and in the replay (the time slider) |
| Comfort | Changes of the background are eased and have a cause the player sees | The whole problem of [request 129](../REQUESTS.md#r129) |

During a flight the player watches and does not steer. The article sets such cameras aside ("auto-scroll") and uses them only to show where a player would like to stand in the picture. So its advice on interaction counts for the aiming and the replay, and its advice on comfort for the flight.

### Why a camera is uncomfortable

The centre of the eye sees detail. The ring around it reduces the picture to patterns and reports changes of speed and direction at once, faster than the detail is understood. The sense of balance in the inner ear expects a matching motion of the body. A viewer on a chair gets none, and the two signals disagree; some people feel sick from it. The article says the effect is stronger in 3D than in 2D.

What follows: the plane may move in the picture as it likes. What must not jump is the motion of everything else.

### The techniques

| Keren's name | What the camera does | What it solves | Its weak point |
|---|---|---|---|
| "Position-locking" | Stays on the subject | Simple, fully predictable | Passes on every move of the subject |
| "Camera-window" | Stands still while the subject moves inside a window, and is pushed when the subject reaches the window's edge | No camera motion for small moves. Rastan Saga's window is as high as a jump, so a jump moves nothing | The subject drifts to an edge and stays there, with little view ahead. At the edge the camera goes from rest to full speed in one frame |
| "Position-snapping" | Drifts slowly back onto the subject inside the window | The drift to the edge | Slow by design |
| "Platform-snapping" | Stays still during a jump and centres when the subject lands | Jumps do not move the camera, and it still ends centred | Needs an event to snap on |
| "Speedup-push-zone", "speedup-pull-zone" | Speeds up gradually before the subject reaches the window's edge, or lets it cross the edge and catches up | The jump from rest to full speed at the edge | |
| "Lerp-smoothing" | Closes a fixed share of the gap to the subject in each frame | Sudden camera speeds; the most common method | Starts at once at full strength; a fast subject can reach the picture's edge before the camera catches up |
| "Physics-smoothing" | Is a body with a speed of its own that closes in on its goal | Starts and stops gently | Reacts later and can overshoot |
| "Static-forward-focus", "dual-forward-focus" | Leaves more room in the direction of travel; the second switches sides when the subject turns | The view ahead | A switch at every turn is itself a camera move. Super Mario World switches only after the subject has gone back a set distance |
| "Projected-focus" | Aims where the subject will be, from its speed now | The view ahead for free motion | Bad where the speed changes abruptly: a jump or a landing "don't extrapolate well" |
| "Target-focus" | Aims where the player points | The player decides the view | Needs an input that means a direction |
| "Region-focus" | Takes the middle between the subject and a fixed point of the room. In Geometry Wars the camera moves as the ship does, at half the speed | The player reads where they are in the room from the offset. The camera moves half as much | Needs an enclosed room |
| "Region-based-anchors" | Uses other settings in other parts of a level | A fast part and a puzzle need different views | Settings by hand per region |
| "Zoom-to-fit" | Changes the field of view, or steps back, until everything that matters is in the picture | Several things to see at once | A zoom is a background change too |
| "Position-averaging" | Aims at the mean of several subjects, with weights | Several subjects | One far subject drags the view |
| "Cue-focus" | Is pulled toward things in the world. Insanely Twisted Shadow Planet puts two rings around each: in the outer ring the pull grows, in the inner ring the camera ignores the subject | Shows what matters next without a cut | Rings by hand |
| "Gesture-focus" | Makes a prepared move when the subject does a certain thing | Drama and context | |
| "Camera-path", "cinematic-paths" | Runs on a prepared path, or leaves the subject for a moment | Foreshadowing, story | No player control |
| "Manual-control" | Lets the player move the view | Extra view on demand | Works only when the control is the obvious one: the wheel for zoom is, a shoulder button for panning was not noticed |
| Camera shake | Moves without cause from the controls | A force larger than the player | |

Two sentences of the article that the camera round should keep in view:

- On the vertical: the hard case for smoothing is "the fast acceleration and deceleration of jumping and landing". A plane that flutters, stalls or bounces off the floor is this case.
- On his own game: the best smoothing took the subject's speed into account. A fast subject gets an accurate camera, a slow one a gentle camera.

His rule for choosing: find what is particular to the game, look at games with the same problem, then build the camera for this game. Several of his examples size the window by a number of the game: the height of a jump, the width of a tree.

## What carries over to a thrown plane

The article is about a view from the side onto a flat world. The throw screen is a 3D hall, 120 m long and 30 m wide (`HALL` in `paper-geom`), and the camera both stands somewhere and looks somewhere. So each technique can act on the place of the eye, on the direction of the look, or on both.

| Technique | Here | Why it fits |
|---|---|---|
| Window with slow snap | The look stays where it is while the plane is inside a window in the middle of the picture. A plane at the window's edge pushes the look; a slow drift brings it back | A fluttering sheet swings a few centimetres to and fro. A window wider than that swing moves nothing. The window's size comes from a number of the flight: the amplitude of the swing of a blank sheet, or of the slow rise and fall of a glide |
| Snap on an event | The camera centres on the plane when it touches the floor or a wall, and when it comes to rest | The flight has few events, and each is a moment where the player expects a change |
| Region-focus | The eye takes only a share of the plane's motion along the hall and none of its small motions. In the limit it runs on a line beside the hall | The hall is an enclosed room. The walls then move slowly and steadily on screen, and the player reads the distance flown from the picture |
| Zoom-to-fit | A camera at a fixed place widens or narrows its view to hold the plane and one more thing: its shadow, the place of the throw or the place where it will land | This is the whole algorithm of a fixed view |
| Projected-focus, smoothed | The aim ahead uses the plane's velocity averaged over about half a second, not its velocity now | The article's own warning: it fails where the speed changes abruptly |
| Gesture-focus | Slow motion, or a closer view, that a stall, a bounce or the landing starts | The tester's "more slow motion" fits here. It is a design question for the round, not decided |
| Manual-control | The wheel zooms, a drag turns: the controls the fold screen has | The article's point is that the obvious control is the one that gets used |

What does not carry over: dual-forward-focus (a thrown plane rarely turns back), camera-paths and cue rings set by hand (the hall has no levels), position-averaging (one plane).

### The views of request 129 in these terms

| View | Eye | Look | Risk |
|---|---|---|---|
| The thrower's own | Fixed at the thrower's head | Follows the plane through a window, with zoom-to-fit as it gets far | At 30 m a plane of 28 cm is too small to read its attitude without a zoom; with a zoom the background moves faster |
| Fixed beside the hall | Fixed, at the middle of the hall's long side or at the side of the throw | The same | The plane is small at both ends |
| Waiting where the plane lands | Fixed near the place where this flight ends, which the program knows in a replay and can estimate in a first flight only from the plane's path so far | The same | In a first flight the estimate moves, and a camera that walks after its estimate is a follow camera again. Calm in a replay; in a first flight it needs a fixed place, such as a set distance down the hall |
| Follow, calmed | Region-focus or a spring with a window | Window with slow snap | See the next section |

## The follow camera today, in the article's terms

Read from `crates/paper-app/src/throw_stage/camera.rs` on `main` at 90d20dc. The round "throw loop" changes this file; the reading must be repeated on what it merges.

The camera is position-locking with physics-smoothing and projected-focus. The eye and the point it looks at each follow a goal as a critically damped spring (`Spring`, rates `EYE_RATE` 5 per second and `LOOK_RATE` 18 per second). Both goals are computed from the plane's centre of mass in each frame.

Three inputs pass the plane's small motions on to the picture. These are hypotheses from reading; no flight was measured for them.

1. **The look is locked to the centre of mass at 18 per second.** A spring that fast settles in about a fifth of a second, so it follows a swing of a few hertz nearly in full. The plane then stands still in the picture and the hall swings behind it. This is the reverse of what the article asks for.
2. **The eye rises with the angle at which the path points down, at this instant** (`RISE_WITH_DIVE`, 0.6 of the angle). The eye stands up to 6 m from the plane, so 10° more of dive moves the goal of the eye by about 0.6 m. A path that pitches up and down every second moves the eye up and down with it.
3. **Both goals lead by the velocity at this instant** (`motion × 2 / rate`). When the plane stalls or bounces, the velocity turns within a few frames and both goals jump with it. This is projected-focus in the case the article warns of.

The owner's remark that the camera "seems to speed up" ([request 85](../REQUESTS.md#r85)) may be the first second after the release, where the eye catches up with the plane (`CATCH_UP`); that is the article's jump from rest to full speed, eased here over one second. It is not checked.

## What to try

In this order, each on the same recorded throws from the session logs: a steady glide, a fluttering blank sheet, a stall with a dive, a flight that bounces, and the owner's hard throw.

1. **Measure first.** For each frame of a replay: how fast a point of the floor below the plane moves on screen, and how fast that speed changes; whether the plane is inside the picture's frame; how large it is. The follow camera of today gives the base line. This tests the three hypotheses above before anything is changed: switch one input off at a time and see which lowers the numbers.
2. **Smooth the two inputs that use the instant**: the dive and the lead take the velocity averaged over a time of the order of the plane's slow pitch swing. If the first hypothesis holds, this alone will not be enough.
3. **A window for the look**, sized by the measured swing of a fluttering sheet, with a slow snap and a snap at the floor.
4. **Region-focus for the eye**: the eye follows along the hall only.
5. **The fixed views**, with the look of step 3 and zoom-to-fit.

The round ends when the owner has seen each on the same throws and picked the follow view and the views to offer. A breaking test for a candidate: the plane leaves the picture in any of the recorded throws, or its attitude can no longer be read (it spans less than a twelfth of the picture's height) while it is within 15 m.

Not decided here: which view is the default, where the switch between views sits on the screen, and what starts slow motion.
