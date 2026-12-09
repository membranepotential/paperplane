import { writeFileSync } from "node:fs";
import { expect, test, type Browser, type Page, type TestInfo } from "@playwright/test";
import { APP_PORT, HAS_WEB_BUILD } from "../playwright.config";

// Chromium draws in software here, and four profiles share the CPU.
test.describe.configure({ timeout: 90_000 });

/** The test interface the program fills after every frame (`crates/paper-app/src/web.rs`). */
type Rect = { x: number; y: number; width: number; height: number; enabled: boolean };
type AppState = {
  ready: boolean;
  backend: "webgpu" | "webgl2" | "other" | null;
  screen: "gallery" | "fold" | "shape" | "throw" | null;
  /** `null` in the gallery. */
  step: "fold" | "shape" | "throw" | null;
  layout: "wide" | "narrow" | null;
  sheetOpen: boolean;
  frames: number;
  camera: { eye: [number, number, number]; target: [number, number, number] } | null;
  controls: Record<string, Rect>;
};

/** Per profile: the URL's query and the graphics API the program must end up on. */
const PROFILES: Record<string, { query: string; backend: "webgpu" | "webgl2" }> = {
  // Firefox has WebGPU on the real GPU.
  "firefox-webgpu": { query: "", backend: "webgpu" },
  // Chromium offers WebGPU only on its CPU adapter, which the program skips for WebGL2.
  "chromium-default": { query: "", backend: "webgl2" },
  // The same Chromium, forced onto WebGPU: every shader goes through Chromium's WGSL compiler.
  "chromium-webgpu": { query: "?backend=webgpu", backend: "webgpu" },
  phone: { query: "", backend: "webgl2" },
};

const SCREENSHOTS = process.env.PAPERPLANE_SCREENSHOTS;

/**
 * Whether the test can read what the canvas shows. Headless Chromium's WebGPU
 * runs on a CPU adapter whose canvas is neither shown nor readable, not even
 * a bare canvas cleared to red. That profile checks instead that the program
 * keeps drawing without an error or a shader message.
 */
function canvasReadable(testInfo: TestInfo) {
  return testInfo.project.name !== "chromium-webgpu";
}

function profile(testInfo: TestInfo) {
  const found = PROFILES[testInfo.project.name];
  if (!found) throw new Error(`no expectations for profile ${testInfo.project.name}`);
  return found;
}

/**
 * Fails the test on every console error and page error, and on warnings that
 * come from the program or its shaders. Browsers print their own warnings
 * about experimental features; those are not ours.
 */
function watchConsole(page: Page): string[] {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(`page error: ${error.message}`));
  page.on("console", (message) => {
    const text = message.text();
    if (message.type() === "error") problems.push(`console error: ${text}`);
    // Chromium's driver notes on performance, such as the stall when Playwright
    // reads the canvas for a screenshot, are about the browser, not the program.
    const driverNote = /GL Driver Message \([^)]*Performance/.test(text);
    if (message.type() === "warning" && !driverNote && /paperplane|wgpu|wgsl|shader|pipeline|webgl/i.test(text)) {
      problems.push(`console warning: ${text}`);
    }
  });
  return problems;
}

async function state(page: Page): Promise<AppState> {
  return page.evaluate(() => {
    const app = (window as unknown as { paperplane: AppState }).paperplane;
    return JSON.parse(JSON.stringify(app)) as AppState;
  });
}

/** Opens the page. The program starts in the plane gallery. */
async function open(page: Page, testInfo: TestInfo): Promise<string[]> {
  expect(HAS_WEB_BUILD, "no web build in dist/: run `trunk build --release` in the repository root first").toBe(true);
  const problems = watchConsole(page);
  await page.goto(`http://localhost:${APP_PORT}/index.html${profile(testInfo).query}`);
  await page.waitForFunction(() => (window as unknown as { paperplane: AppState }).paperplane.ready, null, {
    timeout: 30_000,
  });
  await expect(page.locator("#status")).toBeHidden();
  return problems;
}

/** Opens the page and chooses the Classic dart in the gallery, which opens the Fold step. */
async function openDart(page: Page, testInfo: TestInfo): Promise<string[]> {
  const problems = await open(page, testInfo);
  await press(page, "plane-classic_dart", testInfo);
  await expect.poll(async () => (await state(page)).step).toBe("fold");
  await settle(page);
  return problems;
}

/** Makes the program draw a frame without changing anything: a pointer move onto the top bar's corner. */
async function redraw(page: Page) {
  await page.evaluate(() => {
    const canvas = document.getElementById("paperplane") as HTMLCanvasElement;
    const move = { clientX: 1, clientY: 1, bubbles: true, pointerType: "mouse", isPrimary: true };
    canvas.dispatchEvent(new PointerEvent("pointermove", move));
  });
  await settle(page);
}

/**
 * Lets the program draw the frames that follow an action, and waits until it
 * sleeps again: it draws only on input and while something moves, so a
 * frame count that stands still means that the action is done.
 */
async function settle(page: Page) {
  await page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))));
  let last = -1;
  const resting = async () => {
    const { frames } = await state(page);
    const same = frames === last;
    last = frames;
    return same;
  };
  await expect.poll(resting, { intervals: [120], timeout: 20_000, message: "the program comes to rest" }).toBe(true);
}

/** Taps with a finger on a phone and clicks with the mouse elsewhere, in the middle of a control. */
async function press(page: Page, name: string, testInfo: TestInfo) {
  const rect = (await state(page)).controls[name];
  expect(rect, `control ${name} is on screen`).toBeTruthy();
  const [x, y] = [rect.x + rect.width / 2, rect.y + rect.height / 2];
  if (testInfo.project.use.hasTouch) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
  await settle(page);
}

/** What `inFrame` measures of the canvas. */
type Pixels = { luma: number[]; spread: number; png?: string };

/**
 * Measures the canvas as the program draws it, in the animation frame of a
 * redraw: headless Firefox screenshots every WebGPU canvas as black, and a
 * canvas is only readable until the browser shows the frame. A pointer move
 * onto the top bar's corner makes the program draw again without changing
 * anything. Returns the brightness of every fourth pixel inside `area` (CSS
 * pixels) and its spread, and with `png` the whole canvas as a PNG data URL.
 */
async function pixels(page: Page, area: { x: number; y: number; width: number; height: number }, png = false) {
  return page.evaluate(
    ({ area, png }) =>
      new Promise<Pixels>((done) => {
        const canvas = document.getElementById("paperplane") as HTMLCanvasElement;
        const move = { clientX: 1, clientY: 1, bubbles: true, pointerType: "mouse", isPrimary: true };
        canvas.dispatchEvent(new PointerEvent("pointermove", move));
        // Runs after the program's own frame callback, before the frame is shown.
        requestAnimationFrame(() => {
          const copy = document.createElement("canvas");
          copy.width = canvas.width;
          copy.height = canvas.height;
          const context = copy.getContext("2d", { willReadFrequently: true })!;
          context.drawImage(canvas, 0, 0);
          const ratio = canvas.width / canvas.clientWidth;
          const x = Math.round(area.x * ratio);
          const y = Math.round(area.y * ratio);
          const width = Math.max(1, Math.min(Math.round(area.width * ratio), canvas.width - x));
          const height = Math.max(1, Math.min(Math.round(area.height * ratio), canvas.height - y));
          const rgba = context.getImageData(x, y, width, height).data;
          const luma: number[] = [];
          for (let row = 0; row < height; row += 4) {
            for (let column = 0; column < width; column += 4) {
              const i = 4 * (row * width + column);
              luma.push(0.2126 * rgba[i] + 0.7152 * rgba[i + 1] + 0.0722 * rgba[i + 2]);
            }
          }
          const mean = luma.reduce((a, b) => a + b, 0) / luma.length;
          const spread = Math.sqrt(luma.reduce((a, b) => a + (b - mean) ** 2, 0) / luma.length);
          done({ luma, spread, png: png ? copy.toDataURL("image/png") : undefined });
        });
      }),
    { area, png },
  );
}

/** Saves what the canvas shows as `browser-<name>.png` if PAPERPLANE_SCREENSHOTS names a folder. */
async function saveScreenshot(page: Page, name: string) {
  if (!SCREENSHOTS) return;
  const { png } = await pixels(page, { x: 0, y: 0, width: 1, height: 1 }, true);
  writeFileSync(`${SCREENSHOTS}/browser-${name}.png`, Buffer.from(png!.split(",")[1], "base64"));
}

function meanDifference(a: number[], b: number[]) {
  let sum = 0;
  for (let i = 0; i < a.length; i++) sum += Math.abs(a[i] - b[i]);
  return sum / a.length;
}

test("the program starts in the gallery and a plane opens in the Fold step", async ({ page }, testInfo) => {
  const problems = await open(page, testInfo);
  const gallery = await state(page);
  expect(gallery.backend).toBe(profile(testInfo).backend);
  expect(gallery.screen).toBe("gallery");
  expect(gallery.step).toBeNull();
  expect(gallery.controls.view, "the gallery covers the 3D view").toBeUndefined();
  // On a phone the later planes are below the screen's edge until the player scrolls.
  expect(gallery.controls["plane-nakamura_lock"], "the gallery lists more than one plane").toBeTruthy();
  if (canvasReadable(testInfo)) await saveScreenshot(page, `${testInfo.project.name}-gallery`);

  await press(page, "plane-classic_dart", testInfo);
  await expect.poll(async () => (await state(page)).screen).toBe("fold");
  await settle(page);
  const app = await state(page);
  expect(app.step).toBe("fold");

  const view = app.controls.view;
  expect(view, "the 3D view is registered").toBeTruthy();
  if (canvasReadable(testInfo)) {
    const shown = await pixels(page, view);
    expect(shown.spread, "the view shows a picture, not one colour").toBeGreaterThan(8);
    await saveScreenshot(page, testInfo.project.name);
  } else {
    const drawn = app.frames;
    await settle(page);
    await press(page, "step-shape", testInfo);
    await expect.poll(async () => (await state(page)).frames).toBeGreaterThan(drawn);
  }
  expect(problems).toEqual([]);
});

/**
 * The window draws only on input or while something moves. A frame that
 * asks for the next one without a reason would drain a phone's battery.
 */
test("an idle program stops drawing, in the gallery and in a step", async ({ page }, testInfo) => {
  const problems = await open(page, testInfo);
  const idle = async (where: string) => {
    // Hover and press animations of egui end within a second.
    await page.waitForTimeout(1500);
    const drawn = (await state(page)).frames;
    await page.waitForTimeout(1000);
    expect((await state(page)).frames - drawn, `frames drawn in one idle second ${where}`).toBe(0);
  };
  await idle("in the gallery");
  await press(page, "plane-classic_dart", testInfo);
  await expect.poll(async () => (await state(page)).step).toBe("fold");
  await idle("in the Fold step");
  expect(problems).toEqual([]);
});

test("the plane button opens the gallery again", async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  await press(page, "step-shape", testInfo);
  await press(page, "plane-menu", testInfo);
  await expect.poll(async () => (await state(page)).screen).toBe("gallery");
  await press(page, "step-shape", testInfo);
  await expect.poll(async () => (await state(page)).step, "the step control leaves the gallery").toBe("shape");
  expect(problems).toEqual([]);
});

test("the three steps can be chosen and each changes the view", async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  const view = (await state(page)).controls.view;
  const readable = canvasReadable(testInfo);
  let before = readable ? (await pixels(page, view)).luma : [];
  for (const step of ["shape", "throw", "fold"] as const) {
    const drawn = (await state(page)).frames;
    await press(page, `step-${step}`, testInfo);
    await expect.poll(async () => (await state(page)).step).toBe(step);
    expect((await state(page)).frames, `frames are drawn for ${step}`).toBeGreaterThan(drawn);
    if (!readable) continue;
    const after = (await pixels(page, view)).luma;
    expect(meanDifference(before, after), `the view changes for ${step}`).toBeGreaterThan(4);
    before = after;
  }
  expect(problems).toEqual([]);
});

test("a phone shows the narrow layout and a tap opens the sheet", async ({ page }, testInfo) => {
  test.skip(testInfo.project.name !== "phone", "phone layout only");
  const problems = await openDart(page, testInfo);
  expect((await state(page)).layout).toBe("narrow");
  expect((await state(page)).controls["sheet-body"]).toBeUndefined();
  await press(page, "sheet-grip", testInfo);
  await expect.poll(async () => (await state(page)).sheetOpen).toBe(true);
  await expect.poll(async () => (await state(page)).controls["sheet-body"]?.height ?? 0).toBeGreaterThan(200);
  await saveScreenshot(page, "phone-sheet");
  expect(problems).toEqual([]);
});

test("the canvas fills the window and stays sharp after a resize", async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  const sizes = testInfo.project.use.isMobile
    ? [
        { width: 412, height: 839 },
        { width: 839, height: 412 },
      ]
    : [
        { width: 1280, height: 800 },
        { width: 700, height: 900 },
        { width: 1024, height: 640 },
      ];
  for (const size of sizes) {
    await page.setViewportSize(size);
    await settle(page);
    await expect
      .poll(() =>
        // Sharp: one canvas pixel per device pixel, as the browser counts
        // them. Chromium's phone emulation counts CSS pixels here, so the
        // test cannot ask for devicePixelRatio times the CSS size.
        page.evaluate(
          () =>
            new Promise((done) => {
              const canvas = document.getElementById("paperplane") as HTMLCanvasElement;
              const observer = new ResizeObserver(([entry]) => {
                observer.disconnect();
                const device = entry.devicePixelContentBoxSize[0];
                const box = canvas.getBoundingClientRect();
                done({
                  fills: box.width === window.innerWidth && box.height === window.innerHeight,
                  sharp:
                    Math.abs(canvas.width - device.inlineSize) <= 1 && Math.abs(canvas.height - device.blockSize) <= 1,
                });
              });
              observer.observe(canvas, { box: "device-pixel-content-box" });
            }),
        ),
      )
      .toEqual({ fills: true, sharp: true });
    const layout = (await state(page)).layout;
    expect(layout).toBe(size.width < 720 ? "narrow" : "wide");
  }
  expect(problems).toEqual([]);
});

/**
 * The program reads the safe-area insets from the padding of `#safe-area`,
 * which `index.html` sets to `env(safe-area-inset-*)`. No browser here has a
 * notch, so the test gives that element the padding a notch would cause.
 */
test("safe-area insets move the controls clear, once", async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  const read = () =>
    page.evaluate(() => {
      const style = getComputedStyle(document.getElementById("safe-area")!);
      return [style.paddingTop, style.paddingRight, style.paddingBottom, style.paddingLeft];
    });
  expect(await read(), "without a notch the browser resolves env() to lengths").toEqual(["0px", "0px", "0px", "0px"]);
  const before = await state(page);
  const height = await page.evaluate(() => window.innerHeight);

  await page.addStyleTag({ content: "#safe-area { padding: 47px 0px 34px 0px !important; }" });
  expect(await read()).toEqual(["47px", "0px", "34px", "0px"]);
  await redraw(page);
  const after = await state(page);
  expect(after.controls["step-fold"].y - before.controls["step-fold"].y, "the top inset, applied once").toBeCloseTo(47, 3);
  const bottom = (rect: Rect) => rect.y + rect.height;
  expect(bottom(before.controls.view) - bottom(after.controls.view), "the bottom inset, applied once").toBeCloseTo(34, 3);
  for (const [name, rect] of Object.entries(after.controls)) {
    expect(rect.y, `${name} keeps clear of the notch`).toBeGreaterThanOrEqual(47 - 0.01);
    expect(bottom(rect), `${name} keeps clear of the home bar`).toBeLessThanOrEqual(height - 34 + 0.01);
  }
  expect(problems).toEqual([]);
});

/** Opens the Fold step in a window of its own with `ratio` device pixels per CSS pixel and drags on the view. */
async function eyeAfterDrag(browser: Browser, testInfo: TestInfo, ratio: number) {
  const context = await browser.newContext({ viewport: { width: 1000, height: 700 }, deviceScaleFactor: ratio });
  const page = await context.newPage();
  const problems = await openDart(page, testInfo);
  const app = await state(page);
  const view = app.controls.view;
  const [x, y] = [view.x + view.width / 2, view.y + view.height / 2];
  // One frame per event. Egui starts a drag after the first 6 points; how
  // much of the path that swallows depends on how the events fall into
  // frames, so each gets its own.
  await page.mouse.move(x, y);
  await settle(page);
  await page.mouse.down();
  await settle(page);
  for (let step = 1; step <= 4; step++) {
    await page.mouse.move(x + 30 * step, y + 8 * step);
    await settle(page);
  }
  await page.mouse.up();
  await settle(page);
  const eye = (await state(page)).camera!.eye;
  const devicePixelRatio = await page.evaluate(() => window.devicePixelRatio);
  await context.close();
  return { start: app.camera!.eye, eye, devicePixelRatio, problems };
}

/**
 * Winit reports pointer positions in device pixels: CSS pixels times
 * `devicePixelRatio`. The window shell divides them by the same ratio, so the
 * same drag in CSS pixels must turn the camera by the same angle at every
 * ratio; without the division, or with a division by another ratio, it
 * would turn twice as far at a ratio of two.
 */
test("a drag turns the camera alike at one and two device pixels per CSS pixel", async ({ browser }, testInfo) => {
  test.skip(testInfo.project.name === "phone", "the phone profile has one fixed pixel ratio and no mouse");
  // Two windows, and Chromium draws each frame in software.
  test.setTimeout(240_000);
  const one = await eyeAfterDrag(browser, testInfo, 1);
  const two = await eyeAfterDrag(browser, testInfo, 2);
  expect([one.devicePixelRatio, two.devicePixelRatio], "the windows differ in their pixel ratio").toEqual([1, 2]);
  const distance = (a: number[], b: number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
  expect(distance(one.start, one.eye), "the drag turns the camera").toBeGreaterThan(0.05);
  expect(distance(one.eye, two.eye), "by the same angle at both ratios").toBeLessThan(1e-6);
  expect([...one.problems, ...two.problems]).toEqual([]);
});
