# paper-app

The `paperplane` program: the three steps Fold, Shape and Throw, their interface, and the shells that run them in a window, in the browser and without a window. It sits on top of the other crates: it keeps the fold program, asks `paper-fold` for the packet and the shaped plane, and hands the scene and the interface to `paper-render`. The interface design is decision D18 in [docs/interface](../../docs/interface/README.md); the application state follows [docs/architecture](../../docs/architecture/README.md).

## Architecture

The core holds the whole program and knows no window and no clock. Each frame it takes one frame's input and returns what to draw. Three shells feed it: the winit window (natively and in the browser), and the headless runner that tests, `--screenshot` and coding agents use.

```text
             winit window (native, browser)      headless runner (tests, --screenshot)
                          \                          /
            egui RawInput, size in pixels, pixels per point, time step
                                       |
                                       v
   core::Core::frame ──> state::App (plane, fold state, throw state, stage)
        |                     |
        |                     ├─ fold_stage::show   (Fold and Shape steps)
        |                     └─ throw_stage::show  (Throw step)
        v
   FrameOutput: camera, view rect, plane, overlay lines, egui shapes
                                       |
                                       v
                          paper_render::Renderer
```

| Module | What it holds |
|---|---|
| `core` | `Core`: application state plus the shell's own state (camera offset, sheet), and `frame`, which runs one frame. |
| `state` | `App`, `Step` (Fold, Shape, Throw) and `Stage`. Throw opens only with a `FlightReady` plane. |
| `plane` | `Plane`: the fold program, the only stored state of a plane (D6), and everything derived from it: the packet after each step, flat panels, the shaped plane. `Origin` (preset or blank sheet) and `Source` (menu or file). |
| `fold_stage` | The fold screen: crease pattern, steps list with the walk through the steps, sheet data, fold tools, hinge sliders. |
| `throw_stage` | The throw screen: throw sliders, flight readouts and record. Placeholder until the flight screen arrives. |
| `screen` | What the shell hands a screen each frame: `ScreenFrame` with the named panel areas and the 3D view's pointer, and what a screen returns, `ScreenOutput`. |
| `view` | Camera framing per step and the player's turn, zoom and pan on top of it. |
| `ui::theme` | Every colour, size and spacing of D18, the B612 fonts, and `apply`, which sets them on egui once. |
| `ui::widgets` | The shared widgets: panel, panel title, primary and tool buttons, sliders, readouts, hint line, graph paper, three-step control, tabs, menu. |
| `ui::layout` | Where everything goes: the wide layout with side panels, and the narrow one (below 720 points) with the pull-up sheet. |
| `ui::registry` | The test name and rectangle of every control drawn in a frame. |
| `ui::text` | The shell's words; each screen keeps its own in its `text.rs`. |
| `window` | The winit shell. Draws only on input, animation or a state change. |
| `headless` | The headless runner. Native only. |
| `web` | The browser's canvas, URL, safe-area insets, status message and test interface. Browser only. |
| `cli` | The command line of the native program. |

### Screens

A screen is a module with one entry point that the shell calls every frame while the screen is open:

```text
fold_stage::show(ui, frame: &ScreenFrame<FoldTab>, view: FoldView, state: &mut FoldState, plane: &mut Plane) -> ScreenOutput
throw_stage::show(ui, frame: &ScreenFrame<ThrowTab>, stage: &mut ThrowStage, state: &mut ThrowState) -> ScreenOutput
```

`frame.areas` names the places the screen fills: both side panels, or the open tab of the pull-up sheet; the tool row; the hint line. `frame.view` carries the pointer on the 3D view and the camera. A screen draws only with `ui::widgets` and keeps its text in its own `text.rs`. Each module's documentation describes its contract in full.

### Units

All interface input is in points. The shells divide by the pixel ratio before anything reaches the core, so the same finger path turns the camera by the same angle on every screen.

## Usage

Drive the program without a window, as the tests do. Control names are listed in [Test names](#test-names).

```rust
use paper_app::headless::Headless;
use paper_app::state::Step;

// A phone: 390 by 844 points at three pixels per point, touch sizes.
let mut app = Headless::new(390.0, 844.0).scale(3.0).touch(true);
app.tap("step-shape")?;
assert_eq!(app.step(), Step::Shape);
app.tap("sheet-grip")?;
app.advance(0.5);
assert!(app.is_visible("sheet-body"));
# Ok::<(), paper_app::headless::ScriptError>(())
```

Render what the runner shows. This needs a graphics adapter:

```rust,no_run
use paper_app::headless::Headless;

let mut app = Headless::new(1280.0, 800.0);
app.click("step-throw")?;
app.snapshot()?.save_png(std::path::Path::new("throw.png"))?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

Open a fold program file. A text that is no fold program gives a blank sheet that says why:

```rust
use paper_app::plane::{Plane, Source};

let plane = Plane::from_file("mine.ron".to_owned(), "not a program");
assert!(matches!(plane.source(), Source::File { unreadable: Some(_), .. }));
```

## Reference

### Native program

```sh
cargo run -p paper-app                                   # open the window
cargo run -p paper-app -- --step shape                   # open the Shape step
cargo run -p paper-app -- --program my-plane.ron         # look at a fold program
cargo run -p paper-app -- --screenshot shape.png --step shape --size 390x844 --scale 2 --touch --sheet
```

`paperplane --help` prints:

```text
Usage: paperplane [options]

Options:
  --screenshot <file.png>  Render one frame without a window, save it as PNG, and exit.
  --step <step>            Open this step: fold, shape or throw. Default: fold.
  --plane <name>           Start with a built-in plane, such as blank-a4-sheet. Default: classic-dart.
  --program <file.ron>     Start with the fold program in this file.
  --planes                 List the names of the built-in planes and exit.
  --size <width>x<height>  Window size in points. Default: 1280x800.
  --scale <ratio>          Pixels per point of a screenshot, like a phone's pixel ratio. Default: 1.
  --touch                  Use the sizes for touch screens.
  --sheet                  Open the pull-up sheet of the narrow layout in a screenshot.
  --help                   Print this help and exit.
```

| Option | Example | Notes |
|---|---|---|
| `--screenshot` | `--screenshot fold.png` | Uses the headless runner. If the plane cannot be read, folded or shaped, the picture shows why, the reason goes to stderr, and the exit code is 1. |
| `--step` | `--step throw` | A plane that cannot be thrown opens in the Shape step instead. |
| `--plane` | `--plane blank-a4-sheet` | Names come from the presets of `paper-fold`; `--planes` lists them. The last of `--plane` and `--program` wins. |
| `--program` | `--program crates/paper-fold/presets/classic_dart.ron` | The file format is described in the `paper-fold` README. |
| `--size` | `--size 390x844` | In points. Below 720 points wide the narrow layout opens. |
| `--scale` | `--scale 2` | 0.5 to 4. For screenshots; a window takes the screen's ratio. |

`WGPU_BACKEND` picks the GPU backend natively, for example `WGPU_BACKEND=gl` to try the OpenGL code that the browser's WebGL2 path also uses.

### Browser

Build from the repository root with [trunk](https://trunkrs.dev); `Trunk.toml` there points at `crates/paper-app/index.html` and writes `dist/`:

```sh
trunk build --release          # writes dist/
trunk serve --release          # builds, serves on http://127.0.0.1:8080 and rebuilds on change
```

Any static server works for `dist/`, for example `python3 -m http.server 8000 --directory dist`. trunk fetches the `wasm-bindgen` tool in the version `Cargo.lock` names.

The page uses WebGPU where the browser offers it on a real GPU and WebGL2 otherwise. WebGPU needs a secure context: `localhost` or HTTPS. While the program loads, and if it cannot draw at all, the page says so in plain text.

| URL parameter | Effect |
|---|---|
| `?backend=webgpu` | Use WebGPU even on a CPU fallback adapter. For tests of the WebGPU path. |
| `?backend=webgl2` | Use WebGL2 even where WebGPU works. |

The page fills the visible part of the window (`100dvh`), keeps controls out of notches and rounded corners (`viewport-fit=cover` and the safe-area insets), and draws one canvas pixel per device pixel.

### Controls

| Input | On the 3D view | Elsewhere |
|---|---|---|
| Mouse drag | Turns the view around the object. | Moves a slider. |
| Mouse wheel | Zooms. | Scrolls a panel. |
| One finger | Turns the view. | Taps a control; drags the sheet's grip up or down. |
| Two fingers | Pinch zooms, moving both moves the view. | |
| Left and up arrow keys | In the Fold step: the paper one step earlier. | |
| Right and down arrow keys | In the Fold step: the paper one step later. | |

Panels, bars and the sheet take the pointer from the view, so a drag on them never turns the camera. Each step starts with a framing that shows its object whole, beside the panels; turning and zooming start fresh on every step.

On a phone the side panels become one sheet at the bottom. Tap the grip or a tab to open it; tap the open tab or drag the grip down to close it.

### Test names

Every control registers a stable name and its rectangle each frame. The headless runner finds controls by these names; in the browser, `window.paperplane.controls` lists them in CSS pixels.

| Name | Control |
|---|---|
| `step-fold`, `step-shape`, `step-throw` | The three-step control. |
| `plane-menu`, `plane-<name>` | The plane menu and its entries, such as `plane-classic-dart`. |
| `view` | The 3D view. |
| `sheet-grip`, `sheet-body`, `tab-<name>` | The pull-up sheet: grip, open body, tabs (`tab-steps`, `tab-pattern`, `tab-balance`, `tab-throw`, `tab-flight`). |
| `fold-previous`, `fold-next`, `fold-step-<n>` | The walk through the steps; `fold-step-0` is the unfolded sheet. |
| `tool-<name>`, `direction-valley`, `direction-mountain` | The fold tools. |
| `hinge-<step>` | The slider that opens the fold of a step (counted from 0). |
| `throw-speed`, `throw-angle`, `throw-tilt`, `throw`, `replay` | The throw screen. |

### Browser test interface

`index.html` creates `window.paperplane`; the program fills it after every frame.

| Field | Value |
|---|---|
| `ready` | `true` once the first frame is drawn. |
| `backend` | `"webgpu"` or `"webgl2"`. |
| `step` | `"fold"`, `"shape"` or `"throw"`. |
| `layout` | `"wide"` or `"narrow"`. |
| `sheetOpen` | Whether the pull-up sheet is open. |
| `frames` | How many frames the program has drawn. |
| `controls` | Test name to `{ x, y, width, height, enabled }` in CSS pixels. |
| `rect(name)` | One entry of `controls`, or `null`. |

## Testing

```sh
cargo test -p paper-app                                              # all of the below
cargo test -p paper-app --lib                                        # logic: layout, theme contrast, plane, command line
cargo test -p paper-app --test shell                                 # the program through the headless runner, no GPU
cargo test -p paper-app --test snapshots                             # pictures against references, needs a GPU
PAPERPLANE_UPDATE_SNAPSHOTS=1 cargo test -p paper-app --test snapshots   # rewrite the references
```

| Kind | Covers |
|---|---|
| Unit tests | Layout switch at 720 points, panels never cover the view, the sheet, safe areas, touch sizes, colour contrast of 4.5:1, the 4-point grid, units, step names, command line, plane loading. |
| `tests/shell.rs` | Steps clickable and going back keeps the plane, Throw closed for a broken plane, the plane menu, layout switch on resize, sheet by tap and drag, tabs, the walk through the steps by list, buttons and keys, camera gestures equal at 1 and 2 pixels per point, pinch and wheel zoom, panels keep the pointer, an idle window sleeps. |
| `tests/snapshots.rs` | Each step on a desktop (1280 by 800) and a phone (390 by 844 at 2 pixels per point), the open sheet, a plane that does not fold. References in `tests/snapshots/` at half size; differences between GPUs and drivers pass. Without a GPU each test prints `SKIPPED` and passes; a failure writes the picture and a difference image to `target/snapshot-failures/`. |
| A test of this README | The options section above equals `paperplane --help`. |

The browser tests live in [web-tests](../../web-tests/README.md).
