# paper-app

The `paperplane` program: the plane gallery, the three steps Fold, Shape and Throw, their interface, and the shells that run them in a window, in the browser and without a window. It sits on top of the other crates: it keeps the fold program, asks `paper-fold` for the packet and the shaped plane, and hands the scene and the interface to `paper-render`. The interface design is decision D18 in [docs/interface](../../docs/interface/README.md); the application state follows [docs/architecture](../../docs/architecture/README.md).

## Architecture

The core holds the whole program and knows no window and no clock. Each frame it takes one frame's input and returns what to draw. Three shells feed it: the winit window (natively and in the browser), and the headless runner that tests, `--screenshot` and coding agents use.

```text
             winit window (native, browser)      headless runner (tests, --screenshot)
                          \                          /
            egui RawInput, size in pixels, pixels per point, time step
                                       |
                                       v
   core::Core::frame ──> state::App (plane, each screen's state, stage)
        |                     |
        |                     ├─ gallery::show      (start screen)
        |                     ├─ fold_stage::show   (Fold and Shape steps)
        |                     └─ throw_stage::show  (Throw step)
        v
   FrameOutput: camera, view rectangle, paper, lines, egui shapes, picture work
                                       |
                                       v
                          paper_render::Renderer
```

| Module | What it holds |
|---|---|
| `core` | `Core`: application state plus the shell's own state (camera offset, sheet, menu, About panel, the software warning), and `frame`, which runs one frame: layout, top bar, sheet, the open screen, and the scene made from what the screen returns, in the setting of the step. Its parts in `core/`: `screens` (runs the gallery or a step, changes screens), `chrome` (top bar, menu, About, sheet), `cover`, `scene`, `rest`, `saving`, `session_log`. |
| `graphics` | `Graphics`: the graphics API and adapter the program draws with, in words a player reads, and whether the adapter is a software renderer. |
| `state` | `App`, `Step` (Fold, Shape, Throw) and `Stage` (the gallery or a step). Throw opens only with a `FlightReady` plane. Says what moving between screens does to their state. `state/shelf.rs` holds the shelf and Save, `state/work.rs` the plane in work. |
| `screen` | The contract between the shell and the screens: `ScreenFrame` in, `ScreenOutput` out; `GalleryFrame` for the gallery, which returns `gallery::Shown`. See [Screens](#screens). |
| `plane` | `Plane`: the fold program, the only stored state of a plane (D6), and everything derived from it: the packet after each step, flat panels, the shaped plane. `Origin` (a gallery entry) and `Source` (where the plane came from, and whether the player has changed it since). |
| `pictures` | `Pictures`: the pictures of planes the gallery asks for, one texture per `Slot`; `PictureTextures`, the shell's side, which renders them into `SceneTexture`s of the renderer. |
| `gallery` | The plane gallery: the grid of cards, and the page of one plane with its turnable picture, fixed views, fold steps, facts and sources. |
| `fold_stage` | The fold screen. Fold step: choose a fold line by dragging between landmarks of the paper, see the paper that will move, fold a valley, a mountain or a crease, both sides at once with "Mirror"; choose what the line does from the moves the engine accepts for it (plain fold, tuck, inside or outside reverse fold), with what goes under paper outlined dashed; steps list with undo, redo, delete and the walk through the steps; crease pattern, sheet data, balance. Shape step: hinge sliders (both sides alike), bent corners, and handles on the plane that set the same angles. |
| `throw_stage` | The throw screen, the Throw step: a throw by aim and hold or with exact values, the section "Simulation" with the switch "Paper bends" (D73) and the paper's stiffness, the force arrows (D115), the flight with the screen's camera that follows the plane, a view the player turns and zooms (D91), and readouts, the result card, the replay, "Throw it 20 times", the flight record and the balance drawing. |
| `view` | The shell's orbit camera: `Orbit` (what a screen asks it to frame) and the player's turn, zoom and pan on top of it. |
| `ui::theme` | Every colour, size and spacing of D18, the B612 fonts, and `apply`, which sets them on egui once. |
| `ui::pen` | The pens every line is drawn with, on drawings and in the 3D view: ink, pencil, valley, mountain, problem, marker. |
| `ui::number` | Numbers as text: `typed_number` reads what the player types, with a decimal comma or point and a unit; `shown_number` writes a number for the player, never as a negative zero such as "-0.0". |
| `ui::widgets` | The shared widgets; the table at the top of the module lists them. |
| `ui::layout` | Where everything goes: the wide layout with side panels, and the narrow one (a window below 720 points of width or below 540 of height) with the sheet. |
| `ui::room` | The smallest sizes Paperplane shows its screens at, one staircase for a finger's controls and one for a mouse's (`FOR_A_FINGER`, `FOR_A_MOUSE`, `Smallest::of`), and `TooSmall::of`, which says whether a screen is enough and, if not, which message replaces the screens (D111). |
| `ui::registry` | The test name and rectangle of every control drawn in a frame, and the paper surfaces of the frame. |
| `ui::dump` | Every piece of text a frame draws, for tests. |
| `ui::text` | Text the shell shows and text that more than one screen needs; each screen keeps its own in its `text.rs`. |
| `window` | The winit shell. Draws only on input, animation or a state change. `window/` holds the GPU connection (`gpu`), the event handling (`events`) and the platform differences (`platform`). |
| `frames` | `Frames`: who asked for each of the window's last 20 frames, and the rule for the one frame the window draws again before it sleeps. See [Time](#time-and-drawing-again). |
| `headless` | The headless runner. Native only. |
| `golden` | Snapshot comparison for tests: a text list and a picture per reference. Native only. |
| `web` | The browser's canvas, URL, safe-area insets, status message and test interface. Browser only. |
| `storage` | Saving: the plane file, the stores, the shelf "My planes", the record of the plane in work. See [Saving](#saving). |
| `journal` | The session journal: events, the input record, the kept planes, and the reader's summary and replay. See [Session journal](#session-journal). |
| `cli` | The command line of the native program. |
| `probe` | A screen that exists only in tests and uses every part of the screen contract. See [Tests of a screen](#tests-of-a-screen). |
| `random_play` | The random player, test only. See [The random player](#the-random-player). |

### Screens

A screen is a folder under `src/` with one `show` function, which the shell calls once per frame while the screen is open. The shell owns the window, the layout, the top bar, the sheet and the camera's controls. A screen owns its panels, its tools, its hint line, and what the 3D view shows. The types are in `screen`; each screen's module documentation repeats its own part.

#### Entry points

```rust,ignore
// src/gallery/mod.rs: the start screen, also opened by the plane button
pub fn show(ui: &mut egui::Ui, frame: &GalleryFrame<'_>, state: &mut GalleryState, shelf: &[Saved], current: Option<Item>)
    -> Shown;

// src/fold_stage/mod.rs: the Fold step (FoldView::Flat) and the Shape step (FoldView::Shaped)
pub const TOP_BAR_BUTTONS: usize;
pub fn show(ui: &mut egui::Ui, frame: &ScreenFrame<'_, FoldTab>, view: FoldView, state: &mut FoldState, plane: &mut Plane)
    -> ScreenOutput;
impl FoldState { pub fn plane_replaced(&mut self); }

// src/throw_stage/mod.rs: the Throw step
pub const TOP_BAR_BUTTONS: usize;
pub fn show(ui: &mut egui::Ui, frame: &ScreenFrame<'_, ThrowTab>, stage: &mut ThrowStage, state: &mut ThrowState)
    -> ScreenOutput;
impl ThrowStage {
    pub fn enter(plane: FlightReady, state: &mut ThrowState) -> ThrowStage;
    pub fn plane(&self) -> &FlightReady;
}
```

The shell stores `GalleryState`, `FoldState`, `ThrowState` and `ThrowStage` and needs them to be `Debug + Clone`, the three states also `Default`. It reads one field of them: `tab`, the open tab of the sheet, in `FoldState` and `ThrowState`. Everything else in them belongs to the screen.

#### What a screen gets

| Parameter | What it is |
|---|---|
| `ui` | The egui `Ui` of the whole window. The screen draws in its areas with `ui::widgets`. |
| `frame.areas.panels` | `PanelAreas::Sides { left, right }` in the wide layout: draw both with `widgets::panel`. `PanelAreas::Sheet { tab, body }` in the narrow one: draw the content of `tab` into `body` with `widgets::panel_body`; `body` is `None` while the sheet is closed. The shell draws the sheet, its grip and its tabs. |
| No bar at the bottom | The shell draws none (D116). A screen puts its tools and its hint over the view or into its panels: free buttons (`widgets::free_button`), a free note for the hint (`widgets::free_note`, which wraps the text into the lines its place has and cuts the rest with an ellipsis; `widgets::free_note_fits` says, by the same rule, whether a text shows whole), and a strip across the bottom of the view (`widgets::bottom_strip`) for a timeline. |
| `frame.areas.top_bar` | The screen's place in the top bar, wide enough for `TOP_BAR_BUTTONS` buttons: fill it with `widgets::row` and `widgets::icon_button`. Undo and redo of the fold screen go here. |
| `frame.view.response` | Pointer input on the free part of the 3D view: hover, clicks, drags. |
| `frame.view.rect` | The free part of the view in points. |
| `frame.view.projection` | The camera of the picture now on screen, with `to_screen(point)` (world to window) and `ray(pos)` (window to a line of sight in the world; `Ray::hit_plane` meets it with a plane such as the sheet on the floor). Also as `frame.view.to_screen` and `frame.view.ray`. |
| `frame.dt` | Seconds since the last frame, at most `screen::MAX_DT` (0.1 s). See [Time](#time-and-drawing-again). |
| `view`, `plane` (fold) | Which of the two steps is open, and the plane. The fold screen changes the plane only with `Plane::set_program`; the packet, the flat panels and the shaped plane follow by themselves. A change of the shape alone (every frame of a dragged slider) keeps the folded packets and shapes the plane anew; another sheet or other steps fold everything anew. |
| `stage`, `state` (throw) | The plane as a `FlightReady` inside the stage, so the throw screen never sees a plane that does not fold; and what the screen keeps between visits. |
| `frame.area`, `frame.pictures`, `current` (gallery) | Everything below the top bar; the pictures of the planes (see [Pictures](#pictures)); and the gallery entry the plane being built still is, if any. |

#### What a screen returns

`ScreenOutput` has five fields. `ScreenOutput::new(scene, camera)` fills the other three for a still picture.

| Field | Meaning |
|---|---|
| `scene.paper` | The paper in the hall, or in the Fold step on the workbench (see [The workbench](#the-workbench)): `Placed { geometry: Arc<PlaneGeometry>, pose }`. The plane's own geometry (`Plane::flat_after`, `FlightReady::geometry`) is shared without a copy; a geometry the screen computed for this frame, such as one frame of a fold animation, goes in with `Arc::new`. `None` shows the empty hall. |
| `scene.ghost` | A flap where a fold would put it: convex outlines in the world, `GhostTone::Allowed` or `Refused`. |
| `scene.lines` | Lines in the world, each with a pen of `ui::pen`: fold lines, the outline of a facet in the way, the trail, force arrows. `SceneContent::polyline`, `outline` and `arrow` add them. The shell draws them in the theme's colours with the renderer's line patterns (`paper_render::LinePattern`): a pen with `Dash::Dashed` (valley) draws dashed, one with `Dash::DashDot` (mountain) dash-dot with round dots; the dashes are as long on screen as the pen's dashes in a drawing, at any distance. |
| `scene.marks` | Dots on world points: `MarkKind::Landmark` and `MarkKind::SnapTarget`. |
| `camera` | `CameraRequest::Orbit(Orbit { subject, yaw, pitch, room })`: the shell's orbit camera frames `subject` and the player turns, zooms and moves it; the player's changes last while the same step stays open, also when the subject moves, so an orbit around a flying plane is a chase camera. `CameraRequest::OrbitAnew(Orbit)`: the same, but the shell first drops the player's turn, zoom and move; a screen returns it in the one frame in which it cuts to another subject or another view of it, and `Orbit` in the frames after. `CameraRequest::Set(Camera)`: a camera the screen places itself, such as a side view; the shell does not turn it. The throw screen places every camera this way, the player's own view too, and reads the drag, the wheel and the pinch itself (`Pointer::Screen`, [D91](../../docs/interface/README.md#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)). |
| `pointer` | `Pointer::Camera` leaves this frame's pointer input on the view to the orbit camera. `Pointer::Screen` says the screen used it, for example to drag a corner of the sheet; the camera then stays still. |
| `animating` | True while something moves by itself. See [Time](#time-and-drawing-again). |
| `request` | `Request::GoTo(step)` or `Request::OpenGallery`: the shell opens that screen in the next frame. |

`gallery::Shown` has `choice: Option<gallery::Choice>`, what the player chose for the shell to do, and `animating`. A choice opens a plane of the gallery or the shelf (`Choice::Open(OpenPlane { item, at })`, `item` a `gallery::Item`), asks to rename a saved plane (`Choice::Rename(id)`; the shell's name dialog asks), duplicates, deletes or writes a saved plane, or opens a file ([Saving](#saving)). `at` is a `Destination`: `FoldFromStart` opens the Fold step at the bare sheet, with every step still ahead (the shell calls `FoldState::start_at_the_sheet` after `plane_replaced`); `Step(step)` opens that step, the Throw step only for a plane that flies (D86). The step tabs in the top bar, pressed while a plane's page is open, become the same choice for the plane on the page.

What D18 asks for, and the part of the contract that carries it:

| D18 | Use |
|---|---|
| Preview of a fold before it is made | `scene.ghost` for the flap, `scene.lines` with `Pen::VALLEY` or `Pen::MOUNTAIN` for the fold line, `Pen::PROBLEM` and `GhostTone::Refused` for a refused fold. |
| Fold animation | A new geometry in `scene.paper` each frame, and `animating: true` until it ends. |
| Snapping | `scene.marks`; `Metrics::snap_distance` (from `widgets::metrics`) is how near the pointer must be, in points; compare in window coordinates with `frame.view.to_screen`. |
| Magnifier on touch | `widgets::magnifier(ui, name, focus, frame.view.rect)` gives a `Lens`; draw the surroundings of the point into it with `Lens::line`, `mark` and `ghost`, in window coordinates from `frame.view.to_screen`. |
| Which flaps move | `widgets::choice_list` at the pointer; `choice_list_with` ticks the choice in force. |
| Valley, mountain or crease | `widgets::segmented`: a choice among a few options as one control of joined cells. |
| Undo, redo, discarding later steps | `frame.areas.top_bar` with `widgets::icon_button`; `widgets::confirm_dialog`, which owns Enter (confirm) and Escape (cancel): call it before the screen reads the keyboard, and the screen does not see the two keys. |
| Plane in flight | `scene.paper` with the pose of the moment. |
| Chase and side cameras | `CameraRequest::Orbit` around the plane's position, or `CameraRequest::Set`. |
| Trail, force arrows | `scene.lines`: `polyline` and `arrow`. |
| The throw arrow (D118) | Over the view, by the throw screen (`throw_stage::hud::handles`): the scene's lines are too thin for a handle. |
| Live values | `widgets::live_readout`, `widgets::gauge`, and `widgets::scale_gauge` for a value on a scale with a good range and named marks. |
| A number the player sets | `widgets::labelled_slider`, or `widgets::number_slider` when the player must also be able to type the exact number. |
| Replay | `widgets::time_slider` in a `widgets::bottom_strip`. Its answer holds the slider's rectangle (`TimeSlider::slider`), and `widgets::slider_handle_inset` says how far the handle's centre stays from its ends, for marks drawn on the slider. |
| Result of a flight | `widgets::overlay` with `widgets::result_card` and buttons. |
| Balance drawing, flight record | `widgets::graph_paper` gives a `Canvas`; draw with the pens, `widgets::paint_mark` and `Canvas::label`. |
| Plane gallery | `widgets::plane_card` or `plane_card_with` and `widgets::picture`, with `frame.pictures`. |

#### What a screen may and may not do

A screen may:

- draw in the areas it is given, and float `widgets::overlay`, `overlay_of_width`, `choice_list`, `confirm_dialog` and `magnifier` over the view;
- read input from `ui` and from `frame.view.response`;
- keep any state it likes in its own state type;
- ask for another screen with `request`.

A screen may not:

- edit `core.rs`, `state.rs`, `screen.rs`, `view.rs`, `pictures.rs`, `headless.rs`, `golden.rs`, anything in `ui/`, or another screen's folder. If the kit lacks something, the screen's author asks the owner of the shell for it;
- style egui widgets itself or use a colour, size or font that is not in `ui::theme`: it builds from `ui::widgets` and `ui::pen`;
- draw outside its areas, except with the floating widgets;
- call `Context::request_repaint`: it returns `animating` instead;
- measure time itself: it adds up `frame.dt`;
- count on being called when it is not open, or keep anything outside its state type.

The shell promises: `show` runs exactly once per frame while the screen is open and never otherwise; the areas do not overlap each other or the top bar; every panel, bar and floating widget takes the pointer from the 3D view behind it; `frame.view.projection` is the camera of the picture the player sees; a card of `overlay` or `overlay_of_width` is never cut: while one shows, the sheet pulled up from the bottom leaves `frame.view.rect` as high as the tallest card of the frame before (D37), so the view of a screen can change its height when a card appears or goes.

While the menu or the About panel of the shell is open, the screen behind it gets no input at all: `ui.input` holds no key that is down, no key event, no pointer position and no wheel, and `frame.view.response` senses nothing. A key that went down before the panel opened counts as released. A screen that reads keys with `ui.input(|i| i.key_down(..))` therefore needs no check of its own. A dialog of the screen (`confirm_dialog`, `info_dialog`, which call `registry::record_dialog`) covers the shell's chrome from the frame it first shows: the shell applies a press on the top bar, the sheet's grip or a tab, and the camera's gestures on the view, only after the screen ran and only if it drew no dialog. A choice on the sheet therefore shows from the next frame.

The warning about a software renderer has its own strip of the layout (`Layout::notice_bar`), between the top bar and everything a screen draws in; the areas of a screen begin below it, so no card or panel of a screen can lie under the warning.

Two rules of input hold for every control: a press that ends on the control it began on is a click however long it lasted, so no control can give a long press a meaning of its own; and a touch the system cancels counts as lifted, never as still down.

#### The workbench

The Fold step takes place at the workbench behind the throw line (`Setting::Workbench` of `paper-render`), Shape and Throw in the hall. A screen does not need to know: it lays flat paper on the floor around `screen::WORK_SPOT`, and the shell shows that spot of the floor on the bench's cutting mat. The shell moves the paper, ghost, lines, marks and camera that the screen returns by the same distance, and hands the screen a projection in the screen's own frame, so `frame.view.ray(pos).hit_plane(point, DVec3::Y)` still finds the paper at height 0. The setting changes in the frame after the step does, as a cut: a cross-fade would need two scenes drawn at once, which the renderer does not offer, and D18 has no fades.

#### Time and drawing again

The window draws only when something changes: on input, or when the last frame asked for another. A screen asks by returning `animating: true`; the shell then draws the next frame at once. When the screen returns `false`, the window sleeps until the next input. Two tests prove it: `probe::tests::a_screen_animates_and_then_the_window_sleeps` for the core, and the browser test "an idle program stops drawing" for the window shell, which the headless runner does not go through.

A frame the GPU did not draw is drawn again, a bounded number of times in a row; see [GPU errors](#gpu-errors). A frame it drew is not repeated. The rule is `Frames::after_frame`, which the window calls after every frame; `the_frame_causes_name_who_asked_and_the_window_sleeps_after_the_last` in `tests/shell.rs` runs the real program under it without a window.

When the time a frame asked for has come, the window asks for the frame and sets the event loop back to waiting for events. Left at "wake at" a time that has passed, winit's web runner woke the event loop again at once, and again, until the browser's animation frame came: in a hidden tab, which gets none, for ever. The browser test "a timer wakes the event loop once" delays the animation frames to show it.

`frames::Frames` records who asked for each of the last 20 frames: the window event by winit's name (`CursorMoved`), `timer` (the time an earlier frame asked for has come), `next` (the frame before asked for the next one at once: a screen that animates, or egui), `picture` (a picture of the gallery was rendered or is tried again), `connected` (the GPU), `retry` (the GPU did not draw the frame before), and the places in the program that asked egui for a frame, as file and line. `paperplane --frame-causes` prints one line per frame to stderr, such as `frame 412: CursorMoved`; in the browser the same lines are `window.paperplane.frameCauses`, and the browser tests print them when the program does not come to rest.

#### GPU errors

The renderer says what became of each frame (`FrameOutcome`, `RenderError`). Two pure rules in `graphics::faults` decide what follows, and the window carries them out. `react` takes the frame's outcome, a small record of the frames before (`Streak`) and whether the window draws with less already (`Core::lightened`) to a `Reaction`. `Link` is where the window stands with the GPU: connecting, connected, waiting for the browser to give a lost WebGL context back, or given up; only a connected window has a GPU to draw on, so a frame on a lost one cannot be written. A table test checks `react`; a property test visits every state the two rules can reach, by every outcome, and checks that the window never draws again without end, never rests while its surface is gone, and never reconnects without end.

| What became of the frame | The window | Checked |
|---|---|---|
| Drawn | Nothing; the record and the count of reconnects start afresh. | Table test |
| Skipped: the window is hidden | Nothing: showing it asks for a frame. | Table test |
| Skipped: no frame in time, or the surface no longer fits | Draw again (`retry`), at most 3 times in a row; then the next input draws. | Table test |
| Skipped: the surface was taken away | The same the first time; the second time before a frame is drawn, whatever came between: connect anew, as for a lost device. | Table test, property test |
| Out of memory | Free every picture of the gallery, draw with `Quality::Low` at one pixel per point, draw again. If it comes back: the notice "The graphics card is out of memory; pictures are simpler now." | Table test; the notice and the lighter pictures in unit tests |
| Device lost | Drop everything on the GPU and connect anew by the path of the start. The core stays, with the plane and the step; it renders the pictures anew and sends egui's font texture again (`Core::gpu_replaced`). After 2 connections without a drawn frame: "Paperplane lost the graphics card and cannot reconnect to it", with "Start Paperplane again" or "Reload the page". | `tests/gpu_faults.rs` on this machine's GPU, also with `WGPU_BACKEND=gl`; in the browser with WebGPU |
| Refused by the GPU | Reported once on the console; drawing goes on. | Table test |

A device can also be lost while the window sleeps, as when a driver resets. The renderer then calls back (`Gpu::on_lost`), the window asks for a frame, finds the device lost, draws nothing on it, and connects anew, without waiting for input. Drawing nothing matters in Firefox: a page that draws on a destroyed WebGPU device gets no more animation frames. The browser tests destroy the device through `loseDevice()` and, past the program, from the page itself while the program sleeps. `window::Drawing::new` builds what the window draws with on each new GPU; `tests/gpu_faults.rs` uses it and `Link` too, so it runs the window's own reconnect.

A picture of the gallery that the GPU cannot render is the business of its slot (`pictures`): after running out of memory it is tried again at half the width and height after the next frame, into a texture of that size, twice at most; a refused one shows plain paper, not its older picture, until its scene or size changes; a lost device forgets every picture, and the window connects anew. A failed connection at the start says which graphics API is missing, with a hint (install the driver; reload or try another browser), never a panic text. A failed connection after a loss, a lost WebGL context included, says that the graphics card was lost.

In the browser WebGL loses its context with a driver reset or when too many pages use the GPU. The page hears of it (`webglcontextlost`) and tells the window at once, before the context can come back: the window drops everything on the GPU then, because WebGL ignores deletes while the context is lost and warns of each one after it is back. The page says "Reconnecting to the graphics card…" and nothing is drawn; when the browser offers the context back, the window connects anew. The browser tests use `WEBGL_lose_context`, once with the context given back before the next frame. wgpu 30 does not report a lost WebGL context to the program (its GL backend has no handler for it), which is why the page listens itself.

No press outlives the window's focus. When the window loses the focus, is hidden, a touch is cancelled, or in the browser the pointer leaves the canvas, no release follows, so the window ends every press itself: each mouse button egui holds goes up, and each touch that is down is cancelled (`window::ends_every_press`). Otherwise a button held over a focus loss stayed down in egui, and a press held behind the menu held back all input behind it. `tests/window_presses.rs` checks it for each button.

Five window events ask for no frame, because nothing the program draws can differ after them: `CursorEntered` (the `CursorMoved` that follows says where the pointer is, and asks), `TouchpadPressure` (nobody reads it, and a trackpad sends it in a stream), `Occluded(true)` (the window is hidden), `CloseRequested` (the program ends, or the core asks `quit-unkept`, and the window then asks for the frame that shows it) and `Destroyed` (the program ends). Every other event that egui-winit answers with "repaint" still draws a frame: all pointer, touch, key and focus input, modifiers (egui shows them in drags), files dragged over the window, the theme, the size and the pixel ratio.

Because the window sleeps, the real time between two frames can be minutes. `frame.dt` is therefore cut to `MAX_DT` (0.1 s), and never negative or not a number. A flight that adds `dt` stands still while nothing is drawn and goes on from there.

#### Slow starts

Two moments take long enough to notice. Measured on 2026-12-10 with a release build (GTX 1650; load average 8 from other work, and about half these times on the idle machine); `cargo test -p paper-app --release --test shell -- --ignored start_times --nocapture` and the browser test "the time of the two slow starts is recorded" print them again.

| Start | Native | Browser | What the player sees |
|---|---|---|---|
| The gallery's first frame, which folds and shapes every plane | 17 to 53 ms for the first two frames | Firefox 64 to 196 ms, Chromium 120 to 590 ms, Chromium in software 310 to 860 ms. In Chromium 94 to 193 ms of it are the program's frame; the rest is the renderer's first draw. | In the browser the page's "Loading Paperplane…" stays until this frame is on screen. |
| Working a plane out for flight: the flight model with the handling values (`flight::Airframe::new`), then the stiffness (`Airframe::stiffen`) | The model 5 to 18 ms, the stiffness 29 to 254 ms (the blank sheet the least, the Classic dart the most) | 210 to 380 ms for the frame that does both for the Classic dart, on the four graphics card profiles in two runs | Nothing, if the player looked at the plane first: see below. Otherwise the frame of the click says "One moment: getting the plane ready to fly." (`widgets::busy_note`), the next frame enters the step with the model, and the frame after it works out the stiffness with the hall already on screen. |
| How the plane bends (`Airframe::prepare_bending`, D73), which every throw needs since its rule of folding up is the bending model's (D68) | 0.1 to 1.5 s on a thread of its own (load average about 20) | One frame of 600 to 970 ms for the Classic dart, with the switch "Paper bends" off or on | With the switch on, the line "Working out how this paper bends." for 1.0 s of frames natively; with it off, nothing natively. Natively the first frame after 1.0 s of frames takes the model, and waits for the thread only if its work still runs (D77). In the browser a line ("… how this paper bends." or "… from which speed this plane folds up."), then one frame that blocks. A throw made before then waits in the hand, and the hint line says "One moment: working out how this plane bends. Then it flies."; it flies when the model is taken, or Escape calls it off. |
| Entering the Throw step for a plane that is worked out | 0.3 to 3.5 ms for the frame of the click, 1 to 3 ms for the first frame of the step | 5 to 24 ms for the longest frame while the step opens (230 to 510 ms before the plane was worked out ahead) | The step opens in the frame of the click. |

Each of the two pieces is one call into `paper-flight`, which the shell cannot split, and the browser build has no second thread. So the shell does the work when nobody waits for it:

- `flight::Airframes` (in `ThrowState`) keeps the airframe of every plane worked out so far, 16 at most; the one used longest ago goes. A plane is its shaped geometry: a plane the player changes and changes back, or opens again from the gallery, is found there and not worked out again. `flight::builds()` counts the two pieces of work per thread, and the tests count with it.
- `Core::get_ready_to_fly` runs after every frame. When the player has rested for `REST_BEFORE_WORK` (0.3 s), it works out one piece for the plane that the open screen offers to throw (`App::next_to_fly`): the plane of the gallery's open page, the plane in the Shape step, and a gallery plane in the Fold step that nobody has changed. The next frame does the next piece; natively a third piece starts the bending model on its own thread, which the browser leaves to the Throw step. While a plane waits, the frame asks for a frame at the end of the rest, so the work happens in a window that would otherwise sleep.
- Rest is: no key, no button, no wheel, no finger on the screen, and nothing that moves by itself. While a button or a finger is down, as during the drag of a slider in the Shape step, the shell does not even ask whether the plane is ready. A pointer that only moves is rest. A plane the player is folding by hand is not worked out between two folds.
- `Core::open_step` says "One moment" only for a plane whose flight model is missing.

What remains is the frame that does the work: for up to a quarter of a second (half a second in the browser) the program does not answer, once per plane, 0.3 s after the player's last action. A player who acts in that moment sees their input late. A player who clicks "Throw it" within 0.3 s of opening a plane's page waits as before. Both need `paper-flight` to work the stiffness out in pieces or faster.

#### Moving between screens

| The player | What happens to state |
|---|---|
| chooses another step | The plane, `FoldState`, `ThrowState` and `GalleryState` stay. The player's turn and zoom of the 3D view start fresh. |
| chooses the open step | Nothing. |
| goes from Fold to Shape or back | The same screen with the same `FoldState`; only `view` changes. |
| enters Throw | `ThrowStage::enter(plane, &mut state)` builds a new stage. Throw is offered only for a plane that folds and shapes. |
| leaves Throw | The stage is dropped, so a flight in progress ends. What should survive belongs in `ThrowState`. |
| opens the gallery | Nothing is lost; leaving it through the step control returns to the plane as it was. |
| opens a plane from its page (a button or a step tab) | If the plane in work has unsaved changes (`App::unsaved`), the shell asks first with `widgets::question_dialog` (test names `replace-plane-confirm`, `replace-plane-save`, `replace-plane-cancel`), before the gallery reads the keys; "Keep mine" changes nothing, "Save mine first" saves (through the name dialog on a first save) and then opens. Otherwise, and after "Open": the fold program is replaced, `FoldState::plane_replaced` is called, and the step of the `Destination` opens: Fold after `FoldState::start_at_the_sheet`, or the step. `ThrowState` stays. |

#### Pictures

The gallery shows pictures of planes. Each frame it asks for every picture it draws with `frame.pictures.get(slot, size_in_points, PictureScene { paper, camera, setting })` and gets `PictureState::Ready(picture)` or `Pending`; `widgets::plane_card` and `widgets::picture` take that value. A `Slot` is where a picture appears: the card of a plane, the large picture of a plane's page, a small one beside it. The shell renders the scene without the interface into a `SceneTexture` of the renderer, which egui shows without reading pixels back, so pictures work natively and in the browser alike. It renders one picture per frame, after drawing the frame; renders a slot again, into the same texture, when its scene changes (another geometry, camera or setting) or its size in pixels does; shows the older picture until then; and frees the texture of a slot that a frame did not ask for. The headless runner renders the pictures when it takes a snapshot.

#### Saving

The design is in [docs/interface/saving.md](../../docs/interface/saving.md) (D50 to D52, D87, D127). The code is in `src/storage/`:

| Module | Holds |
|---|---|
| `format` | `PlaneFile`: a name and a fold program, written as a versioned RON envelope (`.paperplane`); `PlaneFile::read` refuses a newer, unknown, damaged or foreign text with a `ReadError`. |
| `store` | `Store`, the four operations every platform implements (`read`, `write`, `remove`, `planes`), its keys, `StoreError`, `PlaneId`, and `MemoryStore`. |
| `library` | `Library`: the shelf "My planes" on a store, files in and out, and the record of the plane in work. Whatever changes or hands out a stored plane (`save`, `rename`, `duplicate`, `file_of`) reads it from the store first, so a second window's writes are not undone; `rename`, `duplicate` and `file_of` return a `FetchError` for a plane the store no longer has or cannot read. |
| `work`, `keeping` | `Work`, the record of the plane in work, and `Keeper`, which decides when it is written (at most every 2 s, at once before closing, and every 2 s again after a failed write). |
| `folder` (native) | `FolderStore` in the data folder with atomic writes, each through a temporary file of its own; `SharedFolder`, the folder of plane files where no file dialog can be shown; `read_file`, which reads only a regular file and at most one byte past 1 MiB. |
| `dialog` (native) | `DialogFiles`, the native `Files`: "Save to a file" and "Open a file" through a `FileDialog`, with `SharedFolder` where none can be shown. `SystemDialog` is the system's dialog through the crate `rfd`, which answers on a thread of its own and wakes the window; `ScriptedDialog` answers from a script in the tests. A dialog answers how it was closed (`Closed`: a file chosen, or cancelled). `can_show` checks whether a dialog can be shown, from what it reads of the system through `Surroundings` (D127). |
| `browser` (browser) | `BrowserStore` on `localStorage`; `BrowserFiles`: the download and the file picker. |
| `files` | `Files`, plane files in and out: `DialogFiles` natively, `BrowserFiles` in the browser, `MemoryFiles` for the headless runner and the tests. A dialog and the browser's picker answer after the frame that opened them: the core takes the answers (`Answered`) with `Files::take_answered` before each frame. A file written into or listed from the folder of plane files carries its `FolderUse`: `Usual` for memory files and session logs of format 7, `NoDialog` natively where no dialog can be shown, which the player reads. |
| `suite` | The checks every store passes, also with two programs on one store; run on all three stores. |
| `text` | What the player reads about saving; `Failure`, what was tried (`Tried`) and why it failed, with a sentence for each. |

`state::App` holds the `Library` (the memory store until the shell calls `App::open_store`), which saved plane the plane in work is, and whether the plane in work is kept. `App::open_store(library, KeepWork)` reads the shelf and, with `KeepWork::Restore`, the record of the plane in work; it turns keeping on only after the record was read or set aside, so a record it could not read is never overwritten. `App` offers `save_again`, `add_to_shelf`, `new_plane_name`, `save_offer`, `unsaved`, `unsaved_changes`, `plane_name`, `open_saved`, `rename`, `duplicate`, `delete`, `add_file`, `file_of_plane`, `file_of_saved`, `work`, `keep` and `keep_now`. Whether the plane has unsaved changes is derived from the stored program. The gallery shows the shelf through `gallery::show`, which returns what the player chose (`gallery::Choice`) for the shell to do.

The shell's side is `core/saving.rs`:

- The window hands the core a `core::Storage` (the library on the platform's store, `Files`, and the folder to name in sentences) with `Core::attach_storage(storage, KeepWork)`, which calls `App::open_store`. With `KeepWork::Restore` the core opens the plane in work as kept and writes it after frames (`App::keep`); `WindowOptions::keep_work` is `KeepWork::Never` after `--plane`, `--program` or `--step`. The headless runner attaches no storage and keeps the memory store; the random player attaches memory storage that a few planes fill. Neither writes to the disk.
- The ids of new planes are seeded from the system's random numbers (`crypto.getRandomValues` in the browser), so that two tabs draw different ones.
- The menu offers "Save", "Save as a copy" and "Save to a file" outside the gallery, as `App::save_offer` says, and "Rename" while the plane in work is a saved plane; Ctrl+S is "Save" where "Save" is on, and "Save as a copy" for a preset, which offers no "Save". A save that puts a new plane on the shelf (the first "Save", every "Save as a copy") asks for its name first (D87). `core/asking.rs` holds every question of the shell in one slot, `Shell::asking`, so that only one is open at a time: `Asking::Name { naming, typed }`, `Replace` (another plane over unsaved changes), `Quit` (and `Quit(NotKept)` after the plane in work could not be kept) and natively `File`, the list of "Open a file" where no file dialog can be shown. A plane file dropped while one is open does not open. `widgets::name_dialog` checks the name with `Library::check_name` as the field holds it after the frame's typing, and returns a name only once it is taken (`Named::Confirm`). `App::save_again` replaces a plane on the shelf and asks nothing; `App::add_to_shelf(name)` adds a new one.
- "Quit Paperplane" (natively only: `Opening::quit`, set by `run`; the core learns it through `Core::offer_quit`) quits at once without unsaved changes, and otherwise asks with what is kept (`ui::text::quit_question`). `Core::quits` tells the window, which keeps the plane in work and ends the event loop.
- The gallery's choices go through `App`; a plane that replaces one with unsaved changes asks first, on the gallery (`Asking::Replace` in `Shell::asking`). A file dropped onto the window, picked in the browser or chosen in the system's open dialog goes onto the shelf and opens the same way (`Core::open_file`). The save dialog's file is written where the player chose; "Cancel" changes nothing and is logged (`save-file-dialog`, `open-file-dialog`).
- Every sentence about saving shows in the notice strip (test name `saving-notice`, its buttons `saving-notice-action` and `saving-notice-dismiss`): a confirmation fades after 5 seconds, a problem stays until dismissed.
- The window has the plane in work written at once when it closes, when the page hides (`WindowEvent::Occluded(true)`, the browser's `visibilitychange`) and when the page is left or kept for the back button (`ApplicationHandler::exiting` and `suspended`, the browser's `pagehide`).

The headless runner, the random player and every test use the memory store or a temporary folder, never the player's data folder.

#### Text

Each screen keeps its words in its own `text.rs`, as constants and small functions, so that all text can be read and translated in one place per screen. Text that the shell or more than one screen shows is in `ui::text`: the names of planes (`origin_name`, which reads presets through `preset_name`, the one place that asks `paper-fold`), step names, and the reasons a plane cannot be folded, shaped or thrown.

#### Tests of a screen

A screen keeps its tests and its snapshot references in its own folder, such as `src/fold_stage/tests.rs` and `src/fold_stage/snapshots/`. Tests drive the whole program with `headless::Headless` by test names, and compare with `golden::check("src/fold_stage/snapshots", "name", &mut app)`. Every control a screen draws gets a test name through the widget that draws it.

`src/probe.rs` is a screen that exists only in tests. It uses every part of the contract: its own geometry and camera, an animation, lines, marks and a ghost, the top bar, a request, and widgets no screen uses in that form, such as a gauge on a scale. Read it as an example.

#### Who owns what

| Workstream | Owns | Fills |
|---|---|---|
| D, fold screen | `src/fold_stage/` | Both side panels or three tabs, the free tool rows over the view with the hint under them, two top-bar buttons, the 3D view of the Fold and Shape steps. Changes the plane. Exports `paint_crease_pattern` to the crate, which the gallery draws its crease pattern with. The shell calls `FoldState::plane_replaced` and `FoldState::start_at_the_sheet`, and names the first tab "Shape" in the Shape step with the screen's own text. |
| E, throw screen | `src/throw_stage/` | Both side panels or two tabs, the tools at the foot of the throw panel or over the view, the hint, the timeline strip, the 3D view of the Throw step, the result card. Reads the plane. |
| V, plane gallery | `src/gallery/` | Everything below the top bar of the start screen. Chooses the plane. |
| Shell | Everything else in this crate, and `web-tests/` | |

### How the code works

One section per screen, then the two shells. Each says what the screen takes in, its states and how they change, how one frame runs, where each part lives, where its words and tests are, and which decisions it carries out. Every screen follows the same split: the decisions are plain functions on plain data, and the egui code around them draws and reads input.

#### The gallery

**Inputs.** `gallery::show` takes the `GalleryFrame` (the areas of the layout and `frame.pictures`), its `GalleryState`, the saved planes as `&[Saved]`, and `current`, the entry the plane in work still is. It returns `Shown`: at most one `Choice` for the shell (open a plane in a step, rename, duplicate, delete, save to a file, open a file) and whether to draw again.

**States.** `GalleryState` holds the page, the gallery's planes, the shelf "My planes", and a question while one is open.

| State | What changes it | Next state |
|---|---|---|
| `Page::Grid` | a card opened by a click or Enter | `Page::Detail` of that plane |
| `Page::Grid` | "Open a file" | the same page; `Choice::OpenFile` |
| `Page::Detail` | "Back" | `Page::Grid`, the keyboard focus on that card |
| `Page::Detail` | "Open this plane", "Fold it step by step", "Throw it", "Rename", "Duplicate", "Save to a file" | the same page; the `Choice` for the shell (the shell asks for the new name) |
| `Page::Detail` of a saved plane | "Delete" | the same page with `deleting` set |
| `deleting` | "Delete" / "Keep it" | `Page::Grid` and `Choice::Delete` / no question |
| `Page::Detail` of a saved plane deleted elsewhere, such as in another tab | the next frame | `Page::Grid` |

**One frame.** `take_shelf` folds a saved plane only when its program changed; the gallery's own planes are folded once (`OnceLock`). The question is drawn first: it owns Enter and Escape, and the page behind it takes nothing in a frame in which it asks. Then `grid::show` or `detail::show` draws the page and returns an action, which sets the next page or becomes the `Choice`. The frame asks to be drawn again when the page or the question changed, because the pictures asked for in this frame showed the state before the change.

| File | What it holds |
|---|---|
| `gallery/mod.rs` | `GalleryState`, `Page`, `Choice`, `show` and the question before a delete. |
| `gallery/grid.rs` | The grid: a card per plane, grouped by kind, the shelf, the keyboard focus. |
| `gallery/detail.rs` | The page of one plane: the turnable picture, the fixed views, the steps, the facts, the main action and the others. |
| `gallery/text.rs` | Every word of the gallery. |

**Tests.** `gallery/tests.rs` drives the gallery through the headless runner; `gallery/shelf_tests.rs` calls `show` in a bare egui context with a library of its own; `gallery/snapshots/` holds the grid on a desktop and a phone, the grid with a broken dart, and the page of a plane.

**Decisions.** [The plane gallery](../../docs/interface/README.md#the-plane-gallery) (D18); the shelf and its questions are D51 in [saving.md](../../docs/interface/saving.md#d51-a-saved-plane-is-an-id-in-a-small-store).

#### The Fold step

**Inputs.** `fold_stage::show` takes the `ScreenFrame`, `FoldView::Flat`, its `FoldState` and the `Plane`. It changes the plane only through `Plane::set_program`, so the fold program stays the only stored state (D6).

**States.** What the player is in the middle of is one value, `Action`:

| `Action` | Meaning |
|---|---|
| `Line(Gesture<Pick>)` | Choosing a fold line; `Gesture::Idle` at rest. |
| `Choosing(Menu)` | A list of the free rows is open: the tool, the kind of fold, the flaps, the moves of the line. |
| `Confirming { .. }` | A fold at an earlier step waits for the answer whether the later steps may go. |

The pointer moves a `Gesture` through these states (`Gesture::after`, one call per frame):

| State | Pointer | Next state |
|---|---|---|
| `Idle`, `Proposed` | press on a point at a measure along an edge | `Touched`: a click or a turn of the view, not known yet |
| `Idle`, `Proposed` | press on another point or an edge | `Dragging` |
| `Idle`, `Proposed` | press beside everything | unchanged; the press turns the view |
| `Touched` | comes up where it went down | `Chosen` |
| `Touched` | moves away | the line that waited before, or `Idle`; the drag turns the view |
| `Dragging` | let go on a second thing | `Proposed` with the line |
| `Dragging` | "Point to point": let go over an edge or a crease, away from the marked points | `Proposed`: the point lands on that line under the pointer, or at the yellow dot near it where the fold runs through a corner (`carry`, [D121](../../docs/interface/README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)) |
| `Dragging` | let go where it was taken | `Chosen` |
| `Chosen` | press on a second thing | `Proposed` |
| `Dragging` | the press is taken away (focus lost, a second finger) | `Lost` until the pointer is up, then `Idle` |

A proposed line waits for "Fold", Enter, another line, or Escape. `propose` turns it into the steps the engine accepts (with the mirrored partner and the flaps) or into the reason it refuses.

**One frame.** `fold_stage::show` brings the state up to date with the plane, settles the history and works out the balance while the pointer is up, and draws undo and redo. Then `folding::show` runs: the question about later steps first (it owns Enter and Escape), then the keys, then `Sight::refresh`, which asks the engine only when the packet shown or the side it is seen from changed. `folding::draw` draws the panels, the free rows over the view (`folding/tool_row.rs` on `tools::draw`, [D88](../../docs/interface/README.md#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)), the hint in the place of the note under the top row or as a free line at the bottom of the view (`tools::hint`, [D116](../../docs/interface/README.md#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats)), and returns at most one `Command`; `FoldState::apply` carries it out. A question asked in this frame is drawn in this frame.

| File | What it holds |
|---|---|
| `fold_stage/mod.rs` | `FoldState`, `Action`, `Command`, `FoldState::apply`, `show`, undo and redo. |
| `fold_stage/pick.rs` | What the pointer can take hold of on a packet: points and edges. |
| `fold_stage/gesture.rs` | `Gesture`: from pointer input to a line the player chose. |
| `fold_stage/align.rs` | `Aligning`: the tool "Align", from one action per alignment to the engine's pair and its lines (D112). |
| `fold_stage/carry.rs` | A point of "Point to point" dragged onto an edge or a crease: where on the line it lands, under the pointer or snapped to a fold through a corner or a crease end ([D121](../../docs/interface/README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)). |
| `fold_stage/propose.rs` | From that line to the steps the engine accepts, or the refusal. |
| `fold_stage/move_list.rs` | The list of "Other folds": with a line, "What the line does" (D56); without one, or for a crease, "What a fold line can do", each move with what it needs (D120). |
| `fold_stage/steps.rs` | The program as a list of entries, undo and redo, the walk through the steps. |
| `fold_stage/settle.rs` | An edit of the steps, and what of the shape stays after it. |
| `fold_stage/sight.rs` | What is derived from the packet in the view, kept until it changes. |
| `fold_stage/bench.rs` | Where the flat packet lies in the world. |
| `fold_stage/hint.rs` | What the hint line says when the plane is broken (D40). `tools::hint` draws it in the place of the note under the top row (D116). |
| `fold_stage/folding.rs`, `folding/` | The Fold step's frame and drawing; `folding/` holds the input, the drawing into the view, the wording, the journal notes, the free rows and the measure and reason cards, and what "Align" (`aligning.rs`, D112) and the choice of a spine (`spines.rs`, D113) do in the frame. |
| `fold_stage/tools.rs` | The free rows of both steps: their places in the view as pure functions of its size (`flow`, `places`), the camera that frames the paper below them (`framed_between`), the icons, the keys of the tools, and `draw`. The buttons are `widgets::free_button` (`ui/widgets/free.rs`). |
| `fold_stage/pattern_view.rs` | The crease pattern large over the view, with zoom and pan. |
| `fold_stage/panels.rs` | The step list, the crease pattern, the sheet readouts and the balance drawing, which both steps show. |
| `fold_stage/text.rs` | Every word of the Fold and Shape steps. |

**Tests.** `fold_stage/tests/` holds one file per subject: folding each preset by hand (`presets.rs`), editing, the moves, refusals, a broken plane, dialogs, the phone, the shape step, the journal's notes, and the findings of two reviews. `fold_stage/snapshots/` holds the main states on a desktop and a phone.

**Decisions.** [Folding by hand](../../docs/interface/README.md#folding-by-hand) with [mirrored folds](../../docs/interface/README.md#mirrored-folds) and [tucks and reverse folds](../../docs/interface/README.md#tucks-and-reverse-folds); [D56](../../docs/interface/README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills), [D57](../../docs/interface/README.md#d57-paper-that-goes-under-paper-is-previewed-as-a-dashed-outline-without-ghost); D27 and D40 in [docs/folding](../../docs/folding/README.md#d27-what-the-fold-screen-decides-for-the-player).

#### The Shape step

**Inputs.** The same `fold_stage::show` with `FoldView::Shaped`; leaving the Shape step ends any `Action` that belongs to the Fold step (`Action::in_view`).

**States.** At rest the action is `Line(Gesture::Idle)` and the step shows the shaped plane with a slider per fold that can open and per bend, and the handles on the plane ([D128](../../docs/interface/README.md#d128-a-dot-by-each-fold-and-bend-of-the-shaped-plane-sets-its-angle)): `handles::Handle` is a dot by the line of a fold or bend with its circle (`Swing`) and what it sets (`Sets`, the steps or bends of one slider). The handles are derived from the program, with one more shape per slider, and kept in `Sight::handles` until the shape changes. In every frame `handles::spread` places the dots a control's height apart where their lines allow, and `handles::shown_at` and `handles::taken_at` say which handle shows and which a press takes. A press on a dot makes the action `Action::Holding(Holding)`, which keeps the handle and the camera's subject as they were at the press; every frame it gives the slider's command (`Command::Hinge` or `Command::BendAngle`) for the value nearest the pointer, and letting go ends it. Escape gives the angle of the press back; Escape, undo or redo during a hold make the action `Action::HoldEnded`, which keeps the rest of the drag from the camera until the button is up. "Bend a corner" (key B) makes it `Action::Bending(Bending)`: the player marks the bend's line on the shaped plane as it stands in the view, with the same `Gesture` as a fold line, and `Bending::beside` says that the last click or tap met no paper ([D114](../../docs/interface/README.md#d114-a-bend-line-is-marked-on-the-shaped-plane)); Enter makes the bend, Escape ends it. The line is stored on the finished packet, as before. A slider moved past what the engine accepts keeps its last value that works; `FoldState::refused` holds a `ShapeRefusal` with the control (`ShapeControl::Hinge` or `Bend`) and the reason, which the control shows.

**One frame.** `shaping::show` reads Escape, Enter and B, refreshes `Sight` for the packet seen from above, and draws either the shaped plane with its sliders (`shaped`) or the bend in progress (`bending`). The returned `Command` goes through `FoldState::apply`. A refusal new in this frame is noted once for the journal. The balance is worked out when the pointer is up, not while a slider moves.

| File | What it holds |
|---|---|
| `fold_stage/shaping.rs` | The Shape step's frame, the sliders, the handles it finds and draws, the bend in progress. |
| `fold_stage/handles.rs` | The handles (D128): where a dot sits and how it turns, read from two shapes of the plane, and the value under the pointer. |
| `fold_stage/aim.rs` | Where the pointer falls on the shaped plane, and where a place of the finished packet shows on it, seen by the viewer (D114). |
| `fold_stage/orient.rs` | Where the nose of a shaped plane is and which way is up (D27), and where a point of the sheet lies on a panel (`Lay`). |
| `fold_stage/settle.rs` | What of the shape an edit of the steps keeps. |
| `fold_stage/panels.rs` | The balance drawing. |

**Tests.** `fold_stage/tests/shaping.rs`, `fold_stage/tests/handles.rs`, and the `shape-*` (with `shape-handle-*`) and `bend-*` pictures in `fold_stage/snapshots/`.

**Decisions.** The paragraph on shaping in [Folding by hand](../../docs/interface/README.md#folding-by-hand); the balance drawing in [The three drawings](../../docs/interface/README.md#the-three-drawings).

#### The Throw step

**Inputs.** `throw_stage::show` takes the `ScreenFrame`, the `ThrowStage` of this visit and the `ThrowState`, which outlives the visit: the settings, the way to throw, the switch "Paper bends", the paper's stiffness, the switch "Forces", the aim, the flight record and the airframes of the last 16 planes. The stage reads the plane (`FlightReady`) and never changes it. A plane that cannot fly gets a stage without a session, and the screen says why.

**States.** `Session::phase` is one `Phase`:

| `Phase` | What changes it | Next |
|---|---|---|
| `Aiming`, hand open | a drag of the arrow's head or shaft (`arrow::dragged`) | `Aiming`, hand open, with the strength or the angle the arrow then shows (D118) |
| `Aiming`, hand open | by aim and hold: a press on the plane (`throw-plane`), or Space | `Aiming`, charging; a press that is up again in the same frame throws with the arrow's strength (`Flying`) |
| `Aiming`, hand open | with exact values: a click on the plane, Space or "Throw" | `Flying`; before the bending model is there, `Aiming`, waiting |
| `Aiming`, waiting | the bending model is there / Escape or the right button | `Flying` or `Series` / `Aiming`, hand open |
| `Aiming`, charging | let go over the hall | `Flying`: within `SHORT_PRESS` with the arrow's strength, later with the charge the gauge showed; before the bending model is there, `Aiming`, waiting |
| `Aiming`, charging | let go on "Cancel" or beside the hall; Escape or the right button; the pointer leaves; the window loses the focus | `Aiming`, hand open |
| `Flying` | the flight ends | `Landed` |
| `Flying` | a click on the plane, Space, "Throw" or "Skip to the end" | `Flying`, at full speed to the end |
| `Landed` | "Slow-motion replay", the timeline's play button or slider, a press on an event, or Shift and a drag sideways in the view (D119) | `Replay` |
| `Landed` | the card's close (`card-hide`) / "Show the result" (`card-show`) | `Landed` without / with its card |
| `Replay` | "Back to the result" | `Landed` |
| `Landed` | a click on the plane | `Aiming`, hand open |
| `Landed`, `SeriesDone` | Space | by aim and hold `Aiming`, charging; with exact values `Flying` |
| `Landed`, `Replay`, `SeriesDone` | "Throw again" | `Aiming`, hand open, set up as the last throw, throwing nothing ([D90](../../docs/interface/README.md#d90-throw-again-puts-the-plane-back-into-the-hand-repeat-the-throw-throws-it-once-more-and-the-timeline-stays)) |
| `Aiming`, hand open, `Landed`, `Replay`, `SeriesDone`, once a throw was made | "Repeat the throw" | `Flying`, the last throw with the scatter of a series throw (`Phase::to_repeat`) |
| `Aiming`, `Landed`, `Replay`, `SeriesDone` | "Throw it 20 times" | `Series` |
| `Series` | the last throw lands / "Stop" | `SeriesDone` / `Aiming`, hand open |
| any that starts a flight | the flight model refuses the throw | `Aiming` with the reason |

"The last throw" is one value, `SetThrow`: what the player set, not what flew. Every phase holds it, so nothing the pointer or a field does afterwards changes what "Repeat the throw" throws (D90). The camera tool (`camera-follow`) changes no phase: it gives the screen's camera back after the player turned or zoomed the view (D91).

**Presses after a change (D92).** For `SWAP_GUARD` (0.35 s) after the screen became another, and until a pointer button that was down in that time is up, `Session::takes_presses` is false: the view gets no press (`Controls::without_presses`) and `panels::Presses` draws every control of the phase off. "Another" is another phase, or the result's card taken away or put back (`phase::Face`). Keys are not guarded. The guard keeps a double click from pressing the control that took the place of the first one. The pointer aims nothing by itself: only a press on the view sets the aim, and while it is held the pointer over the view moves it.

`ThrowStage::told` reports the phase as `ToldPhase`, with the flight on the card, to the journal, the browser's test interface and the random player.

**One frame** (`Session::show`): read the input once (`Controls::read`); advance the phase with it and the frame's time (`Session::advance`); draw the panels, the tools, the timeline and the cards, which return at most one `Command`; carry it out (`Session::obey`); draw the charge gauge while charging and the handles of the plane and the arrow (`hud::handles`); build the scene and the camera. Then, from the second frame of a visit on, the airframe works out its stiffness and starts its bending model beside the frames, and takes the model in the first frame after 1.0 s of frames, waiting for its thread only if that still runs. In frames without a flight it scans for the mark "can fold up" of the angles that are set ([D77](../../docs/interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)), one test throw started or 100 physics steps a frame, with the line "Looking for the speed it can fold up at." meanwhile, in a place that keeps its height so that nothing moves when it goes ([D80](../../docs/interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps)); a throw of the player's that folds up lowers the mark of its angles. A flight runs at most a fixed number of physics steps per frame, so a slow device shows it in slow motion.

| File | What it holds |
|---|---|
| `throw_stage/mod.rs` | `ThrowStage`, `ThrowState`, `show`, the constants of the stage. |
| `throw_stage/session.rs` | `Session`: the frame in order, the transitions, the throws they start, the guard for presses (`takes_presses`). |
| `throw_stage/phase.rs` | `Phase` and the data of each state. |
| `throw_stage/controls.rs` | `Controls`: the input of one frame. |
| `throw_stage/scene.rs` | The 3D view: the plane, the trail, earlier throws, the force arrows, the camera. |
| `throw_stage/forces.rs` | The force arrows (D115): where weight, lift and drag start, how long they are in units of the weight's arrow, the cut arrow, and the labels over the view. The forces themselves are `paper_flight::forces`. |
| `throw_stage/arrow.rs` | The throw arrow (D118): its ends in the hall, what a press takes (`Targets`, `Grip`), and the arrow a drag of its head or shaft sets (`dragged`). |
| `throw_stage/told.rs` | `Told`, `ToldPhase`, `ToldFlight`. |
| `throw_stage/flight/` | `Airframe` and `Airframes`, the bending model's work, the scan for the mark "can fold up" (`fold_search.rs`), `Flight` in progress, `Flown`. |
| `throw_stage/settings.rs` | The throw settings, the aim, the charge, the error of the arm, the scatter of a series. |
| `throw_stage/panels.rs`, `hud.rs`, `balance.rs`, `record.rs` | The panels and cards, the charge gauge, the cancel field, the throw arrow and its handles, the balance drawing, the flight record. |
| `throw_stage/camera.rs`, `rest.rs` | The camera that follows the plane, and the player's own view, which the screen turns and zooms itself ([D91](../../docs/interface/README.md#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase)); how a landed plane comes to rest. |
| `throw_stage/text.rs` | Every word of the Throw step, and the words for the flight report. |

**Tests.** `throw_stage/tests/` holds the two ways to throw, input, flying, landing, the report, bending paper, the mark "can fold up" against the plane's own throws (`fold_mark.rs`, with the sweep of the gallery to run by hand), layout, errors and edges, the repeat of a throw (`repeating.rs`) and the guard for presses (`presses.rs`), snapshots and pictures; `throw_stage/flight/tests.rs` tests the flights themselves. `throw_stage/snapshots/` holds the main states on a desktop and a phone.

**Decisions.** [Throwing](../../docs/interface/README.md#throwing) (D18), [D73](../../docs/interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending) and [D77](../../docs/interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at); the flight report is [D20](../../docs/flight/README.md#d20-a-flight-report-from-the-trajectory-and-the-model), the release shape [D61](../../docs/flight/model.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load), the rule of folding up [D68](../../docs/flight/model.md#d68-one-fold-up-rule-with-and-without-bending), [D117](../../docs/interface/README.md#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view), [D118](../../docs/interface/README.md#d118-an-arrow-at-the-plane-sets-the-throw) and [D119](../../docs/interface/README.md#d119-shift-and-a-drag-sideways-scrub-the-flight).

#### The two shells

The window (`window.rs`) and the headless runner (`headless.rs`) drive the same `Core`. The window turns winit events into egui input in points, draws only on input, animation or a state change (`frames.rs` records who asked), and handles a GPU that stops drawing through `graphics::faults`; the same code runs natively and in the browser, where `web.rs` adds the page's parts. The headless runner feeds scripted input at 60 frames a second, finds controls by test name, and renders a frame with the real renderer only for a snapshot. Both can run the core through the journal's `Recorder`, which writes every call; see [Session journal](#session-journal). Saving is in [Saving](#saving).

### Session journal

The program writes down what happens in a session, so that a later reader can find the moment of a complaint, see what the player did and what the program answered, and play the session again without a window. The design is in [docs/architecture/logging.md](../../docs/architecture/logging.md) (D63 to D65, D78, D81); the code is in `src/journal/`. The player reads it as "session log". Nothing of it leaves the machine.

| Part | What it is |
|---|---|
| `Journal` | The handle: `emit` an event, `thrown` and `landed` for a throw, `keep_program`, `flush`. Off, it costs one branch per call. |
| `Recorder` | Stands between a shell and the `Core`: one method per entry point of the core, which writes the call into the input record and forwards it. Around each frame its `Observer` writes the events that follow from what the core shows. |
| `folder::open` | The native sink: a folder per session under `$XDG_STATE_HOME/paperplane/sessions/`, named by its local start, with `events.jsonl`, `input.jsonl` and `planes/`; `latest` names the newest. |
| `browser::open`, `browser::download` | The browser's sink: a ring kept in `sessionStorage` in pieces of 16 KiB, of which a copy writes only those that changed (D81), and the whole session as one file. |
| `read`, `summary`, `replay` | The reader's tool: read a session folder or a downloaded file, leaving out and naming a damaged line; a timeline per page load with the time of day, the rows of the step list and numbered throws, and how the session ended; a replay into a fresh core, checked against the recorded events (`replay::Check`), with pictures at every throw's end and at a frame or a time of day. |

Every event line holds `t` (seconds since the first frame, the program's clock), `frame` and `clock` (the time of day on the player's clock), then the event with its `kind`:

```text
{"t":21.6,"frame":1297,"clock":"15:04:01","kind":"thrown","throw":1,"how":"exact","settings":{...},"paper":"bending","release":"balanced","file":"planes/0004-throw-1.ron"}
```

`jq 'select(.kind == "landed")' events.jsonl` lists every landing. A throw's kept state names in its header the `paper-cli` call that flies it again, to run in the Paperplane repository with `SESSION` replaced by the session's folder, with `--bending` for a throw of bending paper and `--stiffness` for paper other than copy paper. The `thrown` event names the paper (`"stiff"` or `"bending"`, the switch "Paper bends" of D73; an older journal without it reads as stiff) and the shape the plane left the hand in (`"release"`: `"balanced"` or `"unsettled"`, D61; left out for a plane without a bending model and in journals of format 2 and older, which replay without it). The summary adds the result card's sentence "It left the hand unbent: …" to a throw of bending paper that left the hand unsettled. A `thrown` event of paper other than copy paper names its stiffness in times copy paper (`"stiffness": 0.25`, the slider "Stiffness"); copy paper writes none. The `landing` of a `landed` event of bending paper holds `bent`, the larger of the card's two numbers in degrees, as the flight panel's "Bent up to" showed it, and the card's two numbers: `at_fold`, the largest turn of a part at its fold (left out for a plane without a fold), and `between_folds`, the largest bend of the paper between its folds; all three come from `paper_flight::flex::FlexModel::bend`. Stiff paper and the throws of "Throw it 20 times" write none: a series measures no bend (`Measure::Nothing`). A `forces` event (`"on": true` or `false`) says when the player flipped the tool "Forces" (D115); journals of format 9 and older have none and replay with it off.

The window shell keeps the core and a `Recorder` side by side and makes every call into the core through the recorder (`window.rs`); `lib.rs` opens the journal at the start (`--journal`, `PAPERPLANE_JOURNAL`, natively on by default; in the browser always, with the input record on `?journal=full`), hands it to the `log` facade and to the panic hook. What only a screen knows, such as the moves of the list "What the line does" or an undo, the screen notes as `journal::Noted` in egui's memory for the frame; the core returns the notes in `FrameOutput::noted`, and the recorder writes them. The menu entry "Session log", a line of the About panel, and a notice in the first session tell the player where the log is and how to switch it off (`core/session_log.rs`, texts in `journal/text.rs`). The menu entry reads "Session log (off)" when the log is switched off or cannot start, and "Session log (incomplete)" once a file of the session could not be written; that failure is also a `trouble` event and a notice. The window writes `ended` when the program closes in order. `build.rs` puts the commit into the build (`PAPERPLANE_COMMIT`, from `git`, with `-dirty` for uncommitted changes, else `unknown`), and the `session` event names it.

`paperplane --journal-summary latest` prints the newest session as a timeline; `--journal-pictures latest --out <folder> --at throws` replays it and saves a picture of every throw's end. Where the replay leaves the recorded session, it says at which frame and what differs, names the later pictures `*-unreliable.png`, and fails unless `--even-if-diverged`. The page for the owner and for a later reader is [docs/architecture/session-log.md](../../docs/architecture/session-log.md).

### Units

All interface input is in points. The core divides the window's pixels by the pixel ratio; egui-winit does the same for pointer positions. The same finger path therefore turns the camera by the same angle on every screen. The layout covers the whole window and keeps controls out of the safe-area insets itself; egui holds the insets, and nothing else stores them.

## Usage

Drive the program without a window, as the tests do. Control names are listed in [Test names](#test-names).

```rust
use paper_app::headless::Headless;
use paper_app::state::Step;

// A phone: 390 by 844 points at three pixels per point, touch sizes.
// `Headless::new` opens the Classic dart in the Fold step.
let mut app = Headless::new(390.0, 844.0).scale(3.0).touch(true);
app.tap("step-shape")?;
assert_eq!(app.step(), Some(Step::Shape));
app.tap("sheet-grip")?;
app.advance(0.5);
assert!(app.is_visible("sheet-body"));
assert!(app.shows_text("Pattern"), "the sheet shows its tabs");

// `Headless::start` opens the program as a player gets it: in the gallery.
let mut app = Headless::start(1280.0, 800.0);
assert_eq!(app.step(), None);
app.click("plane-classic_dart")?; // the dart's page in the gallery
assert_eq!(app.step(), None);
app.click("gallery-open")?; // "Open this plane"
assert_eq!(app.step(), Some(Step::Fold));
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
use paper_app::plane::{Plane, Start};

let plane = Plane::from_file("mine.ron".to_owned(), "not a program");
assert!(matches!(plane.source().start, Start::Unreadable { .. }));
assert!(!plane.source().changed, "until the player folds the sheet");
```

## Reference

### Native program

```sh
cargo run -p paper-app                                   # open the window with the plane gallery
cargo run -p paper-app -- --step shape                   # open the Shape step of the Classic dart
cargo run -p paper-app -- --program my-plane.ron         # look at a fold program
cargo run -p paper-app -- --screenshot shape.png --step shape --size 390x844 --scale 2 --touch --sheet
```

`paperplane --help` prints:

```text
Usage: paperplane [options]

Without --step, --plane and --program the plane gallery opens.

Options:
  --screenshot <file.png>  Render one frame without a window, save it as PNG, and exit.
  --step <step>            Open this step: fold, shape or throw. Default: fold.
  --plane <name>           Start with a built-in plane, such as blank_sheet. Default: classic_dart.
  --program <file.ron>     Start with the fold program in this file.
  --planes                 List the names of the built-in planes and exit.
  --size <width>x<height>  Window size in points, each side from 1 to 8192. Default: 1280x800.
  --scale <ratio>          Pixels per point of a screenshot, like a phone's pixel ratio. Default: 1.
  --touch                  Use the sizes for touch screens from the start.
  --sheet                  Open the sheet of the narrow layout in a screenshot.
  --frame-causes           Print for each frame the window draws who asked for it.
  --journal <mode>         Keep a session log: off, events or full. Default: full, or what
                           the variable PAPERPLANE_JOURNAL says.
  --help                   Print this help and exit.

Reading a session log (<session> is `latest`, a session's folder, or a file the browser saved):
  --journal-summary <session>
                           Print the session as a numbered timeline and exit.
  --journal-pictures <session> --out <folder> --at <moment> [--at <moment> ...]
                           Replay the session and save a picture of each moment: `throws`
                           (the end of every throw), a frame number, or a time of day
                           such as 14:30 or 14:30:12. Where the replay leaves the recorded
                           session, it says so, names later pictures *-unreliable.png,
                           stops and fails; with --even-if-diverged it replays on.
```

| Option | Example | Notes |
|---|---|---|
| `--screenshot` | `--screenshot fold.png` | Uses the headless runner. If the plane cannot be read, folded or shaped, the picture shows why, the reason goes to stderr, and the exit code is 1. |
| `--step` | `--step throw` | A plane that cannot be thrown opens in the Shape step instead. |
| `--plane` | `--plane blank_sheet` | The names are the ids of the presets of `paper-fold`, and `blank_sheet`; `--planes` lists them. Hyphens work as well as underscores: `classic-dart` is `classic_dart`. The last of `--plane` and `--program` wins. |
| `--program` | `--program crates/paper-fold/presets/classic_dart.ron` | The file format is described in the `paper-fold` README. |
| `--size` | `--size 390x844` | In points, each side from 1 to 8192. Below 720 points of width or 540 of height the narrow layout opens. Below the smallest size (for a finger 348 by 624 points upright or 828 by 388 on its side, among others; for a mouse less) one message replaces the screens (D111). |
| `--scale` | `--scale 2` | 0.5 to 4. For screenshots; a window takes the screen's ratio. A screenshot may have at most 8192 pixels a side and 4096 by 4096 pixels in all (size times scale); a larger one is refused with a message. |
| `--touch` | `--touch` | A window and a screenshot use the larger controls of D18 for fingers. Without it a window switches to them at the first touch; the browser also does when the main pointer is a finger. |

| `--frame-causes` | `--frame-causes` | One line per frame on stderr, such as `frame 412: CursorMoved`. For finding out why a window does not stop drawing; see [Time](#time-and-drawing-again). |
| `--journal` | `--journal off` | Natively the session log is on by default: `full` writes the events, the kept fold programs and the input record. `events` leaves out the input record, `off` keeps no log. Without the option the variable `PAPERPLANE_JOURNAL` decides (empty counts as unset); a value it does not know keeps no log, and the menu entry says "Session log (off)" with the reason. The folder is `$XDG_STATE_HOME/paperplane/sessions/` (else `~/.local/state/paperplane/sessions/`). |
| `--journal-summary` | `--journal-summary latest` | Prints a session as a numbered timeline with the time of day. `latest` is the newest session; a session's folder or a file the browser saved work too. |
| `--journal-pictures` | `--journal-pictures latest --out pics --at throws --at 14:30` | Replays a session kept with `full` on a GPU and writes `throw-N.png` (`throws-N-to-M.png` for throws that ended in the same frame), `frame-NNNNNN.png` or `at-HH-MM[-SS].png` (`-1`, `-2` for a time of day met twice) into the folder, as the window showed it. It checks the replay against the recorded events; where the log is known to miss lines, it compares again from the next recorded line. Where they differ it says so on stderr, names later pictures `*-unreliable.png` and exits with 1, unless `--even-if-diverged`. A file the browser saved with several page loads replays its last one. |

A wrong option, a value that is not text, and a size no graphics device can draw end the program with a message and exit code 2.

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

The font B612 is under the SIL Open Font License 1.1, whose condition 2 asks that every copy of a program that bundles the font contains the copyright notice and the licence. The program compiles both in and shows them in the About panel; the web build also serves `OFL.txt` next to the program (`index.html` copies it into `dist/`).

The page fills the visible part of the window (`100dvh`), keeps controls out of notches and rounded corners (`viewport-fit=cover` and the safe-area insets), and draws one canvas pixel per device pixel.

### Controls

| Input | On the 3D view | Elsewhere |
|---|---|---|
| Mouse drag | Turns the view around the object, from the first point the pointer moves. In the Shape step a drag that starts on the dot of a handle sets its fold's or bend's angle instead ([D128](../../docs/interface/README.md#d128-a-dot-by-each-fold-and-bend-of-the-shaped-plane-sets-its-angle)); the dot shows when the pointer comes near the fold, and a press takes only the dot that shows. Escape during that drag gives the angle back and the rest of the drag does nothing. In the Throw step the right button turns it in every phase, the main button wherever its press takes neither the plane nor the throw arrow ([D117](../../docs/interface/README.md#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view)); a drag of the arrow's shaft sets the angle and direction, of its head the strength ([D118](../../docs/interface/README.md#d118-an-arrow-at-the-plane-sets-the-throw)). | Moves a slider. A press that moves less than 6 points on a button still clicks it. |
| Shift and mouse drag | In the Throw step after a landing and in the replay: a drag sideways moves the moment shown, the width of the view is the whole flight ([D119](../../docs/interface/README.md#d119-shift-and-a-drag-sideways-scrub-the-flight)). It does not turn the view. | |
| Mouse wheel | Zooms. | Scrolls a panel. Over the large picture of a plane's page it zooms the picture and scrolls nothing. |
| One finger | Turns the view. In the Throw step a finger on the plane throws, and one on the arrow sets it, as the mouse does. In the Shape step a finger that starts on the dot of a handle sets its angle; the dots show all the time. | Taps a control; drags the sheet's grip up or down. On a plane's page a finger on the large picture turns it, and a finger anywhere else scrolls the page. |
| Tab, Shift+Tab | | Moves the focus to the next or previous control. In the gallery's grid the arrow keys move between the cards, and Tab leaves the cards for the top bar. |
| Enter, Space | | Presses the control that has the focus. |
| Two fingers | Pinch zooms, moving both moves the view. | |
| Left and up arrow keys | In the Fold step: the paper one row of the step list earlier; both folds of a mirrored pair go together. | |
| Right and down arrow keys | In the Fold step: the paper one row of the step list later; both folds of a mirrored pair come together. | |
| Click, press and hold | In the Throw step, on the plane: a click throws with the arrow's angle and strength; a longer press charges on from the arrow's strength toward the hardest throw, letting go throws (D117). In flight a click on the plane skips to the landing, after it puts the plane back into the hand. | |
| Escape, right mouse button, "Cancel" | In the Throw step: calls a charging throw off. | |
| Space | In the Throw step: a tap throws with the arrow's strength, a hold charges, let go to throw; the arrow keys aim. | |
| B | In the Shape step: "Bend a corner", and again to stop marking the bend line. | |

Panels, bars and the sheet take the pointer from the view, so a drag on them never turns the camera. Each step starts with a framing that shows its object whole, beside the panels; turning and zooming start fresh when a step is entered. Ctrl with plus or minus does not scale the interface; in the browser it zooms the page, which the program follows as a new pixel ratio.

The program starts in the plane gallery. Its grid shows the blank sheet first, the start of a player's own plane, then the darts and the gliders; a group with more cards than fit in a row goes on in the next row. A card opens the plane's page. There the large picture and its fixed views always show without scrolling: in a window that is wide or wider than tall (a desktop, a phone held sideways) they stand in a left column that does not scroll, with the facts and buttons in a right column that does; on an upright phone the picture takes at most half the height, the views follow as a row of names, and the rest scrolls below. "Fold it step by step" opens the plane in the Fold step at the bare sheet; "Throw it" opens the Throw step. The menu at the right of the top bar opens the gallery again ("Choose a plane") and the About panel ("About Paperplane"): the program's name and version, the graphics API and adapter it draws with, and the credits with the font's notice and licence. On a desktop the menu's button shows the name of the plane being built.

Two points of D18's wording, decided here for the shell (2026-12-09):

- **On a phone undo and redo sit in the top bar**, between the steps and the menu, as the fold screen's two buttons. D18's "the top bar keeps only the three steps and a menu" therefore reads "the three steps, the screen's buttons and a menu".
- **The step control drops its numbers when the cells get narrow.** It shows "1  Fold" while every cell has room for that label in bold, and "Fold" otherwise, as on a phone whose top bar also holds undo and redo. The order of the cells still shows the sequence.

The program works out how a plane flies while the player looks at it, so the Throw step usually opens at once. A player who asks for it sooner reads "One moment: getting the plane ready to fly." for a moment.

When the program draws without a graphics card (SwiftShader, llvmpipe, a fallback adapter), a line below the top bar says so and what to try; "Dismiss" hides it until the program starts again. The line has its own strip of the window: everything else begins below it, so nothing covers it or its button.

While the menu, the About panel or a question of the shell is open, keys and the pointer belong to it alone; the screen behind it gets neither.

"Choose a plane" in the menu shows every plane, also after the player left the gallery from the page of one plane; the card of that plane is marked. Choosing a plane in the gallery replaces the plane in work. If the player has changed that plane, the program asks first and names both planes, such as "“Blank A4 sheet” has changes to its paper, its folds and its shape that are not saved. If you open “Classic dart” now, they are lost." Enter or "Open" opens the other plane; "Save mine first" saves the plane in work, then opens the other; Escape, "Keep mine" or a click beside the question keeps it.

On a phone the side panels become one sheet at the bottom. Its grip takes a finger on 44 points of height, more than it shows: the target reaches out of the sheet over the edge it is pulled by. Tap the grip or a tab to open it; tap the open tab or drag the grip down to close it. A phone held sideways, and every window lower than 540 points, has the same sheet as one column: it hangs from the top bar at the right, beside the view; drag its grip down to open it and up to close it. The view there is the whole width less that column (524 of 844 points on a phone of 844 by 390), and it keeps its place when the sheet opens. In the sheet a panel has no title of its own, because the tab names it.

### Test names

Every control registers a stable name and its rectangle each frame. The headless runner finds controls by these names; in the browser, `window.paperplane.controls` lists them in CSS pixels.

| Name | Control |
|---|---|
| `step-fold`, `step-shape`, `step-throw` | The three-step control. |
| `app-menu` | The menu button at the right of the top bar. |
| `menu-gallery`, `menu-about`, `menu-quit` | The menu's entries "Choose a plane" (not in the gallery), "About Paperplane" and, natively, "Quit Paperplane". |
| `menu-save`, `menu-save-copy`, `menu-save-file`, `menu-rename` | The menu's entries "Save", "Save as a copy", "Save to a file" and "Rename", on the three steps only; "Save" is off without unsaved changes and missing where "Save as a copy" alone fits (a preset); "Rename" only for a saved plane. |
| `saving-notice`, `saving-notice-action`, `saving-notice-dismiss` | The sentence about saving under the top bar, its button "Show the folder" (natively, after writing a file into the folder of plane files where no file dialog can be shown) and its dismiss button. |
| `replace-plane-confirm`, `replace-plane-save`, `replace-plane-cancel` | The question before another plane replaces a plane with unsaved changes: "Open", "Save mine first", "Keep mine". |
| `quit-confirm`, `quit-cancel`, `quit-unkept-confirm`, `quit-unkept-cancel` | The question before "Quit Paperplane" ends a program with unsaved changes, and the second question, "Quit anyway", when the plane in work could not be kept. |
| `open-file-<n>`, `open-file-close` | Native "Open a file" where no file dialog can be shown: the plane files of the folder of plane files, counted from 0, and "Cancel". |
| `about-close` | The button that closes the About panel. |
| `software-warning`, `software-warning-dismiss` | The line that warns of a software renderer, and its button. |
| `plane-<name>` | A plane's card in the gallery, such as `plane-classic_dart`; it opens the plane's page. |
| `gallery-back`, `gallery-open`, `gallery-fold`, `gallery-throw` | The page of a plane: back to the grid, "Open this plane", "Fold it step by step", "Throw it". |
| `saved-<id>` | A saved plane's card on the shelf "My planes", by its id, such as `saved-3f09c2a1e0b4d771`. |
| `gallery-open-file`, `gallery-quit` | "Open a file" in the gallery's grid, and natively "Quit Paperplane" beside it. |
| `gallery-rename`, `gallery-duplicate`, `gallery-save-to-file`, `gallery-delete` | A saved plane's page: its actions. |
| `save-plane-*`, `copy-plane-*`, `rename-plane-*` | The name dialog of the first "Save", of "Save as a copy" and of "Rename": `-field`, `-confirm` and `-cancel`. |
| `delete-plane-confirm`, `delete-plane-cancel` | The question before a saved plane is deleted. |
| `gallery-view`, `gallery-view-<look>` | The large picture the player turns, and the fixed views below it: `above`, `side`, `front`, `behind`, `flat`. They are small pictures where the left column has room for them, and a row of names otherwise. |
| `<name>-number`, `<name>-band`, `<name>-mark-<n>` | Of a `widgets::number_slider` called `<name>`: the field for the exact number, the yellow band of its `Scale`, and its named marks, counted from 1. The throw screen's are `throw-speed`, `throw-angle`, `throw-direction`, `throw-tilt` and `throw-bank`; `throw-speed-band` are the speeds the plane glides at and `throw-speed-mark-1` the speed above which it rears up or loops. |
| `<name>-dismiss` | The button of a `widgets::notice` called `<name>`. |
| `gallery-step-previous`, `gallery-step-next` | The walk through the fold steps on a plane's page. |
| `view` | The 3D view. Not there in the gallery. |
| `sheet-grip`, `sheet-body`, `tab-<name>` | The sheet of the narrow layout: grip, open body, tabs (`tab-steps`, `tab-pattern`, `tab-balance`, `tab-throw`, `tab-flight`). |
| `undo`, `redo` | The fold screen's buttons in the top bar. |
| `fold-previous`, `fold-next`, `fold-step-<n>` | The walk through the steps; `fold-step-0` is the unfolded sheet. |
| `fold-turn-over` | "Turn over" in the Fold step's steps panel: the paper is seen from its other side, to fold there. |
| `fold-move`, `move-choice-<n>` | "Other folds" in the top row, always there and always on ([D89](../../docs/interface/README.md#d89-tucks-and-reverse-folds-are-reached-from-a-button-that-is-always-there), [D113](../../docs/interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which), [D120](../../docs/interface/README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs)), and the entries of its list "What the line does", or "What a fold line can do" while no line waits or the kind is Crease, with every entry registered disabled then; counted from 0: plain fold, tuck, inside reverse fold, outside reverse fold, squash. A move the engine refuses for the line is registered disabled; one refused only because its tip opens at several folds can be chosen. |
| `tool-advanced`, `advanced-choice-<n>` | "Advanced" in the top row of a wide window, which shows the advanced tool in force, and the entries of its list: 0 "Align", 1 "Free" ([D112](../../docs/interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)). |
| `step-choose-again` | "Choose the line again" under a step of "Align" whose line no longer lands where it did after an edit (D112). |
| `fold-commit`, `fold-cancel`, `fold-flip`, `fold-flaps`, `fold-nearest` | The line's row while a line waits: "Fold", "Cancel", "Other side", "Flaps" and "Use the nearest line that works", always these five in these places; one that does not apply is registered disabled. In the Shape step the row is `bend-commit`, `fold-cancel`, `fold-flip` and `fold-flaps`. |
| `flap-choice-<n>` | The list "Flaps" opens: which flaps the fold or the bend moves, counted from 0. |
| `tool-menu`, `kind-menu`, `tool-choice-<n>`, `kind-choice-<n>` | Where the tools and kinds do not fit in one line of the view: the buttons that open their lists, and the entries. The list of tools holds all five, `tool-choice-3` "Align" and `tool-choice-4` "Free". |
| `fold-mirror` | "Mirror" in the top row: on while it is shown in ink. |
| `pattern-open`, `pattern-close` | The small crease pattern, whose click opens it large over the view, and "Close" there. |
| `bend-add`, `bend-commit` | "Bend a corner" in the Shape step's top row, and "Bend" in the line's row while a bend line is drawn. |
| `fold-measure`, `measure-<n>`, `measure-<n>-number` | The card with the distances of a fold line along an edge: the card, the slider of its first (`0`) and second (`1`) point, and the field for the exact number. A view less than twice as high as the card shows the fields alone. |
| `fold-refusal` | The card on the view that says why a fold line is refused. |
| `fold-hint` | The place of the hint line of the Fold and the Shape step: the note's place under the top row, or one or two lines at the bottom of the view where the note gave way or a list covers it (D116). |
| `tool-<name>`, `direction-valley`, `direction-mountain`, `direction-crease` | The fold tools and kinds in the top row (`fold_stage/tools.rs`). |
| `hinge-<step>` | The slider that opens the fold of a step (counted from 0). |
| `throw-panel`, `flight-panel`, `throw-sheet`, `throw-hint`, `throw-timeline` | The throw screen's two panels, its sheet body on a phone, the place of its hint at the top of the view, and the strip of the timeline at the bottom of the view (D116). |
| `throw-exact`, `throw-bends` | The switches "Set the throw by numbers" and "Paper bends" (D73). |
| `throw-simulation`, `throw-stiffness` | The button that opens the section "Simulation" (request 186), at the right of the panel's title or beside "Set the throw by numbers" on a phone, and the slider of the paper's stiffness in it. "Paper bends" stands in that section. |
| `throw-forces`, `forces-weight`, `forces-lift`, `forces-drag` | The tool "Forces" (D115), and the labels of the three arrows while they show. |
| `throw-plane`, `throw-arrow-head`, `throw-arrow-shaft` | Where a press takes the plane (in every phase with one plane) and, with the plane in the open hand, the head and the middle of the shaft of the throw arrow (D117, D118). |
| `throw-scrub-hint` | The line under the timeline, "Shift and drag in the view to scrub." (D119); not on a touch screen. |
| `throw-speed`, `throw-angle`, `throw-direction`, `throw-tilt`, `throw-bank`, `throw` | The throw's values (see `<name>-number` above) and the button that throws them. By aim and hold the panel has `throw-speed`, `throw-angle` and `throw-direction` too, over the arrow's ranges (D118); `throw` is for the exact values only. |
| `charge-gauge`, `charge-fill`, `charge-range`, `charge-loops`, `charge-folds`, `throw-cancel` | While a throw by aim and hold charges: the gauge beside the pointer, its filled part, the band of speeds the plane glides at, its marks "rears up" and "can fold up" where the gauge reaches them (its top is 25 m/s), and the field that calls the throw off. |
| `throw-skip`, `throw-series`, `throw-series-stop`, `throw-repeat`, `card-show`, `camera-follow` | The tools, with every tool in its place in every phase and off while it has nothing to do (D92): skip to the end of a flight, "Throw it 20 times", stop the series (these three share one place), "Repeat the throw", "Show the result" (where the card can be taken away), and the way back from the player's own view ("Follow the plane", "Reset the view", D91). At the foot of the throw panel, or on the view where the panels are one sheet (D116). |
| `throw-result`, `throw-again`, `replay`, `change-plane`, `card-hide` | The result card of a flight or a series, and its buttons. |
| `throw-replay`, `replay-time`, `replay-event-<n>`, `replay-slow`, `replay-close` | The replay's card; the timeline with the events of the flight on it, counted from 1, in the strip at the bottom of the view once a flight landed; slow motion; close. |
| `flight-record`, `flight-event-<n>`, `balance`, `balance-mass` | The flight panel's record of throws and its list of events, counted from 1; the balance drawing and the centre of mass on it. |

### Browser test interface

`index.html` creates `window.paperplane`; the program fills it after every frame.

| Field | Value |
|---|---|
| `ready` | `true` once the first frame is drawn. |
| `backend` | `"webgpu"` or `"webgl2"`. |
| `adapter` | The graphics adapter's name, such as `"NVIDIA GeForce GTX 1650"`. Chromium's WebGPU gives only vendor and architecture, such as `"NVIDIA Turing"`; `""` where the browser tells nothing. |
| `software` | Whether the adapter draws on the processor: SwiftShader, llvmpipe, a fallback adapter. |
| `softwareWarning` | Whether the warning line about a software renderer shows. |
| `frameTime` | The mean time of the program's own draw over the last 30 frames, in milliseconds: the core's frame, the renderer's commands and handing them to the browser. The GPU's work runs after that and is not in it. `null` before the first frame. |
| `screen` | `"gallery"`, `"fold"`, `"shape"` or `"throw"`. |
| `step` | `"fold"`, `"shape"` or `"throw"`; `null` in the gallery. |
| `layout` | `"wide"`, `"narrow"`, or `"too-small"` while the message of D111 replaces the screens. |
| `sheetOpen` | Whether the sheet of the narrow layout is open. |
| `frameTimes` | Each of those draw times in milliseconds, oldest first; the last entry belongs to frame number `frames`. A frame that did work once stands out here. |
| `frames` | How many frames the program has drawn. |
| `wakeAfter` | Milliseconds after the last frame at which the program draws again by itself: `0` for at once, `null` if it sleeps until the next input. The browser tests' `settle` waits while a frame is due within 400 ms, so a test sees the program after it has worked a plane out for flight. |
| `frameCauses` | Who asked for each of the last 20 frames, oldest first, one text per frame, such as `"412: CursorMoved"` and `"413: next"`. See [Time](#time-and-drawing-again). |
| `wakes` | How often the browser has woken the program's event loop. Set at each wake, not after a frame, so that an event loop that spins without drawing shows. |
| `loseDevice()` | A function the program adds once it runs: destroys the GPU device at once, outside a frame, as a driver reset does. The program then connects anew by itself. |
| `camera` | `{ eye: [x, y, z], target: [x, y, z] }` of the last frame that showed a step, in metres. |
| `throw` | What the throw screen is doing (`ThrowStage::told`): `{ phase, flight, paper, release, series }`. `phase` is `"aiming"`, `"charging"`, `"flying"`, `"landed"`, `"replay"`, `"series"` or `"series-done"`. `flight` is the flight the result card or the replay is about, as the card tells it: `{ distance, seconds, sentence, speed, bent, atFold, betweenFolds }`, with the speed really thrown and, in degrees, the larger bend, the turn at a fold and the bend between folds as the card says them (`null` for stiff paper; `atFold` also for a plane without a fold); `null` otherwise. `paper` is `"stiff"` or `"bending"`: the paper of that flight, of the flight in the air, or of the throws of a series (the switch "Paper bends", D73); `null` while the player aims. `release` is the shape the plane left the hand in (D61): `"balanced"`, bent in the balance of the air load, or `"unsettled"`, unbent because that balance could not be found; `null` for a plane without a bending model, while the player aims and during a series. `series` is how many throws of "Throw it 20 times" have been made, whatever became of them. The whole entry is `null` outside the Throw step. |
| `controls` | Test name to `{ x, y, width, height, enabled }` in CSS pixels. |
| `marks` | The dots of the 3D view as `{ x, y, kind }` in CSS pixels, `kind` being `"landmark"` or `"snap-target"`: the points a fold can start from or snap to. They have no names; a test picks them by their place. |
| `rect(name)` | One entry of `controls`, or `null`. |
| `planeName` | The plane in work's name as the top bar shows it, whole, with ", changed" while it has unsaved changes, such as `"Classic dart (copy), changed"`. |
| `savedPlanes` | The names of the saved planes on the shelf, A to Z. |
| `savingNotice` | The sentence about saving under the top bar, or `null`. |

## Testing

```sh
cargo test -p paper-app                                    # all of the below
cargo test -p paper-app --lib                              # unit tests, widgets, the screen contract
cargo test -p paper-app --test shell                       # the program through the headless runner, no GPU
cargo test -p paper-app --test snapshots                   # text lists and pictures against references
PAPERPLANE_UPDATE_SNAPSHOTS=1 cargo test -p paper-app      # rewrite every reference
```

| Kind | Covers |
|---|---|
| Unit tests | Layout: the switch at 720 points of width and 540 of height, the smallest size and which message a screen below it gets (D111), panels never cover the view, the sheet upright and on a phone held sideways, safe areas, touch sizes, the 44 points of the sheet's grip, the strip of a notice, room for a screen's buttons in the top bar, a sheet that leaves the view as high as a floating card. Frames: the record of who asked, and a retry only after a frame the GPU did not draw. The reactions to GPU errors, as a table. Pictures the GPU cannot render: smaller after running out of memory, paper when refused, all forgotten with a lost device. Which window events ask for no frame. Theme: colour contrast of 4.5:1, the 4-point grid. Pens and dashes. The plane and its source. The camera. The command line, with sizes and arguments that once made the program panic. The pictures store. |
| `core/tests.rs` | The core fed by hand: safe-area insets move the layout once; layout, view rectangle and projection agree with what the renderer draws; the keyboard does not zoom the interface; the time step is cut; a number field keeps its width while the player types; on a phone, nothing behind a screen's dialog (top bar, the sheet's grip and tabs, the view) takes a press in the dialog's first frame. |
| `ui/widgets/tests.rs` | Each widget in a bare egui context: what it draws (text, font, colour, place) and what it answers to a click. |
| `probe/tests.rs` | The screen contract, with the test-only screen `probe`: own geometry and camera, animation and sleep afterwards, one call per frame, the top-bar button on a desktop and on phones, requests, lines and dashes, the orbit camera following a subject, `OrbitAnew` dropping the player's turn, the pointer taken by the screen, no keys and no pointer for a screen behind the menu or the About panel, the warning clear of a screen's cards, dialog, floating widgets, the replay bar. |
| `tests/shell.rs` | The gallery and the menu, the About panel, the warning for a software adapter (and none for a graphics card), the workbench in the Fold step and the hall in the others, a drag that turns the camera at once while buttons keep their click, steps, the name of a changed plane, an unreadable file, Throw closed for a broken plane, the walk through the steps, undo and redo in the top bar, layouts on resize, the sheet upright and sideways, controls outside notch and home bar, camera gestures, a cancelled touch, an idle window sleeps. A phone on its side (844 by 390, 874 by 402, and the smallest size for a finger on its side, 828 by 388): every control whole and at least 44 points in the gallery, on a plane's page and in every state of the Throw step, and what the shell draws around the Fold and Shape steps. A plane the player looked at opens the Throw step at once and is worked out once, counted with `flight::builds()`; nothing is worked out while the player is busy. The question before the gallery replaces a changed plane. The frame causes, and the window sleeps after the last frame. Every screen, panel and dialog in windows from 1 by 1 to 100 by 60 points draws without a panic. Nothing behind the menu, the About panel or a question takes input in their first frames. The first Tab skips the 3D view. Two ignored tests print for a person: `start_times` (the slow starts) and `a_first_time_player_goes_through_the_program`, which goes through the whole program on a desktop, a phone upright and a phone on its side, prints every text, every fault of a control and every slow action, and with `PAPERPLANE_PASS_PICTURES=<folder>` writes a picture of each station. |
| `tests/snapshots.rs` | The gallery and each step on a desktop (1280 by 800) and a phone (390 by 844 at 2 pixels per point), the open sheet upright and sideways, a phone with a notch, a plane that does not fold. |
| A test of this README | The options section above equals `paperplane --help`. |

### The random player

`src/random_play/` plays the whole program through the headless runner with actions nobody scripted, and checks after every frame what must always hold. From a seed it draws one action at a time from what the last frame shows: a press of any control of the registry (disabled ones too), clicks, double clicks, long presses, drags and pinches on the dots of the paper, on the view, on panels and beside the window, with the mouse or fingers, a second finger or a cancelled touch during a drag, keys with and without Ctrl, Shift or Alt and with repeats, text typed into the number fields, time from a frame to ten seconds, and new window sizes, pixel ratios and focus. Runs start in each of nine windows, from 1280 by 800 to a phone of 320 by 480, two of them below the smallest size, where only the message of D111 may show, in the gallery or with a plane of the gallery in the Fold step. They play on memory storage, as the window gives the platform's: a store that a few saved planes fill, with the plane in work kept, and a folder of two files to open, one of them no plane. So the menu's entries about saving, the shelf, the list of files and the sentences of the notice strip are in reach; nothing goes to the disk.

| Check | What must hold |
|---|---|
| `Panics` | The program does not panic. |
| `ShowsBadNumber` | No text shows "NaN", an infinity, or a negative zero such as "-0.0 m". |
| `ControlOutOfPlace` | Every control has a finite, non-empty rectangle inside the window, cut only where something scrolls. |
| `TooSmallForAFinger` | On a touch screen every enabled control is at least 44 points each way. |
| `ControlsOverlap` | No two enabled controls on the same layer overlap, unless one holds the other. |
| `SceneNotFinite` | The camera and the pose of the paper are finite. |
| `PlaneNotItsProgram` | The plane is what its program gives when written as RON, read back, folded and shaped anew. |
| `ThrowOfferedWrongly` | Throw is offered only for a plane that flies, and the Throw step throws the plane in work. |
| `FailureUnsaid` | At rest in the Fold or Shape step, a plane with a step that does not fold says so on screen. |
| `UndoRedoChanges` | Undo, then redo, gives the program as it was. |
| `NeverRests` | Without input the program stops asking for frames within 5 s, 150 s during a flight, a replay or a series. The frames of the throw screen's scan for the mark "can fold up" count apart, up to the most one scan can take (`throw_stage::MOST_SCAN_FRAMES`, D77). |
| `SlowFrame` | No frame takes more than a second of processor time on its thread. Waiting does not count, so a busy machine does not fail the check. |
| `ThrowPhaseJumps` | The throw screen moves only along the transitions of its phases. |
| `RecordLosesThrow` | The flight record keeps every throw that landed, up to its 32. |
| `CardDisagrees` | The result card states the distance and time the flight panel shows. |
| `SavingNoticeRaw` | The sentence about saving in the notice strip shows no debug print, type name or message of the system (`{`, `::`, `Error`, `os error`, `Some(`, a line break). |
| `MessageNotAlone` | On a screen below the smallest size the message of D111 shows alone: no control, no 3D, no other text. |

A frame of the runner takes 1/60 s. After a frame of "Throw it 20 times" the next comes as much later as its physics steps take at 50 µs each (`STEP_TIME`), as a window would come back after the real work, so the series runs as many steps a frame as in the program ([D80](../../docs/interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps)). The time comes from the steps, not from a clock, so a seed plays the same on every machine.

A failure is cut down to a short list of actions that still fails, and printed with its seed and check as Rust code to paste into a regression test. Defects found and not fixed yet are listed in `KNOWN` in `src/random_play/known.rs`, each with its regression test, which is ignored with the reason `known defect`; the standing run lets exactly those pass.

```sh
cargo test -p paper-app --lib random_play                          # the standing run: a few seeds, under a minute
cargo test -p paper-app --lib random_play -- --ignored known       # the regression tests of the known defects: they fail
PAPERPLANE_RANDOM_SEEDS=0..2000 PAPERPLANE_RANDOM_LENGTH=200 PAPERPLANE_RANDOM_THREADS=6 \
    cargo test -p paper-app --release --lib random_play::hunt -- --ignored --nocapture   # the hunt
```

The hunt prints each distinct failure once, shrunk, as it is found, and at the end how often each was met. A failure that does not come again when its actions are replayed, such as a frame slow only while the machine was busy, is printed as `FLAKY` and not counted. A release build plays about ten times as fast as a debug build.

### Snapshots

A snapshot reference is two files; `golden::check` compares both.

| File | Holds | Compared |
|---|---|---|
| `<name>.txt` | The window size, every control with its place, and every piece of text with its place, size, font and colour. | Exactly. Needs no graphics adapter. |
| `<name>.png` | The picture at half size. | Inside the paper surfaces of the interface (bars, panels, the sheet, cards, dialogs): every block of 8 by 8 pixels may differ by at most 1.5 of 255 per colour channel on average. Elsewhere, where the 3D scene shows: at most 2 per channel on average and 0.5 % of the pixels changed by more than 48. |

So a label that vanishes, moves, or changes colour or font fails the text list, and a missing icon, line or fill fails the picture, on every graphics adapter; the scene may still differ a little between adapters. Without a graphics adapter the picture is skipped with a `SKIPPED` line. A failure writes the new text list, the picture and a difference image to `target/snapshot-failures/`.

The browser tests live in [web-tests](../../web-tests/README.md).
