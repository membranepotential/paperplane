# web-tests

Browser tests of the web build of `paperplane`, with [Playwright](https://playwright.dev). They load the trunk build from `../dist` in four browser profiles and drive the program through its canvas and its test interface, `window.paperplane` (see the [paper-app README](../crates/paper-app/README.md#browser-test-interface)).

## What the tests cover

| File | Covers |
|---|---|
| `tests/app.spec.ts` | The program starts in the plane gallery on the expected graphics API, and a plane opens in the Fold step with a picture; the plane button opens the gallery again; the three steps can be chosen and each changes the view; an idle program stops drawing; a phone gets the narrow layout and a tap opens the sheet; the canvas fills the window and stays sharp after resizes; safe-area insets move the controls clear of a notch and a home bar, once; the same drag turns the camera alike at one and two device pixels per CSS pixel. |
| `tests/shaders.spec.ts` | Chromium's WGSL compiler accepts every shader of `paper-render` without an error or a warning. Runs in the `chromium-webgpu` profile only and needs no web build. Owned by the renderer; see the [paper-render README](../crates/paper-render/README.md). |
| `tests/webgpu-probe.spec.ts` | What each browser offers, from `static/probe.html`: WebGPU with its adapter, WebGL2 with its renderer. |

Every test of `app.spec.ts` fails on a console error, a page error, and a console warning from the program, wgpu or a shader. A panic in the program shows on the page and in the console, so it fails the test too.

The program draws only on input and while something moves. The tests use that: after an action they wait until the count of drawn frames stands still (`settle`), instead of waiting a fixed time.

No browser here has a notch. The safe-area test therefore gives the element that the program reads the insets from, `#safe-area` in `index.html`, the padding a notch would cause. It also checks that the browser reports that padding as a length in pixels, which the program relies on.

## Profiles

| Profile | Browser | Graphics API the program must use |
|---|---|---|
| `firefox-webgpu` | Firefox with WebGPU switched on | WebGPU on the real GPU |
| `chromium-default` | Chromium as Playwright starts it | WebGL2: Chromium offers WebGPU only on a CPU adapter, which the program skips |
| `chromium-webgpu` | Chromium with `?backend=webgpu` | WebGPU on Chromium's CPU adapter, so every shader goes through Chromium's WGSL compiler |
| `phone` | Chromium emulating a Pixel 7: small screen, touch, 2.625 pixels per CSS pixel | WebGL2 |

Two limits of headless browsers shape the tests:

- Screenshots show WebGPU canvases black in Firefox and not at all in Chromium. The tests therefore copy the canvas inside the animation frame in which the program draws, before the browser shows it.
- Chromium's CPU WebGPU adapter cannot be read even that way. The `chromium-webgpu` profile checks instead that frames keep coming and that nothing reports an error.

Playwright's emulated pixel ratio (the `phone` profile, and the second window of the drag test) changes `devicePixelRatio` and the pointer positions winit computes from it, but keeps canvases at one pixel per CSS pixel. "Sharp" therefore means one canvas pixel per device pixel as the browser reports it, not `devicePixelRatio` times the CSS size. The drag test still fails if the program divides pointer positions by anything but `devicePixelRatio`.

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

`firefox-webgpu` needs a real GPU; CI runs the three Chromium profiles only (`.github/workflows/ci.yml`). A failed test leaves a trace in `test-results/`; open it with `pnpm exec playwright show-trace <file>`.

## Packages

The packages are managed with pnpm. A new package or version must be at least seven days old (`minimum-release-age`).
