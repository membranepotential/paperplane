# Aesthetics: the hall as a place, and its sound

A proposal of 2026-12-12, not built. It answers the owner's remark that the flight hall is "fairly sterile, maybe even liminal" ([requests 182 and 183](../REQUESTS.md)). The work is row 12a of [the plan's order](../ROADMAP.md#the-order-from-here).

Back to the [documentation hub](../README.md). Related: [rendering](../rendering/README.md) holds the look that is built ([D14](../rendering/README.md#d14-stylized-papercraft)) and how the renderer draws it; [interface](../interface/README.md) holds the screens.

This page has no decisions yet. A decision gets its number when the owner has chosen a target picture.

## How we get there

The owner set the way on 2026-12-12:

1. This page states the proposal and shows the hall as the program draws it today.
2. The owner makes target pictures from these renders with an image generator and puts them into `docs/aesthetics/targets/`. He also makes example sounds and puts them into `docs/aesthetics/sounds/`.
3. Claude builds models, shaders and light towards the targets, and shows each step as the same views rendered again, next to the target.
4. For the sound, the examples decide whether the program plays recorded samples or makes the sound itself.

## The hall today

The hall is 120 m long, 30 m wide and up to 15 m high: the back wall stands 9 m behind the throw line and the far wall 111 m in front of it, so that a record flight fits. Curved timber arches carry a roof that is half an ellipse over walls 4 m high. Skylights run along the ridge, and the far wall has one large window with a grid of bars. The walls are grey-green boards. The floor is parquet with a line every metre and a number every 5 m. One sun lights the hall through the roof; the arches throw shadows on the floor and on one side wall. A thin haze takes some contrast from the far end.

The flight uses the same hall as the picture ([D93](../flight/README.md#d93-one-hall-for-the-flight-and-the-picture)): a plane hits the walls, the roof, the arches and the beams between them.

All pictures are 1280 by 800 points and come from one command, so that the same views can be rendered again after every change:

```sh
cargo run --release -p paper-render --example look -- <folder>
```

### The hall alone

| Picture | Where the eye is |
|---|---|
| ![The hall from the throw line](img/hall-from-throw-line.png) | `hall-from-throw-line`: on the throw line, 1.6 m up, looking down the hall. What a thrower sees. |
| ![The hall from under its ridge](img/hall-from-ridge.png) | `hall-from-ridge`: 13 m up under the ridge, behind the throw line, looking down the whole length. |
| ![The hall from a corner](img/hall-down.png) | `hall-down`: 7 m up near the dark side wall, looking across the floor to the lit wall. |
| ![The end behind the throw line](img/hall-home-end.png) | `hall-home-end`: 14 m down the lane, looking back at the throw line and the back wall. This is where a home end would stand. Today it is a bare dark wall. |
| ![One side wall](img/hall-across.png) | `hall-across`: at eye height, looking across the hall at the lit side wall, 20 m from the throw line. |
| ![The roof](img/hall-roof.png) | `hall-roof`: at eye height, looking up at the arches, the beams and the skylights. Planes would hang here. |
| ![The far end](img/hall-far-end.png) | `hall-far-end`: 80 m down the hall, 3 m up, looking at the far wall and its window. |
| ![The foot of an arch](img/hall-arch-foot.png) | `hall-arch-foot`: close to the lit wall, where an arch meets the floor. The materials close up. |

### With a plane

| Picture | What it shows |
|---|---|
| ![The dart in the hand](img/plane-in-hand.png) | `plane-in-hand`: the Classic Dart at the throw line, as the throw screen shows it before the throw. |
| ![The dart in flight from the side](img/plane-flight-side.png) | `plane-flight-side`: the dart 15 m down the hall and 2.2 m up, from the side, against the lit wall. |
| ![The dart in flight from behind](img/plane-flight-behind.png) | `plane-flight-behind`: the same moment from behind and above. |
| ![The dart low over the floor](img/plane-low-over-floor.png) | `plane-low-over-floor`: the dart 0.3 m over the floor with its shadow, 8 m from the throw line. |
| ![The dart 60 m away](img/plane-60m-away.png) | `plane-60m-away`: the dart 60 m down the hall, seen from the throw line. It is a few pixels large. |
| ![The workbench](img/workbench.png) | `workbench`: the fold screen's bench with its cutting mat. It is drawn as a place of its own today, not as an object in the hall. |

## Why it reads as sterile

- **It is very large and nothing gives it scale.** 120 m by 30 m are the proportions of a hangar. Without a thing of known size the eye has nothing to hold on to.
- **It is empty.** Nothing shows that anyone uses the hall, and nothing was ever left behind.
- **The light has one temperature.** The lit floor is warm, but the walls are grey-green and the roof is grey, so most of each picture is cool and flat. Shade does not gather in corners or where an arch meets the roof.
- **It has no outside.** The skylights and the window are white. The hall stands nowhere.
- **Everything repeats exactly.** Every arch, board and wall panel is the same as the next.

## The proposal

The owner judged each part on 2026-12-12; his words are in the second column.

| # | Part | The owner | What one would see |
|---|---|---|---|
| 1 | A home end at the throw line | "I really like 1 and 2" | The fold screen's workbench stands in the hall behind the throw line, with a lamp over it, a shelf with stacks of paper and a few finished planes, a stool and a rug. The fold screen and the throw screen become two views of one place. The lane in front of the throw line stays empty. |
| 2 | Low warm sun through tall windows | "I really like 1 and 2" | Tall windows in one side wall. Warm bands of light lie across the parquet, with cooler shade between them, and a little dust drifts in the beams. The walls take a warm wood tone in place of grey-green. |
| 3 | An outside | "maybe also helpful, but should be rendered coarsely and cheaply" | Behind the windows a sky that goes from pale to blue, and blurred shapes of trees. No detail: it is seen through glass and from far away. |
| 4 | Planes hanging from the beams | "also cool" | A few paper planes on threads under the roof near the home end, turning slowly. |
| 5 | Traces of use | "also cool, staying planes also cool" | The planes of earlier throws stay where they landed until the player clears them. A scuffed strip runs down the lane. Chalk marks stand where a long flight ended. |
| 6 | Wear and variation | "also cool" | Boards that differ a little in tone and grain, arches that are not all one colour, a floor that is less even near the throw line. |
| 7 | Sound | "a paper plane soft whoosh would be nice, with a thud when the plane hits something" | See [Sound](#sound). |

### What holds for all of it

- **The style stays** ([D14](../rendering/README.md#d14-stylized-papercraft)): cozy but technical, few things, each drawn with care. The home end is a handful of objects, not a furnished room. The white plane on warm wood stays the brightest and clearest thing in every picture.
- **The flight does not change.** The hall's shape belongs to the flight too ([D93](../flight/README.md#d93-one-hall-for-the-flight-and-the-picture)). Windows are openings drawn in a wall that stays where it is. Objects of the home end stand behind the throw line, where no flight starts. Hanging planes and planes left on the floor are drawn only; a plane in flight passes through them. Whether that looks wrong is a question for the first build.
- **It must run in a phone's browser.** The renderer has one sun, one shadow texture, no texture files and no compute shaders ([D15](../rendering/README.md#d15-forward-renderer-within-webgl2-limits)). Each part below names a way to build it inside these limits.

### How each part could be built

These are first ideas, to be checked against the targets. None is tried.

| Part | A way to build it | Cost in a frame |
|---|---|---|
| The home end | Simple meshes made in code, as the hall and the workbench are today; the lamp is a second, small light that reaches only the home end | Small: a few hundred triangles, one light with a short range |
| The warm sun | The sun's direction and colour change; the windows are openings in the hall's shadow texture, so that the bands on the floor come from the shadows that exist | None beyond today's |
| Shade in corners | The hall never moves, so how open each point is to the sky can be computed once when the hall is built and stored at its corners | None per frame |
| Dust in the beams | A few hundred small bright points, drawn only where the sun reaches | Small |
| The outside | A colour gradient and a few blurred shapes drawn in the window's own shader; no geometry | Very small |
| Hanging planes | The plane mesh that exists, drawn a few more times with a slow turn | One small draw per plane |
| Planes that stay | The landing pose of each earlier throw is kept, and its plane is drawn there | One small draw per plane; a limit of perhaps 20 |
| Wear and variation | The procedural wood gets a second, slow pattern per board and a darker strip along the lane | A few more operations in the floor's shader |

### What a reference game does

The owner named TrickShot Simulator (BeaTeb, on Steam since January 2025) as a game with cozy stages. Four pictures of its store page were looked at on 2026-12-12; they show one stage, a wooden attic. What they show, and what follows for the hall:

| What the pictures show | For the hall |
|---|---|
| A room at human scale under a low roof with beams | Only the home end can be this small. It needs something overhead: the lamp, a low shelf, the hanging planes |
| One family of warm colours, with a few small strong accents (red cups, a blue label) | Wood tones for walls and roof; the white plane and perhaps one accent colour at the home end |
| Soft light with dark corners and warm light that comes back from the wood | Shade computed once for the hall; a warm fill light from below in place of the cool one |
| A hanging lamp and a small round window that show where the light comes from | The lamp over the bench; windows whose light one can follow to the floor |
| A rug that breaks up the floor | A rug at the home end |
| Things with a story: shelves, boxes with writing, a framed picture | A shelf with paper and planes; perhaps a board with the best flights |
| The thrown things stay where they fell | The planes of earlier throws stay |

How that game computes its light is not known; the store pictures suggest that it is computed once for each stage (**unverified**).

Sources: [the game's store page](https://store.steampowered.com/app/3384190), read on 2026-12-12.

## Making the target pictures

For the image generator, so that a target can be built afterwards:

- **Keep fixed:** the shape of the hall (arches, roof, length), the place of the eye, the plane's shape and size, the distance numbers on the floor. A target that moves a wall cannot be built without changing the flight.
- **Free to change:** the light and its colour, the materials of walls, roof and floor, windows in the side walls, everything at the home end, what hangs from the roof, what lies on the floor, what is seen outside.
- **Most useful views:** `hall-from-throw-line` and `plane-in-hand` (what a player sees most), `hall-home-end` (where the new things stand), `hall-from-ridge` (the whole room and its light).
- **One mood across views.** A target is worth most when two or three views show the same room in the same light.
- **A prompt to start from:** "Keep the architecture and the camera exactly. A cozy timber workshop hall in low warm afternoon sun through tall side windows, light bands on the parquet floor, soft shade, a little dust in the light. Behind the throw line a workbench with a lamp, a shelf with paper and paper planes, a stool, a rug. A few paper planes hang from the roof beams. Stylized, simple shapes, realistic light, matt materials, few objects."

What the targets should settle:

1. The time of day: how low and how warm the sun is.
2. The colour of walls and roof.
3. How much stands at the home end before it is clutter.
4. The windows: their shape, on one side or on both.
5. Whether the far end stays empty or gets something to aim at.

## Sound

The program has no sound today. The owner wants a soft whoosh of the plane and a thud when it hits something.

| Sound | When | What drives it |
|---|---|---|
| Whoosh | While the plane flies | The plane's speed sets how loud and how bright it is; a flutter or a tumble could add a faster rustle |
| Release | At the throw | The speed of the throw |
| Thud or tap | The plane touches floor, wall, roof or a beam | The speed at contact sets the loudness; wood sounds different from the wall |
| Slide | The plane skids on the floor | The speed over the floor |
| Paper | A fold is made, the sheet is turned over, a crease is pressed | The kind of step, the length of the crease |
| The room | Always, very quiet | Nothing; it makes silence sound like a hall |

Two ways to make them:

| | Samples (recorded or generated files) | Synthesis (the program computes the sound) |
|---|---|---|
| Fits | Short single events: the thud, a fold, the release | Sounds that follow a value without a break: the whoosh with the speed, the slide |
| Costs | Files in the program and in the web build; several takes of each, or it repeats audibly | Code and tuning by ear; no files |
| Risk | A whoosh from a file does not follow the flight | A thud or a fold computed from noise can sound cheap |

The likely result is a mix: the whoosh computed from filtered noise that follows the speed, the short events as samples. The owner's examples decide it.

Examples that would help, each as its own file in `docs/aesthetics/sounds/`, without echo and without music:

1. A whoosh of a slow glide (5 m/s) and one of a hard throw (15 m/s), three seconds each.
2. A paper plane landing on a wooden floor: softly, and nose first.
3. A paper plane hitting a wooden wall.
4. One fold of a sheet of paper, and a crease pressed flat with a fingernail.
5. Ten seconds of a large quiet wooden hall.

Still open: which audio library plays sound natively and in the browser, where a page may only start sound after a press. It is chosen, with its licence checked, when the first sound is built.

## What is open

- Whether the home end and the fold screen's bench become one place, so that the camera moves from the bench to the throw line instead of cutting.
- Whether planes that stay can be picked up and thrown again.
- Whether a plane in flight may pass through the hanging planes.
- The far end of the hall.
