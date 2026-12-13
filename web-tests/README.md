# web-tests

Browser tests of the web build of `paperplane`, with [Playwright](https://playwright.dev). They load the trunk build from `../dist` in five browser profiles and drive the program through its canvas and its test interface, `window.paperplane` (see the [paper-app README](../crates/paper-app/README.md#browser-test-interface)).

## What the tests cover

| File | Covers |
|---|---|
| `tests/gpu.spec.ts` | Each profile draws on the adapter it promises, on a bare page and as the program reports it: the graphics card where it says GPU, the processor where it says software; the warning line shows exactly for a software renderer and can be dismissed. The program's own draw time per step, as a report line, with a generous upper bound (250 ms) on the GPU profiles only. |
| `tests/app.spec.ts` | The program starts in the plane gallery on the expected graphics API, and a plane opens in the Fold step with a picture; the menu opens the gallery again; the three steps can be chosen and each changes the view; an idle program stops drawing; a frame the GPU drew is not drawn again; a timer wakes the event loop once, not until the next animation frame (the test delays the browser's animation frames by 100 ms, so that a spin would show; without the fix the program never drew again); a failed download of the program says so and loads again; a phone gets the narrow layout and a tap opens the sheet; the canvas fills the window and stays sharp after resizes; safe-area insets move the controls clear of a notch and a home bar, once; the same drag turns the camera alike at one and two device pixels per CSS pixel. |
| `tests/gallery.spec.ts` | The gallery's cards and a plane's page show pictures of the planes; a card opens the plane's page, and "Throw it" there opens the Throw step. |
| `tests/gpu-faults.spec.ts` | The program goes on when the browser takes the GPU away: a lost WebGL context (`WEBGL_lose_context`) shows "Reconnecting to the graphics card…" and comes back, also a WebGL context given back early, before the next frame is drawn (WebGL2 profiles); a WebGPU device destroyed through the test interface (`loseDevice()`) is replaced, also a device lost while the program sleeps, without input (WebGPU profiles). Each time the program keeps its step and draws a picture again. |
| `tests/saving.spec.ts` | Saving on `localStorage`: the suite every store passes, run in the page; a write too large for the store is refused as full and keeps what was stored. A player saves a copy of the Classic dart, reloads the page, and finds the plane in work on the step that was open and the saved plane on the shelf. "Save to a file" downloads `Classic dart.paperplane`; "Open a file" in the gallery opens the browser's file picker, and the file picked goes onto the shelf and opens; a file that is no plane says why. A full store says so in the notice strip, and the plane stays as it was. |
| `tests/fold.spec.ts` | A player folds a blank sheet: a drag from the far corner of the sheet onto the middle of the far edge, with the mouse on the desktop profiles and with a finger on the phone, then "Fold both sides"; the step list has grown and undo is offered. The test finds the two points in `window.paperplane.marks`. |
| `tests/throw.spec.ts` | A preset opens in the Throw step from its page in the gallery. A drag beside the plane throws nothing; a drag of the throw arrow's head moves it away from the plane and throws nothing; a tap on the plane then throws, and the flight lands (D117, D118). A throw by aim and hold: press on the plane, hold 0.4 s, let go, with the mouse on the desktop profiles and with a finger on the phone; the gauge shows while holding; the test waits for the landing by the program's state (`window.paperplane.throw.phase`), and the card has a distance above zero and one of the known sentences. With "Exact values", a speed typed into the number field is the speed thrown (desktop profiles). "Throw it 20 times" lands twenty throws. |
| `tests/shaders.spec.ts` | Chromium's WGSL compiler accepts every shader of `paper-render` without an error or a warning. Runs in the `chromium-webgpu` profile only and needs no web build. Owned by the renderer; see the [paper-render README](../crates/paper-render/README.md). |
| `tests/webgpu-probe.spec.ts` | What each browser offers, from `static/probe.html`: WebGPU with its adapter, WebGL2 with its renderer. |

`tests/app.ts` holds the helpers the specs share. Every test of `app.spec.ts` and `gpu.spec.ts` fails on a console error, a page error, and a console warning from the program, wgpu or a shader. A panic in the program shows on the page and in the console, so it fails the test too.

The program draws only on input and while something moves. The tests use that: after an action they wait until the count of drawn frames stands still for some animation frames of the browser (`settle`), instead of waiting a fixed time. If the program never comes to rest, `settle` gives up after a third of the test's timeout and fails with the program's own record of who asked for its last 20 frames (`window.paperplane.frameCauses`), such as `412: CursorMoved` or `413: next`. Two more failures have their own sentence instead of a bare timeout: a program that cannot start (`open` fails at once with what the page says, such as a GPU adapter that refuses to open a device), and a browser that gives no animation frames (`animationFrames`). No test waits a fixed time or depends on the speed of the machine, except the generous bound on the draw time.

No browser here has a notch. The safe-area test therefore gives the element that the program reads the insets from, `#safe-area` in `index.html`, the padding a notch would cause. It also checks that the browser reports that padding as a length in pixels, which the program relies on.

## Profiles

| Profile | Browser | The program must draw with | Launch options |
|---|---|---|---|
| `firefox-webgpu` | Firefox with WebGPU switched on | WebGPU on the graphics card | `dom.webgpu.enabled`, `gfx.webgpu.ignore-blocklist` |
| `chromium-webgl2` | Chromium without WebGPU | WebGL2 on the graphics card | `--use-angle=vulkan` |
| `chromium-webgpu` | Chromium with WebGPU | WebGPU on the graphics card; its WGSL compiler also checks every shader | `--use-angle=vulkan --enable-features=Vulkan,VulkanFromANGLE --enable-unsafe-webgpu` |
| `phone` | Chromium emulating a Pixel 7: small screen, touch, 2.625 pixels per CSS pixel | WebGL2 on the graphics card | `--use-angle=vulkan` |
| `chromium-software` | Chromium as Playwright starts it | WebGL2 on SwiftShader, on the processor, on purpose: machines without a usable GPU exist and the program must start there and warn the player. Runs only the tests tagged `@software`, one at a time. | none |

Each profile states its promise as `metadata` in `playwright.config.ts`; `tests/gpu.spec.ts` fails when the browser breaks it. A machine without a usable graphics card can run only `chromium-software`, and `chromium-webgpu` for the shader check (`tests/shaders.spec.ts`), which needs no graphics card.

### Why these launch options

Headless Chromium on Linux draws WebGL with SwiftShader and offers no WebGPU adapter at all, also in Playwright's new headless mode (`channel: "chromium"`). Measured on 2026-12-09 with Chromium 159 on X11, an NVIDIA GTX 1650 and an Intel UHD 630, with `static/probe.html`:

| Options | WebGL2 renderer | WebGPU adapter |
|---|---|---|
| none | SwiftShader | none |
| `--use-angle=vulkan` | NVIDIA GeForce GTX 1650 (ANGLE on Vulkan) | none |
| `--use-angle=gl` | Intel UHD Graphics 630 (ANGLE on OpenGL) | SwiftShader, `fallback: true` (with `--enable-unsafe-webgpu`) |
| `--enable-unsafe-webgpu --enable-features=Vulkan` | SwiftShader | SwiftShader, `fallback: true` |
| `--use-angle=vulkan --enable-features=Vulkan` | none | NVIDIA, `turing`, `fallback: false` |
| `--use-angle=vulkan --enable-features=Vulkan,VulkanFromANGLE --enable-unsafe-webgpu` | NVIDIA GeForce GTX 1650 | NVIDIA, `turing`, `fallback: false` |

Playwright's default headless binary (chromium-headless-shell) and the new headless mode behave alike here. `--ignore-gpu-blocklist` and `--use-vulkan=native` changed nothing. `--use-angle=gl` reaches only the integrated GPU, because OpenGL without a window uses the Mesa driver.

Sources:

- Playwright uses a separate headless shell by default and the new headless mode with `channel: "chromium"`: <https://playwright.dev/docs/browsers>.
- Google's guide to WebGPU and WebGL on a GPU in headless Chrome on Linux recommends `--use-angle=vulkan`, `--enable-features=Vulkan` and `--enable-unsafe-webgpu` (plus `--disable-vulkan-surface`, which was not needed here); it says headless Chrome does not use the GPU by default and that it needs real Vulkan drivers: <https://developer.chrome.com/blog/supercharge-web-ai-testing>.
- `VulkanFromANGLE` makes Chromium share its Vulkan objects with ANGLE; an ANGLE developer says Chromium's own Vulkan without ANGLE on Vulkan is not supported: <https://groups.google.com/g/angleproject/c/kYAXkMMPF_E>. That WebGL disappears without it is our measurement, not documented.
- WebGPU in Chrome on Linux is on by default only for some GPUs (Intel Gen12+ from Chrome 144) and behind a flag for others; Firefox has WebGPU on Linux in Nightly only: <https://github.com/gpuweb/gpuweb/wiki/Implementation-Status>.

What headless cannot do:

- Firefox masks the WebGL renderer's name ("Intel(R) HD Graphics 400, or similar"), so for Firefox the tests check that it is no software renderer, not which card it is.
- Without real Vulkan drivers (a CI runner, a machine without a GPU) Chromium falls back to SwiftShader whatever the options say; there only `chromium-software` and the shader check can pass.
- `window.paperplane.frameTime` is the program's own work per frame: the core and the renderer's commands. The GPU's work, and SwiftShader's in the software profile, runs later in the browser's GPU process and is not in it. The draw-time test therefore also reports the period at which the frames it drives reach the screen, which includes that work and is capped at the browser's 60 frames per second.

Measured on 2026-12-09 (load average 7 to 28, other agents at work), Classic dart, 30 frames per step:

| Profile | Draws with | Adapter | Draw time Fold / Shape / Throw | A frame reaches the screen every |
|---|---|---|---|---|
| `firefox-webgpu` | WebGPU | graphics card (Firefox names none) | 1.6 / 2.0 / 1.2 ms | 16 ms |
| `chromium-webgl2` | WebGL2 | NVIDIA GeForce GTX 1650 | 1.8 / 2.8 / 2.1 ms | 16 ms |
| `chromium-webgpu` | WebGPU | NVIDIA Turing | 3.2 / 2.9 / 2.3 ms | 17 ms |
| `phone` | WebGL2 | NVIDIA GeForce GTX 1650 | 3.7 / 3.2 / 2.8 ms | 16 to 17 ms |
| `chromium-software` | WebGL2 | SwiftShader | 3.6 / 2.8 / 1.4 ms | 1290 / 860 / 536 ms |

During that run `nvidia-smi pmon` listed `chrome-headless-shell` and `firefox` processes on the GTX 1650.

Screenshots of WebGPU canvases are black in headless Firefox. The tests therefore copy the canvas inside the animation frame in which the program draws, before the browser shows it.

Playwright's emulated pixel ratio (the `phone` profile, and the second window of the drag test) changes `devicePixelRatio` and the pointer positions winit computes from it, but keeps canvases at one pixel per CSS pixel. "Sharp" therefore means one canvas pixel per device pixel as the browser reports it, not `devicePixelRatio` times the CSS size. The drag test still fails if the program divides pointer positions by anything but `devicePixelRatio`.

## Load

The suite runs four browsers at a time, and the software profile one at a time (`workers` in `playwright.config.ts`): more only queue for the CPU on a loaded machine. Timeouts are upper bounds, never waits: 90 s per test on the GPU profiles, 420 s on the software profile, whose wait for rest (`settle`) is a third of that, 140 s. `tools/check` runs the software profile after the other profiles, alone, in a second run (added 2026-12-11). Its first visit of the Throw step draws until the scan for the mark "can fold up" is done, 150 to 153 frames (D77); alone a frame took at most 0.61 s (65.8 to 91.9 s for the visit, load average 5 to 21), beside the GPU profiles about 0.93 s, and the wait ran out. Two runs, not a Playwright dependency between projects, so that a failure in one hides nothing in the other; the second writes its results to `test-results/software`. The whole suite took 3.7 to 4.2 minutes on 2026-12-09 at load averages between 7 and 28 (before these changes: 4.1 minutes for 33 tests in four profiles, at 18 to 37); most of that is the shader check (which builds a Rust example) and the software profile.

## Run

1. Build the program: from the repository root, run `trunk build --release`. This writes `dist/`.
2. Install the packages once: in `web-tests/`, run `pnpm install`.
3. Install the browsers once: run `pnpm exec playwright install firefox chromium`.
4. Run the tests: in `web-tests/`, run `pnpm exec playwright test`. Playwright starts two static servers itself: port 4173 for `static/`, port 4174 for `../dist`.

Run one profile or one file:

```sh
pnpm exec playwright test --project phone
pnpm exec playwright test tests/app.spec.ts --project firefox-webgpu
```

Save one picture per profile, as the program draws it:

```sh
PAPERPLANE_SCREENSHOTS=/tmp/shots pnpm exec playwright test tests/app.spec.ts
```

`firefox-webgpu` and the GPU profiles need a real graphics card. A machine without one runs `pnpm exec playwright test --project chromium-software` and `pnpm exec playwright test tests/shaders.spec.ts --project chromium-webgpu`. A failed test leaves a trace in `test-results/`; open it with `pnpm exec playwright show-trace <file>`.

## Packages

The packages are managed with pnpm. A new package or version must be at least seven days old (`minimum-release-age`).
